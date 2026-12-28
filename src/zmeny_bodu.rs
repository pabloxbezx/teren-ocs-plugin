//! Zaměřené body, které úpravy povrchu změnily nebo odebraly, a jejich
//! původní výšky. Zaměření samo se úpravami nemění.

use std::collections::HashSet;

use crate::povrch::{Definice, Editace, Povrch};

#[derive(Clone, Debug, PartialEq)]
pub struct ZmenenyBod {
    pub cislo: String,
    /// Místo a zaměřená výška (i s případným zvednutím celého povrchu).
    pub zamereno: [f64; 3],
    /// Výška v povrchu; `None` = bod v povrchu není.
    pub z: Option<f64>,
    /// Vrchol povrchu.
    pub vrchol: Option<usize>,
}

impl ZmenenyBod {
    /// Úprava, která bod vrátí na zaměřenou výšku (i odebraný).
    pub fn vraceni(&self) -> Editace {
        Editace::VlozitBod(self.zamereno)
    }
}

/// Body z definice, jejichž výšku úpravy změnily, a body, které odebraly.
pub fn zmenene_body(def: &Definice, p: &Povrch) -> Vec<ZmenenyBod> {
    const TOL: f64 = 0.001;
    const BUNKA: f64 = 0.01;
    let bunka = |x: f64, y: f64| ((x / BUNKA).floor() as i64, (y / BUNKA).floor() as i64);
    let mut mista: HashSet<(i64, i64)> = HashSet::new();
    let mut zvednuti = 0.0;
    for e in &def.editace {
        let (x, y) = match e {
            Editace::VlozitBod(q) => (q[0], q[1]),
            Editace::OdebratBod(q) | Editace::VyjmoutBod(q) => (q[0], q[1]),
            Editace::Zvednout(d) => {
                zvednuti += d;
                continue;
            }
            _ => continue,
        };
        let (i, j) = bunka(x, y);
        mista.extend((-1..=1).flat_map(|a| (-1..=1).map(move |b| (i + a, j + b))));
    }
    if mista.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<ZmenenyBod> = Vec::new();
    for b in def.body.iter().filter(|b| mista.contains(&bunka(b.x, b.y))) {
        // z bodů na sobě platí v povrchu první
        if out.iter().any(|o| (o.zamereno[0] - b.x).hypot(o.zamereno[1] - b.y) <= TOL) {
            continue;
        }
        let upraveny = def.editace.iter().any(|e| match e {
            Editace::VlozitBod(q) => (q[0] - b.x).hypot(q[1] - b.y) <= TOL,
            Editace::OdebratBod(q) | Editace::VyjmoutBod(q) => (q[0] - b.x).hypot(q[1] - b.y) <= TOL,
            _ => false,
        });
        if !upraveny {
            continue;
        }
        let vrchol = p.nejblizsi_vrchol(b.x, b.y, TOL);
        let z = vrchol.map(|i| p.globalni(i).2);
        out.push(ZmenenyBod { cislo: b.cislo.clone(), zamereno: [b.x, b.y, b.z + zvednuti], z, vrchol });
    }
    out.retain(|o| o.z.is_none_or(|z| (z - o.zamereno[2]).abs() >= 0.0005));
    out
}

#[cfg(test)]
mod testy {
    use super::*;
    use crate::body::Bod;

    fn definice() -> Definice {
        let mut d = Definice::default();
        for i in 0..8 {
            for j in 0..8 {
                let (x, y) = (i as f64 * 5.0 + ((i * 7 + j * 3) as f64).sin(), j as f64 * 5.0 + ((i * 5 + j * 11) as f64).cos());
                d.body.push(Bod { cislo: format!("{}", i * 8 + j + 1), x: -823_000.0 + x, y: -1_070_000.0 + y, z: 300.0 + 0.1 * x, popis: String::new() });
            }
        }
        d
    }

    fn zmeny(d: &Definice) -> Vec<ZmenenyBod> {
        let p = Povrch::z_definice(d, 0.001).unwrap();
        assert!(p.hlaseni.nepouzite_editace.is_empty(), "{:?}", p.hlaseni.nepouzite_editace);
        zmenene_body(d, &p)
    }

    #[test]
    fn zmena_vysky_a_vraceni() {
        let mut d = definice();
        assert!(zmeny(&d).is_empty());
        let b = d.body[27].clone();
        d.editace.push(Editace::VlozitBod([b.x, b.y, b.z + 1.5]));
        // nový bod mimo zaměření se nehlásí
        d.editace.push(Editace::VlozitBod([d.body[9].x + 1.0, d.body[9].y + 1.0, 305.0]));
        let z = zmeny(&d);
        assert_eq!(z.len(), 1);
        assert_eq!((z[0].cislo.as_str(), z[0].zamereno), ("28", [b.x, b.y, b.z]));
        assert!((z[0].z.unwrap() - b.z - 1.5).abs() < 1e-9);
        // zvednutí celého povrchu není změna bodu
        d.editace.push(Editace::Zvednout(0.3));
        let z = zmeny(&d);
        assert_eq!(z.len(), 1);
        assert!((z[0].zamereno[2] - b.z - 0.3).abs() < 1e-9 && (z[0].z.unwrap() - b.z - 1.8).abs() < 1e-9);
        d.editace.push(z[0].vraceni());
        assert!(zmeny(&d).is_empty());
    }

    #[test]
    fn odebrany_bod_jde_vratit() {
        for vyjmout in [false, true] {
            let mut d = definice();
            let b = d.body[27].clone();
            d.editace.push(if vyjmout { Editace::VyjmoutBod([b.x, b.y]) } else { Editace::OdebratBod([b.x, b.y]) });
            let z = zmeny(&d);
            assert_eq!(z.len(), 1);
            assert_eq!((z[0].z, z[0].vrchol), (None, None));
            d.editace.push(z[0].vraceni());
            assert!(zmeny(&d).is_empty());
            let p = Povrch::z_definice(&d, 0.001).unwrap();
            assert!((p.vyska(b.x, b.y).unwrap() - b.z).abs() < 1e-9);
        }
    }
}
