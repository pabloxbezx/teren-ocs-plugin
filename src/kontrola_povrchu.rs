//! Kontrola hotového povrchu: najde podezřelá místa a ke každému navrhne opravu.
//!
//! Oprava jsou běžné úpravy povrchu ([`Editace`]), takže ji jde vrátit i zapsat
//! do výkresu stejně jako ruční úpravu.

use crate::kontrola::ocekavana_vyska;
use crate::povrch::{Editace, Povrch};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DruhNalezu {
    /// Výška bodu výrazně vybočuje z okolí.
    Bod,
    /// Hrana vede napříč hřbetem nebo údolím – druhá úhlopříčka sedí lépe.
    Hrana,
    /// Vodorovné trojúhelníky mezi body stejné výšky (typicky z vrstevnic).
    Ploche,
    /// Dlouhé trojúhelníky na okraji, které spojují body, mezi nimiž se neměřilo.
    Okraj,
}

#[derive(Debug, Clone)]
pub struct Nalez {
    pub druh: DruhNalezu,
    /// Místo nálezu (globální souřadnice a výška).
    pub poloha: [f64; 3],
    /// Bod: odchylka výšky; hrana: rozdíl výšek obou úhlopříček; okraj: nejdelší strana [m].
    pub velikost: f64,
    /// Kolika trojúhelníků se nález týká (u bodu 1).
    pub pocet: usize,
    /// Úpravy, které nález opraví (v tomto pořadí).
    pub opravy: Vec<Editace>,
}

impl Nalez {
    /// Stálý klíč nálezu – pod ním se pamatují přeskočené nálezy.
    pub fn klic(&self) -> String {
        let d = match self.druh {
            DruhNalezu::Bod => "B",
            DruhNalezu::Hrana => "H",
            DruhNalezu::Ploche => return "P".into(),
            DruhNalezu::Okraj => return "O".into(),
        };
        format!("{d}{:.2};{:.2}", self.poloha[0], self.poloha[1])
    }
}

#[derive(Debug, Clone, Copy)]
pub struct NastaveniKontroly {
    /// Nejmenší hlášená odchylka výšky bodu [m].
    pub prah_bodu: f64,
    /// Nejmenší hlášený rozdíl výšek obou úhlopříček [m].
    pub prah_hrany: f64,
    /// Okrajová strana delší než tolikanásobek běžné hrany je podezřelá.
    pub nasobek_okraje: f64,
}

impl Default for NastaveniKontroly {
    fn default() -> Self {
        Self { prah_bodu: 0.5, prah_hrany: 0.3, nasobek_okraje: 5.0 }
    }
}

type Hrana = (usize, usize);

fn hrana(a: usize, b: usize) -> Hrana {
    (a.min(b), a.max(b))
}

fn hrany(t: &[usize; 3]) -> [Hrana; 3] {
    [hrana(t[0], t[1]), hrana(t[1], t[2]), hrana(t[2], t[0])]
}

fn sousede(p: &Povrch) -> HashMap<Hrana, Vec<usize>> {
    let mut m: HashMap<Hrana, Vec<usize>> = HashMap::with_capacity(p.trojuhelniky.len() * 2);
    for (i, t) in p.trojuhelniky.iter().enumerate() {
        for h in hrany(t) {
            m.entry(h).or_default().push(i);
        }
    }
    m
}

fn delka(p: &Povrch, (a, b): Hrana) -> f64 {
    (p.vrcholy[a].x - p.vrcholy[b].x).hypot(p.vrcholy[a].y - p.vrcholy[b].y)
}

fn glob2(p: &Povrch, i: usize) -> [f64; 2] {
    let (x, y, _) = p.globalni(i);
    [x, y]
}

fn orient(p: &Povrch, a: usize, b: usize, c: usize) -> f64 {
    let (a, b, c) = (&p.vrcholy[a], &p.vrcholy[b], &p.vrcholy[c]);
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

/// Protilehlý vrchol trojúhelníku vůči hraně.
fn proti(t: &[usize; 3], h: Hrana) -> usize {
    t.iter().copied().find(|&v| v != h.0 && v != h.1).unwrap_or(t[0])
}

/// Druhá úhlopříčka, pokud hranu jde otočit (s rezervou proti úzkým trojúhelníkům).
fn uhlopricka(p: &Povrch, h: Hrana, t1: &[usize; 3], t2: &[usize; 3]) -> Option<Hrana> {
    let (c, d) = (proti(t1, h), proti(t2, h));
    let (o1, o2) = (orient(p, c, d, h.0), orient(p, c, d, h.1));
    let l = delka(p, hrana(c, d));
    // oba konce hrany musí ležet na opačných stranách a ne těsně u úhlopříčky
    (o1 * o2 < 0.0 && o1.abs().min(o2.abs()) > 0.02 * l * l).then_some(hrana(c, d))
}

fn normala(p: &Povrch, a: usize, b: usize, c: usize) -> [f64; 3] {
    let [a, b, c] = [a, b, c].map(|i| &p.vrcholy[i]);
    let u = [b.x - a.x, b.y - a.y, b.z - a.z];
    let v = [c.x - a.x, c.y - a.y, c.z - a.z];
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12) * n[2].signum();
    n.map(|x| x / l)
}

fn uhel(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0).acos()
}

/// Výšky obou úhlopříček v místě, kde se v půdorysu kříží.
fn vysky_krizeni(p: &Povrch, h: Hrana, u: Hrana) -> ([f64; 2], f64, f64) {
    let (o1, o2) = (orient(p, u.0, u.1, h.0).abs(), orient(p, u.0, u.1, h.1).abs());
    let s = o1 / (o1 + o2);
    let (q1, q2) = (orient(p, h.0, h.1, u.0).abs(), orient(p, h.0, h.1, u.1).abs());
    let r = q1 / (q1 + q2);
    let v = |i: usize| &p.vrcholy[i];
    let mezi = |a: f64, b: f64, t: f64| a + (b - a) * t;
    (
        [mezi(v(h.0).x, v(h.1).x, s) + p.pocatek.0, mezi(v(h.0).y, v(h.1).y, s) + p.pocatek.1],
        mezi(v(h.0).z, v(h.1).z, s),
        mezi(v(u.0).z, v(u.1).z, r),
    )
}

fn body(p: &Povrch, prah: f64) -> Vec<Nalez> {
    let mut okoli: Vec<HashSet<usize>> = vec![HashSet::new(); p.vrcholy.len()];
    for t in &p.trojuhelniky {
        for (a, b) in hrany(t) {
            okoli[a].insert(b);
            okoli[b].insert(a);
        }
    }
    // body na spojnici záměrně tvoří zlom
    let na_spojnici: HashSet<usize> = p.povinne_hrany.iter().flat_map(|&(a, b)| [a, b]).collect();
    // u okraje jsou sousedé hlavně z jedné strany a rovina se z nich jen odhaduje
    let na_okraji: HashSet<usize> = sousede(p).values().filter(|t| t.len() == 1).flat_map(|t| p.trojuhelniky[t[0]]).collect();
    let mut out = Vec::new();
    for (i, o) in okoli.iter().enumerate() {
        if p.vrcholy[i].bod.is_none() || na_spojnici.contains(&i) {
            continue;
        }
        let mut s: Vec<usize> = o.iter().copied().collect();
        s.sort_unstable();
        // přes dlouhé trojúhelníky sousedí i body, které s místem nesouvisí
        let mut d: Vec<f64> = s.iter().map(|&k| delka(p, (i, k))).collect();
        d.sort_by(f64::total_cmp);
        let mez = 2.5 * d.get(d.len() / 2).copied().unwrap_or(0.0);
        s.retain(|&k| delka(p, (i, k)) <= mez);
        let sousedi: Vec<(f64, f64, f64)> = s.iter().map(|&k| (p.vrcholy[k].x, p.vrcholy[k].y, p.vrcholy[k].z)).collect();
        let v = &p.vrcholy[i];
        if let Some(z) = ocekavana_vyska((v.x, v.y, v.z), &sousedi, if na_okraji.contains(&i) { 3.0 * prah } else { prah }) {
            let (x, y, zb) = p.globalni(i);
            let z = (z * 1000.0).round() / 1000.0;
            out.push(Nalez { druh: DruhNalezu::Bod, poloha: [x, y, zb], velikost: zb - z, pocet: 1, opravy: vec![Editace::VlozitBod([x, y, z])] });
        }
    }
    out
}

/// Hrany, po jejichž otočení se povrch v okolí výrazně vyhladí.
fn napric(p: &Povrch, vynechat: &HashSet<usize>, prah: f64) -> Vec<Nalez> {
    let m = sousede(p);
    let mut kandidati: Vec<(f64, Hrana, Hrana, [f64; 3])> = Vec::new();
    for (&h, tt) in &m {
        let &[t1, t2] = tt.as_slice() else { continue };
        if p.povinne_hrany.contains(&h) {
            continue;
        }
        let (t1, t2) = (&p.trojuhelniky[t1], &p.trojuhelniky[t2]);
        let Some(u) = uhlopricka(p, h, t1, t2) else { continue };
        // u bodu s vadnou výškou by se otáčely hrany zbytečně
        if [h.0, h.1, u.0, u.1].iter().any(|i| vynechat.contains(i)) {
            continue;
        }
        let (xy, z1, z2) = vysky_krizeni(p, h, u);
        if (z1 - z2).abs() < prah {
            continue;
        }
        // součet zlomů na hraně a na čtyřech stranách čtyřúhelníku před a po otočení
        let zlomy = |d: Hrana, e: Hrana| -> Option<f64> {
            let (n1, n2) = (normala(p, d.0, d.1, e.0), normala(p, d.0, d.1, e.1));
            let mut s = uhel(n1, n2);
            for (k, n) in [(e.0, n1), (e.1, n2)] {
                for q in [d.0, d.1] {
                    let strana = hrana(k, q);
                    let vne = m.get(&strana)?.iter().map(|&i| &p.trojuhelniky[i]).find(|t| {
                        let o = proti(t, strana);
                        ![h.0, h.1, u.0, u.1].contains(&o)
                    })?;
                    // zlom na spojnici je záměrný
                    if !p.povinne_hrany.contains(&strana) {
                        s += uhel(n, normala(p, vne[0], vne[1], vne[2]));
                    }
                }
            }
            Some(s)
        };
        // na okraji není s čím porovnat
        let (Some(pred), Some(po)) = (zlomy(h, u), zlomy(u, h)) else { continue };
        if po < 0.55 * pred && pred - po > 20f64.to_radians() {
            kandidati.push((pred - po, h, u, [xy[0], xy[1], z1]));
        }
    }
    kandidati.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    // sousední otočení se ovlivňují: z každého místa jen to nejvýraznější
    let mut obsazene: HashSet<Hrana> = HashSet::new();
    let mut out = Vec::new();
    for (_, h, u, poloha) in kandidati {
        let strany = [h, hrana(h.0, u.0), hrana(h.0, u.1), hrana(h.1, u.0), hrana(h.1, u.1)];
        if strany.iter().any(|s| obsazene.contains(s)) {
            continue;
        }
        obsazene.extend(strany);
        let (_, z1, z2) = vysky_krizeni(p, h, u);
        out.push(Nalez { druh: DruhNalezu::Hrana, poloha, velikost: z2 - z1, pocet: 2, opravy: vec![Editace::OtocitHranu(glob2(p, h.0), glob2(p, h.1))] });
    }
    out
}

fn plochy(p: &Povrch, t: &[usize; 3]) -> bool {
    let z = t.map(|i| p.vrcholy[i].z);
    (z[0] - z[1]).abs() < 1e-3 && (z[1] - z[2]).abs() < 1e-3
}

/// Ploché trojúhelníky, které zmizí otočením hran. Skutečná rovina (hladina,
/// zpevněná plocha) se nehlásí, protože tam otočení nic nezmění.
fn ploche(p: &Povrch) -> Option<Nalez> {
    let mut troj = p.trojuhelniky.clone();
    let mut m = sousede(p);
    let mut fronta: Vec<usize> = (0..troj.len()).filter(|&i| plochy(p, &troj[i])).collect();
    let mut opravy = Vec::new();
    let mut misto = None;
    let mut dal = true;
    while dal {
        dal = false;
        let mut zbyle = Vec::new();
        for i in fronta {
            if !plochy(p, &troj[i]) {
                continue;
            }
            let t = troj[i];
            let mut nej: Option<(f64, Hrana, Hrana, usize)> = None;
            for h in hrany(&t) {
                let Some(&j) = m.get(&h).and_then(|s| s.iter().find(|&&j| j != i)) else { continue };
                if p.povinne_hrany.contains(&h) || plochy(p, &troj[j]) {
                    continue;
                }
                let Some(u) = uhlopricka(p, h, &t, &troj[j]) else { continue };
                if plochy(p, &[u.0, u.1, h.0]) || plochy(p, &[u.0, u.1, h.1]) {
                    continue;
                }
                let d = delka(p, u);
                if nej.is_none_or(|n| d < n.0) {
                    nej = Some((d, h, u, j));
                }
            }
            let Some((_, h, u, j)) = nej else {
                zbyle.push(i);
                continue;
            };
            for k in [i, j] {
                for s in hrany(&troj[k]) {
                    if let Some(v) = m.get_mut(&s) {
                        v.retain(|&x| x != k);
                    }
                }
            }
            let proti_smeru = |a: usize, b: usize, c: usize| if orient(p, a, b, c) > 0.0 { [a, b, c] } else { [b, a, c] };
            troj[i] = proti_smeru(u.0, u.1, h.0);
            troj[j] = proti_smeru(u.0, u.1, h.1);
            for k in [i, j] {
                for s in hrany(&troj[k]) {
                    m.entry(s).or_default().push(k);
                }
            }
            if misto.is_none() {
                let (a, b) = (p.globalni(h.0), p.globalni(h.1));
                misto = Some([(a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0, a.2]);
            }
            opravy.push(Editace::OtocitHranu(glob2(p, h.0), glob2(p, h.1)));
            dal = true;
        }
        fronta = zbyle;
    }
    Some(Nalez { druh: DruhNalezu::Ploche, poloha: misto?, velikost: 0.0, pocet: opravy.len(), opravy })
}

/// Postupně odebírá okrajové trojúhelníky s příliš dlouhou vnější stranou.
/// Žádný bod se tím z povrchu neztratí a zadaná hranice zůstane.
fn okraj(p: &Povrch, nasobek: f64) -> Option<Nalez> {
    let mut m = sousede(p);
    let mut delky: Vec<f64> = m.keys().map(|&h| delka(p, h)).collect();
    if delky.is_empty() {
        return None;
    }
    let stred = delky.len() / 2;
    let bezna = *delky.select_nth_unstable_by(stred, f64::total_cmp).1;
    let mut pouziti = vec![0usize; p.vrcholy.len()];
    for v in p.trojuhelniky.iter().flatten() {
        pouziti[*v] += 1;
    }
    let mut fronta: Vec<Hrana> = m.iter().filter(|(_, t)| t.len() == 1).map(|(&h, _)| h).collect();
    fronta.sort_by(|a, b| delka(p, *b).total_cmp(&delka(p, *a)).then(a.cmp(b)));
    let mut fronta = std::collections::VecDeque::from(fronta);
    let (mut opravy, mut nejdelsi, mut misto) = (Vec::new(), 0.0f64, None);
    while let Some(h) = fronta.pop_front() {
        let Some(&[i]) = m.get(&h).map(|t| t.as_slice()) else { continue };
        if p.povinne_hrany.contains(&h) {
            continue;
        }
        let t = p.trojuhelniky[i];
        let l = delka(p, h);
        let c = proti(&t, h);
        let (a, b) = (delka(p, hrana(h.0, c)), delka(p, hrana(h.1, c)));
        // tupý úhel proti vnější straně = tenký trojúhelník podél okraje
        let cos = ((a * a + b * b - l * l) / (2.0 * a * b).max(1e-12)).clamp(-1.0, 1.0);
        let tenky = cos < -0.9 && l > 0.5 * nasobek * bezna;
        if !(l > nasobek * bezna || tenky) || t.iter().any(|&v| pouziti[v] < 2) {
            continue;
        }
        // jen vnitřní vrchol: jinak by se povrch v bodě roztrhl
        let na_okraji = [hrana(h.0, c), hrana(h.1, c)].iter().any(|s| m.get(s).is_some_and(|t| t.len() == 1));
        if na_okraji {
            continue;
        }
        for v in t {
            pouziti[v] -= 1;
        }
        for s in hrany(&t) {
            if let Some(v) = m.get_mut(&s) {
                v.retain(|&x| x != i);
            }
        }
        fronta.push_back(hrana(h.0, c));
        fronta.push_back(hrana(h.1, c));
        let g = t.map(|k| p.globalni(k));
        let teziste = [(g[0].0 + g[1].0 + g[2].0) / 3.0, (g[0].1 + g[1].1 + g[2].1) / 3.0, (g[0].2 + g[1].2 + g[2].2) / 3.0];
        if l > nejdelsi {
            nejdelsi = l;
            misto = Some(teziste);
        }
        opravy.push(Editace::SmazatTrojuhelnik([teziste[0], teziste[1]]));
    }
    Some(Nalez { druh: DruhNalezu::Okraj, poloha: misto?, velikost: nejdelsi, pocet: opravy.len(), opravy })
}

/// Zkontroluje povrch. Nálezy jsou po druzích, v druhu od nejvýraznějšího.
pub fn zkontroluj(p: &Povrch, n: &NastaveniKontroly) -> Vec<Nalez> {
    let mut b = body(p, n.prah_bodu);
    b.sort_by(|a, b| b.velikost.abs().total_cmp(&a.velikost.abs()));
    let vadne: HashSet<usize> = b.iter().filter_map(|n| p.nejblizsi_vrchol(n.poloha[0], n.poloha[1], 0.01)).collect();
    let mut out = b;
    out.extend(napric(p, &vadne, n.prah_hrany));
    out.extend(ploche(p));
    out.extend(okraj(p, n.nasobek_okraje));
    out
}

#[cfg(test)]
mod testy {
    use super::*;
    use crate::body::Bod;
    use crate::povrch::Definice;

    const X0: f64 = -823_000.0;
    const Y0: f64 = -1_070_000.0;

    fn bod(x: f64, y: f64, z: f64) -> Bod {
        Bod { cislo: String::new(), x: X0 + x, y: Y0 + y, z, popis: String::new() }
    }

    /// Mírně zvlněná, nepravidelná síť.
    fn teren(vyska: impl Fn(f64, f64) -> f64) -> Definice {
        let mut body = Vec::new();
        for i in 0..14 {
            for j in 0..14 {
                let x = i as f64 * 5.0 + ((i * 7 + j * 3) as f64).sin();
                let y = j as f64 * 5.0 + ((i * 5 + j * 11) as f64).cos();
                body.push(bod(x, y, vyska(x, y)));
            }
        }
        Definice { body, ..Default::default() }
    }

    fn povrch(d: &Definice) -> Povrch {
        Povrch::z_definice(d, 0.001).unwrap()
    }

    fn druh(n: &[Nalez], d: DruhNalezu) -> Vec<&Nalez> {
        n.iter().filter(|x| x.druh == d).collect()
    }

    /// Opraví nález přes definici, jak to dělá plugin.
    fn oprav(d: &Definice, n: &Nalez) -> (Definice, Povrch) {
        let mut d = d.clone();
        d.editace.extend(n.opravy.iter().cloned());
        let p = povrch(&d);
        assert!(p.hlaseni.nepouzite_editace.is_empty(), "nepoužité úpravy: {:?}", p.hlaseni.nepouzite_editace);
        (d, p)
    }

    #[test]
    fn hladky_teren_je_bez_nalezu() {
        let p = povrch(&teren(|x, y| 300.0 + 0.05 * x + 2.0 * (x / 25.0).sin() + (y / 30.0).cos()));
        let n = zkontroluj(&p, &Default::default());
        assert!(n.iter().all(|x| x.druh == DruhNalezu::Okraj), "{n:?}");
    }

    #[test]
    fn spicka_se_najde_a_srovna() {
        let mut d = teren(|x, y| 300.0 + 0.05 * x + 0.02 * y);
        d.body[90].z += 2.6;
        let n = zkontroluj(&povrch(&d), &Default::default());
        let b = druh(&n, DruhNalezu::Bod);
        assert_eq!(b.len(), 1, "{n:?}");
        assert!((b[0].velikost - 2.6).abs() < 0.1);
        let (_, p) = oprav(&d, b[0]);
        assert!(druh(&zkontroluj(&p, &Default::default()), DruhNalezu::Bod).is_empty());
        let v = &d.body[90];
        assert!((p.vyska(v.x, v.y).unwrap() - (v.z - 2.6)).abs() < 0.1);
    }

    #[test]
    fn na_okraji_plati_vyssi_prah() {
        let mut d = teren(|x, y| 300.0 + 0.05 * x + 0.02 * y);
        let okrajovy = d.body.iter().enumerate().min_by(|a, b| a.1.x.total_cmp(&b.1.x)).unwrap().0;
        let z = d.body[okrajovy].z;
        d.body[okrajovy].z = z + 0.8;
        assert!(druh(&zkontroluj(&povrch(&d), &Default::default()), DruhNalezu::Bod).is_empty());
        d.body[okrajovy].z = z + 5.0;
        assert_eq!(druh(&zkontroluj(&povrch(&d), &Default::default()), DruhNalezu::Bod).len(), 1);
    }

    #[test]
    fn clenity_teren_s_chybejicim_rohem_ma_jen_vlozenou_chybu() {
        // kopce, údolí a neměřený roh; vadný je jediný bod
        let f = |x: f64, y: f64| {
            312.0 + 4.0 * (-((x - 45.0).powi(2) + (y - 70.0).powi(2)) / 700.0).exp() + 2.5 * (-((x - 95.0).powi(2) + (y - 35.0).powi(2)) / 500.0).exp()
                - 1.6 * (-(x - 72.0).powi(2) / 90.0).exp()
                + 0.01 * y
        };
        let mut d = Definice::default();
        for i in 0..26 {
            for j in 0..21 {
                let (x, y) = (i as f64 * 5.0 + 1.3 * ((i * 7 + j * 3) as f64).sin(), j as f64 * 5.0 + 1.3 * ((i * 5 + j * 11) as f64).cos());
                if !(x > 95.0 && y > 72.0) {
                    d.body.push(bod(x, y, f(x, y) + if (i, j) == (15, 12) { 2.6 } else { 0.0 }));
                }
            }
        }
        let n = zkontroluj(&povrch(&d), &Default::default());
        assert_eq!(druh(&n, DruhNalezu::Bod).len(), 1, "{:?}", druh(&n, DruhNalezu::Bod));
        assert!(druh(&n, DruhNalezu::Bod)[0].velikost > 2.0);
        assert!(druh(&n, DruhNalezu::Hrana).is_empty());
    }

    #[test]
    fn otocena_hrana_na_hrbetu_se_najde() {
        // hřbet po úhlopříčce čtvercové sítě: správné hrany vedou po něm
        let f = |x: f64, y: f64| 310.0 - 0.6 * (x - y).abs();
        let mut body = Vec::new();
        for i in 0..9 {
            for j in 0..9 {
                let (x, y) = (i as f64 * 5.0, j as f64 * 5.0);
                body.push(bod(x, y, f(x, y)));
            }
        }
        let mut d = Definice { body, ..Default::default() };
        let r = |i: f64, j: f64| [X0 + i * 5.0, Y0 + j * 5.0];
        // sjednotit úhlopříčky po hřbetu a jednu z nich schválně pokazit
        for k in 0..8 {
            d.editace.push(Editace::PridatHranu(r(k as f64, k as f64), r(k as f64 + 1.0, k as f64 + 1.0)));
        }
        let cele = povrch(&d);
        let mut volny = cele.clone();
        volny.povinne_hrany.clear();
        assert!(druh(&zkontroluj(&volny, &Default::default()), DruhNalezu::Hrana).is_empty());
        let (a, b) = (r(4.0, 4.0), r(5.0, 5.0));
        let i = |q: [f64; 2]| volny.nejblizsi_vrchol(q[0], q[1], 0.1).unwrap();
        let (ia, ib) = (i(a), i(b));
        volny.otoc_hranu(ia, ib).unwrap();
        let n = zkontroluj(&volny, &Default::default());
        let h = druh(&n, DruhNalezu::Hrana);
        assert_eq!(h.len(), 1, "{n:?}");
        assert!((h[0].poloha[0] - (a[0] + b[0]) / 2.0).abs() < 1e-6);
        assert!(h[0].velikost > 2.0, "{:?}", h[0]);
    }

    #[test]
    fn ploche_trojuhelniky_z_vrstevnic() {
        // vrstevnice s výběžkem: na jeho hřbetu Delaunay spojí body téže výšky
        let mut d = Definice::default();
        for k in 0..6 {
            let z = 300.0 + k as f64;
            for i in -20..=20 {
                let x = i as f64 * 1.0;
                d.body.push(bod(x, 6.0 * k as f64 + 14.0 * (-x * x / 18.0).exp(), z));
            }
        }
        let p = povrch(&d);
        let pred = p.trojuhelniky.iter().filter(|t| plochy(&p, t)).count();
        assert!(pred > 5, "{pred}");
        let n = zkontroluj(&p, &Default::default());
        let f = druh(&n, DruhNalezu::Ploche);
        assert_eq!(f.len(), 1);
        let (_, q) = oprav(&d, f[0]);
        let po = q.trojuhelniky.iter().filter(|t| plochy(&q, t)).count();
        assert_eq!(pred - po, f[0].pocet);
        assert!(ploche(&q).is_none(), "oprava má být úplná");
        assert!((p.statistika().plocha_2d - q.statistika().plocha_2d).abs() < 1e-6);
    }

    #[test]
    fn rovina_neni_nalez() {
        let p = povrch(&teren(|_, _| 300.0));
        assert!(druh(&zkontroluj(&p, &Default::default()), DruhNalezu::Ploche).is_empty());
    }

    #[test]
    fn dlouhy_okraj_se_odebere_a_body_zustanou() {
        // tvar L: přes chybějící roh vedou dlouhé trojúhelníky
        let mut d = teren(|x, y| 300.0 + 0.03 * x - 0.01 * y);
        d.body.retain(|b| b.x - X0 < 22.0 || b.y - Y0 < 22.0);
        let p = povrch(&d);
        let n = zkontroluj(&p, &Default::default());
        let o = druh(&n, DruhNalezu::Okraj);
        assert_eq!(o.len(), 1);
        assert!(o[0].velikost > 40.0);
        let (_, q) = oprav(&d, o[0]);
        assert_eq!(q.trojuhelniky.len() + o[0].pocet, p.trojuhelniky.len());
        assert_eq!(q.pouzite_vrcholy().iter().filter(|x| **x).count(), d.body.len());
        assert_eq!(q.obrys().len(), 1);
        assert!(q.vyska(X0 + 50.0, Y0 + 50.0).is_none());
        assert!(okraj(&q, 5.0).is_none());
    }

    #[test]
    fn zadana_hranice_se_neoreze() {
        let mut d = teren(|x, y| 300.0 + 0.03 * x - 0.01 * y);
        d.body.retain(|b| b.x - X0 < 22.0 || b.y - Y0 < 22.0);
        d.hranice = vec![vec![[X0 + 2.0, Y0 + 2.0], [X0 + 62.0, Y0 + 2.0], [X0 + 62.0, Y0 + 15.0], [X0 + 15.0, Y0 + 62.0], [X0 + 2.0, Y0 + 62.0]]];
        assert!(druh(&zkontroluj(&povrch(&d), &Default::default()), DruhNalezu::Okraj).is_empty());
    }

    /// Měření na ukázkových datech: `cargo test -p teren --release mereni_kontroly -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn mereni_kontroly() {
        for f in ["body-300.txt", "body-5000.txt", "body-20000.txt"] {
            let t = std::fs::read_to_string(format!("ukazka/mereni/{f}")).unwrap();
            let body: Vec<Bod> = t
                .lines()
                .filter_map(|l| {
                    let c: Vec<&str> = l.split([' ', '\t', ';', ',']).filter(|x| !x.is_empty()).collect();
                    Some(Bod { cislo: c.first()?.to_string(), x: -c.get(1)?.parse::<f64>().ok()?, y: -c.get(2)?.parse::<f64>().ok()?, z: c.get(3)?.parse().ok()?, popis: String::new() })
                })
                .collect();
            let p = povrch(&Definice { body, ..Default::default() });
            let s = std::time::Instant::now();
            let n = zkontroluj(&p, &Default::default());
            let c = |d| druh(&n, d).iter().map(|x| x.pocet).sum::<usize>();
            println!("{f}: {} troj., bodů {}, hran {}, plochých {}, okraj {}, {:?}", p.trojuhelniky.len(), c(DruhNalezu::Bod), c(DruhNalezu::Hrana) / 2, c(DruhNalezu::Ploche), c(DruhNalezu::Okraj), s.elapsed());
        }
    }

    #[test]
    fn nahled_opravy_odpovida_novemu_vypoctu() {
        let mut body = Vec::new();
        for i in 0..22 {
            for j in 0..18 {
                let (x, y) = (i as f64 * 5.0 + 1.3 * ((i * 7 + j * 3) as f64).sin(), j as f64 * 5.0 + 1.3 * ((i * 5 + j * 11) as f64).cos());
                if x > 75.0 && y > 55.0 {
                    continue;
                }
                let z = 300.0 + 4.0 * (-((x - 45.0).powi(2) + (y - 45.0).powi(2)) / 500.0).exp() + if (i, j) == (6, 5) { 3.0 } else { 0.0 };
                body.push(crate::body::Bod { cislo: String::new(), x: -742_000.0 + x, y: -1_041_000.0 + y, z, popis: String::new() });
            }
        }
        let def = crate::povrch::Definice { body, ..Default::default() };
        let p = Povrch::z_definice(&def, 0.001).unwrap();
        let nalezy = zkontroluj(&p, &NastaveniKontroly::default());
        assert!(nalezy.len() > 1, "{nalezy:?}");
        for n in &nalezy {
            let nahled = p.po_upravach(&n.opravy).statistika();
            let znovu = Povrch::z_definice(&crate::povrch::Definice { editace: n.opravy.clone(), ..def.clone() }, 0.001).unwrap().statistika();
            assert_eq!(nahled.pocet_trojuhelniku, znovu.pocet_trojuhelniku, "{:?}", n.druh);
            assert!((nahled.plocha_3d - znovu.plocha_3d).abs() < 1e-6, "{:?}", n.druh);
            assert!((nahled.plocha_3d - p.statistika().plocha_3d).abs() > 1e-9, "{:?} nic nezměnila", n.druh);
        }
    }
}
