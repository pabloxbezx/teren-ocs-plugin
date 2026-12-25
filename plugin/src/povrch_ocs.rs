//! Nativní povrchy Open CAD Studia (třída `AECC_TIN_SURFACE`) – jen čtení
//! a tvorba z trojúhelníků Terénu (`CivilTinSurfaceCreate`, API 72) nebo
//! příkazem CREATESURFACE. Úpravy nativního povrchu dělá OCS samo.

use ocs_plugin_api::host::codec::classes::aec::civil::TinSurface;
use ocs_plugin_api::host::codec::entities::ExtendedEntityData;
use ocs_plugin_api::host::{CommandRequest, Document as CadDocument, EntityType, Handle};
use trasy::profil::Troj;

/// Třída nativního povrchu (v kódu; v UI „nativní povrch OCS“).
pub const TRIDA: &str = "AECC_TIN_SURFACE";
/// Předpona id nativního povrchu mezi povrchy Terénu (`OCS-<handle hex>`).
pub const PREDPONA_ID: &str = "OCS-";

/// Souhrn nativního povrchu pro Prospektor a výběr v dialozích.
#[derive(Clone, Debug, PartialEq)]
pub struct PovrchOcs {
    pub handle: Handle,
    pub jmeno: String,
    pub hladina: String,
    /// Body povrchu (bez rohových pomocných vrcholů a smazaných).
    pub bodu: usize,
    /// Zobrazené trojúhelníky.
    pub trojuhelniku: usize,
    /// Rozsah výšek použitých vrcholů (bez trojúhelníků `None`).
    pub vysky: Option<(f64, f64)>,
    pub plocha_2d: f64,
    pub plocha_3d: f64,
    /// Rozsah v půdorysu (x0, y0, x1, y1).
    pub rozsah: Option<[f64; 4]>,
    /// Součet pro hlídání změn (počty a souřadnice).
    pub otisk: u64,
}

impl PovrchOcs {
    pub fn id(&self) -> String {
        id_povrchu(self.handle)
    }
}

pub fn id_povrchu(h: Handle) -> String {
    format!("{PREDPONA_ID}{:X}", h.value())
}

/// Triangulace a název nativního povrchu z entity (jiná entita → `None`).
fn cti(e: &EntityType) -> Option<(Handle, String, String, Option<TinSurface>)> {
    let EntityType::Extended(x) = e else { return None };
    let ExtendedEntityData::Civil(a) = &x.data else { return None };
    if a.dxf_name != TRIDA {
        return None;
    }
    let tin = a.tin_surface().or_else(|| a.tin_snapshot());
    let texty = a.decode().strings;
    // zapisovač: ["", "", texty definic…, název, "", ""]
    let pred = a.tin_definitions().map(|(d, _)| d.iter().map(|d| d.texts.len()).sum::<usize>());
    let jmeno = pred
        .and_then(|n| texty.get(2 + n))
        .or_else(|| texty.len().checked_sub(3).and_then(|i| texty.get(i)))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{:X}", e.common().handle.value()));
    Some((e.common().handle, jmeno, e.common().layer.clone(), tin))
}

fn souhrn(handle: Handle, jmeno: String, hladina: String, tin: Option<&TinSurface>) -> PovrchOcs {
    let mut p = PovrchOcs { handle, jmeno, hladina, bodu: 0, trojuhelniku: 0, vysky: None, plocha_2d: 0.0, plocha_3d: 0.0, rozsah: None, otisk: 0 };
    let Some(t) = tin else { return p };
    let mut pouzity = vec![false; t.vertices.len()];
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut pridej = |v: u64| h = (h ^ v).wrapping_mul(0x100_0000_01b3);
    for tr in t.triangles.iter().filter(|t| t.is_visible()) {
        if tr.vertices.iter().any(|&v| v as usize >= t.vertices.len()) {
            continue;
        }
        p.trojuhelniku += 1;
        let [a, b, c] = tr.vertices.map(|v| t.vertices[v as usize].position);
        let (u, w) = ([b.x - a.x, b.y - a.y, b.z - a.z], [c.x - a.x, c.y - a.y, c.z - a.z]);
        let n = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
        p.plocha_2d += 0.5 * n[2].abs();
        p.plocha_3d += 0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        for &v in &tr.vertices {
            pouzity[v as usize] = true;
            pridej(v as u64);
        }
    }
    for (i, v) in t.vertices.iter().enumerate() {
        // 0x40 = rohový pomocný vrchol, bit 0 = smazaný
        if v.flags & 0x41 == 0 {
            p.bodu += 1;
        }
        if !pouzity[i] {
            continue;
        }
        let q = v.position;
        pridej(q.x.to_bits() ^ q.y.to_bits().rotate_left(21) ^ q.z.to_bits().rotate_left(42));
        p.vysky = Some(p.vysky.map_or((q.z, q.z), |(a, b)| (a.min(q.z), b.max(q.z))));
        p.rozsah = Some(p.rozsah.map_or([q.x, q.y, q.x, q.y], |r| [r[0].min(q.x), r[1].min(q.y), r[2].max(q.x), r[3].max(q.y)]));
    }
    pridej(p.trojuhelniku as u64);
    p.otisk = h;
    p
}

/// Nativní povrchy ve výkrese (v pořadí výkresu).
pub fn povrchy(doc: &CadDocument) -> Vec<PovrchOcs> {
    doc.model_space_entities().filter_map(cti).map(|(h, j, l, t)| souhrn(h, j, l, t.as_ref())).collect()
}

/// Jeden nativní povrch.
pub fn povrch(doc: &CadDocument, h: Handle) -> Option<PovrchOcs> {
    cti(doc.get_entity(h)?).map(|(h, j, l, t)| souhrn(h, j, l, t.as_ref()))
}

/// Je ve výkrese aspoň jeden nativní povrch? (bez dekódování triangulace)
pub fn handly(doc: &CadDocument) -> Vec<Handle> {
    doc.model_space_entities()
        .filter(|e| matches!(e, EntityType::Extended(x) if matches!(&x.data, ExtendedEntityData::Civil(a) if a.dxf_name == TRIDA)))
        .map(|e| e.common().handle)
        .collect()
}

/// Zobrazené trojúhelníky nativního povrchu (souřadnice výkresu).
pub fn trojuhelniky(doc: &CadDocument, h: Handle) -> Vec<Troj> {
    let Some(e) = doc.get_entity(h) else { return Vec::new() };
    let Some((_, _, _, Some(t))) = cti(e) else { return Vec::new() };
    t.triangles
        .iter()
        .filter(|tr| tr.is_visible() && tr.vertices.iter().all(|&v| (v as usize) < t.vertices.len()))
        .map(|tr| tr.vertices.map(|v| {
            let p = t.vertices[v as usize].position;
            [p.x, p.y, p.z]
        }))
        .collect()
}

/// Index pro výšku v bodě XY (interpolace v trojúhelníku).
pub fn index(doc: &CadDocument, h: Handle) -> Option<trasy::profil::Povrch> {
    let t = trojuhelniky(doc, h);
    (!t.is_empty()).then(|| trasy::profil::Povrch::new(t))
}

/// Výška nativního povrchu v bodě XY (mimo povrch `None`). Pro opakované
/// dotazy je rychlejší [`index`].
#[cfg_attr(not(test), allow(dead_code))]
pub fn vyska(doc: &CadDocument, h: Handle, x: f64, y: f64) -> Option<f64> {
    index(doc, h)?.vyska(x, y)
}

/// Nativní povrchy mezi vybranými objekty.
pub fn z_vyberu(doc: &CadDocument, vyber: &[Handle]) -> Vec<Handle> {
    handly(doc).into_iter().filter(|h| vyber.contains(h)).collect()
}

// ── Tvorba příkazem CREATESURFACE ───────────────────────────────────────────

/// Co poslat do CREATESURFACE: body (POINT nebo nativní body), zlomové hrany
/// (čáry a polylinie) a jedna uzavřená vnější hranice.
#[derive(Clone, Debug, Default)]
pub struct Zadani {
    pub body: Vec<Handle>,
    pub hrany: Vec<Handle>,
    pub hranice: Option<Handle>,
}

/// Zadání z povrchu Terénu: POINT jeho bodů, zapnuté spojnice a první
/// hranice. Vrací i seznam toho, co se do nativního povrchu nepřenese.
pub fn zadani_z_povrchu(doc: &CadDocument, z: &crate::povrchy::ZaznamPovrchu) -> (Zadani, Vec<String>) {
    use crate::lang::tr;
    use crate::povrchy::DruhPolozky;
    use teren::trf;
    let zdroje = crate::povrchy::definice(doc, z);
    let klice: std::collections::HashSet<(i64, i64)> = zdroje.definice.body.iter().map(|b| crate::cogo::klic(b.x, b.y)).collect();
    let mut videne = std::collections::HashSet::new();
    let body: Vec<Handle> = crate::cogo::body(doc)
        .into_iter()
        .filter(|b| {
            let k = crate::cogo::klic(b.bod.x, b.bod.y);
            klice.contains(&k) && videne.insert(k)
        })
        .map(|b| b.handle)
        .collect();
    let cara = |h: Handle| matches!(doc.get_entity(h), Some(EntityType::Line(_) | EntityType::LwPolyline(_) | EntityType::Polyline2D(_) | EntityType::Polyline3D(_)));
    let mut zadani = Zadani { body, ..Default::default() };
    let mut chybi = Vec::new();
    let mut hranic = 0;
    for p in zdroje.polozky.iter().filter(|p| p.zapnuto) {
        match p.druh {
            DruhPolozky::Spojnice if cara(p.handle) => zadani.hrany.push(p.handle),
            DruhPolozky::Hranice if cara(p.handle) => {
                hranic += 1;
                zadani.hranice.get_or_insert(p.handle);
            }
            DruhPolozky::Dira => chybi.push(tr("díry", "holes").to_string()),
            DruhPolozky::Objekt(_) => chybi.push(tr("body a čáry z objektů výkresu", "points and lines from drawing objects").to_string()),
            _ => {}
        }
    }
    if hranic > 1 {
        chybi.push(trf!("další hranice ({}; OCS bere jen jednu)", "further boundaries ({}; OCS takes only one)", hranic - 1));
    }
    if z.max_hrana.is_some() {
        chybi.push(tr("max. délka hrany", "maximum edge length").into());
    }
    if zdroje.upravy.iter().any(|u| u.zapnuto) {
        chybi.push(tr("úpravy povrchu Terénu", "Terén surface edits").into());
    }
    let pocet = zdroje.definice.body.len();
    if zadani.body.len() < pocet {
        chybi.push(trf!("{} bodů mimo body Terénu nebo na stejné poloze", "{} points that are not Terén points or share a position", pocet - zadani.body.len()));
    }
    chybi.dedup();
    (zadani, chybi)
}

/// Zadání ze všech nativních bodů OCS (`AECC_COGO_POINT`).
pub fn zadani_z_bodu_ocs(doc: &CadDocument) -> Zadani {
    Zadani { body: crate::cogo::handly_bodu_ocs(doc), ..Default::default() }
}

/// Příkazy přes výkres pluginu (hostitel nebo kanál okna Prospektoru).
pub struct PresVykres<'a>(pub &'a mut dyn crate::vykres::Vykres);

impl Prikazy for PresVykres<'_> {
    fn krok(&mut self, r: CommandRequest) -> Result<ocs_plugin_api::host::CommandOutcome, String> {
        self.0.spust_prikaz(r)
    }
    fn vyber(&mut self, h: &[Handle]) -> Result<(), String> {
        self.0.vyber(h.to_vec());
        Ok(())
    }
}

/// Vytvoří nativní povrch a vypíše výsledek do příkazového řádku.
pub fn vytvor_a_vypis(v: &mut dyn crate::vykres::Vykres, z: &Zadani, chybi: &[String]) -> Result<String, String> {
    use teren::trf;
    let r = vytvor(&mut PresVykres(v), z)?;
    let mut t = trf!(
        "nativní povrch OCS vytvořen z {} bodů, {} spojnic{}",
        "native OCS surface created from {} points, {} breaklines{}",
        z.body.len(),
        z.hrany.len(),
        if z.hranice.is_some() { crate::lang::tr(" a hranice", " and a boundary") } else { "" }
    );
    if !r.trim().is_empty() {
        t = format!("{t} ({})", r.trim());
    }
    if !chybi.is_empty() {
        t = trf!("{} – nepřeneseno: {}", "{} – not transferred: {}", t, chybi.join(", "));
    }
    v.info(&trf!("Terén: {}", "Terén: {}", t));
    v.vyber(Vec::new());
    Ok(t)
}

/// Nativní povrch OCS z povrchu Terénu. Nejdřív přímo z trojúhelníků Terénu
/// (API 72, i s úpravami, dírami, hranicemi a max. délkou hrany, jméno
/// povrchu), když to nejde, příkazem CREATESURFACE z bodů a spojnic.
/// `navic` = co se nepřenese jen při CREATESURFACE (kromě toho, co zjistí
/// [`zadani_z_povrchu`]).
pub fn z_terenu_a_vypis(v: &mut dyn crate::vykres::Vykres, doc: &CadDocument, z: &crate::povrchy::ZaznamPovrchu, navic: &[String]) -> Result<String, String> {
    use teren::trf;
    let chyba = match pres_tin(v, doc, z) {
        Ok((jmeno, troj)) => {
            let t = trf!(
                "nativní povrch OCS „{}“ vytvořen z povrchu Terénu „{}“ ({} trojúhelníků, hladina {})",
                "native OCS surface \"{}\" created from Terén surface \"{}\" ({} triangles, layer {})",
                jmeno,
                z.jmeno,
                troj,
                HLADINA
            );
            v.info(&trf!("Terén: {}", "Terén: {}", t));
            v.vyber(Vec::new());
            // jen u povrchu uloženého ve výkrese (průvodce umí i přímo nativní)
            if z.insert != Handle::NULL {
                if let Err(e) = propoj(v, z, &jmeno) {
                    v.chyba(&trf!("Terén: nativní povrch se nepodařilo propojit: {}", "Terén: the native surface could not be linked: {}", e));
                }
            }
            v.konec_kroku();
            return Ok(t);
        }
        Err(e) => {
            v.konec_kroku();
            e
        }
    };
    v.info(&trf!("Terén: z trojúhelníků to nejde ({}) – zkouším CREATESURFACE", "Terén: creating from triangles did not work ({}) – trying CREATESURFACE", chyba));
    let doc = v.dokument()?;
    let (zadani, mut chybi) = zadani_z_povrchu(&doc, z);
    chybi.extend(navic.iter().cloned());
    vytvor_a_vypis(v, &zadani, &chybi)
}

/// Zapíše k povrchu Terénu, který nativní povrch z něj vznikl.
fn propoj(v: &mut dyn crate::vykres::Vykres, z: &crate::povrchy::ZaznamPovrchu, jmeno: &str) -> Result<(), String> {
    use crate::lang::tr;
    let doc = v.dokument()?;
    let h = povrchy(&doc).into_iter().find(|p| p.jmeno.eq_ignore_ascii_case(jmeno)).ok_or(tr("ve výkrese není", "it is not in the drawing"))?.handle;
    let mut z = z.clone();
    z.vazba = Some(crate::vazba::nova(&doc, h).ok_or(tr("jeho definici nejde přečíst", "its definition cannot be read"))?);
    // úpravy jsou už zapečené v trojúhelnících nového povrchu
    z.upravy.iter_mut().for_each(|u| u.ocs = None);
    if !crate::povrchy::uloz_zaznam(v, &z) {
        return Err(tr("záznam povrchu nejde uložit", "the surface record cannot be saved").into());
    }
    Ok(())
}

/// Hladina nativních povrchů vytvořených z povrchů Terénu (OCS ji
/// vyžaduje existující).
pub const HLADINA: &str = "C-TOPO";

/// Vrcholy a trojúhelníky pro `CivilTinSurfaceCreate`: jen vrcholy použité
/// v trojúhelnících (přečíslované), souřadnice výkresu, trojúhelníky proti
/// směru hodin jako v Terénu.
///
/// Poloha se zaokrouhlí na 2⁻²⁰ m (asi 0,001 mm). OCS si trojúhelníky při
/// první úpravě posune na mřížku 2⁻²⁴ m a upravovaný vrchol pak hledá
/// s tolerancí 1e-9 m – bez zaokrouhlení by ho nenašlo a smazání bodu by
/// tiše nic neudělalo.
pub fn sit_pro_ocs(p: &teren::povrch::Povrch) -> (Vec<[f64; 3]>, Vec<[u32; 3]>) {
    let pouzite = p.pouzite_vrcholy();
    let mut nove = vec![u32::MAX; p.vrcholy.len()];
    let mut vrcholy = Vec::new();
    for (i, &u) in pouzite.iter().enumerate() {
        if u {
            nove[i] = vrcholy.len() as u32;
            let (x, y, z) = p.globalni(i);
            vrcholy.push([na_mrizku(x), na_mrizku(y), z]);
        }
    }
    let troj = p.trojuhelniky.iter().map(|t| [nove[t[0]], nove[t[1]], nove[t[2]]]).collect();
    (vrcholy, troj)
}

fn na_mrizku(v: f64) -> f64 {
    const DILKU: f64 = 1_048_576.0;
    (v * DILKU).round() / DILKU
}

/// Jméno, které ještě žádný nativní povrch nemá (`jmeno`, `jmeno (2)`…).
pub fn volne_jmeno(jmeno: &str, obsazena: &[String]) -> String {
    let jmeno = if jmeno.trim().is_empty() { "Surface" } else { jmeno.trim() };
    let volne = |j: &str| !obsazena.iter().any(|o| o.eq_ignore_ascii_case(j));
    if volne(jmeno) {
        return jmeno.to_string();
    }
    (2..).map(|n| format!("{jmeno} ({n})")).find(|j| volne(j)).unwrap_or_default()
}

/// Nativní povrch přímo z trojúhelníků povrchu Terénu (API 72,
/// `CivilTinSurfaceCreate`): přesně síť Terénu i s úpravami, dírami,
/// hranicemi a max. délkou hrany, jeden krok Zpět. Vrací jméno nového
/// nativního povrchu a počet trojúhelníků. Příznak „skrytý“ jde u každého
/// trojúhelníku (kodek prázdný seznam nebere).
fn pres_tin(v: &mut dyn crate::vykres::Vykres, doc: &CadDocument, z: &crate::povrchy::ZaznamPovrchu) -> Result<(String, usize), String> {
    use crate::lang::tr;
    let def = crate::povrchy::definice(doc, z).definice;
    let p = teren::povrch::Povrch::z_definice(&def, 0.001).map_err(|e| e.to_string())?;
    if p.trojuhelniky.is_empty() {
        return Err(tr("povrch nemá žádné trojúhelníky", "the surface has no triangles").into());
    }
    let (vertices, triangles) = sit_pro_ocs(&p);
    let n = triangles.len();
    let obsazena: Vec<String> = povrchy(doc).into_iter().map(|s| s.jmeno).collect();
    let name = volne_jmeno(&z.jmeno, &obsazena);
    // povrch i zápis propojení = jeden krok Zpět (zavře ho `z_terenu_a_vypis`)
    v.zpet(crate::lang::tr("Nativní povrch OCS", "Native OCS surface"));
    if !doc.layers.iter().any(|l| l.name.eq_ignore_ascii_case(HLADINA)) {
        v.hladina(ocs_plugin_api::host::LayerConfig { name: HLADINA.into(), ..Default::default() });
    }
    v.tabulka(ocs_plugin_api::host::TableOperation::CivilTinSurfaceCreate { name: name.clone(), layer: HLADINA.into(), vertices, triangles, hidden: vec![false; n] })?;
    Ok((name, n))
}

/// Jeden krok příkazu OCS (`run_command`) a výběr – přes hostitele nebo kanál okna.
pub trait Prikazy {
    fn krok(&mut self, r: CommandRequest) -> Result<ocs_plugin_api::host::CommandOutcome, String>;
    fn vyber(&mut self, h: &[Handle]) -> Result<(), String>;
}

/// Spustí CREATESURFACE se zadáním. Vrací název nového povrchu, pokud ho
/// OCS ohlásí (jinak prázdný).
pub fn vytvor(p: &mut dyn Prikazy, z: &Zadani) -> Result<String, String> {
    use crate::lang::tr;
    use teren::trf;
    if z.body.len() < 3 {
        return Err(trf!("na nativní povrch OCS jsou potřeba aspoň 3 body (vybráno {})", "a native OCS surface needs at least 3 points ({} selected)", z.body.len()));
    }
    p.vyber(&z.body).map_err(|e| trf!("body nejde vybrat ({})", "the points cannot be selected ({})", e))?;
    // Od OCS 2026.49 otevírá CREATESURFACE okno; kroky v příkazovém řádku má -CREATESURFACE.
    let mut k = p.krok(CommandRequest::Start { name: "-CREATESURFACE".into() })?;
    let ceka_vyber = |k: &ocs_plugin_api::host::CommandOutcome| k.status == "waiting_input" && k.accepts.iter().any(|a| a == "selection");
    if ceka_vyber(&k) {
        k = p.krok(CommandRequest::Selection)?;
    }
    // zlomové hrany, pak hranice: výběr, nebo Enter (žádné)
    for objekty in [z.hrany.clone(), z.hranice.into_iter().collect::<Vec<_>>()] {
        if k.status != "waiting_input" {
            break;
        }
        k = if !objekty.is_empty() && ceka_vyber(&k) && p.vyber(&objekty).is_ok() {
            p.krok(CommandRequest::Selection)?
        } else {
            p.krok(CommandRequest::Enter)?
        };
    }
    // případné další potvrzení
    for _ in 0..2 {
        if k.status == "waiting_input" && k.blocked_by.as_deref() == Some("command") {
            k = p.krok(CommandRequest::Enter)?;
        }
    }
    if k.status == "completed" && k.error.is_none() {
        return Ok(k.prompt);
    }
    if k.status != "completed" {
        let _ = p.krok(CommandRequest::Cancel);
    }
    Err(trf!("CREATESURFACE neskončil ({})", "CREATESURFACE did not finish ({})", k.error.unwrap_or(if k.prompt.is_empty() { tr("bez hlášení", "no message").into() } else { k.prompt })))
}

#[cfg(test)]
pub(crate) mod testy {
    use super::*;
    use ocs_plugin_api::host::codec::classes::aec::civil;
    use ocs_plugin_api::host::codec::types::{DxfVersion, Vector3};

    /// Výkres s nativním povrchem z civil writeru (rovina z = 100 + x/10 + y/20).
    pub(crate) fn vykres_s_povrchem() -> (CadDocument, Handle) {
        let mut doc = CadDocument::new();
        doc.version = DxfVersion::AC1032;
        // síť z Terénu stejnou cestou jako CivilTinSurfaceCreate (API 72) –
        // kodek OCS ji odmítne, kdyby převod nesedil
        let body: Vec<teren::body::Bod> = [(0.0, 0.0), (100.0, 0.0), (100.0, 80.0), (0.0, 80.0), (40.0, 30.0), (70.0, 50.0)]
            .iter()
            .enumerate()
            .map(|(i, &(x, y))| teren::body::Bod { cislo: (i + 1).to_string(), x, y, z: 100.0 + x / 10.0 + y / 20.0, popis: String::new() })
            .collect();
        let p = teren::povrch::Povrch::z_bodu(&body, &(0..body.len()).collect::<Vec<_>>(), &Default::default()).expect("síť");
        let (v, t) = sit_pro_ocs(&p);
        let v: Vec<Vector3> = v.iter().map(|q| Vector3::new(q[0], q[1], q[2])).collect();
        let t: Vec<[usize; 3]> = t.iter().map(|q| q.map(|i| i as usize)).collect();
        let h = civil::add_tin_surface_from_triangles(&mut doc, "Stávající terén", &v, &t, &vec![false; t.len()], None).expect("povrch");
        (doc, h)
    }

    #[test]
    fn sit_pro_ocs_globalni_souradnice_a_ccw() {
        use teren::body::Bod;
        let bod = |c: &str, x: f64, y: f64, z: f64| Bod { cislo: c.into(), x, y, z, popis: String::new() };
        let (x0, y0) = (-823000.0, -1070000.0);
        let b = vec![bod("1", x0, y0, 1.), bod("2", x0 + 10., y0, 2.), bod("3", x0 + 10., y0 + 10., 3.), bod("4", x0, y0 + 10., 4.)];
        let p = teren::povrch::Povrch::z_bodu(&b, &[0, 1, 2, 3], &Default::default()).unwrap();
        let (v, t) = sit_pro_ocs(&p);
        assert_eq!((v.len(), t.len()), (4, 2));
        assert!(v.iter().any(|q| (q[0] - x0).abs() < 1e-6 && (q[1] - y0).abs() < 1e-6 && (q[2] - 1.0).abs() < 1e-9));
        for tr in &t {
            let [a, b, c] = tr.map(|i| v[i as usize]);
            let plocha = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
            assert!(plocha > 0.0, "trojúhelník proti směru hodin");
        }
    }

    #[test]
    fn volne_jmeno_cisluje() {
        let obs = vec!["Area 2".to_string(), "area 2 (2)".to_string()];
        assert_eq!(volne_jmeno("Area 1", &obs), "Area 1");
        assert_eq!(volne_jmeno("Area 2", &obs), "Area 2 (3)");
        assert_eq!(volne_jmeno("  ", &[]), "Surface");
    }

    #[test]
    fn cte_nativni_povrch() {
        let (doc, h) = vykres_s_povrchem();
        let p = povrchy(&doc);
        assert_eq!(p.len(), 1);
        let p = &p[0];
        assert_eq!(p.handle, h);
        assert_eq!(p.jmeno, "Stávající terén");
        assert_eq!(p.bodu, 6);
        // 6 bodů, konvexní obal 4 → 2·6 − 2 − 4 = 6 trojúhelníků
        assert_eq!(p.trojuhelniku, 6);
        let (zmin, zmax) = p.vysky.unwrap();
        assert!((zmin - 100.0).abs() < 1e-9 && (zmax - 114.0).abs() < 1e-9, "{zmin} {zmax}");
        assert_eq!(p.id(), format!("OCS-{:X}", h.value()));
        assert_eq!(trojuhelniky(&doc, h).len(), 6);
    }

    #[test]
    fn vyska_v_bode_nativniho_povrchu() {
        let (doc, h) = vykres_s_povrchem();
        let z = vyska(&doc, h, 55.0, 25.0).unwrap();
        assert!((z - (100.0 + 5.5 + 1.25)).abs() < 1e-9, "{z}");
        assert!(vyska(&doc, h, 150.0, 25.0).is_none());
    }

    /// Snímek výkresu jde do pluginu přes bincode – povrch ho musí přežít.
    #[test]
    fn povrch_projde_prenosem_snimku() {
        let (doc, _) = vykres_s_povrchem();
        let b = bincode::serialize(&doc).unwrap();
        let zpet: CadDocument = bincode::deserialize(&b).unwrap();
        assert_eq!(povrchy(&zpet), povrchy(&doc));
    }

    /// Uložení do DWG a opětovné načtení.
    #[test]
    fn povrch_projde_ulozenim_dwg() {
        use ocs_plugin_api::host::acadrust::{DwgReader, DwgWriter};
        let (doc, _) = vykres_s_povrchem();
        let cesta = std::env::temp_dir().join(format!("teren_povrch_ocs_{}.dwg", std::process::id()));
        DwgWriter::write_to_file(&cesta, &doc).expect("zápis DWG");
        let zpet = DwgReader::from_file(&cesta).and_then(|mut r| r.read()).expect("čtení DWG");
        let _ = std::fs::remove_file(&cesta);
        let p = povrchy(&zpet);
        assert_eq!(p.len(), 1);
        assert_eq!((p[0].jmeno.as_str(), p[0].bodu, p[0].trojuhelniku), ("Stávající terén", 6, 6));
    }

    struct Zaznam(Vec<String>, Vec<ocs_plugin_api::host::CommandOutcome>);
    impl Prikazy for Zaznam {
        fn krok(&mut self, r: CommandRequest) -> Result<ocs_plugin_api::host::CommandOutcome, String> {
            self.0.push(format!("{r:?}"));
            Ok(if self.1.is_empty() { Default::default() } else { self.1.remove(0) })
        }
        fn vyber(&mut self, h: &[Handle]) -> Result<(), String> {
            self.0.push(format!("vyber {}", h.len()));
            Ok(())
        }
    }

    #[test]
    fn createsurface_krok_za_krokem() {
        let ceka = |sel: bool| ocs_plugin_api::host::CommandOutcome {
            status: "waiting_input".into(),
            accepts: if sel { vec!["selection".into()] } else { Vec::new() },
            blocked_by: Some("command".into()),
            ..Default::default()
        };
        let hotovo = ocs_plugin_api::host::CommandOutcome { status: "completed".into(), prompt: "Surface 1 created".into(), ..Default::default() };
        let mut z = Zaznam(Vec::new(), vec![ceka(true), ceka(true), ceka(true), hotovo]);
        let zadani = Zadani { body: vec![Handle::new(1), Handle::new(2), Handle::new(3)], hrany: vec![Handle::new(9)], hranice: None };
        assert_eq!(vytvor(&mut z, &zadani).unwrap(), "Surface 1 created");
        assert_eq!(z.0, ["vyber 3", "Start { name: \"-CREATESURFACE\" }", "Selection", "vyber 1", "Selection", "Enter"]);
        assert!(vytvor(&mut Zaznam(Vec::new(), Vec::new()), &Zadani::default()).is_err());
    }
}

