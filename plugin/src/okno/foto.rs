//! Ukázka: okno samo projde stránky a vyfotí je do PNG (proměnná prostředí
//! TEREN_FOTO = složka). Jen pro vývoj (feature `ukazka`).

use std::path::PathBuf;

use eframe::egui;

use super::{Cast, Okno, Uzel};

pub(super) struct Foto {
    kroky: Vec<(&'static str, Uzel, u8)>,
    i: usize,
    snimek: u32,
    ceka: bool,
    slozka: PathBuf,
}

impl Foto {
    pub(super) fn z_prostredi() -> Option<Self> {
        let slozka = PathBuf::from(std::env::var_os("TEREN_FOTO")?);
        let _ = std::fs::create_dir_all(&slozka);
        let kroky = vec![
            ("01_vykres", Uzel::Vykres),
            ("02_vybrano", Uzel::Vyber),
            ("03_body", Uzel::Body),
            ("04_skupiny", Uzel::Skupiny),
            ("05_skupina_zamereni", Uzel::Skupina("zam".into())),
            ("06_skupina_vsechny", Uzel::Skupina(teren::skupiny::VSECHNY.into())),
            ("07_povrchy", Uzel::Povrchy),
            ("08_povrch_stavajici", Uzel::Povrch("st".into())),
            ("09_povrch_navrh", Uzel::Povrch("np".into())),
            ("10_povrch_zdroje", Uzel::Definice("np".into(), Cast::Spojnice)),
            ("11_styly_bodu", Uzel::StylyBodu),
            ("12_styly_povrchu", Uzel::StylyPovrchu),
            ("13_kontrola", Uzel::Kontrola),
            ("14_nastaveni", Uzel::Nastaveni),
            ("15_styl_standard", Uzel::StylBodu(crate::styly::STANDARD.into())),
            ("16_styl_kriz_popis", Uzel::StylBodu("KRIZ_VYSKA".into())),
            ("17_styl_strom", Uzel::StylBodu("STROM_L".into())),
            ("18_styl_strom_pouziti", Uzel::StylBodu("STROM_L".into())),
            ("19_styl_nezobrazovat", Uzel::StylBodu(crate::styly::SKRYT.into())),
            ("20_pohled_profilu", Uzel::Pohled("P1".into())),
            ("21_styly_profilu", Uzel::StylyProfilu),
            ("22_styl_profilu", Uzel::StylProfilu("KANALIZACE".into())),
            ("23_editor_styl", Uzel::StylProfilu("KANALIZACE".into())),
            ("24_editor_pismo", Uzel::StylProfilu("KANALIZACE".into())),
            ("25_editor_klasicky_papir", Uzel::StylProfilu("KANALIZACE".into())),
            ("26_editor_pohled", Uzel::Pohled("P1".into())),
            ("27_editor_zoom", Uzel::StylProfilu("KANALIZACE".into())),
            ("23_styly_tras", Uzel::StylyTras),
            ("24_styl_trasy", Uzel::StylTrasy("SITUACE_500".into())),
            ("30_upravy_3d", Uzel::Vykres),
            ("31_upravy_3d_ukazat", Uzel::Vykres),
            ("32_rez_3d", Uzel::Vykres),
            ("33_plosina_3d", Uzel::Vykres),
            ("34_jama_3d", Uzel::Vykres),
            ("36_pruvodce_3d", Uzel::Vykres),
            ("37_zmeny_3d", Uzel::Vykres),
            ("35_zapsana_plosina_3d", Uzel::Vykres),
            ("38_upravy_2d_3d", Uzel::Vykres),
            ("41_readme_plosina_3d", Uzel::Vykres),
            ("43_readme_rez_3d", Uzel::Vykres),
            ("44_readme_body_2d_3d", Uzel::Vykres),
        ];
        // TEREN_FOTO_KROKY = jen snímky, jejichž jméno obsahuje některou z částí
        let jen = std::env::var("TEREN_FOTO_KROKY").unwrap_or_default();
        let kroky = kroky.into_iter().filter(|(n, _)| jen.is_empty() || jen.split(',').any(|c| n.contains(c))).collect::<Vec<_>>();
        let zalozka = |n: &str| if n.contains("popis") { 1 } else if n.contains("pouziti") { 2 } else { 0 };
        let kroky = kroky.into_iter().map(|(n, u)| (n, u, zalozka(n))).collect();
        Some(Self { kroky, i: 0, snimek: 0, ceka: false, slozka })
    }
}

impl Okno {
    fn ukazka_3d(&mut self, jmeno: &str) {
        if !jmeno.contains("_3d") {
            return;
        }
        self.rezim = super::Rezim::Pohled3D;
        self.pohled.otevri(vec!["st".into()]);
        self.pohled.upravy.zap = true;
        self.pohled.prepni_2d(jmeno.contains("_2d"));
        if jmeno.contains("readme") {
            self.pohled.upravy.zavri_rez();
            self.pohled.upravy.nastav_nastroj(super::upravy3d::Nastroj::Vyber);
        }
        if jmeno.contains("rez") {
            if let Some(s) = crate::spravce::stav().site3d.first() {
                self.pohled.upravy.ukazkovy_rez(s);
            }
        }
        if jmeno.contains("plosina") || jmeno.contains("jama") {
            if let Some(s) = crate::spravce::stav().site3d.first() {
                self.pohled.upravy.ukazkova_plosina(s, if jmeno.contains("jama") { -3.0 } else { 1.0 });
                if jmeno.contains("zapsana") {
                    self.pohled.upravy.zapis_plosiny(&crate::spravce::stav(), s);
                }
            }
        }
        if jmeno.contains("zmeny") {
            self.pohled.upravy.nastav_nastroj(super::upravy3d::Nastroj::Vyber);
            if let Some(s) = crate::spravce::stav().site3d.first() {
                let e = [150usize, 230, 310].iter().map(|&i| s.povrch.globalni(i)).enumerate();
                let e = e.map(|(k, g)| if k == 2 { teren::povrch::Editace::VyjmoutBod([g.0, g.1]) } else { teren::povrch::Editace::VlozitBod([g.0, g.1, g.2 + 1.5]) }).collect();
                crate::spravce::posli(crate::spravce::Akce::UpravitPovrch("st".into(), e));
            }
        }
        if jmeno.contains("pruvodce") {
            self.pohled.upravy.nastav_nastroj(super::upravy3d::Nastroj::Pruvodce);
        }
        if jmeno.ends_with("ukazat") {
            let stav = crate::spravce::stav();
            if let Some((s, n)) = stav.site3d.first().and_then(|s| Some((s, s.nalezy.first()?))) {
                self.pohled.upravy.ukazat = Some(super::upravy3d::mistni(s, n));
            }
        }
    }

    pub(super) fn foto_krok(&mut self, ctx: &egui::Context) {
        if self.foto.is_none() {
            match Foto::z_prostredi() {
                Some(f) => {
                    let cislo = |n: &str, v: f32| std::env::var(n).ok().and_then(|s| s.parse().ok()).unwrap_or(v);
                    // měřítko 2 = dvojnásobné rozlišení (obrázky do README)
                    let m = cislo("TEREN_FOTO_MERITKO", 1.0);
                    ctx.set_zoom_factor(m);
                    let okno = egui::vec2(cislo("TEREN_FOTO_SIRKA", 1100.0), cislo("TEREN_FOTO_VYSKA", 720.0)) * m;
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(okno));
                    self.foto = Some(f);
                }
                None => return,
            }
        }
        ctx.request_repaint();
        let obrazek = ctx.input(|i| {
            i.raw.events.iter().find_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None })
        });
        let Some(f) = self.foto.as_mut() else { return };
        if f.i >= f.kroky.len() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if let Some(img) = obrazek {
            if f.ceka {
                let cesta = f.slozka.join(format!("{}.png", f.kroky[f.i].0));
                uloz_png(&cesta, &img);
                f.i += 1;
                f.snimek = 0;
                f.ceka = false;
            }
            return;
        }
        if f.ceka {
            return;
        }
        if f.snimek == 0 {
            let u = f.kroky[f.i].1.clone();
            let zal = f.kroky[f.i].2;
            f.snimek = 1;
            let jmeno = f.kroky[f.i].0;
            self.vyber_uzel(u);
            self.ukazka_3d(jmeno);
            self.zalozka_stylu = zal;
            if let Some(krok) = jmeno.strip_prefix("2").and_then(|j| j.split_once("_editor")).map(|x| x.0) {
                let stav = crate::spravce::stav();
                ctx.set_embed_viewports(true);
                self.editor_profilu = if jmeno.ends_with("pohled") {
                    super::editor_profilu::EditorProfilu::pro_pohled(&stav, "P1")
                } else {
                    super::editor_profilu::EditorProfilu::pro_styl(&stav, "KANALIZACE")
                };
                if let Some(e) = self.editor_profilu.as_mut() {
                    e.ukazka_krok(krok, &stav);
                }
            } else {
                self.editor_profilu = None;
            }
            return;
        }
        f.snimek += 1;
        // záběr až po načtení sítě, jinak by ho přepsal výchozí pohled
        if f.snimek == 5 {
            let v = egui::Vec2::new;
            match f.kroky[f.i].0.split('_').next() {
                Some("41") => self.pohled.zaber(-28.0, 38.0, 1.75, v(-10.0, 10.0)),
                Some("43") => self.pohled.zaber(-24.0, 40.0, 1.75, v(0.0, 5.0)),
                Some("44") => self.pohled.zaber(0.0, 90.0, 1.42, v(-25.0, 0.0)),
                _ => {}
            }
        }
        let snimku = if f.kroky[f.i].0.contains("pruvodce") || f.kroky[f.i].0.contains("ukazat") { 200 } else { 8 };
        if f.snimek >= snimku {
            f.ceka = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
    }
}

fn uloz_png(cesta: &std::path::Path, img: &egui::ColorImage) {
    let Ok(soubor) = std::fs::File::create(cesta) else { return };
    let mut enc = png::Encoder::new(std::io::BufWriter::new(soubor), img.size[0] as u32, img.size[1] as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let data: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
    if let Ok(mut w) = enc.write_header() {
        let _ = w.write_image_data(&data);
    }
}
