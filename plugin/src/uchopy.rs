//! Režim „Posun bodů“: vlastní úchop Terénu na každém bodě (API v11).
//!
//! Úchop vykreslí a hlídá Open CAD Studio, tažení posílá pluginu. Během
//! tažení se značka i popisy bodu hýbou živě, po puštění se bod přesune
//! (výška zůstane) jedním krokem Zpět. Úchopy jsou jen zobrazení – do výkresu
//! se neukládají a po zapnutí režimu se ohlásí znovu.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use ocs_plugin_api::host::codec::types::Vector3;
use ocs_plugin_api::host::{
    CustomGripEvent, CustomGripPhase, CustomGripResponse, Document as CadDocument, EntityType, Handle, HostApi, PluginGrip,
    PluginGripShape, PreviewWire, MAX_PLUGIN_LIVE_ENTITIES,
};
use crate::lang::tr;
use teren::trf;

use crate::cogo;
use crate::vykres::{PresHostPrimo, PresKanal, Vykres};

/// Režim zapnutý.
pub static ZAPNUTO: AtomicBool = AtomicBool::new(false);
/// Právě se táhne úchop – pracovní vlákno počká (viz `vykres`).
pub static TAHNE: AtomicBool = AtomicBool::new(false);

/// Sady úchopů Terénu (posun bodů) a tras/profilů. Open CAD Studio drží jednu
/// sadu na plugin a výkres a každé ohlášení ji nahradí – proto se ohlašují
/// vždy obě. Každý výkres (karta) má své: úchop na objektu z jiného výkresu
/// by OCS odmítlo i s celou sadou.
#[derive(Default)]
struct Sady {
    body: Vec<PluginGrip>,
    trasy: Vec<PluginGrip>,
}

static SADY: Mutex<BTreeMap<u64, Sady>> = Mutex::new(BTreeMap::new());

/// Čí úchopy se ohlašují (druhá sada zůstane, jaká byla).
#[derive(Clone, Copy, PartialEq)]
pub enum Sada {
    Body,
    Trasy,
}

/// Nejvíc úchopů na plugin (limit Open CAD Studia; větší sadu odmítne celou).
pub const MAX_UCHOPU: usize = 4096;

/// Složí sadu k ohlášení: nejdřív trasy a profily, zbytek do limitu body.
/// Vrací i počet úchopů tras a bodů, které se do ní vešly.
fn sloz(trasy: &[PluginGrip], body: &[PluginGrip]) -> (Vec<PluginGrip>, usize, usize) {
    let t = trasy.len().min(MAX_UCHOPU);
    let b = body.len().min(MAX_UCHOPU - t);
    (trasy[..t].iter().chain(&body[..b]).cloned().collect(), t, b)
}

/// Hlášky už vypsané – úchopy se ohlašují po každé změně výkresu, hláška
/// stačí jednou. Znovu se povolí přepnutím režimu ([`hlasit_znovu`]).
static HLASENO_LIMIT: AtomicBool = AtomicBool::new(false);
static HLASENO_ODMITNUTI: AtomicBool = AtomicBool::new(false);

/// Uživatel přepnul režim úchopů – případná hláška se smí vypsat znovu.
pub fn hlasit_znovu() {
    HLASENO_LIMIT.store(false, Ordering::SeqCst);
    HLASENO_ODMITNUTI.store(false, Ordering::SeqCst);
}

/// Režim úchopů se vypnul: sada `ci` se zapomene ve všech výkresech, aby ji
/// neohlásila druhá sada.
pub fn zapomen(ci: Sada) {
    for s in SADY.lock().unwrap_or_else(|e| e.into_inner()).values_mut() {
        match ci {
            Sada::Body => s.body.clear(),
            Sada::Trasy => s.trasy.clear(),
        }
    }
}

/// Karta výkresu se zavřela.
pub fn karta_zavrena(tab: u64) {
    SADY.lock().unwrap_or_else(|e| e.into_inner()).remove(&tab);
}

/// Kam se úchopy ohlašují: přímo hostiteli, nebo kanálem z vlákna.
pub trait Ohlaseni {
    /// Karta výkresu, kterému úchopy patří.
    fn karta(&mut self) -> u64;
    fn posli_uchopy(&mut self, g: Vec<PluginGrip>) -> Result<(), String>;
    fn zprava(&mut self, z: &str);
}

impl Ohlaseni for dyn HostApi + '_ {
    fn karta(&mut self) -> u64 {
        self.tab_id()
    }
    fn posli_uchopy(&mut self, g: Vec<PluginGrip>) -> Result<(), String> {
        self.set_plugin_grips(crate::MANIFEST.id, g)
    }
    fn zprava(&mut self, z: &str) {
        self.push_info(z)
    }
}

impl Ohlaseni for PresKanal {
    fn karta(&mut self) -> u64 {
        PresKanal::karta(self)
    }
    fn posli_uchopy(&mut self, g: Vec<PluginGrip>) -> Result<(), String> {
        self.uchopy(g)
    }
    fn zprava(&mut self, z: &str) {
        self.info(z)
    }
}

/// Ohlásí úchopy Open CAD Studiu (jediné místo, kudy úchopy jdou). Dodrží
/// limit a jednou napíše, když se úchopy nevejdou nebo je OCS odmítne.
/// Vrací, kolik úchopů ze sady `g` je ve výkrese; `Err` = OCS sadu odmítlo.
pub fn ohlas(kam: &mut (impl Ohlaseni + ?Sized), ci: Sada, g: Vec<PluginGrip>) -> Result<usize, ()> {
    let tab = kam.karta();
    let (sada, t, b, tras, bodu) = {
        let mut vse = SADY.lock().unwrap_or_else(|e| e.into_inner());
        let s = vse.entry(tab).or_default();
        match ci {
            Sada::Body => s.body = g,
            Sada::Trasy => s.trasy = g,
        }
        let (sada, t, b) = sloz(&s.trasy, &s.body);
        (sada, t, b, s.trasy.len(), s.body.len())
    };
    let mut r = kam.posli_uchopy(sada.clone());
    if r.as_ref().is_err_and(|e| e.contains("does not exist")) {
        // Druhá sada může mít úchop na právě smazaném objektu (obnovuje ji jiné
        // vlákno, za okamžik se ohlásí nová) – zatím ukázat aspoň svou.
        let jen_moje = if ci == Sada::Body { sada[t..].to_vec() } else { sada[..t].to_vec() };
        r = kam.posli_uchopy(jen_moje);
    }
    if let Err(e) = r {
        if !HLASENO_ODMITNUTI.swap(true, Ordering::SeqCst) {
            kam.zprava(&trf!("Terén: Open CAD Studio úchopy nepřijalo, ve výkrese se nemusí ukázat správně ({}).", "Terén: Open CAD Studio did not accept the grips, they may not show correctly in the drawing ({}).", e));
        }
        return Err(());
    }
    if (t < tras || b < bodu) && !HLASENO_LIMIT.swap(true, Ordering::SeqCst) {
        kam.zprava(&trf!(
            "Terén: Open CAD Studio dovolí nejvýš {} úchopů. Bez úchopu zůstalo bodů: {}, úchopů tras a profilů: {}.",
            "Terén: Open CAD Studio allows at most {} grips. Left without a grip – points: {}, alignment and profile grips: {}.",
            MAX_UCHOPU, bodu - b, tras - t
        ));
    }
    Ok(if ci == Sada::Body { b } else { t })
}

struct Tah {
    handle: Handle,
    start: [f64; 3],
    /// Bod a jeho grafika v poloze před tažením.
    objekty: Vec<EntityType>,
}

static TAH: Mutex<Option<Tah>> = Mutex::new(None);

pub fn zapnuto() -> bool {
    ZAPNUTO.load(Ordering::SeqCst)
}

/// Úchopy pro všechny body výkresu (prázdné, když je režim vypnutý).
/// Limit hlídá až [`ohlas`].
pub fn uchopy(doc: &CadDocument) -> Vec<PluginGrip> {
    if !zapnuto() {
        return Vec::new();
    }
    cogo::body(doc)
        .iter()
        .map(|b| PluginGrip {
            xy_plane: false,
            grip_id: b.handle.value(),
            anchor: Some(b.handle),
            point: [b.bod.x, b.bod.y, b.bod.z],
            axis: None,
            shape: PluginGripShape::Circle,
        })
        .collect()
}

fn posunuty(e: &EntityType, dx: f64, dy: f64) -> EntityType {
    let mut e = e.clone();
    e.as_entity_mut().translate(Vector3::new(dx, dy, 0.0));
    e
}

fn zivy_nahled(t: &Tah, p: [f64; 3]) -> CustomGripResponse {
    let (dx, dy) = (p[0] - t.start[0], p[1] - t.start[1]);
    let zive: Vec<(Handle, EntityType)> =
        t.objekty.iter().take(MAX_PLUGIN_LIVE_ENTITIES).map(|e| (e.common().handle, posunuty(e, dx, dy))).collect();
    let cara = PreviewWire::line(t.start, [p[0], p[1], t.start[2]], Some([1.0, 0.8, 0.2, 1.0]));
    CustomGripResponse { preview: vec![cara], live_entities: zive, ..Default::default() }
}

/// Tažení úchopu bodu (volá Open CAD Studio).
pub fn udalost(host: &mut dyn HostApi, ev: CustomGripEvent) -> CustomGripResponse {
    match ev.phase {
        CustomGripPhase::Begin => {
            TAHNE.store(true, Ordering::SeqCst);
            let doc = host.document().clone();
            let Some(bv) = cogo::body(&doc).into_iter().find(|b| b.handle.value() == ev.grip_id) else {
                TAHNE.store(false, Ordering::SeqCst);
                return CustomGripResponse::default();
            };
            let mut objekty: Vec<EntityType> = Vec::new();
            let mut handly = vec![bv.handle];
            handly.extend(cogo::grafika_bodu(&doc, &[[bv.bod.x, bv.bod.y]]));
            for e in doc.model_space_entities() {
                if handly.contains(&e.common().handle) {
                    objekty.push(e.clone());
                }
            }
            let t = Tah { handle: bv.handle, start: [bv.bod.x, bv.bod.y, bv.bod.z], objekty };
            let r = zivy_nahled(&t, ev.point);
            *TAH.lock().unwrap_or_else(|e| e.into_inner()) = Some(t);
            r
        }
        CustomGripPhase::Move => match TAH.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            Some(t) => zivy_nahled(t, ev.point),
            None => CustomGripResponse::default(),
        },
        CustomGripPhase::Cancel => {
            *TAH.lock().unwrap_or_else(|e| e.into_inner()) = None;
            TAHNE.store(false, Ordering::SeqCst);
            CustomGripResponse::default()
        }
        CustomGripPhase::Settle => {
            let tah = TAH.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(t) = tah {
                let (dx, dy) = (ev.point[0] - t.start[0], ev.point[1] - t.start[1]);
                if dx.hypot(dy) > 1e-6 {
                    posun(host, t.handle, dx, dy);
                }
            }
            TAHNE.store(false, Ordering::SeqCst);
            CustomGripResponse::default()
        }
    }
}

fn posun(host: &mut dyn HostApi, h: Handle, dx: f64, dy: f64) {
    // celý posun (bod, smazání a vložení grafiky) = jeden krok Zpět
    host.begin_undo_group(tr("Posun bodu", "Move point"));
    posun_bez_skupiny(host, h, dx, dy);
    host.end_undo_group();
}

fn posun_bez_skupiny(host: &mut dyn HostApi, h: Handle, dx: f64, dy: f64) {
    let mut v = PresHostPrimo(host);
    let Ok(doc) = v.dokument() else { return };
    let Some(bv) = cogo::body(&doc).into_iter().find(|b| b.handle == h) else { return };
    let novy = teren::body::Bod { x: bv.bod.x + dx, y: bv.bod.y + dy, ..bv.bod.clone() };
    let styl = bv.styl.clone();
    match cogo::uprav_body(&mut v, &doc, &[(bv, novy, styl)], tr("Posun bodu", "Move point")) {
        Ok(_) => v.hotovo(),
        Err(e) => v.chyba(&trf!("Terén: posun bodu: {}", "Terén: move point: {}", e)),
    }
    // úchopy znovu – bod je jinde
    if let Ok(doc) = v.dokument() {
        let _ = ohlas(&mut *v.0, Sada::Body, uchopy(&doc));
    }
}

#[cfg(test)]
mod testy {
    use super::*;

    fn sada(od: u64, n: u64) -> Vec<PluginGrip> {
        (od..od + n)
            .map(|i| PluginGrip { xy_plane: false, grip_id: i, anchor: None, point: [i as f64, 0.0, 0.0], axis: None, shape: PluginGripShape::Circle })
            .collect()
    }

    fn id(g: &[PluginGrip]) -> Vec<u64> {
        g.iter().map(|x| x.grip_id).collect()
    }

    #[test]
    fn trasy_maji_prednost_pred_body() {
        let trasy = sada(crate::tra::uchopy::ZNACKA, 50);
        let body = sada(1, 5000);
        let (g, t, b) = sloz(&trasy, &body);
        assert_eq!((g.len(), t, b), (4096, 50, 4046));
        assert_eq!(id(&g[..50]), id(&trasy));
        assert_eq!(id(&g[50..]), id(&body[..4046]));
        // vejde se všechno
        assert_eq!(sloz(&trasy, &body[..10]).0.len(), 60);
        // samotné trasy přes limit
        let (g, t, b) = sloz(&sada(1, 5000), &body);
        assert_eq!((g.len(), t, b), (4096, 4096, 0));
    }

    /// Náhrada OCS: přijme nejvýš limit, nebo odmítne všechno.
    struct Ocs {
        karta: u64,
        odmita: bool,
        /// Úchop s tímto číslem je na objektu, který ve výkrese není.
        chybi: Option<u64>,
        sady: Vec<usize>,
        zpravy: Vec<String>,
    }

    fn ocs(karta: u64) -> Ocs {
        Ocs { karta, odmita: false, chybi: None, sady: Vec::new(), zpravy: Vec::new() }
    }

    impl Ohlaseni for Ocs {
        fn karta(&mut self) -> u64 {
            self.karta
        }
        fn posli_uchopy(&mut self, g: Vec<PluginGrip>) -> Result<(), String> {
            self.sady.push(g.len());
            if g.iter().any(|x| Some(x.grip_id) == self.chybi) {
                return Err("grip anchors entity, which does not exist".into());
            }
            if self.odmita || g.len() > MAX_UCHOPU { Err("cap".into()) } else { Ok(()) }
        }
        fn zprava(&mut self, z: &str) {
            self.zpravy.push(z.into());
        }
    }

    #[test]
    fn kazdy_vykres_ma_sve_uchopy() {
        let (mut a, mut b) = (ocs(901), ocs(902));
        assert_eq!(ohlas(&mut a, Sada::Body, sada(1, 100)), Ok(100));
        assert_eq!(ohlas(&mut b, Sada::Trasy, sada(5000, 7)), Ok(7));
        assert_eq!(b.sady, vec![7], "body prvního výkresu do druhého nepatří");
        assert_eq!(ohlas(&mut a, Sada::Trasy, sada(6000, 3)), Ok(3));
        assert_eq!(a.sady, vec![100, 103]);
        karta_zavrena(901);
        assert_eq!(ohlas(&mut a, Sada::Trasy, sada(6000, 3)), Ok(3));
        assert_eq!(a.sady, vec![100, 103, 3]);
    }

    #[test]
    fn smazany_objekt_druhe_sady_neshodi_uchopy() {
        let mut o = ocs(903);
        let _ = ohlas(&mut o, Sada::Body, sada(1, 10));
        o.chybi = Some(4);
        assert_eq!(ohlas(&mut o, Sada::Trasy, sada(7000, 5)), Ok(5));
        // 15 = odmítnutý pokus s oběma sadami, 5 = jen vlastní sada
        assert_eq!(o.sady, vec![10, 15, 5]);
        assert!(o.zpravy.is_empty(), "{:?}", o.zpravy);
    }

    #[test]
    fn hlaska_jen_jednou() {
        let mut o = ocs(904);
        hlasit_znovu();
        assert_eq!(ohlas(&mut o, Sada::Trasy, sada(crate::tra::uchopy::ZNACKA, 50)), Ok(50));
        assert!(o.zpravy.is_empty());
        for _ in 0..3 {
            assert_eq!(ohlas(&mut o, Sada::Body, sada(1, 5000)), Ok(4046));
        }
        assert_eq!(o.zpravy.len(), 1, "{:?}", o.zpravy);
        o.odmita = true;
        for _ in 0..3 {
            assert_eq!(ohlas(&mut o, Sada::Body, sada(1, 5000)), Err(()));
        }
        assert_eq!(o.zpravy.len(), 2, "{:?}", o.zpravy);
        // po přepnutí režimu znovu
        hlasit_znovu();
        let _ = ohlas(&mut o, Sada::Body, sada(1, 5000));
        assert_eq!(o.zpravy.len(), 3);
        assert_eq!(o.sady, vec![50, 4096, 4096, 4096, 4096, 4096, 4096, 4096]);
    }
}
