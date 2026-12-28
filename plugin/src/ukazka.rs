//! Ukázka okna Prospektoru bez Open CAD Studia – vymyšlená data, akce se
//! nikam neposílají. Jen pro vývoj (`cargo run --example ukazka_okna
//! --features ukazka`), do pluginu se nesestavuje.

use std::collections::HashMap;

use ocs_plugin_api::host::Handle;
use teren::body::Bod;
use teren::skupiny::SkupinaBodu;

use crate::cogo::BodVykresu;
use crate::povrchy::{DruhPolozky, Polozka, StatUlozena};
use crate::spravce::{self, PrehledPovrchu, PrehledSkupiny, PodezrelyBod, SkupinaPovrchu, StavSpravce};
use crate::styly::{self, StylBodu, StylPovrchu};

fn data() -> StavSpravce {
    let kody = ["TER", "TER", "TER", "HR", "STR", "TER", "KER", "OB", "TER", "ZD", "SL", "TER"];
    let mut seed: u64 = 7;
    let mut rnd = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as f64 / (1u64 << 31) as f64
    };
    let mut body = Vec::new();
    for i in 0..240u64 {
        let k = kody[(rnd() * kody.len() as f64) as usize % kody.len()];
        body.push(BodVykresu {
            handle: Handle::new(0x1000 + i),
            bod: Bod {
                cislo: (1001 + i).to_string(),
                x: -742_310.0 - rnd() * 180.0,
                y: -1_041_220.0 - rnd() * 140.0,
                z: 311.4 + rnd() * 4.7,
                popis: k.to_string(),
            },
            zdroj: if i < 200 { "zamereni_2026-10.txt".into() } else { "doplneni.csv".into() },
            styl: String::new(),
            posun: None,
        });
    }
    let styly_bodu = StylBodu::vestavene();
    let styly_povrchu = StylPovrchu::vestavene();
    let mut styl_bodu = HashMap::new();
    for b in &body {
        let (id, puvod) = match b.bod.popis.as_str() {
            "STR" => (styly_bodu.iter().find(|s| s.je_vestaveny() && s.jmeno.contains("listnat")).map(|s| s.id.clone()), styly::Puvod::Kod("STR".into())),
            "KER" => (styly_bodu.iter().find(|s| s.jmeno.contains("Keř")).map(|s| s.id.clone()), styly::Puvod::Kod("KER".into())), // i18n:ne
            _ => (None, styly::Puvod::Skupina("zam".into())),
        };
        styl_bodu.insert(b.handle, (id.unwrap_or_else(|| styly::STANDARD.into()), puvod));
    }
    let zam = SkupinaBodu { id: "zam".into(), jmeno: "Zaměření".into(), kody: vec!["TER".into(), "HR".into(), "OB".into()], ..Default::default() }; // i18n:ne
    let str_ = SkupinaBodu { id: "str".into(), jmeno: "Stromy".into(), kody: vec!["STR".into(), "KER".into()], ..Default::default() };
    let skupiny = vec![
        PrehledSkupiny { skupina: SkupinaBodu::vsechny(), pocet: 240, povrchy: vec![] },
        PrehledSkupiny { skupina: zam, pocet: 168, povrchy: vec!["Stávající terén".into(), "Návrh – parkoviště".into()] }, // i18n:ne
        PrehledSkupiny { skupina: str_, pocet: 41, povrchy: vec![] },
    ];
    let polozka = |h: u64, druh: DruhPolozky, n: usize, d: f64| Polozka {
        handle: Handle::new(h),
        druh,
        vrcholu: n,
        delka: d,
        stred: [-742_400.0, -1_041_290.0],
        rozmer: 20.0,
        zapnuto: true,
        hrany: false,
    };
    let sk = |zap| vec![SkupinaPovrchu { id: "zam".into(), jmeno: "Zaměření".into(), zapnuto: zap, pocet: 168, chybi: false }]; // i18n:ne
    let povrchy = vec![
        PrehledPovrchu {
            id: "st".into(),
            jmeno: crate::lang::tr("Stávající terén", "Existing ground").into(),
            aktivni: true,
            zastaraly: false,
            auto: true,
            styl: styly_povrchu[0].id.clone(),
            interval: 0.5,
            hlavni: 2.5,
            max_hrana: None,
            skupiny: sk(true),
            vyloucene_kody: "STR".into(),
            stat: StatUlozena { trojuhelniku: 2840, z_min: 311.42, z_max: 316.08, plocha_2d: 18240.0, plocha_3d: 18391.0, bodu: 168 },
            pocet_bodu: 168,
            vylouceno_bodu: 41,
            polozky: vec![polozka(0x2001, DruhPolozky::Hranice, 42, 286.4), polozka(0x2002, DruhPolozky::Spojnice, 7, 48.2)],
            upravy: vec![],
            vazba: Some(crate::vazba::PrehledVazby { handle: Handle::new(0x4001), jmeno: "Stávající terén".into(), ceka: 2, lisi: true }), // i18n:ne
            hlaseni: None,
        },
        PrehledPovrchu {
            id: "np".into(),
            jmeno: crate::lang::tr("Návrh – parkoviště", "Design – car park").into(),
            aktivni: false,
            zastaraly: true,
            auto: false,
            styl: styly_povrchu.get(2).map_or(String::new(), |s| s.id.clone()),
            interval: 0.25,
            hlavni: 1.0,
            max_hrana: Some(30.0),
            skupiny: sk(true),
            vyloucene_kody: "STR, KER".into(),
            stat: StatUlozena { trojuhelniku: 786, z_min: 312.10, z_max: 314.85, plocha_2d: 4812.0, plocha_3d: 4860.0, bodu: 120 },
            pocet_bodu: 120,
            vylouceno_bodu: 48,
            polozky: (0..14).map(|i| polozka(0x3000 + i, DruhPolozky::Spojnice, 4 + i as usize, 12.0 + i as f64 * 3.1)).collect(),
            upravy: vec![],
            vazba: None,
            hlaseni: None,
        },
    ];
    StavSpravce {
        kontrola: Some(
            [(16usize, 0.82), (32, -2.64)]
                .iter()
                .map(|&(i, dz)| PodezrelyBod { handle: body[i].handle, cislo: body[i].bod.cislo.clone(), x: body[i].bod.x, y: body[i].bod.y, z: body[i].bod.z, dz })
                .collect(),
        ),
        zprava: crate::lang::tr("Terén: povrch Stávající terén přepočítán", "Terén: surface Existing ground recalculated").into(),
        vykres: "C:\\Zakázky\\ukazka_parcela.dwg".into(), // i18n:ne
        slozka: "C:\\Zakázky".into(), // i18n:ne
        pripojeno: true,
        dalsi_cislo: 1241,
        zdroje: vec!["zamereni_2026-10.txt".into(), "doplneni.csv".into()],
        meritko: 500.0,
        vyber_body: vec![Handle::new(0x1003), Handle::new(0x1004)],
        body,
        skupiny,
        povrchy,
        styly_bodu,
        styly_povrchu,
        styl_bodu,
        verze: 1,
        styly_profilu: trasy::pohled::StylProfilu::vestavene(),
        podklady: Some(std::sync::Arc::new(crate::spravce::PodkladyEditoru {
            pohled: "P1".into(),
            def: trasy::pohled::DefinicePohledu::podle_sablony("P1", "T1", "st", "KANALIZACE"),
            vysledek: Ok(crate::okno::ukazkove_podklady()),
        })),
        styly_tras: trasy::trasa::vestavene_ploche(),
        trasy: vec![crate::tra::prospektor::PrehledTrasy {
            id: "T1".into(),
            jmeno: "Stoka A".into(),
            insert: Handle::new(0x5000),
            styl: "Situace 1:500".into(),
            styl_id: "SITUACE_500".into(),
            vrcholu: 4,
            oblouku: 2,
            min_r: Some(100.0),
            delka: 330.2,
            pohledy: vec![crate::tra::prospektor::PrehledPohledu {
                id: "P1".into(),
                insert: Handle::new(0x5001),
                povrch: "Stávající terén".into(), // i18n:ne
                rozsah: Some((0.0, 330.2)),
                meritko: 500.0,
                prevyseni: 10.0,
                pasu: 11,
                def: trasy::pohled::DefinicePohledu::podle_sablony("P1", "T1", "st", "KANALIZACE"),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    }
}

/// Otevře okno Prospektoru s ukázkovými daty (blokuje do zavření).
pub fn spust() {
    spravce::ukazka(data());
    crate::okno::spust_ukazku();
}

/// Větší krajina pro obrázky do README (proměnná TEREN_FOTO_KRAJINA).
pub(crate) fn krajina() -> bool {
    std::env::var_os("TEREN_FOTO_KRAJINA").is_some()
}

/// Údolí s potokem mezi dvěma kopci, 260 × 180 m, jeden vadný bod.
fn definice_krajiny() -> teren::povrch::Definice {
    let kopec = |x: f64, y: f64, a: f64, b: f64, r: f64| (-((x - a).powi(2) + (y - b).powi(2)) / r).exp();
    let f = |x: f64, y: f64| {
        let potok = 178.0 + 16.0 * (y / 30.0).sin() - 0.15 * y;
        316.0 + 15.0 * kopec(x, y, 70.0, 120.0, 4200.0) + 9.0 * kopec(x, y, 235.0, 60.0, 2200.0) + 5.0 * kopec(x, y, 40.0, 25.0, 1500.0)
            - 5.0 * (-(x - potok).powi(2) / 260.0).exp()
            + 0.6 * (x / 17.0).sin() * (y / 13.0).cos()
            + 0.02 * y
    };
    let mut body = Vec::new();
    for i in 0..58u32 {
        for j in 0..41u32 {
            let (a, b) = ((i * 7 + j * 3) as f64, (i * 5 + j * 11) as f64);
            let (x, y) = (i as f64 * 4.5 + 1.1 * a.sin(), j as f64 * 4.5 + 1.1 * b.cos());
            let z = f(x, y) + if (i, j) == (47, 30) { 3.2 } else { 0.0 };
            body.push(Bod { cislo: (body.len() + 1).to_string(), x: -742_440.0 + x, y: -1_041_340.0 + y, z: (z * 100.0).round() / 100.0, popis: "TER".into() });
        }
    }
    teren::povrch::Definice { body, max_hrana: Some(11.0), ..Default::default() }
}

/// Vymyšlený terén prohlížeče 3D: kopec, údolí, vadný bod a chybějící roh.
fn definice_3d() -> teren::povrch::Definice {
    let f = |x: f64, y: f64| {
        312.0 + 4.0 * (-((x - 45.0).powi(2) + (y - 70.0).powi(2)) / 700.0).exp() + 2.5 * (-((x - 95.0).powi(2) + (y - 35.0).powi(2)) / 500.0).exp()
            - 1.6 * (-(x - 72.0).powi(2) / 90.0).exp()
            + 0.01 * y
    };
    let mut body = Vec::new();
    for i in 0..26u32 {
        for j in 0..21u32 {
            let (a, b) = ((i * 7 + j * 3) as f64, (i * 5 + j * 11) as f64);
            let (x, y) = (i as f64 * 5.0 + 1.3 * a.sin(), j as f64 * 5.0 + 1.3 * b.cos());
            if x > 95.0 && y > 72.0 {
                continue;
            }
            let z = f(x, y) + if (i, j) == (15, 12) { 2.6 } else { 0.0 };
            body.push(Bod { cislo: (body.len() + 1).to_string(), x: -742_440.0 + x, y: -1_041_340.0 + y, z: (z * 100.0).round() / 100.0, popis: "TER".into() });
        }
    }
    teren::povrch::Definice { body, ..Default::default() }
}

/// Akce v ukázce: počítají se jen úpravy povrchu v prohlížeči 3D.
pub(crate) fn akce(a: spravce::Akce) {
    use spravce::Akce;
    static DEF: std::sync::Mutex<Option<teren::povrch::Definice>> = std::sync::Mutex::new(None);
    let mut d = DEF.lock().unwrap_or_else(|e| e.into_inner());
    let d = d.get_or_insert_with(if krajina() { definice_krajiny } else { definice_3d });
    // zapsané plošiny (jméno = id) a povrchy zapnuté v prohlížeči
    static PLOSINY: std::sync::Mutex<Vec<spravce::NovaPlosina>> = std::sync::Mutex::new(Vec::new());
    static ZAPNUTE: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    let mut plosiny = PLOSINY.lock().unwrap_or_else(|e| e.into_inner());
    let mut zapnute = ZAPNUTE.lock().unwrap_or_else(|e| e.into_inner());
    match a {
        Akce::Nacti3D(idy) => *zapnute = idy,
        Akce::Plosina(n) => {
            spravce::uprav_stav(|s| {
                if let Some(mut p) = s.povrchy.iter().find(|p| p.id == "st").cloned() {
                    (p.id, p.jmeno, p.aktivni, p.vazba) = (n.jmeno.clone(), n.jmeno.clone(), false, None);
                    (p.upravy, p.polozky, p.skupiny) = Default::default();
                    s.povrchy.push(p);
                }
                s.verze += 1;
            });
            plosiny.push(n);
            return;
        }
        Akce::UpravitPovrch(_, e) => d.editace.extend(e),
        Akce::UpravyZkratit(_, n) => d.editace.truncate(n),
        _ => return,
    }
    let Ok(p) = teren::povrch::Povrch::z_definice(d, 0.001) else { return };
    let upravy = d.editace.iter().map(|e| crate::povrchy::Uprava { e: e.clone(), zapnuto: true, ocs: None }).collect();
    let zmenene = teren::zmeny_bodu::zmenene_body(d, &p);
    let sit = spravce::Sit3D { zmenene, ..spravce::sit_z_povrchu(p, "st", crate::lang::tr("Stávající terén", "Existing ground"), None, if krajina() { 1.0 } else { 0.5 }, if krajina() { 5.0 } else { 2.5 }) };
    // všechny sítě od stejného počátku, jako ve výkresu
    let pocatek = sit.pocatek;
    let mut site = vec![sit];
    for n in plosiny.iter().filter(|n| zapnute.contains(&n.jmeno)) {
        if let Ok(p) = teren::plosina::postav(&n.hrana, &n.pata, &n.narozi) {
            site.push(spravce::sit_z_povrchu(p, &n.jmeno, &n.jmeno, Some(pocatek), 0.5, 2.5));
        }
    }
    spravce::uprav_stav(|s| {
        s.site3d = std::sync::Arc::new(site);
        if let Some(p) = s.povrchy.iter_mut().find(|p| p.id == "st") {
            p.upravy = upravy;
        }
    });
}
