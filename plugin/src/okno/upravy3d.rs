//! Úpravy povrchu v prohlížeči 3D: tažení výšky bodu, otočení hrany a nálezy
//! kontroly s opravou. Kreslí a ovládá se z `pohled3d.rs`, do výkresu zapisuje
//! správce (`Akce::UpravitPovrch`).

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::Pos2;
use teren::kontrola_povrchu::{DruhNalezu, Nalez};
use teren::povrch::Editace;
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

/// Tažený vrchol.
#[derive(Clone, Copy)]
pub(super) struct Tah {
    pub vrchol: usize,
    pub z0: f32,
    pub z: f32,
}

#[derive(Default)]
pub(super) struct Upravy3D {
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
    let (lo, hi) = (t[0][2].min(t[1][2]).min(t[2][2]), t[0][2].max(t[1][2]).max(t[2][2]));
    if interval <= 0.0 || (hi - lo) / interval > 200.0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for k in (lo / interval).ceil() as i64..=(hi / interval).floor() as i64 {
        let z = k as f32 * interval + 1e-4;
        let mut b = Vec::with_capacity(2);
        for (p, q) in [(0, 1), (1, 2), (2, 0)] {
            let (p, q) = (t[p], t[q]);
            if (p[2] < z) != (q[2] < z) {
                let s = (z - p[2]) / (q[2] - p[2]);
                b.push([p[0] + (q[0] - p[0]) * s, p[1] + (q[1] - p[1]) * s, z]);
            }
        }
        if let [a, b] = b[..] {
            out.push([a, b]);
        }
    }
    out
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
                None => {
                    ui.label(RichText::new(tr("Kliknutím vyberte bod, nebo otočte hranu. Tažením otáčíte pohled jako vždy.", "Click to select a point or to swap an edge. Dragging orbits the view as usual.")).small().color(SEDA));
                }
            }
            ui.add_space(4.0);
            let vratit = self.historie.last().filter(|h| stav.povrchy.iter().any(|p| p.id == h.0 && p.upravy.len() == h.2)).cloned();
            if ui.add_enabled(vratit.is_some(), egui::Button::new(tr("Vrátit poslední úpravu", "Undo last edit"))).clicked() {
                if let Some((id, pred, _)) = vratit {
                    self.historie.pop();
                    self.cekam = None;
                    self.vyska = None;
                    self.zprava = tr("Úprava vrácena", "Edit undone").into();
                    spravce::posli(Akce::UpravyZkratit(id, pred));
                }
            }
        });
        if !self.zprava.is_empty() {
            ui.label(RichText::new(&self.zprava).small().color(ZELENA));
        }
        ui.add_space(10.0);
        ui.label(RichText::new(tr("KONTROLA POVRCHU", "SURFACE CHECK")).small().strong().color(SEDA));
        let nalezy = self.nalezy(s);
        if nalezy.is_empty() {
            ui.label(RichText::new(tr("bez nálezů", "no findings")).color(ZELENA));
        } else {
            ui.label(RichText::new(trf!("nálezy: {}", "findings: {}", nalezy.len())).color(ORANZOVA));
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

pub(super) fn mistni(s: &Sit3D, n: &Nalez) -> [f32; 3] {
    [(n.poloha[0] - s.pocatek.0) as f32, (n.poloha[1] - s.pocatek.1) as f32, n.poloha[2] as f32]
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
