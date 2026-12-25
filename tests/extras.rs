//! Tempo changes, added layers and instruments brought in by the user.
use musicmaker::audio::{import, instruments, mix::*, SR};
use musicmaker::compose::{layer::*, profile::*, tempo::*, *};
use musicmaker::voice::{align::*, sing::*, PRESETS};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

fn st(g: usize, f: usize, seed: &str) -> Settings { Settings { genre: g, function: f, bpm: GENRES[g].bpm.1 as f32, seed: seed.into(), ..Default::default() } }

#[test]
fn tempo_maps_convert_both_ways() {
    let m = TempoMap::new(&[(0.0, 16.0, 90.0, 90.0), (16.0, 20.0, 90.0, 135.0), (20.0, 40.0, 135.0, 135.0), (40.0, 44.0, 135.0, 60.0)]);
    assert!((m.secs(16.0) - 16.0 * 60.0 / 90.0).abs() < 1e-9);
    // A linear ramp takes the logarithmic mean of its tempos.
    assert!((m.secs(20.0) - m.secs(16.0) - 4.0 * 60.0 * (135.0f64 / 90.0).ln() / 45.0).abs() < 1e-9);
    let mut last = -1.0;
    for i in -8..400 { let b = i as f64 * 0.125; let t = m.secs(b); assert!(t > last || i == -8, "time runs backwards at {b}"); last = t; assert!((m.beat(t) - b).abs() < 1e-6, "{b} -> {t} -> {}", m.beat(t)) }
}

#[test]
fn songs_change_tempo_between_sections() {
    let seen: [std::sync::atomic::AtomicUsize; 5] = Default::default();
    (0..GENRES.len() * FUNCTIONS.len() * 3).into_par_iter().for_each(|i| { let (g, f, k) = (i % GENRES.len(), i / GENRES.len() % FUNCTIONS.len(), i / GENRES.len() / FUNCTIONS.len()); { {
        for (pi, plan) in TempoPlan::ALL.into_iter().enumerate() {
            let s = compose(&Settings { tempo: plan, ..st(g, f, &format!("t{k}")) });
            let (lo, hi) = s.tempo.range();
            assert!(lo >= 29.9 && hi <= 260.1, "{lo}..{hi}");
            assert!((s.beat(s.duration_secs()) - s.total_beats).abs() < 1e-3);
            if s.tempo.changes() { seen[pi].fetch_add(1, std::sync::atomic::Ordering::Relaxed); }
            if plan == TempoPlan::Steady { assert!(!s.tempo.changes()) }
        }
    } } });
    let seen = seen.map(|x| x.into_inner());
    println!("songs with tempo changes out of {}: {:?} for {:?}", GENRES.len() * FUNCTIONS.len() * 3, seen, TempoPlan::ALL.map(|p| p.name()));
    assert!(seen[2] > 800 && seen[3] > 800 && seen[4] > 800);
    // Left to the seed, club tracks mostly hold still while film music moves.
    let share = |g: &str, f: &str| { let (g, f) = (GENRES.iter().position(|x| x.name == g).unwrap(), FUNCTIONS.iter().position(|x| x.name.starts_with(f)).unwrap()); (0..100).into_par_iter().filter(|k| compose(&st(g, f, &format!("a{k}"))).tempo.changes()).count() };
    let (club, film, pop) = (share("Techno", "Dance"), share("Cinematic", "Movie"), share("Pop", "Performance"));
    println!("seeded tempo changes: techno {club}%, pop {pop}%, film {film}%");
    assert!(club < 25 && film > 70 && (30..90).contains(&pop));
}

#[test]
fn hand_set_tempos_win_and_notes_stay() {
    let a = compose(&st(0, 0, "by hand"));
    let mut set = a.settings.clone(); set.section_bpm.insert(1, 171.0); set.section_bpm.insert(2, 66.0);
    let b = compose(&set);
    assert_eq!(a.tracks, b.tracks, "tempo must not change the notes");
    let at = |i: usize| (b.sections[i].start_bar as f64 + 0.1) * b.bar_beats();
    assert_eq!(b.tempo.bpm(at(1)).round(), 171.0); assert_eq!(b.tempo.bpm(at(2)).round(), 66.0);
    assert_eq!(b.bpm_text().split('–').count(), 2);
    // Without gliding, the change falls exactly on the bar line.
    set.tempo_glide = false; let c = compose(&set);
    let x = c.sections[2].start_bar as f64 * c.bar_beats();
    assert_eq!(c.tempo.bpm(x - 0.01).round(), 171.0); assert_eq!(c.tempo.bpm(x).round(), 66.0);
}

/// Onset times of the drum stem must land where the tempo map says.
#[test]
fn audio_follows_the_tempo_map() {
    let f = FUNCTIONS.iter().position(|f| f.name == "Social short").unwrap();
    let mut set = Settings { length: Some(30), tempo: TempoPlan::Steady, ..st(4, f, "clock") };
    let n = compose(&set).sections.len(); for i in 0..n { set.section_bpm.insert(i, [90.0, 140.0][i % 2]); }
    let mut s = compose(&set); s.swing = 0.0;
    s.tracks[6] = (0..(s.total_beats / 2.0) as usize).map(|i| Note::new(i as f64 * 2.0, 0.2, 37, 0.9)).collect();
    let mut stems: Vec<Option<Stem>> = (0..STEMS).map(|_| None).collect();
    let mut cfg = defaults(&s); cfg[6].inst = "kit_909".into(); cfg[6].space = 0.0;
    stems[6] = Some(render_stem(&s, 6, &cfg[6], &[]));
    let b = mixdown(&s, &stems, &cfg);
    let top = b.peak(); let mut off = 0.0f64;
    for note in &s.tracks[6] {
        let t = s.onset(note.start); let i = (t * SR as f64) as usize;
        let from = i.saturating_sub(4000); let hit = (from..(i + 4000).min(b.len())).find(|k| b.l[*k].abs() > top * 0.25).expect("a hit near every written beat");
        off = off.max((hit as f64 / SR as f64 - t).abs());
    }
    println!("largest distance from the written time: {:.1} ms", off * 1000.0);
    assert!(off < 0.03);
}

#[test]
fn singing_works_through_tempo_changes() {
    let f = FUNCTIONS.iter().position(|f| f.name == "Social short").unwrap();
    let mut set = Settings { length: Some(25), ..st(0, f, "voice check") };
    let n = compose(&set).sections.len(); for i in 0..n { set.section_bpm.insert(i, [80.0, 128.0][i % 2]); }
    let s = compose(&set); let sc = align(&s, "[Chorus]\nHold on to the light tonight\nWe are running through the fire\n[Verse]\nWalking home beneath the silver moon");
    assert!(!sc.lines.is_empty());
    let b = sing(&s, &sc, &PRESETS[0].1, song_len(&s));
    let rms = |a: f64, z: f64| { let (a, z) = ((a * SR as f64) as usize, ((z * SR as f64) as usize).min(b.len())); (b.l[a..z].iter().map(|x| x * x).sum::<f32>() / (z - a) as f32).sqrt() };
    for l in &sc.lines { let (a, z) = (s.onset(l[0].start), s.onset(l.last().unwrap().start + l.last().unwrap().dur)); assert!(rms(a, z) > 0.01, "line at {a:.1}s is silent") }
}

#[test]
fn every_layer_fits_every_genre() {
    (0..GENRES.len() * 3).into_par_iter().for_each(|i| { let (g, k) = (i / 3, i % 3); {
        let s = compose(&st(g, k * 2, &format!("l{k}")));
        for part in Part::ALL { for place in Place::ALL { for octave in [-1, 0, 1] {
            let v = notes(&s, &Layer { part, octave, place, roll: k as u32 });
            let on = sections(&s, place);
            for n in &v { assert!(n.start >= 0.0 && n.start < s.total_beats && n.dur > 0.0 && n.start + n.dur <= s.total_beats + 1e-6 && n.vel <= 1.0, "{part:?}"); if n.start < s.sections.iter().map(|x| x.bars).sum::<usize>() as f64 * s.bar_beats() - 1e-6 { assert!(on[s.section_at(n.start)]) } }
            if place == Place::Everywhere && !matches!(part, Part::Double(_)) { assert!(!v.is_empty(), "{} {part:?} is empty", GENRES[g].name) }
        } } }
        // Generated pitched parts agree with the chords.
        for part in [Part::Harmony, Part::Ostinato, Part::Runs, Part::Stabs, Part::Line] {
            let v = notes(&s, &Layer { part, octave: 0, place: Place::Everywhere, roll: 1 });
            let long: Vec<&Note> = v.iter().filter(|n| n.dur >= 0.7).collect();
            let ok = long.iter().filter(|n| { let c = s.chord_at(n.start); c.chord.contains(n.pitch - c.key) }).count();
            assert!(ok as f32 >= long.len() as f32 * 0.85, "{} {part:?}: {ok}/{}", GENRES[g].name, long.len());
        }
        let a = notes(&s, &Layer { part: Part::Ostinato, octave: 0, place: Place::Everywhere, roll: 0 }); let b = notes(&s, &Layer { part: Part::Ostinato, octave: 0, place: Place::Everywhere, roll: 1 });
        assert_ne!(a, b, "a new pattern should differ");
    } });
}

#[test]
fn layers_render_and_mix() {
    let f = FUNCTIONS.iter().position(|f| f.name == "Social short").unwrap();
    let s = compose(&Settings { length: Some(15), ..st(0, f, "stack") });
    let mut cfg = defaults(&s); let plain = mixdown(&s, &render_all(&s, &cfg, &[]), &cfg);
    for p in Part::ALL { let role = p.role(); let l = instruments::for_role(role); cfg.push(TrackCfg { inst: l[l.len() / 2].id.to_string(), layer: Some(Layer { part: p, octave: 0, place: Place::Everywhere, roll: 0 }), ..Default::default() }) }
    let stems = render_all(&s, &cfg, &[]);
    assert_eq!(stems.len(), cfg.len());
    for i in STEMS..cfg.len() { let l = cfg[i].layer.unwrap(); if !notes(&s, &l).is_empty() { assert!(!stems[i].as_ref().unwrap().silent, "{} is silent", l.part.name()) } }
    let m = mixdown(&s, &stems, &cfg);
    assert!(m.l.iter().all(|x| x.is_finite()) && m.peak() <= 0.9 && m.l != plain.l);
    // The mixer survives a round trip through a project file.
    let t = serde_json::to_string(&cfg).unwrap(); assert_eq!(serde_json::from_str::<Vec<TrackCfg>>(&t).unwrap(), cfg);
}

// ---------------------------------------------------------------- files

fn tone(hz: f32, secs: f32, amp: f32) -> Vec<f32> { (0..(secs * SR) as usize).map(|i| { let t = i as f32 / SR; let p = std::f32::consts::TAU * hz * t; amp * (p.sin() + 0.4 * (2.0 * p).sin() + 0.2 * (3.0 * p).sin()) * (-t * 1.5).exp() * (t / 0.003).min(1.0) }).collect() }
fn hiss(secs: f32) -> Vec<f32> { let mut r = musicmaker::rng::Rng::new(3); (0..(secs * SR) as usize).map(|i| (r.f() - 0.5) * (-(i as f32) / SR * 20.0).exp()).collect() }
fn chunk(id: &[u8], d: &[u8]) -> Vec<u8> { let mut o = id.to_vec(); o.extend((d.len() as u32).to_le_bytes()); o.extend(d); if d.len() % 2 == 1 { o.push(0) } o }
fn riff(kind: &[u8], body: Vec<u8>) -> Vec<u8> { let mut b = kind.to_vec(); b.extend(body); chunk(b"RIFF", &b) }
fn save_wav(p: &Path, ch: &[Vec<f32>], bits: u16) {
    let mut f = vec![]; let tag: u16 = if bits == 32 { 3 } else { 1 }; let w = bits / 8 * ch.len() as u16;
    f.extend(tag.to_le_bytes()); f.extend((ch.len() as u16).to_le_bytes()); f.extend(44100u32.to_le_bytes()); f.extend((44100 * w as u32).to_le_bytes()); f.extend(w.to_le_bytes()); f.extend(bits.to_le_bytes());
    let mut d = vec![]; for i in 0..ch[0].len() { for c in ch { match bits { 16 => d.extend(((c[i] * 32000.0) as i16).to_le_bytes()), 24 => d.extend(&((c[i] * 8000000.0) as i32).to_le_bytes()[..3]), _ => d.extend(c[i].to_le_bytes()) } } }
    std::fs::write(p, riff(b"WAVE", [chunk(b"fmt ", &f), chunk(b"data", &d)].concat())).unwrap();
}
struct Tmp(PathBuf);
impl Tmp { fn new(n: &str) -> Tmp { let p = std::env::temp_dir().join(format!("mm-{n}-{}", std::process::id())); std::fs::create_dir_all(&p).unwrap(); Tmp(p) } }
impl Drop for Tmp { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

/// Pitch that an instrument really produces for a written note, in cents from it.
fn cents(id: &str, note: i32) -> f32 {
    let b = musicmaker::audio::sampler::render(id, &Note::new(0.0, 1.0, note, 0.8), 0.7, false, 1.0);
    let w = import::Wave { channels: vec![b.l.iter().zip(&b.r).map(|(a, b)| a + b).collect()], rate: SR, root: None, lp: None };
    (import::pitch(&w).unwrap_or_else(|| panic!("{id} has no pitch at {note}")) - note as f32) * 100.0
}

#[test]
fn single_samples_and_folders_become_instruments() {
    let d = Tmp::new("samples");
    // One sample a third of a semitone flat, no name to go by: pitch and tuning are heard.
    let p = d.0.join("lead.wav"); let t = tone(220.0 * 2f32.powf(-0.33 / 12.0), 1.2, 0.5); save_wav(&p, &[t.clone(), t], 24);
    let u = import::add(&p).unwrap(); assert_eq!(u.len(), 1); assert!(!u[0].kit && !u[0].shot);
    for n in [50, 57, 64] { let c = cents(&u[0].id, n); assert!(c.abs() < 8.0, "{n}: {c} cents") }
    // A keyboard map from note names.
    let m = d.0.join("map"); std::fs::create_dir(&m).unwrap();
    for (n, k) in [("Pno_C3", 48), ("Pno_F#3", 54), ("Pno_C4", 60)] { save_wav(&m.join(format!("{n}.wav")), &[tone(440.0 * 2f32.powf((k as f32 - 69.0) / 12.0), 1.0, 0.5)], 16) }
    let u = import::add(&m).unwrap(); assert_eq!(u.len(), 1);
    for n in [45, 50, 54, 58, 62] { let c = cents(&u[0].id, n); assert!(c.abs() < 8.0, "{n}: {c} cents") }
    // Drum names make a kit; missing pieces borrow a neighbour.
    let k = d.0.join("Crunchy Kit"); std::fs::create_dir(&k).unwrap();
    for (i, n) in ["Kick 01", "snare_tight", "CH_808", "Open Hat", "clap"].iter().enumerate() { save_wav(&k.join(format!("{n}.wav")), &[hiss(0.1 + 0.05 * i as f32)], 32) }
    let u = import::add(&k).unwrap(); assert!(u[0].kit); let id = &u[0].id;
    for (n, want) in [(36, 36), (38, 38), (42, 42), (46, 46), (39, 39), (44, 42), (40, 38)] { assert_eq!(musicmaker::audio::sampler::drum_key(id, n), Some(want)) }
    // A noise burst keeps its pitch wherever it is played.
    let n = d.0.join("zap.wav"); save_wav(&n, &[hiss(0.3)], 16); assert!(import::add(&n).unwrap()[0].shot);
    // Everything shows up where it belongs and plays in a song.
    let mine: Vec<_> = import::all().into_iter().filter(|u| u.file.starts_with(&d.0)).collect(); assert_eq!(mine.len(), 4);
    let f = FUNCTIONS.iter().position(|f| f.name == "Social short").unwrap(); let s = compose(&Settings { length: Some(12), ..st(0, f, "mine") });
    for u in &mine { for (i, r) in [(2, Role::Chords), (6, Role::Drums)] { let offered = instruments::for_role(r).iter().any(|x| x.id == u.id); assert_eq!(offered, if i == 6 { u.kit || u.shot } else { !u.kit }); if offered { assert!(!render_stem(&s, i, &TrackCfg { inst: u.id.clone(), ..Default::default() }, &[]).silent, "{}", u.name) } } }
    // Forgetting a file falls back to a bundled instrument.
    let mut cfg = defaults(&s); cfg[2].inst = mine[0].id.clone(); import::remove(&mine[0].file); let lost = heal(&mut cfg, &s); assert_eq!(lost.len(), 1); assert_eq!(cfg[2].inst, s.suggested[2]);
}

#[test]
fn sfz_instruments_load() {
    let d = Tmp::new("sfz"); std::fs::create_dir(d.0.join("Samples")).unwrap();
    save_wav(&d.0.join("Samples/low note.wav"), &[tone(130.81, 1.0, 0.5)], 16);
    save_wav(&d.0.join("Samples/High.wav"), &[tone(523.25, 1.0, 0.5), tone(523.25, 1.0, 0.4)], 16);
    std::fs::write(d.0.join("inc.txt"), "<region> sample=high.wav lokey=$MID hikey=127 pitch_keycenter=c5 // comment\n").unwrap();
    std::fs::write(d.0.join("Thing.sfz"), "/* block\ncomment */\n#define $MID 66\n<control> default_path=samples\\\n<global> ampeg_release=0.2 volume=-3\n<group> trigger=attack\n<region> sample=low note.wav lokey=0 hikey=65 pitch_keycenter=48\n#include \"inc.txt\"\n<group> trigger=release\n<region> sample=low note.wav key=20\n<region> sample=low note.wav lokey=0 hikey=65 locc64=64 pitch_keycenter=10\n").unwrap();
    let u = import::add(&d.0.join("Thing.sfz")).unwrap();
    assert!(u.len() == 1 && u[0].name == "Thing" && !u[0].kit);
    for n in [48, 55, 60, 66, 72, 76] { let c = cents(&u[0].id, n); assert!(c.abs() < 8.0, "{n}: {c} cents") }
    std::fs::write(d.0.join("Broken.sfz"), "<region> sample=gone.wav").unwrap();
    assert!(import::add(&d.0.join("Broken.sfz")).unwrap_err().contains("not found"));
}

#[test]
fn soundfonts_load() {
    // A tiny two-preset SoundFont: a looped tone on C4 and a drum kit with one key.
    let d = Tmp::new("sf2"); let hz = 261.626; let per = SR / hz; let n = (per * 40.0).round() as usize;
    let pcm: Vec<i16> = (0..n + 400).map(|i| ((std::f32::consts::TAU * i as f32 / per).sin() * 16000.0) as i16).collect();
    let le: Vec<u8> = pcm.iter().chain(&[0i16; 46]).flat_map(|x| x.to_le_bytes()).collect();
    let name = |s: &str| { let mut v = s.as_bytes().to_vec(); v.resize(20, 0); v };
    let w = |v: &[u16]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>(); let l = |v: &[u32]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
    let ph = |s: &str, p: u16, b: u16, bag: u16| [name(s), w(&[p, b, bag]), l(&[0, 0, 0])].concat();
    let shdr = [name("tone"), l(&[0, n as u32 + 400, (per * 10.0).round() as u32, n as u32, 44100]), vec![60, 0], w(&[0, 1]), name("EOS"), l(&[0; 5]), vec![0, 0], w(&[0, 0])].concat();
    let pdta = [chunk(b"phdr", &[ph("Test Tone", 5, 0, 0), ph("Test Kit", 0, 128, 1), ph("EOP", 0, 0, 2)].concat()), chunk(b"pbag", &w(&[0, 0, 1, 0, 2, 0])), chunk(b"pmod", &[0; 10]), chunk(b"pgen", &w(&[41, 0, 41, 1, 0, 0])),
        chunk(b"inst", &[name("a"), w(&[0]), name("b"), w(&[1]), name("EOI"), w(&[2])].concat()), chunk(b"ibag", &w(&[0, 0, 2, 0, 4, 0])), chunk(b"imod", &[0; 10]), chunk(b"igen", &w(&[54, 1, 53, 0, 43, 36 | 36 << 8, 53, 0, 0, 0])), chunk(b"shdr", &shdr)].concat();
    let list = |k: &[u8], b: Vec<u8>| chunk(b"LIST", &[k.to_vec(), b].concat());
    let p = d.0.join("tiny.sf2"); std::fs::write(&p, riff(b"sfbk", [list(b"INFO", chunk(b"ifil", &w(&[2, 1]))), list(b"sdta", chunk(b"smpl", &le)), list(b"pdta", pdta)].concat())).unwrap();
    let u = import::add(&p).unwrap();
    assert_eq!(u.iter().map(|u| (u.name.as_str(), u.kit)).collect::<Vec<_>>(), [("Test Tone", false), ("Test Kit", true)]);
    for n in [55, 60, 67] { let c = cents(&u[0].id, n); assert!(c.abs() < 8.0, "{n}: {c} cents") }
    // The loop sustains far past the end of the sample.
    let b = musicmaker::audio::sampler::render(&u[0].id, &Note::new(0.0, 1.0, 60, 0.8), 3.0, false, 1.0);
    assert!(b.l[(2.8 * SR) as usize..(2.9 * SR) as usize].iter().any(|x| x.abs() > 0.05));
    // Cut short at every size, it is refused or read without crashing.
    let full = std::fs::read(&p).unwrap(); let q = d.0.join("cut.sf2");
    for k in 0..60 { std::fs::write(&q, &full[..full.len() * k / 60]).unwrap(); if let Ok(v) = import::add(&q) { for u in v { musicmaker::audio::sampler::render(&u.id, &Note::new(0.0, 1.0, 60, 0.8), 0.1, false, 1.0); } } }
}

#[test]
fn damaged_files_are_refused_politely() {
    let d = Tmp::new("bad"); let mut r = musicmaker::rng::Rng::new(9);
    let good = d.0.join("ok.wav"); save_wav(&good, &[tone(300.0, 0.3, 0.5)], 16); let ok = std::fs::read(&good).unwrap();
    let mut errs = vec![];
    for e in ["wav", "flac", "ogg", "sf2", "sfz", "txt"] {
        let p = d.0.join(format!("junk.{e}")); std::fs::write(&p, (0..5000).map(|_| r.below(256) as u8).collect::<Vec<_>>()).unwrap();
        errs.push(import::add(&p).unwrap_err()); std::fs::write(&p, b"").unwrap(); assert!(import::add(&p).is_err());
    }
    println!("{}", errs.join("\n"));
    // Flipping bytes in a valid header never panics.
    let res: Vec<bool> = (0..300u64).into_par_iter().map(|i| { let mut r = musicmaker::rng::Rng::new(i); let mut b = ok.clone(); for _ in 0..3 { let k = r.below(60); b[k] = r.below(256) as u8 } let p = d.0.join(format!("f{i}.wav")); std::fs::write(&p, b).unwrap(); import::read_audio(&p).is_ok() }).collect();
    assert_eq!(res.len(), 300);
    assert!(import::add(&d.0.join("missing.sf2")).is_err());
    let e = d.0.join("empty"); std::fs::create_dir(&e).unwrap(); assert!(import::add(&e).unwrap_err().contains("no SF2"));
}
