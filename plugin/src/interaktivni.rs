//! Interaktivní příkazy – klikání do výkresu.
//!
//! Open CAD Studio během interaktivního příkazu nedovolí pluginu sahat do
//! výkresu. Příkazy proto jen sbírají vstup, ukazují náhled a výsledek
//! předají hostiteli k vložení (Commit) při ukončení. Zprávy pro uživatele
//! se zobrazují ve výzvě příkazu.

use crate::lang::tr;
use teren::trf;
use ocs_plugin_api::host::codec::entities::{Polyline3D, Text};
use ocs_plugin_api::host::codec::types::Vector3;
use ocs_plugin_api::dialog::{DialogControl, DialogDef, DialogResponse, DialogRow, DialogValue};
use ocs_plugin_api::host::{CommandStep, EntityType, Handle, InteractiveCommand, PreviewWire};

use teren::body::Bod;
use teren::povrch::{Definice, Editace, Povrch};
use teren::skupiny::{SeznamCisel, SkupinaBodu, RUCNE};

use crate::cogo;
use crate::povrchy::{self, ZaznamPovrchu};
use crate::spravce::{self, Akce};

const ZLUTA: [f32; 4] = [1.0, 0.85, 0.2, 1.0];
const CERVENA: [f32; 4] = [1.0, 0.35, 0.3, 1.0];
const ZELENA: [f32; 4] = [0.3, 0.9, 0.4, 1.0];
const SEDA: [f32; 4] = [0.55, 0.75, 0.7, 0.9];

/// Velikost značek v náhledu podle rozměru povrchu.
fn velikost_znacky(p: &Povrch) -> f64 {
    let (mut minx, mut maxx, mut miny, mut maxy) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for v in &p.vrcholy {
        minx = minx.min(v.x);
        maxx = maxx.max(v.x);
        miny = miny.min(v.y);
        maxy = maxy.max(v.y);
    }
    ((maxx - minx).max(maxy - miny) / 150.0).clamp(0.05, 5.0)
}

fn krizek(x: f64, y: f64, z: f64, r: f64, c: [f32; 4]) -> Vec<PreviewWire> {
    vec![
        PreviewWire::line([x - r, y, z], [x + r, y, z], Some(c)),
        PreviewWire::line([x, y - r, z], [x, y + r, z], Some(c)),
    ]
}

fn cislo(b: &Bod) -> &str {
    if b.cislo.is_empty() { "–" } else { &b.cislo }
}

// ── Spojnice přes body ──────────────────────────────────────────────────────

pub struct SpojnicePresBody {
    pub hladina: String,
    pub jmeno_povrchu: String,
    pub body: Vec<Bod>,
    pub vrcholy: Vec<usize>,
    pub tolerance: f64,
    pub zprava: String,
}

impl SpojnicePresBody {
    fn nejblizsi(&self, x: f64, y: f64) -> Option<usize> {
        self.body
            .iter()
            .enumerate()
            .map(|(i, b)| (i, (b.x - x).hypot(b.y - y)))
            .filter(|(_, d)| *d <= self.tolerance)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }
}

impl InteractiveCommand for SpojnicePresBody {
    fn prompt(&self) -> String {
        let pokyn = if self.vrcholy.is_empty() {
            trf!("Spojnice povrchu „{}“ – klikněte na první bod", "Breakline of surface \"{}\" – click the first point", self.jmeno_povrchu)
        } else {
            tr("Další bod (Ctrl+Z nebo znovu poslední bod = zpět, Enter = konec)", "Next point (Ctrl+Z or last point again = undo, Enter = finish)").into()
        };
        if self.zprava.is_empty() { trf!("{}:", "{}:", pokyn) } else { trf!("{} | {}:", "{} | {}:", self.zprava, pokyn) }
    }

    fn on_point(&mut self, pt: [f64; 3]) -> CommandStep {
        let Some(i) = self.nejblizsi(pt[0], pt[1]) else {
            self.zprava = trf!("V okolí {} m není bod zaměření", "No survey point within {} m", povrchy::cislo_cz(self.tolerance));
            return CommandStep::NeedPoint;
        };
        if self.vrcholy.last() == Some(&i) {
            self.vrcholy.pop();
            self.zprava = trf!("Zpět – bod {} odebrán", "Undo – point {} removed", cislo(&self.body[i]));
            return CommandStep::NeedPoint;
        }
        let b = &self.body[i];
        self.zprava = trf!("Bod {} výška {:.3}", "Point {} elevation {:.3}", cislo(b), b.z);
        self.vrcholy.push(i);
        CommandStep::NeedPoint
    }

    fn on_undo_step(&mut self) -> Option<CommandStep> {
        let i = self.vrcholy.pop()?;
        self.zprava = trf!("Zpět – bod {} odebrán", "Undo – point {} removed", cislo(&self.body[i]));
        Some(CommandStep::NeedPoint)
    }

    fn on_cursor_move(&mut self, pt: [f64; 3]) -> Vec<PreviewWire> {
        let mut w = Vec::new();
        let mut cara: Vec<[f64; 3]> = self.vrcholy.iter().map(|&i| [self.body[i].x, self.body[i].y, self.body[i].z]).collect();
        for p in &cara {
            w.push(PreviewWire::circle(*p, self.tolerance * 0.25, Some(CERVENA)));
        }
        match self.nejblizsi(pt[0], pt[1]).map(|i| &self.body[i]) {
            Some(b) => {
                cara.push([b.x, b.y, b.z]);
                w.push(PreviewWire::circle([b.x, b.y, b.z], self.tolerance * 0.5, Some(ZELENA)));
            }
            None => cara.push(pt),
        }
        if cara.len() >= 2 {
            w.push(PreviewWire::with_color(cara, CERVENA));
        }
        w
    }

    fn on_enter(&mut self) -> CommandStep {
        if self.vrcholy.len() < 2 {
            return CommandStep::Done;
        }
        let body: Vec<Vector3> = self.vrcholy.iter().map(|&i| Vector3::new(self.body[i].x, self.body[i].y, self.body[i].z)).collect();
        let mut pl = Polyline3D::from_points(body);
        pl.common.layer = self.hladina.clone();
        CommandStep::CommitAndEnd(EntityType::Polyline3D(pl))
    }
}

// ── Editace povrchu ─────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq)]
pub enum DruhEditace {
    /// Podle místa kurzoru: u vrcholu výška, jinak otočení hrany.
    Upravit,
    OtocitHranu,
    SmazatTrojuhelnik,
    PridatBod,
    OdebratBod,
    PridatHranu,
    SmazatHranu,
}

pub struct EditacePovrchu {
    pub zaznam: ZaznamPovrchu,
    pub definice: Definice,
    pub povrch: Povrch,
    pub druh: DruhEditace,
    pub nove: Vec<Editace>,
    pub zprava: String,
    /// První vrchol u přidání hrany.
    pub prvni: Option<usize>,
    /// Přidání bodu: poloha čeká na výšku z okna.
    pub ceka_vysku: Option<[f64; 2]>,
    /// Interval vrstevnic pro náhled.
    pub interval: f64,
    /// Náhled otočení naposledy najeté hrany (počítá se jednou na hranu).
    otoceni: Option<((usize, usize), Result<Vec<[usize; 3]>, &'static str>)>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Cil {
    Vrchol(usize),
    Hrana(usize, usize),
}

impl EditacePovrchu {
    pub fn new(zaznam: ZaznamPovrchu, definice: Definice, povrch: Povrch, druh: DruhEditace) -> Self {
        let interval = zaznam.interval;
        Self { zaznam, definice, povrch, druh, nove: Vec::new(), zprava: String::new(), prvni: None, ceka_vysku: None, interval, otoceni: None }
    }

    /// Co upraví klik na tomto místě. Meze jsou podle délky nejbližší hrany,
    /// takže nezávisí na velikosti povrchu.
    fn cil(&self, x: f64, y: f64) -> Option<Cil> {
        let ((a, b), d) = self.povrch.nejblizsi_hrana(x, y)?;
        let (ga, gb) = (self.povrch.globalni(a), self.povrch.globalni(b));
        let l = (ga.0 - gb.0).hypot(ga.1 - gb.1);
        let (da, db) = ((ga.0 - x).hypot(ga.1 - y), (gb.0 - x).hypot(gb.1 - y));
        if da.min(db) <= 0.2 * l {
            Some(Cil::Vrchol(if da <= db { a } else { b }))
        } else {
            (d <= 0.3 * l).then_some(Cil::Hrana(a, b))
        }
    }

    fn nahled_otoceni(&mut self, a: usize, b: usize) -> Result<Vec<[usize; 3]>, &'static str> {
        if self.otoceni.as_ref().is_none_or(|o| o.0 != (a, b)) {
            let mut p = self.povrch.clone();
            let r = p.otoc_hranu(a, b).map(|()| p.trojuhelniky.iter().zip(&self.povrch.trojuhelniky).filter(|(n, d)| n != d).map(|(n, _)| *n).collect());
            self.otoceni = Some(((a, b), r));
        }
        self.otoceni.as_ref().map_or(Ok(Vec::new()), |o| o.1.clone())
    }

    fn otoc(&mut self, a: usize, b: usize) {
        match self.povrch.clone().otoc_hranu(a, b) {
            Ok(()) => {
                let (ga, gb) = (self.povrch.globalni(a), self.povrch.globalni(b));
                self.pouzij(Editace::OtocitHranu([ga.0, ga.1], [gb.0, gb.1]));
            }
            Err(duvod) => {
                self.zprava = trf!("Hranu nejde otočit – {}", "The edge cannot be swapped – {}", duvod);
            }
        }
    }

    /// Použije úpravu v náhledu. Do výkresu se všechny zapíšou najednou, až
    /// nástroj skončí (viz `Drop`) – vrátí je pak jeden krok Zpět.
    fn pouzij(&mut self, e: Editace) -> bool {
        self.nove.push(e.clone());
        match self.prepocti() {
            Ok(()) => {
                self.zprava = trf!("✔ {} (celkem {})", "✔ {} (total {})", e.popis(), self.nove.len());
                true
            }
            Err(chyba) => {
                self.nove.pop();
                self.zprava = trf!("Nelze: {}", "Not possible: {}", chyba);
                false
            }
        }
    }

    fn prepocti(&mut self) -> Result<(), String> {
        let mut def = self.definice.clone();
        def.editace.extend(self.nove.iter().cloned());
        self.povrch = Povrch::z_definice(&def, 0.001).map_err(|e| e.to_string())?;
        self.otoceni = None;
        self.prvni = None;
        Ok(())
    }

    /// Dosud provedené, ještě nezapsané úpravy v náhledu.
    fn nahled_novych(&self, r: f64) -> Vec<PreviewWire> {
        let z = |p: &[f64; 2]| [p[0], p[1], self.povrch.vyska(p[0], p[1]).unwrap_or(0.0)];
        self.nove
            .iter()
            .flat_map(|e| match e {
                // otočená hrana už v síti není – ukáže se ta nová přes její střed
                Editace::OtocitHranu(a, b) => {
                    let s = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                    self.povrch
                        .nejblizsi_hrana(s[0], s[1])
                        .map(|((u, v), _)| {
                            let g = |i| { let (x, y, z) = self.povrch.globalni(i); [x, y, z] };
                            PreviewWire::line(g(u), g(v), Some(ZELENA))
                        })
                        .into_iter()
                        .collect::<Vec<_>>()
                }
                Editace::PridatHranu(a, b) => vec![PreviewWire::line(z(a), z(b), Some(ZELENA))],
                Editace::SmazatHranu(a, b) => vec![PreviewWire::line(z(a), z(b), Some(CERVENA))],
                Editace::PridatBod(p) | Editace::VlozitBod(p) => vec![PreviewWire::circle(*p, r, Some(ZELENA))],
                Editace::OdebratBod(p) | Editace::VyjmoutBod(p) | Editace::SmazatTrojuhelnik(p) => krizek(p[0], p[1], z(p)[2], r, CERVENA),
                Editace::Zvednout(_) => Vec::new(),
            })
            .collect()
    }
}

/// Konec nástroje (Enter i Esc): všechny úpravy jdou do výkresu najednou.
impl Drop for EditacePovrchu {
    fn drop(&mut self) {
        if !self.nove.is_empty() {
            spravce::posli(Akce::UpravitPovrch(self.zaznam.id.clone(), std::mem::take(&mut self.nove)));
        }
    }
}

impl InteractiveCommand for EditacePovrchu {
    fn prompt(&self) -> String {
        let pokyn = match self.druh {
            DruhEditace::Upravit => tr("Upravit povrch – klikněte na bod (výška) nebo na hranu (otočení)", "Edit surface – click a point (elevation) or an edge (swap)"),
            DruhEditace::OtocitHranu => tr("Otočit hranu – klikněte na hranu", "Swap edge – click an edge"),
            DruhEditace::SmazatTrojuhelnik => tr("Smazat trojúhelník – klikněte do trojúhelníku", "Delete triangle – click inside a triangle"),
            DruhEditace::PridatBod => tr("Přidat bod – klikněte nebo zadejte x,y,z", "Add point – click or enter x,y,z"),
            DruhEditace::OdebratBod => tr("Odebrat bod – klikněte na vrchol", "Remove point – click a vertex"),
            DruhEditace::PridatHranu if self.prvni.is_some() => tr("Přidat hranu – klikněte na druhý vrchol", "Add edge – click the second vertex"),
            DruhEditace::PridatHranu => tr("Přidat hranu – klikněte na první vrchol", "Add edge – click the first vertex"),
            DruhEditace::SmazatHranu => tr("Smazat hranu – klikněte na hranu", "Delete edge – click an edge"),
        };
        if self.zprava.is_empty() {
            trf!("{} (Ctrl+Z = zpět, Enter = zapsat):", "{} (Ctrl+Z = undo, Enter = save):", pokyn)
        } else {
            trf!("{} · {}, Enter = zapsat:", "{} · {}, Enter = save:", self.zprava, pokyn)
        }
    }

    fn on_point(&mut self, pt: [f64; 3]) -> CommandStep {
        let (x, y) = (pt[0], pt[1]);
        let r = velikost_znacky(&self.povrch) * 3.0;
        match self.druh {
            DruhEditace::Upravit => match self.cil(x, y) {
                Some(Cil::Vrchol(i)) => {
                    let (gx, gy, gz) = self.povrch.globalni(i);
                    self.ceka_vysku = Some([gx, gy]);
                    let radek = |c: DialogControl| DialogRow { controls: vec![c], align_h: None, align_v: None };
                    spravce::ukaz_dialog(DialogDef {
                        title: tr("Výška bodu povrchu", "Surface point elevation").into(),
                        rows: vec![
                            radek(DialogControl::InfoText { text: trf!("Y {:.2}   X {:.2}   (dosud {:.2} m)", "Y {:.2}   X {:.2}   (now {:.2} m)", -gx, -gy, gz), align_h: None }),
                            radek(DialogControl::Number {
                                id: "z".into(),
                                label: tr("Výška Z [m]", "Elevation Z [m]").into(),
                                default: (gz * 1000.0).round() / 1000.0,
                                min: None,
                                max: None,
                                step: Some(0.01),
                            }),
                        ],
                        submit_label: tr("Použít", "Apply").into(),
                        cancel_label: tr("Zrušit", "Cancel").into(),
                        width: Some(340.0),
                        ..DialogDef::new("")
                    });
                }
                Some(Cil::Hrana(a, b)) => self.otoc(a, b),
                None => self.zprava = trf!("Tady není bod ani hrana povrchu „{}“", "No point or edge of surface \"{}\" here", self.zaznam.jmeno),
            },
            DruhEditace::OtocitHranu => match self.povrch.nejblizsi_hrana(x, y) {
                Some(((a, b), d)) if d <= r * 2.0 => self.otoc(a, b),
                _ => self.zprava = trf!("Tady není hrana povrchu „{}“ – klikněte blíž k čáře trojúhelníku (hrany ukáže styl Trojúhelníky)", "No edge of surface \"{}\" here – click closer to a triangle line (the Triangles style shows the edges)", self.zaznam.jmeno),
            },
            DruhEditace::SmazatTrojuhelnik => {
                if self.povrch.trojuhelnik_v_bode(x, y).is_some() {
                    self.pouzij(Editace::SmazatTrojuhelnik([x, y]));
                } else {
                    self.zprava = trf!("Tady není trojúhelník povrchu „{}“ – klikněte dovnitř trojúhelníku", "No triangle of surface \"{}\" here – click inside a triangle", self.zaznam.jmeno);
                }
            }
            DruhEditace::PridatBod => {
                // výška v okně – návrh z povrchu (nebo ze zadaného x,y,z)
                let navrh = if pt[2].abs() > 1e-9 { Some(pt[2]) } else { self.povrch.vyska(x, y) };
                self.ceka_vysku = Some([x, y]);
                let info = match navrh {
                    Some(_) => trf!("Y {:.2}   X {:.2}   (návrh výšky {})", "Y {:.2}   X {:.2}   (suggested elevation {})", -x, -y, tr("z povrchu", "from the surface")),
                    None => trf!("Y {:.2}   X {:.2}   – bod je mimo povrch", "Y {:.2}   X {:.2}   – the point is outside the surface", -x, -y),
                };
                let radek = |c: DialogControl| DialogRow { controls: vec![c], align_h: None, align_v: None };
                spravce::ukaz_dialog(DialogDef {
                    title: tr("Přidat bod", "Add point").into(),
                    rows: vec![
                        radek(DialogControl::InfoText { text: info, align_h: None }),
                        radek(DialogControl::Number {
                            id: "z".into(),
                            label: tr("Výška Z [m]", "Elevation Z [m]").into(),
                            default: (navrh.unwrap_or(0.0) * 1000.0).round() / 1000.0,
                            min: None,
                            max: None,
                            step: Some(0.01),
                        }),
                    ],
                    submit_label: tr("Přidat bod", "Add point").into(),
                    cancel_label: tr("Zrušit", "Cancel").into(),
                    width: Some(340.0),
                    ..DialogDef::new("")
                });
            }
            DruhEditace::OdebratBod => match self.povrch.nejblizsi_vrchol(x, y, r * 2.0) {
                Some(i) => {
                    let (gx, gy, _) = self.povrch.globalni(i);
                    self.pouzij(Editace::OdebratBod([gx, gy]));
                }
                None => self.zprava = trf!("Tady není bod povrchu „{}“ – klikněte blíž k vrcholu trojúhelníku", "No point of surface \"{}\" here – click closer to a triangle vertex", self.zaznam.jmeno),
            },
            DruhEditace::PridatHranu => match self.povrch.nejblizsi_vrchol(x, y, r * 2.0) {
                Some(i) => match self.prvni.take() {
                    None => {
                        self.prvni = Some(i);
                        self.zprava = tr("První vrchol vybrán – klikněte na druhý", "First vertex selected – click the second one").into();
                    }
                    Some(a) if a == i => self.zprava = tr("To je tentýž vrchol – klikněte na jiný", "That is the same vertex – click another one").into(),
                    Some(a) => {
                        let (ga, gb) = (self.povrch.globalni(a), self.povrch.globalni(i));
                        self.pouzij(Editace::PridatHranu([ga.0, ga.1], [gb.0, gb.1]));
                    }
                },
                None => self.zprava = trf!("Tady není bod povrchu „{}“ – klikněte blíž k vrcholu trojúhelníku", "No point of surface \"{}\" here – click closer to a triangle vertex", self.zaznam.jmeno),
            },
            DruhEditace::SmazatHranu => match self.povrch.nejblizsi_hrana(x, y) {
                Some(((a, b), d)) if d <= r * 2.0 => {
                    let (ga, gb) = (self.povrch.globalni(a), self.povrch.globalni(b));
                    self.pouzij(Editace::SmazatHranu([ga.0, ga.1], [gb.0, gb.1]));
                }
                _ => self.zprava = trf!("Tady není hrana povrchu „{}“ – klikněte blíž k čáře trojúhelníku (hrany ukáže styl Trojúhelníky)", "No edge of surface \"{}\" here – click closer to a triangle line (the Triangles style shows the edges)", self.zaznam.jmeno),
            },
        }
        CommandStep::NeedPoint
    }

    fn on_undo_step(&mut self) -> Option<CommandStep> {
        let e = self.nove.pop()?;
        // bez poslední úpravy povrch už jednou vyšel
        let _ = self.prepocti();
        self.zprava = trf!("Zpět – {}", "Undo – {}", e.popis());
        Some(CommandStep::NeedPoint)
    }

    fn on_dialog_response(&mut self, odpoved: DialogResponse) -> CommandStep {
        let Some([x, y]) = self.ceka_vysku.take() else { return CommandStep::NeedPoint };
        if let DialogResponse::Submitted(h) = odpoved {
            if let Some(DialogValue::Number(z)) = h.get("z") {
                if z.is_finite() {
                    // u vrcholu se mění jen výška, síť kolem zůstane
                    let vyska = self.druh == DruhEditace::Upravit;
                    let e = if vyska { Editace::VlozitBod([x, y, *z]) } else { Editace::PridatBod([x, y, *z]) };
                    if self.pouzij(e) && vyska {
                            self.zprava = trf!("✔ výška bodu {:.2} (celkem {})", "✔ point elevation {:.2} (total {})", z, self.nove.len());
                    }
                }
            }
        } else {
            self.zprava = if self.druh == DruhEditace::Upravit { tr("Výška beze změny", "Elevation unchanged") } else { tr("Bod nevložen", "Point not inserted") }.into();
        }
        CommandStep::NeedPoint
    }

    fn on_cursor_move(&mut self, pt: [f64; 3]) -> Vec<PreviewWire> {
        let (x, y) = (pt[0], pt[1]);
        let r = velikost_znacky(&self.povrch);
        let cil = if self.druh == DruhEditace::Upravit { self.cil(x, y) } else { None };
        let otoceni = match cil {
            Some(Cil::Hrana(a, b)) => Some((a, b, self.nahled_otoceni(a, b))),
            _ => None,
        };
        let interval = self.interval;
        let p = &self.povrch;
        let g = |i: usize| {
            let (a, b, c) = p.globalni(i);
            [a, b, c]
        };
        // trojúhelníky v okolí kurzoru – živý náhled upraveného povrchu
        let dosah = r * 25.0;
        let mut w: Vec<PreviewWire> = self.nahled_novych(r);
        for t in &p.trojuhelniky {
            let v = t.map(g);
            if v.iter().any(|q| (q[0] - x).hypot(q[1] - y) <= dosah) {
                w.push(PreviewWire::with_color(vec![v[0], v[1], v[2], v[0]], SEDA));
                if w.len() > 1500 {
                    break;
                }
            }
        }
        match self.druh {
            DruhEditace::Upravit => {
                if let Some(Cil::Vrchol(i)) = cil {
                    w.push(PreviewWire::circle(g(i), r, Some(ZLUTA)));
                }
                if let Some((a, b, nove)) = otoceni {
                    w.push(PreviewWire::line(g(a), g(b), Some(if nove.is_ok() { ZLUTA } else { CERVENA })));
                    for t in nove.unwrap_or_default() {
                        if let [q1, q2] = t.iter().filter(|&&k| k != a && k != b).copied().collect::<Vec<_>>()[..] {
                            w.push(PreviewWire::line(g(q1), g(q2), Some(ZELENA)));
                        }
                        for [u, v] in teren::vrstevnice::v_trojuhelniku(t.map(g), interval) {
                            w.push(PreviewWire::line(u, v, Some(ZELENA)));
                        }
                    }
                }
            }
            DruhEditace::OtocitHranu => {
                if let Some(((a, b), d)) = p.nejblizsi_hrana(x, y) {
                    if d <= r * 6.0 {
                        w.push(PreviewWire::line(g(a), g(b), Some(ZLUTA)));
                    }
                }
            }
            DruhEditace::SmazatTrojuhelnik => {
                if let Some(t) = p.trojuhelnik_v_bode(x, y) {
                    let [a, b, c] = p.trojuhelniky[t].map(g);
                    w.push(PreviewWire::with_color(vec![a, b, c, a], CERVENA));
                }
            }
            DruhEditace::PridatBod => {
                if let Some(z) = p.vyska(x, y) {
                    w.extend(krizek(x, y, z, r, ZELENA));
                }
            }
            DruhEditace::OdebratBod => {
                if let Some(i) = p.nejblizsi_vrchol(x, y, r * 6.0) {
                    w.push(PreviewWire::circle(g(i), r, Some(CERVENA)));
                }
            }
            DruhEditace::PridatHranu => {
                let cil = p.nejblizsi_vrchol(x, y, r * 6.0);
                if let Some(a) = self.prvni {
                    w.push(PreviewWire::circle(g(a), r, Some(ZELENA)));
                    let konec = cil.map(g).unwrap_or(pt);
                    w.push(PreviewWire::line(g(a), konec, Some(ZLUTA)));
                }
                if let Some(i) = cil {
                    w.push(PreviewWire::circle(g(i), r, Some(ZLUTA)));
                }
            }
            DruhEditace::SmazatHranu => {
                if let Some(((a, b), d)) = p.nejblizsi_hrana(x, y) {
                    if d <= r * 6.0 {
                        for t in p.trojuhelniky.iter().filter(|t| t.contains(&a) && t.contains(&b)) {
                            let [q1, q2, q3] = t.map(g);
                            w.push(PreviewWire::with_color(vec![q1, q2, q3, q1], CERVENA));
                        }
                    }
                }
            }
        }
        w
    }

    fn on_enter(&mut self) -> CommandStep {
        CommandStep::Done
    }
}

// ── Výška v bodě ─────────────────────────────────────────────────────────────

/// Odkud bere výšku příkaz Výška v bodě.
pub enum ZdrojVysky {
    /// Povrch Terénu.
    Teren(Povrch),
    /// Nativní povrch OCS (trojúhelníky z `AECC_TIN_SURFACE`) a velikost značky.
    Ocs(trasy::profil::Povrch, f64),
}

impl ZdrojVysky {
    pub fn vyska(&self, x: f64, y: f64) -> Option<f64> {
        match self {
            ZdrojVysky::Teren(p) => p.vyska(x, y),
            ZdrojVysky::Ocs(p, _) => p.vyska(x, y),
        }
    }
    fn znacka(&self) -> f64 {
        match self {
            ZdrojVysky::Teren(p) => velikost_znacky(p),
            ZdrojVysky::Ocs(_, z) => *z,
        }
    }
}

pub struct VyskaVBode {
    pub povrch: ZdrojVysky,
    pub hladina: String,
    pub vyska_textu: f64,
    pub zprava: String,
}

impl InteractiveCommand for VyskaVBode {
    fn prompt(&self) -> String {
        if self.zprava.is_empty() {
            tr("Výška v bodě – klikněte do povrchu (Enter = konec):", "Elevation at point – click on the surface (Enter = finish):").into()
        } else {
            trf!("{} | další bod (Enter = konec):", "{} | next point (Enter = finish):", self.zprava)
        }
    }
    fn on_point(&mut self, pt: [f64; 3]) -> CommandStep {
        match self.povrch.vyska(pt[0], pt[1]) {
            Some(z) => {
                self.zprava = trf!("Výška {:.3}", "Elevation {:.3}", z);
                let mut t = Text::with_value(format!("{z:.2}"), Vector3::new(pt[0], pt[1], z)).with_height(self.vyska_textu);
                t.common.layer = self.hladina.clone();
                CommandStep::Commit(EntityType::Text(t))
            }
            None => {
                self.zprava = tr("Mimo povrch", "Outside the surface").into();
                CommandStep::NeedPoint
            }
        }
    }
    fn on_cursor_move(&mut self, pt: [f64; 3]) -> Vec<PreviewWire> {
        match self.povrch.vyska(pt[0], pt[1]) {
            Some(z) => krizek(pt[0], pt[1], z, self.povrch.znacka(), ZELENA),
            None => Vec::new(),
        }
    }
    fn on_enter(&mut self) -> CommandStep {
        CommandStep::Done
    }
}

// ── Výběr aktivního povrchu ─────────────────────────────────────────────────

pub struct VybratPovrch {
    /// (handle objektu, id povrchu, jméno povrchu)
    pub objekty: Vec<(Handle, String, String)>,
    pub vybrano: Option<String>,
    pub zprava: String,
}

impl InteractiveCommand for VybratPovrch {
    fn prompt(&self) -> String {
        match &self.vybrano {
            Some(j) => trf!("Aktivní povrch je „{}“ (Enter = konec):", "The active surface is \"{}\" (Enter = finish):", j),
            None if !self.zprava.is_empty() => trf!("{} | klikněte na povrch:", "{} | click a surface:", self.zprava),
            None => tr("Vyberte povrch – klikněte na jeho čáru nebo trojúhelník:", "Select a surface – click one of its lines or triangles:").into(),
        }
    }
    fn on_point(&mut self, _pt: [f64; 3]) -> CommandStep {
        if self.vybrano.is_some() { CommandStep::Done } else { CommandStep::NeedPoint }
    }
    fn needs_object_pick(&self) -> bool {
        self.vybrano.is_none()
    }
    fn on_object_pick(&mut self, handle: Handle, _pt: [f64; 3]) -> CommandStep {
        match self.objekty.iter().find(|(h, _, _)| *h == handle) {
            Some((_, id, jmeno)) => {
                povrchy::nastav_aktivni(id);
                self.vybrano = Some(jmeno.clone());
            }
            None => self.zprava = tr("Objekt nepatří k žádnému povrchu", "The object does not belong to any surface").into(),
        }
        CommandStep::NeedPoint
    }
    fn on_enter(&mut self) -> CommandStep {
        CommandStep::Done
    }
}

// ── Nové body ───────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq)]
pub enum DruhBodu {
    /// Výška zadaná (x,y,z), předvolená, nebo z aktivního povrchu.
    Rucne,
    /// Výška z aktivního povrchu.
    NaPovrchu,
    /// Body pro nový povrch – po Enter vznikne skupina a z ní povrch.
    ProPovrch,
}

pub struct NovyBod {
    pub druh: DruhBodu,
    pub dalsi: u64,
    pub kod: String,
    /// Předvolená výška nových bodů.
    pub vyska: Option<f64>,
    pub povrch: Option<(String, Povrch)>,
    /// Styly bodů a měřítko pro grafiku nových bodů.
    pub styly: crate::styly::Rozlisovac,
    pub meritko: f64,
    /// Body vytvořené tímto příkazem.
    pub body: Vec<Bod>,
    /// U povrchu z naklikaných bodů: skupina a jméno nového povrchu.
    pub skupina: Option<SkupinaBodu>,
    pub jmeno_povrchu: String,
    pub zprava: String,
    /// Ruční bod: poloha je zadaná, čeká se na výšku.
    pub ceka_vysku: Option<[f64; 3]>,
}

impl NovyBod {
    /// Výška nabídnutá u ručního bodu (Enter): z povrchu, jinak jako předchozí bod.
    fn navrh_vysky(&self, x: f64, y: f64, z: f64) -> Option<(f64, &'static str)> {
        self.povrch
            .as_ref()
            .and_then(|(_, p)| p.vyska(x, y))
            .map(|z| (z, tr("z povrchu", "from the surface")))
            .or((z.abs() > 1e-9).then_some((z, tr("z místa kliknutí", "from the clicked location"))))
            .or(self.body.last().map(|b| (b.z, tr("jako předchozí bod", "same as the previous point"))))
    }

    /// Dialog s výškou (a kódem) ručního bodu – otevře se po kliknutí.
    fn dialog_vysky(&self, [x, y, z]: [f64; 3]) -> DialogDef {
        let (navrh, odkud) = self.navrh_vysky(x, y, z).unwrap_or((0.0, ""));
        let info = if odkud.is_empty() { format!("Y {:.2}   X {:.2}", -x, -y) } else { trf!("Y {:.2}   X {:.2}   (návrh výšky {})", "Y {:.2}   X {:.2}   (suggested elevation {})", -x, -y, odkud) };
        let radek = |c: DialogControl| DialogRow { controls: vec![c], align_h: None, align_v: None };
        DialogDef {
            title: trf!("Bod {}", "Point {}", self.dalsi),
            rows: vec![
                radek(DialogControl::InfoText { text: info, align_h: None }),
                radek(DialogControl::Number { id: "z".into(), label: tr("Výška Z [m]", "Elevation Z [m]").into(), default: (navrh * 1000.0).round() / 1000.0, min: None, max: None, step: Some(0.01) }),
                radek(DialogControl::Text { id: "kod".into(), label: tr("Kód / popis", "Code / description").into(), default: self.kod.clone() }),
            ],
            submit_label: tr("Vložit bod", "Insert point").into(),
            cancel_label: tr("Zrušit", "Cancel").into(),
            width: Some(340.0),
            ..DialogDef::new("")
        }
    }

    fn vytvor(&mut self, x: f64, y: f64, z: f64, puvod: &str) -> CommandStep {
        let b = Bod { cislo: self.dalsi.to_string(), x, y, z, popis: self.kod.clone() };
        self.dalsi += 1;
        self.zprava = trf!("Bod {} výška {:.3} ({})", "Point {} elevation {:.3} ({})", b.cislo, z, puvod);
        self.body.push(b.clone());
        match self.druh {
            DruhBodu::ProPovrch => CommandStep::NeedPoint,
            _ => CommandStep::CommitMany(self.objekty(&b)),
        }
    }

    fn vyska_v(&self, pt: [f64; 3]) -> Result<(f64, &'static str), String> {
        let zadana = (pt[2].abs() > 1e-9).then_some(pt[2]);
        let z_povrchu = self.povrch.as_ref().and_then(|(_, p)| p.vyska(pt[0], pt[1]));
        match self.druh {
            DruhBodu::NaPovrchu => z_povrchu.map(|z| (z, tr("z povrchu", "from the surface"))).ok_or_else(|| tr("Mimo povrch", "Outside the surface").into()),
            DruhBodu::Rucne => zadana
                .map(|z| (z, tr("zadaná", "entered")))
                .or(self.vyska.map(|z| (z, tr("předvolená", "preset"))))
                .or(z_povrchu.map(|z| (z, tr("z povrchu", "from the surface"))))
                .ok_or_else(|| tr("Neznám výšku – zadejte x,y,z nebo předvolte výšku v Prospektoru (Body)", "Elevation unknown – enter x,y,z or preset the elevation in the Prospector (Points)").into()),
            DruhBodu::ProPovrch => zadana
                .map(|z| (z, tr("zadaná", "entered")))
                .or(self.vyska.map(|z| (z, tr("předvolená", "preset"))))
                .or(self.body.last().map(|b| (b.z, tr("jako předchozí bod", "same as the previous point"))))
                .ok_or_else(|| tr("Neznám výšku – zadejte x,y,z nebo předvolte výšku v Prospektoru (Body)", "Elevation unknown – enter x,y,z or preset the elevation in the Prospector (Points)").into()),
        }
    }

    fn velikost(&self) -> f64 {
        (self.meritko * 0.0012).max(0.05)
    }

    fn objekty(&self, b: &Bod) -> Vec<EntityType> {
        cogo::objekty_bodu(b, RUCNE, &self.styly.styl(b, RUCNE, ""), self.meritko)
    }

    fn povrch_z_bodu(&self, navic: Option<[f64; 3]>) -> Option<Povrch> {
        let mut body = self.body.clone();
        if let Some(p) = navic {
            body.push(Bod { cislo: String::new(), x: p[0], y: p[1], z: p[2], popis: String::new() });
        }
        if body.len() < 3 {
            return None;
        }
        Povrch::z_definice(&Definice { body, ..Default::default() }, 0.001).ok()
    }
}

impl InteractiveCommand for NovyBod {
    fn prompt(&self) -> String {
        if let Some([x, y, z]) = self.ceka_vysku {
            let navrh = match self.navrh_vysky(x, y, z) {
                Some((z, odkud)) => trf!("Enter = {:.2} {}", "Enter = {:.2} {}", z, odkud),
                None => tr("Esc = zrušit", "Esc = cancel").into(),
            };
            let z = if self.zprava.is_empty() { String::new() } else { format!("{} | ", self.zprava) };
            return trf!("{}Bod {} – napište výšku a Enter ({}):", "{}Point {} – type the elevation and press Enter ({}):", z, self.dalsi, navrh);
        }
        let pokyn = match self.druh {
            DruhBodu::Rucne => trf!("Bod {} – klikněte nebo zadejte x,y,z", "Point {} – click or enter x,y,z", self.dalsi),
            DruhBodu::NaPovrchu => trf!("Bod {} na povrchu „{}“ – klikněte", "Point {} on surface \"{}\" – click", self.dalsi, self.povrch.as_ref().map_or("", |(j, _)| j.as_str())),
            DruhBodu::ProPovrch if self.body.len() < 3 => trf!("Povrch „{}“: bod {} – klikněte nebo zadejte x,y,z (Ctrl+Z = zpět, nejméně 3 body)", "Surface \"{}\": point {} – click or enter x,y,z (Ctrl+Z = undo, at least 3 points)", self.jmeno_povrchu, self.dalsi),
            DruhBodu::ProPovrch => trf!("Povrch „{}“: bod {} (Ctrl+Z = zpět, Enter = vytvořit povrch z {} bodů)", "Surface \"{}\": point {} (Ctrl+Z = undo, Enter = create the surface from {} points)", self.jmeno_povrchu, self.dalsi, self.body.len()),
        };
        let konec = if self.druh == DruhBodu::ProPovrch { "" } else { tr(" (Enter = konec)", " (Enter = finish)") };
        if self.zprava.is_empty() { trf!("{}{}:", "{}{}:", pokyn, konec) } else { trf!("{} | {}{}:", "{} | {}{}:", self.zprava, pokyn, konec) }
    }

    fn on_point(&mut self, pt: [f64; 3]) -> CommandStep {
        // Výška ručního bodu: číslo napsané do příkazového řádku Open CAD Studio
        // předá jako bod v této vzdálenosti od posledního bodu (zadání vzdálenosti),
        // takže výška = vzdálenost od místa bodu.
        if let Some([x, y, _]) = self.ceka_vysku.take() {
            let z = (pt[0] - x).hypot(pt[1] - y);
            return self.vytvor(x, y, z, tr("zadaná", "entered"));
        }
        if self.druh == DruhBodu::Rucne && self.vyska.is_none() {
            self.ceka_vysku = Some(pt);
            self.zprava.clear();
            spravce::ukaz_dialog(self.dialog_vysky(pt));
            return CommandStep::NeedPoint;
        }
        if self.druh == DruhBodu::ProPovrch {
            if let Some(b) = self.body.last() {
                if (b.x - pt[0]).hypot(b.y - pt[1]) <= self.velikost() {
                    let b = self.body.pop().unwrap();
                    self.dalsi -= 1;
                    self.zprava = trf!("Zpět – bod {} odebrán", "Undo – point {} removed", b.cislo);
                    return CommandStep::NeedPoint;
                }
            }
        }
        let (z, puvod) = match self.vyska_v(pt) {
            Ok(v) => v,
            Err(e) => {
                self.zprava = e;
                return CommandStep::NeedPoint;
            }
        };
        self.vytvor(pt[0], pt[1], z, puvod)
    }

    fn on_undo_step(&mut self) -> Option<CommandStep> {
        // čekání na výšku zrušit; body pro povrch ještě nejsou ve výkrese.
        // Ostatní body jsou už zapsané – ty vrací Zpět výkresu.
        if self.ceka_vysku.take().is_some() {
            self.zprava.clear();
            return Some(CommandStep::NeedPoint);
        }
        if self.druh != DruhBodu::ProPovrch {
            return None;
        }
        let b = self.body.pop()?;
        self.dalsi -= 1;
        self.zprava = trf!("Zpět – bod {} odebrán", "Undo – point {} removed", b.cislo);
        Some(CommandStep::NeedPoint)
    }

    fn on_dialog_response(&mut self, odpoved: DialogResponse) -> CommandStep {
        let Some([x, y, _]) = self.ceka_vysku.take() else { return CommandStep::NeedPoint };
        match odpoved {
            DialogResponse::Submitted(h) => {
                if let Some(DialogValue::Text(k)) = h.get("kod") {
                    self.kod = k.trim().to_string();
                }
                match h.get("z") {
                    Some(DialogValue::Number(z)) if z.is_finite() => self.vytvor(x, y, *z, tr("zadaná", "entered")),
                    _ => {
                        self.zprava = tr("Výšku napište číslem", "Enter the elevation as a number").into();
                        CommandStep::NeedPoint
                    }
                }
            }
            DialogResponse::Cancelled => {
                self.zprava = tr("Bod nevložen", "Point not inserted").into();
                CommandStep::NeedPoint
            }
        }
    }

    fn on_cursor_move(&mut self, pt: [f64; 3]) -> Vec<PreviewWire> {
        let r = self.velikost();
        if let Some([x, y, z]) = self.ceka_vysku {
            let z = self.navrh_vysky(x, y, z).map_or(0.0, |v| v.0);
            return krizek(x, y, z, r, ZLUTA);
        }
        let mut w = Vec::new();
        for b in &self.body {
            w.push(PreviewWire::circle([b.x, b.y, b.z], r * 0.6, Some(ZLUTA)));
        }
        let z = self.vyska_v(pt).ok().map(|v| v.0);
        if self.druh == DruhBodu::ProPovrch {
            let kurzor = z.map(|z| [pt[0], pt[1], z]);
            if let Some(p) = self.povrch_z_bodu(kurzor) {
                for t in &p.trojuhelniky {
                    let v = t.map(|i| {
                        let (a, b, c) = p.globalni(i);
                        [a, b, c]
                    });
                    w.push(PreviewWire::with_color(vec![v[0], v[1], v[2], v[0]], SEDA));
                }
            } else {
                let mut cara: Vec<[f64; 3]> = self.body.iter().map(|b| [b.x, b.y, b.z]).collect();
                cara.push(pt);
                if cara.len() >= 2 {
                    w.push(PreviewWire::with_color(cara, SEDA));
                }
            }
        }
        match z {
            Some(z) => w.extend(krizek(pt[0], pt[1], z, r, ZELENA)),
            None => w.extend(krizek(pt[0], pt[1], 0.0, r, CERVENA)),
        }
        w
    }

    fn on_enter(&mut self) -> CommandStep {
        if let Some([x, y, z]) = self.ceka_vysku {
            return match self.navrh_vysky(x, y, z) {
                Some((z, odkud)) => {
                    self.ceka_vysku = None;
                    self.vytvor(x, y, z, odkud)
                }
                None => {
                    self.zprava = tr("Výšku napište číslem", "Enter the elevation as a number").into();
                    CommandStep::NeedPoint
                }
            };
        }
        if self.druh != DruhBodu::ProPovrch {
            return CommandStep::Done;
        }
        let Some(mut s) = self.skupina.take() else { return CommandStep::Done };
        if self.body.len() < 3 {
            return CommandStep::Done;
        }
        let mut cisla = SeznamCisel::default();
        cisla.pridej(&self.body.iter().map(|b| b.cislo.clone()).collect::<Vec<_>>());
        s.cisla = cisla.text();
        let n = self.body.len() as f64;
        let stred = [self.body.iter().map(|b| b.x).sum::<f64>() / n, self.body.iter().map(|b| b.y).sum::<f64>() / n, 0.0];
        let mut ent: Vec<EntityType> = self.body.iter().flat_map(|b| self.objekty(b)).collect();
        ent.push(cogo::nosic_skupiny(&s, stred));
        // povrch vytvoří Prospektor, až příkaz skončí a skupina bude ve výkrese
        spravce::posli(Akce::Odlozena(
            Box::new(Akce::PovrchZeSkupiny(s.id.clone(), Some(self.jmeno_povrchu.clone()), true)),
            spravce::Podminka::Skupina(s.id.clone()),
        ));
        CommandStep::CommitManyAndEnd(ent)
    }
}

#[cfg(test)]
mod testy {
    use super::*;

    fn nastroj() -> EditacePovrchu {
        let mut body = Vec::new();
        for i in 0..6 {
            for j in 0..6 {
                let (x, y) = (i as f64 * 5.0 + ((i * 7 + j * 3) as f64).sin(), j as f64 * 5.0 + ((i * 5 + j * 11) as f64).cos());
                body.push(Bod { cislo: String::new(), x: -823_000.0 + x, y: -1_070_000.0 + y, z: 300.0 + 0.2 * x + (y / 6.0).sin(), popis: String::new() });
            }
        }
        let def = Definice { body, ..Default::default() };
        let p = Povrch::z_definice(&def, 0.001).unwrap();
        spravce::zaznam_akci::zapni();
        let mut e = EditacePovrchu::new(ZaznamPovrchu::novy("st".into(), "st".into(), false), def, p, DruhEditace::Upravit);
        e.interval = 0.5;
        e
    }

    /// Vnitřní hrana, kterou jde otočit.
    fn hrana(e: &EditacePovrchu) -> (usize, usize) {
        let p = &e.povrch;
        p.trojuhelniky.iter().flat_map(|t| [(t[0], t[1]), (t[1], t[2])]).map(|(a, b)| (a.min(b), a.max(b))).find(|&(a, b)| p.clone().otoc_hranu(a, b).is_ok()).unwrap()
    }

    #[test]
    fn upravit_u_hrany_otaci_a_nahled_ukaze_vysledek() {
        let mut e = nastroj();
        let (a, b) = hrana(&e);
        let (ga, gb) = (e.povrch.globalni(a), e.povrch.globalni(b));
        let m = [(ga.0 + gb.0) / 2.0, (ga.1 + gb.1) / 2.0, 0.0];
        assert_eq!(e.cil(m[0], m[1]), Some(Cil::Hrana(a, b)));
        assert!(e.on_cursor_move(m).iter().any(|w| w.color() == Some(ZELENA)), "nová hrana v náhledu");
        let mut cekam = e.povrch.clone();
        cekam.otoc_hranu(a, b).unwrap();
        assert!(matches!(e.on_point(m), CommandStep::NeedPoint));
        let mn = |p: &Povrch| p.trojuhelniky.iter().map(|t| { let mut t = *t; t.sort_unstable(); t }).collect::<std::collections::BTreeSet<_>>();
        assert_eq!(mn(&e.povrch), mn(&cekam));
    }

    #[test]
    fn upravy_se_zapisou_najednou_a_zpet_vrati_posledni() {
        spravce::zaznam_akci::zapni();
        let mut e = nastroj();
        let puvodni = e.povrch.trojuhelniky.clone();
        let (a, b) = hrana(&e);
        let (ga, gb) = (e.povrch.globalni(a), e.povrch.globalni(b));
        let m = [(ga.0 + gb.0) / 2.0, (ga.1 + gb.1) / 2.0, 0.0];
        e.on_point(m);
        assert!(e.on_undo_step().is_some());
        assert_eq!(e.povrch.trojuhelniky, puvodni);
        assert!(e.on_undo_step().is_none(), "není co vracet");
        e.on_point(m);
        assert!(spravce::zaznam_akci::vyber().is_empty(), "během nástroje se nezapisuje");
        drop(e);
        let akce = spravce::zaznam_akci::vyber();
        assert!(matches!(&akce[..], [Akce::UpravitPovrch(id, e)] if id == "st" && e.len() == 1), "{akce:?}");
    }

    #[test]
    fn upravit_u_vrcholu_zmeni_jen_vysku() {
        let mut e = nastroj();
        let i = 14;
        let g = e.povrch.globalni(i);
        assert_eq!(e.cil(g.0 + 0.3, g.1), Some(Cil::Vrchol(i)));
        let pred = e.povrch.trojuhelniky.clone();
        e.ceka_vysku = Some([g.0, g.1]);
        let h = std::collections::HashMap::from([("z".to_string(), DialogValue::Number(g.2 + 1.25))]);
        assert!(matches!(e.on_dialog_response(DialogResponse::Submitted(h)), CommandStep::NeedPoint));
        assert_eq!(e.nove.len(), 1);
        assert!((e.povrch.vyska(g.0, g.1).unwrap() - g.2 - 1.25).abs() < 1e-6);
        assert_eq!(e.povrch.trojuhelniky, pred, "síť se nemění");
        assert!(matches!(e.nove[..], [Editace::VlozitBod(_)]));
    }

    #[test]
    fn upravit_mimo_povrch_nic_neudela() {
        let mut e = nastroj();
        assert_eq!(e.cil(-822_900.0, -1_069_900.0), None);
        assert!(matches!(e.on_point([-822_900.0, -1_069_900.0, 0.0]), CommandStep::NeedPoint));
        assert!(e.nove.is_empty());
    }
}
