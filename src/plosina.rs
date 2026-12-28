//! Plošina nebo jáma ve svahovaném terénu: vodorovná plocha daná obrysem
//! a výškou, svahy 1:n až k terénu, výkop a násyp.
//!
//! Výška návrhu ve vzdálenosti `d` od obrysu je terén oříznutý do pásu
//! `z − d/n_násyp … z + d/n_výkop`. Pata svahu je místo, kde ořez přestane
//! působit; hledá se přesně na paprscích kolmých k obrysu.

use crate::lang::tr;
use crate::povrch::{Definice, Povrch};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Svahy {
    /// Sklon svahu výkopu 1:n.
    pub vykop: f64,
    /// Sklon svahu násypu 1:n.
    pub nasyp: f64,
}

impl Default for Svahy {
    fn default() -> Self {
        Self { vykop: 1.5, nasyp: 2.0 }
    }
}

#[derive(Clone, Debug)]
pub struct Plosina {
    pub z: f64,
    /// Hrana plošiny (uzavřená, bez opakování prvního bodu).
    pub hrana: Vec<[f64; 3]>,
    /// Pata svahů na terénu (uzavřená, bez opakování prvního bodu).
    pub pata: Vec<[f64; 3]>,
    /// Hrany mezi svahy (nároží a úžlabí).
    pub narozi: Vec<[[f64; 3]; 2]>,
    /// Hotový povrch plošiny se svahy.
    pub povrch: Povrch,
    /// Svah někde nedosáhl terénu a končí na jeho okraji.
    pub mimo_teren: bool,
    pub vykop: f64,
    pub nasyp: f64,
}

/// Dvojnásobek plochy se znaménkem (kladná proti směru hodin).
fn plocha2(p: &[[f64; 2]]) -> f64 {
    let o = p[0];
    (0..p.len())
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            (a[0] - o[0]) * (b[1] - o[1]) - (b[0] - o[0]) * (a[1] - o[1])
        })
        .sum()
}

pub fn plocha(p: &[[f64; 2]]) -> f64 {
    if p.len() < 3 { 0.0 } else { plocha2(p).abs() / 2.0 }
}

pub fn uvnitr(p: &[[f64; 2]], q: [f64; 2]) -> bool {
    let mut v = false;
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        if (a[1] > q[1]) != (b[1] > q[1]) && q[0] < a[0] + (b[0] - a[0]) * (q[1] - a[1]) / (b[1] - a[1]) {
            v = !v;
        }
    }
    v
}

fn vzdalenost(p: &[[f64; 2]], q: [f64; 2]) -> f64 {
    (0..p.len())
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let k = (((q[0] - a[0]) * dx + (q[1] - a[1]) * dy) / (dx * dx + dy * dy).max(1e-18)).clamp(0.0, 1.0);
            (a[0] + k * dx - q[0]).hypot(a[1] + k * dy - q[1])
        })
        .fold(f64::MAX, f64::min)
}

/// Kříží se strany obrysu?
fn krizi_se(p: &[[f64; 2]]) -> bool {
    let o = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let n = p.len();
    (0..n).any(|i| {
        (i + 2..n).filter(|&j| (j + 1) % n != i).any(|j| {
            let (a, b, c, d) = (p[i], p[i + 1], p[j], p[(j + 1) % n]);
            o(a, b, c) * o(a, b, d) < 0.0 && o(c, d, a) * o(c, d, b) < 0.0
        })
    })
}

/// Obrys proti směru hodin bez bodů ležících na sobě.
fn uprav_obrys(obrys: &[[f64; 2]]) -> Result<Vec<[f64; 2]>, &'static str> {
    let mut p: Vec<[f64; 2]> = Vec::new();
    for q in obrys {
        if p.last().is_none_or(|l| (l[0] - q[0]).hypot(l[1] - q[1]) > 0.01) {
            p.push(*q);
        }
    }
    while p.len() > 1 && (p[0][0] - p[p.len() - 1][0]).hypot(p[0][1] - p[p.len() - 1][1]) <= 0.01 {
        p.pop();
    }
    if p.len() < 3 || plocha(&p) < 0.01 {
        return Err(tr("obrys potřebuje aspoň tři body", "the outline needs at least three points"));
    }
    if krizi_se(&p) {
        return Err(tr("obrys se kříží", "the outline crosses itself"));
    }
    if plocha2(&p) < 0.0 {
        p.reverse();
    }
    Ok(p)
}

/// Průměrná výška terénu podél obrysu – výchozí výška plošiny.
pub fn stredni_vyska(teren: &Povrch, obrys: &[[f64; 2]]) -> Option<f64> {
    let (mut soucet, mut delka) = (0.0, 0.0);
    for i in 0..obrys.len() {
        for u in teren.rez(obrys[i], obrys[(i + 1) % obrys.len()]) {
            let d = u[1][0] - u[0][0];
            soucet += d * (u[0][1] + u[1][1]) / 2.0;
            delka += d;
        }
    }
    (delka > 0.0).then(|| soucet / delka)
}

/// Kde paprsek z bodu `p` ve směru `s` protne terén, když svah klesá nebo
/// stoupá o 1 na `n` vodorovně. Vrací vzdálenost, výšku a zda jde o průsečík
/// (`false` = konec terénu).
fn pata_paprsku(teren: &Povrch, p: [f64; 2], s: [f64; 2], z: f64, z_teren: f64, n: f64, dosah: f64) -> (f64, f64, bool) {
    let zn = if z_teren > z { 1.0 } else { -1.0 };
    if (z_teren - z).abs() < 1e-6 {
        return (0.0, z, true);
    }
    let mut konec = (0.0, z_teren);
    for u in teren.rez(p, [p[0] + s[0] * dosah, p[1] + s[1] * dosah]) {
        if u[0][0] > konec.0 + 1e-3 {
            break; // mezera – terén tu končí
        }
        // rozdíl terén − svah ve směru znaménka: na začátku kladný
        let r = |q: [f64; 2]| zn * (q[1] - (z + zn * q[0] / n));
        let (r0, r1) = (r(u[0]), r(u[1]));
        if r1 <= 0.0 {
            let k = if r0 - r1 > 1e-15 { (r0 / (r0 - r1)).clamp(0.0, 1.0) } else { 0.0 };
            return (u[0][0] + (u[1][0] - u[0][0]) * k, u[0][1] + (u[1][1] - u[0][1]) * k, true);
        }
        konec = (u[1][0], u[1][1]);
    }
    (konec.0, konec.1, false)
}

/// Vypustí body, které leží na přímce mezi sousedy (3D odchylka do `tol`).
fn zjednodus(p: &[[f64; 3]], pevne: &[bool], tol: f64) -> Vec<[f64; 3]> {
    let mut out: Vec<[f64; 3]> = Vec::new();
    let mut i = 0;
    while i < p.len() {
        out.push(p[i]);
        let mut j = i + 1;
        while j + 1 < p.len() && !pevne[j] {
            let (a, b) = (p[i], p[j + 1]);
            let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let l2 = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).max(1e-18);
            let rovne = p[i + 1..=j].iter().all(|q| {
                let e = [q[0] - a[0], q[1] - a[1], q[2] - a[2]];
                let k = (e[0] * d[0] + e[1] * d[1] + e[2] * d[2]) / l2;
                let o = [e[0] - k * d[0], e[1] - k * d[1], e[2] - k * d[2]];
                (o[0] * o[0] + o[1] * o[1] + o[2] * o[2]).sqrt() <= tol
            });
            if !rovne || j - i > 60 {
                break;
            }
            j += 1;
        }
        i = j;
    }
    out
}

impl Plosina {
    pub fn nova(teren: &Povrch, obrys: &[[f64; 2]], z: f64, svahy: Svahy) -> Result<Self, &'static str> {
        let o = uprav_obrys(obrys)?;
        if !(svahy.vykop.is_finite() && svahy.nasyp.is_finite()) || svahy.vykop < 0.05 || svahy.nasyp < 0.05 || !z.is_finite() {
            return Err(tr("sklon svahu musí být aspoň 1:0,05", "the slope must be at least 1:0.05"));
        }
        let mimo = || tr("obrys vede mimo povrch", "the outline runs outside the surface");
        let n = o.len();
        let obvod: f64 = (0..n).map(|i| (o[(i + 1) % n][0] - o[i][0]).hypot(o[(i + 1) % n][1] - o[i][1])).sum();
        let krok = (obvod / 160.0).clamp(0.5, 10.0);
        // nejdelší možný svah podle rozsahu výšek terénu
        let (lo, hi) = teren.vrcholy.iter().fold((z, z), |a, v| (a.0.min(v.z), a.1.max(v.z)));
        let dosah = ((z - lo) * svahy.nasyp).max((hi - z) * svahy.vykop) + 1.0;

        let teren = &okoli(teren, &o, dosah);

        // paprsky po obrysu: bod hrany, směr, násobek sklonu, pevný bod
        struct Paprsek {
            p: [f64; 2],
            smer: [f64; 2],
            /// Vzdálenost od obrysu na jednotku paprsku (v úžlabí < 1).
            k: f64,
            roh: bool,
        }
        let mut paprsky: Vec<Paprsek> = Vec::new();
        let mut hrana: Vec<[f64; 3]> = Vec::new();
        for i in 0..n {
            let (pred, a, b) = (o[(i + n - 1) % n], o[i], o[(i + 1) % n]);
            let smer = |p: [f64; 2], q: [f64; 2]| {
                let l = (q[0] - p[0]).hypot(q[1] - p[1]);
                [(q[0] - p[0]) / l, (q[1] - p[1]) / l]
            };
            let (u0, u1) = (smer(pred, a), smer(a, b));
            // vnější normály (obrys jde proti směru hodin)
            let (n0, n1) = ([u0[1], -u0[0]], [u1[1], -u1[0]]);
            let uhel = (u0[0] * u1[1] - u0[1] * u1[0]).atan2(u0[0] * u1[0] + u0[1] * u1[1]);
            hrana.push([a[0], a[1], z]);
            if uhel > 0.0 {
                // vnější roh: svah ho obejde kuželem
                let dilu = (uhel / 10f64.to_radians()).ceil() as usize;
                for j in 0..=dilu {
                    let t = uhel * j as f64 / dilu as f64;
                    paprsky.push(Paprsek { p: a, smer: [n0[0] * t.cos() - n0[1] * t.sin(), n0[0] * t.sin() + n0[1] * t.cos()], k: 1.0, roh: j == 0 || j == dilu });
                }
            } else {
                // vnitřní roh: svahy se potkají v úžlabí na ose rohu
                let (sx, sy) = (n0[0] + n1[0], n0[1] + n1[1]);
                let l = sx.hypot(sy);
                if l > 1e-6 {
                    let s = [sx / l, sy / l];
                    paprsky.push(Paprsek { p: a, smer: s, k: s[0] * n1[0] + s[1] * n1[1], roh: uhel < -0.01 });
                }
            }
            // body na straně: pravidelně a v místech, kde terén protíná plošinu
            let l = (b[0] - a[0]).hypot(b[1] - a[1]);
            let dilu = (l / krok).ceil() as usize;
            let mut s: Vec<(f64, bool)> = (1..dilu).map(|j| (l * j as f64 / dilu as f64, false)).collect();
            for v in teren.rez(a, b) {
                let (d0, d1) = (v[0][1] - z, v[1][1] - z);
                if d0 * d1 < 0.0 {
                    s.push((v[0][0] + (v[1][0] - v[0][0]) * d0 / (d0 - d1), true));
                }
            }
            s.sort_by(|p, q| p.0.total_cmp(&q.0));
            for (t, prechod) in s.into_iter().filter(|s| s.0 > 1e-3 && s.0 < l - 1e-3) {
                let p = [a[0] + u1[0] * t, a[1] + u1[1] * t];
                if prechod {
                    hrana.push([p[0], p[1], z]);
                }
                paprsky.push(Paprsek { p, smer: n1, k: 1.0, roh: prechod });
            }
        }

        let (mut pata, mut pevne, mut narozi) = (Vec::<[f64; 3]>::new(), Vec::new(), Vec::new());
        let mut mimo_teren = false;
        for r in &paprsky {
            let zt = teren.vyska(r.p[0], r.p[1]).ok_or_else(mimo)?;
            let sklon = if zt > z { svahy.vykop } else { svahy.nasyp } / r.k;
            let (d, zp, na_terenu) = pata_paprsku(teren, r.p, r.smer, z, zt, sklon, dosah / r.k);
            let q = [r.p[0] + r.smer[0] * d, r.p[1] + r.smer[1] * d];
            // blíž je jiná strana obrysu – sem svah z tohoto místa nedosáhne
            if vzdalenost(&o, [q[0], q[1]]) < d * r.k - 1e-3 - 1e-6 * d {
                continue;
            }
            mimo_teren |= !na_terenu;
            let q = [q[0], q[1], zp];
            if r.roh && d > 0.05 {
                narozi.push([[r.p[0], r.p[1], z], q]);
            }
            if pata.last().is_none_or(|l| (l[0] - q[0]).hypot(l[1] - q[1]) > 2e-3) {
                pata.push(q);
                pevne.push(r.roh);
            }
        }
        while pata.len() > 1 && (pata[0][0] - pata[pata.len() - 1][0]).hypot(pata[0][1] - pata[pata.len() - 1][1]) <= 2e-3 {
            pata.pop();
            pevne.pop();
        }
        if pata.len() < 3 {
            return Err(mimo());
        }
        let pata = zjednodus(&pata, &pevne, 0.01);
        let povrch = postav(&hrana, &pata, &narozi)?;
        let (vykop, nasyp) = objemy(teren, &o, &pata, z, svahy);
        Ok(Self { z, hrana, pata, narozi, povrch, mimo_teren, vykop, nasyp })
    }
}

/// Jen trojúhelníky, kam svahy mohou dosáhnout – ostatní by výpočet brzdily.
fn okoli(teren: &Povrch, o: &[[f64; 2]], dosah: f64) -> Povrch {
    let m = |k: usize, p: f64| (o.iter().map(|q| q[k]).fold(f64::MAX, f64::min) - p - dosah, o.iter().map(|q| q[k]).fold(f64::MIN, f64::max) - p + dosah);
    let (x, y) = (m(0, teren.pocatek.0), m(1, teren.pocatek.1));
    let trojuhelniky = teren
        .trojuhelniky
        .iter()
        .filter(|t| {
            let v = t.map(|i| teren.vrcholy[i]);
            !(v.iter().all(|v| v.x < x.0) || v.iter().all(|v| v.x > x.1) || v.iter().all(|v| v.y < y.0) || v.iter().all(|v| v.y > y.1))
        })
        .copied()
        .collect();
    Povrch {
        pocatek: teren.pocatek,
        vrcholy: teren.vrcholy.clone(),
        trojuhelniky,
        povinne_hrany: Default::default(),
        duplicity: Vec::new(),
        odstraneno_dlouhych: 0,
        hlaseni: Default::default(),
    }
}

/// Povrch z hrany plošiny, paty svahů a nároží. Tatáž data se zapisují do výkresu.
pub fn postav(hrana: &[[f64; 3]], pata: &[[f64; 3]], narozi: &[[[f64; 3]; 2]]) -> Result<Povrch, &'static str> {
    let uzavri = |p: &[[f64; 3]]| p.iter().chain(p.first()).copied().collect::<Vec<_>>();
    let def = Definice {
        spojnice: [uzavri(hrana), uzavri(pata)].into_iter().chain(narozi.iter().map(|n| n.to_vec())).collect(),
        hranice: vec![pata.iter().map(|q| [q[0], q[1]]).collect()],
        ..Default::default()
    };
    Povrch::z_definice(&def, 0.001).map_err(|_| tr("svahy se nepodařilo sestavit", "the slopes could not be built"))
}

/// Výkop a násyp [m³]: terén a návrh porovnané v síti 240 × 240 sloupců.
fn objemy(teren: &Povrch, obrys: &[[f64; 2]], pata: &[[f64; 3]], z: f64, svahy: Svahy) -> (f64, f64) {
    const N: usize = 240;
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for q in pata.iter().map(|q| [q[0], q[1]]).chain(obrys.iter().copied()) {
        x0 = x0.min(q[0]);
        x1 = x1.max(q[0]);
        y0 = y0.min(q[1]);
        y1 = y1.max(q[1]);
    }
    let (kx, ky) = ((x1 - x0) / N as f64, (y1 - y0) / N as f64);
    if kx <= 0.0 || ky <= 0.0 {
        return (0.0, 0.0);
    }
    let mut vyska = vec![f64::NAN; N * N];
    for t in &teren.trojuhelniky {
        let [a, b, c] = t.map(|i| {
            let v = teren.vrcholy[i];
            // v jednotkách sítě, střed sloupce má celé číslo
            [(v.x + teren.pocatek.0 - x0) / kx - 0.5, (v.y + teren.pocatek.1 - y0) / ky - 0.5, v.z]
        });
        let rozsah = |k: usize| {
            let (lo, hi) = (a[k].min(b[k]).min(c[k]), a[k].max(b[k]).max(c[k]));
            (lo.ceil().max(0.0) as usize, hi.floor().min(N as f64 - 1.0))
        };
        let ((i0, i1), (j0, j1)) = (rozsah(0), rozsah(1));
        let det = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
        if i1 < 0.0 || j1 < 0.0 || det.abs() < 1e-12 {
            continue;
        }
        for j in j0..=j1 as usize {
            for i in i0..=i1 as usize {
                let (x, y) = (i as f64 - c[0], j as f64 - c[1]);
                let l1 = ((b[1] - c[1]) * x + (c[0] - b[0]) * y) / det;
                let l2 = ((c[1] - a[1]) * x + (a[0] - c[0]) * y) / det;
                if l1 >= -1e-9 && l2 >= -1e-9 && l1 + l2 <= 1.0 + 1e-9 {
                    vyska[j * N + i] = l1 * a[2] + l2 * b[2] + (1.0 - l1 - l2) * c[2];
                }
            }
        }
    }
    let (mut vykop, mut nasyp) = (0.0, 0.0);
    let hranice: Vec<[f64; 2]> = pata.iter().map(|q| [q[0], q[1]]).collect();
    for j in 0..N {
        for i in 0..N {
            let zt = vyska[j * N + i];
            if zt.is_nan() {
                continue;
            }
            let q = [x0 + (i as f64 + 0.5) * kx, y0 + (j as f64 + 0.5) * ky];
            let v_obrysu = uvnitr(obrys, q);
            if !v_obrysu && !uvnitr(&hranice, q) {
                continue;
            }
            let d = if v_obrysu { 0.0 } else { vzdalenost(obrys, q) };
            let r = zt.clamp(z - d / svahy.nasyp, z + d / svahy.vykop) - zt;
            if r > 0.0 { nasyp += r } else { vykop -= r }
        }
    }
    (vykop * kx * ky, nasyp * kx * ky)
}

/// Výška, při které se výkop rovná násypu.
pub fn vyrovnana_vyska(teren: &Povrch, obrys: &[[f64; 2]], svahy: Svahy) -> Option<f64> {
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for i in 0..obrys.len() {
        for u in teren.rez(obrys[i], obrys[(i + 1) % obrys.len()]).iter().flatten() {
            lo = lo.min(u[1]);
            hi = hi.max(u[1]);
        }
    }
    // uvnitř obrysu může být terén výš i níž než na jeho stranách
    for i in 0..teren.vrcholy.len() {
        let g = teren.globalni(i);
        if uvnitr(obrys, [g.0, g.1]) {
            lo = lo.min(g.2);
            hi = hi.max(g.2);
        }
    }
    if lo > hi {
        return None;
    }
    for _ in 0..24 {
        let z = (lo + hi) / 2.0;
        let p = Plosina::nova(teren, obrys, z, svahy).ok()?;
        if p.nasyp > p.vykop {
            hi = z;
        } else {
            lo = z;
        }
        if hi - lo < 0.002 {
            break;
        }
    }
    Some((lo + hi) / 2.0)
}

#[cfg(test)]
mod testy {
    use super::*;
    use crate::body::Bod;

    const X: f64 = -823_000.0;
    const Y: f64 = -1_070_000.0;

    fn teren(f: impl Fn(f64, f64) -> f64) -> Povrch {
        let mut d = Definice::default();
        for i in 0..41 {
            for j in 0..41 {
                let (x, y) = (i as f64 * 5.0 + 0.7 * ((i * 7 + j * 3) as f64).sin(), j as f64 * 5.0 + 0.7 * ((i * 5 + j * 11) as f64).cos());
                d.body.push(Bod { cislo: String::new(), x: X + x, y: Y + y, z: f(x, y), popis: String::new() });
            }
        }
        Povrch::z_definice(&d, 0.001).unwrap()
    }

    fn obrys(b: &[(f64, f64)]) -> Vec<[f64; 2]> {
        b.iter().map(|b| [X + b.0, Y + b.1]).collect()
    }

    fn blizko(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol * b.abs().max(1.0), "{a} != {b}");
    }

    #[test]
    fn nasyp_na_rovine_ma_objem_komoleho_telesa() {
        let t = teren(|_, _| 300.0);
        let o = obrys(&[(80.0, 80.0), (120.0, 80.0), (120.0, 110.0), (80.0, 110.0)]);
        let (h, n) = (3.0, 2.0);
        let p = Plosina::nova(&t, &o, 300.0 + h, Svahy { vykop: 1.0, nasyp: n }).unwrap();
        // hranol + svahy podél obvodu + kužely v rozích
        let v = 1200.0 * h + 140.0 * n * h * h / 2.0 + std::f64::consts::PI * n * n * h * h * h / 3.0;
        blizko(p.nasyp, v, 0.005);
        assert_eq!(p.vykop, 0.0);
        assert!(!p.mimo_teren);
        for q in &p.pata {
            blizko(vzdalenost(&o, [q[0], q[1]]), h * n, 0.001);
            assert!((q[2] - 300.0).abs() < 1e-6);
        }
        // plocha povrchu v půdorysu sedí s patou
        blizko(p.povrch.statistika().plocha_2d, 1200.0 + 140.0 * 6.0 + std::f64::consts::PI * 36.0, 0.005);
        // opačně: jáma se sklonem výkopu
        let j = Plosina::nova(&t, &o, 300.0 - h, Svahy { vykop: n, nasyp: 1.0 }).unwrap();
        blizko(j.vykop, v, 0.005);
        assert_eq!(j.nasyp, 0.0);
    }

    #[test]
    fn ve_svahu_je_vykop_i_nasyp_a_pata_lezi_na_terenu() {
        let t = teren(|x, _| 300.0 + 0.1 * x);
        let o = obrys(&[(80.0, 80.0), (120.0, 80.0), (120.0, 110.0), (80.0, 110.0)]);
        let s = Svahy { vykop: 1.5, nasyp: 2.0 };
        let p = Plosina::nova(&t, &o, 310.0, s).unwrap();
        assert!(p.vykop > 100.0 && p.nasyp > 100.0);
        assert_eq!(p.hrana.len(), 6, "na dvou stranách přechod výkopu do násypu");
        for q in &p.pata {
            blizko(t.vyska(q[0], q[1]).unwrap(), q[2], 1e-5);
            let d = vzdalenost(&o, [q[0], q[1]]);
            let cekam = if q[2] > 310.0 { 310.0 + d / s.vykop } else { 310.0 - d / s.nasyp };
            assert!((cekam - q[2]).abs() < 0.03, "{cekam} {}", q[2]);
        }
        // hotový povrch má stejné výšky jako předpis svahů
        let mut n = 0;
        for i in 0..60 {
            for j in 0..60 {
                let q = [X + 70.0 + i as f64, Y + 65.0 + j as f64];
                let Some(z) = p.povrch.vyska(q[0], q[1]) else { continue };
                let d = if uvnitr(&o, q) { 0.0 } else { vzdalenost(&o, q) };
                let zt = t.vyska(q[0], q[1]).unwrap();
                assert!((z - zt.clamp(310.0 - d / s.nasyp, 310.0 + d / s.vykop)).abs() < 0.12, "{q:?} {z}");
                n += 1;
            }
        }
        assert!(n > 1200);
        // rozdíl objemů odpovídá rozdílu povrchů
        let z = vyrovnana_vyska(&t, &o, s).unwrap();
        let v = Plosina::nova(&t, &o, z, s).unwrap();
        blizko(v.vykop, v.nasyp, 0.02);
    }

    #[test]
    fn vnitrni_roh_ma_uzlabi() {
        let t = teren(|_, _| 300.0);
        // písmeno L, zadané po směru hodin
        let mut b = vec![(70.0, 70.0), (120.0, 70.0), (120.0, 90.0), (90.0, 90.0), (90.0, 120.0), (70.0, 120.0)];
        b.reverse();
        let o = obrys(&b);
        let p = Plosina::nova(&t, &o, 304.0, Svahy::default()).unwrap();
        let roh = [X + 90.0 + 8.0, Y + 90.0 + 8.0];
        assert!(p.pata.iter().any(|q| (q[0] - roh[0]).hypot(q[1] - roh[1]) < 0.02), "pata úžlabí");
        for q in &p.pata {
            assert!((vzdalenost(&o, [q[0], q[1]]) - 8.0).abs() < 0.02);
        }
        assert!((p.povrch.vyska(X + 94.0, Y + 94.0).unwrap() - 302.0).abs() < 0.02);
        // plocha: L + pásy + 5 kuželů, v úžlabí se pásy překrývají o 8 × 8
        let cekam = 1600.0 + 200.0 * 8.0 + 5.0 / 4.0 * std::f64::consts::PI * 64.0 - 64.0;
        blizko(p.povrch.statistika().plocha_2d, cekam, 0.005);
    }

    #[test]
    #[ignore = "měření, spouštět ručně"]
    fn mereni_plosiny() {
        let mut d = Definice::default();
        for i in 0..141 {
            for j in 0..141 {
                let (x, y) = (i as f64 * 5.0 + 0.7 * ((i * 7 + j * 3) as f64).sin(), j as f64 * 5.0 + 0.7 * ((i * 5 + j * 11) as f64).cos());
                d.body.push(Bod { cislo: String::new(), x: X + x, y: Y + y, z: 300.0 + 3.0 * (x / 23.0).sin() + 2.0 * (y / 17.0).cos(), popis: String::new() });
            }
        }
        let t = Povrch::z_definice(&d, 0.001).unwrap();
        let o = obrys(&[(300.0, 300.0), (360.0, 310.0), (350.0, 350.0), (305.0, 345.0)]);
        let c = std::time::Instant::now();
        for k in 0..20 {
            Plosina::nova(&t, &o, 298.0 + 0.2 * k as f64, Svahy::default()).unwrap();
        }
        println!("plošina: {:.1} ms", c.elapsed().as_secs_f64() * 50.0);
        let c = std::time::Instant::now();
        vyrovnana_vyska(&t, &o, Svahy::default()).unwrap();
        println!("vyrovnání: {:.0} ms", c.elapsed().as_secs_f64() * 1000.0);
    }

    #[test]
    fn chybne_vstupy_a_konec_terenu() {
        let t = teren(|_, _| 300.0);
        let s = Svahy::default();
        assert!(Plosina::nova(&t, &obrys(&[(80.0, 80.0), (90.0, 80.0)]), 301.0, s).is_err());
        assert!(Plosina::nova(&t, &obrys(&[(80.0, 80.0), (120.0, 110.0), (120.0, 80.0), (80.0, 110.0)]), 301.0, s).is_err(), "kříží se");
        assert!(Plosina::nova(&t, &obrys(&[(-50.0, 80.0), (120.0, 80.0), (120.0, 110.0)]), 301.0, s).is_err(), "mimo povrch");
        let p = Plosina::nova(&t, &obrys(&[(10.0, 80.0), (50.0, 80.0), (50.0, 110.0), (10.0, 110.0)]), 310.0, s).unwrap();
        assert!(p.mimo_teren);
    }

    #[test]
    fn clenity_teren_nahodne() {
        let t = teren(|x, y| 300.0 + 3.0 * (x / 23.0).sin() + 2.0 * (y / 17.0).cos() + 0.03 * x);
        let s = Svahy { vykop: 1.0, nasyp: 1.5 };
        for k in 0..12 {
            let r = |i: usize| ((k * 37 + i * 91) as f64 * 1.37).sin();
            let (cx, cy) = (100.0 + 25.0 * r(1), 100.0 + 25.0 * r(2));
            let rohu = 3 + k % 5;
            let b: Vec<(f64, f64)> = (0..rohu)
                .map(|i| {
                    let (u, q) = (i as f64 / rohu as f64 * std::f64::consts::TAU, 15.0 + 7.0 * r(i + 5));
                    (cx + q * u.cos(), cy + q * u.sin())
                })
                .collect();
            let o = obrys(&b);
            let z = stredni_vyska(&t, &o).unwrap() + 2.0 * r(4);
            let p = Plosina::nova(&t, &o, z, s).unwrap_or_else(|e| panic!("{k}: {e}"));
            assert!(p.povrch.hlaseni.krizeni_spojnic.is_empty(), "{k}: {:?}", p.povrch.hlaseni.krizeni_spojnic);
            let pata: Vec<[f64; 2]> = p.pata.iter().map(|q| [q[0], q[1]]).collect();
            blizko(p.povrch.statistika().plocha_2d, plocha(&pata), 0.002);
            // objem z hotového povrchu proti objemu ze svahů
            let (mut v, mut sit) = (0.0, 0.0);
            for i in 0..30 {
                for j in 0..30 {
                    let q = [X + cx - 45.0 + 3.0 * i as f64, Y + cy - 45.0 + 3.0 * j as f64];
                    if let (Some(a), Some(b)) = (p.povrch.vyska(q[0], q[1]), t.vyska(q[0], q[1])) {
                        v += (a - b) * 9.0;
                        sit += (a - b).abs() * 9.0;
                    }
                }
            }
            assert!((v - (p.nasyp - p.vykop)).abs() < 0.03 * sit + 5.0, "{k}: {v} {} {sit}", p.nasyp - p.vykop);
        }
    }
}
