//! Every song the app can write is held to the rules in `compose::appeal`.
use musicmaker::compose::{appeal::*, profile::*, *};
use musicmaker::rng::Rng;
use std::collections::BTreeMap;

fn song(g: usize, f: usize, k: usize) -> Song {
    let b = GENRES[g].bpm;
    compose(&Settings { genre: g, function: f, bpm: b.0 as f32 + (k % 5) as f32 / 4.0 * (b.1 - b.0) as f32, seed: format!("{} {k}", std::env::var("APPEAL_SEED").unwrap_or("appeal".into())), length: [None, Some(90), Some(240)][k % 3], ..Default::default() })
}

#[test]
fn every_song_keeps_most_rules() {
    let n = std::thread::available_parallelism().map_or(4, |x| x.get()).min(8);
    let all: Vec<(String, Vec<Check>)> = std::thread::scope(|t| {
        let h: Vec<_> = (0..n).map(|w| t.spawn(move || (0..GENRES.len() * FUNCTIONS.len() * 3).filter(|i| i % n == w).map(|i| {
            let (g, f, k) = (i % GENRES.len(), i / GENRES.len() % FUNCTIONS.len(), i / GENRES.len() / FUNCTIONS.len() * 7 + i % 7);
            (format!("{} / {} {k}", GENRES[g].name, FUNCTIONS[f].name), check(&song(g, f, k)))
        }).collect::<Vec<_>>())).collect();
        h.into_iter().flat_map(|x| x.join().unwrap()).collect()
    });
    let mut by: BTreeMap<&str, (usize, usize, Vec<String>)> = BTreeMap::new();
    let mut share: Vec<(f32, String)> = vec![];
    for (nm, c) in &all {
        for x in c { let e = by.entry(x.name).or_default(); e.0 += 1; e.1 += x.pass as usize; if !x.pass && e.2.len() < 5 { e.2.push(format!("{nm} ({})", x.found)) } }
        let miss: Vec<&str> = c.iter().filter(|x| !x.pass).map(|x| x.name).collect();
        share.push((1.0 - miss.len() as f32 / c.len() as f32, format!("{nm}: {} of {}, misses {miss:?}", c.len() - miss.len(), c.len())));
    }
    for (k, v) in &by { println!("{:36} {:5.1}% of {:4}  {}", k, 100.0 * v.1 as f32 / v.0 as f32, v.0, v.2.join("; ")) }
    share.sort_by(|a, b| a.0.total_cmp(&b.0));
    for x in share.iter().take(12) { println!("{:.0}%  {}", x.0 * 100.0, x.1) }
    println!("{} songs, mean {:.1}%, all rules kept by {:.0}%", share.len(), share.iter().map(|x| x.0).sum::<f32>() / share.len() as f32 * 100.0, share.iter().filter(|x| x.0 == 1.0).count() as f32 / share.len() as f32 * 100.0);
    let mean = share.iter().map(|x| x.0).sum::<f32>() / share.len() as f32;
    assert!(share[0].0 >= 0.8, "{}", share[0].1);
    assert!(mean > 0.97, "{mean}");
    for (k, v) in &by { assert!(v.1 as f32 >= v.0 as f32 * 0.9, "{k} is often missed: {}", v.2.join("; ")) }
}

/// The rules have to be able to fail: the same songs with their notes and chords in random order break many of them.
#[test]
fn scrambled_songs_break_the_rules() {
    let kept = |s: &Song| { let v = check(s); v.iter().filter(|x| x.pass).count() as f32 / v.len() as f32 };
    let (mut good, mut bad) = (0.0, 0.0);
    let mut by: BTreeMap<&str, (usize, usize, Vec<String>)> = BTreeMap::new();
    for g in 0..GENRES.len() {
        let mut s = song(g, 0, g * 3); good += kept(&s);
        let mut r = Rng::new(g as u64 + 1);
        let mut mix = |n: usize| { let mut v: Vec<usize> = (0..n).collect(); for i in (1..n).rev() { v.swap(i, r.below(i + 1)) } v };
        let p: Vec<i32> = s.tracks[0].iter().map(|n| n.pitch).collect();
        for (n, k) in s.tracks[0].iter_mut().zip(mix(p.len())) { n.pitch = p[k] }
        let c: Vec<_> = s.chords.iter().map(|c| c.chord.clone()).collect();
        for (x, k) in s.chords.iter_mut().zip(mix(c.len())) { x.chord = c[k].clone() }
        bad += kept(&s);
        for x in check(&s) { let e = by.entry(x.name).or_default(); e.0 += 1; e.1 += x.pass as usize; e.2.push(x.found) }
    }
    for (k, v) in &by { println!("scrambled: {k:32} {}/{}  {}", v.1, v.0, v.2.iter().take(6).cloned().collect::<Vec<_>>().join("; ")) }
    let n = GENRES.len() as f32;
    // Rhythm, form and the set of chords survive this treatment, so the rules about those still pass.
    println!("rules kept: as composed {:.0}%, scrambled {:.0}%", good / n * 100.0, bad / n * 100.0);
    assert!(good / n > 0.95 && bad / n < 0.82);
    for x in ["Surprise in the right amount", "The tune moves in small steps", "The tune repeats itself"] { assert!(by[x].1 * 4 < by[x].0, "{x} does not notice scrambled notes") }
}
