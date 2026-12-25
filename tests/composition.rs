//! Checks that every genre/function pair obeys the theory rules and that seeds give distinct songs.
use rayon::prelude::*;
use musicmaker::compose::{profile::*, *};
use std::collections::HashSet;

fn song(g: usize, f: usize, seed: &str) -> Song {
    compose(&Settings { genre: g, function: f, bpm: GENRES[g].bpm.1 as f32, seed: seed.into(), ..Default::default() })
}

#[test]
fn every_combination_is_valid() {
    (0..GENRES.len() * FUNCTIONS.len()).into_par_iter().for_each(|i| {
        { let (g, f) = (i % GENRES.len(), i / GENRES.len());
            for k in 0..4 {
                let s = song(g, f, &format!("v{k}"));
                let id = format!("{} / {} / v{k}", GENRES[g].name, FUNCTIONS[f].name);
                assert!(!s.tracks[0].is_empty(), "{id}: no melody");
                assert!(s.tracks[2].len() + s.tracks[3].len() + s.tracks[4].len() > 0, "{id}: no harmony");
                let want = FUNCTIONS[f].secs as f64;
                assert!(s.duration_secs() > want * 0.45 && s.duration_secs() < want * 1.8 + 8.0, "{id}: {:.0}s, wanted {want}", s.duration_secs());
                for (t, tr) in s.tracks.iter().enumerate() {
                    for n in tr {
                        assert!(n.start >= 0.0 && n.start + n.dur <= s.total_beats + 1e-6, "{id}: track {t} note outside the song");
                        assert!(n.pitch >= 24 && n.pitch <= 108, "{id}: track {t} pitch {}", n.pitch);
                    }
                }
                let mut t = 0.0;
                for c in &s.chords { assert!((c.start - t).abs() < 1e-6, "{id}: chord gap at {t}"); t = c.start + c.dur; assert!(!c.voicing.is_empty()) }
                assert!((t - s.total_beats).abs() < 1e-6, "{id}: chords end at {t}, song at {}", s.total_beats);
            }
        }
    });
}

#[test]
fn melodies_follow_the_harmony() {
    let (mut strong, mut good, mut leaps, mut fixed) = (0.0, 0.0, 0.0, 0.0);
    let all: Vec<Song> = (0..GENRES.len() * 12).into_par_iter().map(|i| song(i / 12, 0, &format!("m{}", i % 12))).collect();
    {
        for s in &all {
            let w = s.meter.weights();
            for p in &s.phrases {
                for n in &p.notes {
                    let st = (n.start * 4.0).round() as usize % s.meter.steps();
                    let c = s.chord_at(n.start);
                    if w[st] >= 0.6 && n.dur >= 0.5 { strong += 1.0; if c.chord.contains(n.pitch - c.key) { good += 1.0 } }
                }
                for q in p.notes.windows(3) { let (a, b) = (q[1].pitch - q[0].pitch, q[2].pitch - q[1].pitch); if a.abs() > 7 { leaps += 1.0; if b.signum() != a.signum() || b.abs() < 5 { fixed += 1.0 } } }
            }
        }
    }
    println!("chord tones on strong beats {:.1}%, leaps balanced {:.1}%", 100.0 * good / strong, 100.0 * fixed / leaps);
    // In chart songs about two thirds of these notes belong to the chord. All of them would sound like a broken chord,
    // far fewer like a wrong one. Held clashes are ruled out in tests/appeal.rs.
    assert!((0.6..0.95).contains(&(good / strong)));
    assert!(fixed / leaps > 0.85);
}

#[test]
fn same_seed_same_song_and_modules_reroll_alone() {
    let a = song(0, 0, "x");
    let b = song(0, 0, "x");
    assert_eq!(a.tracks, b.tracks);
    let mut st = a.settings.clone();
    st.rolls[M_BASS] = 1;
    let c = compose(&st);
    assert_ne!(a.tracks[5], c.tracks[5]);
    for t in [0, 2, 3, 4, 6, 7] { assert_eq!(a.tracks[t], c.tracks[t]) }
    st.rolls = [0; 7];
    st.rolls[M_MELODY] = 1;
    let d = compose(&st);
    assert_ne!(a.tracks[0], d.tracks[0]);
    assert_eq!(a.tracks[6], d.tracks[6]);
}

/// Hook melody as (interval, onset gap) pairs.
fn hook(s: &Song) -> Vec<(i32, i32)> {
    let i = s.sections.iter().position(|x| x.kind.is_hook()).or(s.phrases.first().map(|p| p.section)).unwrap();
    assert!(s.phrases.iter().any(|p| p.section == i && p.notes.len() > 1), "no melody to compare");
    let ns: Vec<Note> = s.phrases.iter().filter(|p| p.section == i).take(2).flat_map(|p| p.notes.clone()).collect();
    ns.windows(2).map(|w| (w[1].pitch - w[0].pitch, ((w[1].start - w[0].start) * 4.0).round() as i32)).collect()
}
/// 1 - normalised edit distance.
fn sim<T: PartialEq>(a: &[T], b: &[T]) -> f32 {
    let mut d: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut p = d[0]; d[0] = i;
        for j in 1..=b.len() { let t = d[j]; d[j] = (d[j] + 1).min(d[j - 1] + 1).min(p + (a[i - 1] != b[j - 1]) as usize); p = t }
    }
    1.0 - d[b.len()] as f32 / a.len().max(b.len()).max(1) as f32
}
fn jaccard(a: &HashSet<(i32, i32)>, b: &HashSet<(i32, i32)>) -> f32 { a.intersection(b).count() as f32 / a.union(b).count().max(1) as f32 }

fn diversity(g: usize, f: usize) {
    struct F { hook: Vec<(i32, i32)>, prog: Vec<(i32, i32)>, drums: HashSet<(i32, i32)>, bass: HashSet<(i32, i32)>, form: Vec<Kind>, key: i32 }
    let v: Vec<F> = (0..100).into_par_iter().map(|k| {
        let s = song(g, f, &format!("seed-{k}"));
        let mut seen = HashSet::new();
        let prog = s.sections.iter().enumerate().filter(|(_, x)| seen.insert(x.material)).flat_map(|(i, _)| s.chords.iter().filter(move |c| c.section == i).take(8).map(|c| (c.chord.root, (c.dur * 4.0) as i32)).collect::<Vec<_>>()).collect();
        let bar = s.meter.steps() as i32 * 2;
        let busy = s.sections.iter().max_by(|a, b| a.energy.total_cmp(&b.energy)).unwrap();
        let a = busy.start_bar as f64 * s.bar_beats();
        let pat = |t: usize| s.tracks[t].iter().filter(|n| n.start >= a && n.start < a + s.bar_beats() * 2.0).map(|n| (((n.start - a) * 4.0).round() as i32 % bar, if t == 5 { (n.pitch - s.key).rem_euclid(12) } else { n.pitch })).collect::<HashSet<_>>();
        F { hook: hook(&s), prog, drums: pat(6), bass: pat(5), form: s.sections.iter().map(|x| x.kind).collect(), key: s.key }
    }).collect();
    let (mut tot, mut n, mut worst, mut close, mut same_hook) = (0.0, 0.0, 0.0f32, 0, 0);
    for i in 0..v.len() { for j in 0..i {
        let (a, b) = (&v[i], &v[j]);
        let h = sim(&a.hook, &b.hook);
        let s = 0.35 * h + 0.25 * sim(&a.prog, &b.prog) + 0.12 * jaccard(&a.drums, &b.drums) + 0.13 * jaccard(&a.bass, &b.bass) + 0.1 * sim(&a.form, &b.form) + 0.05 * (a.key == b.key) as i32 as f32;
        tot += s; n += 1.0; worst = worst.max(s); if s > 0.6 { close += 1 } if h > 0.8 { same_hook += 1; println!("  seeds {j} and {i}: {:?} / {:?}", a.hook, b.hook) }
    } }
    println!("{:16} {:20} mean {:.3}  worst pair {:.3}  pairs>0.6: {close}  near-identical hooks: {same_hook}", GENRES[g].name, FUNCTIONS[f].name, tot / n, worst);
    assert!(tot / n < 0.32, "songs too alike on average");
    assert!(worst < 0.72, "two seeds are almost the same song");
    assert_eq!(same_hook, 0, "hook melody repeated between seeds");
}
#[test]
fn hundred_songs_differ_vocal_genres() { for g in [0, 1, 8, 11, 15] { diversity(g, 0) } }
#[test]
fn hundred_songs_differ_club_genres() { for g in [3, 4, 5, 6, 9] { diversity(g, 1) } }
#[test]
fn hundred_songs_differ_scoring_genres() { for (g, f) in [(18, 2), (19, 2), (20, 6), (21, 3), (14, 0), (13, 0)] { diversity(g, f) } }

#[test]
fn meters_stay_true_to_genre() {
    for (g, x) in GENRES.iter().enumerate() {
        let n = (0..200).into_par_iter().filter(|i| compose(&Settings { genre: g, bpm: x.bpm.1 as f32, seed: format!("m{i}"), length: Some(30), ..Default::default() }).meter == musicmaker::theory::Meter::M44).count();
        let (w, t): (f32, f32) = x.meters.iter().fold((0.0, 0.0), |(w, t), m| (w + if m.0 == musicmaker::theory::Meter::M44 { m.1 } else { 0.0 }, t + m.1));
        println!("{:15} {n}/200 in 4/4, profile {:.0}%", x.name, 100.0 * w / t);
        assert!((n as f32 / 200.0 - w / t).abs() < 0.15, "{}", x.name);
    }
}
