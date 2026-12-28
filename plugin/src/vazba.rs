//! Propojení povrchu Terénu s nativním povrchem Open CAD Studia, který z něj
//! vznikl, a převzetí úprav udělaných příkazy OCS (SURFACESWAPEDGE,
//! SURFACEADDPOINT, SURFACEDELETEPOINT, SURFACERAISE…).
//!
//! OCS si každou úpravu připíše do definic nativního povrchu a dá jí trvalý
//! GUID. Terén si u povrchu pamatuje handle nativního povrchu, GUID jeho
//! první definice (pozná, že je to pořád týž povrch) a GUID úprav, které už
//! převzal. Co je v definicích navíc, čeká na převzetí; převzatá úprava,
//! která z definic zmizela (Zpět v OCS), se při převzetí odebere.

use std::collections::{HashMap, HashSet};

use ocs_plugin_api::host::codec::classes::aec::civil::{TinDefinition, TinOperation};
use ocs_plugin_api::host::codec::entities::ExtendedEntityData;
use ocs_plugin_api::host::{Document as CadDocument, EntityType, Handle};
use teren::povrch::{Editace, Povrch};
use teren::trf;

use crate::lang::tr;
use crate::povrch_ocs::PovrchOcs;
use crate::povrchy::{self, StatUlozena, Uprava, ZaznamPovrchu};

pub type Guid = [u8; 16];

/// Vazba na nativní povrch, uložená v záznamu povrchu Terénu.
#[derive(Clone, Debug, PartialEq)]
pub struct Vazba {
    pub handle: Handle,
    /// GUID první definice nativního povrchu.
    pub povrch: Guid,
    /// GUID úprav z OCS, které už Terén zpracoval.
    pub prevzate: Vec<Guid>,
}

pub fn guid_text(g: &Guid) -> String {
    g.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn guid_z_textu(t: &str) -> Option<Guid> {
    if t.len() != 32 || !t.is_ascii() {
        return None;
    }
    let mut g = [0; 16];
    for (i, b) in g.iter_mut().enumerate() {
        *b = u8::from_str_radix(&t[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(g)
}

/// Definice nativního povrchu (`None` = objekt není, nebo nejdou přečíst).
fn definice(doc: &CadDocument, h: Handle) -> Option<Vec<TinDefinition>> {
    let EntityType::Extended(x) = doc.get_entity(h)? else { return None };
    let ExtendedEntityData::Civil(a) = &x.data else { return None };
    if a.dxf_name != crate::povrch_ocs::TRIDA {
        return None;
    }
    a.tin_definitions().map(|(d, _)| d)
}

/// Nová vazba na nativní povrch, jak teď ve výkrese je.
pub fn nova(doc: &CadDocument, h: Handle) -> Option<Vazba> {
    let d = definice(doc, h)?;
    let povrch = d.first()?.id;
    Some(Vazba { handle: h, povrch, prevzate: d[1..].iter().map(|d| d.id).collect() })
}

/// Úpravy v OCS proti tomu, co už Terén převzal.
#[derive(Clone, Debug, Default)]
pub struct Zmeny {
    pub nove: Vec<(Guid, TinOperation)>,
    pub zrusene: Vec<Guid>,
}

impl Zmeny {
    pub fn pocet(&self) -> usize {
        self.nove.len() + self.zrusene.len()
    }
}

/// Změny v propojeném nativním povrchu; `None` = povrch není propojený nebo
/// nativní povrch už ve výkrese není.
pub fn zmeny(doc: &CadDocument, z: &ZaznamPovrchu) -> Option<Zmeny> {
    let v = z.vazba.as_ref()?;
    let d = definice(doc, v.handle)?;
    if d.first()?.id != v.povrch {
        return None;
    }
    let ted: HashSet<Guid> = d[1..].iter().map(|d| d.id).collect();
    Some(Zmeny {
        nove: d[1..].iter().filter(|d| !v.prevzate.contains(&d.id)).map(|d| (d.id, d.operation.clone())).collect(),
        zrusene: v.prevzate.iter().filter(|g| !ted.contains(*g)).copied().collect(),
    })
}

/// Jak se úpravy převzaly.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Prevzeti {
    pub pridano: usize,
    pub zruseno: usize,
    /// Úpravy, které v povrchu Terénu nejde udělat (s důvodem).
    pub nejde: Vec<String>,
}

/// Povrch Terénu ve stavu po dosud převzatých úpravách – k němu se hledají
/// vrcholy a hrany. Znovu se počítá, jen když je to potřeba.
struct Stav<'a> {
    def: teren::povrch::Definice,
    povrch: Option<Povrch>,
    z: &'a mut ZaznamPovrchu,
    guid: Guid,
    /// Hrany nativního povrchu po všech úpravách.
    ocs: HashSet<(Uzel, Uzel)>,
}

impl Stav<'_> {
    fn povrch(&mut self) -> Result<&mut Povrch, String> {
        if self.povrch.is_none() {
            self.povrch = Some(Povrch::z_definice(&self.def, 0.001).map_err(|e| e.to_string())?);
        }
        self.povrch.as_mut().ok_or_else(String::new)
    }

    /// Zapíše úpravu; `prepocitat` = síť se musí spočítat znovu.
    fn pridej(&mut self, e: Editace, prepocitat: bool) {
        self.def.editace.push(e.clone());
        self.z.upravy.push(Uprava { e, zapnuto: true, ocs: Some(self.guid) });
        if prepocitat {
            self.povrch = None;
        }
    }

    fn vrchol(&mut self, x: f64, y: f64) -> Result<[f64; 3], String> {
        // OCS zapisuje přesnou polohu vrcholu
        let p = self.povrch()?;
        let i = p.nejblizsi_vrchol(x, y, 0.01).ok_or_else(|| tr("povrch Terénu tam nemá vrchol", "the Terén surface has no vertex there").to_string())?;
        let (x, y, z) = p.globalni(i);
        Ok([x, y, z])
    }

    /// Smaže bod jako OCS: vnitřní vyjme ze sítě a okolí nechá, na okraji
    /// povrchu se síť spočítá znovu bez něj.
    fn vyjmi(&mut self, x: f64, y: f64) -> Result<[f64; 3], String> {
        let v = self.vrchol(x, y)?;
        let p = self.povrch()?;
        let i = p.nejblizsi_vrchol(x, y, 0.01);
        let uvnitr = i.is_some_and(|i| p.okoli_vrcholu(i).is_some());
        if !uvnitr && p.povinne_hrany.iter().any(|&(a, b)| Some(a) == i || Some(b) == i) {
            return Err(tr("bod drží hranice nebo díra povrchu; upravte v Terénu její čáru", "the point is held by the surface boundary or a hole; edit its line in Terén").into());
        }
        let bod = [v[0], v[1]];
        self.pridej(if uvnitr { Editace::VyjmoutBod(bod) } else { Editace::OdebratBod(bod) }, true);
        Ok(v)
    }

    fn hrana(&mut self, x: f64, y: f64) -> Result<(usize, usize), String> {
        self.povrch()?.nejblizsi_hrana(x, y).map(|h| h.0).ok_or_else(|| tr("povrch Terénu tam nemá hranu", "the Terén surface has no edge there").to_string())
    }

    /// Hrana, kterou OCS otočilo. Když je jich ke kliknutí stejně blízko víc
    /// (nejblíž je společný vrchol), je to ta, kterou nativní povrch už nemá.
    fn otocena_hrana(&mut self, x: f64, y: f64) -> Result<(usize, usize), String> {
        let prvni = self.hrana(x, y)?;
        let p = self.povrch.as_ref().ok_or_else(String::new)?;
        let g = |i: usize| {
            let (x, y, _) = p.globalni(i);
            (x, y)
        };
        let odstup = |(a, b): (usize, usize)| {
            let (a, b) = (g(a), g(b));
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
            (a.0 + t * dx - x).hypot(a.1 + t * dy - y)
        };
        let zmizela = |(a, b): (usize, usize)| !self.ocs.contains(&hrana_uzlu(uzel(g(a).0, g(a).1), uzel(g(b).0, g(b).1)));
        if zmizela(prvni) {
            return Ok(prvni);
        }
        let mez = odstup(prvni) + 1e-6;
        let mut stejne: Vec<(usize, usize)> = p
            .trojuhelniky
            .iter()
            .flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])])
            .map(|(a, b)| (a.min(b), a.max(b)))
            .filter(|&h| odstup(h) <= mez && zmizela(h) && p.clone().otoc_hranu(h.0, h.1).is_ok())
            .collect();
        stejne.sort_unstable();
        Ok(stejne.first().copied().unwrap_or(prvni))
    }

    fn konce(&mut self, (a, b): (usize, usize)) -> Result<([f64; 2], [f64; 2]), String> {
        let p = self.povrch()?;
        let (a, b) = (p.globalni(a), p.globalni(b));
        Ok(([a.0, a.1], [b.0, b.1]))
    }

    /// V pravidelné mřížce jde čtverec rozdělit oběma úhlopříčkami stejně
    /// dobře a po smazání bodu může Terén zvolit jinou než OCS. Otočí hrany,
    /// které vznikly až přepočtem (nejsou v `puvodni`) a OCS má druhou
    /// úhlopříčku. Hrany, které se nezměnily, nechá – mohl je upravit uživatel.
    fn srovnej_hrany(&mut self, puvodni: &HashSet<(Uzel, Uzel)>) -> Result<(), String> {
        let ocs = self.ocs.clone();
        // jedno otočení může umožnit další
        for _ in 0..10 {
            let p = self.povrch()?;
            let u = |i: usize| {
                let (x, y, _) = p.globalni(i);
                uzel(x, y)
            };
            let mut protejsi: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
            for t in &p.trojuhelniky {
                for (a, b, c) in [(t[0], t[1], t[2]), (t[1], t[2], t[0]), (t[2], t[0], t[1])] {
                    protejsi.entry((a.min(b), a.max(b))).or_default().push(c);
                }
            }
            let mut otocit: Vec<(usize, usize)> = protejsi
                .into_iter()
                .filter(|((a, b), c)| {
                    let h = hrana_uzlu(u(*a), u(*b));
                    c.len() == 2 && !ocs.contains(&h) && !puvodni.contains(&h) && ocs.contains(&hrana_uzlu(u(c[0]), u(c[1])))
                })
                .map(|(h, _)| h)
                .collect();
            otocit.sort_unstable();
            let mut zmena = false;
            for (a, b) in otocit {
                let (ka, kb) = self.konce((a, b))?;
                if self.povrch()?.otoc_hranu(a, b).is_ok() {
                    self.pridej(Editace::OtocitHranu(ka, kb), false);
                    zmena = true;
                }
            }
            if !zmena {
                break;
            }
        }
        Ok(())
    }

    fn proved(&mut self, op: &TinOperation) -> Result<(), String> {
        match op {
            TinOperation::SwapEdge(p) => {
                let (a, b) = self.otocena_hrana(p.x, p.y)?;
                let (ka, kb) = self.konce((a, b))?;
                self.povrch()?.otoc_hranu(a, b).map_err(String::from)?;
                self.pridej(Editace::OtocitHranu(ka, kb), false);
            }
            TinOperation::AddVertex(p) => {
                // mimo povrch nemá co rozdělit – přidá se jako obyčejný bod;
                // za hranicí a v díře OCS povrch nezmění
                let uvnitr = self.povrch()?.trojuhelnik_v_bode(p.x, p.y).is_some();
                let v = |c: &Vec<[f64; 2]>| teren::povrch::uvnitr(c, p.x, p.y);
                if !uvnitr && (self.def.diry.iter().any(v) || !(self.def.hranice.is_empty() || self.def.hranice.iter().any(v))) {
                    return Err(tr("bod leží za hranicí povrchu nebo v díře", "the point lies outside the surface boundary or in a hole").into());
                }
                let bod = [p.x, p.y, p.z];
                self.pridej(if uvnitr { Editace::VlozitBod(bod) } else { Editace::PridatBod(bod) }, true);
            }
            TinOperation::DeleteVertex(p) => {
                self.vyjmi(p.x, p.y)?;
            }
            TinOperation::VertexElevation(p) => {
                let v = self.vrchol(p.x, p.y)?;
                self.pridej(Editace::VlozitBod([v[0], v[1], p.z]), true);
            }
            TinOperation::MoveVertex { from, to } => {
                let v = self.vyjmi(from.x, from.y)?;
                self.pridej(Editace::VlozitBod([to.x, to.y, v[2]]), true);
            }
            TinOperation::AddLine(a, b) => {
                let (a, b) = (self.vrchol(a.x, a.y)?, self.vrchol(b.x, b.y)?);
                self.pridej(Editace::PridatHranu([a[0], a[1]], [b[0], b[1]]), true);
            }
            TinOperation::DeleteLine(p) => {
                let h = self.hrana(p.x, p.y)?;
                let (a, b) = self.konce(h)?;
                self.pridej(Editace::SmazatHranu(a, b), true);
            }
            TinOperation::Raise(d) => self.pridej(Editace::Zvednout(*d), true),
            _ => return Err(tr("Terén takovou úpravu nemá", "Terén has no such edit").into()),
        }
        Ok(())
    }
}

fn nazev(op: &TinOperation) -> &'static str {
    match op {
        TinOperation::SwapEdge(_) => tr("otočení hrany", "edge swap"),
        TinOperation::AddVertex(_) => tr("přidání bodu", "point addition"),
        TinOperation::DeleteVertex(_) => tr("odebrání bodu", "point removal"),
        TinOperation::VertexElevation(_) => tr("změna výšky bodu", "point elevation change"),
        TinOperation::MoveVertex { .. } => tr("posun bodu", "point move"),
        TinOperation::AddLine(..) => tr("přidání hrany", "edge addition"),
        TinOperation::DeleteLine(_) => tr("smazání hrany", "edge deletion"),
        TinOperation::Raise(_) => tr("zvednutí povrchu", "surface raise"),
        TinOperation::Smooth { .. } => tr("vyhlazení", "smoothing"),
        TinOperation::Boundary { .. } => tr("hranice", "boundary"),
        TinOperation::Breaklines(..) => tr("spojnice", "breaklines"),
        _ => tr("jiná změna definice", "other definition change"),
    }
}

/// Převezme úpravy z propojeného nativního povrchu do seznamu úprav `z`.
/// Do výkresu nezapisuje – to udělá následný přepočet povrchu.
pub fn prevezmi(doc: &CadDocument, z: &mut ZaznamPovrchu) -> Result<Prevzeti, String> {
    let zm = zmeny(doc, z).ok_or_else(|| tr("povrch není propojený s nativním povrchem OCS", "the surface is not linked to a native OCS surface").to_string())?;
    let mut r = Prevzeti { zruseno: zm.zrusene.len(), ..Default::default() };
    z.upravy.retain(|u| !u.ocs.is_some_and(|g| zm.zrusene.contains(&g)));
    if let Some(v) = &mut z.vazba {
        v.prevzate.retain(|g| !zm.zrusene.contains(g));
        v.prevzate.extend(zm.nove.iter().map(|n| n.0));
    }
    if zm.nove.is_empty() {
        return Ok(r);
    }
    let def = povrchy::definice(doc, z).definice;
    // po smazání bodu nemusí být úhlopříčky v okolí stejné jako v OCS
    let mazani = zm.nove.iter().rev().find(|n| matches!(n.1, TinOperation::DeleteVertex(_) | TinOperation::MoveVertex { .. })).map(|n| n.0);
    let puvodni = mazani.and_then(|_| Povrch::z_definice(&def, 0.001).ok()).map(|p| hrany(&p));
    let nativni = z.vazba.as_ref().map(|v| crate::povrch_ocs::trojuhelniky(doc, v.handle)).unwrap_or_default();
    let ocs = nativni
        .iter()
        .flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])])
        .map(|(a, b)| hrana_uzlu(uzel(a[0], a[1]), uzel(b[0], b[1])))
        .collect();
    let mut stav = Stav { def, povrch: None, z, guid: [0; 16], ocs };
    for (guid, op) in &zm.nove {
        stav.guid = *guid;
        match stav.proved(op) {
            Ok(()) => r.pridano += 1,
            Err(duvod) => r.nejde.push(format!("{} – {duvod}", nazev(op))),
        }
    }
    if let (Some(guid), Some(puvodni)) = (mazani, puvodni) {
        stav.guid = guid;
        stav.srovnej_hrany(&puvodni)?;
    }
    Ok(r)
}

/// Vrchol podle polohy na milimetry – nativní povrch má souřadnice zaokrouhlené.
type Uzel = (i64, i64);

fn uzel(x: f64, y: f64) -> Uzel {
    ((x * 1000.0).round() as i64, (y * 1000.0).round() as i64)
}

fn hrana_uzlu(a: Uzel, b: Uzel) -> (Uzel, Uzel) {
    (a.min(b), a.max(b))
}

fn hrany(p: &Povrch) -> HashSet<(Uzel, Uzel)> {
    let u = |i: usize| {
        let (x, y, _) = p.globalni(i);
        uzel(x, y)
    };
    p.trojuhelniky.iter().flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]).map(|(a, b)| hrana_uzlu(u(a), u(b))).collect()
}

/// Mají oba povrchy stejné trojúhelníky? Porovnává počet, plochy a výšky.
pub fn shodne(p: &PovrchOcs, s: &StatUlozena) -> bool {
    let blizko = |a: f64, b: f64, tol: f64| (a - b).abs() <= tol + 1e-7 * b.abs();
    p.trojuhelniku == s.trojuhelniku
        && blizko(p.plocha_2d, s.plocha_2d, 0.001)
        && blizko(p.plocha_3d, s.plocha_3d, 0.001)
        && p.vysky.is_some_and(|(a, b)| blizko(a, s.z_min, 0.001) && blizko(b, s.z_max, 0.001))
}

/// Propojení pro okno Prospektoru.
#[derive(Clone, Debug, PartialEq)]
pub struct PrehledVazby {
    pub handle: Handle,
    pub jmeno: String,
    /// Změny z OCS, které čekají na převzetí.
    pub ceka: usize,
    /// Nativní povrch má jiné trojúhelníky než povrch Terénu.
    pub lisi: bool,
}

pub fn prehled(doc: &CadDocument, z: &ZaznamPovrchu) -> Option<PrehledVazby> {
    let zm = zmeny(doc, z)?;
    let p = crate::povrch_ocs::povrch(doc, z.vazba.as_ref()?.handle)?;
    Some(PrehledVazby { handle: p.handle, lisi: !shodne(&p, &z.stat), jmeno: p.jmeno, ceka: zm.pocet() })
}

/// Převezme úpravy z OCS, přepočítá povrch Terénu a vypíše výsledek.
/// Krok Zpět otevírá volající.
pub fn prevezmi_a_prestav(v: &mut dyn crate::vykres::Vykres, doc: CadDocument, z: &mut ZaznamPovrchu) -> Result<String, String> {
    let r = prevezmi(&doc, z)?;
    let nativni = z.vazba.as_ref().and_then(|v| crate::povrch_ocs::povrch(&doc, v.handle));
    let vysledek = povrchy::prestav_s(v, z, Some(doc))?;
    povrchy::vypis(v, z, &vysledek);
    v.hotovo();
    for n in &r.nejde {
        v.chyba(&trf!("⚠ Terén: úprava z OCS se nepřevzala: {}", "⚠ Terén: an edit from OCS was not taken over: {}", n));
    }
    let mut t = trf!("„{}“: z OCS převzato {} úprav", "\"{}\": {} edits taken over from OCS", z.jmeno, r.pridano);
    if r.zruseno > 0 {
        t.push_str(&trf!(", zrušeno {}", ", {} withdrawn", r.zruseno));
    }
    if !r.nejde.is_empty() {
        t.push_str(&trf!(", nepřevzato {}", ", {} not taken over", r.nejde.len()));
    }
    if nativni.is_some_and(|p| !shodne(&p, &z.stat)) {
        t.push_str(tr(
            " – trojúhelníky se od nativního povrchu trochu liší",
            " – the triangles differ from the native surface",
        ));
    }
    Ok(t)
}

#[cfg(test)]
mod testy {
    use super::*;
    use crate::vykres::Vykres;
    use ocs_plugin_api::host::codec::classes::aec::civil as c3d;
    use ocs_plugin_api::host::codec::types::{DxfVersion, Vector2, Vector3};
    use ocs_plugin_api::host::codec::xdata::ExtendedDataRecord;
    use ocs_plugin_api::host::{LayerConfig, TableOperation};
    use ocs_tin::definition::TinOperation as O;
    use teren::body::Bod;

    /// Výpočet povrchu z `ocs_tin`, jak ho kodeku nastavuje samo OCS.
    struct Vypocet;

    fn b3(p: Vector3) -> ocs_tin::Vector3 {
        ocs_tin::Vector3::new(p.x, p.y, p.z)
    }

    impl c3d::SurfaceEngine for Vypocet {
        fn build(&self, d: &[TinDefinition], _: c3d::TinCrossingElevation, vlozene: &[Vec<Vec<[Vector3; 3]>>], unit: f64) -> Option<(c3d::Triangulation, Vec<bool>)> {
            let v2 = |p: Vector2| ocs_tin::Vector2::new(p.x, p.y);
            let d: Vec<_> = d
                .iter()
                .map(|d| match &d.operation {
                    TinOperation::PasteSurface => O::PasteSurface,
                    TinOperation::AddVertex(p) => O::AddVertex(b3(*p)),
                    TinOperation::DeleteVertex(p) => O::DeleteVertex(v2(*p)),
                    TinOperation::MoveVertex { from, to } => O::MoveVertex { from: v2(*from), to: v2(*to) },
                    TinOperation::VertexElevation(p) => O::VertexElevation(b3(*p)),
                    TinOperation::SwapEdge(p) => O::SwapEdge(v2(*p)),
                    TinOperation::AddLine(a, b) => O::AddLine(v2(*a), v2(*b)),
                    TinOperation::DeleteLine(p) => O::DeleteLine(v2(*p)),
                    TinOperation::Raise(d) => O::Raise(*d),
                    _ => O::Other,
                })
                .map(ocs_tin::definition::TinDefinition::from)
                .collect();
            let vlozene: Vec<Vec<Vec<[ocs_tin::Vector3; 3]>>> = vlozene.iter().map(|p| p.iter().map(|s| s.iter().map(|t| t.map(b3)).collect()).collect()).collect();
            let (t, skryte) = ocs_tin::build::build_pasting(&d, Default::default(), &vlozene, unit)?;
            Some((c3d::Triangulation { vertices: t.vertices.iter().map(|p| Vector3::new(p.x, p.y, p.z)).collect(), triangles: t.triangles }, skryte))
        }
        fn overlay(&self, _: &[Vec<[Vector3; 3]>], _: c3d::MergeKeep, _: f64) -> Result<c3d::Overlay, String> {
            Err("test".into())
        }
        fn volume_overlay(&self, _: &[[Vector3; 3]], _: &[[Vector3; 3]], _: f64, _: &[(c3d::TinBoundaryType, Vec<Vec<Vector3>>)]) -> Result<c3d::Overlay, String> {
            Err("test".into())
        }
        fn grid_volume(&self, _: Vec<[Vector3; 3]>, _: Vec<[Vector3; 3]>, _: Vector2, _: f64) -> Result<c3d::GridNodes, String> {
            Err("test".into())
        }
    }

    /// Výkres v paměti: nativní povrch zakládá stejný kodek jako OCS.
    struct Pamet {
        doc: CadDocument,
        zpravy: Vec<String>,
        kroky: i32,
    }

    impl Vykres for Pamet {
        fn dokument(&mut self) -> Result<CadDocument, String> {
            Ok(self.doc.clone())
        }
        fn info(&mut self, t: &str) {
            self.zpravy.push(t.into());
        }
        fn vystup(&mut self, _: &str) {}
        fn chyba(&mut self, t: &str) {
            self.zpravy.push(format!("CHYBA {t}"));
        }
        fn zpet(&mut self, _: &str) {
            self.kroky += 1;
        }
        fn konec_kroku(&mut self) {
            self.kroky -= 1;
        }
        fn hotovo(&mut self) {}
        fn pridej(&mut self, e: Vec<EntityType>) -> Result<Vec<Handle>, String> {
            e.into_iter().map(|x| self.pridej_jednu(x)).collect()
        }
        fn pridej_jednu(&mut self, mut e: EntityType) -> Result<Handle, String> {
            e.common_mut().handle = Handle::new(0);
            self.doc.add_entity(e).map_err(|e| e.to_string())
        }
        fn uprav(&mut self, _: EntityType) -> bool {
            false
        }
        fn odeber(&mut self, h: Handle) -> bool {
            self.doc.remove_entity(h).is_some()
        }
        fn zapis_xdata(&mut self, h: Handle, r: ExtendedDataRecord) -> bool {
            self.doc.get_entity_mut(h).map(|e| crate::vykres::nastav_zaznam(e, r)).is_some()
        }
        fn tabulka(&mut self, op: TableOperation) -> Result<Handle, String> {
            match op {
                TableOperation::BlockCreate { entities, .. } => entities.into_iter().for_each(|h| {
                    self.doc.remove_entity(h);
                }),
                TableOperation::CivilTinSurfaceCreate { name, vertices, triangles, hidden, .. } => {
                    let v: Vec<Vector3> = vertices.iter().map(|q| Vector3::new(q[0], q[1], q[2])).collect();
                    let t: Vec<[usize; 3]> = triangles.iter().map(|q| q.map(|i| i as usize)).collect();
                    return c3d::add_tin_surface_from_triangles(&mut self.doc, &name, &v, &t, &hidden, None).map_err(|e| e.to_string());
                }
                _ => {}
            }
            Ok(Handle::new(1))
        }
        fn hladina(&mut self, _: LayerConfig) {}
        fn prikaz(&mut self, _: &str) -> bool {
            true
        }
        fn vyber(&mut self, _: Vec<Handle>) {}
        fn vybrane(&mut self) -> Vec<Handle> {
            Vec::new()
        }
        fn transakce(&mut self, _: &str, _: Vec<EntityType>) -> Result<(), String> {
            Err("test".into())
        }
        fn jen_zobrazeni(&mut self, _: Handle, _: bool) -> bool {
            true
        }
    }

    const X0: f64 = -742_400.0;
    const Y0: f64 = -1_041_300.0;

    /// Zvlněný terén 6 × 6 bodů, povrch Terénu a z něj propojený nativní povrch.
    fn propojeny() -> (Pamet, ZaznamPovrchu, Handle) {
        propojeny_s(2.5, false)
    }

    /// `rozptyl` 0 = pravidelná mřížka (triangulace není jednoznačná).
    /// `ohraniceny` přidá hranici, díru a spojnici přes obě.
    fn propojeny_s(rozptyl: f64, ohraniceny: bool) -> (Pamet, ZaznamPovrchu, Handle) {
        c3d::set_surface_engine(&Vypocet);
        let mut doc = CadDocument::new();
        doc.version = DxfVersion::AC1032;
        let body: Vec<Bod> = (0..36)
            .map(|i| {
                let (a, b) = ((i / 6) as f64, (i % 6) as f64);
                // rozházené, ať je triangulace jednoznačná
                let (dx, dy) = ((i as f64 * 2.4).sin() * rozptyl, (i as f64 * 1.7).cos() * rozptyl);
                Bod { cislo: (i + 1).to_string(), x: X0 + a * 10.0 + dx, y: Y0 + b * 10.0 + dy, z: 300.0 + (a * 0.9).sin() * 3.0 + (b * 1.3).cos() * 2.0, popis: String::new() }
            })
            .collect();
        let ro = crate::styly::Rozlisovac::new(&doc);
        for e in crate::import::objekty_importu(&body, &ro, 500.0, "test.txt", None, "") {
            doc.add_entity(e).unwrap();
        }
        let mut v = Pamet { doc, zpravy: Vec::new(), kroky: 0 };
        let mut z = ZaznamPovrchu::novy("T".into(), "Terén".into(), true);
        if ohraniceny {
            let hl = z.hladiny();
            let ctverec = |a: f64, b: f64| vec![[a + 0.7, a + 0.4], [b + 0.3, a - 0.6], [b - 0.4, b + 0.9], [a - 0.2, b - 0.8]];
            for (hladina, body, uzavrit) in [
                (hl.hranice, ctverec(6.0, 45.0), true),
                (hl.diry, ctverec(18.0, 31.0), true),
                (hl.spojnice, vec![[2.0, 13.0], [26.0, 23.5], [48.0, 37.0]], false),
            ] {
                let mut c = ocs_plugin_api::host::acadrust::entities::Polyline3D::from_points(body.iter().map(|q| Vector3::new(X0 + q[0], Y0 + q[1], 301.0)).collect());
                if uzavrit {
                    c.close();
                }
                c.common.layer = hladina;
                v.doc.add_entity(EntityType::Polyline3D(c)).unwrap();
            }
        }
        povrchy::prestav(&mut v, &mut z).unwrap();
        let doc = v.dokument().unwrap();
        v.kroky = 0;
        crate::povrch_ocs::z_terenu_a_vypis(&mut v, &doc, &z, &[]).unwrap();
        assert_eq!(v.kroky, 0, "krok Zpět zůstal otevřený");
        let z = zaznam(&v);
        let h = z.vazba.as_ref().expect("povrchy se propojily").handle;
        let p = prehled(&v.doc, &z).unwrap();
        assert_eq!((p.ceka, p.lisi, p.jmeno.as_str()), (0, false, "Terén"));
        (v, z, h)
    }

    fn zaznam(v: &Pamet) -> ZaznamPovrchu {
        povrchy::povrchy(&v.doc).pop().expect("záznam povrchu")
    }

    fn uprav_v_ocs(v: &mut Pamet, h: Handle, op: TinOperation) {
        c3d::add_tin_surface_edit(&mut v.doc, h, op).expect("úprava v OCS");
    }

    /// Převezme úpravy a vrátí záznam, jak je uložený ve výkrese.
    fn prevezmi_vse(v: &mut Pamet) -> (ZaznamPovrchu, String) {
        let mut z = zaznam(v);
        let doc = v.dokument().unwrap();
        let t = prevezmi_a_prestav(v, doc, &mut z).unwrap();
        (zaznam(v), t)
    }

    fn sit(v: &Pamet) -> Povrch {
        Povrch::z_definice(&povrchy::definice(&v.doc, &zaznam(v)).definice, 0.001).unwrap()
    }

    /// Střed vnitřní hrany, kterou jde otočit.
    fn otocitelna(v: &Pamet) -> Vector2 {
        let p = sit(v);
        for t in &p.trojuhelniky {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                if p.clone().otoc_hranu(a, b).is_ok() {
                    let (a, b) = (p.globalni(a), p.globalni(b));
                    return Vector2::new((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
                }
            }
        }
        panic!("žádná hrana nejde otočit");
    }

    /// Vrchol nativního povrchu nejblíž bodu – jako příkazy OCS, které polohu
    /// berou přesně ze svého povrchu (hledají ji s tolerancí 1e-9 m).
    fn vrchol_ocs(v: &Pamet, h: Handle, x: f64, y: f64) -> Vector3 {
        let d = |q: &[f64; 3]| (q[0] - x).hypot(q[1] - y);
        let q = crate::povrch_ocs::trojuhelniky(&v.doc, h).into_iter().flatten().min_by(|a, b| d(a).total_cmp(&d(b))).unwrap();
        Vector3::new(q[0], q[1], q[2])
    }

    #[test]
    fn otoceni_hrany_z_ocs() {
        let (mut v, _, h) = propojeny();
        let p = otocitelna(&v);
        uprav_v_ocs(&mut v, h, TinOperation::SwapEdge(p));
        let pred = prehled(&v.doc, &zaznam(&v)).unwrap();
        assert_eq!((pred.ceka, pred.lisi), (1, true));
        let (z, t) = prevezmi_vse(&mut v);
        assert!(matches!(z.upravy[..], [Uprava { e: Editace::OtocitHranu(..), zapnuto: true, ocs: Some(_) }]), "{:?}", z.upravy);
        let po = prehled(&v.doc, &z).unwrap();
        assert_eq!((po.ceka, po.lisi), (0, false), "{t}");
        assert!(!povrchy::zastaraly(&v.doc, &z));
        // podruhé už není co převzít
        assert_eq!(prevezmi(&v.doc, &mut z.clone()).unwrap(), Prevzeti::default());
    }

    #[test]
    fn zvednuti_vyska_a_smazani_bodu_z_ocs() {
        let (mut v, _, h) = propojeny();
        let b = vrchol_ocs(&v, h, X0 + 25.0, Y0 + 25.0);
        uprav_v_ocs(&mut v, h, TinOperation::Raise(1.25));
        uprav_v_ocs(&mut v, h, TinOperation::VertexElevation(Vector3::new(b.x, b.y, 310.0)));
        let (z, t) = prevezmi_vse(&mut v);
        assert_eq!(z.upravy.len(), 2, "{:?}", z.upravy);
        assert_eq!(prehled(&v.doc, &z).unwrap(), PrehledVazby { handle: h, jmeno: "Terén".into(), ceka: 0, lisi: false }, "{t}");
        assert!((sit(&v).vyska(b.x, b.y).unwrap() - 310.0).abs() < 1e-6);

        uprav_v_ocs(&mut v, h, TinOperation::DeleteVertex(Vector2::new(b.x, b.y)));
        let (z, _) = prevezmi_vse(&mut v);
        assert_eq!(zmeny(&v.doc, &z).unwrap().pocet(), 0);
        assert!(sit(&v).nejblizsi_vrchol(b.x, b.y, 0.01).is_none(), "bod z povrchu zmizel");
        assert_eq!(crate::povrch_ocs::povrch(&v.doc, h).unwrap().trojuhelniku, z.stat.trojuhelniku);
    }

    #[test]
    fn pridani_bodu_z_ocs() {
        let (mut v, _, h) = propojeny();
        let (x, y) = (X0 + 27.3, Y0 + 21.9);
        uprav_v_ocs(&mut v, h, TinOperation::AddVertex(Vector3::new(x, y, 305.5)));
        let (z, _) = prevezmi_vse(&mut v);
        assert_eq!(z.upravy.len(), 1);
        assert!((sit(&v).vyska(x, y).unwrap() - 305.5).abs() < 1e-6);
        assert_eq!(crate::povrch_ocs::povrch(&v.doc, h).unwrap().trojuhelniku, z.stat.trojuhelniku);
    }

    #[test]
    fn zpet_v_ocs_upravu_zrusi() {
        let (mut v, _, h) = propojeny();
        let puvodni = v.doc.get_entity(h).unwrap().clone();
        let p = otocitelna(&v);
        uprav_v_ocs(&mut v, h, TinOperation::SwapEdge(p));
        let _ = prevezmi_vse(&mut v);
        // Zpět v OCS vrátí objekt, jak byl před úpravou
        *v.doc.get_entity_mut(h).unwrap() = puvodni;
        let zm = zmeny(&v.doc, &zaznam(&v)).unwrap();
        assert_eq!((zm.nove.len(), zm.zrusene.len()), (0, 1));
        let (z, _) = prevezmi_vse(&mut v);
        assert!(z.upravy.is_empty());
        assert_eq!(prehled(&v.doc, &z).unwrap().lisi, false);
    }

    #[test]
    fn neotocitelna_hrana_se_ohlasi_jednou() {
        let (mut v, _, h) = propojeny();
        // hrana na okraji: OCS úpravu zapíše, ale nic nezmění
        let p = sit(&v);
        let o = &p.obrys()[0];
        uprav_v_ocs(&mut v, h, TinOperation::SwapEdge(Vector2::new((o[0].0 + o[1].0) / 2.0, (o[0].1 + o[1].1) / 2.0)));
        let mut z = zaznam(&v);
        let r = prevezmi(&v.doc, &mut z).unwrap();
        assert_eq!((r.pridano, r.nejde.len()), (0, 1));
        assert_eq!(zmeny(&v.doc, &z).unwrap().pocet(), 0, "nenabízí se znovu");
    }

    /// Náhodné série úprav v OCS: po převzetí mají oba povrchy stejné
    /// trojúhelníky. U promíchaných úprav se smí výjimečně lišit (Terén
    /// počítá odebrané body předem, OCS po jednom), ale musí se to poznat.
    #[test]
    fn nahodne_serie_uprav() {
        serie_uprav(2.5);
    }

    /// Pravidelná mřížka: po smazání bodu se srovnají i úhlopříčky čtverců.
    #[test]
    fn nahodne_serie_uprav_v_mrizce() {
        serie_uprav(0.0);
    }

    /// Úpravy uvnitř povrchu s hranicí, dírou a spojnicí se převezmou přesně,
    /// na hraničních čarách a za nimi se ohlásí, že převzít nejdou.
    fn serie_s_hranici(rozptyl: f64) {
        let mut nahoda = 777u64;
        let mut r = move || {
            nahoda = nahoda.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (nahoda >> 33) as f64 / (1u64 << 31) as f64
        };
        let (zaklad, _, h) = propojeny_s(rozptyl, true);
        let plocha = sit(&zaklad).statistika().plocha_2d;
        let (mut prevzate, mut odmitnute) = (0, 0);
        for i in 0..40 {
            let mut v = Pamet { doc: zaklad.doc.clone(), zpravy: Vec::new(), kroky: 0 };
            for krok in 0..3 {
                let p = sit(&v);
                let (x, y) = (X0 + 4.0 + r() * 44.0, Y0 + 4.0 + r() * 44.0);
                let q = vrchol_ocs(&v, h, x, y);
                let k = p.nejblizsi_vrchol(q.x, q.y, 0.01).unwrap();
                let uvnitr = p.trojuhelnik_v_bode(x, y).is_some();
                let (op, jde) = match (i + krok) % 4 {
                    0 => (TinOperation::SwapEdge(Vector2::new(x, y)), {
                        // za koncem hrany je stejně blízko i jiná, třeba hrana díry
                        let (hrana, d) = p.nejblizsi_hrana(x, y).unwrap();
                        uvnitr && p.clone().otoc_hranu(hrana.0, hrana.1).is_ok() && d < (q.x - x).hypot(q.y - y) - 1e-6
                    }),
                    1 => (TinOperation::AddVertex(Vector3::new(x, y, 300.0 + r() * 5.0)), uvnitr),
                    2 => (TinOperation::DeleteVertex(Vector2::new(q.x, q.y)), p.okoli_vrcholu(k).is_some()),
                    _ => (TinOperation::VertexElevation(Vector3::new(q.x, q.y, 300.0 + r() * 5.0)), true),
                };
                let swap = matches!(op, TinOperation::SwapEdge(_));
                let popis = format!("{i}/{krok} {op:?}");
                uprav_v_ocs(&mut v, h, op);
                let (z, t) = prevezmi_vse(&mut v);
                assert!((z.stat.plocha_2d - plocha).abs() < 1e-6, "okraj se posunul: {popis}");
                if jde {
                    prevzate += 1;
                    assert!(shodne(&crate::povrch_ocs::povrch(&v.doc, h).unwrap(), &z.stat), "{popis} {t}");
                } else {
                    odmitnute += 1;
                    assert!(swap || z.upravy.len() <= krok, "nemá se převzít: {popis} {:?}", z.upravy);
                    // dál se s odlišným nativním povrchem nedá porovnávat
                    break;
                }
            }
        }
        assert!(prevzate >= 30 && odmitnute >= 5, "{prevzate} {odmitnute}");
    }

    #[test]
    fn serie_uprav_s_hranici() {
        serie_s_hranici(2.5);
    }

    #[test]
    fn serie_uprav_s_hranici_v_mrizce() {
        serie_s_hranici(0.0);
    }

    /// Hrana otočená v Terénu po vytvoření nativního povrchu při převzetí zůstane.
    #[test]
    fn vlastni_otoceni_v_terenu_zustane() {
        let (mut v, _, h) = propojeny_s(0.0, false);
        let s = otocitelna(&v);
        let mut p = sit(&v);
        let (a, b) = p.nejblizsi_hrana(s.x, s.y).unwrap().0;
        let (ka, kb) = (p.globalni(a), p.globalni(b));
        p.otoc_hranu(a, b).unwrap();
        let mut z = zaznam(&v);
        z.upravy.push(Uprava { e: Editace::OtocitHranu([ka.0, ka.1], [kb.0, kb.1]), zapnuto: true, ocs: None });
        povrchy::prestav(&mut v, &mut z).unwrap();
        let q = vrchol_ocs(&v, h, X0 + 40.0, Y0 + 40.0);
        uprav_v_ocs(&mut v, h, TinOperation::DeleteVertex(Vector2::new(q.x, q.y)));
        let _ = prevezmi_vse(&mut v);
        let stara = hrana_uzlu(uzel(ka.0, ka.1), uzel(kb.0, kb.1));
        assert!(!hrany(&sit(&v)).contains(&stara), "vlastní otočení se vrátilo");
    }

    fn serie_uprav(rozptyl: f64) {
        let mut nahoda = 12345u64;
        let mut r = move || {
            nahoda = nahoda.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (nahoda >> 33) as f64 / (1u64 << 31) as f64
        };
        let (zaklad, _, h) = propojeny_s(rozptyl, false);
        let (mut stejne, mut ruzne) = ([0; 4], Vec::new());
        for i in 0..80 {
            let mut v = Pamet { doc: zaklad.doc.clone(), zpravy: Vec::new(), kroky: 0 };
            let druh = i % 4;
            let mut ops = Vec::new();
            for _ in 0..3 {
                let (x, y) = (X0 + 8.0 + r() * 34.0, Y0 + 8.0 + r() * 34.0);
                let q = vrchol_ocs(&v, h, x, y);
                let op = match if druh == 3 { (r() * 5.0) as usize } else { druh } {
                    0 => TinOperation::SwapEdge(Vector2::new(x, y)),
                    1 => TinOperation::AddVertex(Vector3::new(x, y, 300.0 + r() * 5.0)),
                    2 => TinOperation::DeleteVertex(Vector2::new(q.x, q.y)),
                    3 => TinOperation::VertexElevation(Vector3::new(q.x, q.y, 300.0 + r() * 5.0)),
                    _ => TinOperation::Raise(r() - 0.5),
                };
                ops.push(format!("{op:?}"));
                uprav_v_ocs(&mut v, h, op);
            }
            let (z, t) = prevezmi_vse(&mut v);
            let shoda = shodne(&crate::povrch_ocs::povrch(&v.doc, h).unwrap(), &z.stat);
            assert_eq!(prehled(&v.doc, &z).unwrap().lisi, !shoda);
            stejne[druh] += shoda as usize;
            if !shoda {
                ruzne.push(format!("{ops:?} {t}"));
            }
        }
        eprintln!("stejné: {stejne:?} z 20; různé: {ruzne:#?}");
        assert_eq!(stejne[..3], [20, 20, 20]);
        assert!(stejne[3] >= 15, "{stejne:?}");
    }

    /// Propojení i čekající úprava přežijí uložení do DWG a načtení.
    #[test]
    fn propojeni_projde_ulozenim_dwg() {
        use ocs_plugin_api::host::acadrust::{DwgReader, DwgWriter};
        let (mut v, _, h) = propojeny();
        let p = otocitelna(&v);
        uprav_v_ocs(&mut v, h, TinOperation::SwapEdge(p));
        let _ = prevezmi_vse(&mut v);
        uprav_v_ocs(&mut v, h, TinOperation::Raise(0.5));
        let cesta = std::env::temp_dir().join(format!("teren_vazba_{}.dwg", std::process::id()));
        DwgWriter::write_to_file(&cesta, &v.doc).expect("zápis DWG");
        let zpet = DwgReader::from_file(&cesta).and_then(|mut r| r.read()).expect("čtení DWG");
        let _ = std::fs::remove_file(&cesta);
        let puvodni = zaznam(&v);
        let z = povrchy::povrchy(&zpet).pop().expect("záznam po načtení");
        assert_eq!(z.vazba, puvodni.vazba);
        assert_eq!(z.upravy, puvodni.upravy);
        let zm = zmeny(&zpet, &z).expect("nativní povrch se poznal");
        assert!(matches!(zm.nove[..], [(_, TinOperation::Raise(d))] if d == 0.5) && zm.zrusene.is_empty());
    }

    #[test]
    fn plosina_se_zapise_jako_novy_povrch() {
        let (mut v, teren_z, _) = propojeny();
        let teren = Povrch::z_definice(&povrchy::definice(&v.doc, &teren_z).definice, 0.001).unwrap();
        let obrys: Vec<[f64; 2]> = [(18.0, 18.0), (30.0, 19.0), (31.0, 30.0), (19.0, 29.0)].iter().map(|b| [X0 + b.0, Y0 + b.1]).collect();
        let vyska = teren::plosina::stredni_vyska(&teren, &obrys).unwrap() + 0.7;
        let p = teren::plosina::Plosina::nova(&teren, &obrys, vyska, Default::default()).unwrap();
        let n = crate::spravce::NovaPlosina { jmeno: "Plošina".into(), styl_podle: teren_z.id.clone(), hrana: p.hrana.clone(), pata: p.pata.clone(), narozi: p.narozi.clone() };
        let mut z = povrchy::zapis_plosinu(&mut v, &n).unwrap();
        povrchy::prestav(&mut v, &mut z).unwrap();
        let vse = povrchy::povrchy(&v.doc);
        assert_eq!(vse.len(), 2);
        let z = vse.into_iter().find(|z| z.jmeno == "Plošina").expect("nový povrch");
        // z výkresu vyjde stejný povrch, jaký byl v návrhu
        let q = Povrch::z_definice(&povrchy::definice(&v.doc, &z).definice, 0.001).unwrap();
        let (s, t) = (q.statistika(), p.povrch.statistika());
        assert_eq!(s.pocet_trojuhelniku, t.pocet_trojuhelniku);
        assert!((s.plocha_2d - t.plocha_2d).abs() < 1e-6 && (s.plocha_3d - t.plocha_3d).abs() < 1e-6);
        // zaměřený terén zůstal
        let po = Povrch::z_definice(&povrchy::definice(&v.doc, &teren_z).definice, 0.001).unwrap();
        assert_eq!(po.statistika().pocet_trojuhelniku, teren.statistika().pocet_trojuhelniku);
    }

    #[test]
    fn nepropojeny_povrch() {
        let (mut v, mut z, h) = propojeny();
        let cizi = z.vazba.as_mut().unwrap();
        cizi.povrch[0] ^= 1;
        assert!(zmeny(&v.doc, &z).is_none(), "jiný povrch se stejným handle");
        v.odeber(h);
        assert!(zmeny(&v.doc, &zaznam(&v)).is_none(), "nativní povrch byl smazán");
        z.vazba = None;
        assert!(prevezmi(&v.doc, &mut z).is_err());
        assert_eq!(guid_z_textu(&guid_text(&[7; 16])), Some([7; 16]));
        assert_eq!(guid_z_textu("xx"), None);
    }
}
