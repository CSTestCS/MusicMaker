use musicmaker::{audio::instruments, compose::{band, compose, profile::*, Settings}};
use rayon::prelude::*; use std::collections::BTreeMap;
fn main() {
    let n: usize = std::env::args().nth(1).and_then(|x| x.parse().ok()).unwrap_or(3);
    let want = std::env::args().nth(2).unwrap_or_default();
    let mut jobs = vec![]; for g in 0..GENRES.len() { if !want.is_empty() && GENRES[g].name != want { continue } for f in 0..FUNCTIONS.len() { for s in 0..n { jobs.push((g, f, s)) } } }
    let out: Vec<_> = jobs.par_iter().map(|(g, f, s)| { let x = compose(&Settings { genre: *g, function: *f, bpm: GENRES[*g].bpm.1 as f32, seed: format!("scan{s}"), ..Default::default() });
        let h = x.formulas.iter().find(|f| f.headline.starts_with("Line-up")).unwrap().headline.clone(); let c = band::check(&x, &x.suggested); (*g, *f, h, x.suggested.clone(), c, x.tracks.iter().map(|t| !t.is_empty()).collect::<Vec<_>>()) }).collect();
    let mut bands: BTreeMap<(usize, String), usize> = BTreeMap::new(); let mut use_: BTreeMap<(usize, usize), BTreeMap<String, usize>> = BTreeMap::new();
    let mut fit = vec![]; let mut pair = vec![]; let mut uniq = std::collections::HashSet::new();
    for (g, _, h, c, k, on) in &out { *bands.entry((*g, h.clone())).or_default() += 1; for r in 0..8 { if on[r] { *use_.entry((*g, r)).or_default().entry(c[r].clone()).or_default() += 1 } } fit.push(k.0); pair.push(k.1); uniq.insert((*g, c.clone())); }
    for g in 0..GENRES.len() { let b: Vec<_> = bands.iter().filter(|x| x.0.0 == g).map(|x| format!("{} {}", &x.0.1[9..], x.1)).collect(); if b.is_empty() { continue } println!("\n# {}: {}", GENRES[g].name, b.join(" | "));
        for r in 0..8 { if let Some(m) = use_.get(&(g, r)) { let mut v: Vec<_> = m.iter().collect(); v.sort_by(|a, b| b.1.cmp(a.1)); let t: usize = m.values().sum(); println!("  {:12} {}", musicmaker::compose::ROLES[r].name(), v.iter().take(9).map(|x| format!("{} {}%", x.0, 100 * x.1 / t)).collect::<Vec<_>>().join(", ")) } } }
    fit.sort_by(f32::total_cmp); pair.sort_by(f32::total_cmp); let q = |v: &Vec<f32>, p: f32| v[((v.len() - 1) as f32 * p) as usize];
    println!("\nsongs {} distinct line-ups {} | weakest fit p1 {:.2} p10 {:.2} p50 {:.2} | pairing p1 {:.2} p10 {:.2} p50 {:.2}", out.len(), uniq.len(), q(&fit, 0.01), q(&fit, 0.1), q(&fit, 0.5), q(&pair, 0.01), q(&pair, 0.1), q(&pair, 0.5));
    let mut low: BTreeMap<String, usize> = BTreeMap::new(); for (g, _, _, c, k, on) in &out { if k.0 < 0.5 { let _ = on; *low.entry(format!("{} {:?}", GENRES[*g].name, k.2.iter().enumerate().filter(|x| *x.1 < 0.5).map(|(r, x)| format!("{r} {} {x:.2}", c[r])).collect::<Vec<_>>())).or_default() += 1 } } for (k, v) in low.iter().take(40) { println!("low {v} {k}") }
    let seen: std::collections::HashSet<_> = use_.values().flat_map(|m| m.keys().cloned()).collect(); println!("instruments in use: {} of {}", seen.len(), instruments::INSTRUMENTS.len());
}
