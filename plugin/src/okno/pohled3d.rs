//! Prohlížeč povrchu 3D: otáčení, převýšení, barvy podle výšky nebo sklonu.
//! Kreslí se v okně Prospektoru (egui), výkres se nemění.

use crate::lang::tr;
use teren::trf;
use super::*;
use crate::spravce::Sit3D;
use egui::{epaint::Vertex, Mesh, PointerButton, Pos2, Stroke, Vec2};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Barvy {
    #[default]
    Vyska,
    Jednobarevne,
    Sklon,
}

/// Plynulý přelet k místu. Měřítko a posun jsou vůči terénu, takže let
/// nevadí ani výměna povrchu.
struct Let {
    cil: [f64; 3],
    od: f64,
    m0: f32,
    m1: f32,
    posun: Vec2,
}

const DELKA_LETU: f64 = 0.7;

pub(super) struct Pohled3D {
    /// Střed (globálně) a rozměr zobrazených sítí z minulého snímku.
    ramec: Option<([f64; 3], f32)>,
    let_k: Option<Let>,
    /// Pohled 2D: zamčený půdorys, tažení posouvá místo otáčení.
    pub(super) ploche: bool,
    /// Natočení 3D, ke kterému se vrátí přepnutí z 2D.
    natoceni_3d: (f32, f32),
    /// Natočení, na které se má pohled přepnout v příštím snímku.
    prepnout: Option<(f32, f32)>,
    yaw: f32,
    pitch: f32,
    zoom: f32,
    pan: Vec2,
    prevyseni: f32,
    barvy: Barvy,
    hrany: bool,
    body: bool,
    vrstevnice: bool,
    obrys: bool,
    spojnice: bool,
    /// Povrchy, které chce uživatel vidět (načítají se ve správci).
    pub povrchy: Vec<String>,
    /// Pro jaké povrchy jsou načtené sítě.
    nacteno: Vec<String>,
    /// Bod, kolem kterého se právě otáčí (místní souřadnice).
    pivot: Option<[f32; 3]>,
    /// Bod terénu pod kurzorem z minulého snímku (místní souřadnice).
    pod_kurzorem: Option<[f32; 3]>,
    /// Otisk povrchů ve výkrese – při změně se síť načte znovu.
    otisk: String,
    /// Požadavek na uložení obrázku a výřez okna, který se uloží.
    foto: bool,
    foto_vyrez: Option<egui::Rect>,
    pub(super) zprava: String,
    /// Úpravy povrchu a nálezy kontroly.
    pub(super) upravy: upravy3d::Upravy3D,
}

impl Default for Pohled3D {
    fn default() -> Self {
        Self {
            ploche: false,
            natoceni_3d: (-35f32.to_radians(), 40f32.to_radians()),
            prepnout: None,
            yaw: -35f32.to_radians(),
            pitch: 40f32.to_radians(),
            zoom: 1.0,
            pan: Vec2::ZERO,
            prevyseni: 2.0,
            barvy: Barvy::Vyska,
            hrany: true,
            body: false,
            vrstevnice: false,
            obrys: false,
            spojnice: false,
            povrchy: Vec::new(),
            nacteno: Vec::new(),
            pivot: None,
            pod_kurzorem: None,
            otisk: String::new(),
            foto: false,
            foto_vyrez: None,
            zprava: String::new(),
            upravy: Default::default(),
            ramec: None,
            let_k: None,
        }
    }
}

impl Pohled3D {
    pub(super) fn otevri(&mut self, povrchy: Vec<String>) {
        if povrchy != self.nacteno {
            self.povrchy = povrchy;
            self.ramec = None;
            self.nacti();
        }
    }

    fn nacti(&mut self) {
        self.nacteno = self.povrchy.clone();
        spravce::posli(Akce::Nacti3D(self.povrchy.clone()));
    }

    #[cfg(test)]
    pub(super) fn pod_kurzorem(&self) -> Option<[f32; 3]> {
        self.pod_kurzorem
    }

    #[cfg(test)]
    pub(super) fn posunuti(&self) -> Vec2 {
        self.pan
    }

    #[cfg(test)]
    pub(super) fn natoceni(&self) -> (f32, f32) {
        (self.yaw, self.pitch)
    }

    /// Záběr pro obrázky do README (úhly ve stupních).
    #[cfg(feature = "ukazka")]
    pub(super) fn zaber(&mut self, yaw: f32, pitch: f32, zoom: f32, pan: Vec2) {
        (self.yaw, self.pitch, self.zoom, self.pan) = (yaw.to_radians(), pitch.to_radians(), zoom, pan);
        (self.let_k, self.vrstevnice) = (None, true);
    }

    /// Přepne mezi 2D (půdorys) a 3D; místo na obrazovce zůstane.
    pub(super) fn prepni_2d(&mut self, ploche: bool) {
        if self.ploche == ploche {
            return;
        }
        self.ploche = ploche;
        self.let_k = None;
        if ploche {
            self.natoceni_3d = (self.yaw, self.pitch);
            self.prepnout = Some((0.0, 90f32.to_radians()));
            // v půdorysu výšky ukážou jen vrstevnice
            self.vrstevnice = true;
        } else {
            self.prepnout = Some(self.natoceni_3d);
        }
    }

    fn pohled_ze_strany(&mut self, yaw_stupne: f32) {
        self.ploche = false;
        self.prepnout = None;
        self.yaw = yaw_stupne.to_radians();
        self.pitch = 25f32.to_radians();
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
    }

    fn vychozi(&mut self) {
        self.ploche = false;
        self.prepnout = None;
        self.yaw = -35f32.to_radians();
        self.pitch = 40f32.to_radians();
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
    }
}

/// Barevná stupnice výšky (modrá – zelená – žlutá – hnědá).
fn barva_vysky(t: f32) -> [f32; 3] {
    let stupne: [(f32, [f32; 3]); 5] = [
        (0.0, [44.0, 110.0, 170.0]),
        (0.25, [70.0, 160.0, 120.0]),
        (0.5, [150.0, 185.0, 95.0]),
        (0.75, [200.0, 160.0, 90.0]),
        (1.0, [150.0, 100.0, 70.0]),
    ];
    let t = t.clamp(0.0, 1.0);
    for w in stupne.windows(2) {
        let (a, b) = (w[0], w[1]);
        if t <= b.0 {
            let f = (t - a.0) / (b.0 - a.0);
            return [0, 1, 2].map(|k| a.1[k] + (b.1[k] - a.1[k]) * f);
        }
    }
    stupne[4].1
}

/// Barva podle sklonu ve stupních (rovina zelená, strmé červené).
fn barva_sklonu(st: f32) -> [f32; 3] {
    let t = (st / 35.0).clamp(0.0, 1.0);
    if t < 0.5 {
        let f = t / 0.5;
        [90.0 + 140.0 * f, 170.0 + 30.0 * f, 90.0 - 20.0 * f]
    } else {
        let f = (t - 0.5) / 0.5;
        [230.0, 200.0 - 130.0 * f, 70.0 - 10.0 * f]
    }
}

fn barva(c: [f32; 3], svetlo: f32, alfa: u8) -> Color32 {
    let k = |v: f32| (v * svetlo).clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(k(c[0]), k(c[1]), k(c[2]), alfa)
}

/// Čára jako tenký čtyřúhelník v síti (kvůli pořadí kreslení).
fn cara_do_site(m: &mut Mesh, a: Pos2, b: Pos2, w: f32, c: Color32) {
    let d = b - a;
    let l = d.length();
    if l < 0.5 {
        return;
    }
    let n = Vec2::new(-d.y, d.x) / l * (w / 2.0);
    let i = m.vertices.len() as u32;
    for p in [a + n, a - n, b - n, b + n] {
        m.vertices.push(Vertex { pos: p, uv: egui::epaint::WHITE_UV, color: c });
    }
    m.indices.extend_from_slice(&[i, i + 1, i + 2, i, i + 2, i + 3]);
}

/// Uloží obrázek jako PNG do složky výkresu (jinak do Obrázků uživatele).
fn uloz_png(img: &egui::ColorImage, slozka: &str, jmeno: &str) -> Result<String, String> {
    let mut adresar = std::path::PathBuf::from(slozka);
    if slozka.is_empty() || !adresar.is_dir() {
        let domov = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).ok_or(tr("není kam uložit", "there is nowhere to save"))?;
        adresar = std::path::PathBuf::from(domov).join("Pictures");
        if !adresar.is_dir() {
            adresar = adresar.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        }
    }
    let cisty: String = jmeno.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { '_' }).collect();
    let mut cesta = adresar.join(format!("Teren 3D - {}.png", cisty.trim()));
    let mut n = 2;
    while cesta.exists() {
        cesta = adresar.join(format!("Teren 3D - {} ({n}).png", cisty.trim()));
        n += 1;
    }
    let soubor = std::fs::File::create(&cesta).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(soubor), img.size[0] as u32, img.size[1] as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    let data: Vec<u8> = img
        .pixels
        .iter()
        .flat_map(|c| {
            let [r, g, b, _] = c.to_array();
            [r, g, b, 255]
        })
        .collect();
    w.write_image_data(&data).map_err(|e| e.to_string())?;
    Ok(cesta.display().to_string())
}

impl Okno {
    pub(super) fn panel_3d(&mut self, ui: &mut egui::Ui, stav: &StavSpravce) {
        if self.pohled.povrchy.is_empty() {
            if let Some(p) = stav.povrchy.iter().find(|p| p.aktivni).or(stav.povrchy.first()) {
                self.pohled.otevri(vec![p.id.clone()]);
            }
        }
        // povrch se ve výkrese změnil (přepočet, úprava, styl) → načíst znovu
        let otisk: String = stav
            .povrchy
            .iter()
            .filter(|p| self.pohled.povrchy.contains(&p.id))
            .map(|p| {
                format!(
                    "{}:{}:{:.4}:{:.4}:{:.2}:{}:{}:{}:{};",
                    p.id,
                    p.stat.trojuhelniku,
                    p.stat.z_min,
                    p.stat.z_max,
                    p.stat.plocha_3d,
                    p.upravy.len(),
                    p.polozky.len(),
                    p.interval,
                    p.styl
                )
            })
            .collect();
        if otisk != self.pohled.otisk {
            if !self.pohled.otisk.is_empty() && !self.pohled.povrchy.is_empty() {
                self.pohled.nacti();
            }
            self.pohled.otisk = otisk;
        }
        // nově zapsaná plošina se zapne, jakmile je ve výkrese
        if let Some(p) = self.pohled.upravy.zapnout.as_ref().and_then(|j| stav.povrchy.iter().find(|p| p.jmeno == *j)) {
            self.pohled.upravy.zapnout = None;
            if !self.pohled.povrchy.contains(&p.id) {
                self.pohled.povrchy.push(p.id.clone());
                self.pohled.nacti();
            }
        }
        egui::Panel::left("p3d_nastaveni").default_size(220.0).resizable(false).show(ui, |ui| {
            self.nastaveni_3d(ui, stav);
        });
        self.pohled.upravy.ploche = self.pohled.ploche;
        if self.pohled.upravy.zap {
            if let Some(s) = stav.site3d.iter().find(|s| self.pohled.povrchy.contains(&s.id)) {
                egui::Panel::right("p3d_upravy").default_size(250.0).resizable(true).show(ui, |ui| {
                    // šířku určuje uživatel, ne obsah nástroje
                    ui.set_min_width(ui.available_width());
                    self.pohled.upravy.panel(ui, stav, s);
                });
            }
        }
        if self.pohled.upravy.zap && self.pohled.upravy.rez.is_some() {
            if let Some(s) = stav.site3d.iter().find(|s| self.pohled.povrchy.contains(&s.id)) {
                egui::Panel::bottom("p3d_rez").default_size(190.0).resizable(true).show(ui, |ui| {
                    self.pohled.upravy.panel_rezu(ui, stav, s);
                });
            }
        }
        egui::CentralPanel::default_margins().show(ui, |ui| {
            self.kresli_3d(ui, stav);
        });
    }

    fn nastaveni_3d(&mut self, ui: &mut egui::Ui, stav: &StavSpravce) {
        let p = &mut self.pohled;
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            for (ploche, text, napoveda) in [
                (true, "2D", tr("půdorys: tažením posouváte, úpravy fungují stejně jako ve 3D", "plan view: dragging pans, editing works the same as in 3D")),
                (false, "3D", tr("prostorový pohled: tažením otáčíte", "3D view: dragging orbits")),
            ] {
                if ui.add(egui::Button::selectable(p.ploche == ploche, text).min_size(Vec2::new(44.0, 0.0))).on_hover_text(napoveda).clicked() {
                    p.prepni_2d(ploche);
                }
            }
        });
        ui.add_space(6.0);
        if ui
            .add(egui::Button::selectable(p.upravy.zap, tr("✏ Upravit povrch", "✏ Edit surface")))
            .on_hover_text(tr("tažením bodu změnit výšku, kliknutím otočit hranu, opravit nálezy kontroly", "drag a point to change its elevation, click to swap an edge, fix check findings"))
            .clicked()
        {
            p.upravy.zap = !p.upravy.zap;
            p.upravy.nastav_nastroj(Default::default());
        }
        ui.add_space(6.0);
        ui.label(RichText::new(tr("POVRCHY", "SURFACES")).small().strong().color(SEDA));
        let mut zmena = false;
        for s in &stav.povrchy {
            let mut zap = p.povrchy.contains(&s.id);
            if ui.checkbox(&mut zap, &s.jmeno).changed() {
                if zap {
                    p.povrchy.push(s.id.clone());
                } else {
                    p.povrchy.retain(|x| x != &s.id);
                }
                zmena = true;
            }
        }
        if p.povrchy.len() > 1 {
            ui.label(RichText::new(tr("další povrchy poloprůhledně", "other surfaces semi-transparent")).small().color(SEDA));
        }
        if zmena {
            p.nacti();
        }
        if ui.small_button(tr("⟳ Načíst znovu", "⟳ Reload")).on_hover_text(tr("po změně povrchu ve výkrese", "after a surface change in the drawing")).clicked() {
            p.nacti();
        }
        ui.add_space(6.0);
        ui.label(RichText::new(tr("PŘEVÝŠENÍ", "VERTICAL EXAGGERATION")).small().strong().color(SEDA));
        ui.horizontal(|ui| {
            for k in [1.0, 2.0, 5.0, 10.0] {
                if ui.selectable_label((p.prevyseni - k).abs() < 1e-3, format!("×{k}")).clicked() {
                    p.prevyseni = k;
                }
            }
        });
        ui.add_space(6.0);
        ui.label(RichText::new(tr("BARVY", "COLOURS")).small().strong().color(SEDA));
        ui.radio_value(&mut p.barvy, Barvy::Vyska, tr("podle výšky", "by elevation"));
        ui.radio_value(&mut p.barvy, Barvy::Jednobarevne, tr("jednobarevně, stínovaně", "single colour, shaded"));
        ui.radio_value(&mut p.barvy, Barvy::Sklon, tr("podle sklonu", "by slope"));
        ui.add_space(6.0);
        ui.label(RichText::new(tr("ZOBRAZIT", "SHOW")).small().strong().color(SEDA));
        let mut barvy = nastaveni::akt().barvy_3d;
        let puvodni = barvy;
        for (i, zap, text) in [
            (4, &mut p.hrany, tr("hrany trojúhelníků", "triangle edges")),
            (3, &mut p.body, tr("body", "points")),
            (2, &mut p.vrstevnice, tr("vrstevnice", "contours")),
            (1, &mut p.obrys, tr("obrys", "outline")),
            (0, &mut p.spojnice, tr("spojnice (lomové hrany)", "breaklines")),
        ] {
            ui.horizontal(|ui| {
                ui.color_edit_button_srgb(&mut barvy[i]).on_hover_text(tr("barva", "colour"));
                ui.checkbox(zap, text);
            });
        }
        if barvy != puvodni {
            nastaveni::zmen(|n| n.barvy_3d = barvy);
        }
        if barvy != nastaveni::BARVY_3D && ui.small_button(tr("výchozí barvy", "default colours")).clicked() {
            nastaveni::zmen(|n| n.barvy_3d = nastaveni::BARVY_3D);
        }
        ui.add_space(10.0);
        ui.label(RichText::new(tr("POHLED", "VIEW")).small().strong().color(SEDA));
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Izometrie", "Isometric")).on_hover_text("Ctrl+7").clicked() {
                p.vychozi();
            }
            if ui.button(tr("Shora", "Top")).on_hover_text("Ctrl+1").clicked() {
                p.pitch = 90f32.to_radians();
                p.yaw = 0.0;
                p.zoom = 1.0;
                p.pan = Vec2::ZERO;
            }
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("od", "from")).color(SEDA));
            for (t, y, napoveda) in [(svet("J"), 0.0, tr("od jihu", "from the south")), (svet("S"), 180.0, tr("od severu", "from the north")), (svet("V"), -90.0, tr("od východu", "from the east")), (svet("Z"), 90.0, tr("od západu", "from the west"))] {
                if ui.button(t).on_hover_text(napoveda).clicked() {
                    p.pohled_ze_strany(y);
                }
            }
        });
        if ui.button(tr("Uložit obrázek…", "Save image…")).on_hover_text(tr("PNG do složky výkresu", "PNG to the drawing folder")).clicked() {
            p.foto = true;
        }
        if !p.zprava.is_empty() {
            ui.label(RichText::new(&p.zprava).small().color(ZELENA));
        }
        ui.add_space(10.0);
        ui.label(
            RichText::new(
                tr("Ovládání myší a klávesami:\n\
                 Prostřední tl. – otáčení kolem místa pod kurzorem\n\
                 Ctrl + prostřední / pravé – posun\n\
                 Shift + prostřední – zoom\n\
                 Kolečko – zoom ke kurzoru\n\
                 Levé tl. – také otáčení\n\
                 Dvojklik prostředním / F – celý povrch\n\
                 Dvojklik – vycentrovat místo\n\
                 Ctrl + dvojklik – ukázat ve výkrese\n\
                 Šipky – otáčení po 15°, Shift 90°\n\
                 Ctrl + šipky – posun, Z / Shift+Z – zoom", "Mouse and keyboard controls:\nMiddle button – orbit around the point under the cursor\nCtrl + middle / right – pan\nShift + middle – zoom\nWheel – zoom to cursor\nLeft button – also orbit\nMiddle double-click / F – whole surface\nDouble-click – centre the point\nCtrl + double-click – show in the drawing\nArrows – rotate by 15°, Shift 90°\nCtrl + arrows – pan, Z / Shift+Z – zoom"),
            )
            .small()
            .color(SEDA),
        );
    }

    pub(super) fn kresli_3d(&mut self, ui: &mut egui::Ui, stav: &StavSpravce) {
        let site: Vec<&Sit3D> = stav.site3d.iter().filter(|s| self.pohled.povrchy.contains(&s.id)).collect();
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::from_rgb(21, 22, 23));
        if site.is_empty() {
            let t = if stav.povrchy.is_empty() { tr("Ve výkrese není žádný povrch.", "There is no surface in the drawing.") } else { tr("Načítám povrch…", "Loading surface…") };
            painter.text(rect.center(), Align2::CENTER_CENTER, t, FontId::proportional(15.0), SEDA);
            return;
        }
        let p = &mut self.pohled;
        // uložení obrázku: požádat o snímek okna, pak z něj vyříznout pohled
        if p.foto {
            p.foto = false;
            p.foto_vyrez = Some(rect);
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
        if let Some(vyrez) = p.foto_vyrez {
            let snimek = ui.input(|i| {
                i.events.iter().find_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None })
            });
            if let Some(img) = snimek {
                p.foto_vyrez = None;
                let jmeno: Vec<&str> = site.iter().map(|s| s.jmeno.as_str()).collect();
                p.zprava = match uloz_png(&img.region(&vyrez, Some(ui.ctx().pixels_per_point())), &stav.slozka, &jmeno.join(" + ")) {
                    Ok(c) => trf!("Uloženo: {}", "Saved: {}", c),
                    Err(e) => trf!("Obrázek se nepodařilo uložit: {}", "The image could not be saved: {}", e),
                };
            }
        }
        let tahne = resp.dragged();

        // rozsah všech sítí
        let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        let (mut zmin, mut zmax) = (f64::MAX, f64::MIN);
        for s in &site {
            for v in &s.vrcholy {
                x0 = x0.min(v[0]);
                x1 = x1.max(v[0]);
                y0 = y0.min(v[1]);
                y1 = y1.max(v[1]);
            }
            zmin = zmin.min(s.z_min);
            zmax = zmax.max(s.z_max);
        }
        let (cx, cy, cz) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0, ((zmin + zmax) / 2.0) as f32);
        let rozmer = (x1 - x0).max(y1 - y0).max(1.0);
        let ex = p.prevyseni;
        let zaklad = rect.width().min(rect.height()) * 0.85 / rozmer;
        let promitni = |yaw: f32, pitch: f32, zoom: f32, pan: Vec2, v: [f32; 3]| -> Pos2 {
            let (sy, cyw) = yaw.sin_cos();
            let (sp, cp) = pitch.sin_cos();
            let (x, y, z) = (v[0] - cx, v[1] - cy, (v[2] - cz) * ex);
            let x1 = x * cyw - y * sy;
            let y1 = x * sy + y * cyw;
            rect.center() + pan + Vec2::new(x1, -(y1 * sp + z * cp)) * (zaklad * zoom)
        };
        let stred_modelu = [cx, cy, cz];
        let cas = ui.input(|i| i.time);
        // přidaný, vypnutý nebo upravený povrch změní střed a rozměr – terén
        // ale zůstane na obrazovce tam, kde byl
        let po = site[0].pocatek;
        let ted = ([cx as f64 + po.0, cy as f64 + po.1, cz as f64], rozmer);
        if let Some((c, r)) = p.ramec.replace(ted).filter(|m| *m != ted) {
            let puvodni = [(c[0] - po.0) as f32, (c[1] - po.1) as f32, c[2] as f32];
            p.zoom *= rozmer / r;
            let q = promitni(p.yaw, p.pitch, p.zoom, p.pan, puvodni);
            p.pan += rect.center() + p.pan - q;
        }

        // ── ovládání ──
        let (mods, klavesy) = ui.input(|i| {
            let k = |key: egui::Key| i.key_pressed(key);
            (
                i.modifiers,
                [
                    k(egui::Key::ArrowLeft),
                    k(egui::Key::ArrowRight),
                    k(egui::Key::ArrowUp),
                    k(egui::Key::ArrowDown),
                    k(egui::Key::F),
                    k(egui::Key::Z),
                    k(egui::Key::Num1),
                    k(egui::Key::Num7),
                ],
            )
        });
        let prostredni = resp.dragged_by(PointerButton::Middle);
        let cp0 = p.pitch.cos().max(0.2);
        // o kolik metrů zvedne tažení o jeden bod obrazovky (v půdorysu 1 cm)
        let na_bod = if p.ploche { 0.01 } else { 1.0 / (zaklad * p.zoom * ex * cp0) };
        let upravuji = p.upravy.zap && !stav.pracuji;
        let nastroj = if p.upravy.zap { p.upravy.nastroj } else { upravy3d::Nastroj::Vyber };
        let vyber = nastroj == upravy3d::Nastroj::Vyber;
        // plošina: tažení na prázdném místě = obdélník, na plošině = výška, jinak otáčení
        if nastroj == upravy3d::Nastroj::Plosina {
            let s = site[0];
            if upravuji && resp.drag_started_by(PointerButton::Primary) {
                let od = ui.input(|i| i.pointer.press_origin());
                p.upravy.tah_plosiny = match &p.upravy.plosina {
                    Some(n) if n.hotovo => {
                        let obrys: Vec<Pos2> = n.body.iter().map(|q| promitni(p.yaw, p.pitch, p.zoom, p.pan, [(q[0] - s.pocatek.0) as f32, (q[1] - s.pocatek.1) as f32, n.z as f32])).collect();
                        od.filter(|m| v_mnohouhelniku(&obrys, *m)).map(|_| upravy3d::TahPlosiny::Vyska)
                    }
                    Some(n) if !n.body.is_empty() => None,
                    _ => p.pod_kurzorem.map(|q| upravy3d::TahPlosiny::Obdelnik([q[0] as f64 + s.pocatek.0, q[1] as f64 + s.pocatek.1])),
                };
            }
            if let Some(t) = p.upravy.tah_plosiny {
                if resp.dragged_by(PointerButton::Primary) {
                    if t == upravy3d::TahPlosiny::Vyska {
                        let dz = resp.drag_delta().y * na_bod;
                        p.upravy.navrh().z -= dz as f64;
                    }
                } else {
                    p.upravy.tah_plosiny = None;
                    if let (upravy3d::TahPlosiny::Obdelnik(_), Some(n)) = (t, &mut p.upravy.plosina) {
                        if resp.drag_stopped_by(PointerButton::Primary) && teren::plosina::plocha(&n.body) > 1.0 {
                            n.uzavri(s);
                        } else {
                            n.body.clear();
                        }
                    }
                }
            }
        }
        let kresli = matches!(nastroj, upravy3d::Nastroj::Hrana | upravy3d::Nastroj::Rez) || p.upravy.tah_plosiny.is_some();
        let kreslim = kresli && upravuji && resp.dragged_by(PointerButton::Primary);
        if kresli && !resp.dragged_by(PointerButton::Primary) && !resp.drag_stopped_by(PointerButton::Primary) {
            p.upravy.kresleni = None;
            p.upravy.novy_rez = None;
        }
        if upravuji && vyber && resp.drag_started_by(PointerButton::Primary) {
            // táhnout jde jen předem vybraný bod, jinak levé tlačítko otáčí jako vždy
            if let Some(upravy3d::Cil::Vrchol(i)) = p.upravy.cil.filter(|c| p.upravy.vybrany_index(site[0]).map(upravy3d::Cil::Vrchol) == Some(*c)) {
                let z = site[0].vrcholy[i][2];
                p.upravy.tah = Some(upravy3d::Tah { vrchol: i, z0: z, z, v_rezu: false });
            }
        }
        if let Some(mut t) = p.upravy.tah.filter(|t| !t.v_rezu) {
            if resp.dragged_by(PointerButton::Primary) && t.vrchol < site[0].vrcholy.len() {
                t.z -= resp.drag_delta().y * na_bod;
                p.upravy.tah = Some(t);
            } else {
                p.upravy.tah = None;
                if resp.drag_stopped_by(PointerButton::Primary) && t.vrchol < site[0].vrcholy.len() {
                    p.upravy.vybrany = Some({
                        let g = site[0].povrch.globalni(t.vrchol);
                        [g.0, g.1]
                    });
                    // tažením po centimetrech, přesně se výška píše číslem
                    p.upravy.nastav_vysku(stav, site[0], t.vrchol, (t.z as f64 * 100.0).round() / 100.0);
                }
            }
        }
        let pohyb = (prostredni && !mods.ctrl && !mods.shift) || (resp.dragged_by(PointerButton::Primary) && p.upravy.tah.is_none() && !kresli);
        let rotace = pohyb && !p.ploche;
        let posun = resp.dragged_by(PointerButton::Secondary) || (prostredni && mods.ctrl) || (pohyb && p.ploche);
        let zoom_tazenim = prostredni && mods.shift && !mods.ctrl;
        if resp.drag_started() {
            p.pivot = Some(p.pod_kurzorem.unwrap_or(stred_modelu));
        }
        if !resp.dragged() {
            p.pivot = None;
        }
        let otoc = |p: &mut Pohled3D, dyaw: f32, dpitch: f32, pivot: [f32; 3]| {
            let pred = promitni(p.yaw, p.pitch, p.zoom, p.pan, pivot);
            p.yaw += dyaw;
            p.pitch = (p.pitch + dpitch).clamp(3f32.to_radians(), 90f32.to_radians());
            let po = promitni(p.yaw, p.pitch, p.zoom, p.pan, pivot);
            p.pan += pred - po;
        };
        if let Some((yaw, pitch)) = p.prepnout.take() {
            let (dy, dp) = (yaw - p.yaw, pitch - p.pitch);
            otoc(p, dy, dp, stred_modelu);
        }
        let citlivost = std::f32::consts::PI / rect.width().min(rect.height()).max(200.0) * 1.3;
        if rotace {
            let d = resp.drag_delta();
            let pivot = p.pivot.unwrap_or(stred_modelu);
            otoc(p, d.x * citlivost, d.y * citlivost, pivot);
        }
        if posun {
            p.pan += resp.drag_delta();
        }
        let zoom_k = |p: &mut Pohled3D, f: f32, k: Option<Pos2>| {
            let f2 = (p.zoom * f).clamp(0.05, 300.0) / p.zoom;
            match k {
                // zoom ke kurzoru
                Some(m) => {
                    let c = rect.center() + p.pan;
                    p.pan += (m - c) * (1.0 - f2);
                }
                // oddalování ke středu okna
                None => p.pan *= f2,
            }
            p.zoom *= f2;
        };
        if zoom_tazenim {
            zoom_k(p, (-resp.drag_delta().y * 0.01).exp(), None);
        }
        if resp.hovered() {
            let s = ui.input(|i| i.smooth_scroll_delta.y);
            if s > 0.0 {
                zoom_k(p, (s * 0.0015).exp(), resp.hover_pos());
            } else if s < 0.0 {
                zoom_k(p, (s * 0.0015).exp(), None);
            }
            let krok = if mods.shift { 90f32 } else { 15f32 }.to_radians();
            let [vlevo, vpravo, nahoru, dolu, f, z, n1, n7] = klavesy;
            if mods.ctrl || (p.ploche && !z) {
                let d = 40.0;
                if vlevo { p.pan.x -= d }
                if vpravo { p.pan.x += d }
                if nahoru { p.pan.y -= d }
                if dolu { p.pan.y += d }
                if n1 {
                    p.pitch = 90f32.to_radians();
                    p.yaw = 0.0;
                    p.zoom = 1.0;
                    p.pan = Vec2::ZERO;
                }
                if n7 {
                    p.vychozi();
                }
            } else {
                if vlevo { otoc(p, -krok, 0.0, stred_modelu) }
                if vpravo { otoc(p, krok, 0.0, stred_modelu) }
                if nahoru { otoc(p, 0.0, -krok, stred_modelu) }
                if dolu { otoc(p, 0.0, krok, stred_modelu) }
                if z {
                    zoom_k(p, if mods.shift { 1.25 } else { 0.8 }, None);
                }
            }
            if f {
                p.zoom = 1.0;
                p.pan = Vec2::ZERO;
            }
        }
        if resp.double_clicked_by(PointerButton::Middle) {
            p.zoom = 1.0;
            p.pan = Vec2::ZERO;
        }

        if let Some(q) = p.upravy.ukazat.take() {
            p.let_k = Some(Let {
                cil: [q[0] as f64 + po.0, q[1] as f64 + po.1, q[2] as f64],
                od: cas,
                m0: p.zoom / rozmer,
                m1: p.zoom.max(rozmer / 60.0).clamp(1.0, 60.0) / rozmer,
                posun: promitni(p.yaw, p.pitch, p.zoom, p.pan, q) - rect.center(),
            });
        }
        // ruční pohyb pohledu let přeruší
        if resp.dragged() || (resp.hovered() && ui.input(|i| i.smooth_scroll_delta.y != 0.0)) {
            p.let_k = None;
        }
        if let Some(l) = &p.let_k {
            let t = ((cas - l.od) / DELKA_LETU).clamp(0.0, 1.0) as f32;
            let e = t * t * (3.0 - 2.0 * t);
            let q = [(l.cil[0] - po.0) as f32, (l.cil[1] - po.1) as f32, l.cil[2] as f32];
            p.zoom = rozmer * l.m0 * (l.m1 / l.m0).powf(e);
            p.pan = l.posun * (1.0 - e) + (rect.center() - promitni(p.yaw, p.pitch, p.zoom, Vec2::ZERO, q));
            if t >= 1.0 {
                p.let_k = None;
            }
            ui.ctx().request_repaint();
        }
        // průvodce opravami: terén po opravě (barvy a měřítko zůstávají)
        let mut site = site;
        let opraveny = p.upravy.pruvodce.as_mut().and_then(|g| if g.je_po(cas) { g.sit() } else { None }).filter(|o| o.id == site[0].id);
        if let Some(o) = &opraveny {
            site[0] = o;
        }
        let site = site;
        let (sy, cyw) = p.yaw.sin_cos();
        let (sp, cp) = p.pitch.sin_cos();
        let stred = rect.center() + p.pan;
        let meritko = zaklad * p.zoom;
        // projekce: (obrazovka, hloubka – větší = dál)
        let proj = |v: [f32; 3]| -> (Pos2, f32) {
            let (x, y, z) = (v[0] - cx, v[1] - cy, (v[2] - cz) * ex);
            let x1 = x * cyw - y * sy;
            let y1 = x * sy + y * cyw;
            let sx = x1;
            let syy = -(y1 * sp + z * cp);
            let hloubka = y1 * cp - z * sp;
            (stred + Vec2::new(sx, syy) * meritko, hloubka)
        };
        let svetlo = {
            let l = [-0.45f32, 0.55, 0.7];
            let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
            l.map(|x| x / n)
        };
        let rozsah_z = (zmax - zmin).max(0.01) as f32;
        let hrany = p.hrany && !(tahne && !kreslim && site.iter().map(|s| s.troj.len()).sum::<usize>() > 30_000);

        let barvy3d = nastaveni::akt().barvy_3d;
        let mut najeto: Option<[f64; 3]> = None;
        let mut mistni: Option<[f32; 3]> = None;
        let mys = resp.hover_pos();
        for (poradi, s) in site.iter().enumerate() {
            let alfa = if poradi == 0 { 255 } else { 150 };
            // tažený bod (a bod, jehož výška se právě zapisuje) se kreslí v nové výšce
            let mut vrcholy = std::borrow::Cow::Borrowed(&s.vrcholy);
            let posun_vrcholu = if poradi == 0 { p.upravy.posun(s) } else { None };
            if let Some((i, z)) = posun_vrcholu {
                if let Some(v) = vrcholy.to_mut().get_mut(i) {
                    v[2] = z;
                }
            }
            let pv: Vec<(Pos2, f32)> = vrcholy.iter().map(|v| proj(*v)).collect();
            let mut tri: Vec<(f32, usize)> =
                s.troj.iter().enumerate().map(|(i, t)| ((pv[t[0] as usize].1 + pv[t[1] as usize].1 + pv[t[2] as usize].1) / 3.0, i)).collect();
            tri.sort_by(|a, b| b.0.total_cmp(&a.0));
            let mut m = Mesh::default();
            let [hr, hg, hb] = barvy3d[4];
            let hrana_barva = Color32::from_rgba_unmultiplied(hr, hg, hb, 110);
            for &(_, i) in &tri {
                let t = s.troj[i];
                let [a, b, c] = t.map(|k| vrcholy[k as usize]);
                // normála (s převýšením pro stínování, bez něj pro sklon)
                let u = [b[0] - a[0], b[1] - a[1], (b[2] - a[2]) * ex];
                let w = [c[0] - a[0], c[1] - a[1], (c[2] - a[2]) * ex];
                let mut n = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
                let nl = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-9);
                n = n.map(|x| x / nl);
                if n[2] < 0.0 {
                    n = n.map(|x| -x);
                }
                let osv = 0.5 + 0.6 * (n[0] * svetlo[0] + n[1] * svetlo[1] + n[2] * svetlo[2]).max(0.0);
                let zc = (a[2] + b[2] + c[2]) / 3.0;
                let zakl = match p.barvy {
                    Barvy::Vyska => barva_vysky((zc - zmin as f32) / rozsah_z),
                    Barvy::Jednobarevne => [175.0, 180.0, 165.0],
                    Barvy::Sklon => {
                        let u0 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                        let w0 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
                        let n0 = [u0[1] * w0[2] - u0[2] * w0[1], u0[2] * w0[0] - u0[0] * w0[2], u0[0] * w0[1] - u0[1] * w0[0]];
                        let l0 = (n0[0] * n0[0] + n0[1] * n0[1] + n0[2] * n0[2]).sqrt().max(1e-9);
                        barva_sklonu((n0[2].abs() / l0).acos().to_degrees())
                    }
                };
                let col = barva(zakl, osv, alfa);
                let pa = pv[t[0] as usize].0;
                let pb = pv[t[1] as usize].0;
                let pc = pv[t[2] as usize].0;
                let base = m.vertices.len() as u32;
                for q in [pa, pb, pc] {
                    m.vertices.push(Vertex { pos: q, uv: egui::epaint::WHITE_UV, color: col });
                }
                m.indices.extend_from_slice(&[base, base + 1, base + 2]);
                if hrany && poradi == 0 {
                    cara_do_site(&mut m, pa, pb, 0.7, hrana_barva);
                    cara_do_site(&mut m, pb, pc, 0.7, hrana_barva);
                    cara_do_site(&mut m, pc, pa, 0.7, hrana_barva);
                }
            }
            painter.add(egui::Shape::mesh(m));
            // výška pod kurzorem (nejbližší trojúhelník první povrchu)
            if poradi == 0 && (!tahne || kreslim) {
                if let Some(mp) = mys {
                    for &(_, i) in tri.iter().rev() {
                        let t = s.troj[i];
                        let (a, b, c) = (pv[t[0] as usize].0, pv[t[1] as usize].0, pv[t[2] as usize].0);
                        let d = (b.y - c.y) * (a.x - c.x) + (c.x - b.x) * (a.y - c.y);
                        if d.abs() < 1e-6 {
                            continue;
                        }
                        let l1 = ((b.y - c.y) * (mp.x - c.x) + (c.x - b.x) * (mp.y - c.y)) / d;
                        let l2 = ((c.y - a.y) * (mp.x - c.x) + (a.x - c.x) * (mp.y - c.y)) / d;
                        let l3 = 1.0 - l1 - l2;
                        if l1 >= 0.0 && l2 >= 0.0 && l3 >= 0.0 {
                            let [va, vb, vc] = t.map(|k| vrcholy[k as usize]);
                            let q = |k: usize| (va[k] * l1 + vb[k] * l2 + vc[k] * l3) as f64;
                            najeto = Some([q(0) + s.pocatek.0, q(1) + s.pocatek.1, q(2)]);
                            mistni = Some([q(0) as f32, q(1) as f32, q(2) as f32]);
                            break;
                        }
                    }
                }
            }
            if poradi == 0 {
                if p.vrstevnice || p.upravy.pruvodce.is_some() {
                    for (hlavni, b) in &s.vrstevnice {
                        let body: Vec<Pos2> = b.iter().map(|v| proj(*v).0).collect();
                        let [r, g, b2] = barvy3d[2];
                        let c = if *hlavni { Color32::from_rgb(r, g, b2) } else { Color32::from_rgba_unmultiplied(r, g, b2, 150) };
                        painter.add(egui::Shape::line(body, Stroke::new(if *hlavni { 1.4 } else { 0.8 }, c)));
                    }
                }
                let rgb = |i: usize| Color32::from_rgb(barvy3d[i][0], barvy3d[i][1], barvy3d[i][2]);
                if p.obrys {
                    for b in &s.obrys {
                        let body: Vec<Pos2> = b.iter().map(|v| proj(*v).0).collect();
                        painter.add(egui::Shape::line(body, Stroke::new(1.8, rgb(1))));
                    }
                }
                if p.spojnice {
                    for b in &s.spojnice {
                        let body: Vec<Pos2> = b.iter().map(|v| proj(*v).0).collect();
                        painter.add(egui::Shape::line(body, Stroke::new(1.6, rgb(0))));
                    }
                }
                if p.body {
                    for &i in &s.body {
                        painter.circle_filled(pv[i as usize].0, 2.0, rgb(3));
                    }
                }
                if p.upravy.zap {
                    const NOVA: Color32 = Color32::from_rgb(93, 202, 165);
                    if let Some(g) = &p.upravy.pruvodce {
                        kresli_nalez(&painter, g, opraveny.is_some(), s, &proj, rect);
                    }
                    for n in p.upravy.nalezy(s).into_iter().take(if p.upravy.pruvodce.is_some() { 0 } else { 300 }) {
                        painter.circle_stroke(proj(upravy3d::mistni(s, n)).0, 11.0, Stroke::new(2.0, ORANZOVA));
                    }
                    // zaměřené body, které úpravy změnily; u odebraných křížek
                    for b in &s.zmenene {
                        let zam = proj(upravy3d::mistni_xyz(s, b.zamereno)).0;
                        match b.vrchol.filter(|i| *i < pv.len()) {
                            Some(i) => {
                                painter.line_segment([zam, pv[i].0], Stroke::new(1.5, upravy3d::BARVA_ZMENY));
                                painter.circle_filled(pv[i].0, 5.0, upravy3d::BARVA_ZMENY);
                                painter.circle_stroke(zam, 3.0, Stroke::new(1.5, upravy3d::BARVA_ZMENY));
                                if mys.is_some_and(|m| m.distance(pv[i].0) < 9.0) && p.upravy.tah.is_none() {
                                    painter.text(pv[i].0 + Vec2::new(0.0, -14.0), Align2::CENTER_BOTTOM, trf!("zaměřeno {} m", "surveyed {} m", super::cz(b.zamereno[2], 2)), FontId::proportional(13.0), Color32::WHITE);
                                }
                            }
                            None => {
                                for d in [Vec2::new(5.0, 5.0), Vec2::new(5.0, -5.0)] {
                                    painter.line_segment([zam - d, zam + d], Stroke::new(2.0, upravy3d::BARVA_ZMENY));
                                }
                            }
                        }
                    }
                    if let Some(i) = p.upravy.vybrany_index(s) {
                        painter.circle_filled(pv[i].0, 4.5, MODRA);
                    }
                    if !ui.input(|i| i.pointer.any_down()) {
                        p.upravy.cil = mys.filter(|_| upravuji).and_then(|m| upravy3d::najdi_cil(&pv, &s.troj, m)).filter(|c| vyber || (kresli && matches!(c, upravy3d::Cil::Vrchol(_))));
                    }
                    let na_povrchu = |q: [f64; 3]| proj([(q[0] - s.pocatek.0) as f32, (q[1] - s.pocatek.1) as f32, q[2] as f32]).0;
                    // kreslení hrany a řezu tahem
                    if nastroj == upravy3d::Nastroj::Plosina {
                        kresli_plosinu(ui, &painter, p, s, &resp, najeto.filter(|_| upravuji), &proj);
                    }
                    if matches!(nastroj, upravy3d::Nastroj::Hrana | upravy3d::Nastroj::Rez) && upravuji {
                        let od = ui.input(|i| i.pointer.press_origin());
                        let m = resp.interact_pointer_pos();
                        match nastroj {
                            upravy3d::Nastroj::Hrana => {
                                if let (true, Some(od), Some(m)) = (kreslim, od.or(m), m) {
                                    p.upravy.kresli_hranu(s, &pv, od, m);
                                }
                                if resp.drag_stopped_by(PointerButton::Primary) {
                                    p.upravy.dokonci_hranu(stav, s);
                                }
                            }
                            _ => {
                                // konce řezu se chytají bodů
                                let vrchol = |m: Option<Pos2>| match m.and_then(|m| upravy3d::najdi_cil(&pv, &s.troj, m)) {
                                    Some(upravy3d::Cil::Vrchol(i)) => Some(s.povrch.globalni(i)).map(|g| [g.0, g.1]),
                                    _ => None,
                                };
                                if kreslim {
                                    let zacatek = p.upravy.novy_rez.map(|r| r.0).or_else(|| vrchol(od)).or(p.pod_kurzorem.map(|q| [q[0] as f64 + s.pocatek.0, q[1] as f64 + s.pocatek.1]));
                                    let konec = vrchol(m).or(najeto.map(|q| [q[0], q[1]])).or(p.upravy.novy_rez.map(|r| r.1));
                                    if let (Some(a), Some(b)) = (zacatek, konec) {
                                        p.upravy.novy_rez = Some((a, b));
                                    }
                                }
                                if resp.drag_stopped_by(PointerButton::Primary) {
                                    p.upravy.dokonci_rez();
                                }
                            }
                        }
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                    }
                    if let Some((a, b)) = p.upravy.novy_rez.or(p.upravy.rez.as_ref().map(|r| (r.a, r.b))) {
                        let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-9);
                        for u in s.povrch.rez(a, b) {
                            let q = u.map(|[t, z]| na_povrchu([a[0] + (b[0] - a[0]) * t / l, a[1] + (b[1] - a[1]) * t / l, z]));
                            painter.line_segment(q, Stroke::new(2.5, Color32::from_rgb(255, 210, 80)));
                        }
                    }
                    if let Some(q) = p.upravy.kurzor_rezu {
                        painter.circle_filled(na_povrchu(q), 5.0, Color32::from_rgb(255, 210, 80));
                    }
                    if let Some(i) = p.upravy.najety.filter(|i| *i < pv.len()) {
                        painter.circle_stroke(pv[i].0, 9.0, Stroke::new(2.5, MODRA));
                    }
                    let nahled = |t: [[f32; 3]; 3]| {
                        for u in upravy3d::vrstevnice_v(t, s.interval as f32) {
                            painter.line_segment(u.map(|v| proj(v).0), Stroke::new(1.6, NOVA));
                        }
                    };
                    if let Some(k) = &p.upravy.kresleni {
                        for (n, _) in k.povrch.trojuhelniky.iter().zip(&s.povrch.trojuhelniky).filter(|(n, d)| n != d) {
                            for (u, v) in [(n[0], n[1]), (n[1], n[2]), (n[2], n[0])] {
                                painter.line_segment([pv[u].0, pv[v].0], Stroke::new(1.0, Color32::from_rgba_unmultiplied(93, 202, 165, 140)));
                            }
                            nahled(n.map(|k| vrcholy[k]));
                        }
                        for (i, w) in k.retez.windows(2).enumerate() {
                            let c = if k.chybne.iter().any(|c| c.0 == i) { CERVENA } else { Color32::from_rgb(255, 210, 80) };
                            painter.line_segment([pv[w[0]].0, pv[w[1]].0], Stroke::new(4.0, c));
                        }
                        for &i in &k.retez {
                            painter.circle_filled(pv[i].0, 4.5, Color32::from_rgb(255, 210, 80));
                        }
                    }
                    if let Some((i, _)) = posun_vrcholu {
                        for t in s.troj.iter().filter(|t| t.contains(&(i as u32))) {
                            nahled(t.map(|k| vrcholy[k as usize]));
                        }
                    }
                    match p.upravy.cil {
                        Some(upravy3d::Cil::Vrchol(i)) if i < pv.len() && (upravuji || p.upravy.tah.is_some()) => {
                            painter.circle_stroke(pv[i].0, 8.0, Stroke::new(2.5, MODRA));
                            let vybrany = p.upravy.tah.is_some() || p.upravy.vybrany_index(s) == Some(i);
                            ui.ctx().set_cursor_icon(if kresli { egui::CursorIcon::Crosshair } else if vybrany { egui::CursorIcon::ResizeVertical } else { egui::CursorIcon::PointingHand });
                        }
                        Some(upravy3d::Cil::Hrana(a, b)) if a.max(b) < pv.len() && upravuji && !tahne => {
                            let nove = upravy3d::po_otoceni(s, a, b);
                            painter.line_segment([pv[a].0, pv[b].0], Stroke::new(3.0, if nove.is_ok() { MODRA } else { CERVENA }));
                            if let Ok(nove) = nove {
                                let konce: Vec<Pos2> = nove.iter().flatten().filter(|&&k| k != a && k != b).map(|&k| pv[k].0).collect();
                                if let (Some(q1), Some(q2)) = (konce.first(), konce.iter().find(|q| **q != konce[0])) {
                                    painter.add(egui::Shape::dashed_line(&[*q1, *q2], Stroke::new(3.0, NOVA), 7.0, 4.0));
                                }
                                for t in nove {
                                    nahled(t.map(|k| vrcholy[k]));
                                }
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                        }
                        _ => {}
                    }
                    if let Some(t) = p.upravy.tah.filter(|t| t.vrchol < pv.len() && !t.v_rezu) {
                        let q = pv[t.vrchol].0;
                        painter.line_segment([proj(s.vrcholy[t.vrchol]).0, q], Stroke::new(1.5, MODRA));
                        let d = (t.z - t.z0) as f64;
                        let text = format!("Z {} m ({}{})", super::cz(t.z as f64, 2), if d < 0.0 { "" } else { "+" }, super::cz(d, 2));
                        let g = painter.layout_no_wrap(text, FontId::proportional(13.0), Color32::WHITE);
                        let r = egui::Rect::from_min_size(q + Vec2::new(14.0, -26.0), g.size() + Vec2::splat(8.0));
                        painter.rect_filled(r, 4.0, Color32::from_rgba_unmultiplied(20, 20, 20, 225));
                        painter.galley(r.min + Vec2::splat(4.0), g, Color32::WHITE);
                    }
                    let u_kompasu = mys.is_some_and(|m| m.distance(rect.left_bottom() + Vec2::new(44.0, -44.0)) < 42.0);
                    if upravuji && vyber && resp.clicked() && !u_kompasu {
                        p.upravy.klik(stav, s);
                    }
                }
            }
        }

        // kurzor a údaje
        if let (Some(m), Some([x, y, z])) = (mys, najeto) {
            painter.circle_stroke(m, 6.0, Stroke::new(1.5, Color32::WHITE));
            let t = format!("Z {z:.2} m\nY {:.2}\nX {:.2}", -x, -y);
            let g = painter.layout_no_wrap(t, FontId::monospace(12.0), Color32::WHITE);
            let r = egui::Rect::from_min_size(m + Vec2::new(14.0, 10.0), g.size() + Vec2::splat(10.0));
            painter.rect_filled(r, 4.0, Color32::from_rgba_unmultiplied(20, 20, 20, 225));
            painter.galley(r.min + Vec2::splat(5.0), g, Color32::WHITE);
            if resp.double_clicked() && (!p.upravy.zap || mods.ctrl) {
                if mods.ctrl {
                    spravce::posli(Akce::Ukazat([x, y], 15.0, Vec::new()));
                } else {
                    // vycentrovat místo
                    p.pan += rect.center() - m;
                }
            }
        }
        if !tahne {
            p.pod_kurzorem = mistni;
        }
        // bod otáčení
        if let (Some(pv), true) = (p.pivot, tahne && !posun && p.upravy.tah.is_none() && !kreslim) {
            let q = proj(pv).0;
            painter.circle_stroke(q, 5.0, Stroke::new(1.5, Color32::from_rgb(255, 210, 80)));
            painter.line_segment([q - Vec2::new(9.0, 0.0), q + Vec2::new(9.0, 0.0)], Stroke::new(1.2, Color32::from_rgb(255, 210, 80)));
            painter.line_segment([q - Vec2::new(0.0, 9.0), q + Vec2::new(0.0, 9.0)], Stroke::new(1.2, Color32::from_rgb(255, 210, 80)));
        }

        // legenda
        if p.barvy != Barvy::Jednobarevne {
            let l = egui::Rect::from_min_size(rect.right_top() + Vec2::new(-120.0, 14.0), Vec2::new(106.0, 190.0));
            painter.rect_filled(l, 6.0, Color32::from_rgba_unmultiplied(27, 27, 27, 230));
            let (nadpis, popisy): (&str, Vec<String>) = match p.barvy {
                Barvy::Sklon => (tr("Sklon [°]", "Slope [°]"), ["35+", "26", "17", "9", "0"].map(String::from).to_vec()),
                _ => (tr("Výška [m n. m.]", "Elevation [m a.s.l.]"), (0..5).rev().map(|k| format!("{:.2}", zmin + (zmax - zmin) * k as f64 / 4.0)).collect()),
            };
            painter.text(l.min + Vec2::new(8.0, 8.0), Align2::LEFT_TOP, nadpis, FontId::proportional(11.0), SEDA);
            let pruh = egui::Rect::from_min_size(l.min + Vec2::new(10.0, 28.0), Vec2::new(14.0, 150.0));
            let n = 30;
            for k in 0..n {
                let t = 1.0 - k as f32 / (n - 1) as f32;
                let c = match p.barvy {
                    Barvy::Sklon => barva_sklonu(t * 35.0),
                    _ => barva_vysky(t),
                };
                let r = egui::Rect::from_min_size(pruh.min + Vec2::new(0.0, k as f32 * 5.0), Vec2::new(14.0, 5.0));
                painter.rect_filled(r, 0.0, barva(c, 1.0, 255));
            }
            for (k, t) in popisy.iter().enumerate() {
                painter.text(
                    pruh.right_top() + Vec2::new(8.0, k as f32 * 37.5),
                    Align2::LEFT_CENTER,
                    t,
                    FontId::monospace(11.0),
                    Color32::from_rgb(210, 210, 210),
                );
            }
        }

        // orientace (osy Y, X = sever, výška)
        let o = rect.left_bottom() + Vec2::new(44.0, -44.0);
        painter.circle_filled(o, 30.0, Color32::from_rgba_unmultiplied(30, 30, 30, 220));
        let osa = |v: [f32; 3]| {
            let (x, y, z) = (v[0], v[1], v[2]);
            let x1 = x * cyw - y * sy;
            let y1 = x * sy + y * cyw;
            Vec2::new(x1, -(y1 * sp + z * cp)) * 24.0
        };
        painter.line_segment([o, o + osa([0.0, 1.0, 0.0])], Stroke::new(2.0, Color32::from_rgb(229, 83, 75)));
        painter.line_segment([o, o + osa([1.0, 0.0, 0.0])], Stroke::new(2.0, Color32::from_rgb(111, 211, 155)));
        painter.line_segment([o, o + osa([0.0, 0.0, 1.0])], Stroke::new(2.0, Color32::from_rgb(95, 176, 255)));
        // klikací světové strany: klik = pohled z té strany
        let mys_klik = if resp.clicked() { resp.interact_pointer_pos() } else { None };
        for (t, smer, yaw) in [(svet("S"), [0.0, 1.0], 180.0), (svet("J"), [0.0, -1.0], 0.0), (svet("V"), [1.0, 0.0], -90.0), (svet("Z"), [-1.0, 0.0], 90.0)] {
            let q = o + osa([smer[0] * 1.3, smer[1] * 1.3, 0.0]);
            let blizko = mys.is_some_and(|m| m.distance(q) < 9.0);
            painter.text(q, Align2::CENTER_CENTER, t, FontId::proportional(if blizko { 13.0 } else { 11.0 }), if blizko { Color32::from_rgb(255, 210, 80) } else { Color32::WHITE });
            if mys_klik.is_some_and(|m| m.distance(q) < 9.0) {
                p.pohled_ze_strany(yaw);
            }
        }

        // stavový řádek
        let n_troj: usize = site.iter().map(|s| s.troj.len()).sum();
        let n_bodu: usize = site.first().map_or(0, |s| s.body.len());
        let jmena: Vec<&str> = site.iter().map(|s| s.jmeno.as_str()).collect();
        let info = trf!("{} · {} trojúhelníků · {} bodů · převýšení ×{} · {:.2} – {:.2} m n. m.", "{} · {} triangles · {} points · exaggeration ×{} · {:.2} – {:.2} m a.s.l.", jmena.join(" + "), n_troj, n_bodu, p.prevyseni, zmin, zmax);
        painter.text(rect.left_bottom() + Vec2::new(90.0, -10.0), Align2::LEFT_BOTTOM, info, FontId::proportional(12.0), SEDA);
    }
}

/// Nález průvodce: změněné trojúhelníky, místo a nápis, který stav je vidět.
fn kresli_nalez(painter: &egui::Painter, g: &upravy3d::Pruvodce, po: bool, s: &Sit3D, proj: &dyn Fn([f32; 3]) -> (Pos2, f32), rect: egui::Rect) {
    let Some(n) = &g.nalez else { return };
    let barva = if po { Color32::from_rgb(93, 202, 165) } else { ORANZOVA };
    for t in g.zmena(po).iter().take(3000) {
        let q = t.map(|v| proj(v).0);
        painter.add(egui::Shape::closed_line(q.to_vec(), Stroke::new(2.0, barva)));
    }
    let mut q = upravy3d::mistni(s, n);
    if let Some(z) = s.povrch.vyska(n.poloha[0], n.poloha[1]) {
        q[2] = z as f32;
    }
    painter.circle_stroke(proj(q).0, 14.0, Stroke::new(2.0, barva));
    let text = if po { tr("PO OPRAVĚ", "AFTER") } else { tr("PŘED OPRAVOU", "BEFORE") };
    let galej = painter.layout_no_wrap(text.into(), FontId::proportional(15.0), Color32::from_rgb(20, 20, 20));
    let r = egui::Rect::from_min_size(rect.left_top() + Vec2::splat(12.0), galej.size() + Vec2::new(18.0, 10.0));
    painter.rect_filled(r, 5.0, barva);
    painter.galley(r.min + Vec2::new(9.0, 5.0), galej, Color32::from_rgb(20, 20, 20));
}

fn v_mnohouhelniku(p: &[Pos2], m: Pos2) -> bool {
    let b: Vec<[f64; 2]> = p.iter().map(|q| [q.x as f64, q.y as f64]).collect();
    teren::plosina::uvnitr(&b, [m.x as f64, m.y as f64])
}

/// Obrys, plošina se svahy a jejich zadávání myší.
fn kresli_plosinu(ui: &egui::Ui, painter: &egui::Painter, p: &mut Pohled3D, s: &Sit3D, resp: &egui::Response, najeto: Option<[f64; 3]>, proj: &dyn Fn([f32; 3]) -> (Pos2, f32)) {
    const ZLUTA: Color32 = Color32::from_rgb(255, 210, 80);
    let na = |q: [f64; 3]| proj([(q[0] - s.pocatek.0) as f32, (q[1] - s.pocatek.1) as f32, q[2] as f32]).0;
    let na_terenu = |q: [f64; 2]| na([q[0], q[1], s.povrch.vyska(q[0], q[1]).unwrap_or(s.z_min)]);
    let mys = resp.interact_pointer_pos().or(resp.hover_pos());
    let (sy, cy) = p.yaw.sin_cos();
    if let (Some(upravy3d::TahPlosiny::Obdelnik(a)), Some(b)) = (p.upravy.tah_plosiny, najeto) {
        // strany obdélníku jdou podle obrazovky
        let (u, d) = ([cy as f64, -sy as f64], [b[0] - a[0], b[1] - a[1]]);
        let k = d[0] * u[0] + d[1] * u[1];
        let r = [u[0] * k, u[1] * k];
        p.upravy.navrh().body = vec![a, [a[0] + r[0], a[1] + r[1]], [b[0], b[1]], [b[0] - r[0], b[1] - r[1]]];
    }
    let hotovo = p.upravy.plosina.as_ref().is_some_and(|n| n.hotovo);
    if !hotovo {
        let prvni = p.upravy.plosina.as_ref().and_then(|n| n.body.first()).map(|q| na_terenu(*q));
        let u_prvniho = p.upravy.tah_plosiny.is_none() && prvni.zip(mys).is_some_and(|(a, m)| a.distance(m) < 11.0);
        if let (true, Some(q)) = (resp.clicked_by(PointerButton::Primary), najeto) {
            let n = p.upravy.navrh();
            if (u_prvniho || resp.double_clicked()) && n.body.len() >= 3 {
                n.uzavri(s);
            } else if !u_prvniho {
                n.body.push([q[0], q[1]]);
            }
        }
        if let Some(n) = &p.upravy.plosina {
            let mut b: Vec<[f64; 2]> = n.body.clone();
            if let (None, Some(q)) = (p.upravy.tah_plosiny, najeto) {
                b.push([q[0], q[1]]);
            }
            if b.len() > 1 {
                // obrys leží na terénu
                for i in 0..b.len() {
                    let (a, c) = (b[i], b[(i + 1) % b.len()]);
                    let l = (c[0] - a[0]).hypot(c[1] - a[1]).max(1e-9);
                    let sila = if i + 1 == b.len() && p.upravy.tah_plosiny.is_none() { 1.0 } else { 2.5 };
                    for u in s.povrch.rez(a, c) {
                        painter.line_segment(u.map(|[t, z]| na([a[0] + (c[0] - a[0]) * t / l, a[1] + (c[1] - a[1]) * t / l, z])), Stroke::new(sila, ZLUTA));
                    }
                }
            }
            for q in &n.body {
                painter.circle_filled(na_terenu(*q), 4.0, ZLUTA);
            }
        }
        if let (true, Some(a)) = (u_prvniho, prvni) {
            painter.circle_stroke(a, 9.0, Stroke::new(2.5, MODRA));
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        return;
    }
    let Some(n) = &mut p.upravy.plosina else { return };
    n.prepocti(s);
    let obrys: Vec<Pos2> = n.body.iter().map(|q| na([q[0], q[1], n.z])).collect();
    let nad = p.upravy.tah_plosiny.is_some() || resp.hover_pos().is_some_and(|m| v_mnohouhelniku(&obrys, m));
    if let Some(d) = n.plosina() {
        let g: Vec<([f64; 3], Pos2, f32)> = (0..d.povrch.vrcholy.len())
            .map(|i| {
                let g = d.povrch.globalni(i);
                let q = proj([(g.0 - s.pocatek.0) as f32, (g.1 - s.pocatek.1) as f32, g.2 as f32]);
                ([g.0, g.1, g.2], q.0, q.1)
            })
            .collect();
        let mut tri: Vec<(f32, [usize; 3])> = d.povrch.trojuhelniky.iter().map(|t| (t.iter().map(|&i| g[i].2).sum::<f32>(), *t)).collect();
        tri.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut m = Mesh::default();
        for (_, t) in tri {
            let [a, b, c] = t.map(|i| g[i].1);
            // odvrácené svahy nejsou vidět (na obrazovce míří osa y dolů)
            if (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x) >= 0.0 {
                continue;
            }
            let zt = t.map(|i| g[i].0[2] - d.z);
            let barva = if zt.iter().all(|z| z.abs() < 1e-6) {
                Color32::from_rgb(198, 204, 214)
            } else if zt.iter().sum::<f64>() > 0.0 {
                upravy3d::BARVA_VYKOP
            } else {
                upravy3d::BARVA_NASYP
            };
            let i = m.vertices.len() as u32;
            for q in [a, b, c] {
                m.vertices.push(Vertex { pos: q, uv: egui::epaint::WHITE_UV, color: barva });
            }
            m.indices.extend_from_slice(&[i, i + 1, i + 2]);
        }
        painter.add(egui::Shape::mesh(m));
        let cara = |b: &[[f64; 3]], c: Stroke| {
            painter.add(egui::Shape::closed_line(b.iter().map(|q| na(*q)).collect(), c));
        };
        cara(&d.pata, Stroke::new(1.5, ZLUTA));
        cara(&d.hrana, Stroke::new(2.0, if nad { MODRA } else { Color32::WHITE }));
        for u in &d.narozi {
            painter.line_segment(u.map(&na), Stroke::new(0.8, Color32::from_black_alpha(110)));
        }
        let stred = obrys.iter().fold(Vec2::ZERO, |a, q| a + q.to_vec2()) / obrys.len() as f32;
        let text = trf!("Z {} m\nvýkop {} m³\nnásyp {} m³", "Z {} m\ncut {} m³\nfill {} m³", super::cz(d.z, 2), super::cz(d.vykop, 0), super::cz(d.nasyp, 0));
        let galej = painter.layout_no_wrap(text, FontId::proportional(13.0), Color32::WHITE);
        let r = egui::Rect::from_center_size(stred.to_pos2(), galej.size() + Vec2::splat(10.0));
        painter.rect_filled(r, 5.0, Color32::from_rgba_unmultiplied(20, 20, 20, 215));
        painter.galley(r.min + Vec2::splat(5.0), galej, Color32::WHITE);
    } else {
        painter.add(egui::Shape::closed_line(obrys, Stroke::new(2.5, CERVENA)));
    }
    if nad {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
    }
}

/// Světová strana (S, J, V, Z) v jazyce rozhraní.
fn svet(cs: &'static str) -> &'static str {
    if !crate::lang::anglicky() {
        return cs;
    }
    match cs {
        "S" => "N",
        "J" => "S",
        "V" => "E",
        _ => "W",
    }
}
