//! Renders each track to a stem, balances stems by measured loudness and masters the mix.

use super::*;
use crate::compose::{layer::{self, Layer}, Fx, Kind, Note, Role, Song, ROLES};
use crate::compose::profile::Ending;
use crate::rng::Rng;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Eight instrument roles, then transition effects, then vocals.
pub const STEMS: usize = 10;
pub const FX: usize = 8;
pub const VOX: usize = 9;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrackCfg { pub inst: String, pub vol: f32, pub pan: f32, pub mute: bool, pub solo: bool, pub space: f32, pub bright: f32,
    /// Set for parts the user added on top of the ten fixed ones.
    #[serde(skip_serializing_if = "Option::is_none")] pub layer: Option<Layer> }
impl Default for TrackCfg { fn default() -> Self { TrackCfg { inst: String::new(), vol: 0.0, pan: 0.0, mute: false, solo: false, space: 0.5, bright: 0.5, layer: None } } }

pub fn stem_name(i: usize) -> &'static str { match i { FX => "Transitions", VOX => "Vocals", i => ROLES[i].name() } }

/// Which fixed stem a mixer strip behaves like.
fn kin(i: usize, c: &TrackCfg) -> usize { c.layer.as_ref().map_or(i.min(VOX), |l| ROLES.iter().position(|r| *r == l.part.role()).unwrap()) }

/// Swap instruments that are no longer available for the suggested ones; returns the names that were missing.
pub fn heal(cfg: &mut [TrackCfg], song: &Song) -> Vec<String> {
    let mut lost = vec![];
    for i in 0..cfg.len() {
        let k = kin(i, &cfg[i]); if k >= 8 || instruments::exists(&cfg[i].inst) { continue }
        if !cfg[i].inst.is_empty() { let n = import::file_of(&cfg[i].inst).and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).unwrap_or(cfg[i].inst.clone()); if !lost.contains(&n) { lost.push(n) } }
        cfg[i].inst = song.suggested[k].clone();
    }
    lost
}

/// Default mixer for a new song.
pub fn defaults(song: &Song) -> Vec<TrackCfg> {
    let mut r = Rng::stream(song.master, "pan", 0);
    let side = if r.chance(0.5) { 1.0 } else { -1.0 };
    (0..STEMS).map(|i| TrackCfg {
        inst: if i < 8 { song.suggested[i].clone() } else { String::new() },
        pan: match i { 1 => -0.35 * side, 2 => 0.18 * side, 4 => 0.4 * side, 7 => -0.3 * side, _ => 0.0 },
        ..Default::default()
    }).collect()
}

/// 16-bit storage keeps a full song's stems small in memory.
#[derive(Clone)]
pub struct Stem { l: Vec<i16>, r: Vec<i16>, scale: f32, pub silent: bool }
impl Stem {
    pub fn pack(b: &Buf, gain: f32) -> Stem {
        let p = b.peak();
        if p < 1e-5 { return Stem { l: vec![], r: vec![], scale: 0.0, silent: true } }
        let k = 32700.0 / p;
        let q = |v: &Vec<f32>| v.par_iter().map(|x| (x * k) as i16).collect();
        Stem { l: q(&b.l), r: q(&b.r), scale: gain / k, silent: false }
    }
}

pub fn tail_secs(song: &Song) -> f32 { if song.ending == Ending::Loop { 0.0 } else { 3.5 } }
pub fn song_len(song: &Song) -> usize { ((song.duration_secs() as f32 + tail_secs(song)) * SR) as usize }

struct Placed { at: f32, secs: f32, n: Note }

fn place(song: &Song, notes: &[Note], role: usize, id: usize) -> Vec<Placed> {
    let hum = song.genre().human;
    let mut r = Rng::stream(song.master, "human", id as u32);
    // The rhythm section stays tight; melodies lean back a little.
    let (jit, lag) = match role { 5 => (0.004, 0.0), 6 | 7 => (0.0035, 0.0), 0 | 1 => (0.009, 0.004), _ => (0.007, 0.002) };
    notes.iter().map(|n| {
        let a = song.onset(n.start); let b = song.onset(n.start + n.dur);
        let mut m = *n;
        m.vel = (n.vel * (1.0 + 0.09 * hum * r.gauss())).clamp(0.05, 1.0);
        Placed { at: (a as f32 + hum * (lag + jit * r.gauss())).max(0.0), secs: ((b - a) as f32).max(0.03), n: m }
    }).collect()
}

fn mix_notes(out: &mut Buf, ps: &[Placed], f: impl Fn(usize, &Placed) -> Buf + Sync) {
    for (c, chunk) in ps.chunks(128).enumerate() {
        let bufs: Vec<Buf> = chunk.par_iter().enumerate().map(|(i, p)| f(c * 128 + i, p)).collect();
        for (p, b) in chunk.iter().zip(&bufs) { out.add(b, (p.at * SR) as usize, 1.0) }
    }
}

fn drum_track(song: &Song, id: &str, ps: &[Placed], out: &mut Buf) {
    let synth = drums::is_synth_kit(id);
    let orch = matches!(id, "perc_orch" | "kit_orch");
    let preset = match id { "perc_world" => "kit_standard", "perc_orch" => "kit_orch", "kit_taiko" => "taiko", o => o };
    if !synth { sampler::preload(preset, &[]); if orch { sampler::preload("taiko", &[]) } }
    let shot = import::get(id).filter(|u| !u.kit).map(|_| instruments::get(id)).map(|x| (x.lo + x.hi) / 2);
    let key = song.key;
    let kind = |note: i32| -> (&str, i32) {
        if id == "kit_taiko" { return ("taiko", match note { 35 | 36 => 48, 38 | 40 => 60, 41 | 43 => 50, 45 | 47 => 53, 48 | 50 => 57, 42 | 44 | 46 => 72, _ => 65 }) }
        if orch {
            return match note {
                42 => ("kit_orch", 27), 44 => ("kit_orch", 28), 46 => ("kit_orch", 29),
                41 | 43 => ("kit_orch", 41 + (key - 5).rem_euclid(12)), 45 | 47 | 48 | 50 => ("kit_orch", 41 + (key + 2).rem_euclid(12)),
                49 | 52 | 57 => ("kit_orch", 57), 51 | 53 => ("kit_orch", 30), n => ("kit_orch", n),
            };
        }
        (preset, note)
    };
    let mut keys: Vec<(i32, u8, u64)> = ps.iter().enumerate().map(|(i, p)| (p.n.pitch, if synth { 0 } else { (p.n.vel * 7.0) as u8 }, i as u64 % 3)).collect();
    let all = keys.clone();
    keys.sort(); keys.dedup();
    let cache: HashMap<_, Buf> = keys.par_iter().map(|k| {
        let b = if synth { drums::render(id, k.0, k.2) } else { let (pr, n) = kind(k.0); let Some(n) = shot.or_else(|| if pr == preset && !orch && id != "kit_taiko" { sampler::drum_key(pr, n) } else { Some(n) }) else { return (*k, Buf::default()) }; sampler::render(pr, &Note::new(0.0, 1.0, n, (k.1 as f32 + 0.6) / 7.0), 1.0, true, 1.0) };
        (*k, b)
    }).collect();
    let mut open: Option<usize> = None;
    let mut cut: Vec<Option<f32>> = vec![None; ps.len()];
    for (i, p) in ps.iter().enumerate() { match p.n.pitch { 46 => { if let Some(o) = open { cut[o] = Some(p.at) } open = Some(i) } 42 | 44 => if let Some(o) = open.take() { cut[o] = Some(p.at) }, _ => {} } }
    for (i, p) in ps.iter().enumerate() {
        let b = &cache[&all[i]];
        let g = if synth { p.n.vel.powf(1.4) } else { (p.n.vel * 7.0 / ((p.n.vel * 7.0).floor() + 0.6)).powf(1.6) };
        let at = (p.at * SR) as usize;
        match cut[i] {
            Some(c) => { let n = (((c - p.at) * SR) as usize).min(b.len()); let f = 300usize; let m = (n + f).min(b.len()); let mut x = Buf { l: b.l[..m].to_vec(), r: b.r[..m].to_vec() }; for k in n..m { let e = 1.0 - (k - n) as f32 / f as f32; x.l[k] *= e; x.r[k] *= e } out.add(&x, at, g) }
            None => out.add(b, at, g),
        }
    }
}

/// Dry level targets in LUFS so that any instrument choice stays balanced.
/// The lead sits clearly in front: its prominence is the best single predictor of a catchy song (Van Balen and others, 2015).
fn target(i: usize) -> f32 { [-18.0, -23.5, -22.5, -26.0, -25.0, -20.5, -17.5, -28.0, -26.0, -17.0][i] }

pub fn render_stem(song: &Song, i: usize, cfg: &TrackCfg, sung: &[(f64, f64)]) -> Stem {
    fast_floats();
    let g = song.genre();
    let mut out = Buf::new(song_len(song));
    let bright = 2f32.powf((cfg.bright - 0.5) * 2.4);
    if i == FX { effects(song, &mut out); return Stem::pack(&out, 0.5) }
    let role = kin(i, cfg);
    let mut notes = cfg.layer.as_ref().map_or_else(|| song.tracks[i].clone(), |l| layer::notes(song, l));
    if role == 0 && !sung.is_empty() {
        // The singer takes over the lead where there are lyrics.
        notes.retain(|n| !sung.iter().any(|(a, b)| n.start >= *a - 0.01 && n.start < *b));
    }
    if notes.is_empty() { return Stem::pack(&out, 0.0) }
    let id = i; let i = role;
    let role = ROLES[i];
    if matches!(role, Role::Drums | Role::Perc) {
        drum_track(song, &cfg.inst, &place(song, &notes, i, id), &mut out);
    } else {
        let inst = instruments::get(&cfg.inst);
        // Shift whole tracks by octaves into the instrument's range, then fold stragglers.
        let best = [0, 12, -12, 24, -24].into_iter().min_by_key(|s| notes.iter().map(|n| { let p = n.pitch + s; (inst.lo - p).max(p - inst.hi).max(0) }).sum::<i32>()).unwrap();
        for n in &mut notes {
            let o = n.pitch; n.pitch += best;
            while n.pitch < inst.lo { n.pitch += 12 } while n.pitch > inst.hi { n.pitch -= 12 }
            if n.slide != 0 { n.slide += n.pitch - o }
        }
        let ps = place(song, &notes, i, id);
        let seed = song.master ^ (id as u64) << 40;
        if let Some(p) = synth::patch(&inst.id) {
            mix_notes(&mut out, &ps, |k, p2| synth::render(&p, &p2.n, p2.secs, bright, seed + k as u64));
        } else if let "amp_crunch" | "amp_heavy" = &*inst.id {
            // The same part is played twice, once for each side, through one amplifier per take.
            sampler::preload("flat_gtr", &notes);
            let heavy = inst.id == "amp_heavy";
            let take = |k: usize| { let mut t = Buf::new(out.len());
                mix_notes(&mut t, &place(song, &notes, i, id + 40 * k), |_, p2| sampler::render("flat_gtr", &p2.n, p2.secs, false, bright.min(1.0)));
                fx::amp(&mut t.l, if heavy { 14.0 } else { 4.0 }, 5700.0 + 400.0 * k as f32); t.l };
            let (a, b) = rayon::join(|| { fast_floats(); take(0) }, || { fast_floats(); take(1) });
            for n in 0..out.len() { out.l[n] = a[n] + 0.25 * b[n]; out.r[n] = b[n] + 0.25 * a[n] }
        } else {
            let preset = match &*inst.id { "contrabass" => "strings", "pizz_bass" => "pizz", o => o };
            sampler::preload(preset, &notes);
            let pluck = matches!(inst.cat, "Mallets & bells") || matches!(preset, "pizz" | "harp" | "folk_harp" | "hang" | "psaltery" | "dan_tranh");
            mix_notes(&mut out, &ps, |_, p2| sampler::render(preset, &p2.n, if pluck { p2.secs.max(1.2) } else { p2.secs }, false, bright.min(1.0)));
        }
    }
    // Channel strip.
    match role {
        Role::Bass => { fx::highpass(&mut out, 28.0); fx::saturate(&mut out, 0.05 + 0.15 * g.drive); fx::compress(&mut out, -18.0, 3.0, 12.0, 120.0, 0.0); fx::each(&mut out, |l, r| { let m = 0.5 * (l + r); (m + 0.15 * (l - m), m + 0.15 * (r - m)) }) }
        Role::Drums => { fx::highpass(&mut out, 26.0); fx::saturate(&mut out, 0.03 + 0.12 * g.drive) }
        Role::Perc => fx::highpass(&mut out, if cfg.inst == "perc_orch" || cfg.inst == "kit_taiko" { 35.0 } else { 220.0 }),
        Role::Lead => { fx::highpass(&mut out, 130.0); fx::bell(&mut out, 2600.0, 0.7, 1.5) }
        Role::Counter => fx::highpass(&mut out, 160.0),
        Role::Chords => { fx::highpass(&mut out, if g.power_chords { 80.0 } else { 140.0 }); fx::bell(&mut out, 320.0, 0.8, -2.0) }
        Role::Pad => { fx::highpass(&mut out, 180.0); fx::bell(&mut out, 350.0, 0.8, -2.5) }
        Role::Arp => fx::highpass(&mut out, 200.0),
    }
    let inst = cfg.inst.as_str();
    if matches!(inst, "epiano" | "fm_ep" | "fm_piano" | "pianet" | "neck_gtr" | "bridge_gtr" | "cleangtr" | "string_machine" | "jazzgtr") && role != Role::Bass { fx::chorus(&mut out, 0.6, 0.4) }
    if !matches!(role, Role::Bass | Role::Lead) && synth::patch(inst).is_none() && cfg.bright > 0.52 { fx::high_shelf(&mut out, 3500.0, (cfg.bright - 0.5) * 14.0) }
    if matches!(role, Role::Chords | Role::Pad | Role::Arp) && g.sidechain > 0.0 { sweep(song, &mut out) }
    if g.sidechain > 0.0 && !matches!(role, Role::Drums | Role::Perc | Role::Lead) { duck(song, &mut out, g.sidechain * match role { Role::Bass => 0.9, Role::Pad => 1.0, _ => 0.7 }) }
    let lufs = fx::loudness(&out);
    Stem::pack(&out, if lufs < -65.0 { 0.0 } else { db((target(i) - if cfg.layer.is_some() { 3.0 } else { 0.0 } - lufs).clamp(-40.0, 40.0)) })
}

/// Pack an already rendered vocal.
pub fn vocal_stem(b: &Buf) -> Stem { fast_floats(); let l = fx::loudness(b); Stem::pack(b, if l < -65.0 { 0.0 } else { db(target(VOX) - l) }) }

/// Filter opens through builds and closes at the start of electronic intros.
fn sweep(song: &Song, b: &mut Buf) {
    let at = |bar: usize| (song.secs(bar as f64 * song.bar_beats()) * SR as f64) as usize;
    for s in &song.sections {
        let (a, z) = match s.kind { Kind::Build => (600.0f32, 15000.0f32), Kind::Intro if s.start_bar == 0 && song.genre().arp > 0.4 => (900.0, 14000.0), _ => continue };
        let (i0, i1) = (at(s.start_bar), at(s.start_bar + s.bars));
        let (mut f, mut h) = (fx::Svf::new(a, 0.9), fx::Svf::new(a, 0.9));
        for i in i0..i1.min(b.len()) { if (i - i0) % 32 == 0 { let x = (i - i0) as f32 / (i1 - i0) as f32; let c = a * (z / a).powf(x); f.set(c, 0.9); h.set(c, 0.9) } b.l[i] = f.lp(b.l[i]); b.r[i] = h.lp(b.r[i]) }
    }
}

fn duck(song: &Song, b: &mut Buf, amt: f32) {
    let mut g = vec![1.0f32; b.len()];
    for n in song.tracks[6].iter().filter(|n| n.pitch == 36 && n.vel > 0.35) {
        let i0 = (song.onset(n.start) * SR as f64) as usize; let rel = (song.beat_len(n.start) * 0.55) as f32; let len = (rel * SR) as usize;
        for k in 0..len { if i0 + k >= g.len() { break } let t = k as f32 / SR; let e = 1.0 - amt * if t < 0.004 { t / 0.004 } else { let x = (t - 0.004) / rel; (1.0 - x).max(0.0).powf(1.6) }; let q = &mut g[i0 + k]; *q = q.min(e) }
    }
    for ((l, r), g) in b.l.iter_mut().zip(b.r.iter_mut()).zip(g) { *l *= g; *r *= g }
}

fn effects(song: &Song, out: &mut Buf) {
    let at_beat = |b: f64| song.secs(b) as f32;
    let mut r = Rng::stream(song.master, "fx", 0);
    for f in &song.fx {
        let mut nz = Rng::new(r.next());
        let mut noise = || nz.f() * 2.0 - 1.0;
        let (at, b) = match f {
            Fx::Riser { start, len } => {
                let n = ((at_beat(start + len) - at_beat(*start)) * SR) as usize; let mut b = Buf::new(n); let (mut a, mut c) = (fx::Svf::new(500.0, 2.0), fx::Svf::new(520.0, 2.0)); let mut ph = 0.0f32; let f0 = midi_hz(48.0 + song.key as f32);
                for i in 0..n { let x = i as f32 / n as f32; if i % 32 == 0 { let h = 400.0 * 22f32.powf(x); a.set(h, 2.0); c.set(h * 1.05, 2.0) } ph += f0 * 2f32.powf(2.0 * x) / SR; let s = (ph.fract() * 2.0 - 1.0) * 0.12; let e = x * x * 0.6; b.l[i] = (a.bp(noise() + s)) * e; b.r[i] = (c.bp(noise() + s)) * e }
                (at_beat(*start), b)
            }
            Fx::Impact { at } => {
                let n = (2.4 * SR) as usize; let mut b = Buf::new(n); let mut lp = fx::Svf::new(2500.0, 0.7); let mut ph = 0.0f32;
                for i in 0..n { let t = i as f32 / SR; ph += (38.0 + 50.0 * (-t / 0.05).exp()) / SR; let s = (std::f32::consts::TAU * ph).sin() * (-t / 0.5).exp() * 0.8; if i % 64 == 0 { lp.set(300.0 + 5000.0 * (-t / 0.25).exp(), 0.7) } let x = lp.lp(noise()) * (-t / 0.6).exp() * 0.5; b.l[i] = s + x; b.r[i] = s + x * 0.8 }
                (at_beat(*at), b)
            }
            Fx::Swell { end, len } => {
                let n = ((at_beat(*end) - at_beat(end - len)) * SR) as usize; let mut b = Buf::new(n); let (mut a, mut c) = (fx::Svf::new(5000.0, 0.7), fx::Svf::new(5200.0, 0.7));
                for i in 0..n { let x = i as f32 / n as f32; let e = x.powi(4) * 0.28; b.l[i] = a.hp(noise()) * e; b.r[i] = c.hp(noise()) * e }
                (at_beat(end - len), b)
            }
            Fx::Fall { at } => {
                let n = ((at_beat(at + 4.0) - at_beat(*at)) * SR) as usize; let mut b = Buf::new(n); let (mut a, mut c) = (fx::Svf::new(8000.0, 1.2), fx::Svf::new(8000.0, 1.2));
                for i in 0..n { let x = i as f32 / n as f32; if i % 32 == 0 { let h = 9000.0 * 0.04f32.powf(x); a.set(h, 1.2); c.set(h * 0.95, 1.2) } let e = (1.0 - x) * (1.0 - x) * 0.3; b.l[i] = a.bp(noise()) * e; b.r[i] = c.bp(noise()) * e }
                (at_beat(*at), b)
            }
        };
        out.add(&b, (at.max(0.0) * SR) as usize, 1.0);
    }
}

fn echoes(song: &Song, del: &Buf) -> Buf { echo_in_time(song, del, |bpm| 60.0 / bpm * if bpm > 105.0 { 0.75 } else { 0.5 }, 0.38) }

/// Echo in time with the music. Sections in a clearly different tempo get their own delay time.
pub fn echo_in_time(song: &Song, del: &Buf, time: impl Fn(f32) -> f32 + Sync, fb: f32) -> Buf {
    let mut groups: Vec<(f32, Vec<(usize, usize)>)> = vec![];
    for (i, s) in song.sections.iter().enumerate() {
        let a = (song.secs(s.start_bar as f64 * song.bar_beats()) * SR as f64) as usize;
        let z = song.sections.get(i + 1).map_or(del.len(), |n| (song.secs(n.start_bar as f64 * song.bar_beats()) * SR as f64) as usize).min(del.len());
        match groups.iter_mut().find(|g| (g.0 / s.bpm - 1.0).abs() < 0.03) { Some(g) => g.1.push((a, z)), None => groups.push((s.bpm, vec![(a, z)])) }
    }
    if groups.len() < 2 { return fx::delay(del, time(groups.first().map_or(song.settings.bpm, |g| g.0)), fb) }
    let parts: Vec<Buf> = groups.par_iter().map(|(bpm, spans)| {
        fast_floats();
        let mut b = Buf::new(del.len());
        for (a, z) in spans { if a < z { b.l[*a..*z].copy_from_slice(&del.l[*a..*z]); b.r[*a..*z].copy_from_slice(&del.r[*a..*z]) } }
        fx::delay(&b, time(*bpm), fb)
    }).collect();
    let mut out = Buf::new(parts.iter().map(|p| p.len()).max().unwrap_or(0));
    for p in &parts { out.add(p, 0, 1.0) }
    out
}

/// Sum stems into a mastered stereo mix.
pub fn mixdown(song: &Song, stems: &[Option<Stem>], cfg: &[TrackCfg]) -> Buf {
    fast_floats();
    let n = song_len(song);
    let g = song.genre();
    let looped = song.ending == Ending::Loop;
    // Looping pieces ring over into a scratch tail that is folded back onto the start.
    let ext = if looped { (3.0 * SR) as usize } else { 0 };
    let (mut dry, mut rev, mut del) = (Buf::new(n + ext), Buf::new(n + ext), Buf::new(n + ext));
    let solo = cfg.iter().any(|c| c.solo);
    let vocal = stems.get(VOX).and_then(|s| s.as_ref()).map_or(false, |s| !s.silent) && !cfg[VOX].mute && (!solo || cfg[VOX].solo);
    for (i, s) in stems.iter().enumerate() {
        let (Some(s), Some(c)) = (s, cfg.get(i)) else { continue };
        let i = kin(i, c);
        if s.silent || c.mute || solo && !c.solo { continue }
        let mut v = db(c.vol) * s.scale;
        if vocal && matches!(i, 1..=4) { v *= 0.84 } // leave room for the singer
        let (pl, pr) = ((1.0 - c.pan).min(1.0), (1.0 + c.pan).min(1.0));
        let sp = c.space * 2.0;
        let send = sp * match i { 0 => 0.24, 1 => 0.28, 2 => 0.17, 3 => 0.3, 4 => 0.24, 5 => 0.015, 6 => 0.07, 7 => 0.16, FX => 0.35, _ => 0.2 } * (0.4 + 1.6 * g.reverb);
        let echo = sp * match i { 0 => 0.13, 1 => 0.12, 4 => 0.1, VOX => 0.09, _ => 0.0 } * if g.strict_voices { 0.0 } else { 1.0 };
        let m = s.l.len().min(n);
        for k in 0..m {
            let (l, r) = (s.l[k] as f32 * v * pl, s.r[k] as f32 * v * pr);
            dry.l[k] += l; dry.r[k] += r; rev.l[k] += l * send; rev.r[k] += r * send;
            if echo > 0.0 { del.l[k] += l * echo; del.r[k] += r * echo }
        }
    }
    let secs = 0.7 + 3.4 * g.reverb;
    let (wet, ech) = rayon::join(|| { fast_floats(); let mut i = rev; fx::highpass(&mut i, 220.0); fx::reverb(&i, secs, 5200.0, 8.0 + 26.0 * g.reverb) }, || { fast_floats(); echoes(song, &del) });
    dry.add(&wet, 0, 1.0); dry.add(&ech, 0, 1.0);
    if looped {
        for k in 0..ext { let (l, r) = (dry.l[n + k], dry.r[n + k]); dry.l[k] += l; dry.r[k] += r }
        dry.l.truncate(n); dry.r.truncate(n);
    }
    // Master chain: glue, gentle tone, loudness, limiter.
    fx::highpass(&mut dry, 24.0);
    let l = fx::loudness(&dry);
    if l < -60.0 { return dry }
    let pre = db(-16.0 - l); fx::each(&mut dry, |a, b| (a * pre, b * pre));
    let calm = song.function().energy < -0.15 || g.strict_voices;
    fx::compress(&mut dry, -14.0, if calm { 1.4 } else { 2.0 }, 25.0, 180.0, 0.0);
    fx::high_shelf(&mut dry, 7000.0, 1.0);
    let goal = if calm { -17.0 } else { -13.5 };
    for _ in 0..2 { let k = db(goal - fx::loudness(&dry)); fx::each(&mut dry, |a, b| (a * k, b * k)); fx::limit(&mut dry, 0.89) }
    match song.ending {
        Ending::Fade => { let f = ((14.0f32).min(song.duration_secs() as f32 * 0.2) * SR) as usize; let e = n - (tail_secs(song) * SR) as usize; for k in 0..n { let g = if k + f < e { 1.0 } else { ((e as f32 - k as f32) / f as f32).max(0.0).powf(1.5) }; dry.l[k] *= g; dry.r[k] *= g } }
        Ending::Loop => {}
        _ => { let f = (0.6 * SR) as usize; for k in 0..f.min(n) { let g = k as f32 / f as f32; dry.l[n - 1 - k] *= g; dry.r[n - 1 - k] *= g } }
    }
    dry
}

/// Render every instrument stem; the vocal slot is filled separately.
pub fn render_all(song: &Song, cfg: &[TrackCfg], sung: &[(f64, f64)]) -> Vec<Option<Stem>> {
    // Three at a time keeps every core busy without holding all float buffers at once.
    let mut out = vec![];
    for c in (0..VOX).collect::<Vec<_>>().chunks(3) { out.extend(c.par_iter().map(|i| Some(render_stem(song, *i, &cfg[*i], sung))).collect::<Vec<_>>()) }
    out.push(None);
    if cfg.len() > STEMS { out.extend((STEMS..cfg.len()).collect::<Vec<_>>().par_iter().map(|i| Some(render_stem(song, *i, &cfg[*i], sung))).collect::<Vec<_>>()) }
    out
}
