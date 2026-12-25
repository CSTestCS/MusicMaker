//! Neighbouring sections must sound like parts of one song: how much they share, and how much changes at the border.
use musicmaker::audio::{mix::*, Buf, SR};
use musicmaker::compose::{profile::*, *};
use rayon::prelude::*;
use std::collections::HashMap;

const N: usize = 9;
const NAMES: [&str; N] = ["chords shared", "chord speed (octaves apart)", "kick and snare shared", "comping rhythm shared", "bass rhythm shared", "tune rhythm shared", "parts entering or leaving", "loudness of playing, change %", "tempo change %"];

fn overlap<K: std::hash::Hash + Eq>(a: &HashMap<K, f64>, b: &HashMap<K, f64>) -> f64 { let (x, y) = (a.values().sum::<f64>(), b.values().sum::<f64>()); a.iter().map(|(k, v)| (v / x).min(b.get(k).unwrap_or(&0.0) / y)).sum() }

/// Averages over every border of a song; NaN where a pair has nothing to compare.
fn borders(s: &Song) -> Vec<[f64; N]> {
    let bb = s.bar_beats(); let span = |i: usize| (s.sections[i].start_bar as f64 * bb, (s.sections[i].start_bar + s.sections[i].bars) as f64 * bb);
    let inside = |t: usize, (a, z): (f64, f64)| s.tracks[t].iter().filter(move |n| n.start >= a - 0.01 && n.start < z - 0.01).copied().collect::<Vec<Note>>();
    (1..s.sections.len()).map(|i| {
        let (p, q) = (span(i - 1), span(i));
        let ch = |x: (f64, f64)| { let mut h = HashMap::new(); let mut n = 0.0; for c in s.chords.iter().filter(|c| c.start >= x.0 - 0.01 && c.start < x.1 - 0.01) { *h.entry(((c.chord.root + c.key - s.key).rem_euclid(12), c.chord.qual.is_minor())).or_insert(0.0) += c.dur; n += 1.0 } (h, n / (x.1 - x.0)) };
        let (ha, na) = ch(p); let (hb, nb) = ch(q);
        let rhythm = |t: usize, pick: &dyn Fn(&Note) -> i32, x| { let mut h = HashMap::new(); for n in inside(t, x) { let k = pick(&n); if k >= 0 { *h.entry((((n.start / bb).fract() * bb * 4.0).round() as i32, k)).or_insert(0.0) += 1.0 } } h };
        let same = |t: usize, pick: &dyn Fn(&Note) -> i32| { let (a, b) = (rhythm(t, pick, p), rhythm(t, pick, q)); if a.values().sum::<f64>() < 6.0 || b.values().sum::<f64>() < 6.0 { f64::NAN } else { overlap(&a, &b) } };
        let near = (4.0 * bb).min((p.1 - p.0) / 2.0).min((q.1 - q.0) / 2.0);
        let (end, start) = ((p.1 - near, p.1), (q.0, q.0 + near));
        let flips = (0..8).filter(|t| inside(*t, end).is_empty() != inside(*t, start).is_empty()).count() as f64;
        let force = |x| { let v: Vec<f64> = (0..8).flat_map(|t| inside(t, x)).map(|n| n.vel as f64).collect(); v.iter().sum::<f64>() / v.len().max(1) as f64 };
        [overlap(&ha, &hb), (na / nb).log2().abs(), same(6, &|n| match n.pitch { 36 => 0, 37 | 38 | 39 => 1, _ => -1 }), same(2, &|_| 0), same(5, &|_| 0), same(0, &|_| 0), flips,
            (force(start) / force(end).max(0.01) - 1.0).abs() * 100.0, (s.sections[i].bpm / s.sections[i - 1].bpm - 1.0).abs() as f64 * 100.0]
    }).collect()
}
fn mean(v: impl Iterator<Item = f64>) -> f64 { let (s, n) = v.filter(|x| x.is_finite()).fold((0.0, 0), |a, x| (a.0 + x, a.1 + 1)); s / n.max(1) as f64 }
fn idx(g: &str, f: &str) -> (usize, usize) { (GENRES.iter().position(|x| x.name == g).unwrap(), FUNCTIONS.iter().position(|x| x.name.starts_with(f)).unwrap()) }
const SETS: [(&str, &str); 8] = [("Pop", "Performance"), ("Rock", "Performance"), ("R&B / Soul", "Performance"), ("Country / Folk", "Performance"), ("Hip-Hop", "Performance"), ("Metal", "Performance"), ("House", "Dance"), ("Cinematic", "Movie")];
fn song(g: usize, f: usize, seed: &str, len: Option<u32>) -> Song { compose(&Settings { genre: g, function: f, bpm: GENRES[g].bpm.1 as f32, seed: seed.into(), length: len, ..Default::default() }) }

#[test]
fn sections_share_their_material() {
    let all: Vec<(String, Vec<[f64; N]>, f64)> = SETS.par_iter().map(|(gn, fname)| { let (g, f) = idx(gn, fname);
        let v: Vec<Song> = (0..60).into_par_iter().map(|k| song(g, f, &format!("blend {k}"), None)).collect();
        (gn.to_string(), v.iter().flat_map(borders).collect(), mean(v.iter().map(|s| s.duration_secs() / s.sections.len() as f64))) }).collect();
    print!("{:30}", ""); for a in &all { print!("{:>11}", &a.0[..a.0.len().min(10)]) } println!();
    for m in 0..N { print!("{:30}", NAMES[m]); for a in &all { print!("{:>11.2}", mean(a.1.iter().map(|b| b[m]))) } println!() }
    print!("{:30}", "seconds per section"); for a in &all { print!("{:>11.1}", a.2) } println!();
    for (g, b, _) in &all {
        let m = |k: usize| mean(b.iter().map(|x| x[k]));
        assert!(m(0) > 0.6 && m(1) < 0.2 && m(3) > 0.7 && m(4) > 0.75 && m(5) > 0.7 && m(6) < 1.7, "{g}: sections drift apart");
        // Related, not identical: a hook still has to sound like one.
        assert!(m(0) < 0.95 && m(5) < 0.92, "{g}: sections are all the same");
    }
}

/// The same question asked of the finished sound: spectrum and harmony just before and just after each border,
/// against the distance between two neighbouring stretches inside a section.
#[test]
fn borders_are_smooth_to_the_ear() {
    fn features(b: &Buf, a: f64, z: f64) -> Vec<f32> {
        let (a, z) = ((a * SR as f64) as usize, ((z * SR as f64) as usize).min(b.len()));
        // Energy per third-octave band, in decibels.
        (0..24).map(|k| { let hz = 50.0 * 2f32.powf(k as f32 / 3.0); let w = std::f32::consts::TAU * hz / SR; let r = 1.0 - w / 9.0; let (c, r2) = (2.0 * r * w.cos(), r * r); let (mut y1, mut y2, mut e) = (0.0f32, 0.0f32, 0.0f64);
            for i in (a..z).step_by(1) { let x = 0.5 * (b.l[i] + b.r[i]); let y = x + c * y1 - r2 * y2; y2 = y1; y1 = y; e += (y as f64 * (1.0 - r) as f64).powi(2) } 10.0 * ((e / (z - a).max(1) as f64) as f32 + 1e-7).log10() }).collect()
    }
    let dist = |a: &[f32], b: &[f32]| (a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum::<f32>() / a.len() as f32).sqrt() as f64;
    let res: Vec<(String, f64, f64, f64)> = SETS.par_iter().map(|(gn, fname)| { let (g, f) = idx(gn, fname);
        let (mut at, mut within) = (vec![], vec![]); let mut worst: Vec<(f64, String)> = vec![]; let mut lift = vec![];
        for k in 0..3 {
            let s = song(g, f, &format!("ear {k}"), Some(100)); let cfg = defaults(&s); let m = mixdown(&s, &render_all(&s, &cfg, &[]), &cfg); let bb = s.bar_beats();
            let w = |b0: usize, b1: usize| features(&m, s.secs(b0 as f64 * bb), s.secs(b1 as f64 * bb));
            let level = |hook: bool| mean(s.sections.iter().filter(|x| if hook { x.kind.is_hook() } else { matches!(x.kind, Kind::Verse | Kind::Theme) }).map(|x| { let (a, z) = ((s.secs(x.start_bar as f64 * bb) * SR as f64) as usize, (s.secs((x.start_bar + x.bars) as f64 * bb) * SR as f64) as usize); 10.0 * (m.l[a..z.min(m.len())].iter().map(|x| (x * x) as f64).sum::<f64>() / (z - a) as f64).log10() }));
            let (h, v) = (level(true), level(false)); if h != 0.0 && v != 0.0 { lift.push(h - v) }
            for i in 0..s.sections.len() { let x = &s.sections[i]; let k = (x.bars / 2).min(4); if i > 0 { let p = &s.sections[i - 1]; let j = (p.bars / 2).min(4).min(k); let d = dist(&w(x.start_bar - j, x.start_bar), &w(x.start_bar, x.start_bar + j)); at.push(d);
                let on = |t: usize, a: usize, z: usize| s.tracks[t].iter().any(|n| n.start >= a as f64 * bb - 0.01 && n.start < z as f64 * bb - 0.01);
                worst.push((d, format!("{gn} {k}: {} > {}, energy {:.2} > {:.2}, moved {:?}", p.label, x.label, p.energy, x.energy, (0..8).filter(|t| on(*t, x.start_bar - j, x.start_bar) != on(*t, x.start_bar, x.start_bar + j)).map(|t| format!("{}{}", if on(t, x.start_bar, x.start_bar + j) { "+" } else { "-" }, ROLES[t].name())).collect::<Vec<_>>()))) } if x.bars >= 4 { let c = x.start_bar + x.bars / 2; within.push(dist(&w(c - k, c), &w(c, c + k))) } }
        }
        worst.sort_by(|a, b| b.0.total_cmp(&a.0)); for (d, t) in worst.iter().take(4) { println!("  {d:.1} dB  {t}") }
        (gn.to_string(), mean(at.into_iter()), mean(within.into_iter()), mean(lift.into_iter())) }).collect();
    for (g, a, w, l) in &res { println!("{g:16} change of sound at a border {a:.1} dB, inside a section {w:.1} dB, hooks {l:+.1} dB louder than verses") }
    println!("average {:.2} dB at a border, {:.2} dB inside", mean(res.iter().map(|r| r.1)), mean(res.iter().map(|r| r.2)));
    let (a, w, l) = (mean(res.iter().map(|r| r.1)), mean(res.iter().map(|r| r.2)), mean(res.iter().map(|r| r.3)));
    assert!(a < 2.4 && a < w * 1.8, "sections sound like separate songs");
    assert!(l > 0.5, "hooks no longer lift");
}
