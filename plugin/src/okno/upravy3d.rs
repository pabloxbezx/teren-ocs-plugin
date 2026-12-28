//! Úpravy povrchu v prohlížeči 3D: tažení výšky bodu, otočení hrany a nálezy
//! kontroly s opravou. Kreslí a ovládá se z `pohled3d.rs`, do výkresu zapisuje
//! správce (`Akce::UpravitPovrch`).

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{Pos2, Stroke};
use teren::kontrola_povrchu::{DruhNalezu, Nalez};
use teren::plosina::{Plosina, Svahy};
use teren::zmeny_bodu::ZmenenyBod;
use teren::povrch::{Editace, Povrch};
use teren::trf;

use super::*;
use crate::lang::tr;
use crate::spravce::Sit3D;

/// Co je pod kurzorem (indexy vrcholů sítě).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Cil {
    Vrchol(usize),
    Hrana(usize, usize),
}

/// Co dělá tažení levým tlačítkem.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(super) enum Nastroj {
    /// Otáčí pohled; klik vybírá bod nebo otáčí hranu.
    #[default]
    Vyber,
    /// Kreslí hranu přes body.
    Hrana,
    /// Natáhne čáru řezu.
    Rez,
    /// Plošina nebo jáma se svahy.
    Plosina,
    /// Průvodce nálezy kontroly.
    Pruvodce,
}

/// Prochází nálezy jeden po druhém a ukazuje stav před opravou a po ní.
pub(super) struct Pruvodce {
    pub nalez: Option<Nalez>,
    /// Povrch, pro který nález platí.
    povrch: Arc<Povrch>,
    /// Síť po opravě.
    po: Option<Arc<Sit3D>>,
    zmena_pred: Vec<[[f32; 3]; 3]>,
    zmena_po: Vec<[[f32; 3]; 3]>,
    /// Kdy se nález poprvé vykreslil (čas okna).
    od: Option<f64>,
    /// Ručně zvolený pohled: `true` = po opravě.
    rucne: Option<bool>,
    /// Odeslaná změna – čeká se na nový povrch.
    ceka: Option<Instant>,
    /// Rozhodnuté nálezy: klíč, místo, opraveno (jinak přeskočeno).
    rozhodnuti: Vec<(String, [f64; 2], bool)>,
    /// Nález, na který se má průvodce vrátit.
    vratit_na: Option<String>,
}

impl Pruvodce {
    fn novy(s: &Sit3D) -> Self {
        Self { nalez: None, povrch: s.povrch.clone(), po: None, zmena_pred: Vec::new(), zmena_po: Vec::new(), od: None, rucne: None, ceka: None, rozhodnuti: Vec::new(), vratit_na: None }
    }

    /// Ukazuje se stav po opravě? Sám se přepne chvíli po příletu.
    pub fn je_po(&mut self, cas: f64) -> bool {
        let od = *self.od.get_or_insert(cas);
        self.ceka.is_some() || self.rucne.unwrap_or(cas - od > PREPNOUT_PO)
    }

    pub fn sit(&self) -> Option<Arc<Sit3D>> {
        self.po.clone()
    }

    pub fn zmena(&self, po: bool) -> &[[[f32; 3]; 3]] {
        if po { &self.zmena_po } else { &self.zmena_pred }
    }
}

/// Jak dlouho je po příletu vidět stav před opravou [s].
const PREPNOUT_PO: f64 = 1.6;

/// Trojúhelníky sítě `a`, které v `b` nejsou.
fn rozdil(a: &Sit3D, b: &Sit3D) -> Vec<[[f32; 3]; 3]> {
    let klic = |s: &Sit3D, t: &[u32; 3]| {
        let mut k = t.map(|i| s.vrcholy[i as usize].map(f32::to_bits));
        k.sort_unstable();
        k
    };
    let v_b: HashSet<_> = b.troj.iter().map(|t| klic(b, t)).collect();
    a.troj.iter().filter(|t| !v_b.contains(&klic(a, t))).map(|t| t.map(|i| a.vrcholy[i as usize])).collect()
}

/// Co se právě táhne při návrhu plošiny.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum TahPlosiny {
    /// Obdélník z tohoto rohu.
    Obdelnik([f64; 2]),
    Vyska,
}

pub(super) struct NavrhPlosiny {
    pub body: Vec<[f64; 2]>,
    /// Obrys je uzavřený, dál se mění výška a sklony.
    pub hotovo: bool,
    pub z: f64,
    svahy: Svahy,
    pub vysledek: Option<Result<Plosina, &'static str>>,
    /// Pro co platí `vysledek`.
    klic: Option<(f64, Svahy, usize)>,
}

impl NavrhPlosiny {
    fn novy(svahy: Svahy) -> Self {
        Self { body: Vec::new(), hotovo: false, z: 0.0, svahy, vysledek: None, klic: None }
    }

    pub fn plosina(&self) -> Option<&Plosina> {
        self.vysledek.as_ref().and_then(|v| v.as_ref().ok())
    }

    pub fn uzavri(&mut self, s: &Sit3D) {
        if self.body.len() >= 3 {
            if let Some(z) = teren::plosina::stredni_vyska(&s.povrch, &self.body) {
                self.z = (z * 10.0).round() / 10.0;
            }
            self.hotovo = true;
        }
    }

    /// Přepočítá svahy, když se něco změnilo.
    pub fn prepocti(&mut self, s: &Sit3D) {
        if !self.hotovo {
            return;
        }
        let klic = ((self.z * 100.0).round() / 100.0, self.svahy, Arc::as_ptr(&s.povrch) as usize);
        if self.klic != Some(klic) {
            self.klic = Some(klic);
            self.vysledek = Some(Plosina::nova(&s.povrch, &self.body, klic.0, self.svahy));
        }
    }
}

/// Hrana kreslená tahem.
pub(super) struct Kresleni {
    pub retez: Vec<usize>,
    /// Úseky (podle pořadí v řetězu), které vést nejde, a proč.
    pub chybne: Vec<(usize, &'static str)>,
    posledni: Pos2,
    /// Povrch s dosud nakreslenou hranou.
    pub povrch: Povrch,
}

pub(super) struct Rez {
    pub a: [f64; 2],
    pub b: [f64; 2],
    /// Rozsah výšek na obrazovce; při tažení bodu stojí.
    rozsah: Option<(f64, f64)>,
}

/// Tažený vrchol.
#[derive(Clone, Copy)]
pub(super) struct Tah {
    pub vrchol: usize,
    pub z0: f32,
    pub z: f32,
    /// Táhne se v řezu, ne v pohledu 3D.
    pub v_rezu: bool,
}

#[derive(Default)]
pub(super) struct Upravy3D {
    /// Pohled je 2D (jen kvůli textům).
    pub ploche: bool,
    pub zap: bool,
    pub cil: Option<Cil>,
    pub tah: Option<Tah>,
    /// Odeslaná výška, dokud správce nenačte přepočítanou síť.
    cekam: Option<(usize, f32, usize, Instant)>,
    /// Poloha vybraného vrcholu – indexy se přepočtem mění.
    pub vybrany: Option<[f64; 2]>,
    /// Rozepsaná výška vybraného bodu.
    vyska: Option<f64>,
    /// Přeskočené nálezy (id povrchu + klíč nálezu), do zavření okna.
    preskocene: HashSet<String>,
    /// Místo, na které se má pohled přiblížit (místní souřadnice).
    pub ukazat: Option<[f32; 3]>,
    /// Vlastní úpravy: povrch, počet úprav před a po.
    historie: Vec<(String, usize, usize)>,
    pub zprava: String,
    pub nastroj: Nastroj,
    pub kresleni: Option<Kresleni>,
    pub rez: Option<Rez>,
    /// Právě natahovaný řez.
    pub novy_rez: Option<([f64; 2], [f64; 2])>,
    /// Povrch před poslední úpravou (id, povrch) – šedá čára v řezu.
    pred: Option<(String, Arc<Povrch>)>,
    /// Vrchol a místo řezu pod kurzorem – ukážou se i ve 3D.
    pub najety: Option<usize>,
    pub pruvodce: Option<Pruvodce>,
    pub plosina: Option<NavrhPlosiny>,
    pub tah_plosiny: Option<TahPlosiny>,
    /// Naposledy použité sklony.
    svahy: Svahy,
    /// Povrch, který se má zapnout, až bude ve výkrese (jméno).
    pub zapnout: Option<String>,
    pub kurzor_rezu: Option<[f64; 3]>,
}

/// Viditelný vrchol nejblíž místu na obrazovce.
fn najdi_vrchol(pv: &[(Pos2, f32)], troj: &[[u32; 3]], m: Pos2, r: f32) -> Option<usize> {
    // z cílů pod kurzorem bere najdi_cil vrchol do 9 bodů, tady jde o větší okolí
    let mut v: Vec<(f32, usize)> = troj.iter().flatten().map(|&i| (pv[i as usize].0.distance(m), i as usize)).filter(|v| v.0 < r).collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    v.dedup_by_key(|v| v.1);
    v.into_iter().take(4).map(|v| v.1).find(|&i| najdi_cil(pv, troj, pv[i].0) == Some(Cil::Vrchol(i)))
}

/// Nejbližší viditelný vrchol, jinak nejbližší viditelná hrana.
/// `pv` = poloha na obrazovce a hloubka (větší = dál).
pub(super) fn najdi_cil(pv: &[(Pos2, f32)], troj: &[[u32; 3]], m: Pos2) -> Option<Cil> {
    const R_VRCHOL: f32 = 9.0;
    const R_HRANA: f32 = 6.0;
    let mut vrcholy: Vec<(f32, usize)> = Vec::new();
    let mut hrany: Vec<(f32, usize, usize, Pos2, f32)> = Vec::new();
    for t in troj {
        let t = t.map(|i| i as usize);
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let (pa, pb) = (pv[a].0, pv[b].0);
            let d = pa.distance(m);
            if d < R_VRCHOL && !vrcholy.iter().any(|v| v.1 == a) {
                vrcholy.push((d, a));
            }
            let u = pb - pa;
            let k = ((m - pa).dot(u) / u.length_sq().max(1e-6)).clamp(0.0, 1.0);
            let q = pa + u * k;
            let d = q.distance(m);
            if d < R_HRANA && !hrany.iter().any(|h| (h.1, h.2) == (a.min(b), a.max(b))) {
                hrany.push((d, a.min(b), a.max(b), q, pv[a].1 + (pv[b].1 - pv[a].1) * k));
            }
        }
    }
    // zakryje bod jiný trojúhelník blíž k pozorovateli?
    let zakryty = |q: Pos2, hloubka: f32, vlastni: &[usize]| {
        troj.iter().any(|t| {
            let t = t.map(|i| i as usize);
            if t.iter().any(|i| vlastni.contains(i)) {
                return false;
            }
            let [a, b, c] = t.map(|i| pv[i]);
            let d = (b.0.y - c.0.y) * (a.0.x - c.0.x) + (c.0.x - b.0.x) * (a.0.y - c.0.y);
            if d.abs() < 1e-6 {
                return false;
            }
            let l1 = ((b.0.y - c.0.y) * (q.x - c.0.x) + (c.0.x - b.0.x) * (q.y - c.0.y)) / d;
            let l2 = ((c.0.y - a.0.y) * (q.x - c.0.x) + (a.0.x - c.0.x) * (q.y - c.0.y)) / d;
            let l3 = 1.0 - l1 - l2;
            l1 > 1e-4 && l2 > 1e-4 && l3 > 1e-4 && l1 * a.1 + l2 * b.1 + l3 * c.1 < hloubka - 1e-3
        })
    };
    vrcholy.sort_by(|a, b| a.0.total_cmp(&b.0));
    if let Some(v) = vrcholy.iter().take(6).find(|v| !zakryty(pv[v.1].0, pv[v.1].1, &[v.1])) {
        return Some(Cil::Vrchol(v.1));
    }
    hrany.sort_by(|a, b| a.0.total_cmp(&b.0));
    hrany.iter().take(8).find(|h| !zakryty(h.3, h.4, &[h.1, h.2])).map(|h| Cil::Hrana(h.1, h.2))
}

/// Úseky vrstevnic v jednom trojúhelníku (pro náhled změny).
pub(super) fn vrstevnice_v(t: [[f32; 3]; 3], interval: f32) -> Vec<[[f32; 3]; 2]> {
    teren::vrstevnice::v_trojuhelniku(t.map(|b| b.map(f64::from)), interval as f64).into_iter().map(|u| u.map(|b| b.map(|v| v as f32))).collect()
}

/// Trojúhelníky, které vzniknou otočením hrany (nebo důvod, proč to nejde).
pub(super) fn po_otoceni(s: &Sit3D, a: usize, b: usize) -> Result<Vec<[usize; 3]>, &'static str> {
    let mut p = (*s.povrch).clone();
    p.otoc_hranu(a, b)?;
    Ok(p.trojuhelniky.iter().zip(&s.povrch.trojuhelniky).filter(|(n, d)| n != d).map(|(n, _)| *n).collect())
}

fn xy(s: &Sit3D, i: usize) -> [f64; 2] {
    let g = s.povrch.globalni(i);
    [g.0, g.1]
}

impl Upravy3D {
    /// Výška, která se má kreslit místo výšky ze sítě.
    pub fn posun(&mut self, s: &Sit3D) -> Option<(usize, f32)> {
        if let Some(t) = self.tah {
            return Some((t.vrchol, t.z));
        }
        let (i, z, sit, od) = self.cekam?;
        if sit != Arc::as_ptr(&s.povrch) as usize || od.elapsed() > Duration::from_secs(20) {
            self.cekam = None;
            return None;
        }
        Some((i, z))
    }

    pub fn vybrany_index(&self, s: &Sit3D) -> Option<usize> {
        self.vybrany.and_then(|v| s.povrch.nejblizsi_vrchol(v[0], v[1], 0.005))
    }

    fn posli(&mut self, stav: &StavSpravce, s: &Sit3D, e: Vec<Editace>) {
        let pred = stav.povrchy.iter().find(|p| p.id == s.id).map_or(0, |p| p.upravy.len());
        self.historie.push((s.id.clone(), pred, pred + e.len()));
        self.pred = Some((s.id.clone(), s.povrch.clone()));
        spravce::posli(Akce::UpravitPovrch(s.id.clone(), e));
    }

    pub fn nastav_vysku(&mut self, stav: &StavSpravce, s: &Sit3D, i: usize, z: f64) {
        let z = (z * 1000.0).round() / 1000.0;
        if !z.is_finite() || (z - s.povrch.globalni(i).2).abs() < 0.0005 {
            return;
        }
        let [x, y] = xy(s, i);
        self.vyska = None;
        self.cekam = Some((i, z as f32, Arc::as_ptr(&s.povrch) as usize, Instant::now()));
        self.zprava = trf!("Výška bodu {}", "Point elevation {}", cz(z, 2));
        self.posli(stav, s, vec![Editace::VlozitBod([x, y, z])]);
    }

    pub fn nastav_nastroj(&mut self, n: Nastroj) {
        self.nastroj = n;
        self.kresleni = None;
        self.novy_rez = None;
        self.tah = None;
        self.cil = None;
        self.plosina = None;
        self.pruvodce = None;
        self.tah_plosiny = None;
    }

    #[cfg(feature = "ukazka")]
    pub fn zavri_rez(&mut self) {
        self.rez = None;
    }

    #[cfg(feature = "ukazka")]
    pub fn ukazkova_plosina(&mut self, s: &Sit3D, dz: f64) {
        self.nastav_nastroj(Nastroj::Plosina);
        let n = self.navrh();
        let rohy = if crate::ukazka::krajina() {
            [(108.0, 78.0), (158.0, 66.0), (166.0, 98.0), (116.0, 110.0)]
        } else {
            [(40.0, 40.0), (70.0, 36.0), (74.0, 58.0), (44.0, 62.0)]
        };
        n.body = rohy.iter().map(|b| [-742_440.0 + b.0, -1_041_340.0 + b.1]).collect();
        n.uzavri(s);
        n.z += dz;
        n.prepocti(s);
    }

    pub fn navrh(&mut self) -> &mut NavrhPlosiny {
        let svahy = self.svahy;
        self.plosina.get_or_insert_with(|| NavrhPlosiny::novy(svahy))
    }

    /// Vrátí body na zaměřenou výšku (jedna úprava, jeden krok zpět).
    fn vrat_zamereni(&mut self, stav: &StavSpravce, s: &Sit3D, body: &[&ZmenenyBod]) {
        self.vyska = None;
        self.zprava = if body.len() == 1 { tr("Bod má zase zaměřenou výšku", "The point is back at its surveyed elevation").into() } else { trf!("Vráceno bodů: {}", "Points restored: {}", body.len()) };
        self.posli(stav, s, body.iter().map(|b| b.vraceni()).collect());
    }

    /// Seznam zaměřených bodů, které se liší od zaměření.
    fn panel_zmen(&mut self, ui: &mut egui::Ui, stav: &StavSpravce, s: &Sit3D) {
        if s.zmenene.is_empty() {
            return;
        }
        ui.add_space(10.0);
        ui.label(RichText::new(tr("ZMĚNĚNÉ ZAMĚŘENÍ", "CHANGED SURVEY")).small().strong().color(SEDA));
        ui.label(RichText::new(trf!("body jinak, než se zaměřily: {}", "points that differ from the survey: {}", s.zmenene.len())).color(BARVA_ZMENY));
        egui::ScrollArea::vertical().id_salt("p3d_zmeny").max_height(130.0).auto_shrink([false, true]).show(ui, |ui| {
            for b in s.zmenene.iter().take(200) {
                ui.horizontal(|ui| {
                    if ui.add_enabled(!stav.pracuji, egui::Button::new(tr("Vrátit", "Restore")).small()).clicked() {
                        self.vrat_zamereni(stav, s, &[b]);
                    }
                    let bod = if b.cislo.is_empty() { tr("bod", "point").to_string() } else { trf!("bod {}", "point {}", b.cislo) };
                    let text = match b.z {
                        Some(z) => format!("{bod}: {}{} m", if z > b.zamereno[2] { "+" } else { "" }, cz(z - b.zamereno[2], 2)),
                        None => trf!("{}: odebraný", "{}: removed", bod),
                    };
                    if ui.add(egui::Label::new(text).sense(egui::Sense::click())).on_hover_text(trf!("zaměřeno {} m, klik ukáže místo", "surveyed {} m, click to show the place", cz(b.zamereno[2], 2))).clicked() {
                        self.ukazat = Some(mistni_xyz(s, b.zamereno));
                    }
                });
            }
        });
        if s.zmenene.len() > 1 && ui.add_enabled(!stav.pracuji, egui::Button::new(tr("Vrátit všechny", "Restore all"))).clicked() {
            self.vrat_zamereni(stav, s, &s.zmenene.iter().collect::<Vec<_>>());
        }
    }

    fn vratit(&self, stav: &StavSpravce) -> Option<(String, usize, usize)> {
        self.historie.last().filter(|h| stav.povrchy.iter().any(|p| p.id == h.0 && p.upravy.len() == h.2)).cloned()
    }

    fn vrat(&mut self, stav: &StavSpravce) -> bool {
        let Some((id, pred, _)) = self.vratit(stav) else { return false };
        self.historie.pop();
        self.cekam = None;
        self.vyska = None;
        self.pred = None;
        self.zprava = tr("Úprava vrácena", "Edit undone").into();
        spravce::posli(Akce::UpravyZkratit(id, pred));
        true
    }

    /// Připraví nález, který je na řadě: nejdřív místa po jednom od nejbližšího,
    /// hromadné nálezy až nakonec. Vrací počet zbývajících.
    fn krok_pruvodce(&mut self, stav: &StavSpravce, s: &Sit3D) -> usize {
        let mut p = self.pruvodce.take().unwrap_or_else(|| Pruvodce::novy(s));
        let zmeneno = !Arc::ptr_eq(&p.povrch, &s.povrch);
        if let Some(od) = p.ceka {
            if zmeneno || (!stav.pracuji && od.elapsed() > Duration::from_secs(20)) {
                p.ceka = None;
                p.nalez = None;
            }
        } else if zmeneno {
            // povrch se změnil jinde – tentýž nález připravit znovu
            p.vratit_na = p.vratit_na.take().or(p.nalez.take().map(|n| n.klic()));
        }
        let zbyva: Vec<Nalez> = self.nalezy(s).into_iter().filter(|n| !p.rozhodnuti.iter().any(|r| r.2 && r.0 == n.klic())).cloned().collect();
        if p.ceka.is_none() && p.nalez.is_none() {
            let hromadny = |n: &Nalez| matches!(n.druh, DruhNalezu::Ploche | DruhNalezu::Okraj);
            let vratit_na = p.vratit_na.take();
            let dalsi = zbyva.iter().find(|n| Some(n.klic()) == vratit_na).or_else(|| match p.rozhodnuti.last() {
                Some((_, m, _)) => {
                    let d = |n: &Nalez| (n.poloha[0] - m[0]).hypot(n.poloha[1] - m[1]);
                    zbyva.iter().filter(|n| !hromadny(n)).min_by(|a, b| d(a).total_cmp(&d(b))).or(zbyva.first())
                }
                None => zbyva.first(),
            });
            p.povrch = s.povrch.clone();
            (p.po, p.od, p.rucne) = (None, None, None);
            if let Some(n) = dalsi {
                let po = Arc::new(spravce::sit_bez_kontroly(s.povrch.po_upravach(&n.opravy), &s.id, &s.jmeno, Some(s.pocatek), s.interval, s.hlavni));
                p.zmena_pred = rozdil(s, &po);
                p.zmena_po = rozdil(&po, s);
                p.po = Some(po);
                self.ukazat = Some(mistni(s, n));
                p.nalez = Some(n.clone());
            }
        }
        self.pruvodce = Some(p);
        zbyva.len()
    }

    fn panel_pruvodce(&mut self, ui: &mut egui::Ui, stav: &StavSpravce, s: &Sit3D) {
        let klavesy = !ui.ctx().egui_wants_keyboard_input();
        let stisk = |k: egui::Key| klavesy && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
        let (enter, mezera, klavesa_p, zpet) = (stisk(egui::Key::Enter), stisk(egui::Key::Space), stisk(egui::Key::P), stisk(egui::Key::Backspace));
        let zbyva = self.krok_pruvodce(stav, s);
        let cas = ui.input(|i| i.time);
        let Some(p) = &mut self.pruvodce else { return };
        let volno = p.ceka.is_none() && !stav.pracuji;
        let hotovo = p.rozhodnuti.len();
        let lze_zpet = volno && hotovo > 0;
        let (mut opravit, mut preskocit, mut vratit) = (false, false, false);
        ui.add_space(6.0);
        if let Some(n) = p.nalez.clone() {
            let celkem = hotovo + zbyva + p.ceka.is_some() as usize;
            let poradi = if p.ceka.is_some() { hotovo.max(1) } else { hotovo + 1 };
            ui.label(RichText::new(trf!("Nález {} z {}", "Finding {} of {}", poradi, celkem.max(poradi))).color(ORANZOVA));
            let (nadpis, popis, oprava) = texty(&n);
            ui.label(RichText::new(nadpis).strong().size(16.0));
            ui.label(RichText::new(popis).color(SEDA));
            ui.add_space(6.0);
            let po = p.je_po(cas);
            ui.horizontal(|ui| {
                if ui.selectable_label(!po, tr("Před", "Before")).clicked() || (klavesa_p && po) {
                    p.rucne = Some(false);
                }
                if ui.selectable_label(po, tr("Po opravě", "After")).clicked() || (klavesa_p && !po) {
                    p.rucne = Some(true);
                }
                ui.label(RichText::new(tr("klávesa P", "key P")).small().color(SEDA));
            });
            ui.add_space(8.0);
            ui.add_enabled_ui(volno, |ui| {
                opravit = ui.add(egui::Button::new(RichText::new(oprava).strong()).shortcut_text("Enter").min_size(egui::vec2(190.0, 32.0))).clicked() || enter;
                preskocit = ui.add(egui::Button::new(tr("Přeskočit", "Skip")).shortcut_text(tr("mezerník", "Space")).min_size(egui::vec2(190.0, 26.0))).clicked() || mezera;
            });
        } else {
            ui.label(RichText::new(tr("Hotovo, další nález není.", "Done, there are no more findings.")).strong().color(ZELENA));
            let opraveno = p.rozhodnuti.iter().filter(|r| r.2).count();
            ui.label(trf!("opraveno {}, přeskočeno {}", "fixed {}, skipped {}", opraveno, hotovo - opraveno));
        }
        ui.add_space(8.0);
        ui.add_enabled_ui(lze_zpet, |ui| {
            vratit = ui.add(egui::Button::new(tr("O krok zpět", "One step back")).shortcut_text("Backspace")).clicked() || zpet;
        });
        if ui.add(egui::Button::new(tr("Ukončit průvodce", "Close the guide")).shortcut_text("Esc")).clicked() {
            self.nastav_nastroj(Nastroj::Vyber);
            return;
        }
        if volno && (opravit || preskocit) {
            self.rozhodni(stav, s, opravit);
        } else if lze_zpet && vratit {
            self.pruvodce_zpet(stav, s);
        }
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }

    /// Opraví nebo přeskočí nález, který je na řadě.
    fn rozhodni(&mut self, stav: &StavSpravce, s: &Sit3D, opravit: bool) {
        let Some(p) = &mut self.pruvodce else { return };
        let Some(n) = p.nalez.clone() else { return };
        p.rozhodnuti.push((n.klic(), [n.poloha[0], n.poloha[1]], opravit));
        if opravit {
            p.ceka = Some(Instant::now());
            self.posli(stav, s, n.opravy);
        } else {
            p.nalez = None;
            self.preskocene.insert(format!("{}|{}", s.id, n.klic()));
        }
    }

    fn pruvodce_zpet(&mut self, stav: &StavSpravce, s: &Sit3D) {
        let Some((klic, _, opraveno)) = self.pruvodce.as_ref().and_then(|p| p.rozhodnuti.last().cloned()) else { return };
        if opraveno && !self.vrat(stav) {
            return;
        }
        self.preskocene.remove(&format!("{}|{}", s.id, klic));
        if let Some(p) = &mut self.pruvodce {
            p.rozhodnuti.pop();
            p.vratit_na = Some(klic);
            p.nalez = None;
            p.po = None;
            p.povrch = s.povrch.clone();
            p.ceka = opraveno.then(Instant::now);
        }
    }

    /// Panel návrhu plošiny: výška, sklony, kubatura a zápis.
    fn panel_plosiny(&mut self, ui: &mut egui::Ui, stav: &StavSpravce, s: &Sit3D) {
        let (enter, zpet) = if ui.ctx().egui_wants_keyboard_input() { (false, false) } else { ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Backspace))) };
        let hotovo = self.plosina.as_ref().is_some_and(|n| n.hotovo);
        if !hotovo {
            ui.label(
                RichText::new(tr(
                    "Obdélník natáhněte levým tlačítkem. Jiný tvar naklikejte po rozích a zavřete ho klikem na první roh nebo klávesou Enter. Backspace odebere poslední roh, Esc končí.",
                    "Drag a rectangle with the left button. For another shape click the corners and close it by clicking the first corner or pressing Enter. Backspace removes the last corner, Esc quits.",
                ))
                .small()
                .color(ZLUTA_TEXT),
            );
            if let Some(n) = &mut self.plosina {
                if zpet {
                    n.body.pop();
                }
                if !n.body.is_empty() {
                    ui.label(trf!("rohů: {}", "corners: {}", n.body.len()));
                }
                if n.body.len() >= 3 && (ui.button(tr("Uzavřít obrys", "Close outline")).clicked() || enter) {
                    n.uzavri(s);
                }
            }
            return;
        }
        let Some(n) = &mut self.plosina else { return };
        ui.label(RichText::new(if self.ploche {
            tr("Plošinu chyťte a táhněte nahoru nebo dolů. Tažením vedle ní posouváte pohled.", "Grab the platform and drag it up or down. Drag next to it to pan.")
        } else {
            tr("Plošinu chyťte a táhněte nahoru nebo dolů. Tažením vedle ní otáčíte pohled.", "Grab the platform and drag it up or down. Drag next to it to orbit.")
        }).small().color(ZLUTA_TEXT));
        ui.add_space(4.0);
        let cislo = |ui: &mut egui::Ui, text: &str, v: &mut f64, pred: &str, za: &str, krok: f64, od: f64| {
            ui.horizontal(|ui| {
                ui.add_sized([104.0, 18.0], egui::Label::new(text).halign(egui::Align::LEFT));
                ui.add(egui::DragValue::new(v).speed(krok).range(od..=9999.0).prefix(pred).suffix(za).custom_formatter(|v, _| cz(v, 2)).custom_parser(|t| t.replace(',', ".").trim_start_matches("1:").trim().parse().ok()));
            });
        };
        cislo(ui, tr("Výška", "Elevation"), &mut n.z, "", " m", 0.02, -999.0);
        cislo(ui, tr("Svah výkopu", "Cut slope"), &mut n.svahy.vykop, "1:", "", 0.05, 0.05);
        cislo(ui, tr("Svah násypu", "Fill slope"), &mut n.svahy.nasyp, "1:", "", 0.05, 0.05);
        self.svahy = n.svahy;
        if ui.button(tr("Vyrovnat výkop a násyp", "Balance cut and fill")).on_hover_text(tr("najde výšku, při které se zemina nikam neodváží", "finds the elevation where no soil has to be moved away")).clicked() {
            match teren::plosina::vyrovnana_vyska(&s.povrch, &n.body, n.svahy) {
                Some(z) => n.z = (z * 100.0).round() / 100.0,
                None => self.zprava = tr("Vyrovnanou výšku se nepodařilo najít", "The balanced elevation was not found").into(),
            }
        }
        n.prepocti(s);
        ui.add_space(6.0);
        let mut zapsat = false;
        match &n.vysledek {
            Some(Ok(p)) => {
                let m3 = |v: f64| format!("{} m³", cz(v, 0));
                egui::Grid::new("p3d_kubatura").num_columns(2).spacing([16.0, 3.0]).show(ui, |ui| {
                    ui.label(RichText::new(tr("Výkop", "Cut")).color(BARVA_VYKOP));
                    ui.label(m3(p.vykop));
                    ui.end_row();
                    ui.label(RichText::new(tr("Násyp", "Fill")).color(BARVA_NASYP));
                    ui.label(m3(p.nasyp));
                    ui.end_row();
                    let r = p.vykop - p.nasyp;
                    ui.label(if r >= 0.0 { tr("Přebývá", "Surplus") } else { tr("Chybí", "Shortage") });
                    ui.label(m3(r.abs()));
                    ui.end_row();
                    ui.label(tr("Plocha", "Area"));
                    ui.label(format!("{} m²", cz(teren::plosina::plocha(&n.body), 0)));
                    ui.end_row();
                });
                ui.add_space(6.0);
                if ui.add_enabled(!stav.pracuji, egui::Button::new(tr("Zapsat jako nový povrch", "Save as a new surface"))).on_hover_text(tr("zaměřený terén se nezmění", "the surveyed terrain stays unchanged")).clicked() {
                    zapsat = true;
                }
                if p.mimo_teren {
                    ui.label(RichText::new(tr("Svah někde vychází mimo zaměřený terén a na jeho okraji končí.", "A slope runs beyond the surveyed terrain and stops at its edge.")).small().color(ORANZOVA));
                }
            }
            Some(Err(e)) => {
                ui.label(RichText::new(*e).color(CERVENA));
            }
            None => {}
        }
        if ui.button(tr("Nakreslit znovu", "Draw again")).clicked() {
            self.plosina = None;
        }
        if zapsat {
            self.zapis_plosiny(stav, s);
        }
    }

    pub(super) fn zapis_plosiny(&mut self, stav: &StavSpravce, s: &Sit3D) {
        if let Some(p) = self.plosina.as_ref().and_then(|n| n.plosina()) {
            let zaklad = tr("Plošina", "Platform");
            let jmeno = (1..).map(|i| if i == 1 { zaklad.to_string() } else { format!("{zaklad} {i}") }).find(|j| !stav.povrchy.iter().any(|p| p.jmeno == *j)).unwrap_or_default();
            let z = spravce::NovaPlosina { jmeno, styl_podle: s.id.clone(), hrana: p.hrana.clone(), pata: p.pata.clone(), narozi: p.narozi.clone() };
            self.zprava = trf!("Návrh zapsán jako povrch „{}“", "Design saved as surface \"{}\"", z.jmeno);
            self.zapnout = Some(z.jmeno.clone());
            spravce::posli(Akce::Plosina(z));
            self.nastav_nastroj(Nastroj::Vyber);
        }
    }

    /// Prodlouží kreslenou hranu tahem myši do místa `m`.
    pub fn kresli_hranu(&mut self, s: &Sit3D, pv: &[(Pos2, f32)], od: Pos2, m: Pos2) {
        let k = self.kresleni.get_or_insert_with(|| Kresleni { retez: Vec::new(), chybne: Vec::new(), posledni: od, povrch: (*s.povrch).clone() });
        let kroku = (k.posledni.distance(m) / 5.0).ceil().clamp(1.0, 200.0) as usize;
        let od = k.posledni;
        k.posledni = m;
        let mut zmena = false;
        for i in 0..=kroku {
            let q = od + (m - od) * (i as f32 / kroku as f32);
            let Some(v) = najdi_vrchol(pv, &s.troj, q, 11.0) else { continue };
            if k.retez.last() == Some(&v) {
                continue;
            }
            // návrat po čáře ji zkrátí
            match k.retez.iter().position(|&x| x == v) {
                Some(p) => k.retez.truncate(p + 1),
                None => k.retez.push(v),
            }
            zmena = true;
        }
        if zmena {
            k.povrch = (*s.povrch).clone();
            k.chybne.clear();
            for (i, w) in k.retez.windows(2).enumerate() {
                if let Err(e) = k.povrch.protahni_hranu(w[0], w[1]) {
                    k.chybne.push((i, e));
                }
            }
        }
    }

    pub fn dokonci_hranu(&mut self, stav: &StavSpravce, s: &Sit3D) {
        let Some(k) = self.kresleni.take() else { return };
        let hrany: Vec<Editace> = k
            .retez
            .windows(2)
            .enumerate()
            .filter(|(i, w)| !k.chybne.iter().any(|c| c.0 == *i) && !s.povrch.je_povinna(w[0], w[1]))
            .map(|(_, w)| Editace::PridatHranu(xy(s, w[0]), xy(s, w[1])))
            .collect();
        self.zprava = match k.chybne.first() {
            _ if k.retez.len() < 2 => tr("Hrana musí vést aspoň přes dva body", "The edge must pass through at least two points").into(),
            Some((_, d)) => trf!("Hrana vedena, vynechané úseky: {} – {}", "Edge drawn, skipped parts: {} – {}", k.chybne.len(), d),
            None if hrany.is_empty() => tr("Tady už hrana vede", "There already is an edge here").into(),
            None => trf!("Hrana vedena přes body: {}", "Edge drawn through points: {}", k.retez.len()),
        };
        if !hrany.is_empty() {
            self.posli(stav, s, hrany);
        }
    }

    pub fn dokonci_rez(&mut self) {
        if let Some((a, b)) = self.novy_rez.take() {
            if (b[0] - a[0]).hypot(b[1] - a[1]) > 0.1 {
                self.rez = Some(Rez { a, b, rozsah: None });
                // řez je hotový, dál se zase otáčí pohled
                self.nastroj = Nastroj::Vyber;
            }
        }
    }

    /// Řez napříč celým povrchem (ukázka a fotky okna).
    #[cfg(feature = "ukazka")]
    pub fn ukazkovy_rez(&mut self, s: &Sit3D) {
        let g: Vec<(f64, f64, f64)> = (0..s.povrch.vrcholy.len()).map(|i| s.povrch.globalni(i)).collect();
        let m = |f: fn(&(f64, f64, f64)) -> f64| g.iter().map(f).fold((f64::MAX, f64::MIN), |a, v| (a.0.min(v), a.1.max(v)));
        let (x, y) = (m(|q| q.0), m(|q| q.1));
        self.rez = Some(Rez { a: [x.0 + 0.1 * (x.1 - x.0), y.0 + 0.7 * (y.1 - y.0)], b: [x.0 + 0.9 * (x.1 - x.0), y.0 + 0.35 * (y.1 - y.0)], rozsah: None });
    }

    /// Živý řez pod pohledem 3D; body v okolí řezu jde táhnout.
    pub fn panel_rezu(&mut self, ui: &mut egui::Ui, stav: &StavSpravce, s: &Sit3D) {
        self.najety = None;
        self.kurzor_rezu = None;
        let Some((a, b, rozsah)) = self.rez.as_ref().map(|r| (r.a, r.b, r.rozsah)) else { return };
        let l = (b[0] - a[0]).hypot(b[1] - a[1]);
        let (ux, uy) = ((b[0] - a[0]) / l, (b[1] - a[1]) / l);
        let mut zavrit = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("ŘEZ", "SECTION")).small().strong().color(SEDA));
            ui.label(format!("{} m", cz(l, 1)));
            ui.label(RichText::new(tr("bod táhněte nahoru a dolů · kolečko posouvá řez do strany", "drag a point up and down · the wheel moves the section sideways")).small().color(SEDA));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| zavrit = ui.small_button(tr("Zavřít řez", "Close section")).clicked());
        });
        if zavrit {
            self.rez = None;
            return;
        }
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::from_rgb(21, 22, 23));

        // povrch, jak ho právě ukazuje pohled 3D, a stav před změnou
        let posun = self.posun(s).filter(|p| p.0 < s.povrch.vrcholy.len());
        let ted = match (&self.kresleni, posun) {
            (Some(k), _) => k.povrch.rez(a, b),
            (None, Some((i, z))) => {
                let mut p = (*s.povrch).clone();
                p.vrcholy[i].z = z as f64;
                p.rez(a, b)
            }
            _ => s.povrch.rez(a, b),
        };
        let navrh: Vec<[[f64; 2]; 2]> = self.plosina.as_ref().and_then(|n| n.plosina()).map_or(Vec::new(), |p| p.povrch.rez(a, b));
        let stary = if self.kresleni.is_some() || posun.is_some() {
            s.povrch.rez(a, b)
        } else {
            self.pred.as_ref().filter(|p| p.0 == s.id).map_or(Vec::new(), |p| p.1.rez(a, b))
        };
        if ted.is_empty() {
            painter.text(rect.center(), Align2::CENTER_CENTER, tr("Řez neprochází povrchem.", "The section does not cross the surface."), FontId::proportional(13.0), SEDA);
        }
        // body do poloviny běžné délky hrany od řezu
        let (mut soucet, mut n) = (0.0, 0usize);
        for t in s.povrch.trojuhelniky.iter().step_by(s.povrch.trojuhelniky.len() / 300 + 1) {
            let (p, q) = (s.povrch.vrcholy[t[0]], s.povrch.vrcholy[t[1]]);
            soucet += (p.x - q.x).hypot(p.y - q.y);
            n += 1;
        }
        let pas = 0.5 * soucet / n.max(1) as f64;
        let body: Vec<(usize, f64, f64, f64)> = s
            .povrch
            .pouzite_vrcholy()
            .iter()
            .enumerate()
            .filter(|(_, p)| **p)
            .filter_map(|(i, _)| {
                let g = s.povrch.globalni(i);
                let (x, y) = (g.0 - a[0], g.1 - a[1]);
                let (st, d) = (x * ux + y * uy, (y * ux - x * uy).abs());
                let z = posun.filter(|p| p.0 == i).map_or(g.2, |p| p.1 as f64);
                (d <= pas && (0.0..=l).contains(&st)).then_some((i, st, z, d))
            })
            .collect();

        let (z0, z1) = match rozsah.filter(|_| self.tah.is_some() || self.kresleni.is_some() || self.tah_plosiny.is_some()) {
            Some(r) => r,
            None => {
                let vysky = || ted.iter().chain(&stary).chain(&navrh).flatten().map(|u| u[1]).chain(body.iter().map(|b| b.2));
                let (lo, hi) = (vysky().fold(f64::MAX, f64::min), vysky().fold(f64::MIN, f64::max));
                if lo > hi {
                    return;
                }
                let okraj = ((hi - lo) * 0.15).max(0.25);
                (lo - okraj, hi + okraj)
            }
        };
        if let Some(r) = &mut self.rez {
            r.rozsah = Some((z0, z1));
        }
        let plocha = egui::Rect::from_min_max(rect.min + egui::vec2(52.0, 6.0), rect.max - egui::vec2(12.0, 20.0));
        let (kx, ky) = (plocha.width() as f64 / l, plocha.height() as f64 / (z1 - z0));
        let na = |st: f64, z: f64| Pos2::new(plocha.left() + (st * kx) as f32, plocha.bottom() - ((z - z0) * ky) as f32);
        let mrizka = Color32::from_rgb(45, 48, 50);
        let kz = krok((z1 - z0) / (plocha.height() as f64 / 28.0).max(1.0));
        for k in (z0 / kz).ceil() as i64..=(z1 / kz).floor() as i64 {
            let z = k as f64 * kz;
            painter.line_segment([na(0.0, z), na(l, z)], Stroke::new(1.0, mrizka));
            painter.text(na(0.0, z) - egui::vec2(6.0, 0.0), Align2::RIGHT_CENTER, cz(z, if kz < 0.1 { 2 } else { 1 }), FontId::proportional(10.0), SEDA);
        }
        let ks = krok(l / (plocha.width() as f64 / 80.0).max(1.0));
        for k in 0..=(l / ks).floor() as i64 {
            let st = k as f64 * ks;
            painter.text(na(st, z0) + egui::vec2(0.0, 4.0), Align2::CENTER_TOP, cz(st, if ks < 1.0 { 1 } else { 0 }), FontId::proportional(10.0), SEDA);
        }
        painter.text(plocha.right_top(), Align2::RIGHT_TOP, trf!("převýšení ×{}", "exaggeration ×{}", cz(ky / kx, 1)), FontId::proportional(10.0), SEDA);
        for u in &stary {
            painter.line_segment([na(u[0][0], u[0][1]), na(u[1][0], u[1][1])], Stroke::new(1.5, Color32::from_gray(110)));
        }
        for u in &ted {
            painter.line_segment([na(u[0][0], u[0][1]), na(u[1][0], u[1][1])], Stroke::new(2.0, ZELENA));
        }

        // návrh plošiny
        for u in &navrh {
            painter.line_segment([na(u[0][0], u[0][1]), na(u[1][0], u[1][1])], Stroke::new(2.5, ZLUTA_TEXT));
        }

        // myš: bod pod kurzorem, tažení, kolečko
        let blizko = |m: Pos2| {
            body.iter().map(|b| (na(b.1, b.2).distance(m), b.0)).filter(|b| b.0 < 11.0).min_by(|x, y| x.0.total_cmp(&y.0)).map(|b| b.1)
        };
        if resp.drag_started_by(egui::PointerButton::Primary) && !stav.pracuji && self.kresleni.is_none() {
            if let Some(i) = ui.input(|i| i.pointer.press_origin()).and_then(blizko) {
                let z = s.povrch.vrcholy[i].z as f32;
                self.tah = Some(Tah { vrchol: i, z0: z, z, v_rezu: true });
                self.vybrany = Some(xy(s, i));
                self.vyska = None;
            }
        }
        if let Some(mut t) = self.tah.filter(|t| t.v_rezu) {
            if resp.dragged_by(egui::PointerButton::Primary) {
                t.z -= resp.drag_delta().y / ky as f32;
                self.tah = Some(t);
            } else {
                self.tah = None;
                if resp.drag_stopped_by(egui::PointerButton::Primary) && t.vrchol < s.povrch.vrcholy.len() {
                    self.nastav_vysku(stav, s, t.vrchol, (t.z as f64 * 100.0).round() / 100.0);
                }
            }
        }
        self.najety = self.tah.map(|t| t.vrchol).or_else(|| resp.hover_pos().and_then(blizko));
        if resp.clicked() {
            if let Some(i) = self.najety {
                self.vybrany = Some(xy(s, i));
                self.vyska = None;
            }
        }
        let vybrany = self.vybrany_index(s);
        for &(i, st, z, d) in &body {
            let q = na(st, z);
            // čím dál od řezu, tím slabší
            let sila = (255.0 - 150.0 * (d / pas)) as u8;
            painter.circle_filled(q, 3.5, if vybrany == Some(i) { MODRA } else if s.zmenene.iter().any(|z| z.vrchol == Some(i)) { BARVA_ZMENY } else { Color32::from_rgba_unmultiplied(239, 159, 39, sila) });
            if self.najety == Some(i) {
                painter.circle_stroke(q, 8.0, Stroke::new(2.0, MODRA));
                let popis = match self.tah {
                    Some(t) => {
                        let d = (t.z - t.z0) as f64;
                        format!("{} m ({}{})", cz(t.z as f64, 2), if d < 0.0 { "" } else { "+" }, cz(d, 2))
                    }
                    None => format!("{} m", cz(z, 2)),
                };
                let (kotva, o) = if q.x > plocha.right() - 110.0 { (Align2::RIGHT_CENTER, -13.0) } else { (Align2::LEFT_CENTER, 13.0) };
                painter.text(q + egui::vec2(o, -2.0), kotva, popis, FontId::proportional(13.0), Color32::WHITE);
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
            }
        }
        if let (Some(m), None) = (resp.hover_pos(), self.najety) {
            let st = ((m.x - plocha.left()) as f64 / kx).clamp(0.0, l);
            if let Some(u) = ted.iter().find(|u| u[0][0] <= st && st <= u[1][0]) {
                let z = u[0][1] + (u[1][1] - u[0][1]) * (st - u[0][0]) / (u[1][0] - u[0][0]).max(1e-9);
                self.kurzor_rezu = Some([a[0] + ux * st, a[1] + uy * st, z]);
                painter.line_segment([na(st, z0), na(st, z1)], Stroke::new(1.0, Color32::from_gray(80)));
                painter.text(na(st, z) + egui::vec2(8.0, -10.0), Align2::LEFT_CENTER, format!("{} m", cz(z, 2)), FontId::proportional(12.0), Color32::WHITE);
            }
        }
        if resp.hovered() && self.tah.is_none() {
            let k = ui.input(|i| i.smooth_scroll_delta.y) as f64 / 50.0 * pas * 0.5;
            if k != 0.0 {
                let p = |q: [f64; 2]| [q[0] - uy * k, q[1] + ux * k];
                if !s.povrch.rez(p(a), p(b)).is_empty() {
                    self.rez = Some(Rez { a: p(a), b: p(b), rozsah: None });
                }
            }
        }
    }

    pub fn klik(&mut self, stav: &StavSpravce, s: &Sit3D) {
        match self.cil {
            Some(Cil::Vrchol(i)) => {
                self.vybrany = Some(xy(s, i));
                self.vyska = None;
            }
            Some(Cil::Hrana(a, b)) => match po_otoceni(s, a, b) {
                Ok(_) => {
                    self.zprava = tr("Hrana otočena", "Edge swapped").into();
                    self.posli(stav, s, vec![Editace::OtocitHranu(xy(s, a), xy(s, b))]);
                }
                Err(d) => self.zprava = trf!("Hranu nejde otočit – {}", "The edge cannot be swapped – {}", d),
            },
            None => self.vybrany = None,
        }
    }

    pub fn nalezy<'a>(&self, s: &'a Sit3D) -> Vec<&'a Nalez> {
        s.nalezy.iter().filter(|n| !self.preskocene.contains(&format!("{}|{}", s.id, n.klic()))).collect()
    }

    /// Pravý panel: vybraný bod, krok zpět a nálezy kontroly.
    pub fn panel(&mut self, ui: &mut egui::Ui, stav: &StavSpravce, s: &Sit3D) {
        ui.add_space(6.0);
        ui.label(RichText::new(tr("ÚPRAVY POVRCHU", "SURFACE EDITS")).small().strong().color(SEDA));
        ui.label(&s.jmeno);
        ui.horizontal_wrapped(|ui| {
            for (n, text, napoveda) in [
                (Nastroj::Vyber, tr("Body a hrany", "Points and edges"), tr("klik vybere bod nebo otočí hranu", "click selects a point or swaps an edge")),
                (Nastroj::Hrana, tr("Nakreslit hranu", "Draw edge"), tr("přejeďte myší po hřbetu nebo příkopu, síť se podél čáry srovná", "drag along a ridge or ditch, the triangles follow the line")),
                (Nastroj::Rez, tr("Řez", "Section"), tr("natáhněte čáru přes terén", "drag a line across the terrain")),
                (Nastroj::Plosina, tr("Plošina a jáma", "Platform and pit"), tr("nakreslete obrys a vytáhněte ho do výšky, svahy se napojí na terén", "draw an outline and pull it up or down, the slopes meet the terrain")),
            ] {
                if ui.add(egui::Button::selectable(self.nastroj == n, text)).on_hover_text(napoveda).clicked() {
                    self.nastav_nastroj(n);
                }
            }
        });
        if self.nastroj != Nastroj::Vyber && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.nastav_nastroj(Nastroj::Vyber);
        }
        let pokyn = match self.nastroj {
            Nastroj::Vyber | Nastroj::Plosina | Nastroj::Pruvodce => "",
            Nastroj::Hrana if self.ploche => tr("Stiskněte levé tlačítko a přejeďte přes body. Čára se jich chytá sama. Pohled posouvá prostřední tlačítko, Esc kreslení ukončí.", "Press the left button and drag across the points; the line snaps to them. The middle button pans, Esc ends drawing."),
            Nastroj::Rez if self.ploche => tr("Levým tlačítkem natáhněte čáru přes terén, řez se ukáže dole. Pohled posouvá prostřední tlačítko.", "Drag a line across the terrain with the left button; the section appears below. The middle button pans."),
            Nastroj::Hrana => tr("Stiskněte levé tlačítko a přejeďte přes body. Čára se jich chytá sama. Pohled otáčí prostřední tlačítko, Esc kreslení ukončí.", "Press the left button and drag across the points; the line snaps to them. The middle button orbits, Esc ends drawing."),
            Nastroj::Rez => tr("Levým tlačítkem natáhněte čáru přes terén, řez se ukáže dole. Pohled otáčí prostřední tlačítko.", "Drag a line across the terrain with the left button; the section appears below. The middle button orbits."),
        };
        if !pokyn.is_empty() {
            ui.label(RichText::new(pokyn).small().color(ZLUTA_TEXT));
        }
        if self.nastroj == Nastroj::Plosina {
            self.panel_plosiny(ui, stav, s);
            return;
        }
        if self.nastroj == Nastroj::Pruvodce {
            self.panel_pruvodce(ui, stav, s);
            return;
        }
        ui.add_enabled_ui(!stav.pracuji, |ui| {
            match self.vybrany_index(s) {
                Some(i) => {
                    let ted = s.povrch.globalni(i).2;
                    let mut z = self.vyska.unwrap_or(ted);
                    ui.horizontal(|ui| {
                        ui.label(tr("Výška", "Elevation"));
                        let r = ui.add(
                            egui::DragValue::new(&mut z).speed(0.01).suffix(" m").max_decimals(3).custom_formatter(|v, _| cz(v, 2)).custom_parser(|t| t.replace(',', ".").trim().parse().ok()),
                        );
                        if r.changed() {
                            self.vyska = Some(z);
                        }
                    });
                    ui.label(RichText::new(tr("Napište výšku, nebo bod táhněte nahoru a dolů.", "Type the elevation or drag the point up and down.")).small().color(SEDA));
                    if let Some(b) = s.zmenene.iter().find(|b| b.vrchol == Some(i)) {
                        ui.label(RichText::new(trf!("zaměřeno {} m", "surveyed {} m", cz(b.zamereno[2], 2))).color(BARVA_ZMENY));
                        if ui.button(tr("Vrátit zaměřenou výšku", "Restore surveyed elevation")).clicked() {
                            self.vrat_zamereni(stav, s, &[b]);
                        }
                    }
                    if self.vyska.is_some_and(|v| (v - ted).abs() > 0.0005) {
                        ui.horizontal(|ui| {
                            if ui.button(tr("Použít", "Apply")).clicked() {
                                self.nastav_vysku(stav, s, i, z);
                            }
                            if ui.button(tr("Zrušit", "Cancel")).clicked() {
                                self.vyska = None;
                            }
                        });
                    }
                }
                None if self.nastroj != Nastroj::Vyber => {}
                None => {
                    ui.label(RichText::new(if self.ploche {
                        tr("Kliknutím vyberte bod, nebo otočte hranu. Tažením posouváte pohled.", "Click to select a point or to swap an edge. Dragging pans the view.")
                    } else {
                        tr("Kliknutím vyberte bod, nebo otočte hranu. Tažením otáčíte pohled jako vždy.", "Click to select a point or to swap an edge. Dragging orbits the view as usual.")
                    }).small().color(SEDA));
                }
            }
            ui.add_space(4.0);
            let vratit = self.vratit(stav);
            if ui.add_enabled(vratit.is_some(), egui::Button::new(tr("Vrátit poslední úpravu", "Undo last edit")).shortcut_text("Ctrl+Z")).clicked()
                || (vratit.is_some() && !ui.ctx().egui_wants_keyboard_input() && ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Z)))
            {
                self.vrat(stav);
            }
        });
        if !self.zprava.is_empty() {
            ui.label(RichText::new(&self.zprava).small().color(ZELENA));
        }
        self.panel_zmen(ui, stav, s);
        ui.add_space(10.0);
        ui.label(RichText::new(tr("KONTROLA POVRCHU", "SURFACE CHECK")).small().strong().color(SEDA));
        let nalezy = self.nalezy(s);
        if nalezy.is_empty() {
            ui.label(RichText::new(tr("bez nálezů", "no findings")).color(ZELENA));
        } else {
            ui.label(RichText::new(trf!("nálezy: {}", "findings: {}", nalezy.len())).color(ORANZOVA));
            if ui
                .button(RichText::new(tr("Projít jeden po druhém", "Go through one by one")).strong())
                .on_hover_text(tr("pohled přiletí k nálezu a ukáže stav před opravou a po ní", "the view flies to each finding and shows it before and after the fix"))
                .clicked()
            {
                self.nastav_nastroj(Nastroj::Pruvodce);
                return;
            }
        }
        if !self.preskocene.is_empty() && ui.small_button(tr("Ukázat i přeskočené", "Show skipped too")).clicked() {
            self.preskocene.clear();
        }
        ui.add_space(4.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for n in nalezy.iter().take(200) {
                egui::Frame::new().stroke(ui.visuals().widgets.noninteractive.bg_stroke).corner_radius(6.0).inner_margin(egui::Margin::symmetric(8, 5)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let (nadpis, popis, oprava) = texty(n);
                    ui.label(RichText::new(nadpis).strong());
                    ui.label(RichText::new(popis).small().color(SEDA));
                    ui.horizontal_wrapped(|ui| {
                        if ui.add_enabled(!stav.pracuji, egui::Button::new(oprava)).clicked() {
                            self.zprava = tr("Nález opraven", "Finding fixed").into();
                            self.posli(stav, s, n.opravy.clone());
                        }
                        if ui.button(tr("Ukázat", "Show")).clicked() {
                            self.ukazat = Some(mistni(s, n));
                        }
                        if ui.button(tr("Přeskočit", "Skip")).clicked() {
                            self.preskocene.insert(format!("{}|{}", s.id, n.klic()));
                        }
                    });
                });
                ui.add_space(3.0);
            }
            if nalezy.len() > 200 {
                ui.label(RichText::new(trf!("… a dalších {}", "… and {} more", nalezy.len() - 200)).color(SEDA));
            }
        });
    }
}

/// Zaokrouhlí krok mřížky nahoru na 1, 2 nebo 5 × 10ⁿ.
fn krok(k: f64) -> f64 {
    let r = 10f64.powf(k.max(1e-6).log10().floor());
    [1.0, 2.0, 5.0, 10.0].into_iter().map(|n| n * r).find(|n| *n >= k * 0.999).unwrap_or(10.0 * r)
}

/// Zaměřený bod, jehož výšku úprava změnila.
pub(super) const BARVA_ZMENY: Color32 = Color32::from_rgb(208, 130, 255);
pub(super) const BARVA_VYKOP: Color32 = Color32::from_rgb(226, 126, 88);
pub(super) const BARVA_NASYP: Color32 = Color32::from_rgb(104, 176, 112);
const ZLUTA_TEXT: Color32 = Color32::from_rgb(255, 210, 80);

pub(super) fn mistni(s: &Sit3D, n: &Nalez) -> [f32; 3] {
    mistni_xyz(s, n.poloha)
}

pub(super) fn mistni_xyz(s: &Sit3D, q: [f64; 3]) -> [f32; 3] {
    [(q[0] - s.pocatek.0) as f32, (q[1] - s.pocatek.1) as f32, q[2] as f32]
}

/// Nadpis, popis a text tlačítka nálezu.
fn texty(n: &Nalez) -> (String, String, &'static str) {
    let zn = if n.velikost > 0.0 { "+" } else { "" };
    match n.druh {
        DruhNalezu::Bod => (
            trf!("Bod vybočuje o {}{} m", "Point is off by {}{} m", zn, cz(n.velikost, 2)),
            trf!("výška {}, okolí odpovídá {}", "elevation {}, surroundings suggest {}", cz(n.poloha[2], 2), cz(n.poloha[2] - n.velikost, 2)),
            tr("Srovnat", "Level"),
        ),
        DruhNalezu::Hrana => (
            if n.velikost > 0.0 { tr("Hrana jde napříč hřbetem", "Edge cuts across a ridge") } else { tr("Hrana jde napříč údolím", "Edge cuts across a valley") }.into(),
            trf!("po otočení se výška změní o {}{} m", "swapping changes the elevation by {}{} m", zn, cz(n.velikost, 2)),
            tr("Otočit hranu", "Swap edge"),
        ),
        DruhNalezu::Ploche => (
            trf!("Ploché trojúhelníky: {}", "Flat triangles: {}", n.pocet),
            tr("spojují body stejné výšky, opraví je otočení hran", "they join points of equal elevation; swapping edges fixes them").into(),
            tr("Otočit hrany", "Swap edges"),
        ),
        DruhNalezu::Okraj => (
            trf!("Dlouhé trojúhelníky na okraji: {}", "Long triangles at the edge: {}", n.pocet),
            trf!("nejdelší strana {} m, body v povrchu zůstanou", "longest side {} m, the points stay in the surface", cz(n.velikost, 1)),
            tr("Odebrat", "Remove"),
        ),
    }
}

#[cfg(test)]
mod testy {
    use super::*;

    /// Dva čtverce přes sebe na obrazovce: přední (hloubka 1) kryje zadní (hloubka 5).
    fn sit() -> (Vec<(Pos2, f32)>, Vec<[u32; 3]>) {
        let c = |x: f32, y: f32, h: f32| (Pos2::new(x, y), h);
        (
            vec![c(0.0, 0.0, 1.0), c(100.0, 0.0, 1.0), c(100.0, 100.0, 1.0), c(0.0, 100.0, 1.0), c(50.0, 30.0, 5.0), c(200.0, 30.0, 5.0), c(200.0, 90.0, 5.0)],
            vec![[0, 1, 2], [0, 2, 3], [4, 5, 6]],
        )
    }

    #[test]
    fn vrchol_ma_prednost_pred_hranou_a_zakryte_se_nebere() {
        let (pv, t) = sit();
        assert_eq!(najdi_cil(&pv, &t, Pos2::new(97.0, 98.0)), Some(Cil::Vrchol(2)));
        assert_eq!(najdi_cil(&pv, &t, Pos2::new(52.0, 50.0)), Some(Cil::Hrana(0, 2)));
        assert_eq!(najdi_cil(&pv, &t, Pos2::new(50.0, 31.0)), None, "vrchol 4 je zakrytý");
        assert_eq!(najdi_cil(&pv, &t, Pos2::new(150.0, 31.0)), Some(Cil::Hrana(4, 5)));
        assert_eq!(najdi_cil(&pv, &t, Pos2::new(20.0, 70.0)), None);
    }

    #[test]
    fn vrstevnice_v_trojuhelniku() {
        let v = vrstevnice_v([[0.0, 0.0, 0.2], [10.0, 0.0, 2.2], [0.0, 10.0, 0.2]], 1.0);
        assert_eq!(v.len(), 2);
        assert!((v[0][0][0] - 4.0).abs() < 0.01 || (v[0][1][0] - 4.0).abs() < 0.01);
        assert!(vrstevnice_v([[0.0; 3]; 3], 0.0).is_empty());
    }

    // ── myš v prohlížeči (egui bez okna) ──

    struct Zkouska {
        ctx: egui::Context,
        okno: Okno,
        stav: StavSpravce,
        cas: f64,
    }

    impl Zkouska {
        fn new() -> Self {
            let mut body = Vec::new();
            for i in 0..8 {
                for j in 0..8 {
                    let (x, y) = (i as f64 * 5.0 + ((i * 7 + j * 3) as f64).sin(), j as f64 * 5.0 + ((i * 5 + j * 11) as f64).cos());
                    body.push(Bod { cislo: String::new(), x: -823_000.0 + x, y: -1_070_000.0 + y, z: 300.0 + 0.1 * x + (y / 6.0).sin(), popis: String::new() });
                }
            }
            let p = teren::povrch::Povrch::z_definice(&teren::povrch::Definice { body, ..Default::default() }, 0.001).unwrap();
            let sit = spravce::sit_z_povrchu(p, "st", "st", None, 0.5, 2.5);
            let stav = StavSpravce { site3d: Arc::new(vec![sit]), ..Default::default() };
            let mut okno = Okno::default();
            okno.pohled.povrchy = vec!["st".into()];
            okno.pohled.upravy.zap = true;
            spravce::zaznam_akci::zapni();
            Self { ctx: egui::Context::default(), okno, stav, cas: 0.0 }
        }

        fn snimek(&mut self, udalosti: Vec<egui::Event>) {
            self.cas += 0.05;
            let vstup = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 700.0))),
                time: Some(self.cas),
                events: udalosti,
                ..Default::default()
            };
            let (okno, stav) = (&mut self.okno, &self.stav);
            let mut v = self.ctx.run_ui(vstup, |ui| okno.kresli_3d(ui, stav));
            v.textures_delta.clear();
        }

        fn najed(&mut self, m: Pos2) -> Option<Cil> {
            // první snímek zjistí, že je myš nad pohledem, druhý najde cíl
            self.snimek(vec![egui::Event::PointerMoved(m)]);
            self.snimek(vec![]);
            self.okno.pohled.upravy.cil
        }

        fn tlacitko(&mut self, m: Pos2, dolu: bool) {
            self.snimek(vec![egui::Event::PointerButton { pos: m, button: egui::PointerButton::Primary, pressed: dolu, modifiers: Default::default() }]);
        }

        /// Najde na obrazovce místo s hledaným cílem.
        fn hledej(&mut self, f: impl Fn(&Sit3D, Cil) -> bool) -> (Pos2, Cil) {
            for x in (250..650).step_by(7) {
                for y in (250..450).step_by(7) {
                    let m = Pos2::new(x as f32, y as f32);
                    if let Some(c) = self.najed(m) {
                        if f(&self.stav.site3d[0], c) {
                            return (m, c);
                        }
                    }
                }
            }
            panic!("cíl se nenašel");
        }
    }

    #[test]
    fn tazeni_bodu_zmeni_jen_vysku() {
        let mut z = Zkouska::new();
        let (m, c) = z.hledej(|_, c| matches!(c, Cil::Vrchol(_)));
        let Cil::Vrchol(i) = c else { unreachable!() };
        // výběr kliknutím, teprve pak jde bod táhnout
        z.tlacitko(m, true);
        z.tlacitko(m, false);
        assert_eq!(z.okno.pohled.upravy.vybrany_index(&z.stav.site3d[0]), Some(i));
        assert!(spravce::zaznam_akci::vyber().is_empty());
        z.cas += 2.0;
        assert_eq!(z.najed(m), Some(c));
        let yaw = z.okno.pohled.natoceni();
        z.tlacitko(m, true);
        for k in 1..=6 {
            z.snimek(vec![egui::Event::PointerMoved(m - egui::vec2(0.0, 5.0 * k as f32))]);
        }
        assert!(z.okno.pohled.upravy.tah.is_some());
        assert!(spravce::zaznam_akci::vyber().is_empty(), "zapisuje se až po puštění");
        z.tlacitko(m - egui::vec2(0.0, 30.0), false);
        let akce = spravce::zaznam_akci::vyber();
        let [Akce::UpravitPovrch(id, e)] = &akce[..] else { panic!("{akce:?}") };
        assert_eq!(id, "st");
        let g = z.stav.site3d[0].povrch.globalni(i);
        let [Editace::VlozitBod(b)] = e[..] else { panic!("{e:?}") };
        assert_eq!((b[0], b[1]), (g.0, g.1));
        assert!(b[2] > g.2 + 0.1 && b[2] < g.2 + 5.0, "{} → {}", g.2, b[2]);
        assert_eq!(z.okno.pohled.natoceni(), yaw, "pohled se nemá otočit");
    }

    #[test]
    fn klik_na_hranu_ji_otoci() {
        let mut z = Zkouska::new();
        let (m, c) = z.hledej(|s, c| matches!(c, Cil::Hrana(a, b) if po_otoceni(s, a, b).is_ok()));
        let Cil::Hrana(a, b) = c else { unreachable!() };
        z.tlacitko(m, true);
        z.tlacitko(m, false);
        let akce = spravce::zaznam_akci::vyber();
        let [Akce::UpravitPovrch(_, e)] = &akce[..] else { panic!("{akce:?}") };
        let s = &z.stav.site3d[0];
        assert_eq!(e[..], [Editace::OtocitHranu(xy(s, a), xy(s, b))]);
    }

    #[test]
    fn tazeni_nevybraneho_bodu_otaci() {
        let mut z = Zkouska::new();
        let (m, _) = z.hledej(|_, c| matches!(c, Cil::Vrchol(_)));
        let yaw = z.okno.pohled.natoceni();
        z.tlacitko(m, true);
        for k in 1..=6 {
            z.snimek(vec![egui::Event::PointerMoved(m + egui::vec2(5.0 * k as f32, 0.0))]);
        }
        z.tlacitko(m + egui::vec2(30.0, 0.0), false);
        assert!(spravce::zaznam_akci::vyber().is_empty());
        assert_ne!(z.okno.pohled.natoceni(), yaw);
    }

    #[test]
    fn ve_2d_se_pohled_neotaci_a_upravy_funguji() {
        let mut z = Zkouska::new();
        z.okno.pohled.prepni_2d(true);
        z.snimek(vec![]);
        let shora = (0.0, 90f32.to_radians());
        assert_eq!(z.okno.pohled.natoceni(), shora);
        // hrana se otočí kliknutím
        let (m, c) = z.hledej(|s, c| matches!(c, Cil::Hrana(a, b) if po_otoceni(s, a, b).is_ok()));
        let Cil::Hrana(a, b) = c else { unreachable!() };
        z.tlacitko(m, true);
        z.tlacitko(m, false);
        let e = spravce::zaznam_akci::vyber();
        let s = &z.stav.site3d[0];
        assert!(matches!(&e[..], [Akce::UpravitPovrch(_, e)] if e[..] == [Editace::OtocitHranu(xy(s, a), xy(s, b))]));
        // vybraný bod: bod obrazovky = 1 cm (prvních pár spolkne rozpoznání tažení)
        z.cas += 2.0;
        let (m, c) = z.hledej(|_, c| matches!(c, Cil::Vrchol(_)));
        let Cil::Vrchol(i) = c else { unreachable!() };
        z.tlacitko(m, true);
        z.tlacitko(m, false);
        z.cas += 2.0;
        z.najed(m);
        z.tlacitko(m, true);
        for k in 1..=6 {
            z.snimek(vec![egui::Event::PointerMoved(m - egui::vec2(0.0, 5.0 * k as f32))]);
        }
        z.tlacitko(m - egui::vec2(0.0, 30.0), false);
        let akce = spravce::zaznam_akci::vyber();
        let [Akce::UpravitPovrch(_, e)] = &akce[..] else { panic!("{akce:?}") };
        let [Editace::VlozitBod(q)] = e[..] else { panic!("{e:?}") };
        let dz = q[2] - z.stav.site3d[0].povrch.globalni(i).2;
        assert!((0.2..=0.31).contains(&dz), "{dz}");
        // tažení mimo vybraný bod posouvá, nic neotočí ani neupraví
        z.okno.pohled.upravy.vybrany = None;
        z.cas += 2.0;
        let pred = z.okno.pohled.posunuti();
        z.najed(m);
        z.tlacitko(m, true);
        for k in 1..=6 {
            z.snimek(vec![egui::Event::PointerMoved(m + egui::vec2(8.0 * k as f32, 0.0))]);
        }
        z.tlacitko(m + egui::vec2(48.0, 0.0), false);
        assert_eq!(z.okno.pohled.natoceni(), shora);
        assert!((z.okno.pohled.posunuti() - pred).x > 20.0);
        assert!(spravce::zaznam_akci::vyber().is_empty());
        // zpět do 3D se vrátí původní natočení
        z.okno.pohled.prepni_2d(false);
        z.snimek(vec![]);
        assert!((z.okno.pohled.natoceni().1 - 40f32.to_radians()).abs() < 1e-4);
    }

    #[test]
    fn bez_uprav_se_jen_otaci() {
        let mut z = Zkouska::new();
        let (m, _) = z.hledej(|_, c| matches!(c, Cil::Vrchol(_)));
        z.okno.pohled.upravy.zap = false;
        z.okno.pohled.upravy.cil = None;
        let yaw = z.okno.pohled.natoceni();
        z.tlacitko(m, true);
        for k in 1..=6 {
            z.snimek(vec![egui::Event::PointerMoved(m + egui::vec2(5.0 * k as f32, 0.0))]);
        }
        z.tlacitko(m + egui::vec2(30.0, 0.0), false);
        assert!(spravce::zaznam_akci::vyber().is_empty());
        assert_ne!(z.okno.pohled.natoceni(), yaw);
    }

    /// Dva vrcholy na obrazovce dost daleko od sebe.
    fn dva_vrcholy(z: &mut Zkouska) -> ((Pos2, usize), (Pos2, usize)) {
        let mut v: Vec<(Pos2, usize)> = Vec::new();
        for x in (250..650).step_by(7) {
            for y in (220..480).step_by(7) {
                let m = Pos2::new(x as f32, y as f32);
                if let Some(Cil::Vrchol(i)) = z.najed(m) {
                    if !v.iter().any(|q| q.1 == i) {
                        v.push((m, i));
                    }
                }
            }
        }
        let a = v[0];
        let b = *v.iter().max_by(|p, q| p.0.distance(a.0).total_cmp(&q.0.distance(a.0))).unwrap();
        (a, b)
    }

    fn tahni(z: &mut Zkouska, a: Pos2, b: Pos2) {
        z.najed(a);
        z.tlacitko(a, true);
        for k in 1..=12 {
            z.snimek(vec![egui::Event::PointerMoved(a + (b - a) * (k as f32 / 12.0))]);
        }
        z.tlacitko(b, false);
    }

    #[test]
    fn hrana_tahem_vede_body_a_nic_se_neotoci() {
        let mut z = Zkouska::new();
        let (a, b) = dva_vrcholy(&mut z);
        z.okno.pohled.upravy.nastav_nastroj(Nastroj::Hrana);
        let yaw = z.okno.pohled.natoceni();
        tahni(&mut z, a.0, b.0);
        assert_eq!(z.okno.pohled.natoceni(), yaw);
        let akce = spravce::zaznam_akci::vyber();
        let [Akce::UpravitPovrch(_, e)] = &akce[..] else { panic!("{akce:?}") };
        let s = z.stav.site3d[0].clone();
        let (Some(Editace::PridatHranu(prvni, _)), Some(Editace::PridatHranu(_, posledni))) = (e.first(), e.last()) else { panic!("{e:?}") };
        assert_eq!((*prvni, *posledni), (xy(&s, a.1), xy(&s, b.1)));
        for w in e.windows(2) {
            let (Editace::PridatHranu(_, k), Editace::PridatHranu(p, _)) = (&w[0], &w[1]) else { panic!() };
            assert_eq!(k, p, "úseky navazují");
        }
        // úpravy jdou použít při novém výpočtu povrchu
        let body = (0..s.povrch.vrcholy.len()).map(|i| s.povrch.globalni(i)).map(|g| Bod { cislo: String::new(), x: g.0, y: g.1, z: g.2, popis: String::new() }).collect();
        let p = Povrch::z_definice(&teren::povrch::Definice { body, editace: e.clone(), ..Default::default() }, 0.001).unwrap();
        assert!(p.hlaseni.nepouzite_editace.is_empty());
        assert!(z.okno.pohled.upravy.kresleni.is_none());
        assert_eq!(z.okno.pohled.upravy.nastroj, Nastroj::Hrana, "kreslit jde dál");
    }

    #[test]
    fn navrat_po_care_hranu_zkrati() {
        let mut z = Zkouska::new();
        let (a, b) = dva_vrcholy(&mut z);
        z.okno.pohled.upravy.nastav_nastroj(Nastroj::Hrana);
        z.najed(a.0);
        z.tlacitko(a.0, true);
        for k in (1..=12).chain((0..12).rev()) {
            z.snimek(vec![egui::Event::PointerMoved(a.0 + (b.0 - a.0) * (k as f32 / 12.0))]);
        }
        assert_eq!(z.okno.pohled.upravy.kresleni.as_ref().unwrap().retez, vec![a.1]);
        z.tlacitko(a.0, false);
        assert!(spravce::zaznam_akci::vyber().is_empty());
    }

    #[test]
    fn rez_tahem_a_tazeni_bodu_v_rezu() {
        let mut z = Zkouska::new();
        let (a, b) = dva_vrcholy(&mut z);
        z.okno.pohled.upravy.nastav_nastroj(Nastroj::Rez);
        let yaw = z.okno.pohled.natoceni();
        tahni(&mut z, a.0, b.0);
        assert_eq!(z.okno.pohled.natoceni(), yaw);
        let s = z.stav.site3d[0].clone();
        let r = z.okno.pohled.upravy.rez.as_ref().expect("řez");
        assert_eq!((r.a, r.b), (xy(&s, a.1), xy(&s, b.1)));
        assert_eq!(z.okno.pohled.upravy.nastroj, Nastroj::Vyber);

        // samotný panel řezu
        let mut cas = 100.0;
        let ctx = egui::Context::default();
        let mut snimek = |z: &mut Zkouska, e: Vec<egui::Event>| {
            cas += 0.05;
            let vstup = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(700.0, 260.0))), time: Some(cas), events: e, ..Default::default() };
            let (u, stav) = (&mut z.okno.pohled.upravy, &z.stav);
            let mut v = ctx.run_ui(vstup, |ui| u.panel_rezu(ui, stav, &s));
            v.textures_delta.clear();
        };
        let mut nalez = None;
        'hledani: for x in (60..690).step_by(8) {
            for y in (30..230).step_by(8) {
                let m = Pos2::new(x as f32, y as f32);
                snimek(&mut z, vec![egui::Event::PointerMoved(m)]);
                snimek(&mut z, vec![]);
                if let Some(i) = z.okno.pohled.upravy.najety {
                    nalez = Some((m, i));
                    break 'hledani;
                }
            }
        }
        let (m, i) = nalez.expect("v řezu je bod");
        let t = |pressed| egui::Event::PointerButton { pos: m, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        snimek(&mut z, vec![t(true)]);
        for k in 1..=5 {
            snimek(&mut z, vec![egui::Event::PointerMoved(m + egui::vec2(0.0, 6.0 * k as f32))]);
        }
        assert!(spravce::zaznam_akci::vyber().is_empty());
        snimek(&mut z, vec![t(false)]);
        let akce = spravce::zaznam_akci::vyber();
        let [Akce::UpravitPovrch(_, e)] = &akce[..] else { panic!("{akce:?}") };
        let [Editace::VlozitBod(q)] = e[..] else { panic!("{e:?}") };
        let g = s.povrch.globalni(i);
        assert_eq!((q[0], q[1]), (g.0, g.1));
        assert!(q[2] < g.2, "tažením dolů klesne");
    }

    #[test]
    fn plosina_obdelnikem_vytazeni_a_zapis() {
        let mut z = Zkouska::new();
        z.okno.pohled.upravy.nastav_nastroj(Nastroj::Plosina);
        let yaw = z.okno.pohled.natoceni();
        let (a, b) = (Pos2::new(400.0, 320.0), Pos2::new(480.0, 370.0));
        tahni(&mut z, a, b);
        z.snimek(vec![]);
        let n = z.okno.pohled.upravy.plosina.as_ref().expect("návrh");
        assert!(n.hotovo && n.body.len() == 4, "{:?}", n.body);
        let p = n.plosina().expect("svahy");
        assert!(p.vykop + p.nasyp > 0.0);
        let z0 = n.z;

        // tažení za plošinu mění výšku, vedle ní otáčí
        let stred = a + (b - a) * 0.5;
        z.cas += 2.0;
        tahni(&mut z, stred, stred - egui::vec2(0.0, 24.0));
        z.snimek(vec![]);
        let n = z.okno.pohled.upravy.plosina.as_ref().unwrap();
        assert!(n.z > z0 + 0.1, "{} → {}", z0, n.z);
        assert!(n.plosina().is_some_and(|p| p.nasyp > p.vykop && (p.z - n.z).abs() < 0.006));
        assert_eq!(z.okno.pohled.natoceni(), yaw);
        let z1 = n.z;
        tahni(&mut z, Pos2::new(260.0, 560.0), Pos2::new(320.0, 560.0));
        assert_ne!(z.okno.pohled.natoceni(), yaw);
        assert_eq!(z.okno.pohled.upravy.plosina.as_ref().unwrap().z, z1);
        assert!(spravce::zaznam_akci::vyber().is_empty(), "zapisuje se až tlačítkem");
    }

    #[test]
    fn plosina_po_rozich() {
        let mut z = Zkouska::new();
        z.okno.pohled.upravy.nastav_nastroj(Nastroj::Plosina);
        let rohy = [Pos2::new(400.0, 320.0), Pos2::new(490.0, 330.0), Pos2::new(440.0, 380.0)];
        for m in rohy.into_iter().chain([rohy[0]]) {
            z.cas += 2.0;
            z.najed(m);
            z.tlacitko(m, true);
            z.tlacitko(m, false);
        }
        z.snimek(vec![]);
        let n = z.okno.pohled.upravy.plosina.as_ref().expect("návrh");
        assert_eq!((n.body.len(), n.hotovo), (3, true));
        assert!(n.plosina().is_some());
    }

    #[test]
    fn pridani_a_vypnuti_povrchu_nepohne_pohledem() {
        let mut z = Zkouska::new();
        let (m, c) = z.hledej(|_, c| matches!(c, Cil::Vrchol(_)));
        let Cil::Vrchol(i) = c else { unreachable!() };
        let s = z.stav.site3d[0].clone();
        let g = s.povrch.globalni(i);
        // hluboká jáma kolem nalezeného bodu – změní střed i rozsah výšek
        let body = [(-3.0, -3.0, -20.0), (3.0, -3.0, -20.0), (3.0, 3.0, -20.0), (-3.0, 3.0, -20.0), (0.0, 0.0, 0.0)];
        let body = body.map(|b| Bod { cislo: String::new(), x: g.0 + b.0, y: g.1 + b.1, z: g.2 + b.2, popis: String::new() }).to_vec();
        let p = Povrch::z_definice(&teren::povrch::Definice { body, ..Default::default() }, 0.001).unwrap();
        z.stav.site3d = Arc::new(vec![s.clone(), spravce::sit_z_povrchu(p.clone(), "p", "p", Some(s.pocatek), 0.5, 2.5)]);
        z.okno.pohled.povrchy.push("p".into());
        assert_eq!(z.najed(m), Some(c), "terén po přidání povrchu odskočil");
        // terén vypnutý: zbylý povrch má jiný počátek, bod je pořád pod myší
        z.stav.site3d = Arc::new(vec![spravce::sit_z_povrchu(p, "p", "p", None, 0.5, 2.5)]);
        z.okno.pohled.povrchy = vec!["p".into()];
        let Some(Cil::Vrchol(k)) = z.najed(m) else { panic!("povrch po vypnutí terénu odskočil") };
        let q = z.stav.site3d[0].povrch.globalni(k);
        assert!((q.0 - g.0).hypot(q.1 - g.1) < 0.01, "{q:?} {g:?}");
    }

    #[test]
    fn pruvodce_opravi_preskoci_a_vrati() {
        let mut z = Zkouska::new();
        // dva vadné body daleko od sebe
        let mut body: Vec<Bod> = Vec::new();
        for i in 0..12 {
            for j in 0..12 {
                let (x, y) = (i as f64 * 5.0 + ((i * 7 + j * 3) as f64).sin(), j as f64 * 5.0 + ((i * 5 + j * 11) as f64).cos());
                let chyba = if (i, j) == (3, 3) { 4.0 } else if (i, j) == (8, 8) { -3.0 } else { 0.0 };
                body.push(Bod { cislo: String::new(), x: -823_000.0 + x, y: -1_070_000.0 + y, z: 300.0 + 0.1 * x + chyba, popis: String::new() });
            }
        }
        let postav = |e: Vec<Editace>| {
            let p = Povrch::z_definice(&teren::povrch::Definice { body: body.clone(), editace: e, ..Default::default() }, 0.001).unwrap();
            Arc::new(vec![spravce::sit_z_povrchu(p, "st", "st", None, 0.5, 2.5)])
        };
        z.stav.site3d = postav(vec![]);
        z.stav.povrchy = vec![prehled(0)];
        let bodu = z.stav.site3d[0].nalezy.iter().filter(|n| n.druh == DruhNalezu::Bod).count();
        assert_eq!(bodu, 2, "{:?}", z.stav.site3d[0].nalezy);
        let ctx = egui::Context::default();
        let panel = |z: &mut Zkouska, k: Option<egui::Key>| {
            let e = k.map(|key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() });
            let vstup = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(260.0, 700.0))), events: e.into_iter().collect(), ..Default::default() };
            let s = z.stav.site3d[0].clone();
            let (u, stav) = (&mut z.okno.pohled.upravy, &z.stav);
            let mut v = ctx.run_ui(vstup, |ui| u.panel(ui, stav, &s));
            v.textures_delta.clear();
        };
        let klic = |z: &Zkouska| z.okno.pohled.upravy.pruvodce.as_ref().unwrap().nalez.as_ref().map(|n| n.klic());
        z.okno.pohled.upravy.nastav_nastroj(Nastroj::Pruvodce);
        panel(&mut z, None);
        let prvni = klic(&z).expect("první nález");
        let q = z.okno.pohled.upravy.pruvodce.as_ref().unwrap();
        assert!(!q.zmena_pred.is_empty() && !q.zmena_po.is_empty());

        // pohled doletí k nálezu
        for _ in 0..30 {
            z.snimek(vec![]);
        }
        let n = q_poloha(&z);
        z.snimek(vec![egui::Event::PointerMoved(Pos2::new(450.0, 350.0))]);
        z.snimek(vec![]);
        let k = z.okno.pohled.pod_kurzorem().expect("terén uprostřed");
        assert!((k[0] - n[0]).hypot(k[1] - n[1]) < 3.0, "{k:?} {n:?}");
        assert!(spravce::zaznam_akci::vyber().is_empty());

        // Enter opraví; dokud nepřijde nový povrch, další klávesa nic neudělá
        panel(&mut z, Some(egui::Key::Enter));
        panel(&mut z, Some(egui::Key::Enter));
        let akce = spravce::zaznam_akci::vyber();
        let [Akce::UpravitPovrch(_, e)] = &akce[..] else { panic!("{akce:?}") };
        z.stav.site3d = postav(e.clone());
        z.stav.povrchy = vec![prehled(e.len())];
        panel(&mut z, None);
        let druhy = klic(&z).expect("druhý nález");
        assert_ne!(prvni, druhy);

        // mezerník přeskočí, Backspace se vrátí k přeskočenému
        panel(&mut z, Some(egui::Key::Space));
        panel(&mut z, None);
        assert_ne!(klic(&z).as_ref(), Some(&druhy));
        panel(&mut z, Some(egui::Key::Backspace));
        panel(&mut z, None);
        assert_eq!(klic(&z).as_ref(), Some(&druhy));
        assert!(spravce::zaznam_akci::vyber().is_empty());

        // další Backspace vrátí i opravu
        panel(&mut z, Some(egui::Key::Backspace));
        let akce = spravce::zaznam_akci::vyber();
        assert!(matches!(&akce[..], [Akce::UpravyZkratit(_, 0)]), "{akce:?}");
        z.stav.site3d = postav(vec![]);
        z.stav.povrchy = vec![prehled(0)];
        panel(&mut z, None);
        assert_eq!(klic(&z), Some(prvni));
        panel(&mut z, Some(egui::Key::Escape));
        assert!(z.okno.pohled.upravy.pruvodce.is_none());
    }

    fn q_poloha(z: &Zkouska) -> [f32; 3] {
        mistni(&z.stav.site3d[0], z.okno.pohled.upravy.pruvodce.as_ref().unwrap().nalez.as_ref().unwrap())
    }

    /// Přehled povrchu „st“ s daným počtem úprav.
    fn prehled(uprav: usize) -> spravce::PrehledPovrchu {
        spravce::PrehledPovrchu {
            id: "st".into(),
            jmeno: "st".into(),
            aktivni: true,
            zastaraly: false,
            auto: false,
            styl: String::new(),
            interval: 0.5,
            hlavni: 2.5,
            max_hrana: None,
            skupiny: Vec::new(),
            vyloucene_kody: String::new(),
            stat: Default::default(),
            pocet_bodu: 0,
            vylouceno_bodu: 0,
            polozky: Vec::new(),
            upravy: (0..uprav).map(|_| crate::povrchy::Uprava { e: Editace::Zvednout(0.0), zapnuto: true, ocs: None }).collect(),
            vazba: None,
            hlaseni: None,
        }
    }

    #[test]
    fn zmeneny_bod_jde_vratit_na_zamereni() {
        let mut z = Zkouska::new();
        let (m, c) = z.hledej(|_, c| matches!(c, Cil::Vrchol(_)));
        let Cil::Vrchol(i) = c else { unreachable!() };
        let s = z.stav.site3d[0].clone();
        let g = s.povrch.globalni(i);
        let b = ZmenenyBod { cislo: "7".into(), zamereno: [g.0, g.1, g.2 - 1.0], z: Some(g.2), vrchol: Some(i) };
        z.stav.site3d = Arc::new(vec![Sit3D { zmenene: vec![b], ..s }]);
        // klik bod vybere a panel nabídne vrácení
        z.najed(m);
        z.tlacitko(m, true);
        z.tlacitko(m, false);
        let s = z.stav.site3d[0].clone();
        let ctx = egui::Context::default();
        let snimek = |z: &mut Zkouska, e: Vec<egui::Event>| {
            let vstup = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(260.0, 700.0))), events: e, ..Default::default() };
            let (u, stav) = (&mut z.okno.pohled.upravy, &z.stav);
            let mut v = ctx.run_ui(vstup, |ui| u.panel(ui, stav, &s));
            v.textures_delta.clear();
        };
        let mut vraceno = false;
        for y in (60..260).step_by(6) {
            let q = Pos2::new(40.0, y as f32);
            for e in [vec![egui::Event::PointerMoved(q)], vec![]] {
                snimek(&mut z, e);
            }
            for pressed in [true, false] {
                snimek(&mut z, vec![egui::Event::PointerButton { pos: q, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }]);
            }
            let akce = spravce::zaznam_akci::vyber();
            if let [Akce::UpravitPovrch(_, e)] = &akce[..] {
                assert_eq!(e[..], [Editace::VlozitBod([g.0, g.1, g.2 - 1.0])]);
                vraceno = true;
                break;
            }
            z.okno.pohled.upravy.nastav_nastroj(Nastroj::Vyber);
        }
        assert!(vraceno, "tlačítko vrácení se nenašlo");
    }

    #[test]
    fn krok_mrizky() {
        assert_eq!([0.03, 0.2, 0.7, 1.1, 60.0].map(krok), [0.05, 0.2, 1.0, 2.0, 100.0]);
    }

    #[test]
    fn pri_praci_spravce_se_neupravuje() {
        let mut z = Zkouska::new();
        let (m, _) = z.hledej(|_, c| matches!(c, Cil::Vrchol(_)));
        z.stav.pracuji = true;
        assert_eq!(z.najed(m), None);
        z.tlacitko(m, true);
        z.tlacitko(m, false);
        assert!(spravce::zaznam_akci::vyber().is_empty());
    }
}
