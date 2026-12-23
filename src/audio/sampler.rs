//! Sampler for the embedded instrument bank (Ogg Vorbis samples with SoundFont-style zones).

use super::*;
use crate::compose::Note;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock, RwLock};

static BANK: &[u8] = include_bytes!("../../assets/sounds.bnk");

#[derive(Deserialize)]
struct Zone { k: [i32; 2], v: [i32; 2], s: usize, root: i32, tune: f32, scale: f32, att: f32, pan: f32, #[serde(rename = "loop")] lp: u8, env: [f32; 6], fc: f32, q: f32, menv: f32, md: f32, lo: [i32; 2] }
#[derive(Deserialize)]
struct Smp { o: usize, n: usize, rate: f32, ls: u32, le: u32 }
#[derive(Deserialize)]
struct Index { presets: HashMap<String, Vec<Zone>>, samples: Vec<Smp> }

struct Bank { ix: Index, data: usize, cache: RwLock<HashMap<usize, Arc<Vec<f32>>>> }

fn bank() -> &'static Bank {
    static B: OnceLock<Bank> = OnceLock::new();
    B.get_or_init(|| {
        let n = u32::from_le_bytes(BANK[4..8].try_into().unwrap()) as usize;
        Bank { ix: serde_json::from_slice(&BANK[8..8 + n]).expect("embedded bank index"), data: 8 + n, cache: Default::default() }
    })
}

fn sample(i: usize) -> Arc<Vec<f32>> {
    let b = bank();
    if let Some(s) = b.cache.read().unwrap().get(&i) { return s.clone() }
    let s = &b.ix.samples[i];
    let raw = &BANK[b.data + s.o..b.data + s.o + s.n];
    let mut out = Vec::new();
    if let Ok(mut rd) = lewton::inside_ogg::OggStreamReader::new(std::io::Cursor::new(raw)) {
        while let Ok(Some(p)) = rd.read_dec_packet_itl() { out.extend(p.iter().map(|x| *x as f32 / 32768.0)) }
    }
    let a = Arc::new(out);
    b.cache.write().unwrap().insert(i, a.clone());
    a
}

/// Decode a preset ahead of time so that parallel note rendering does not repeat the work.
pub fn preload(preset: &str) {
    use rayon::prelude::*;
    if let Some(z) = bank().ix.presets.get(preset) {
        let mut v: Vec<usize> = z.iter().map(|z| z.s).collect();
        v.sort(); v.dedup();
        v.par_iter().for_each(|i| { sample(*i); });
    }
}

pub fn presets() -> Vec<String> { bank().ix.presets.keys().cloned().collect() }

/// `secs` is the held time; the release follows. `whole` lets one-shots ring out.
pub fn render(preset: &str, n: &Note, secs: f32, whole: bool, bright: f32) -> Buf {
    fast_floats();
    let Some(zones) = bank().ix.presets.get(preset) else { return Buf::default() };
    let vel = ((n.vel * 127.0) as i32).clamp(1, 127);
    let mut out = Buf::default();
    for z in zones.iter().filter(|z| n.pitch >= z.k[0] && n.pitch <= z.k[1] && vel >= z.v[0] && vel <= z.v[1]) {
        let smp = sample(z.s);
        if smp.len() < 8 { continue }
        let info = &bank().ix.samples[z.s];
        let semis = |p: f32| (p - z.root as f32) * z.scale / 100.0 + z.tune / 100.0;
        let ratio = |p: f32| 2f32.powf(semis(p) / 12.0) * info.rate / SR;
        let base = ratio(n.pitch as f32);
        let looped = z.lp & 1 == 1 && !whole;
        let (ls, le) = ((info.ls as i64 + z.lo[0] as i64).max(0) as f64, (info.le as i64 + z.lo[1] as i64).min(smp.len() as i64 - 1) as f64);
        let looped = looped && le - ls > 8.0;
        let [del, att, hold, dec, sus_db, rel] = z.env;
        let rel = rel.clamp(0.03, 2.5);
        let natural = (smp.len() as f32 / base / SR).min(12.0);
        let held = if whole { natural } else if looped { secs } else { secs.min(natural) };
        let total = if whole { natural } else if looped { held + rel } else { (held + rel).min(natural) };
        let len = (total * SR) as usize;
        if out.len() < len { out.l.resize(len, 0.0); out.r.resize(len, 0.0) }
        let gain = db(-z.att) * n.vel.powf(1.6);
        let ang = (z.pan + 1.0) * std::f32::consts::FRAC_PI_4;
        let (gl, gr) = (ang.cos() * 1.2 * gain, ang.sin() * 1.2 * gain);
        // Filter only when it would be audible.
        let cut0 = 8.176 * 2f32.powf(z.fc / 1200.0) * bright;
        let use_f = cut0 < 17000.0;
        let mut f = fx::Svf::default();
        let q = 10f32.powf(z.q / 200.0).clamp(0.7, 6.0);
        let (sus, dec) = (db(-sus_db), dec.max(0.005));
        let slide = if n.slide != 0 { ratio(n.slide as f32) / base } else { 1.0 };
        let mut pos = 0.0f64;
        let rel_at = held;
        let mut lvl_rel = 0.0;
        for i in 0..len {
            let t = i as f32 / SR;
            let mut e = if t < del { 0.0 } else if t < del + att { (t - del) / att.max(1e-4) } else if t < del + att + hold { 1.0 } else {
                // linear in decibels, as SoundFont decays are
                let x = (t - del - att - hold) / dec; (db(-100.0 * x)).max(sus)
            };
            if whole { e = e.max(if t < 0.002 { t / 0.002 } else { 1.0 }) } else if t >= rel_at { if lvl_rel == 0.0 { lvl_rel = e.max(1e-4) } e = lvl_rel * db(-60.0 * (t - rel_at) / rel) }
            let k = pos as usize;
            if k + 2 >= smp.len() { break }
            let x = (pos - k as f64) as f32;
            let (a, b, c, d) = (smp[k.saturating_sub(1)], smp[k], smp[k + 1], smp[k + 2]);
            let mut y = b + 0.5 * x * (c - a + x * (2.0 * a - 5.0 * b + 4.0 * c - d + x * (3.0 * (b - c) + d - a)));
            if use_f {
                if i % 16 == 0 { let m = if z.menv != 0.0 { z.menv / 1200.0 * (-t / z.md.max(0.01) * 3.0).exp() } else { 0.0 }; f.set((cut0 * 2f32.powf(m)).clamp(60.0, 18000.0), q) }
                y = f.lp(y);
            }
            // short fade so that truncated samples never click
            let tail = ((len - i) as f32 / 200.0).min(1.0);
            out.l[i] += y * e * gl * tail;
            out.r[i] += y * e * gr * tail;
            let sp = if slide != 1.0 && t < 0.09 { slide + (1.0 - slide) * (t / 0.09) } else { 1.0 };
            pos += (base * sp) as f64;
            if looped && pos >= le { pos -= le - ls }
        }
    }
    out
}
