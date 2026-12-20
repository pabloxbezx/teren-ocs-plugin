//! Nativní trasa a niveleta Open CAD Studia z trasy Terénu: trasa přes
//! `CivilAlignmentCreate` (API 73), každá niveleta jako návrhový profil na ní
//! přes `CivilProfileCreate` (API 74). Trasa Terénu zůstane – je to „editor“,
//! nativní objekty jsou výsledek.

use ocs_plugin_api::host::{CivilAlignmentCurve, CivilProfileCurve, Handle, LayerConfig, TableOperation};
use trasy::geometrie::{tecny, Vrchol};
use trasy::niveleta::{Niveleta, TypOblouku};

use super::objekt::ObjektTrasy;
use crate::lang::tr;
use crate::vykres::Vykres;
use teren::trf;

/// Hladina nativních tras (OCS ji vyžaduje existující).
pub const HLADINA_TRASY: &str = "C-ALIGN";
/// Hladina nativních návrhových profilů.
pub const HLADINA_PROFILU: &str = "C-ALIGN-PROF";

/// Vrcholy (E, N) a oblouky ve vnitřních vrcholech pro `CivilAlignmentCreate`.
/// Vrchol bez oblouku nebo skoro na přímce = `None`, jen poloměr = `Arc`,
/// s přechodnicemi = klotoidy `SpiralCurveSpiral` (i nesouměrné).
pub fn trasa_pro_ocs(vrcholy: &[Vrchol]) -> (Vec<[f64; 2]>, Vec<CivilAlignmentCurve>) {
    let body = vrcholy.iter().map(|v| [v.x, v.y]).collect();
    let oblouky = (1..vrcholy.len().saturating_sub(1))
        .map(|i| {
            let v = vrcholy[i];
            // tecny() vrací nuly i pro vrchol skoro na přímce (oblouk se nekreslí)
            if v.r <= 0.0 || tecny(vrcholy, i) == (0.0, 0.0) {
                CivilAlignmentCurve::None
            } else if v.l1 <= 0.0 && v.l2 <= 0.0 {
                CivilAlignmentCurve::Arc { radius: v.r }
            } else {
                CivilAlignmentCurve::SpiralCurveSpiral { spiral_in: v.l1.max(0.0), radius: v.r, spiral_out: v.l2.max(0.0) }
            }
        })
        .collect();
    (body, oblouky)
}

/// Vnitřní vrcholy (číslované od 1) s přechodnicí jen na jedné straně
/// oblouku – OCS chce u `SpiralCurveSpiral` obě přechodnice.
pub fn jednostranne_prechodnice(vrcholy: &[Vrchol]) -> Vec<usize> {
    (1..vrcholy.len().saturating_sub(1))
        .filter(|&i| {
            let v = vrcholy[i];
            v.r > 0.0 && tecny(vrcholy, i) != (0.0, 0.0) && ((v.l1 > 0.0) != (v.l2 > 0.0))
        })
        .map(|i| i + 1)
        .collect()
}

/// Lomové body (staničení, výška) a zakružovací oblouky pro
/// `CivilProfileCreate`. Souměrná parabola = `Parabola` o délce T1 + T2,
/// nesouměrná = `Asymmetric`, kružnice = `Circular` s poloměrem.
pub fn niveleta_pro_ocs(n: &Niveleta) -> (Vec<[f64; 2]>, Vec<CivilProfileCurve>) {
    let pvis = n.vrcholy.iter().map(|v| [v.s, v.z]).collect();
    let oblouky = n.oblouky();
    let krivky = (1..n.vrcholy.len().saturating_sub(1))
        .map(|k| match oblouky.iter().find(|o| o.vrchol == k) {
            None => CivilProfileCurve::None,
            Some(o) => match o.typ {
                TypOblouku::Parabola => CivilProfileCurve::Parabola { length: o.t1 + o.t2 },
                TypOblouku::Nesoumerny { l1, l2 } => CivilProfileCurve::Asymmetric { before: l1, after: l2 },
                TypOblouku::Kruh => CivilProfileCurve::Circular { radius: o.r },
            },
        })
        .collect();
    (pvis, krivky)
}

fn zajisti_hladinu(v: &mut dyn Vykres, doc: &ocs_plugin_api::host::Document, nazev: &str) {
    if !doc.layers.iter().any(|l| l.name.eq_ignore_ascii_case(nazev)) {
        v.hladina(LayerConfig { name: nazev.into(), ..Default::default() });
    }
}

/// Nativní trasa a nivelety OCS z trasy Terénu, jeden krok Zpět. Vrací
/// zprávu pro příkazový řádek a handle nativní trasy.
pub fn vytvor(v: &mut dyn Vykres, doc: &ocs_plugin_api::host::Document, t: &ObjektTrasy) -> Result<(String, Handle), String> {
    // geometrie musí jít spočítat (oblouky se vejdou) – jinak by OCS trasu
    // odmítlo nebo nakreslilo jinak než Terén
    t.geometrie()?;
    let vrcholy = t.vrcholy();
    let jednostranne = jednostranne_prechodnice(&vrcholy);
    if !jednostranne.is_empty() {
        let seznam = jednostranne.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(", ");
        return Err(trf!(
            "vrchol {}: přechodnice jen na jedné straně oblouku nativní trasa OCS neumí – dejte přechodnici na obě strany, nebo žádnou",
            "vertex {}: a spiral on one side of the curve only is not supported by a native OCS alignment – use spirals on both sides, or none",
            seznam
        ));
    }
    let (vertices, curves) = trasa_pro_ocs(&vrcholy);
    let nivelety: Vec<&Niveleta> = t.def.nivelety.iter().filter(|n| n.vrcholy.len() >= 2).collect();
    let mut vynechane = Vec::new();
    zajisti_hladinu(v, doc, HLADINA_TRASY);
    if !nivelety.is_empty() {
        zajisti_hladinu(v, doc, HLADINA_PROFILU);
    }
    v.zacatek_kroku(tr("Terén: nativní trasa OCS", "Terén: native OCS alignment"));
    let h = v.tabulka(TableOperation::CivilAlignmentCreate {
        name: t.def.jmeno.clone(),
        layer: HLADINA_TRASY.into(),
        start_station: t.def.pocatek,
        vertices,
        first_arc: None,
        curves,
    });
    let h = match h {
        Ok(h) => h,
        Err(e) => {
            v.konec_kroku();
            return Err(e);
        }
    };
    let mut profily = 0;
    for n in nivelety {
        if let Err(e) = n.kontrola() {
            let (vzor, arg) = e.popis();
            let popis = crate::lang::formatuj(crate::lang::tr_tab(vzor), &arg.iter().map(|x| x as &dyn std::fmt::Display).collect::<Vec<_>>());
            vynechane.push(format!("{} ({popis})", n.jmeno));
            continue;
        }
        let (pvis, curves) = niveleta_pro_ocs(n);
        match v.tabulka(TableOperation::CivilProfileCreate { alignment: h, name: n.jmeno.clone(), layer: HLADINA_PROFILU.into(), pvis, curves }) {
            Ok(_) => profily += 1,
            Err(e) => vynechane.push(format!("{} ({e})", n.jmeno)),
        }
    }
    v.konec_kroku();
    let mut z = trf!(
        "nativní trasa OCS „{}“ vytvořena (hladina {}), návrhových profilů: {}",
        "native OCS alignment \"{}\" created (layer {}), design profiles: {}",
        t.def.jmeno,
        HLADINA_TRASY,
        profily
    );
    if !vynechane.is_empty() {
        z = trf!("{} – nepřeneseno: {}", "{} – not transferred: {}", z, vynechane.join(", "));
    }
    Ok((z, h))
}

#[cfg(test)]
mod testy {
    use super::*;
    use trasy::niveleta::VrcholNivelety;

    fn vrchol(x: f64, y: f64, r: f64, l1: f64, l2: f64) -> Vrchol {
        Vrchol { x, y, r, l1, l2 }
    }

    #[test]
    fn trasa_oblouky_podle_vrcholu() {
        let v = [
            vrchol(0.0, 0.0, 0.0, 0.0, 0.0),
            vrchol(100.0, 0.0, 50.0, 0.0, 0.0),
            vrchol(150.0, 80.0, 200.0, 30.0, 40.0),
            vrchol(300.0, 80.0, 0.0, 0.0, 0.0),
            vrchol(400.0, 80.0, 100.0, 0.0, 0.0), // na přímce – bez oblouku
            vrchol(500.0, 80.0, 0.0, 0.0, 0.0),
        ];
        let (b, k) = trasa_pro_ocs(&v);
        assert_eq!(b.len(), 6);
        assert_eq!(k.len(), 4, "o dva méně než vrcholů");
        assert_eq!(k[0], CivilAlignmentCurve::Arc { radius: 50.0 });
        assert_eq!(k[1], CivilAlignmentCurve::SpiralCurveSpiral { spiral_in: 30.0, radius: 200.0, spiral_out: 40.0 });
        assert_eq!(k[2], CivilAlignmentCurve::None);
        assert_eq!(k[3], CivilAlignmentCurve::None);
        assert_eq!(b[2], [150.0, 80.0]);
    }

    #[test]
    fn jednostranna_prechodnice_se_hlasi() {
        let v = [
            vrchol(0.0, 0.0, 0.0, 0.0, 0.0),
            vrchol(100.0, 0.0, 200.0, 30.0, 0.0),
            vrchol(150.0, 80.0, 200.0, 30.0, 30.0),
            vrchol(300.0, 80.0, 0.0, 0.0, 0.0),
        ];
        assert_eq!(jednostranne_prechodnice(&v), vec![2]);
    }

    #[test]
    fn niveleta_typy_oblouku() {
        let mut v = vec![
            VrcholNivelety::new(0.0, 100.0, 0.0),
            VrcholNivelety::new(100.0, 102.0, 2000.0),
            VrcholNivelety::new(200.0, 101.0, 1500.0),
            VrcholNivelety::new(300.0, 103.0, 0.0),
            VrcholNivelety::new(400.0, 104.0, 0.0),
            VrcholNivelety::new(500.0, 102.0, 0.0),
        ];
        v[2].typ = TypOblouku::Kruh;
        v[3].typ = TypOblouku::Nesoumerny { l1: 10.0, l2: 20.0 };
        v[3].r = 1.0;
        let n = Niveleta::nova("N1", "Niveleta 1", v);
        let (p, k) = niveleta_pro_ocs(&n);
        assert_eq!(p.len(), 6);
        assert_eq!(p[1], [100.0, 102.0]);
        assert_eq!(k.len(), 4);
        // sklony 20 ‰ → −10 ‰: Δi = 0,03, L = R·Δi = 60 m
        match k[0] {
            CivilProfileCurve::Parabola { length } => assert!((length - 60.0).abs() < 1e-9, "{length}"),
            o => panic!("{o:?}"),
        }
        assert_eq!(k[1], CivilProfileCurve::Circular { radius: 1500.0 });
        assert_eq!(k[2], CivilProfileCurve::Asymmetric { before: 10.0, after: 20.0 });
        assert_eq!(k[3], CivilProfileCurve::None);
    }
}
