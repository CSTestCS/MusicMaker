//! Structural statistics compared with findings from corpus studies of popular music
//! (Dai, Zhang & Dannenberg 2022 on repetition; Jakubowski et al. 2017 on hook contour).

use rayon::prelude::*;
use musicmaker::compose::{profile::*, *};

/// Rhythm-and-contour likeness of two phrases, 0..1.
fn alike(a: &Phrase, b: &Phrase) -> f32 {
    let f = |p: &Phrase| -> Vec<(i32, i32)> { let b0 = p.start; p.notes.iter().map(|n| (((n.start - b0) * 4.0).round() as i32, n.pitch - p.notes[0].pitch)).collect() };
    let (x, y) = (f(a), f(b));
    let hit = x.iter().filter(|u| y.iter().any(|v| v.0 == u.0 && (v.1 - u.1).abs() <= 2)).count();
    let on = x.iter().filter(|u| y.iter().any(|v| v.0 == u.0)).count();
    (0.5 * hit as f32 + 0.5 * on as f32) / x.len().max(y.len()) as f32
}

pub struct Stats { pub fresh: f32, pub early: f32, pub peak_last: f32, pub rise_fall: f32, pub pairs: f32, pub closed: f32 }

pub fn stats(genre: &str, function: &str, n: usize) -> Stats {
    let g = GENRES.iter().position(|x| x.name == genre).unwrap();
    let f = FUNCTIONS.iter().position(|x| x.name.starts_with(function)).unwrap();
    let mut hooked = 0.0f32;
    let (mut fresh, mut early, mut peak, mut rf, mut rfn, mut cl, mut cln) = (0.0, 0.0, 0.0, 0.0, 0.0f32, 0.0, 0.0f32);
    let all: Vec<Song> = (0..n).into_par_iter().map(|i| compose(&Settings { genre: g, function: f, bpm: GENRES[g].bpm.1 as f32, seed: format!("form-{i}"), ..Default::default() })).collect();
    for s in &all {
        let ph: Vec<&Phrase> = s.phrases.iter().filter(|p| p.notes.len() > 1).collect();
        let (mut new, mut tot, mut first_rep) = (0.0, 0.0, f64::MAX);
        for (k, p) in ph.iter().enumerate() {
            tot += p.len;
            if ph[..k].iter().all(|q| alike(p, q) < 0.6) { new += p.len } else if first_rep == f64::MAX { first_rep = p.start }
        }
        fresh += (new / tot.max(1.0)) as f32;
        if first_rep < s.total_beats * 0.3 { early += 1.0 }
        let top = |a: usize| s.phrases.iter().filter(|p| p.section == a).flat_map(|p| p.notes.iter()).map(|n| n.pitch).max().unwrap_or(0);
        if let Some(h) = s.sections.iter().rposition(|x| x.kind.is_hook()) {
            if h == 0 { continue }
            hooked += 1.0;
            let before = (0..h).map(top).max().unwrap_or(0);
            if top(h) >= before { peak += 1.0 }
            let hp: Vec<&&Phrase> = ph.iter().filter(|p| p.section == h).collect();
            for w in hp.chunks(2).filter(|w| w.len() == 2) {
                let net = |p: &Phrase| { let k = p.notes.len() / 2; let m = |v: &[Note]| v.iter().map(|n| n.pitch as f32).sum::<f32>() / v.len().max(1) as f32; m(&p.notes[k..]) - m(&p.notes[..k.max(1)]) };
                rfn += 1.0; if net(w[0]) > 0.0 && net(w[1]) < 0.0 { rf += 1.0 }
            }
        }
        for (si, _) in s.sections.iter().enumerate() {
            if let Some(p) = ph.iter().rev().find(|p| p.section == si) { let n = p.notes.last().unwrap(); let c = s.chord_at(n.start); cln += 1.0; if c.chord.contains(n.pitch - c.key) { cl += 1.0 } }
        }
    }
    let n = n as f32;
    Stats { fresh: fresh / n, early: early / n, peak_last: peak / hooked.max(1.0), rise_fall: rf / rfn.max(1.0), pairs: rfn, closed: cl / cln.max(1.0) }
}

#[test]
fn structure_statistics() {
    for (g, f) in [("Pop", "Performance"), ("Rock", "Performance"), ("Cinematic", "Movie"), ("House", "Dance"), ("Jazz", "Performance"), ("Chiptune", "Video game")] {
        let s = stats(g, f, 60);
        println!("{g:12} {f:24} new material {:.0}%  early repeat {:.0}%  peak in last hook {:.0}%  hook rises then falls {:.0}% of {}  sections close on a chord tone {:.0}%", s.fresh * 100.0, s.early * 100.0, s.peak_last * 100.0, s.rise_fall * 100.0, s.pairs, s.closed * 100.0);
        // Few jazz forms have a separate hook, so its contour figure rests on a handful of songs and is not judged.
        assert!((0.12..0.38).contains(&s.fresh) && s.early > 0.95 && s.peak_last > 0.9 && (s.rise_fall > 0.28 || s.pairs < 100.0) && s.closed > 0.9, "{g} drifted from its structure");
    }
}

/// Whatever length a song is fitted to, its sections still lead somewhere.
#[test]
fn sections_lead_somewhere() {
    use Kind::*;
    let (mut n, mut finales, mut bars) = (0, 0, vec![]);
    let all: Vec<(usize, usize, Settings, Song)> = (0..GENRES.len() * FUNCTIONS.len() * 12).into_par_iter().map(|i| {
        let (g, f, k) = (i % GENRES.len(), i / GENRES.len() % FUNCTIONS.len(), i / GENRES.len() / FUNCTIONS.len());
        let set = Settings { genre: g, function: f, bpm: GENRES[g].bpm.1 as f32, seed: format!("lead {k}"), length: [None, Some(75), Some(300)][k % 3], ..Default::default() };
        let s = compose(&set); (g, f, set, s)
    }).collect();
    for (g, f, set, s) in &all { let (g, f) = (*g, *f); { {
        let v: Vec<Kind> = s.sections.iter().map(|x| x.kind).collect();
        let show = || format!("{} / {}: {v:?}", GENRES[g].name, FUNCTIONS[f].name);
        n += 1; if let Some(l) = set.length { bars.push(s.duration_secs() / l as f64) }
        if FUNCTIONS[f].form != FormKind::Loop && v.len() > 2 { for i in 0..v.len() { if matches!(v[i], PreChorus | Build) { assert!(v.get(i + 1).map_or(false, |x| x.is_hook() || *x == Build), "{}", show()) } } }
        if s.formulas[M_FORM].headline.to_lowercase().contains("terminally") {
            finales += 1; let c = v.iter().position(|x| *x == Climax).unwrap_or_else(|| panic!("no finale: {}", show()));
            assert!(v[c..].iter().all(|x| matches!(x, Climax | Outro | Tag | Resolution)), "{}", show());
        }
    } } }
    bars.sort_by(f64::total_cmp);
    println!("{n} forms, {finales} terminally climactic; length against target: 5% {:.2}, median {:.2}, 95% {:.2}", bars[bars.len() / 20], bars[bars.len() / 2], bars[bars.len() * 19 / 20]);
    assert!(finales >= 40 && bars[bars.len() / 20] > 0.7 && bars[bars.len() * 19 / 20] < 1.4);
}
