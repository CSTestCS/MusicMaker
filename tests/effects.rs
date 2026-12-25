//! Vocal effects must do what they say, keep the level, stay in time and leave the rest of the song alone.
use musicmaker::audio::{fx, mix::*, Buf, SR};
use musicmaker::compose::{compose, layer::Place, profile::*, Settings, Song};
use musicmaker::voice::{align::*, effects::*, sing::*, VoiceCfg, PRESETS};
use rayon::prelude::*;

const LYRICS: &str = "[Verse]\nWalking home beneath the silver moon\nEvery window hums a different tune\n\n[Chorus]\nHold on to the light tonight\nWe are running through the fire";
fn song(genre: usize, seed: &str) -> Song { lasting(genre, seed, 40) }
fn lasting(genre: usize, seed: &str, secs: u32) -> Song { compose(&Settings { genre, seed: seed.into(), length: Some(secs), bpm: 100.0, ..Default::default() }) }
fn look(n: &str) -> Effects { looks().into_iter().find(|l| l.0 == n).unwrap().2 }
fn mono(b: &Buf) -> Vec<f32> { b.l.iter().zip(&b.r).map(|(l, r)| 0.5 * (l + r)).collect() }
fn energy(v: &[f32]) -> f32 { v.iter().map(|x| x * x).sum::<f32>() }

/// Pitch in semitones every 10 ms where the voice is clearly periodic, by autocorrelation around the written note.
fn heard(s: &Song, sc: &Score, y: &[f32]) -> Vec<(f32, f32, f32)> {
    let shift = { let m: f64 = sc.lines.iter().flatten().map(|n| n.pitch as f64 * n.dur).sum::<f64>() / sc.lines.iter().flatten().map(|n| n.dur).sum::<f64>(); ((67 - m as i32) as f32 / 12.0).round() * 12.0 };
    let mut out = vec![];
    for l in &sc.lines { for n in l {
        let (a, z) = (s.onset(n.start) as f32, s.onset(n.start + n.dur) as f32); let p = n.pitch as f32 + shift; let mut t = a + 0.03;
        while t < z - 0.04 {
            let i = (t * SR) as usize; let w = 900; if i + 3 * w > y.len() { break }
            let ac = |st: f32| { let lag = SR / (440.0 * 2f32.powf((st - 69.0) / 12.0)); let (mut x, mut e) = (0.0, 0.0); for k in 0..w { let q = (i + k) as f32 + lag; let j = q as usize; let f = q - j as f32; let v = y[j] * (1.0 - f) + y[j + 1] * f; x += y[i + k] * v; e += v * v } x / (e * energy(&y[i..i + w])).sqrt().max(1e-6) };
            let b = (-60..=60).map(|k| { let st = p + k as f32 * 0.05; (st, ac(st)) }).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
            if b.1 > 0.93 { out.push((t, b.0, p)) } t += 0.01;
        }
    } }
    out
}
fn off(v: &[(f32, f32, f32)]) -> f32 { let mut d: Vec<f32> = v.iter().map(|x| (x.1 - x.1.round()).abs()).collect(); d.sort_by(f32::total_cmp); d[d.len() * 8 / 10] }

#[test]
fn auto_tune_pulls_the_voice_onto_notes() {
    let s = song(0, "tuned"); let sc = align(&s, LYRICS); let n = song_len(&s);
    // A loose singer with wide vibrato gives the effect something to do.
    let v = VoiceCfg { tune: 0.0, vib_depth: 0.8, vib_delay: 0.1, glide: 0.7, double: 0.0, harmony: 0.0, ..PRESETS[0].1.clone() };
    let take = |t: Tune| { let e = Effects { tune: t, ..Default::default() }; heard(&s, &sc, &mono(&perform(&s, &sc, &v, &e, n, &mut Cache::new()))) };
    let plain = take(Tune::default());
    let r: Vec<Vec<_>> = vec![Tune { on: true, notes: 1, ..Default::default() }, Tune { on: true, notes: 0, ..Default::default() }, Tune { on: true, notes: 1, speed: 60.0, human: 0.6, ..Default::default() }].into_iter().map(take).collect();
    println!("distance from a note, 80th percentile in semitones: plain {:.2}, hard {:.2}, melody {:.2}, gentle {:.2} ({} frames)", off(&plain), off(&r[0]), off(&r[1]), off(&r[2]), plain.len());
    assert!(plain.len() > 200);
    assert!(off(&plain) > 0.2 && off(&r[0]) < 0.08 && off(&r[1]) < 0.08);
    assert!(off(&r[2]) > off(&r[0]) + 0.05 && off(&r[2]) < off(&plain), "gentle tuning keeps some life");
    // Set to the melody, the voice sings the written tune.
    let hit = r[1].iter().filter(|x| (x.1 - x.2).abs() < 0.3).count() as f32 / r[1].len() as f32; println!("on the written note {:.0}%", hit * 100.0); assert!(hit > 0.93);
    // Set to the scale, an ordinary singer still sings that tune, with steps in between.
    let e = look("Hard auto-tune"); let v = VoiceCfg { double: 0.0, harmony: 0.0, ..PRESETS[0].1.clone() }; let x = heard(&s, &sc, &mono(&perform(&s, &sc, &v, &e, n, &mut Cache::new())));
    let hit = x.iter().filter(|x| (x.1 - x.2).abs() < 0.3).count() as f32 / x.len() as f32; println!("hard auto-tune on the written note {:.0}%", hit * 100.0); assert!(hit > 0.85);
}

#[test]
fn snapping_follows_the_choice_of_notes() {
    let s = song(11, "snap"); let from = s.total_beats * 0.3; let c = s.chord_at(from + 0.01).clone(); let t0 = s.secs(c.start) as f32; let len = ((s.secs(c.start + c.dur) as f32 - t0) / 0.005) as usize;
    let slide: Vec<f32> = (0..len).map(|k| 58.0 + 12.0 * k as f32 / len as f32).collect();
    let run = |notes: usize, speed: f32| { let mut v = slide.clone(); Snap::new(&s, &Tune { on: true, notes, speed, ..Default::default() }, c.start, c.start + c.dur).apply(&mut v, t0 + 0.002, 0.005, 0.0, |_| 64.0); v };
    let steps = |v: &Vec<f32>| { let mut p: Vec<i32> = v.iter().map(|x| x.round() as i32).collect(); p.dedup(); p };
    let (mel, sca, chr, cho) = (run(0, 0.0), run(1, 0.0), run(2, 0.0), run(3, 0.0));
    assert!(mel.iter().all(|x| *x == 64.0)); assert!([&sca, &chr, &cho].iter().all(|v| v.iter().all(|x| (x - x.round()).abs() < 1e-3)));
    assert!(steps(&cho).iter().all(|p| c.chord.contains(p - c.key)), "{:?}", steps(&cho));
    assert_eq!(steps(&chr).len(), 13); assert!(steps(&cho).len() < steps(&sca).len() && steps(&sca).len() < steps(&chr).len());
    // Rising steadily, never chattering between two notes.
    for v in [&sca, &chr, &cho] { assert!(steps(v).windows(2).all(|w| w[1] > w[0])) }
    let slow = run(1, 120.0); assert!(slow.windows(2).all(|w| (w[1] - w[0]).abs() < 0.3));
}

#[test]
fn every_preset_is_clean_level_and_different() {
    let s = song(0, "looks"); let sc = align(&s, LYRICS); let n = song_len(&s); let v = PRESETS[0].1.clone();
    let mut all = looks();
    // Each effect alone at its extremes as well.
    for x in [0.0f32, 1.0] {
        for k in 0..3 { all.push(("vocoder", "", Effects { vocoder: Vocoder { on: true, kind: k, amount: 1.0, clarity: x }, ..Default::default() })); all.push(("drive", "", Effects { drive: Drive { on: true, kind: k, amount: x }, ..Default::default() })) }
        for k in 0..4 { all.push(("motion", "", Effects { motion: Motion { on: true, kind: k, speed: 0.05 + 4.9 * x, depth: 1.0 }, ..Default::default() })); all.push(("gate", "", Effects { gate: Gate { on: true, kind: k, depth: x }, ..Default::default() })) }
        for k in 0..6 { all.push(("echo", "", Effects { echo: Echo { on: true, kind: k, amount: 1.0, repeats: x, ends: x > 0.5 }, ..Default::default() })) }
        for k in 0..5 { all.push(("space", "", Effects { space: Space { on: true, kind: k, amount: x }, ..Default::default() })) }
        all.push(("filter", "", Effects { filter: Filter { on: true, low: 20.0 + 1980.0 * x, high: 18000.0 - 17500.0 * x, peak: 1.0 }, ..Default::default() }));
        all.push(("polish", "", Effects { polish: Polish { on: true, compress: x, deess: x, warmth: x, air: x }, ..Default::default() }));
    }
    let dry = sing(&s, &sc, &v, n); let l0 = fx::loudness(&dry);
    let res: Vec<_> = all.par_iter().map(|(name, _, e)| { let d = if e.tuning().is_some() { perform(&s, &sc, &v, e, n, &mut Cache::new()) } else { dry.clone() }; let t = std::time::Instant::now(); let b = apply(&s, &sc, e, d); (name, e, fx::loudness(&b), b.peak(), t.elapsed().as_secs_f32(), b) }).collect();
    for (name, e, l, p, t, b) in &res {
        println!("{name:18} {:+.1} dB  peak {p:.2}  {t:.2} s", l - l0);
        assert!(b.l.iter().chain(&b.r).all(|x| x.is_finite()) && *p < 4.0, "{name} {e:?}"); assert_eq!(b.len(), n);
        assert!((l - l0).abs() < 5.5, "{name}: {:+.1} dB {e:?}", l - l0);
    }
    for i in 0..looks().len() { for j in 0..i { let (a, b) = (&res[i].5, &res[j].5); let d: f32 = a.l.iter().zip(&b.l).map(|(x, y)| (x - y).powi(2)).sum::<f32>(); let q = energy(&a.l).min(energy(&b.l)); assert!(d > 0.02 * q, "{} and {} sound alike", res[i].0, res[j].0) } }
    for g in GENRES { assert!(usual(g.name) > 0) }
}

#[test]
fn effects_stay_in_their_sections_and_in_time() {
    let s = lasting(0, "placed", 90); let sc = align(&s, LYRICS); let n = song_len(&s); let v = PRESETS[0].1.clone(); let dry = sing(&s, &sc, &v, n);
    // Choruses only: verse lines stay bit for bit the same.
    let e = Effects { place: Place::Hooks, drive: Drive { on: true, kind: 1, amount: 0.7 }, ..Default::default() }; let b = apply(&s, &sc, &e, dry.clone());
    let (mut same, mut changed) = (0, 0);
    for l in &sc.lines { let (a, z) = ((s.onset(l[0].start) * SR as f64) as usize, (s.onset(l.last().unwrap().start) * SR as f64) as usize); let hook = s.sections[s.section_at(l.last().unwrap().start + 0.01)].kind.is_hook(); let d: f32 = (a..z).map(|k| (b.l[k] - dry.l[k]).abs()).sum(); if hook { assert!(d > 1.0); changed += 1 } else { assert!(d < 1e-2, "{d}"); same += 1 } }
    assert!(same > 0 && changed > 0, "{same} {changed}");
    // A bypass is a bypass.
    let off = Effects { bypass: true, ..look("Megaphone") }; assert_eq!(apply(&s, &sc, &off, dry.clone()).l, dry.l); assert!(off.tuning().is_none());
    // An echo arrives one dotted eighth later.
    let e = Effects { echo: Echo { on: true, kind: 3, amount: 1.0, repeats: 0.0, ends: false }, ..Default::default() }; let w = apply(&s, &sc, &e, dry.clone());
    let d: Vec<f32> = w.l.iter().zip(&dry.l).map(|(a, b)| a - b).collect(); let m = mono(&dry); let want = 60.0 / s.sections[s.section_at(sc.lines[0][0].start)].bpm * 0.75 * SR;
    let a = (s.onset(sc.lines[0][0].start) * SR as f64) as usize; let ac = |lag: usize| (a..a + 60000).step_by(3).map(|k| m[k] * d[k + lag]).sum::<f32>();
    let best = ((want * 0.8) as usize..(want * 1.2) as usize).max_by(|x, y| ac(*x).total_cmp(&ac(*y))).unwrap(); println!("echo after {best} samples, expected {want:.0}"); assert!((best as f32 - want).abs() < 60.0);
    // The gate closes on the off half of each sixteenth.
    let e = Effects { gate: Gate { on: true, kind: 1, depth: 1.0 }, ..Default::default() }; let w = apply(&s, &sc, &e, dry.clone()); let (mut open, mut shut) = (0.0, 0.0);
    for l in &sc.lines { let (a, z) = (l[0].start, l.last().unwrap().start); let mut b = (a * 4.0).ceil() / 4.0; while b < z { let i = |x: f64| (s.secs(b + x) * SR as f64) as usize; open += energy(&w.l[i(0.05)..i(0.12)]); shut += energy(&w.l[i(0.17)..i(0.24)]); b += 0.25 } }
    println!("gate open {open:.1} shut {shut:.3}"); assert!(shut < open * 0.02);
}

#[test]
fn the_vocoder_plays_the_chords() {
    let s = song(4, "robot"); let sc = align(&s, LYRICS); let n = song_len(&s); let v = VoiceCfg { double: 0.0, harmony: 0.0, ..PRESETS[0].1.clone() };
    let b = mono(&apply(&s, &sc, &Effects { vocoder: Vocoder { on: true, kind: 0, amount: 1.0, clarity: 0.0 }, ..Default::default() }, sing(&s, &sc, &v, n)));
    let (mut inside, mut outside) = (0.0, 0.0);
    for c in &s.chords { let (a, z) = ((s.secs(c.start) * SR as f64) as usize + 2000, ((s.secs(c.start + c.dur) * SR as f64) as usize).min(n)); if z < a + 12000 || !s.sections.iter().any(|_| true) { continue }
        for p in 53..65 { let f = 440.0 * 2f32.powf((p as f32 - 69.0) / 12.0) / SR * std::f32::consts::TAU; let (mut x, mut y) = (0.0, 0.0); for k in a..z { let t = (k - a) as f32 * f; let w = (std::f32::consts::PI * (k - a) as f32 / (z - a) as f32).sin().powi(2); x += b[k] * w * t.cos(); y += b[k] * w * t.sin() } let q = x * x + y * y; if c.chord.contains(p - c.key) { inside += q } else { outside += q } } }
    println!("energy on chord notes {:.0}%", 100.0 * inside / (inside + outside)); assert!(inside > outside * 6.0);
}

#[test]
fn old_and_damaged_settings_load() {
    let mut e: Effects = serde_json::from_str("{}").unwrap(); assert_eq!(e, Effects::default());
    e = serde_json::from_str(r#"{"tune":{"on":true,"notes":99,"speed":-5},"echo":{"kind":77,"repeats":50},"space":{"kind":9},"filter":{"low":1e9,"high":-3}}"#).unwrap(); e.repair();
    assert!(e.tune.notes < 4 && e.tune.speed == 0.0 && e.echo.kind < 6 && e.echo.repeats == 1.0 && e.space.kind < 5 && e.filter.low == 2000.0 && e.filter.high == 500.0);
    for (n, _, l) in looks() { let mut r = l.clone(); r.repair(); assert_eq!(r, l, "{n}"); let t: Effects = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap(); assert_eq!(t, l) }
}
