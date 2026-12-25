//! Sampler for the embedded instrument banks and for instruments the user brings along.

use super::*;
use crate::compose::Note;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock, RwLock};

static BANKS: [&[u8]; 3] = [include_bytes!("../../assets/sounds.bnk"), include_bytes!("../../assets/extra.bnk"), include_bytes!("../../assets/studio.bnk")];

/// Loop flags: 1 loop, 4 loop if the sample file carries loop points, 8 always play to the end.
#[derive(Clone, Deserialize)]
pub struct Zone {
    pub k: [i32; 2], pub v: [i32; 2], pub s: usize, pub root: i32, pub tune: f32, pub scale: f32, pub att: f32, pub pan: f32, #[serde(rename = "loop")] pub lp: u8,
    /// delay, attack, hold, decay (to -100 dB), sustain (dB below peak), release
    pub env: [f32; 6],
    pub fc: f32, pub q: f32, pub menv: f32, pub md: f32, pub lo: [i32; 2],
    /// First sample played.
    #[serde(default)] pub off: usize,
    /// Loop points that replace those of the sample.
    #[serde(default)] pub pts: Option<[u32; 2]>,
}
impl Default for Zone {
    fn default() -> Zone { Zone { k: [0, 127], v: [0, 127], s: 0, root: 60, tune: 0.0, scale: 100.0, att: 0.0, pan: 0.0, lp: 4, env: [0.0, 0.003, 0.0, 0.0, 0.0, 0.12], fc: 13500.0, q: 0.0, menv: 0.0, md: 0.1, lo: [0, 0], off: 0, pts: None } }
}
#[derive(Deserialize)]
struct Entry { o: usize, n: usize, rate: f32, ls: u32, le: u32 }
#[derive(Deserialize)]
struct Index { presets: HashMap<String, Vec<Zone>>, samples: Vec<Entry> }

/// Where the audio of one sample lives. Everything is decoded on first use.
pub enum Src { Memory(&'static [u8]), Pcm16 { path: PathBuf, at: u64, len: u64 }, OggIn { path: PathBuf, at: u64, len: u64 }, File { path: PathBuf, channel: usize } }
pub struct Smp { pub src: Src, pub rate: f32, pub ls: u32, pub le: u32 }
#[derive(Default)]
pub struct Pcm { pub data: Vec<f32>, pub rate: f32, pub ls: u32, pub le: u32 }
#[derive(Default)]
pub struct Bank { pub presets: HashMap<String, Vec<Zone>>, pub samples: Vec<Smp>, pub cache: RwLock<HashMap<usize, Arc<Pcm>>> }

pub fn ogg(raw: &[u8]) -> Vec<f32> {
    let mut out = Vec::new();
    if let Ok(mut rd) = lewton::inside_ogg::OggStreamReader::new(std::io::Cursor::new(raw)) {
        while let Ok(Some(p)) = rd.read_dec_packet_itl() { out.extend(p.iter().map(|x| *x as f32 / 32768.0)) }
    }
    out
}

impl Bank {
    pub fn sample(&self, i: usize) -> Arc<Pcm> {
        if let Some(s) = self.cache.read().unwrap().get(&i) { return s.clone() }
        let s = &self.samples[i];
        let part = |path: &PathBuf, at: u64, len: u64| -> Vec<u8> {
            use std::io::{Read, Seek, SeekFrom};
            let mut v = vec![];
            if let Ok(mut f) = std::fs::File::open(path) { if f.seek(SeekFrom::Start(at)).is_ok() { let _ = f.take(len).read_to_end(&mut v); } }
            v
        };
        let mut p = Pcm { rate: s.rate, ls: s.ls, le: s.le, ..Default::default() };
        match &s.src {
            Src::Memory(raw) => p.data = ogg(raw),
            Src::OggIn { path, at, len } => p.data = ogg(&part(path, *at, *len)),
            Src::Pcm16 { path, at, len } => p.data = part(path, *at, *len).chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect(),
            Src::File { path, channel } => if let Ok(w) = super::import::read_audio(path) {
                // The other channel is about to be wanted as well.
                for (c, data) in w.channels.into_iter().enumerate() {
                    let q = Pcm { data, rate: w.rate, ls: w.lp.map_or(0, |l| l[0]), le: w.lp.map_or(0, |l| l[1]) };
                    if c == *channel { p = q } else if let Some(j) = self.samples.iter().position(|x| matches!(&x.src, Src::File { path: a, channel: b } if a == path && *b == c)) { self.cache.write().unwrap().insert(j, Arc::new(q)); }
                }
            },
        }
        let a = Arc::new(p);
        self.cache.write().unwrap().insert(i, a.clone());
        a
    }
}

fn banks() -> &'static [Arc<Bank>] {
    static B: OnceLock<Vec<Arc<Bank>>> = OnceLock::new();
    B.get_or_init(|| BANKS.iter().map(|b| {
        let n = u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize;
        let ix: Index = serde_json::from_slice(&b[8..8 + n]).expect("embedded bank index");
        let samples = ix.samples.iter().map(|s| Smp { src: Src::Memory(&b[8 + n + s.o..8 + n + s.o + s.n]), rate: s.rate, ls: s.ls, le: s.le }).collect();
        Arc::new(Bank { presets: ix.presets, samples, cache: Default::default() })
    }).collect())
}

/// The bank holding a preset. Imported instruments are looked up by their full id.
fn find(preset: &str) -> Option<Arc<Bank>> {
    if preset.starts_with("user:") { return super::import::bank(preset) }
    banks().iter().find(|b| b.presets.contains_key(preset)).cloned()
}

/// Decode a preset ahead of time so that parallel note rendering does not repeat the work.
pub fn preload(preset: &str, notes: &[Note]) {
    use rayon::prelude::*;
    if let Some(b) = find(preset) {
        let mut v: Vec<usize> = b.presets[preset].iter().filter(|z| preset.starts_with("kit") || notes.is_empty() || notes.iter().any(|n| n.pitch >= z.k[0] - 12 && n.pitch <= z.k[1] + 12)).map(|z| z.s).collect();
        v.sort(); v.dedup();
        // Stereo files hold two samples each: decode the left ones first.
        let (a, c): (Vec<usize>, Vec<usize>) = v.into_iter().partition(|i| !matches!(b.samples[*i].src, Src::File { channel, .. } if channel > 0));
        for v in [a, c] { v.par_iter().for_each(|i| { b.sample(*i); }) }
    }
}

pub fn presets() -> Vec<String> { banks().iter().flat_map(|b| b.presets.keys().cloned()).collect() }

/// The key a kit should play for a General MIDI drum note: the note itself or the closest relative it has.
pub fn drum_key(preset: &str, note: i32) -> Option<i32> {
    let b = find(preset)?; let z = &b.presets[preset];
    let has = |n: i32| z.iter().any(|z| n >= z.k[0] && n <= z.k[1]);
    let alt: &[i32] = match note {
        35 => &[36], 36 => &[35, 41], 37 => &[38, 75, 39], 38 => &[40, 37, 39], 39 => &[38, 40], 40 => &[38, 39], 41 => &[43, 45, 47, 36], 43 => &[41, 45, 47], 45 => &[47, 43, 48, 41], 47 => &[45, 48, 43], 48 => &[50, 47, 45], 50 => &[48, 47, 45],
        42 => &[44, 46, 70, 82], 44 => &[42, 46], 46 => &[42, 44, 54], 49 => &[57, 55, 52, 51, 46], 57 => &[49, 55, 51], 52 | 55 => &[49, 57], 51 => &[59, 53, 42], 53 => &[51, 56, 42], 59 => &[51],
        54 => &[70, 82, 42], 56 => &[53, 76, 37], 60 => &[62, 63, 61, 48], 61 => &[60, 64, 47], 62 => &[63, 60, 48], 63 => &[62, 60, 48], 64 => &[61, 63, 47], 70 => &[82, 69, 54, 42], 82 => &[70, 69, 54, 42], 69 => &[70, 82, 42], 75 => &[76, 37], 76 => &[75, 77, 37], 77 => &[76, 75, 37], 81 => &[80, 53, 51], _ => &[],
    };
    std::iter::once(note).chain(alt.iter().copied()).find(|n| has(*n))
}

/// `secs` is the held time; the release follows. `whole` lets one-shots ring out.
pub fn render(preset: &str, n: &Note, secs: f32, whole: bool, bright: f32) -> Buf {
    fast_floats();
    let Some(bank) = find(preset) else { return Buf::default() };
    let zones = &bank.presets[preset];
    let vel = ((n.vel * 127.0) as i32).clamp(1, 127);
    let mut out = Buf::default();
    // Outside the mapped keys or velocities the closest zone stands in.
    let far = |r: [i32; 2], x: i32| (r[0] - x).max(x - r[1]).max(0);
    let dk = zones.iter().map(|z| far(z.k, n.pitch)).min().unwrap_or(0);
    let dv = zones.iter().filter(|z| far(z.k, n.pitch) == dk).map(|z| far(z.v, vel)).min().unwrap_or(0);
    for z in zones.iter().filter(|z| far(z.k, n.pitch) == dk && far(z.v, vel) == dv) {
        let info = bank.sample(z.s);
        let smp = &info.data[z.off.min(info.data.len())..];
        if smp.len() < 8 { continue }
        let whole = whole || z.lp & 8 != 0;
        let semis = |p: f32| (p - z.root as f32) * z.scale / 100.0 + z.tune / 100.0;
        let ratio = |p: f32| 2f32.powf(semis(p) / 12.0) * info.rate / SR;
        let base = ratio(n.pitch as f32);
        let looped = (z.lp & 1 == 1 || z.lp & 4 != 0 && info.le > 0) && !whole;
        let [ls, le] = z.pts.unwrap_or([info.ls, info.le]).map(|x| x as i64 - z.off as i64);
        let (ls, le) = ((ls + z.lo[0] as i64).max(0) as f64, (le + z.lo[1] as i64).min(smp.len() as i64 - 1) as f64);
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
