//! Logika Prospektoru a automatického přepočtu – nezávislá na okně.
//!
//! Běží ve vlastním vlákně pluginu. Do výkresu zasahuje přes kanál požadavků
//! (`PluginRequestSender`), který Open CAD Studio obsluhuje průběžně (~10× za
//! sekundu), i když zrovna neběží žádný příkaz pluginu. Okno (nebo později
//! panel Open CAD Studia) jen čte `stav()` a posílá `Akce`.

use crate::lang::tr;
use teren::trf;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use ocs_plugin_api::host::codec::entities::{Circle, Text};
use ocs_plugin_api::host::codec::types::Vector3;
use ocs_plugin_api::dialog::DialogValue;
use ocs_plugin_api::host::{Document as CadDocument, EntityType, Handle, PluginRequestError, PluginRequestSender};
use ocs_plugin_api::ipc::protocol::{PluginRequest, PluginResponse};

use teren::body::{zapis_body, Bod, FormatBodu, Oddelovac};
use teren::kontrola::podezrele_body;
use teren::povrch::Hlaseni;
use teren::skupiny::{SeznamCisel, SkupinaBodu, VSECHNY};

use crate::cogo::{self, BodVykresu};
use crate::nastaveni;
use crate::povrchy::{self, Polozka, SkupinaVPovrchu, StatUlozena, TypObjektu, Uprava, ZaznamPovrchu};
use crate::styly::{self, StylBodu, StylPovrchu};
use crate::vykres::{PresKanal, Vykres};

pub const H_KONTROLA: &str = "TER-CHECK";

// ── Data pro okno ────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub struct SkupinaPovrchu {
    pub id: String,
    pub jmeno: String,
    pub zapnuto: bool,
    pub pocet: usize,
    /// Skupina ve výkrese neexistuje (byla smazána).
    pub chybi: bool,
}

#[derive(Clone, Debug)]
pub struct PrehledPovrchu {
    pub id: String,
    pub jmeno: String,
    pub aktivni: bool,
    pub zastaraly: bool,
    pub auto: bool,
    /// Id stylu povrchu.
    pub styl: String,
    pub interval: f64,
    pub hlavni: f64,
    pub max_hrana: Option<f64>,
    pub skupiny: Vec<SkupinaPovrchu>,
    pub vyloucene_kody: String,
    pub stat: StatUlozena,
    pub pocet_bodu: usize,
    pub vylouceno_bodu: usize,
    pub polozky: Vec<Polozka>,
    pub upravy: Vec<Uprava>,
    /// Propojený nativní povrch OCS.
    pub vazba: Option<crate::vazba::PrehledVazby>,
    pub hlaseni: Option<Hlaseni>,
}

impl PrehledPovrchu {
    /// Počet upozornění z posledního přepočtu.
    pub fn upozorneni(&self) -> usize {
        self.hlaseni.as_ref().map_or(0, |h| h.krizeni_spojnic.len() + h.nepouzite_editace.len())
            + self.skupiny.iter().filter(|s| s.chybi).count()
    }
}

#[derive(Clone, Debug)]
pub struct PrehledSkupiny {
    pub skupina: SkupinaBodu,
    pub pocet: usize,
    /// Jména povrchů, které skupinu používají.
    pub povrchy: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct PodezrelyBod {
    pub handle: Handle,
    pub cislo: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub dz: f64,
}

/// Kam má Prospektor skočit (vazba z výkresu do stromu).
#[derive(Clone, Debug, PartialEq)]
pub enum Skok {
    Povrch(String),
    Polozka(String, Handle),
    Body(Vec<Handle>),
    Skupina(String),
    StylBodu(String),
    StylPovrchu(String),
    StylyBodu,
    StylyPovrchu,
    /// Trasa (id).
    Trasa(String),
    /// Pohled podélného profilu (id).
    Pohled(String),
    StylProfilu(String),
    StylyProfilu,
    StylTrasy(String),
    StylyTras,
}

#[derive(Clone, Debug, Default)]
pub struct StavSpravce {
    pub povrchy: Vec<PrehledPovrchu>,
    pub body: Vec<BodVykresu>,
    pub skupiny: Vec<PrehledSkupiny>,
    /// Soubory, ze kterých byly body importovány.
    pub zdroje: Vec<String>,
    pub dalsi_cislo: u64,
    pub kontrola: Option<Vec<PodezrelyBod>>,
    pub zprava: String,
    pub vykres: String,
    pub slozka: String,
    pub pripojeno: bool,
    pub pracuji: bool,
    pub skok: Option<(u64, Skok)>,
    pub styly_bodu: Vec<StylBodu>,
    /// Bloky výkresu použitelné jako vlastní značka bodu.
    pub bloky: Vec<String>,
    pub styly_povrchu: Vec<StylPovrchu>,
    /// Id stylů uložených ve výkrese (upravené vestavěné a vlastní).
    pub ulozene_styly: Vec<String>,
    /// Styly podélných profilů (vestavěné, upravené a vlastní).
    pub styly_profilu: Vec<trasy::pohled::StylProfilu>,
    pub styly_tras: Vec<trasy::styl::Styl>,
    /// Měřítko výkresu (jmenovatel).
    pub meritko: f64,
    /// Styl každého bodu (id stylu) a odkud ho bod má.
    pub styl_bodu: HashMap<Handle, (String, styly::Puvod)>,
    /// Co je právě vybrané ve výkrese (body i přes značku/popis, povrchy).
    pub vyber_body: Vec<Handle>,
    pub vyber_povrchy: Vec<String>,
    /// Počet vybraných objektů, které nejsou bod ani povrch.
    pub vyber_jine: usize,
    /// Trasy s niveletami a pohledy profilu.
    pub trasy: Vec<crate::tra::prospektor::PrehledTrasy>,
    /// Vybrané trasy a pohledy (id).
    pub vyber_trasy: Vec<String>,
    pub vyber_pohledy: Vec<String>,
    /// Načtené sítě povrchů pro prohlížeč 3D.
    pub site3d: Arc<Vec<Sit3D>>,
    /// Podklady pohledu profilu pro náhled v editoru vzhledu.
    pub podklady: Option<Arc<PodkladyEditoru>>,
    /// Nativní povrchy OCS (`AECC_TIN_SURFACE`) – jen čtení.
    pub povrchy_ocs: Vec<crate::povrch_ocs::PovrchOcs>,
    /// Nativní body OCS (`AECC_COGO_POINT`) – jen čtení.
    pub body_ocs: Vec<cogo::BodOcs>,
    /// Zvyšuje se při každé změně – okno podle toho překresluje.
    pub verze: u64,
}

/// Data pohledu pro živý náhled editoru vzhledu profilu.
#[derive(Debug, Clone)]
pub struct PodkladyEditoru {
    pub pohled: String,
    pub def: trasy::pohled::DefinicePohledu,
    pub vysledek: Result<crate::tra::pohled::Podklady, String>,
}

/// Plošina se svahy navržená v prohlížeči 3D.
#[derive(Debug, Clone)]
pub struct NovaPlosina {
    pub jmeno: String,
    /// Povrch, od kterého převezme styl a interval vrstevnic.
    pub styl_podle: String,
    pub hrana: Vec<[f64; 3]>,
    pub pata: Vec<[f64; 3]>,
    pub narozi: Vec<[[f64; 3]; 2]>,
}

/// Síť povrchu pro prohlížeč 3D (souřadnice vůči společnému počátku).
#[derive(Debug, Clone)]
pub struct Sit3D {
    pub id: String,
    pub jmeno: String,
    pub pocatek: (f64, f64),
    pub vrcholy: Vec<[f32; 3]>,
    pub troj: Vec<[u32; 3]>,
    /// Vrcholy, které jsou body zaměření.
    pub body: Vec<u32>,
    /// Obrys povrchu.
    pub obrys: Vec<Vec<[f32; 3]>>,
    /// Povinné hrany (spojnice).
    pub spojnice: Vec<Vec<[f32; 3]>>,
    /// Vrstevnice: (hlavní, body).
    pub vrstevnice: Vec<(bool, Vec<[f32; 3]>)>,
    pub z_min: f64,
    pub z_max: f64,
    /// Povrch, ze kterého síť je (stejné indexy vrcholů) – pro úpravy ve 3D.
    pub povrch: Arc<teren::povrch::Povrch>,
    /// Nálezy kontroly povrchu.
    pub nalezy: Vec<teren::kontrola_povrchu::Nalez>,
    pub interval: f64,
    pub hlavni: f64,
    /// Zaměřené body, které úpravy změnily nebo odebraly.
    pub zmenene: Vec<teren::zmeny_bodu::ZmenenyBod>,
}

/// Postaví síť povrchu pro prohlížeč 3D.
fn sit3d(doc: &CadDocument, z: &ZaznamPovrchu, pocatek: Option<(f64, f64)>) -> Result<Sit3D, String> {
    let def = povrchy::definice(doc, z).definice;
    let p = teren::povrch::Povrch::z_definice(&def, 0.001).map_err(|e| e.to_string())?;
    let st = styly::styl_povrchu(doc, &z.styl);
    let (interval, hlavni) = st.interval.unwrap_or((z.interval, z.hlavni));
    let zmenene = teren::zmeny_bodu::zmenene_body(&def, &p);
    Ok(Sit3D { zmenene, ..sit_z_povrchu(p, &z.id, &z.jmeno, pocatek, interval, hlavni) })
}

/// Síť hotového povrchu i s nálezy kontroly.
pub(crate) fn sit_z_povrchu(p: teren::povrch::Povrch, id: &str, jmeno: &str, pocatek: Option<(f64, f64)>, interval: f64, hlavni: f64) -> Sit3D {
    let mut s = sit_bez_kontroly(p, id, jmeno, pocatek, interval, hlavni);
    s.nalezy = teren::kontrola_povrchu::zkontroluj(
        &s.povrch,
        &teren::kontrola_povrchu::NastaveniKontroly { prah_bodu: nastaveni::akt().prah_kontroly, ..Default::default() },
    );
    s
}

pub(crate) fn sit_bez_kontroly(p: teren::povrch::Povrch, id: &str, jmeno: &str, pocatek: Option<(f64, f64)>, interval: f64, hlavni: f64) -> Sit3D {
    let o = pocatek.unwrap_or(p.pocatek);
    let mistni = |x: f64, y: f64, zz: f64| [(x - o.0) as f32, (y - o.1) as f32, zz as f32];
    let vrcholy: Vec<[f32; 3]> = (0..p.vrcholy.len())
        .map(|i| {
            let (x, y, zz) = p.globalni(i);
            mistni(x, y, zz)
        })
        .collect();
    let troj: Vec<[u32; 3]> = p.trojuhelniky.iter().map(|t| t.map(|i| i as u32)).collect();
    let pouzite = p.pouzite_vrcholy();
    let body = (0..p.vrcholy.len()).filter(|&i| p.vrcholy[i].bod.is_some() && pouzite[i]).map(|i| i as u32).collect();
    let obrys: Vec<Vec<[f32; 3]>> = p
        .obrys()
        .into_iter()
        .map(|o| {
            let mut b: Vec<[f32; 3]> = o.into_iter().map(|(x, y, zz)| mistni(x, y, zz)).collect();
            if let Some(&f) = b.first() {
                b.push(f);
            }
            b
        })
        .collect();
    let spojnice: Vec<Vec<[f32; 3]>> = p.povinne_hrany.iter().map(|&(a, b)| vec![vrcholy[a], vrcholy[b]]).collect();
    let vrstevnice = teren::vrstevnice::vrstevnice(&p, &teren::vrstevnice::NastaveniVrstevnic { interval, hlavni })
        .into_iter()
        .map(|c| {
            let mut b: Vec<[f32; 3]> = c.body.iter().map(|&(x, y)| mistni(x, y, c.vyska)).collect();
            if c.uzavrena && !b.is_empty() {
                b.push(b[0]);
            }
            (c.hlavni, b)
        })
        .collect();
    let s = p.statistika();
    Sit3D {
        id: id.to_string(),
        jmeno: jmeno.to_string(),
        pocatek: o,
        vrcholy,
        troj,
        body,
        obrys,
        spojnice,
        vrstevnice,
        z_min: s.z_min,
        z_max: s.z_max,
        nalezy: Vec::new(),
        povrch: Arc::new(p),
        interval,
        hlavni,
        zmenene: Vec::new(),
    }
}

/// Nastaví bloky všech povrchů jako „jen pro zobrazení“ (nebo zpět).
pub fn oznac_povrchy(v: &mut dyn Vykres, doc: &CadDocument, ano: bool) -> usize {
    povrchy::povrchy(doc).into_iter().filter(|z| v.jen_zobrazeni(z.insert, ano)).count()
}

/// Po akci, která objekty přestavěla (nový blok povrchu, nové popisy bodů),
/// znovu vybere tytéž body a povrchy – výběr ve výkrese i v Prospektoru zůstane.
pub fn obnov_vyber(v: &mut dyn Vykres, body: &[Handle], povrchy_id: &[String]) {
    if body.is_empty() && povrchy_id.is_empty() {
        return;
    }
    let Ok(doc) = v.dokument() else { return };
    let mut h: Vec<Handle> = cogo::body(&doc).into_iter().map(|b| b.handle).filter(|x| body.contains(x)).collect();
    h.extend(povrchy::povrchy(&doc).into_iter().filter(|z| povrchy_id.contains(&z.id)).map(|z| z.insert));
    if !h.is_empty() {
        v.vyber(h);
    }
}

#[derive(Clone, Debug)]
pub enum Zmena {
    Jmeno(String),
    Styl(String),
    Interval(f64, f64),
    Hrana(Option<f64>),
    Kody(String),
    Auto(bool),
}

#[derive(Clone, Debug)]
pub enum Akce {
    Obnovit,
    Aktivovat(String),
    Nastav(Vec<String>, Zmena),
    Prepocitat(Vec<String>),
    Smazat(String),
    OdebratPolozku(String, Handle),
    PolozkaZapnout(String, Handle, bool),
    UpravaZapnout(String, usize, bool),
    UpravaSmazat(String, usize),
    UpravySmazat(String),
    /// Přidat povrchu úpravy (jeden krok Zpět) – z prohlížeče 3D a kontroly povrchu.
    UpravitPovrch(String, Vec<teren::povrch::Editace>),
    /// Nechat jen prvních n úprav povrchu (vrácení úpravy v prohlížeči 3D).
    UpravyZkratit(String, usize),
    /// Návrhový povrch plošiny se svahy.
    Plosina(NovaPlosina),
    /// Skupina bodů v povrchu: `None` = odebrat, `Some(zapnuto)` = přidat / zapnout / vypnout.
    SkupinaVPovrchu(String, String, Option<bool>),
    /// Přidat objekty vybrané ve výkrese do definice povrchu.
    PridatObjekty(String, TypObjektu, bool),
    /// Přiblížit na místo (střed, poloměr) a vybrat objekty.
    Ukazat([f64; 2], f64, Vec<Handle>),
    Kontrola,
    /// Odebrat bod zaměření z aktivního povrchu (úprava „odebrat bod“).
    VyloucitBod(f64, f64),
    // body
    BodUpravit(Handle, Bod),
    BodySmazat(Vec<Handle>),
    /// Ručně odsunuté popisy vybraných bodů vrátit na výchozí místo.
    PopisyNaMisto(Vec<Handle>),
    /// Režim posunu bodů úchopem: zapnout / vypnout (None = přepnout).
    Uchopy(Option<bool>),
    /// Přiblížit a vybrat body.
    UkazatBody(Vec<Handle>),
    /// Z panelu Bod Terénu: body, číslo, výška, kód, styl (jen změněné).
    BodyPanel(Vec<Handle>, Option<String>, Option<f64>, Option<String>, Option<String>),
    /// Jen zpráva do příkazového řádku.
    Hlaseni(String),
    /// Hromadně: výška (hodnota, přičíst), kód.
    BodyHromadne(Vec<Handle>, Option<(f64, bool)>, Option<String>),
    BodyPrecislovat(Vec<Handle>, u64, u64),
    ObnovitPopisy,
    /// Vlastní styl vybraných bodů („“ = podle skupiny).
    StylBodu(Vec<Handle>, String),
    UlozStylBodu(StylBodu),
    UlozStylPovrchu(StylPovrchu),
    /// Smaže uložený styl (vestavěný se vrátí k původnímu nastavení).
    SmazStyl(String),
    SablonaUloz,
    SablonaNacti,
    /// Import bodů z okna náhledu (formát, duplicity, skupina, styl…).
    Import(Box<crate::import::NastaveniImportu>),
    /// Převést body nakreslené ve výkrese pro náhled importu:
    /// (hladina – `None` = všechny, jen výběr, tolerance párování textů; 0 = auto).
    BodyZVykresu(Option<String>, bool, f64),
    /// Měřítko výkresu (jmenovatel).
    Meritko(u32),
    /// Nový povrch jako tlačítko na pásu: (základ id, jméno, z bodů zaměření / z vybraných čar).
    NovyPovrchPas(String, String, bool),
    /// Připraví výkres ze šablony: hladiny, PDMODE, měřítko a styly.
    PripravVykres,
    SmazatKontrolu,
    /// Srovná značky a popisy s body (po přesunu, smazání, kopírování).
    SrovnatBody(bool),
    /// Načte sítě povrchů pro prohlížeč 3D.
    Nacti3D(Vec<String>),
    /// Načte podklady pohledu (id) pro náhled editoru vzhledu.
    PodkladyPohledu(String),
    /// Povrchy nejdou / jdou vybrat kliknutím.
    PovrchyNevybirat(bool),
    /// Převzít výběr z výkresu (body → tabulka, objekt povrchu → strom).
    VyberZVykresu,
    // skupiny
    SkupinaUlozit(SkupinaBodu),
    SkupinaNova(Vec<Handle>),
    SkupinaSmazat(String),
    SkupinaBody(String, Vec<Handle>, bool),
    SkupinaVyberVykresu(String, bool),
    PovrchZeSkupiny(String, Option<String>, bool),
    NovyPovrch(NovyPovrch),
    /// Nativní povrch OCS: z povrchu Terénu (id, LANDXMLIMPORT) nebo
    /// (`None`, CREATESURFACE) ze všech nativních bodů OCS.
    NativniPovrch(Option<String>),
    /// Převezme do povrchu Terénu úpravy udělané v OCS na propojeném nativním povrchu.
    PrevzitUpravy(String),
    /// Vybere objekty a spustí příkaz Open CAD Studia (úpravy nativních objektů).
    PrikazOcs(Vec<Handle>, String),
    /// Export povrchu do souboru: (id, cesta, LandXML = true / DXF 3D plochy = false).
    ExportPovrchu(String, String, bool),
    Export(String, String, String, Oddelovac, bool),
    /// Akce, která počká, až se ve výkrese objeví skupina (po dokončení příkazu).
    Odlozena(Box<Akce>, Podminka),
    // trasy a profily
    /// Jméno, počáteční staničení a styl trasy.
    TrasaNastav(Handle, String, f64, String),
    /// Otevře panel Editor trasy s trasou.
    TrasaEditor(Handle),
    TrasaSmazat(Handle),
    PohledSmazat(Handle),
    /// Překreslit pohled (`None` = všechny zastaralé).
    PohledyPrekreslit(Option<Handle>),
    /// Uloží upravený vzhled a pásy pohledu a překreslí ho.
    PohledUpravit(Handle, Box<trasy::pohled::DefinicePohledu>),
    /// Uloží styl profilu (prázdné id = nový) a překreslí pohledy, které ho používají.
    UlozStylProfilu(Box<trasy::pohled::StylProfilu>),
    /// Uložit styl trasy (prázdné id = nový) a překreslit trasy, které ho používají.
    UlozStylTrasy(Box<trasy::styl::Styl>),
    /// Smazat vlastní styl trasy, u vestavěného obnovit výchozí.
    SmazStylTrasy(String),
    /// Smaže vlastní styl profilu / vrátí vestavěný na výchozí.
    SmazStylProfilu(String),
    /// Vybere objekty ve výkrese a poradí, které tlačítko na pásu karet
    /// použít (příkaz pluginu Prospektor spustit neumí).
    Navod(Vec<Handle>, String),
}

/// Nový povrch z průvodce.
#[derive(Clone, Debug)]
pub struct NovyPovrch {
    pub jmeno: String,
    pub skupiny: Vec<String>,
    pub vyloucene_kody: Vec<String>,
    pub max_hrana: Option<f64>,
    pub styl: String,
    pub interval: (f64, f64),
    pub auto: bool,
    /// Vytvořit nativní povrch OCS (LANDXMLIMPORT / CREATESURFACE) místo povrchu Terénu.
    pub nativni: bool,
}

/// Na co odložená akce čeká.
#[derive(Clone, Debug, PartialEq)]
pub enum Podminka {
    /// Až skončí příkaz a ve výkrese bude skupina (povrch z naklikaných bodů).
    Skupina(String),
    /// Až budou ve výkrese značky úprav povrchu – i během příkazu (okamžité úpravy).
    ZnackyPovrchu(String),
}

enum Udalost {
    Akce(Akce),
    Zmena(u64),
    Prikaz(u64, bool),
    Vyber(u64, Vec<Handle>),
    Otevreno(u64),
    /// Aktivní karta nemá kanál (zavřená) – od API 65 se kanál připojí s prvním
    /// upozorněním o výkresu, jinak s příkazem Terénu.
    Odpojeno,
}

// ── Sdílený stav ──────────────────────────────────────────────────────────────

struct Sdilene {
    stav: Mutex<StavSpravce>,
    kanaly: Mutex<HashMap<u64, Arc<dyn PluginRequestSender>>>,
    aktivni_tab: Mutex<Option<u64>>,
    tx: Mutex<Option<Sender<Udalost>>>,
    okno_otevreno: AtomicBool,
    sledovat_vyber: AtomicBool,
}

fn sdilene() -> &'static Sdilene {
    static S: OnceLock<Sdilene> = OnceLock::new();
    S.get_or_init(|| Sdilene {
        stav: Mutex::new(StavSpravce::default()),
        kanaly: Mutex::new(HashMap::new()),
        aktivni_tab: Mutex::new(None),
        tx: Mutex::new(None),
        okno_otevreno: AtomicBool::new(false),
        sledovat_vyber: AtomicBool::new(nastaveni::akt().sledovat_vyber),
    })
}

fn zamek<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Ukázka okna bez Open CAD Studia: akce se nikam neposílají.
static UKAZKA: AtomicBool = AtomicBool::new(false);

/// Nastaví ukázková data a vypne posílání akcí (jen pro vývoj).
#[cfg(feature = "ukazka")]
pub fn ukazka(s: StavSpravce) {
    UKAZKA.store(true, Ordering::SeqCst);
    *zamek(&sdilene().stav) = s;
}

pub fn stav() -> StavSpravce {
    zamek(&sdilene().stav).clone()
}

/// Má Prospektor skákat na objekty vybrané ve výkrese?
pub fn sledovat_vyber() -> bool {
    sdilene().sledovat_vyber.load(Ordering::SeqCst)
}

pub fn nastav_sledovani(a: bool) {
    sdilene().sledovat_vyber.store(a, Ordering::SeqCst);
}

/// Oznámení o změně výběru ve výkrese.
pub fn vyber_zmenen(tab: u64, handles: Vec<Handle>) {
    // posílá se i se zavřeným Prospektorem – bod se vybírá celý (bod, značka, popisy)
    spust_vlakno();
    if let Some(tx) = zamek(&sdilene().tx).as_ref() {
        let _ = tx.send(Udalost::Vyber(tab, handles));
    }
}

pub fn nastav_okno_otevreno(o: bool) {
    sdilene().okno_otevreno.store(o, Ordering::SeqCst);
}

pub(crate) fn uprav_stav(f: impl FnOnce(&mut StavSpravce)) {
    {
        let mut s = zamek(&sdilene().stav);
        f(&mut s);
        s.verze += 1;
    }
    crate::okno::prekresli();
}

/// Prospektor má skočit na položku (volá se z příkazů ve výkrese).
pub fn skoc(s: Skok) {
    uprav_stav(|st| {
        let n = st.skok.as_ref().map_or(1, |(n, _)| n + 1);
        st.skok = Some((n, s));
    });
}

struct SdilenyKanal(Arc<dyn PluginRequestSender>);
impl PluginRequestSender for SdilenyKanal {
    fn request(&self, req: PluginRequest) -> Result<PluginResponse, PluginRequestError> {
        self.0.request(req)
    }
}

/// Zaregistruje kanál výkresu (volá se při každém příkazu pluginu).
pub fn registruj_kanal(tab: u64, s: Box<dyn PluginRequestSender>) {
    crate::vykres::ladeni(&format!("kanál: registrace karty {tab}, aktivní byla {:?}", *zamek(&sdilene().aktivni_tab))); // i18n:ne
    let novy = !zamek(&sdilene().kanaly).contains_key(&tab);
    karty::registruj(&mut zamek(&sdilene().kanaly), &mut zamek(&sdilene().aktivni_tab), tab, Arc::from(s));
    spust_vlakno();
    // nově připojená karta (např. po znovuotevření výkresu) – Prospektor se obnoví
    if novy {
        zmena_vykresu(tab);
    }
}

/// Připojí kanál karty z upozornění (API 65: host upozornění patří výkresu,
/// o kterém upozornění je). Na rozdíl od [`registruj_kanal`] nemění aktivní
/// kartu – upozornění může být o výkresu v pozadí. Dřív se kanál karty
/// připojil až s prvním příkazem Terénu v ní.
pub fn pripoj_kanal(tab: u64, s: impl FnOnce() -> Option<Box<dyn PluginRequestSender>>) {
    if zamek(&sdilene().kanaly).contains_key(&tab) {
        return;
    }
    let Some(s) = s() else { return };
    crate::vykres::ladeni(&format!("kanál: připojena karta {tab} z upozornění")); // i18n:ne
    if karty::pripoj(&mut zamek(&sdilene().kanaly), tab, Arc::from(s)) {
        spust_vlakno();
        zmena_vykresu(tab);
    }
}

/// Do popředí přišla jiná karta výkresu (`TabActivated`, API 65): Prospektor
/// a hlídač se přepnou na ni bez čekání na příkaz Terénu.
pub fn karta_aktivovana(tab: u64) {
    let zmena = {
        let mut a = zamek(&sdilene().aktivni_tab);
        let zmena = *a != Some(tab);
        karty::aktivovana(&mut a, tab);
        zmena
    };
    if zmena {
        crate::vykres::ladeni(&format!("kanál: aktivní karta {tab}")); // i18n:ne
        spust_vlakno();
        zmena_vykresu(tab);
    }
}

/// Kanál karty výkresu. Kanál je vázaný na kartu: požadavek na jinou než
/// aktivní kartu Open CAD Studio odloží, dokud se karta neaktivuje, a na
/// zavřenou kartu neodpoví nikdy – proto žádná náhrada kanálem jiné karty.
fn kanal(tab: u64) -> Option<PresKanal> {
    zamek(&sdilene().kanaly).get(&tab).map(|a| PresKanal(Box::new(SdilenyKanal(a.clone()))))
}

/// Karta výkresu se zavřela (`DocumentTabClosed`): její kanál už nikdo neobslouží.
pub fn karta_zavrena(tab: u64) {
    crate::uchopy::karta_zavrena(tab);
    crate::vykres::ladeni(&format!("kanál: zavřena karta {tab}, aktivní {:?}", *zamek(&sdilene().aktivni_tab))); // i18n:ne
    karty::zavrena(&mut zamek(&sdilene().kanaly), &mut zamek(&sdilene().aktivni_tab), tab);
    if let Some(tx) = zamek(&sdilene().tx).as_ref() {
        let _ = tx.send(Udalost::Odpojeno);
    }
}

/// Evidence kanálů podle karet (oddělená kvůli testům).
mod karty {
    use std::collections::HashMap;

    pub fn registruj<K>(kanaly: &mut HashMap<u64, K>, aktivni: &mut Option<u64>, tab: u64, k: K) {
        kanaly.insert(tab, k);
        *aktivni = Some(tab);
    }

    /// Otevřený výkres se stává aktivní kartou, i když pro ni kanál ještě není
    /// (ten přijde s prvním příkazem Terénu v ní).
    pub fn otevrena<K>(_kanaly: &mut HashMap<u64, K>, aktivni: &mut Option<u64>, tab: u64) {
        *aktivni = Some(tab);
    }

    /// Kanál z upozornění: jen když karta ještě žádný nemá; aktivní karta
    /// se nemění. Vrací, jestli je kanál nový.
    pub fn pripoj<K>(kanaly: &mut HashMap<u64, K>, tab: u64, k: K) -> bool {
        if kanaly.contains_key(&tab) {
            return false;
        }
        kanaly.insert(tab, k);
        true
    }

    pub fn aktivovana(aktivni: &mut Option<u64>, tab: u64) {
        *aktivni = Some(tab);
    }

    pub fn zavrena<K>(kanaly: &mut HashMap<u64, K>, aktivni: &mut Option<u64>, tab: u64) {
        kanaly.remove(&tab);
        if *aktivni == Some(tab) {
            *aktivni = None;
        }
    }

    #[cfg(test)]
    mod testy {
        use super::*;

        #[test]
        fn po_zavreni_a_otevreni_neni_kanal_zavrene_karty() {
            let (mut k, mut a) = (HashMap::new(), None);
            registruj(&mut k, &mut a, 1, "kanal 1");
            zavrena(&mut k, &mut a, 1);
            assert_eq!(a, None);
            assert!(k.is_empty());
            otevrena(&mut k, &mut a, 2);
            assert_eq!(a, Some(2));
            assert!(!k.contains_key(&2), "kanál nové karty přijde až s příkazem");
            registruj(&mut k, &mut a, 2, "kanal 2");
            assert_eq!(k.get(&2), Some(&"kanal 2"));
        }

        #[test]
        fn kanal_z_upozorneni_nemeni_aktivni_ani_neprepisuje() {
            let (mut k, mut a) = (HashMap::new(), None);
            registruj(&mut k, &mut a, 1, "z příkazu");
            assert!(!pripoj(&mut k, 1, "z upozornění"));
            assert_eq!(k.get(&1), Some(&"z příkazu"));
            assert!(pripoj(&mut k, 2, "z upozornění"));
            assert_eq!(a, Some(1), "upozornění může být o výkresu v pozadí");
            aktivovana(&mut a, 2);
            assert_eq!(a, Some(2));
        }

        #[test]
        fn zavreni_jine_karty_nemeni_aktivni() {
            let (mut k, mut a) = (HashMap::new(), None);
            registruj(&mut k, &mut a, 1, "1");
            registruj(&mut k, &mut a, 2, "2");
            zavrena(&mut k, &mut a, 1);
            assert_eq!(a, Some(2));
            assert_eq!(k.len(), 1);
        }
    }
}

static VYBER_REVIZE: Mutex<Option<(u64, u64)>> = Mutex::new(None);
static VYBER_BEZI: AtomicBool = AtomicBool::new(false);
static VYBER_ZNOVU: AtomicBool = AtomicBool::new(false);

/// Výběr se změnil (od API 22 přichází jen souhrn `SelectionChangedDigest`):
/// seznam vybraných objektů se vyžádá ve vlastním vlákně (host musí nejdřív
/// dokončit doručovanou zprávu) a předá se Prospektoru i úchopům tras.
pub fn vyber_digest(tab: u64, revize: u64, f: fn(u64, Vec<Handle>)) {
    {
        let mut r = zamek(&VYBER_REVIZE);
        if *r == Some((tab, revize)) {
            return;
        }
        *r = Some((tab, revize));
    }
    VYBER_ZNOVU.store(true, Ordering::SeqCst);
    if VYBER_BEZI.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        while VYBER_ZNOVU.swap(false, Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(30));
            let Some(k) = kanal(tab) else { break };
            match k.0.request(PluginRequest::GetSelection) {
                Ok(PluginResponse::Selection(h)) => f(tab, h),
                Ok(_) | Err(_) => {}
            }
        }
        VYBER_BEZI.store(false, Ordering::SeqCst);
        // změna mezi koncem smyčky a uvolněním příznaku
        if VYBER_ZNOVU.load(Ordering::SeqCst) && !VYBER_BEZI.load(Ordering::SeqCst) {
            if let Some((t, r)) = zamek(&VYBER_REVIZE).take() {
                vyber_digest(t, r, f);
            }
        }
    });
}

/// Zaregistruje quad panel přes kanál výkresu (z vlastního vlákna, aby host
/// nejdřív dokončil právě doručovanou zprávu).
pub fn registruj_quad_pres_kanal(panel: ocs_plugin_api::dialog::QuadPanelDef) {
    let tab = *zamek(&sdilene().aktivni_tab);
    let Some(k) = kanal(tab.unwrap_or(0)) else { return };
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        if let Ok(PluginResponse::QuadPanelsRegistered { ok, .. }) = k.0.request(PluginRequest::RegisterQuadPanels { panels: vec![panel] }) {
            if ok.first().copied().unwrap_or(false) {
                crate::QUAD_HOTOVO.store(true, std::sync::atomic::Ordering::SeqCst);
            }
        }
    });
}

/// Otevře dialog Open CAD Studia pro běžící interaktivní příkaz; odpověď přijde
/// příkazu (`on_dialog_response`). Posílá se z vlastního vlákna se zpožděním,
/// aby host nejdřív dostal odpověď na právě zpracovávanou událost příkazu.
pub fn ukaz_dialog(def: ocs_plugin_api::dialog::DialogDef) {
    let tab = *zamek(&sdilene().aktivni_tab);
    let Some(k) = kanal(tab.unwrap_or(0)) else { return };
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(60));
        let _ = k.0.request(PluginRequest::ShowDialog(def));
    });
}

pub fn posli(a: Akce) {
    #[cfg(test)]
    if zaznam_akci::zapis(&a) {
        return;
    }
    if UKAZKA.load(Ordering::SeqCst) {
        #[cfg(feature = "ukazka")]
        crate::ukazka::akce(a);
        return;
    }
    spust_vlakno();
    if let Some(tx) = zamek(&sdilene().tx).as_ref() {
        let _ = tx.send(Udalost::Akce(a));
    }
}

/// Testy oken: akce se jen zapíší, vlákno správce se nespustí.
#[cfg(test)]
pub(crate) mod zaznam_akci {
    use super::Akce;
    use std::cell::RefCell;
    thread_local!(static ZAZNAM: RefCell<Option<Vec<Akce>>> = const { RefCell::new(None) });
    pub fn zapni() {
        ZAZNAM.with(|z| *z.borrow_mut() = Some(Vec::new()));
    }
    pub fn vyber() -> Vec<Akce> {
        ZAZNAM.with(|z| z.borrow_mut().as_mut().map(std::mem::take).unwrap_or_default())
    }
    pub(super) fn zapis(a: &Akce) -> bool {
        ZAZNAM.with(|z| z.borrow_mut().as_mut().map(|v| v.push(a.clone())).is_some())
    }
}

/// Oznámení od Open CAD Studia (volá `on_notification`).
pub fn zmena_vykresu(tab: u64) {
    if let Some(tx) = zamek(&sdilene().tx).as_ref() {
        let _ = tx.send(Udalost::Zmena(tab));
    }
}

/// Výkres byl otevřen – označení „jen pro zobrazení“ se v souboru neukládá.
pub fn dokument_otevren(tab: u64) {
    crate::vykres::ladeni(&format!(
        "kanál: otevřen výkres v kartě {tab}, kanály {:?}", // i18n:ne
        zamek(&sdilene().kanaly).keys().collect::<Vec<_>>()
    ));
    if !zamek(&sdilene().kanaly).contains_key(&tab) {
        karty::otevrena(&mut zamek(&sdilene().kanaly), &mut zamek(&sdilene().aktivni_tab), tab);
        if let Some(tx) = zamek(&sdilene().tx).as_ref() {
            let _ = tx.send(Udalost::Odpojeno);
        }
    }
    if let Some(tx) = zamek(&sdilene().tx).as_ref() {
        let _ = tx.send(Udalost::Otevreno(tab));
    }
}

pub fn stav_prikazu(tab: u64, bezi: bool) {
    crate::vykres::BEZ_SKUPIN.store(bezi, Ordering::SeqCst);
    if let Some(tx) = zamek(&sdilene().tx).as_ref() {
        let _ = tx.send(Udalost::Prikaz(tab, bezi));
    }
}

fn spust_vlakno() {
    let mut tx = zamek(&sdilene().tx);
    if tx.is_some() {
        return;
    }
    let (s, r) = mpsc::channel();
    *tx = Some(s);
    std::thread::Builder::new()
        .name("teren-spravce".into())
        .spawn(move || Pracovnik::default().bez(r))
        .ok();
}

// ── Pracovní vlákno ─────────────────────────────────────────────────────────

struct Odlozena {
    od: Instant,
    tab: u64,
    akce: Akce,
    podminka: Podminka,
}

#[derive(Default)]
struct Pracovnik {
    /// Běží v kartě výkresu nějaký příkaz?
    prikaz_bezi: HashMap<u64, bool>,
    /// Karty se změnou, která čeká na vyhodnocení (čas poslední změny).
    cekajici: HashMap<u64, Instant>,
    /// Má karta povrch s automatickým přepočtem?
    ma_auto: HashMap<u64, bool>,
    /// Úpravy z OCS, které se už jednou převzaly samy (po Zpět se neopakují).
    prevzate_z_ocs: std::collections::HashSet<crate::vazba::Guid>,
    /// Naposledy viděné měřítko poznámek výkresu (podle karty).
    meritka: HashMap<u64, String>,
    odlozene: Vec<Odlozena>,
    /// Karty, ve kterých jsou povrchy označené „jen pro zobrazení“.
    oznacene: std::collections::HashSet<u64>,
    /// Kdy se naposledy změnil stav příkazu (pojistka, kdyby konec nepřišel).
    prikaz_od: HashMap<u64, Instant>,
    /// Kdy skončila poslední akce z Prospektoru (krátce po ní se prázdný výběr ignoruje).
    posledni_akce: Option<Instant>,
    /// Poslední výběr ve výkrese čekající na vyhodnocení.
    vyber: Option<(u64, Vec<Handle>, Instant)>,
    posledni_vyber: Vec<Handle>,
    /// Otisky nesouladů grafiky bodů, které už byly opraveny.
    opravene: HashMap<u64, (std::collections::HashSet<u64>, std::collections::HashSet<u64>)>,
    /// Už provedené posuny bodů podle grafiky (handle, dx, dy v mm) – kvůli „Zpět“.
    posunute: HashMap<u64, std::collections::HashSet<(u64, i64, i64)>>,
    /// Otisk naposledy ohlášených úchopů bodů (aby se neposílaly zbytečně).
    uchopy_hash: Option<u64>,
}

/// Kurzorové menu Terénu – ohlásí se, jakmile to Open CAD Studio přijme.
fn registruj_quad(k: &mut PresKanal) {
    if !crate::QUAD_HOTOVO.load(Ordering::SeqCst) && k.quad(crate::quad_panel()) {
        crate::QUAD_HOTOVO.store(true, Ordering::SeqCst);
    }
}

/// Ohlásí úchopy bodů (režim posunu bodů úchopem); vrací, kolik jich je ve
/// výkrese (0 i tehdy, když se od posledního ohlášení nic nezměnilo).
fn obnov_uchopy(k: &mut PresKanal, posledni: &mut Option<u64>) -> usize {
    let Ok(doc) = k.dokument() else { return 0 };
    obnov_uchopy_s(k, &doc, posledni)
}

/// Jako [`obnov_uchopy`] s už staženým snímkem výkresu.
fn obnov_uchopy_s(k: &mut PresKanal, doc: &CadDocument, posledni: &mut Option<u64>) -> usize {
    use std::hash::{Hash, Hasher};
    let g = crate::uchopy::uchopy(doc);
    let mut h = std::collections::hash_map::DefaultHasher::new();
    // karta: kopie výkresu má stejné body, ale úchopy se musí ohlásit i v ní
    k.karta().hash(&mut h);
    for x in &g {
        x.grip_id.hash(&mut h);
        x.point.iter().for_each(|c| c.to_bits().hash(&mut h));
    }
    let otisk = h.finish();
    if *posledni == Some(otisk) {
        return 0;
    }
    // odmítnutá sada se zkusí při další změně výkresu znovu
    let r = crate::uchopy::ohlas(k, crate::uchopy::Sada::Body, g);
    *posledni = r.is_ok().then_some(otisk);
    r.unwrap_or(0)
}

const KLID: Duration = Duration::from_millis(600);

/// Hlášení, když aktivní výkres ještě nemá kanál pro Prospektor.
fn bez_kanalu() -> &'static str {
    tr(
        "Výkres byl zavřen nebo znovu otevřen – spusťte ve výkrese libovolný příkaz Terénu (např. Prospektor), Prospektor se tím připojí.",
        "The drawing was closed or reopened – run any Terén command in the drawing (e.g. Prospector) to reconnect the Prospector.",
    )
}

/// Hlášení, když ještě není aktivní karta výkresu.
fn bez_prikazu() -> &'static str {
    tr("Spusťte nejdřív libovolný příkaz Terén ve výkrese.", "First run any Terén command in the drawing.")
}

/// Začátek hlášení, když snímek výkresu nejde načíst.
fn nedostupny() -> &'static str {
    tr("Výkres není dostupný:", "The drawing is not available:")
}

type Vysledek = Result<Option<String>, String>;

impl Pracovnik {
    fn bez(mut self, rx: Receiver<Udalost>) {
        loop {
            let cekat = if self.odlozene.is_empty() { 250 } else { 40 };
            match rx.recv_timeout(Duration::from_millis(cekat)) {
                Ok(Udalost::Akce(Akce::Odlozena(a, podminka))) => {
                    if let Some(tab) = Self::aktivni_tab() {
                        if !self.odlozene.iter().any(|o| o.tab == tab && o.podminka == podminka) {
                            self.odlozene.push(Odlozena { od: Instant::now(), tab, akce: *a, podminka });
                        }
                    }
                }
                Ok(Udalost::Akce(a)) => self.akce(a),
                Ok(Udalost::Odpojeno) => uprav_stav(|s| {
                    s.pripojeno = false;
                    s.zprava = bez_kanalu().into();
                }),
                Ok(Udalost::Zmena(tab)) => {
                    self.cekajici.insert(tab, Instant::now());
                }
                Ok(Udalost::Otevreno(tab)) => {
                    self.oznacene.remove(&tab);
                    self.cekajici.insert(tab, Instant::now());
                }
                Ok(Udalost::Vyber(tab, h)) => {
                    self.vyber = Some((tab, h, Instant::now()));
                }
                Ok(Udalost::Prikaz(tab, bezi)) => {
                    self.prikaz_bezi.insert(tab, bezi);
                    self.prikaz_od.insert(tab, Instant::now());
                    if !bezi {
                        self.cekajici.entry(tab).or_insert_with(Instant::now);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.vyhodnot_odlozene();
            self.vyhodnot_vyber();
            self.vyhodnot_zmeny();
            self.vyhodnot_prepocet();
            self.vyhodnot_niveletu();
            self.vyhodnot_trasu();
        }
    }

    /// Změna z panelu Editor trasy: po pauze v psaní zapsat do výkresu
    /// (ne během příkazu ani tahu úchopem).
    fn vyhodnot_trasu(&mut self) {
        if !crate::tra::editor::je_cas() {
            return;
        }
        let Some(tab) = Self::aktivni_tab() else { return };
        if self.bezi(tab) || crate::uchopy::TAHNE.load(Ordering::SeqCst) {
            return;
        }
        let Some(mut k) = kanal(tab) else { return };
        crate::tra::prospektor::PRACUJE.store(true, Ordering::SeqCst);
        crate::tra::editor::proved(&mut k);
        crate::tra::prospektor::PRACUJE.store(false, Ordering::SeqCst);
    }

    /// Změna z panelu Editor nivelety: po pauze v psaní zapsat do výkresu
    /// (ne během příkazu ani tahu úchopem).
    fn vyhodnot_niveletu(&mut self) {
        if !crate::tra::editor_nivelety::je_cas() {
            return;
        }
        let Some(tab) = Self::aktivni_tab() else { return };
        if self.bezi(tab) || crate::uchopy::TAHNE.load(Ordering::SeqCst) {
            return;
        }
        let Some(mut k) = kanal(tab) else { return };
        crate::tra::prospektor::PRACUJE.store(true, Ordering::SeqCst);
        crate::tra::editor_nivelety::proved(&mut k);
        crate::tra::prospektor::PRACUJE.store(false, Ordering::SeqCst);
    }

    /// Odložený přepočet povrchů a pohledů (režim „po dokončení úprav“ po
    /// chvíli klidu, nebo „Přepočítat teď“). Ne během příkazu ani když se
    /// výkres právě mění.
    fn vyhodnot_prepocet(&mut self) {
        if !crate::prepocet::je_cas() {
            return;
        }
        let Some(tab) = Self::aktivni_tab() else { return };
        if self.bezi(tab) || self.cekajici.contains_key(&tab) || crate::uchopy::TAHNE.load(Ordering::SeqCst) {
            return;
        }
        let Some(mut k) = kanal(tab) else { return };
        let _povoleno = crate::prepocet::Povoleni::zacni();
        let Ok(doc) = k.dokument() else { return };
        let z = self.auto_prepocet(tab, &mut k, &doc);
        let doc = if z { k.dokument().unwrap_or(doc) } else { doc };
        let pohledy = crate::tra::pohled::pohledy(&doc);
        if pohledy.iter().any(|p| crate::tra::pohled::otisk(&doc, &p.def) != p.def.otisk) {
            k.zacatek_kroku(tr("Přepočet podélného profilu", "Longitudinal profile recalculation"));
            let n = crate::tra::pohled::prekresli_zastarale(&mut k, &doc, None, None);
            k.konec_kroku();
            if n > 0 {
                k.info(&trf!("Trasy: přepočítáno pohledů: {}.", "Alignments: views recalculated: {}.", n));
            }
        }
        if sdilene().okno_otevreno.load(Ordering::SeqCst) {
            self.obnov(&mut k);
        }
    }

    fn aktivni_tab() -> Option<u64> {
        *zamek(&sdilene().aktivni_tab)
    }

    /// Běží v kartě příkaz? Pojistka: když Open CAD Studio konec příkazu
    /// neohlásí, po 30 s se bere, že už neběží.
    fn bezi(&self, tab: u64) -> bool {
        self.prikaz_bezi.get(&tab).copied().unwrap_or(false)
            && self.prikaz_od.get(&tab).is_none_or(|t| t.elapsed() < Duration::from_secs(30))
    }

    /// Odložené akce (např. povrch z naklikaných bodů) – provedou se, až
    /// příkaz skončí a ve výkrese je skupina, na kterou čekají.
    fn vyhodnot_odlozene(&mut self) {
        if self.odlozene.is_empty() {
            return;
        }
        let ted = Instant::now();
        let mut zbyle = Vec::new();
        for o in std::mem::take(&mut self.odlozene) {
            let (limit, ceka_na_prikaz) = match o.podminka {
                Podminka::Skupina(_) => (Duration::from_secs(120), true),
                Podminka::ZnackyPovrchu(_) => (Duration::from_secs(15), false),
            };
            if ted.duration_since(o.od) > limit {
                continue;
            }
            if ted.duration_since(o.od) < Duration::from_millis(80) || (ceka_na_prikaz && self.bezi(o.tab)) {
                zbyle.push(o);
                continue;
            }
            let Some(mut k) = kanal(o.tab) else { continue };
            let Ok(d) = k.dokument() else {
                zbyle.push(o);
                continue;
            };
            match &o.podminka {
                Podminka::Skupina(id) if cogo::najdi_skupinu(&d, id).is_some() => self.akce(o.akce),
                // úprava povrchu za běhu příkazu: rychlý přepočet z téhož snímku výkresu
                Podminka::ZnackyPovrchu(id) if !povrchy::znacky_uprav(&d, id).is_empty() => {
                    let id = id.clone();
                    self.rychly_prepocet(&mut k, d, &id);
                }
                _ => zbyle.push(o),
            }
        }
        self.odlozene = zbyle;
    }

    /// Přepočet povrchu po úpravě (otočení, smazání hrany…) – co nejméně
    /// požadavků na Open CAD Studio, aby se úprava projevila hned.
    fn rychly_prepocet(&mut self, k: &mut PresKanal, doc: CadDocument, id: &str) {
        let Some(mut z) = povrchy::povrchy(&doc).into_iter().find(|z| z.id == id) else { return };
        k.zpet_samostatne(tr("Úprava povrchu", "Surface edit"));
        match povrchy::prestav_s(k, &mut z, Some(doc)) {
            Ok(_) => k.hotovo(),
            Err(e) => k.chyba(&trf!("Terén: {}", "Terén: {}", e)),
        }
        if sdilene().okno_otevreno.load(Ordering::SeqCst) {
            self.obnov(k);
        }
    }

    /// Prospektor sleduje výběr: skočí na bod, povrch nebo položku definice.
    fn vyhodnot_vyber(&mut self) {
        let Some((tab, h, cas)) = self.vyber.take() else { return };
        if cas.elapsed() < Duration::from_millis(300) {
            self.vyber = Some((tab, h, cas));
            return;
        }
        if h == self.posledni_vyber || Self::aktivni_tab() != Some(tab) {
            return;
        }
        if h.is_empty() && self.posledni_akce.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) {
            // výběr zmizel kvůli přestavbě objektu – panel drží dál stejný objekt
            return;
        }
        self.posledni_vyber = h.clone();
        if h.is_empty() {
            uprav_stav(|s| {
                s.vyber_body.clear();
                s.vyber_povrchy.clear();
                s.vyber_jine = 0;
                s.vyber_trasy.clear();
                s.vyber_pohledy.clear();
            });
            if let Some(mut k) = kanal(tab) {
                let povrch = k.dokument().map(|d| crate::panel::text_povrchu(&d)).unwrap_or_default();
                k.panel(crate::panel::hodnoty(&[], povrch));
            }
            return;
        }
        let Some(mut k) = kanal(tab) else { return };
        registruj_quad(&mut k);
        let Ok(doc) = k.dokument() else { return };
        let body = cogo::body_z_vyberu(&doc, &h);
        // panel Vlastnosti bodu
        {
            let vse = cogo::body(&doc);
            let vybrane: Vec<&BodVykresu> = vse.iter().filter(|b| body.contains(&b.handle)).collect();
            k.panel(crate::panel::hodnoty(&vybrane, crate::panel::text_povrchu(&doc)));
        }
        // bod drží pohromadě: klik na značku nebo popis vybere i bod a ostatní popisy
        if !body.is_empty() && !self.bezi(tab) {
            let polohy: Vec<[f64; 2]> =
                cogo::body(&doc).iter().filter(|b| body.contains(&b.handle)).map(|b| [b.bod.x, b.bod.y]).collect();
            let mut cele = h.clone();
            for x in body.iter().copied().chain(cogo::grafika_bodu(&doc, &polohy)) {
                if !cele.contains(&x) {
                    cele.push(x);
                }
            }
            if cele.len() != h.len() {
                k.vyber(cele.clone());
                self.posledni_vyber = cele;
            }
        }
        if !sdilene().okno_otevreno.load(Ordering::SeqCst) {
            return;
        }
        let povrchy = if body.is_empty() { povrchy::povrchy_z_vyberu(&doc, &h) } else { Vec::new() };
        let (trasy_v, pohledy_v) = if body.is_empty() { crate::tra::prospektor::z_vyberu(&doc, &h) } else { Default::default() };
        let jine = if body.is_empty() && povrchy.is_empty() && trasy_v.is_empty() && pohledy_v.is_empty() { h.len() } else { 0 };
        // stejné objekty jako dosud (např. znovu vybrané po přestavbě povrchu)?
        let stejne = {
            let st = zamek(&sdilene().stav);
            st.vyber_body == body && st.vyber_povrchy == povrchy && st.vyber_trasy == trasy_v && st.vyber_pohledy == pohledy_v
        };
        let po_akci = self.posledni_akce.is_some_and(|t| t.elapsed() < Duration::from_secs(3));
        uprav_stav(|s| {
            s.vyber_body = body;
            s.vyber_povrchy = povrchy;
            s.vyber_jine = jine;
            s.vyber_trasy = trasy_v;
            s.vyber_pohledy = pohledy_v;
        });
        // strom neskáče, když jde jen o znovu vybrání po vlastní akci
        // (jinak by po Uložit styl odskočil z editoru stylu)
        if sledovat_vyber() && !(stejne || po_akci) {
            if let Some((skok, _)) = najdi_ve_strome(&doc, &h) {
                skoc(skok);
            }
        }
    }

    fn vyhodnot_zmeny(&mut self) {
        let ted = Instant::now();
        let hotove: Vec<u64> = self
            .cekajici
            .iter()
            .filter(|(tab, cas)| ted.duration_since(**cas) >= KLID && !self.bezi(**tab))
            .map(|(t, _)| *t)
            .collect();
        for tab in hotove {
            self.cekajici.remove(&tab);
            let okno = sdilene().okno_otevreno.load(Ordering::SeqCst) && Self::aktivni_tab() == Some(tab);
            let Some(mut k) = kanal(tab) else { continue };
            registruj_quad(&mut k);
            // Jeden snímek výkresu pro všechny kontroly; nový jen tehdy, když
            // některá kontrola výkres změnila (dřív 5–7 snímků po každé změně).
            let Ok(mut doc) = k.dokument() else { continue };
            let znovu = |k: &mut PresKanal, doc: &mut CadDocument, zmena: bool| {
                if zmena {
                    if let Ok(d) = k.dokument() {
                        *doc = d;
                    }
                }
            };
            // hladiny ze starší verze dřív, než je čte přepočet povrchů
            if crate::hladiny::ma_stare(&doc) {
                let ids: Vec<String> = povrchy::povrchy(&doc).into_iter().map(|z| z.id).collect();
                let z = crate::hladiny::prejmenuj_stare(&mut k, &doc, &ids);
                znovu(&mut k, &mut doc, z);
            }
            let z = self.hlidej_meritko(tab, &mut k, &doc);
            znovu(&mut k, &mut doc, z);
            let z = self.hlidej_body(tab, &mut k, &doc);
            znovu(&mut k, &mut doc, z);
            if crate::uchopy::zapnuto() {
                obnov_uchopy_s(&mut k, &doc, &mut self.uchopy_hash);
            }
            if nastaveni::akt().povrch_nevybirat && self.oznacene.insert(tab) && !povrchy::povrchy(&doc).is_empty() {
                // Označení drží OCS jen v paměti karty, po otevření výkresu se
                // nastavuje znovu. Bez skupiny by každý povrch byl samostatný
                // krok Zpět (Set Reference-Only); takhle je to jeden krok.
                k.zacatek_kroku(tr("Terén: povrchy jen pro zobrazení", "Terén: surfaces for display only"));
                oznac_povrchy(&mut k, &doc, true);
                k.konec_kroku();
            }
            let panel = crate::panel::otevren();
            if !okno && !panel && !self.ma_auto.get(&tab).copied().unwrap_or(true) {
                continue;
            }
            let z = self.auto_prepocet(tab, &mut k, &doc);
            znovu(&mut k, &mut doc, z);
            // panel Vlastnosti bodu: stav aktivního povrchu po změně výkresu
            if panel {
                k.panel(crate::panel::jen_povrch(&doc));
            }
            if okno {
                self.obnov_s(&doc);
            }
        }
    }

    /// Změnil uživatel měřítko ve stavovém řádku? Pak přepíše popisy.
    /// Vrací `true`, když výkres změnila.
    fn hlidej_meritko(&mut self, tab: u64, k: &mut PresKanal, doc: &CadDocument) -> bool {
        let ted = doc.header.current_annotation_scale.clone();
        let predtim = self.meritka.insert(tab, ted.clone());
        let zmena = predtim.is_some_and(|p| p != ted);
        if zmena && (!cogo::body(doc).is_empty() || !povrchy::povrchy(doc).is_empty()) {
            match po_zmene_meritka(k) {
                Ok(t) => k.info(&trf!("Terén: {}", "Terén: {}", t)),
                Err(e) => k.chyba(&trf!("Terén: {}", "Terén: {}", e)),
            }
            k.konec_kroku();
            return true;
        }
        false
    }

    /// Po přesunu, smazání nebo kopírování bodů srovná jejich značky a popisy.
    /// Vrací `true`, když výkres změnila.
    fn hlidej_body(&mut self, tab: u64, k: &mut PresKanal, doc: &CadDocument) -> bool {
        if cogo::presun_nosice(k, &doc) {
            k.konec_kroku();
            // nosiče skupin se přesunuly – další kontroly až nad novým snímkem
            return true;
        }
        let m = nastaveni::meritko(&doc);
        // posunutá značka nebo popis → posunout bod (popis)
        let (posuny, otisk) = cogo::posunuta_grafika(&doc, m, nastaveni::akt().posun_jen_popis);
        if !posuny.is_empty() {
            let videno = self.posunute.entry(tab).or_default();
            if otisk.iter().all(|o| videno.contains(o)) {
                // stejný posun už jednou proveden – nejspíš „Zpět“; nechat být
                return false;
            }
            if videno.len() > 20000 {
                videno.clear();
            }
            videno.extend(otisk);
            k.zpet(tr("Posun bodu", "Move point"));
            match cogo::proved_posuny(k, &doc, &posuny) {
                Ok(_) => k.zmeneno(),
                Err(e) => k.chyba(&trf!("Terén: posun bodu: {}", "Terén: move point: {}", e)),
            }
            k.konec_kroku();
            return true;
        }
        let n = cogo::nesoulad(&doc, m);
        if n.je_prazdny() || n.navic.len() + n.chybi.len() > 2000 {
            return false;
        }
        // stejný (nebo dílčí) nesoulad už jednou opraven – nejspíš „Zpět“
        let videno = self.opravene.entry(tab).or_default();
        let uz = n.navic.iter().all(|h| videno.0.contains(&h.value())) && n.chybi.iter().all(|b| videno.1.contains(&b.handle.value()));
        if uz {
            return false;
        }
        if videno.0.len() + videno.1.len() > 20000 {
            *videno = Default::default();
        }
        videno.0.extend(n.navic.iter().map(|h| h.value()));
        videno.1.extend(n.chybi.iter().map(|b| b.handle.value()));
        k.zpet(tr("Popisy bodů", "Point labels"));
        if let Err(e) = cogo::oprav_nesoulad(k, &doc, &n) {
            k.chyba(&trf!("Terén: popisy bodů: {}", "Terén: point labels: {}", e));
        }
        k.zmeneno();
        k.konec_kroku();
        true
    }

    /// Přepočítá zastaralé povrchy s automatickým přepočtem.
    /// Vrací `true`, když něco přepočítal.
    fn auto_prepocet(&mut self, tab: u64, k: &mut PresKanal, doc: &CadDocument) -> bool {
        let vse = povrchy::povrchy(doc);
        self.ma_auto.insert(tab, vse.iter().any(|z| z.auto));
        let mut zmena = false;
        // nové úpravy na propojeném nativním povrchu; každá jen jednou, aby
        // šlo převzetí vrátit krokem Zpět a hned se neopakovalo
        let nove = |z: &ZaznamPovrchu| crate::vazba::zmeny(doc, z).map_or(Vec::new(), |zm| zm.nove.into_iter().map(|n| n.0).collect::<Vec<_>>());
        let prevzit = |z: &ZaznamPovrchu| nove(z).iter().any(|g| !self.prevzate_z_ocs.contains(g));
        let zastarale: Vec<_> = vse.into_iter().filter(|z| z.auto).map(|z| (prevzit(&z), z)).filter(|(p, z)| *p || povrchy::zastaraly(doc, z)).collect();
        // režim „po dokončení úprav“ / pozastaveno: přepočítá se později
        if !zastarale.is_empty() && !crate::prepocet::smi() {
            crate::prepocet::odloz();
            return false;
        }
        let jediny = zastarale.len() == 1;
        for (prevzit, mut z) in zastarale {
            if prevzit {
                zmena = true;
                self.prevzate_z_ocs.extend(nove(&z));
                k.zpet(tr("Převzít úpravy z OCS", "Take over edits from OCS"));
                let snimek = if jediny { Ok(doc.clone()) } else { k.dokument() };
                match snimek.and_then(|d| crate::vazba::prevezmi_a_prestav(k, d, &mut z)) {
                    Ok(t) => k.info(&trf!("Terén: {}", "Terén: {}", t)),
                    Err(e) => k.chyba(&trf!("Terén: převzetí úprav „{}“: {}", "Terén: taking over edits of \"{}\": {}", z.jmeno, e)),
                }
                k.konec_kroku();
            } else {
                zmena = true;
                k.zpet(tr("Automatický přepočet povrchu", "Automatic surface recalculation"));
                // první (a obvykle jediný) přepočet nad už staženým snímkem
                let snimek = jediny.then(|| doc.clone());
                match povrchy::prestav_s(k, &mut z, snimek) {
                    Ok(r) => {
                        povrchy::vypis(k, &z, &r);
                        k.hotovo();
                    }
                    Err(e) => k.chyba(&trf!("Terén: automatický přepočet „{}“: {}", "Terén: automatic recalculation of \"{}\": {}", z.jmeno, e)),
                }
                k.konec_kroku();
            }
        }
        zmena
    }

    fn obnov(&mut self, k: &mut PresKanal) {
        let doc = match k.dokument() {
            Ok(d) => d,
            Err(e) => {
                uprav_stav(|s| {
                    s.pripojeno = false;
                    s.zprava = format!("{} {e}", nedostupny());
                });
                return;
            }
        };
        self.obnov_s(&doc);
    }

    /// Obnoví stav Prospektoru z už staženého snímku výkresu.
    fn obnov_s(&mut self, doc: &CadDocument) {
        let p = prehled(&doc);
        let trasy = crate::tra::prospektor::prehled(&doc);
        if let Some(tab) = Self::aktivni_tab() {
            self.ma_auto.insert(tab, p.povrchy.iter().any(|p| p.auto));
        }
        let cesta = doc.source_path.clone();
        let ro = styly::Rozlisovac::new(&doc);
        let styl_bodu: HashMap<Handle, (String, styly::Puvod)> = p
            .body
            .iter()
            .map(|b| {
                let (st, puvod) = ro.urci(&b.bod, &b.zdroj, &b.styl);
                (b.handle, (st.id, puvod))
            })
            .collect();
        let povrchy_ocs = crate::povrch_ocs::povrchy(doc);
        let body_ocs = cogo::body_ocs(doc);
        uprav_stav(|s| {
            s.povrchy_ocs = povrchy_ocs;
            s.body_ocs = body_ocs;
            s.styl_bodu = styl_bodu;
            s.povrchy = p.povrchy;
            s.trasy = trasy;
            s.body = p.body;
            s.skupiny = p.skupiny;
            s.zdroje = p.zdroje;
            s.dalsi_cislo = p.dalsi_cislo;
            s.styly_bodu = styly::styly_bodu(&doc);
            s.bloky = cogo::bloky_pro_znacky(&doc);
            s.styly_povrchu = styly::styly_povrchu(&doc);
            s.styly_profilu = styly::styly_profilu(&doc);
            // dřívější vestavěné styly jen tehdy, když je nějaká trasa používá
            let pouzite: Vec<String> = crate::tra::objekt::trasy(&doc).into_iter().map(|t| t.def.styl).collect();
            s.styly_tras = styly::styly_tras(&doc).into_iter().filter(|x| !trasy::trasa::je_skryty(&x.id) || pouzite.contains(&x.id)).collect();
            s.ulozene_styly = s
                .styly_bodu
                .iter()
                .map(|x| x.id.clone())
                .chain(s.styly_povrchu.iter().map(|x| x.id.clone()))
                .chain(s.styly_profilu.iter().map(|x| x.id.clone()))
                .chain(s.styly_tras.iter().map(|x| x.id.clone()))
                .filter(|id| styly::je_ulozeny(&doc, id))
                .collect();
            s.meritko = nastaveni::meritko(&doc);
            s.vykres = cesta.clone().unwrap_or_else(|| tr("nový výkres", "new drawing").into());
            s.slozka = cesta
                .as_deref()
                .and_then(|c| std::path::Path::new(c).parent().map(|p| p.display().to_string()))
                .unwrap_or_default();
            // hlášení o chybějícím kanálu už po připojení neplatí
            if s.zprava == bez_kanalu() || s.zprava == bez_prikazu() || s.zprava.starts_with(nedostupny()) {
                s.zprava.clear();
            }
            s.pripojeno = true;
        });
    }

    fn akce(&mut self, a: Akce) {
        crate::vykres::ladeni(&format!("akce: {}, aktivní karta {:?}", nazev_kroku(&a), Self::aktivni_tab())); // i18n:ne
        let Some(tab) = Self::aktivni_tab() else {
            uprav_stav(|s| s.zprava = bez_prikazu().into());
            return;
        };
        let Some(mut k) = kanal(tab) else {
            crate::vykres::ladeni(&format!("kanál: akce bez kanálu, aktivní karta {tab}, kanály {:?}", zamek(&sdilene().kanaly).keys().collect::<Vec<_>>())); // i18n:ne
            uprav_stav(|s| {
                s.pracuji = false;
                s.zprava = bez_kanalu().into();
            });
            return;
        };
        match a {
            Akce::Uchopy(zap) => {
                let zap = zap.unwrap_or(!crate::uchopy::zapnuto());
                crate::uchopy::ZAPNUTO.store(zap, Ordering::SeqCst);
                self.uchopy_hash = None;
                crate::uchopy::hlasit_znovu();
                if !zap {
                    crate::uchopy::zapomen(crate::uchopy::Sada::Body);
                }
                let n = obnov_uchopy(&mut k, &mut self.uchopy_hash);
                k.panel(HashMap::from([("uchopy".to_string(), DialogValue::Bool(zap))]));
                if zap {
                    k.info(&trf!("Terén: posun bodů úchopem zapnutý – táhněte kroužek na bodě (úchopů: {}). Vypnete tlačítkem Posun bodů.", "Terén: moving points by grip is on – drag the circle on a point (grips: {}). Turn it off with the Move points button.", n));
                } else {
                    k.info(tr("Terén: posun bodů úchopem vypnutý.", "Terén: moving points by grip is off."));
                }
                return;
            }
            Akce::Hlaseni(t) => {
                k.chyba(&t);
                return;
            }
            Akce::Navod(h, text) => {
                if !h.is_empty() {
                    k.vyber(h);
                }
                k.info(&text);
                uprav_stav(|s| s.zprava = text);
                return;
            }
            Akce::TrasaEditor(h) => {
                crate::tra::prospektor::PRACUJE.store(true, Ordering::SeqCst);
                let r = crate::tra::prospektor::otevri_editor(&mut k, h);
                crate::tra::prospektor::PRACUJE.store(false, Ordering::SeqCst);
                uprav_stav(|s| match r {
                    Ok(z) => s.zprava = z,
                    Err(e) => s.zprava = trf!("Chyba: {}", "Error: {}", e),
                });
                return;
            }
            a => self.akce_hlavni(k, a),
        }
    }

    fn akce_hlavni(&mut self, mut k: PresKanal, a: Akce) {
        uprav_stav(|s| s.pracuji = true);
        // příkaz OCS (LANDXMLIMPORT, CREATESURFACE…) si krok Zpět otevírá sám
        let prikaz_ocs = matches!(&a, Akce::NativniPovrch(_) | Akce::PrikazOcs(..)) || matches!(&a, Akce::NovyPovrch(n) if n.nativni);
        let drzet = !prikaz_ocs && !matches!(a, Akce::Obnovit | Akce::Nacti3D(_) | Akce::PodkladyPohledu(_) | Akce::Ukazat(..) | Akce::UkazatBody(_) | Akce::VyberZVykresu | Akce::BodyZVykresu(..));
        let (body, povrchy_id) = {
            let st = zamek(&sdilene().stav);
            (st.vyber_body.clone(), st.vyber_povrchy.clone())
        };
        if drzet {
            // PDMODE se nastavuje příkazem – ten by krok Zpět ukončil, proto
            // ještě před jeho otevřením (jen jednou, když je potřeba)
            if k.promenna("PDMODE").is_some_and(|m| (m - 1.0).abs() > 1e-9) {
                k.prikaz("PDMODE 1");
            }
            // všechny hrany sítě povrchu (viz dispatch v lib.rs)
            if crate::hrany_site_nastavit(k.promenna("VSEDGESMOOTH").map(ocs_plugin_api::host::HostSettingValue::Number)) {
                k.prikaz("VSEDGESMOOTH 0");
            }
            k.zacatek_kroku(nazev_kroku(&a));
        }
        // dlouhé akce: průběh ve stavovém řádku
        let prubeh = matches!(
            a,
            Akce::Import(_) | Akce::NovyPovrch(_) | Akce::NovyPovrchPas(..) | Akce::PovrchZeSkupiny(..) | Akce::Prepocitat(_) | Akce::NativniPovrch(_) | Akce::PrevzitUpravy(_)
        );
        if prubeh {
            k.stavovy_radek(Some(&format!("{}…", nazev_kroku(&a))));
        }
        crate::tra::prospektor::PRACUJE.store(true, Ordering::SeqCst);
        let vysledek = Self::proved(&mut k, a);
        if drzet {
            k.konec_kroku();
        }
        if prubeh {
            k.stavovy_radek(None);
        }
        crate::tra::prospektor::PRACUJE.store(false, Ordering::SeqCst);
        if let Err(e) = &vysledek {
            k.chyba(&trf!("Terén: {}", "Terén: {}", e));
        }
        if drzet {
            self.posledni_akce = Some(Instant::now());
            if k.vybrane().is_empty() {
                obnov_vyber(&mut k, &body, &povrchy_id);
            }
        }
        self.obnov(&mut k);
        uprav_stav(|s| {
            s.pracuji = false;
            match vysledek {
                Ok(Some(z)) => s.zprava = z,
                Ok(None) => {}
                Err(e) => s.zprava = trf!("Chyba: {}", "Error: {}", e),
            }
        });
    }

    fn zaznam(k: &mut dyn Vykres, id: &str) -> Result<(ZaznamPovrchu, CadDocument), String> {
        let doc = k.dokument()?;
        let z = povrchy::povrchy(&doc).into_iter().find(|z| z.id == id).ok_or(tr("povrch už ve výkrese není", "the surface is no longer in the drawing"))?;
        Ok((z, doc))
    }

    fn prestav(k: &mut dyn Vykres, z: &mut ZaznamPovrchu, popis: &str) -> Vysledek {
        k.zpet(popis);
        let r = povrchy::prestav(k, z)?;
        povrchy::vypis(k, z, &r);
        k.hotovo();
        Ok(Some(trf!("„{}“ přepočítán ({} trojúhelníků)", "\"{}\" recalculated ({} triangles)", z.jmeno, r.povrch.statistika().pocet_trojuhelniku)))
    }

    fn proved(k: &mut dyn Vykres, a: Akce) -> Vysledek {
        match a {
            Akce::Obnovit | Akce::Odlozena(..) => Ok(None),
            Akce::Aktivovat(id) => {
                let (z, _) = Self::zaznam(k, &id)?;
                povrchy::nastav_aktivni(&id);
                Ok(Some(trf!("Aktivní povrch: „{}“", "Active surface: \"{}\"", z.jmeno)))
            }
            Akce::Nastav(idy, zmena) => {
                let mut zpravy = Vec::new();
                for id in &idy {
                    let (mut z, _) = Self::zaznam(k, id)?;
                    let prepocitat = match zmena.clone() {
                        Zmena::Jmeno(j) => {
                            let j = j.trim().to_string();
                            if j.is_empty() {
                                return Err(tr("jméno nesmí být prázdné", "the name must not be empty").into());
                            }
                            z.jmeno = j;
                            false
                        }
                        Zmena::Auto(a) => {
                            z.auto = a;
                            false
                        }
                        Zmena::Styl(s) => {
                            z.styl = s;
                            true
                        }
                        Zmena::Interval(i, h) => {
                            z.interval = i;
                            z.hlavni = h;
                            true
                        }
                        Zmena::Hrana(h) => {
                            z.max_hrana = h;
                            true
                        }
                        Zmena::Kody(t) => {
                            z.vyloucene_kody = teren::skupiny::kody_z_textu(&t);
                            true
                        }
                    };
                    if prepocitat {
                        if let Some(t) = Self::prestav(k, &mut z, tr("Nastavení povrchu", "Surface settings"))? {
                            zpravy.push(t);
                        }
                    } else {
                        k.zpet(tr("Nastavení povrchu", "Surface settings"));
                        if !povrchy::uloz_zaznam(k, &z) {
                            return Err(tr("nastavení se nepodařilo uložit", "the settings could not be saved").into());
                        }
                        k.hotovo();
                        zpravy.push(trf!("„{}“ uložen", "\"{}\" saved", z.jmeno));
                    }
                }
                Ok(Some(zpravy.join("; ")))
            }
            Akce::Prepocitat(idy) => {
                let mut zpravy = Vec::new();
                for id in &idy {
                    let (mut z, _) = Self::zaznam(k, id)?;
                    if let Some(t) = Self::prestav(k, &mut z, tr("Přepočítat povrch", "Recalculate surface"))? {
                        zpravy.push(t);
                    }
                }
                Ok(Some(zpravy.join("; ")))
            }
            Akce::Smazat(id) => {
                let (z, doc) = Self::zaznam(k, &id)?;
                k.zpet(tr("Smazat povrch", "Delete surface"));
                povrchy::smaz(k, &doc, &z)?;
                k.hotovo();
                Ok(Some(trf!("Povrch „{}“ smazán", "Surface \"{}\" deleted", z.jmeno)))
            }
            Akce::OdebratPolozku(id, h) => {
                let (mut z, doc) = Self::zaznam(k, &id)?;
                k.zpet(tr("Odebrat z povrchu", "Remove from surface"));
                if let Some(e) = povrchy::odeber_objekt(&doc, h, &id) {
                    k.transakce(tr("Odebrat objekt z povrchu", "Remove object from surface"), vec![e])?;
                } else {
                    let e = doc.model_space_entities().find(|e| e.common().handle == h).ok_or(tr("čára už ve výkrese není", "the line is no longer in the drawing"))?;
                    if !k.uprav(povrchy::uvolni_caru(e.clone())) {
                        return Err(tr("čáru se nepodařilo upravit", "the line could not be modified").into());
                    }
                }
                z.vypnute.retain(|x| *x != h);
                Self::prestav(k, &mut z, tr("Odebrat z povrchu", "Remove from surface"))
            }
            Akce::PolozkaZapnout(id, h, zap) => {
                let (mut z, _) = Self::zaznam(k, &id)?;
                z.vypnute.retain(|x| *x != h);
                if !zap {
                    z.vypnute.push(h);
                }
                Self::prestav(k, &mut z, if zap { tr("Zapnout položku povrchu", "Enable surface item") } else { tr("Vypnout položku povrchu", "Disable surface item") })
            }
            Akce::UpravaZapnout(id, i, zap) => {
                let (mut z, doc) = Self::zaznam(k, &id)?;
                Self::prevezmi_znacky(k, &doc, &mut z);
                let u = z.upravy.get_mut(i).ok_or(tr("úprava neexistuje", "the edit does not exist"))?;
                u.zapnuto = zap;
                Self::prestav(k, &mut z, tr("Úprava povrchu", "Surface edit"))
            }
            Akce::UpravaSmazat(id, i) => {
                let (mut z, doc) = Self::zaznam(k, &id)?;
                Self::prevezmi_znacky(k, &doc, &mut z);
                if i >= z.upravy.len() {
                    return Err(tr("úprava neexistuje", "the edit does not exist").into());
                }
                z.upravy.remove(i);
                Self::prestav(k, &mut z, tr("Smazat úpravu povrchu", "Delete surface edit"))
            }
            Akce::UpravitPovrch(id, e) => {
                let (mut z, doc) = Self::zaznam(k, &id)?;
                Self::prevezmi_znacky(k, &doc, &mut z);
                z.upravy.extend(e.into_iter().map(|e| Uprava { e, zapnuto: true, ocs: None }));
                Self::prestav(k, &mut z, tr("Upravit povrch", "Edit surface"))
            }
            Akce::UpravyZkratit(id, n) => {
                let (mut z, doc) = Self::zaznam(k, &id)?;
                Self::prevezmi_znacky(k, &doc, &mut z);
                z.upravy.truncate(n);
                Self::prestav(k, &mut z, tr("Vrátit úpravu povrchu", "Undo surface edit"))
            }
            Akce::Plosina(n) => {
                let mut z = povrchy::zapis_plosinu(k, &n)?;
                Self::prestav(k, &mut z, tr("Nová plošina", "New platform"))
            }
            Akce::UpravySmazat(id) => {
                let (mut z, doc) = Self::zaznam(k, &id)?;
                Self::prevezmi_znacky(k, &doc, &mut z);
                z.upravy.clear();
                Self::prestav(k, &mut z, tr("Zrušit úpravy povrchu", "Undo surface edits"))
            }
            Akce::SkupinaVPovrchu(id, skupina, stav) => {
                let (mut z, _) = Self::zaznam(k, &id)?;
                match stav {
                    None => z.skupiny.retain(|g| !g.id.eq_ignore_ascii_case(&skupina)),
                    Some(zap) => match z.skupiny.iter_mut().find(|g| g.id.eq_ignore_ascii_case(&skupina)) {
                        Some(g) => g.zapnuto = zap,
                        None => z.skupiny.push(SkupinaVPovrchu { id: skupina, zapnuto: zap }),
                    },
                }
                Self::prestav(k, &mut z, tr("Skupiny bodů povrchu", "Surface point groups"))
            }
            Akce::PridatObjekty(id, typ, hrany) => {
                let (mut z, doc) = Self::zaznam(k, &id)?;
                let vyber = k.vybrane();
                if vyber.is_empty() {
                    return Err(trf!("nejdřív ve výkrese vyberte {} pro povrch „{}“", "first select {} for surface \"{}\" in the drawing", typ.mnozne(), z.jmeno));
                }
                let p = povrchy::pridej_objekty(&doc, &vyber, &id, typ, hrany);
                let mut info = trf!("přidáno {} ({})", "added {} ({})", p.pridano, typ.mnozne());
                if p.uz_bylo > 0 {
                    info.push_str(&trf!(", {} už v povrchu bylo", ", {} were already in the surface", p.uz_bylo));
                }
                if p.jineho_typu > 0 {
                    info.push_str(&trf!(", {} vybraných objektů je jiného typu", ", {} selected objects are of another type", p.jineho_typu));
                }
                if p.obsazene > 0 {
                    info.push_str(&trf!(", {} objektů patří k povrchu jinak (spojnice…)", ", {} objects belong to the surface otherwise (breaklines…)", p.obsazene));
                }
                if p.pridano == 0 {
                    return Ok(Some(trf!("Objekty výkresu: {}", "Drawing objects: {}", info)));
                }
                povrchy::zajisti_hladinu(k, &doc, &z.hladiny().povrch, 7);
                k.transakce(tr("Přidat objekty do povrchu", "Add objects to surface"), p.upravit)?;
                let r = Self::prestav(k, &mut z, tr("Přepočítat povrch", "Recalculate surface"))?;
                Ok(Some(trf!("Objekty výkresu: {}. {}", "Drawing objects: {}. {}", info, r.unwrap_or_default())))
            }
            Akce::UkazatBody(h) => {
                let doc = k.dokument()?;
                let body: Vec<_> = cogo::body(&doc).into_iter().filter(|b| h.contains(&b.handle)).collect();
                if body.is_empty() {
                    return Ok(None);
                }
                let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
                for b in &body {
                    x0 = x0.min(b.bod.x);
                    x1 = x1.max(b.bod.x);
                    y0 = y0.min(b.bod.y);
                    y1 = y1.max(b.bod.y);
                }
                let r = ((x1 - x0).max(y1 - y0) / 2.0).max(5.0) * 1.4;
                let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
                let _ = k.prikaz(&format!("ZOOM W {},{} {},{}", cx - r, cy - r, cx + r, cy + r));
                Ok(None)
            }
            Akce::BodyPanel(h, cislo, z, kod, styl) => {
                let doc = k.dokument()?;
                let zmeny: Vec<cogo::ZmenaBodu> = cogo::body(&doc)
                    .into_iter()
                    .filter(|b| h.contains(&b.handle))
                    .map(|bv| {
                        let mut b = bv.bod.clone();
                        if let Some(c) = &cislo {
                            b.cislo = c.clone();
                        }
                        if let Some(z) = z {
                            b.z = z;
                        }
                        if let Some(kod) = &kod {
                            b.popis = kod.clone();
                        }
                        let st = styl.clone().unwrap_or_else(|| bv.styl.clone());
                        (bv, b, st)
                    })
                    .collect();
                let n = cogo::uprav_body(k, &doc, &zmeny, tr("Upravit body", "Edit points"))?;
                k.hotovo();
                Ok(Some(trf!("Upraveno bodů: {}", "Points edited: {}", n)))
            }
            Akce::Uchopy(_) | Akce::Hlaseni(_) | Akce::Navod(..) | Akce::TrasaEditor(_) => Ok(None),
            Akce::TrasaNastav(h, j, p, s) => crate::tra::prospektor::nastav(k, h, &j, p, &s).map(|z| (!z.is_empty()).then_some(z)),
            Akce::TrasaSmazat(h) => crate::tra::prospektor::smaz_trasu(k, h).map(Some),
            Akce::PohledSmazat(h) => crate::tra::prospektor::smaz_pohled(k, h).map(Some),
            Akce::PohledyPrekreslit(h) => crate::tra::prospektor::prekresli(k, h).map(Some),
            Akce::PohledUpravit(h, d) => crate::tra::prospektor::uprav_pohled(k, h, &d).map(Some),
            Akce::UlozStylProfilu(st) => {
                let mut st = *st;
                let doc = k.dokument()?;
                st.jmeno = st.jmeno.trim().to_string();
                if st.jmeno.is_empty() {
                    return Err(tr("jméno stylu nesmí být prázdné", "the style name must not be empty").into());
                }
                if st.id.is_empty() {
                    st.id = styly::volne_id(&doc, &st.jmeno);
                }
                k.zpet(tr("Styl profilu", "Profile style"));
                styly::uloz_styl_profilu(k, &doc, &st)?;
                k.hotovo();
                let z = crate::tra::prospektor::prekresli(k, None)?;
                skoc(Skok::StylProfilu(st.id.clone()));
                Ok(Some(trf!("Styl profilu „{}“ uložen. {}", "Profile style “{}” saved. {}", st.jmeno, z)))
            }
            Akce::UlozStylTrasy(st) => {
                let mut st = *st;
                let doc = k.dokument()?;
                st.nazev = st.nazev.trim().to_string();
                st.rodic = None;
                if st.nazev.is_empty() {
                    return Err(tr("jméno stylu nesmí být prázdné", "the style name must not be empty").into());
                }
                if st.id.is_empty() {
                    st.id = styly::volne_id(&doc, &st.nazev);
                }
                k.zpet(tr("Styl trasy", "Alignment style"));
                styly::uloz_styl_trasy(k, &doc, &st)?;
                k.hotovo();
                let z = crate::tra::prospektor::prekresli_trasy_stylu(k, &st.id, None)?;
                skoc(Skok::StylTrasy(st.id.clone()));
                Ok(Some(trf!("Styl trasy „{}“ uložen. {}", "Alignment style \"{}\" saved. {}", crate::lang::tr_dyn(&st.nazev), z)))
            }
            Akce::SmazStylTrasy(id) => {
                let doc = k.dokument()?;
                k.zpet(tr("Styl trasy", "Alignment style"));
                styly::smaz_styl(k, &doc, &id);
                k.hotovo();
                let nahrada = (!trasy::trasa::je_vestaveny(&id)).then_some(trasy::trasa::STYL_ZAKLAD);
                let z = crate::tra::prospektor::prekresli_trasy_stylu(k, &id, nahrada)?;
                skoc(Skok::StylyTras);
                Ok(Some(z))
            }
            Akce::SmazStylProfilu(id) => {
                let doc = k.dokument()?;
                k.zpet(tr("Styl profilu", "Profile style"));
                styly::smaz_styl(k, &doc, &id);
                k.hotovo();
                let z = crate::tra::prospektor::prekresli(k, None)?;
                skoc(Skok::StylyProfilu);
                Ok(Some(z))
            }
            Akce::Ukazat(stred, r, handly) => {
                let r = (r * 1.4).max(15.0);
                let _ = k.prikaz(&format!(
                    "ZOOM W {},{} {},{}",
                    stred[0] - r,
                    stred[1] - r,
                    stred[0] + r,
                    stred[1] + r
                ));
                if !handly.is_empty() {
                    k.vyber(handly);
                }
                Ok(None)
            }
            Akce::Kontrola => kontrola(k).map(Some),
            Akce::VyloucitBod(x, y) => {
                let doc = k.dokument()?;
                let mut z = povrchy::aktivni(&doc)?;
                Self::prevezmi_znacky(k, &doc, &mut z);
                z.upravy.push(Uprava { e: teren::povrch::Editace::OdebratBod([x, y]), zapnuto: true, ocs: None });
                Self::prestav(k, &mut z, tr("Odebrat bod z povrchu", "Remove point from surface"))
            }

            // ── body ──
            Akce::BodUpravit(h, novy) => {
                let doc = k.dokument()?;
                let vse = cogo::body(&doc);
                let bv = vse.iter().find(|b| b.handle == h).ok_or(tr("bod už ve výkrese není", "the point is no longer in the drawing"))?.clone();
                let mut novy = novy;
                if !novy.x.is_finite() || !novy.y.is_finite() {
                    novy.x = bv.bod.x;
                    novy.y = bv.bod.y;
                }
                let mut zprava = trf!("Bod {} upraven", "Point {} modified", novy.cislo);
                if novy.cislo != bv.bod.cislo
                    && !novy.cislo.is_empty()
                    && vse.iter().any(|b| b.handle != h && b.bod.cislo.eq_ignore_ascii_case(&novy.cislo))
                {
                    zprava.push_str(tr(" – pozor, číslo už má jiný bod", " – warning, another point already has this number"));
                }
                let styl = bv.styl.clone();
                cogo::uprav_body(k, &doc, &[(bv, novy, styl)], tr("Upravit bod", "Edit point"))?;
                k.hotovo();
                Ok(Some(zprava))
            }
            Akce::BodyHromadne(h, vyska, kod) => {
                let doc = k.dokument()?;
                let zmeny: Vec<cogo::ZmenaBodu> = cogo::body(&doc)
                    .into_iter()
                    .filter(|b| h.contains(&b.handle))
                    .map(|bv| {
                        let mut b = bv.bod.clone();
                        match vyska {
                            Some((z, true)) => b.z += z,
                            Some((z, false)) => b.z = z,
                            None => {}
                        }
                        if let Some(kod) = &kod {
                            b.popis = kod.clone();
                        }
                        let styl = bv.styl.clone();
                        (bv, b, styl)
                    })
                    .collect();
                let n = cogo::uprav_body(k, &doc, &zmeny, tr("Upravit body", "Edit points"))?;
                k.hotovo();
                Ok(Some(trf!("Upraveno bodů: {}", "Points edited: {}", n)))
            }
            Akce::PopisyNaMisto(h) => {
                let doc = k.dokument()?;
                let zmeny: Vec<cogo::ZmenaBodu> = cogo::body(&doc)
                    .into_iter()
                    .filter(|b| h.contains(&b.handle) && b.posun.is_some())
                    .map(|mut bv| {
                        bv.posun = None;
                        let (b, styl) = (bv.bod.clone(), bv.styl.clone());
                        (bv, b, styl)
                    })
                    .collect();
                let n = cogo::uprav_body(k, &doc, &zmeny, tr("Popisy na místo", "Reset labels"))?;
                k.hotovo();
                Ok(Some(trf!("Popisy vráceny na místo: {}", "Labels reset: {}", n)))
            }
            Akce::BodySmazat(h) => {
                let doc = k.dokument()?;
                let body: Vec<BodVykresu> = cogo::body(&doc).into_iter().filter(|b| h.contains(&b.handle)).collect();
                k.zpet(tr("Smazat body", "Delete points"));
                let n = cogo::smaz_body(k, &doc, &body);
                k.hotovo();
                Ok(Some(trf!("Smazáno bodů: {}", "Points deleted: {}", n)))
            }
            Akce::BodyPrecislovat(h, od, krok) => {
                let doc = k.dokument()?;
                let vse = cogo::body(&doc);
                let mut zmeny = Vec::new();
                for (i, handle) in h.iter().enumerate() {
                    if let Some(bv) = vse.iter().find(|b| b.handle == *handle) {
                        let mut b = bv.bod.clone();
                        b.cislo = (od + i as u64 * krok.max(1)).to_string();
                        zmeny.push((bv.clone(), b, bv.styl.clone()));
                    }
                }
                let nova: Vec<&str> = zmeny.iter().map(|(_, b, _)| b.cislo.as_str()).collect();
                let kolize = vse.iter().filter(|b| !h.contains(&b.handle) && nova.contains(&b.bod.cislo.as_str())).count();
                cogo::uprav_body(k, &doc, &zmeny, tr("Přečíslovat body", "Renumber points"))?;
                k.hotovo();
                let mut t = trf!("Přečíslováno bodů: {} (od {}, krok {})", "Points renumbered: {} (from {}, step {})", zmeny.len(), od, krok);
                if kolize > 0 {
                    t.push_str(&trf!(" – pozor, {} jiných bodů má stejné číslo", " – warning, {} other points have the same number", kolize));
                }
                Ok(Some(t))
            }
            Akce::ObnovitPopisy => {
                let doc = k.dokument()?;
                k.zpet(tr("Obnovit popisy bodů", "Refresh point labels"));
                let n = cogo::obnov_grafiku(k, &doc)?;
                k.hotovo();
                Ok(Some(trf!("Popisy {} bodů vytvořeny znovu", "Labels of {} points created again", n)))
            }
            Akce::VyberZVykresu => {
                let vyber = k.vybrane();
                if vyber.is_empty() {
                    return Ok(Some(tr("Ve výkrese není nic vybráno", "Nothing is selected in the drawing").into()));
                }
                let doc = k.dokument()?;
                Ok(Some(match najdi_ve_strome(&doc, &vyber) {
                    Some((s, t)) => {
                        skoc(s);
                        t
                    }
                    None => tr("Vybrané objekty nepatří k žádnému bodu ani povrchu", "The selected objects belong to no point or surface").into(),
                }))
            }

            // ── styly ──
            Akce::StylBodu(h, styl) => {
                let doc = k.dokument()?;
                let zmeny: Vec<cogo::ZmenaBodu> = cogo::body(&doc)
                    .into_iter()
                    .filter(|b| h.contains(&b.handle))
                    .map(|b| {
                        let novy = b.bod.clone();
                        (b, novy, styl.clone())
                    })
                    .collect();
                let n = cogo::uprav_body(k, &doc, &zmeny, tr("Styl bodů", "Point style"))?;
                k.hotovo();
                let jmeno = if styl.is_empty() {
                    tr("podle skupiny / kódu", "by group / code").to_string()
                } else {
                    styly::styly_bodu(&doc).into_iter().find(|s| s.id == styl).map_or(styl.clone(), |s| format!("„{}“", s.jmeno))
                };
                Ok(Some(trf!("Styl {} nastaven {} bodům", "Style {} set for {} points", jmeno, n)))
            }
            Akce::UlozStylBodu(mut st) => {
                let doc = k.dokument()?;
                st.jmeno = st.jmeno.trim().to_string();
                if st.jmeno.is_empty() {
                    return Err(tr("jméno stylu nesmí být prázdné", "the style name must not be empty").into());
                }
                if st.id.is_empty() {
                    st.id = styly::volne_id(&doc, &st.jmeno);
                }
                k.zpet(tr("Styl bodů", "Point style"));
                styly::uloz_styl_bodu(k, &doc, &st)?;
                let doc = k.dokument()?;
                let n = cogo::obnov_grafiku(k, &doc)?;
                k.hotovo();
                skoc(Skok::StylBodu(st.id.clone()));
                Ok(Some(trf!("Styl „{}“ uložen, překresleno {} bodů", "Style \"{}\" saved, {} points redrawn", st.jmeno, n)))
            }
            Akce::UlozStylPovrchu(mut st) => {
                let doc = k.dokument()?;
                st.jmeno = st.jmeno.trim().to_string();
                if st.jmeno.is_empty() {
                    return Err(tr("jméno stylu nesmí být prázdné", "the style name must not be empty").into());
                }
                if st.id.is_empty() {
                    st.id = styly::volne_id(&doc, &st.jmeno);
                }
                if let Some((i, h)) = st.interval {
                    if !(i > 0.0 && h >= i) {
                        return Err(tr("krok vrstevnic musí být kladný a hlavní krok aspoň jako vedlejší", "the contour interval must be positive and the major interval at least the minor one").into());
                    }
                }
                k.zpet(tr("Styl povrchu", "Surface style"));
                styly::uloz_styl_povrchu(k, &doc, &st)?;
                let mut zpravy = vec![trf!("Styl „{}“ uložen", "Style \"{}\" saved", st.jmeno)];
                for mut z in povrchy::povrchy(&doc).into_iter().filter(|z| z.styl.eq_ignore_ascii_case(&st.id)) {
                    if let Some(t) = Self::prestav(k, &mut z, tr("Styl povrchu", "Surface style"))? {
                        zpravy.push(t);
                    }
                }
                k.hotovo();
                skoc(Skok::StylPovrchu(st.id.clone()));
                Ok(Some(zpravy.join("; ")))
            }
            Akce::SmazStyl(id) => {
                let doc = k.dokument()?;
                let vestaveny = StylBodu::vestavene().iter().any(|s| s.id == id) || StylPovrchu::vestavene().iter().any(|s| s.id == id);
                if !vestaveny {
                    let povrch = povrchy::povrchy(&doc).into_iter().find(|z| z.styl.eq_ignore_ascii_case(&id));
                    if let Some(z) = povrch {
                        return Err(trf!("styl používá povrch „{}“", "the style is used by surface \"{}\"", z.jmeno));
                    }
                    if let Some(g) = cogo::ulozene_skupiny(&doc).into_iter().find(|(_, g)| g.styl.eq_ignore_ascii_case(&id)) {
                        return Err(trf!("styl používá skupina „{}“", "the style is used by group \"{}\"", g.1.jmeno));
                    }
                    if cogo::body(&doc).iter().any(|b| b.styl.eq_ignore_ascii_case(&id)) {
                        return Err(tr("styl mají nastavený některé body", "some points have the style set").into());
                    }
                }
                k.zpet(tr("Smazat styl", "Delete style"));
                if !styly::smaz_styl(k, &doc, &id) {
                    return Err(tr("styl ve výkrese není uložený", "the style is not saved in the drawing").into());
                }
                // překreslit, co styl používalo
                let doc = k.dokument()?;
                cogo::obnov_grafiku(k, &doc)?;
                for mut z in povrchy::povrchy(&doc).into_iter().filter(|z| z.styl.eq_ignore_ascii_case(&id)) {
                    Self::prestav(k, &mut z, tr("Styl povrchu", "Surface style"))?;
                }
                k.hotovo();
                Ok(Some(if vestaveny { tr("Styl vrácen k původnímu nastavení", "Style restored to the original settings").into() } else { tr("Styl smazán", "Style deleted").into() }))
            }
            Akce::SablonaUloz => {
                let doc = k.dokument()?;
                let (cesta, n) = styly::uloz_sablonu(&doc)?;
                Ok(Some(trf!("Šablona uložena ({} stylů): {}", "Template saved ({} styles): {}", n, cesta)))
            }
            Akce::SablonaNacti => {
                let doc = k.dokument()?;
                k.zpet(tr("Načíst šablonu stylů", "Load style template"));
                let n = styly::nacti_sablonu(k, &doc)?;
                let doc = k.dokument()?;
                cogo::obnov_grafiku(k, &doc)?;
                let mut prepocteno = 0;
                for mut z in povrchy::povrchy(&doc) {
                    if povrchy::zastaraly(&doc, &z) && Self::prestav(k, &mut z, tr("Styl povrchu", "Surface style")).is_ok() {
                        prepocteno += 1;
                    }
                }
                k.hotovo();
                Ok(Some(trf!("Ze šablony načteno {} stylů, přepočteno povrchů: {}", "{} styles loaded from the template, surfaces recalculated: {}", n, prepocteno)))
            }
            Akce::Import(n) => crate::import::proved_import(k, *n).map(Some),
            Akce::BodyZVykresu(hladina, vyber, tol) => crate::import::priprav_z_vykresu(k, hladina.as_deref(), vyber, tol).map(Some),
            Akce::Meritko(m) => {
                crate::zmen_meritko_v(k, m);
                Ok(Some(trf!("Měřítko 1:{}", "Scale 1:{}", m)))
            }
            Akce::NovyPovrchPas(zaklad, jmeno, body) => {
                let vyber = k.vybrane();
                crate::novy_povrch_v(k, &vyber, &zaklad, &jmeno, body);
                Ok(None)
            }
            Akce::PripravVykres => {
                k.zpet(tr("Připravit výkres ze šablony", "Prepare the drawing from the template"));
                cogo::priprav_vykres(k)?;
                let mut co = vec![tr("hladiny Terénu", "Terén layers").to_string(), tr("značka bodu podle stylu (PDMODE 1)", "point marker by style (PDMODE 1)").to_string()];
                if let Some(m) = styly::meritko_sablony() {
                    crate::zmen_meritko_v(k, m);
                    co.push(trf!("měřítko 1:{}", "scale 1:{}", m));
                }
                if styly::sablona_existuje() {
                    let doc = k.dokument()?;
                    let n = styly::nacti_sablonu(k, &doc)?;
                    co.push(trf!("{} stylů ze šablony", "{} styles from the template", n));
                    let doc = k.dokument()?;
                    if !cogo::body(&doc).is_empty() {
                        cogo::obnov_grafiku(k, &doc)?;
                    }
                }
                k.hotovo();
                k.info(&trf!("Terén: výkres připraven – {}", "Terén: drawing prepared – {}", co.join(", ")));
                Ok(Some(trf!("Výkres připraven: {}", "Drawing prepared: {}", co.join(", "))))
            }
            Akce::SrovnatBody(jen_zjistit) => {
                let doc = k.dokument()?;
                let n = cogo::nesoulad(&doc, nastaveni::meritko(&doc));
                if n.je_prazdny() {
                    return Ok(Some(trf!("Popisy bodů jsou v pořádku (bodů {})", "Point labels are fine (points {})", cogo::body(&doc).len())));
                }
                if jen_zjistit {
                    return Ok(Some(trf!("Nesoulad: grafika navíc {}, body bez grafiky {}", "Mismatch: extra graphics {}, points without graphics {}", n.navic.len(), n.chybi.len())));
                }
                k.zpet(tr("Popisy bodů", "Point labels"));
                cogo::oprav_nesoulad(k, &doc, &n)?;
                k.hotovo();
                Ok(Some(trf!("Odstraněno {} objektů grafiky, dokresleno {} bodů", "Removed {} graphic objects, drew {} points", n.navic.len(), n.chybi.len())))
            }
            Akce::PodkladyPohledu(id) => {
                let doc = k.dokument()?;
                let p = crate::tra::pohled::pohledy(&doc).into_iter().find(|p| p.def.id == id).ok_or_else(|| trf!("pohled {} už ve výkrese není", "view {} is no longer in the drawing", id))?;
                let styly = styly::styly_profilu(&doc);
                let ef = trasy::pohled::efektivni(&p.def, &styly);
                let vysledek = crate::tra::pohled::podklady(&doc, &ef, None, true);
                uprav_stav(|s| s.podklady = Some(Arc::new(PodkladyEditoru { pohled: id.clone(), def: p.def.clone(), vysledek })));
                Ok(None)
            }
            Akce::Nacti3D(idy) => {
                let doc = k.dokument()?;
                let vse = povrchy::povrchy(&doc);
                let mut site = Vec::new();
                let mut pocatek = None;
                for id in &idy {
                    if let Some(z) = vse.iter().find(|z| &z.id == id) {
                        let s = sit3d(&doc, z, pocatek)?;
                        pocatek = Some(s.pocatek);
                        site.push(s);
                    }
                }
                let n: usize = site.iter().map(|s| s.troj.len()).sum();
                uprav_stav(|s| s.site3d = Arc::new(site));
                Ok(Some(trf!("Prohlížeč: {} trojúhelníků", "Viewer: {} triangles", n)))
            }
            Akce::PovrchyNevybirat(ano) => {
                nastaveni::zmen(|n| n.povrch_nevybirat = ano);
                let doc = k.dokument()?;
                let n = oznac_povrchy(k, &doc, ano);
                Ok(Some(if ano {
                    trf!("Povrchy ({}) nejdou vybrat kliknutím – klik projde na body pod nimi", "Surfaces ({}) cannot be selected by clicking – a click passes to the points under them", n)
                } else {
                    trf!("Povrchy ({}) jdou znovu vybrat kliknutím", "Surfaces ({}) can be selected by clicking again", n)
                }))
            }
            Akce::SmazatKontrolu => {
                let doc = k.dokument()?;
                let h: Vec<Handle> = doc
                    .model_space_entities()
                    .filter(|e| e.common().layer.eq_ignore_ascii_case(H_KONTROLA))
                    .map(|e| e.common().handle)
                    .collect();
                k.zpet(tr("Smazat značky kontroly", "Delete check marks"));
                let n = cogo::smaz_objekty(k, h);
                k.hotovo();
                uprav_stav(|s| s.kontrola = None);
                Ok(Some(trf!("Smazáno {} značek kontroly", "Deleted {} check marks", n)))
            }

            // ── skupiny ──
            Akce::SkupinaUlozit(mut s) => {
                let doc = k.dokument()?;
                s.jmeno = s.jmeno.trim().to_string();
                if s.jmeno.is_empty() {
                    return Err(tr("jméno skupiny nesmí být prázdné", "the group name must not be empty").into());
                }
                if s.id.is_empty() {
                    s.id = cogo::volne_id_skupiny(&doc, &s.jmeno);
                }
                let stary_styl = cogo::najdi_skupinu(&doc, &s.id).map(|g| g.styl).unwrap_or_default();
                k.zpet(tr("Skupina bodů", "Point group"));
                cogo::uloz_skupinu(k, &doc, &s)?;
                if stary_styl != s.styl {
                    let doc = k.dokument()?;
                    cogo::obnov_grafiku(k, &doc)?;
                }
                k.hotovo();
                skoc(Skok::Skupina(s.id.clone()));
                Ok(Some(trf!("Skupina „{}“ uložena", "Group \"{}\" saved", s.jmeno)))
            }
            Akce::SkupinaNova(h) => {
                let doc = k.dokument()?;
                let jmeno = cogo::volne_jmeno_skupiny(&doc, tr("Nová skupina", "New group"));
                let mut s = SkupinaBodu { id: cogo::volne_id_skupiny(&doc, &jmeno), jmeno, ..Default::default() };
                let cisla: Vec<String> =
                    cogo::body(&doc).into_iter().filter(|b| h.contains(&b.handle)).map(|b| b.bod.cislo).collect();
                let mut sez = SeznamCisel::default();
                sez.pridej(&cisla);
                s.cisla = sez.text();
                k.zpet(tr("Nová skupina bodů", "New point group"));
                cogo::uloz_skupinu(k, &doc, &s)?;
                k.hotovo();
                skoc(Skok::Skupina(s.id.clone()));
                Ok(Some(trf!("Skupina „{}“ vytvořena ({} bodů)", "Group \"{}\" created ({} points)", s.jmeno, cisla.len())))
            }
            Akce::SkupinaSmazat(id) => {
                let doc = k.dokument()?;
                let pouzita: Vec<String> = povrchy::povrchy(&doc)
                    .into_iter()
                    .filter(|z| z.skupiny.iter().any(|g| g.id.eq_ignore_ascii_case(&id)))
                    .map(|z| z.jmeno)
                    .collect();
                if !pouzita.is_empty() {
                    return Err(trf!("skupinu používá povrch {} – nejdřív ji z povrchu odeberte", "the group is used by surface {} – remove it from the surface first", pouzita.join(", ")));
                }
                k.zpet(tr("Smazat skupinu bodů", "Delete point group"));
                cogo::smaz_skupinu(k, &doc, &id)?;
                k.hotovo();
                Ok(Some(tr("Skupina smazána (body zůstaly)", "Group deleted (points remain)").into()))
            }
            Akce::SkupinaBody(id, h, pridat) => {
                let doc = k.dokument()?;
                Self::skupina_body(k, &doc, &id, &h, pridat)
            }
            Akce::SkupinaVyberVykresu(id, pridat) => {
                let vyber = k.vybrane();
                let doc = k.dokument()?;
                let body: Vec<Handle> = cogo::body(&doc).into_iter().map(|b| b.handle).filter(|h| vyber.contains(h)).collect();
                if body.is_empty() {
                    return Err(tr("ve výkrese nejsou vybrané žádné body", "no points are selected in the drawing").into());
                }
                Self::skupina_body(k, &doc, &id, &body, pridat)
            }
            Akce::PovrchZeSkupiny(skupina, jmeno, auto) => {
                let doc = k.dokument()?;
                let s = cogo::najdi_skupinu(&doc, &skupina).ok_or(tr("skupina už ve výkrese není", "the group is no longer in the drawing"))?;
                let jmeno = jmeno.unwrap_or_else(|| trf!("Povrch {}", "Surface {}", s.jmeno));
                let mut zaklad = cogo::bez_diakritiky(&jmeno);
                if zaklad.is_empty() {
                    zaklad = "POVRCH".into();
                }
                let id = povrchy::volne_id(&doc, &zaklad);
                let mut z = ZaznamPovrchu::novy(id, jmeno, false);
                z.skupiny.push(SkupinaVPovrchu { id: s.id.clone(), zapnuto: true });
                z.auto = auto;
                if s.id == VSECHNY {
                    z.vyloucene_kody = nastaveni::akt().vyloucene_kody;
                }
                let r = Self::prestav(k, &mut z, tr("Nový povrch", "New surface"))?;
                skoc(Skok::Povrch(z.id.clone()));
                Ok(r)
            }
            Akce::ExportPovrchu(id, cesta, landxml) => {
                let (z, doc) = Self::zaznam(k, &id)?;
                let def = povrchy::definice(&doc, &z).definice;
                let p = teren::povrch::Povrch::z_definice(&def, 0.001).map_err(|e| e.to_string())?;
                if p.trojuhelniky.is_empty() {
                    return Err(trf!("povrch „{}“ nemá žádné trojúhelníky – nejdřív ho přepočítejte", "surface \"{}\" has no triangles – recalculate it first", z.jmeno));
                }
                let cesta = cesta.trim().trim_matches('"').to_string();
                if cesta.is_empty() {
                    return Err(tr("zadejte cestu k souboru", "enter the file path").into());
                }
                let bajty = if landxml {
                    teren::landxml::povrch(&p, &z.jmeno, "", &def.body, env!("CARGO_PKG_VERSION")).into_bytes()
                } else {
                    let mut d = teren::dxf::Dxf::default();
                    d.pridej_tin(&p);
                    d.do_bajtu()
                };
                std::fs::write(&cesta, bajty).map_err(|e| trf!("soubor {} nejde zapsat: {}", "file {} cannot be written: {}", cesta, e))?;
                let co = if landxml { "LandXML" } else { tr("DXF s 3D plochami", "DXF with 3D faces") };
                k.info(&trf!("Terén: „{}“ – {} trojúhelníků uloženo do {} ({})", "Terén: \"{}\" – {} triangles saved to {} ({})", z.jmeno, p.trojuhelniky.len(), cesta, co));
                Ok(Some(trf!("Uloženo {} trojúhelníků do {}", "Saved {} triangles to {}", p.trojuhelniky.len(), cesta)))
            }
            Akce::NativniPovrch(Some(id)) => {
                let (z, doc) = Self::zaznam(k, &id)?;
                crate::povrch_ocs::z_terenu_a_vypis(k, &doc, &z, &[]).map(Some)
            }
            Akce::PrevzitUpravy(id) => {
                let (mut z, doc) = Self::zaznam(k, &id)?;
                if crate::vazba::zmeny(&doc, &z).is_some_and(|zm| zm.pocet() == 0) {
                    return Ok(Some(trf!("„{}“: v OCS nejsou žádné nové úpravy", "\"{}\": there are no new edits in OCS", z.jmeno)));
                }
                k.zpet(tr("Převzít úpravy z OCS", "Take over edits from OCS"));
                crate::vazba::prevezmi_a_prestav(k, doc, &mut z).map(Some)
            }
            Akce::NativniPovrch(None) => {
                let zadani = crate::povrch_ocs::zadani_z_bodu_ocs(&k.dokument()?);
                crate::povrch_ocs::vytvor_a_vypis(k, &zadani, &[]).map(Some)
            }
            Akce::PrikazOcs(handly, prikaz) => {
                k.vyber(handly);
                if !k.prikaz(&prikaz) {
                    return Err(trf!("příkaz {} nejde spustit", "command {} cannot be started", prikaz));
                }
                Ok(Some(trf!("Spuštěn příkaz {} – pokračujte v příkazovém řádku Open CAD Studia", "Command {} started – continue on the Open CAD Studio command line", prikaz)))
            }
            Akce::NovyPovrch(n) if n.nativni => {
                // body ze skupin a vyloučené kódy podle průvodce; povrch Terénu se neukládá
                let doc = k.dokument()?;
                let mut z = ZaznamPovrchu::novy("NATIVNI".into(), n.jmeno.clone(), false);
                z.skupiny = n.skupiny.iter().map(|s| SkupinaVPovrchu { id: s.clone(), zapnuto: true }).collect();
                z.vyloucene_kody = n.vyloucene_kody;
                z.max_hrana = n.max_hrana;
                let navic = [trf!("jméno „{}“ (OCS dá své)", "name \"{}\" (OCS gives its own)", n.jmeno)];
                crate::povrch_ocs::z_terenu_a_vypis(k, &doc, &z, &navic).map(Some)
            }
            Akce::NovyPovrch(n) => {
                let doc = k.dokument()?;
                let mut zaklad = cogo::bez_diakritiky(&n.jmeno);
                if zaklad.is_empty() {
                    zaklad = "POVRCH".into();
                }
                let id = povrchy::volne_id(&doc, &zaklad);
                let mut z = ZaznamPovrchu::novy(id, n.jmeno.clone(), false);
                z.skupiny = n.skupiny.iter().map(|s| SkupinaVPovrchu { id: s.clone(), zapnuto: true }).collect();
                z.vyloucene_kody = n.vyloucene_kody;
                z.max_hrana = n.max_hrana;
                z.styl = n.styl;
                (z.interval, z.hlavni) = n.interval;
                z.auto = n.auto;
                let r = Self::prestav(k, &mut z, tr("Nový povrch", "New surface"))?;
                povrchy::nastav_aktivni(&z.id);
                skoc(Skok::Povrch(z.id.clone()));
                Ok(r)
            }
            Akce::Export(skupina, cesta, format, odd, cp1250) => {
                let doc = k.dokument()?;
                let s = cogo::najdi_skupinu(&doc, &skupina).ok_or(tr("skupina už ve výkrese není", "the group is no longer in the drawing"))?;
                let vse = cogo::body(&doc);
                let body: Vec<Bod> = cogo::body_skupin(&vse, std::slice::from_ref(&s)).into_iter().map(|b| b.bod.clone()).collect();
                if body.is_empty() {
                    return Err(tr("skupina neobsahuje žádné body", "the group contains no points").into());
                }
                let fmt = FormatBodu::z_retezce(&format, odd)?;
                let text = zapis_body(&body, &fmt);
                let bajty = if cp1250 { teren::koduj_cp1250(&text) } else { text.into_bytes() };
                let cesta = cesta.trim().trim_matches('"').to_string();
                if cesta.is_empty() {
                    return Err(tr("zadejte cestu k souboru", "enter the file path").into());
                }
                std::fs::write(&cesta, bajty).map_err(|e| trf!("soubor {} nejde zapsat: {}", "file {} cannot be written: {}", cesta, e))?;
                k.info(&trf!("Terén: export {} bodů skupiny „{}“ do {} ({})", "Terén: export of {} points of group \"{}\" to {} ({})", body.len(), s.jmeno, cesta, format));
                Ok(Some(trf!("Exportováno {} bodů do {}", "Exported {} points to {}", body.len(), cesta)))
            }
        }
    }

    fn skupina_body(k: &mut dyn Vykres, doc: &CadDocument, id: &str, h: &[Handle], pridat: bool) -> Vysledek {
        if id == VSECHNY {
            return Err(tr("skupinu Všechny body nelze měnit", "the All points group cannot be changed").into());
        }
        let mut s = cogo::najdi_skupinu(doc, id).ok_or(tr("skupina už ve výkrese není", "the group is no longer in the drawing"))?;
        let cisla: Vec<String> = cogo::body(doc).into_iter().filter(|b| h.contains(&b.handle)).map(|b| b.bod.cislo).collect();
        let bez_cisla = h.len().saturating_sub(cisla.iter().filter(|c| !c.is_empty()).count());
        // ručně přidané / odebrané body mají přednost před pravidly
        let mut pridane = SeznamCisel::z_textu(&s.pridane);
        let mut odebrane = SeznamCisel::z_textu(&s.odebrane);
        if pridat {
            odebrane.odeber(&cisla);
            s.odebrane = odebrane.text();
            // bod, který už do skupiny patří podle pravidel, se nepřidává zvlášť
            let vse = cogo::body(doc);
            let f = s.filtr();
            let nove: Vec<String> = vse
                .iter()
                .filter(|b| h.contains(&b.handle) && !f.obsahuje(&b.bod, &b.zdroj))
                .map(|b| b.bod.cislo.clone())
                .collect();
            pridane.pridej(&nove);
        } else {
            pridane.odeber(&cisla);
            s.pridane = pridane.text();
            let vse = cogo::body(doc);
            let f = s.filtr();
            let porad: Vec<String> =
                vse.iter().filter(|b| h.contains(&b.handle) && f.obsahuje(&b.bod, &b.zdroj)).map(|b| b.bod.cislo.clone()).collect();
            odebrane.pridej(&porad);
        }
        s.pridane = pridane.text();
        s.odebrane = odebrane.text();
        k.zpet(tr("Skupina bodů", "Point group"));
        cogo::uloz_skupinu(k, doc, &s)?;
        k.hotovo();
        let mut t = trf!("Skupina „{}“: {} {} bodů", "Group \"{}\": {} {} points", s.jmeno, if pridat { tr("přidáno", "added") } else { tr("odebráno", "removed") }, cisla.len());
        if bez_cisla > 0 {
            t.push_str(&trf!(" ({} bodů bez čísla nejde přidat)", " ({} points without a number cannot be added)", bez_cisla));
        }
        Ok(Some(t))
    }

    /// Značky úprav z klikání se před změnou seznamu převezmou do definice,
    /// aby indexy v okně odpovídaly.
    fn prevezmi_znacky(k: &mut dyn Vykres, doc: &CadDocument, z: &mut ZaznamPovrchu) {
        for (h, e) in povrchy::znacky_uprav(doc, &z.id) {
            z.upravy.push(Uprava { e, zapnuto: true, ocs: None });
            k.odeber(h);
        }
    }
}

/// Provede akci Prospektoru hned (z příkazu `TER_AKCE`, pro zkoušení a skripty).
pub fn proved_hned(v: &mut dyn Vykres, a: Akce) -> Result<Option<String>, String> {
    Pracovnik::proved(v, a)
}

/// Přehled výkresu jako text (pro `TER_AKCE PREHLED`).
pub fn prehled_text(doc: &CadDocument) -> Vec<String> {
    let p = prehled(doc);
    let mut out = vec![trf!("bodů {}, další číslo {}, soubory: {}, měřítko 1:{}, stylů bodů {}, stylů povrchů {}", "points {}, next number {}, files: {}, scale 1:{}, point styles {}, surface styles {}", p.body.len(), p.dalsi_cislo, p.zdroje.join(", "), nastaveni::meritko(doc), styly::styly_bodu(doc).len(), styly::styly_povrchu(doc).len())];
    let ro = styly::Rozlisovac::new(doc);
    let mut pocty: std::collections::BTreeMap<String, usize> = Default::default();
    for b in &p.body {
        *pocty.entry(ro.styl_bodu(b).id).or_default() += 1;
    }
    out.push(format!("styly bodů: {pocty:?}")); // i18n:ne
    for s in &p.skupiny {
        out.push(trf!("skupina {} „{}“: {} bodů [{}] styl {} používá: {}", "group {} \"{}\": {} points [{}] style {} used by: {}", s.skupina.id, s.skupina.jmeno, s.pocet, s.skupina.kriteria(), s.skupina.styl, s.povrchy.join(", ")));
    }
    for z in &p.povrchy {
        let sk: Vec<String> = z.skupiny.iter().map(|g| format!("{}{}={}", if g.zapnuto { "" } else { "-" }, g.id, g.pocet)).collect();
        let pol: Vec<String> = z
            .polozky
            .iter()
            .map(|x| format!("{:?}{}{}:{:X}", x.druh, if x.zapnuto { "" } else { "(vyp)" }, if x.hrany { "+h" } else { "" }, x.handle.value()))
            .collect();
        out.push(trf!("povrch {} „{}“ styl {}: {} trojúhelníků, bodů {} (vyl. {}), z {:.2}–{:.2}, plocha {:.1}, {}{}skupiny [{}] položky [{}] úprav {}", "surface {} \"{}\" style {}: {} triangles, points {} (excl. {}), z {:.2}–{:.2}, area {:.1}, {}{}groups [{}] items [{}] edits {}", z.id, z.jmeno, z.styl, z.stat.trojuhelniku, z.pocet_bodu, z.vylouceno_bodu, z.stat.z_min, z.stat.z_max, z.stat.plocha_2d, if z.zastaraly { tr("ZASTARALÝ, ", "OUT OF DATE, ") } else { "" }, if z.auto { "auto, " } else { "" }, sk.join(" "), pol.join(" "), z.upravy.len()));
    }
    out
}

/// Po změně měřítka: přepíše grafiku bodů a přepočítá povrchy, jejichž styl
/// na měřítku závisí (popisy vrstevnic, šipky).
pub fn po_zmene_meritka(v: &mut dyn Vykres) -> Result<String, String> {
    let doc = v.dokument()?;
    let m = nastaveni::meritko(&doc);
    v.zpet(tr("Měřítko výkresu", "Drawing scale"));
    let n = cogo::obnov_grafiku(v, &doc)?;
    let doc = v.dokument()?;
    let mut prepocteno = 0;
    for mut z in povrchy::povrchy(&doc) {
        if povrchy::zastaraly(&doc, &z) && povrchy::prestav(v, &mut z).is_ok() {
            prepocteno += 1;
        }
    }
    v.hotovo();
    Ok(trf!("měřítko 1:{} – překresleno {} bodů{}", "scale 1:{} – {} points redrawn{}", povrchy::cislo_cz(m), n, if prepocteno > 0 { trf!(", přepočteno povrchů: {}", ", surfaces recalculated: {}", prepocteno) } else { String::new() }))
}

/// K čemu ve stromu patří vybrané objekty výkresu.
pub fn najdi_ve_strome(doc: &CadDocument, vyber: &[Handle]) -> Option<(Skok, String)> {
    let vse = povrchy::povrchy(doc);
    // položka definice povrchu (čára, objekt výkresu)
    for z in &vse {
        let zdroje = povrchy::definice(doc, z);
        if let Some(p) = zdroje.polozky.iter().find(|p| vyber.contains(&p.handle)) {
            return Some((Skok::Polozka(z.id.clone(), p.handle), trf!("Položka definice povrchu „{}“", "Definition item of surface \"{}\"", z.jmeno)));
        }
    }
    // povrch sám (blok nebo objekt na jeho hladinách)
    for z in &vse {
        let pref = format!("{}-", z.hladiny().povrch.to_uppercase());
        let patri = vyber.contains(&z.insert)
            || doc
                .model_space_entities()
                .any(|e| vyber.contains(&e.common().handle) && e.common().layer.to_uppercase().starts_with(&pref));
        if patri {
            return Some((Skok::Povrch(z.id.clone()), trf!("Povrch „{}“", "Surface \"{}\"", z.jmeno)));
        }
    }
    let body = cogo::body_z_vyberu(doc, vyber);
    if !body.is_empty() {
        let n = body.len();
        return Some((Skok::Body(body), trf!("Vybráno bodů: {}", "Points selected: {}", n)));
    }
    let (trasy, pohledy) = crate::tra::prospektor::z_vyberu(doc, vyber);
    if let Some(id) = pohledy.into_iter().next() {
        return Some((Skok::Pohled(id.clone()), trf!("Pohled profilu {}", "Profile view {}", id)));
    }
    if let Some(id) = trasy.into_iter().next() {
        return Some((Skok::Trasa(id.clone()), trf!("Trasa {}", "Alignment {}", id)));
    }
    None
}

pub struct Prehled {
    pub povrchy: Vec<PrehledPovrchu>,
    pub body: Vec<BodVykresu>,
    pub skupiny: Vec<PrehledSkupiny>,
    pub zdroje: Vec<String>,
    pub dalsi_cislo: u64,
}

/// Přehled výkresu pro okno.
pub fn prehled(doc: &CadDocument) -> Prehled {
    let aktivni = povrchy::aktivni(doc).ok().map(|z| z.id);
    let hlaseni = zamek(povrchy::posledni_hlaseni()).clone();
    let body = cogo::body(doc);
    let skupiny = cogo::skupiny(doc);
    let zaznamy = povrchy::povrchy(doc);
    let povrchy_prehled: Vec<PrehledPovrchu> = zaznamy
        .iter()
        .cloned()
        .map(|z| {
            let zdroje = povrchy::definice(doc, &z);
            let vazba = crate::vazba::prehled(doc, &z);
            let zastaraly = povrchy::otisk(&z, &zdroje) != z.otisk || zdroje.upravy.len() != z.upravy.len();
            let skupiny_povrchu = z
                .skupiny
                .iter()
                .map(|g| {
                    let s = skupiny.iter().find(|s| s.id.eq_ignore_ascii_case(&g.id));
                    SkupinaPovrchu {
                        id: g.id.clone(),
                        jmeno: s.map_or_else(|| trf!("{} (chybí)", "{} (missing)", g.id), |s| s.jmeno.clone()),
                        zapnuto: g.zapnuto,
                        pocet: zdroje.body_skupin.iter().find(|(id, _)| id == &g.id).map_or(0, |x| x.1),
                        chybi: s.is_none(),
                    }
                })
                .collect();
            PrehledPovrchu {
                aktivni: aktivni.as_deref() == Some(z.id.as_str()),
                zastaraly,
                auto: z.auto,
                styl: z.styl.clone(),
                interval: z.interval,
                hlavni: z.hlavni,
                max_hrana: z.max_hrana,
                skupiny: skupiny_povrchu,
                vyloucene_kody: z.vyloucene_kody.join(", "),
                stat: z.stat.clone(),
                pocet_bodu: zdroje.pocet_bodu,
                vylouceno_bodu: zdroje.vylouceno_bodu,
                polozky: zdroje.polozky,
                upravy: zdroje.upravy,
                vazba,
                hlaseni: hlaseni.get(&z.id).cloned(),
                id: z.id,
                jmeno: z.jmeno,
            }
        })
        .collect();
    let skupiny_prehled = skupiny
        .into_iter()
        .map(|s| PrehledSkupiny {
            pocet: cogo::body_skupin(&body, std::slice::from_ref(&s)).len(),
            povrchy: zaznamy
                .iter()
                .filter(|z| z.skupiny.iter().any(|g| g.id.eq_ignore_ascii_case(&s.id)))
                .map(|z| z.jmeno.clone())
                .collect(),
            skupina: s,
        })
        .collect();
    let mut zdroje: Vec<String> = body.iter().map(|b| b.zdroj.clone()).filter(|z| !z.is_empty()).collect();
    zdroje.sort();
    zdroje.dedup();
    let dalsi_cislo = teren::skupiny::dalsi_cislo(body.iter().map(|b| b.bod.cislo.as_str()));
    Prehled { povrchy: povrchy_prehled, body, skupiny: skupiny_prehled, zdroje, dalsi_cislo }
}

/// Kontrola zaměření: najde body s podezřelou výškou a označí je ve výkrese.
pub fn kontrola(v: &mut dyn Vykres) -> Result<String, String> {
    let n = nastaveni::akt();
    let doc = v.dokument()?;
    let body = cogo::body(&doc);
    let jen_body: Vec<_> = body.iter().map(|b| b.bod.clone()).collect();
    let nalez = podezrele_body(&jen_body, n.prah_kontroly);
    // staré značky pryč
    let stare: Vec<Handle> = doc
        .model_space_entities()
        .filter(|e| e.common().layer.eq_ignore_ascii_case(H_KONTROLA))
        .map(|e| e.common().handle)
        .collect();
    v.zpet(tr("Kontrola zaměření", "Survey check"));
    cogo::smaz_objekty(v, stare);
    let seznam: Vec<PodezrelyBod> = nalez
        .iter()
        .map(|p| {
            let b = &body[p.index];
            PodezrelyBod { handle: b.handle, cislo: b.bod.cislo.clone(), x: b.bod.x, y: b.bod.y, z: b.bod.z, dz: p.dz }
        })
        .collect();
    if !seznam.is_empty() {
        povrchy::zajisti_hladinu(v, &doc, H_KONTROLA, 6);
        let vt = nastaveni::meritko(&doc) * 0.002;
        let r = vt * 2.5;
        let mut ent = Vec::new();
        for p in &seznam {
            let mut c = Circle::from_center_radius(Vector3::new(p.x, p.y, p.z), r);
            c.common.layer = H_KONTROLA.into();
            ent.push(EntityType::Circle(c));
            let mut t = Text::with_value(format!("{:+.2}", p.dz), Vector3::new(p.x + r * 1.1, p.y + r * 0.6, p.z))
                .with_height(vt);
            t.common.layer = H_KONTROLA.into();
            ent.push(EntityType::Text(t));
        }
        v.pridej(ent)?;
    }
    v.hotovo();
    let zprava = if seznam.is_empty() {
        trf!("Kontrola zaměření: žádný podezřelý bod (práh {} m)", "Survey check: no suspicious point (threshold {} m)", povrchy::cislo_cz(n.prah_kontroly))
    } else {
        trf!("Kontrola zaměření: {} podezřelých bodů – označeny na hladině {}", "Survey check: {} suspicious points – marked on layer {}", seznam.len(), H_KONTROLA)
    };
    v.info(&trf!("Terén: {}", "Terén: {}", zprava));
    uprav_stav(|s| s.kontrola = Some(seznam));
    Ok(zprava)
}

/// Název kroku Zpět pro akci z Prospektoru.
fn nazev_kroku(a: &Akce) -> &'static str {
    match a {
        Akce::Import(..) => tr("Terén: import bodů", "Terén: point import"),
        Akce::Prepocitat(_) => tr("Terén: přepočet povrchu", "Terén: surface recalculation"),
        Akce::NativniPovrch(_) => tr("Terén: nativní povrch OCS", "Terén: native OCS surface"),
        Akce::PrevzitUpravy(_) => tr("Terén: převzetí úprav z OCS", "Terén: taking over OCS edits"),
        Akce::Smazat(_) => tr("Terén: smazání povrchu", "Terén: surface deletion"),
        Akce::Nastav(..) => tr("Terén: vlastnosti povrchu", "Terén: surface properties"),
        Akce::UpravitPovrch(..) => tr("Terén: úprava povrchu", "Terén: surface edit"),
        Akce::Plosina(_) => tr("Terén: nová plošina", "Terén: new platform"),
        Akce::UpravyZkratit(..) => tr("Terén: vrácení úpravy povrchu", "Terén: undo surface edit"),
        Akce::BodUpravit(..) => tr("Terén: úprava bodu", "Terén: point edit"),
        Akce::BodySmazat(_) => tr("Terén: smazání bodů", "Terén: point deletion"),
        Akce::BodyPrecislovat(..) => tr("Terén: přečíslování bodů", "Terén: point renumbering"),
        Akce::BodyHromadne(..) => tr("Terén: úprava bodů", "Terén: edit points"),
        Akce::PopisyNaMisto(_) => tr("Terén: popisy na místo", "Terén: reset labels"),
        Akce::BodyPanel(..) => tr("Terén: úprava bodů", "Terén: edit points"),
        Akce::Uchopy(_) | Akce::UkazatBody(_) | Akce::Hlaseni(_) => tr("Terén", "Terén"),
        Akce::ObnovitPopisy => tr("Terén: obnovení popisů", "Terén: label refresh"),
        Akce::StylBodu(..) | Akce::UlozStylBodu(..) => tr("Terén: styl bodu", "Terén: point style"),
        Akce::UlozStylPovrchu(..) => tr("Terén: styl povrchu", "Terén: surface style"),
        Akce::SablonaNacti => tr("Terén: šablona výkresu", "Terén: drawing template"),
        Akce::Meritko(_) => tr("Terén: měřítko", "Terén: scale"),
        Akce::PripravVykres => tr("Terén: příprava výkresu", "Terén: drawing preparation"),
        Akce::NovyPovrch(_) | Akce::NovyPovrchPas(..) | Akce::PovrchZeSkupiny(..) => tr("Terén: nový povrch", "Terén: new surface"),
        Akce::SrovnatBody(_) => tr("Terén: srovnání bodů", "Terén: point sync"),
        Akce::TrasaNastav(..) => tr("Trasy: vlastnosti trasy", "Alignments: alignment properties"),
        Akce::TrasaSmazat(_) => tr("Trasy: smazání trasy", "Alignments: delete alignment"),
        Akce::PohledSmazat(_) => tr("Trasy: smazání pohledu profilu", "Alignments: delete profile view"),
        Akce::PohledyPrekreslit(_) => tr("Trasy: překreslení pohledů", "Alignments: redraw views"),
        Akce::PohledUpravit(..) => tr("Trasy: úprava pohledu profilu", "Alignments: editing profile view"),
        Akce::UlozStylProfilu(..) | Akce::SmazStylProfilu(_) => tr("Trasy: styl profilu", "Alignments: profile style"),
        Akce::UlozStylTrasy(..) | Akce::SmazStylTrasy(_) => tr("Trasy: styl trasy", "Alignments: alignment style"),
        _ => tr("Terén", "Terén"),
    }
}
