//! Every genre, instrument, voice preset and export format produces sound that is usable.
use musicmaker::audio::{fx, instruments, mix::*, SR};
use musicmaker::compose::{profile::*, *};
use musicmaker::voice::{align::*, sing::*, PRESETS, SINGERS};
use rayon::prelude::*;

const LYRICS: &str = "[Chorus]\nHold on to the light tonight\nWe are running through the fire\nNothing in the world can stop us now\nWe are only getting higher";
fn short(genre: usize, seed: &str, length: u32) -> Song {
    let f = FUNCTIONS.iter().position(|f| f.name == "Social short").unwrap();
    compose(&Settings { genre, function: f, bpm: GENRES[genre].bpm.1 as f32, seed: seed.into(), length: Some(length), ..Default::default() })
}

#[test]
fn every_genre_mixes_cleanly() {
    for g in 0..GENRES.len() {
        let s = short(g, "mix check", 20);
        let cfg = defaults(&s);
        let stems = render_all(&s, &cfg, &[]);
        for i in 0..8 { if !s.tracks[i].is_empty() { assert!(!stems[i].as_ref().unwrap().silent, "{} {} is silent with {}", GENRES[g].name, stem_name(i), cfg[i].inst) } }
        let m = mixdown(&s, &stems, &cfg);
        assert!(m.l.iter().chain(&m.r).all(|x| x.is_finite()), "{}", GENRES[g].name);
        let l = fx::loudness(&m);
        assert!((-19.5..=-12.0).contains(&l) && m.peak() <= 0.9, "{}: {l} LUFS, peak {}", GENRES[g].name, m.peak());
        assert_eq!(m.len(), song_len(&s));
    }
}

#[test]
fn every_instrument_sounds_in_every_role() {
    let s = short(0, "instrument check", 12);
    for role in [Role::Lead, Role::Chords, Role::Bass, Role::Drums, Role::Perc] {
        let i = ROLES.iter().position(|r| *r == role).unwrap();
        // Borrow notes for parts this seed leaves out.
        let mut s = s.clone(); if s.tracks[i].is_empty() { s.tracks[i] = s.tracks[if i == 7 { 6 } else { 0 }].clone() }
        let bad: Vec<_> = instruments::for_role(role).par_iter().filter_map(|x| { let st = render_stem(&s, i, &TrackCfg { inst: x.id.to_string(), ..Default::default() }, &[]); st.silent.then_some(x.name.clone()) }).collect();
        assert!(bad.is_empty(), "{}: silent {bad:?}", role.name());
    }
}

#[test]
fn suggested_instruments_exist() {
    for g in GENRES { for (i, l) in g.inst.iter().enumerate() { for id in *l { assert!(instruments::for_role(ROLES[i]).iter().any(|x| x.id == *id), "{}: {id} is not offered for {}", g.name, ROLES[i].name()) } } }
}

#[test]
fn every_voice_sings() {
    let s = short(0, "voice check", 20); let n = song_len(&s);
    let sc = align(&s, LYRICS);
    assert!(!sc.lines.is_empty());
    let mut takes = vec![];
    for (name, v) in PRESETS {
        let b = sing(&s, &sc, v, n);
        assert!(b.l.iter().all(|x| x.is_finite()), "{name}");
        let l = fx::loudness(&b); assert!((-26.0..=-12.0).contains(&l), "{name}: {l} LUFS");
        takes.push(b);
    }
    for a in 0..takes.len() { for b in a + 1..takes.len() { let d: f32 = takes[a].l.iter().zip(&takes[b].l).map(|(x, y)| (x - y).abs()).sum(); assert!(d / n as f32 > 0.002, "{} and {} sound alike", PRESETS[a].0, PRESETS[b].0) } }
    assert!(PRESETS.iter().all(|p| p.1.singer < SINGERS.len()));
}

#[test]
fn cached_vocals_match_fresh_ones() {
    let s = short(0, "voice check", 20); let n = song_len(&s); let mut c = Cache::new();
    let sc = align(&s, LYRICS); let v = PRESETS[0].1.clone();
    sing_cached(&s, &sc, &v, n, &mut c);
    let sc = align(&s, &LYRICS.replace("running", "walking"));
    assert_eq!(sing_cached(&s, &sc, &v, n, &mut c).l, sing(&s, &sc, &v, n).l);
}

#[test]
fn odd_lyrics_do_not_break_the_singer() {
    let s = short(3, "odd", 20); let v = PRESETS[0].1.clone();
    for t in ["", "   \n\n", "[Chorus]\n[Verse]", "!!! ???\n...", "12 monkeys, 3.5 cats & 100% xyzzyqwrt", "naïve café 日本語 \u{1F3B5}", "a", &"la ".repeat(300), "[Outro]\nooh", "don't-stop/believin' (hey) \"now\""] {
        let sc = align(&s, t); let b = sing(&s, &sc, &v, song_len(&s));
        assert!(b.l.iter().all(|x| x.is_finite()), "{t}");
    }
}

#[test]
fn exports_are_complete() {
    use musicmaker::export::*;
    let s = short(4, "export check", 12); let cfg = defaults(&s); let m = mixdown(&s, &render_all(&s, &cfg, &[]), &cfg);
    let dir = std::env::temp_dir().join(format!("musicmaker-test-{}", std::process::id())); std::fs::create_dir_all(&dir).unwrap();
    let tags = Tags { title: "Ünïcode & <tags>".into(), genre: "Techno".into(), comment: String::new() };
    let o = dir.join("a.ogg"); ogg(&o, &m, &tags, 192, &|_| true).unwrap();
    let mut r = lewton::inside_ogg::OggStreamReader::new(std::fs::File::open(&o).unwrap()).unwrap(); let mut got = 0;
    while let Some(p) = r.read_dec_packet_itl().unwrap() { got += p.len() / 2 }
    assert_eq!(got, m.len());
    let scene = video::Scene::new(&s, &s.title, &Score::default());
    for (n, v) in [("a.mp4", None), ("v.mp4", Some(&scene))] {
        let p = dir.join(n); mp4(&p, &m, &tags, 256, v, &|_| true).unwrap(); let b = std::fs::read(&p).unwrap();
        // The top-level boxes tile the file exactly.
        let (mut i, mut kinds) = (0, vec![]); while i < b.len() { let z = u32::from_be_bytes(b[i..i + 4].try_into().unwrap()) as usize; kinds.push(String::from_utf8_lossy(&b[i + 4..i + 8]).to_string()); i += z }
        assert_eq!((i, kinds.join(" ")), (b.len(), "ftyp moov mdat".into()));
    }
    // Cancelling leaves nothing behind.
    let c = dir.join("c.mp4"); assert!(mp4(&c, &m, &tags, 256, Some(&scene), &|_| false).is_err());
    let left: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect(); assert_eq!(left.len(), 3, "{left:?}");
    std::fs::remove_dir_all(&dir).unwrap();
    let _ = SR;
}

#[test]
fn every_instrument_is_in_tune() {
    let mut s = short(0, "tuning", 14);
    s.tempo = tempo::TempoMap::steady(60.0); s.swing = 0.0; s.master = 1;
    assert!(s.total_beats > 21.0);
    let mut seen = std::collections::HashSet::new();
    let all: Vec<_> = instruments::for_role(Role::Lead).into_iter().chain(instruments::for_role(Role::Bass)).filter(|x| seen.insert(x.id.clone())).collect();
    let res: Vec<_> = all.par_iter().map(|x| {
        let (lo, hi) = (x.lo.max(33), x.hi.min(88));
        let mut s = s.clone(); let ps: Vec<i32> = (0..6).map(|k| lo + (hi - lo) * k / 5).collect();
        s.tracks[0] = ps.iter().enumerate().map(|(i, p)| Note::new(2.0 + 3.0 * i as f64, 1.5, *p, 0.8)).collect();
        let st = render_stem(&s, 0, &TrackCfg { inst: x.id.to_string(), ..Default::default() }, &[]);
        let mut only: Vec<Option<Stem>> = (0..STEMS).map(|_| None).collect(); only[0] = Some(st);
        let mut cfg = defaults(&s); cfg[0].space = 0.0; cfg[0].pan = 0.0;
        let b = mixdown(&s, &only, &cfg);
        let cents: Vec<f32> = ps.iter().enumerate().map(|(i, p)| {
            let a = ((2.0 + 3.0 * i as f32 + 0.12) * SR) as usize; let y: Vec<f32> = (a..a + 16384).map(|k| b.l[k] + b.r[k]).collect();
            // Autocorrelation peak within a semitone and a half of the written pitch.
            let f = 440.0 * 2f32.powf((*p as f32 - 69.0) / 12.0);
            let ac = |lag: f32| -> f32 { let n = 8192; (0..n).map(|k| { let q = k as f32 + lag; let j = q as usize; let t = q - j as f32; y[k] * (y[j] * (1.0 - t) + y[j + 1] * t) }).sum() };
            // A few periods at once sharpen the peak for high notes without reaching the next one.
            let m = (400.0 * f / SR).ceil().clamp(1.0, 4.0);
            (-150..=150).step_by(3).map(|c| (c as f32, ac(m * SR / (f * 2f32.powf(c as f32 / 1200.0))))).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0
        }).collect();
        let mut c = cents.clone(); c.sort_by(|a, b| a.abs().total_cmp(&b.abs()));
        (x.name.clone(), c[3].abs(), cents)
    }).collect();
    for r in &res { println!("{:24} median {:5.0}  {:?}", r.0, r.1, r.2) }
    // These three ring with inharmonic overtones, which this method cannot read. Their spectra were
    // checked by hand: the glockenspiel's fundamental is on pitch and the bells' partials run 2 : 2.9 : 4;
    // the balafon's fundamentals are within 4 cents, under partials at 3.8 and 8 times their pitch.
    let bad: Vec<_> = res.iter().filter(|r| r.1 > 20.0 && !matches!(&*r.0, "Glockenspiel" | "Tubular bells" | "Balafon")).map(|r| r.0.clone()).collect();
    assert!(bad.is_empty(), "out of tune: {bad:?}");
}
