//! Nativní objekty Open CAD Studia v Prospektoru – povrchy (`AECC_TIN_SURFACE`)
//! a body (`AECC_COGO_POINT`). Jen čtení; úpravy dělá OCS svými příkazy.

use crate::lang::tr;
use teren::trf;

use eframe::egui::{self, RichText};

use super::strom::{ik, Ikona};
use super::{karta, Okno, Uzel, MODRA, SEDA};
use crate::povrch_ocs::PovrchOcs;
use crate::spravce::{self, Akce, StavSpravce};

fn cislo(v: f64) -> String {
    format!("{v:.2}").replace('.', ",")
}

/// Střed a poloměr rozsahu pro přiblížení.
fn oblast(r: [f64; 4]) -> ([f64; 2], f64) {
    ([(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0], ((r[2] - r[0]).max(r[3] - r[1]) / 2.0).max(5.0))
}

impl Okno {
    /// Položky nativních povrchů ve stromu (pod povrchy Terénu).
    pub(super) fn strom_povrchu_ocs(&mut self, ui: &mut egui::Ui, stav: &StavSpravce) {
        for p in &stav.povrchy_ocs {
            let u = Uzel::PovrchOcs(p.handle.value());
            let z_terenu = stav.povrchy.iter().find(|t| t.vazba.as_ref().is_some_and(|v| v.handle == p.handle));
            let r = super::strom::polozka(
                ui,
                self.uzel == u,
                &Ikona::Svg(ik!("ter_povrch_novy")),
                RichText::new(&p.jmeno),
                &[super::strom::Vpravo::Pocet(tr("nativní OCS", "native OCS").into())],
                false,
            )
            .on_hover_text(match z_terenu {
                Some(t) => trf!("Nativní povrch Open CAD Studia, propojený s povrchem Terénu „{}“", "Native Open CAD Studio surface, linked to the Terén surface \"{}\"", t.jmeno),
                None => tr("Nativní povrch Open CAD Studia – jen čtení", "Native Open CAD Studio surface – read only").to_string(),
            });
            if r.clicked() {
                self.vyber_uzel(u);
            }
            r.context_menu(|ui| {
                if ui.button(tr("Ukázat ve výkrese", "Show in drawing")).clicked() {
                    ukaz(p);
                }
            });
        }
    }

    pub(super) fn detail_povrchu_ocs(&mut self, ui: &mut egui::Ui, stav: &StavSpravce, h: u64) {
        let Some(p) = stav.povrchy_ocs.iter().find(|p| p.handle.value() == h) else {
            ui.label(RichText::new(tr("Povrch už ve výkrese není.", "The surface is no longer in the drawing.")).color(SEDA));
            return;
        };
        karta::nadpis_karty(ui, &Ikona::Svg(ik!("ter_povrch_novy")), &p.jmeno, |ui| {
            karta::pilulka(ui, tr("nativní povrch OCS", "native OCS surface"), MODRA);
        });
        if let Some(t) = stav.povrchy.iter().find(|t| t.vazba.as_ref().is_some_and(|v| v.handle == p.handle)) {
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr("Propojeno s povrchem Terénu:", "Linked to the Terén surface:")).color(SEDA));
                if ui.link(&t.jmeno).clicked() {
                    self.vyber_uzel(Uzel::Povrch(t.id.clone()));
                }
            });
        }
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            karta::kpi(ui, &p.bodu.to_string(), tr("bodů", "points"));
            karta::kpi(ui, &p.trojuhelniku.to_string(), tr("trojúhelníků", "triangles"));
            if let Some((a, b)) = p.vysky {
                karta::kpi(ui, &format!("{} – {}", cislo(a), cislo(b)), tr("výšky (m)", "elevations (m)"));
            }
        });
        ui.add_space(6.0);
        egui::Grid::new("povrch_ocs_udaje").num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
            ui.label(RichText::new(tr("Hladina", "Layer")).color(SEDA));
            ui.label(&p.hladina);
            ui.end_row();
            ui.label(RichText::new(tr("Handle", "Handle")).color(SEDA));
            ui.label(format!("{:X}", p.handle.value()));
            ui.end_row();
            if let Some(r) = p.rozsah {
                ui.label(RichText::new(tr("Rozsah X", "Extent X")).color(SEDA));
                ui.label(format!("{} – {}", cislo(r[0]), cislo(r[2])));
                ui.end_row();
                ui.label(RichText::new(tr("Rozsah Y", "Extent Y")).color(SEDA));
                ui.label(format!("{} – {}", cislo(r[1]), cislo(r[3])));
                ui.end_row();
            }
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if karta::tlacitko(ui, None, tr("Ukázat ve výkrese", "Show in drawing"), true).clicked() {
                ukaz(p);
            }
            if karta::tlacitko(ui, None, tr("Profil povrchu (CREATESURFACEPROFILE)", "Surface profile (CREATESURFACEPROFILE)"), false)
                .on_hover_text(tr(
                    "Příkaz Open CAD Studia: profil povrchu podél nativní trasy OCS. Pro trasy Terénu použijte Nový podélný profil a vyberte tento povrch.",
                    "Open CAD Studio command: surface profile along a native OCS alignment. For Terén alignments use New longitudinal profile and choose this surface.",
                ))
                .clicked()
            {
                spravce::posli(Akce::PrikazOcs(Vec::new(), "CREATESURFACEPROFILE".into()));
            }
        });
        ui.add_space(8.0);
        ui.label(
            RichText::new(tr(
                "Nativní povrch zobrazuje a upravuje Open CAD Studio (styl, vrstevnice a vlastnosti po výběru povrchu ve výkrese). \
                 Terén ho čte: podélný profil trasy (výběr povrchu v dialogu profilu) a Výška v bodě (vyberte povrch a spusťte nástroj).",
                "Open CAD Studio displays and edits the native surface (style, contours and properties after selecting it in the drawing). \
                 Terén reads it: alignment profiles (choose the surface in the profile dialog) and Elevation at point (select the surface and run the tool).",
            ))
            .color(SEDA),
        );
    }

    pub(super) fn detail_bodu_ocs(&mut self, ui: &mut egui::Ui, stav: &StavSpravce) {
        karta::nadpis_karty(ui, &Ikona::Svg(ik!("ter_seznam")), tr("Nativní body OCS", "Native OCS points"), |ui| {
            karta::pilulka(ui, &stav.body_ocs.len().to_string(), SEDA);
        });
        ui.label(
            RichText::new(tr(
                "Body Open CAD Studia (karta Civil) – jen čtení. Klik na řádek bod ukáže ve výkrese. Body do Terénu převezmete importem bodů „Z výkresu“.",
                "Open CAD Studio points (Civil tab) – read only. Click a row to show the point in the drawing. Bring them into Terén with the points import \"From the drawing\".",
            ))
            .color(SEDA),
        );
        ui.horizontal_wrapped(|ui| {
            if karta::tlacitko(ui, Some(ik!("ter_povrch_novy")), tr("Nativní povrch OCS z těchto bodů", "Native OCS surface from these points"), true)
                .on_hover_text(tr("CREATESURFACE ze všech nativních bodů OCS", "CREATESURFACE from all native OCS points"))
                .clicked()
            {
                spravce::posli(Akce::NativniPovrch(None));
            }
        });
        ui.add_space(4.0);
        let sirky = [70.0, 110.0, 110.0, 80.0, 140.0];
        let hlavicka = [tr("Číslo", "Number"), "Y", "X", "Z", tr("Popis", "Description"), tr("Skupiny", "Groups")];
        ui.horizontal(|ui| {
            for (i, t) in hlavicka.iter().enumerate() {
                let w = sirky.get(i).copied().unwrap_or(160.0);
                ui.add_sized([w, 18.0], egui::Label::new(RichText::new(*t).strong()));
            }
        });
        ui.separator();
        let vyska = ui.text_style_height(&egui::TextStyle::Body) + 4.0;
        egui::ScrollArea::vertical().id_salt("body_ocs_s").auto_shrink([false, false]).show_rows(ui, vyska, stav.body_ocs.len(), |ui, rozsah| {
            for b in &stav.body_ocs[rozsah] {
                let r = ui
                    .horizontal(|ui| {
                        // Y a X jako v tabulce bodů Terénu (Y = −x, X = −y)
                        let bunky = [b.cislo.to_string(), cislo(-b.x), cislo(-b.y), cislo(b.z), b.popis.clone(), b.skupiny.join(", ")];
                        for (i, t) in bunky.iter().enumerate() {
                            let w = sirky.get(i).copied().unwrap_or(160.0);
                            ui.add_sized([w, vyska - 4.0], egui::Label::new(t).truncate());
                        }
                    })
                    .response
                    .interact(egui::Sense::click());
                if r.clicked() {
                    spravce::posli(Akce::Ukazat([b.x, b.y], 10.0, b.handle.into_iter().collect()));
                }
            }
        });
        if stav.body_ocs.is_empty() {
            ui.label(RichText::new(trf!("Ve výkrese nejsou nativní body OCS ({}).", "There are no native OCS points in the drawing ({}).", "CREATEPOINTS")).color(SEDA));
        }
    }
}

fn ukaz(p: &PovrchOcs) {
    let (stred, r) = p.rozsah.map_or(([0.0, 0.0], 50.0), oblast);
    spravce::posli(Akce::Ukazat(stred, r, vec![p.handle]));
}
