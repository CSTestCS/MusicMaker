//! Singer unit banks: diphones and sustained vowels as spectral envelopes (see tools/build_voice_bank.py).

use std::collections::HashMap;
use std::io::Read;
use std::sync::OnceLock;

pub const NB: usize = 56;
pub const NAP: usize = 5;

/// One 5 ms frame: log-spectrum bands in dB, aperiodicity per band, voicing.
#[derive(Clone, Copy)]
pub struct Frame { pub s: [f32; NB], pub a: [f32; NAP], pub v: f32 }

pub struct Unit { pub boundary: usize, pub frames: Vec<Frame> }
pub struct Bank { pub names: Vec<String>, pub dur: HashMap<String, f32>, pub units: HashMap<(String, String), Unit>, pub sustain: HashMap<String, Vec<Frame>>, pub mean: f32 }

static RAW: [&[u8]; 4] = [include_bytes!("../../assets/slt.vbk"), include_bytes!("../../assets/clb.vbk"), include_bytes!("../../assets/bdl.vbk"), include_bytes!("../../assets/rms.vbk")];

fn load(raw: &[u8]) -> Bank {
    let n = u32::from_le_bytes(raw[..4].try_into().unwrap()) as usize;
    let mut d = Vec::with_capacity(n);
    flate2::read::ZlibDecoder::new(&raw[4..]).read_to_end(&mut d).expect("embedded voice bank");
    let u16a = |o: usize| u16::from_le_bytes([d[o], d[o + 1]]) as usize;
    let np = u16a(8);
    let mut o = 12;
    let (mut names, mut dur) = (vec![], HashMap::new());
    for _ in 0..np { let s = String::from_utf8_lossy(&d[o..o + 4]).trim_end_matches('\0').to_string(); dur.insert(s.clone(), u16a(o + 4) as f32 * 0.005); names.push(s); o += 6 }
    let (nu, ns) = (u16a(o), u16a(o + 2)); o += 4;
    let mut heads = vec![];
    for _ in 0..nu { heads.push((d[o] as usize, d[o + 1] as usize, u16a(o + 2), u16a(o + 4))); o += 6 }
    let mut sus = vec![];
    for _ in 0..ns { sus.push((d[o] as usize, u16a(o + 2))); o += 4 }
    let total = heads.iter().map(|h| h.3).sum::<usize>() + sus.iter().map(|h| h.1).sum::<usize>();
    let at = |c: usize, f: usize| d[o + c * total + f] as f32;
    let frame = |f: usize| Frame { s: std::array::from_fn(|c| at(c, f) / 2.0 - 130.0), a: std::array::from_fn(|c| at(NB + c, f) / 255.0), v: at(NB + NAP, f) };
    let mut p = 0;
    let mut units = HashMap::new();
    for (a, b, bd, l) in heads { units.insert((names[a].clone(), names[b].clone()), Unit { boundary: bd.clamp(1, l - 1), frames: (p..p + l).map(frame).collect() }); p += l }
    let mut sustain = HashMap::new();
    for (a, l) in sus { sustain.insert(names[a].clone(), (p..p + l).map(frame).collect::<Vec<_>>()); p += l }
    let v: Vec<f32> = ["aa", "ae", "eh", "iy", "ow"].iter().filter_map(|k| sustain.get(*k)).map(|f| f[f.len() / 2].s.iter().cloned().fold(f32::MIN, f32::max)).collect();
    let mean = v.iter().sum::<f32>() / v.len() as f32;
    Bank { names, dur, units, sustain, mean }
}

pub fn get(i: usize) -> &'static Bank {
    static B: [OnceLock<Bank>; 4] = [const { OnceLock::new() }; 4];
    let i = i.min(3);
    B[i].get_or_init(|| load(RAW[i]))
}

const NEAR: &[(&str, &[&str])] = &[("ax", &["ah", "uh", "ih"]), ("ah", &["ax", "aa", "uh"]), ("uh", &["ax", "uw", "ah"]), ("uw", &["uh", "ax"]), ("ih", &["iy", "eh", "ax"]), ("iy", &["ih", "ey"]), ("ae", &["eh", "aa"]), ("eh", &["ae", "ih"]),
    ("aa", &["ao", "ah"]), ("ao", &["aa", "ow"]), ("ow", &["ao", "uh"]), ("oy", &["ao", "ow"]), ("aw", &["aa", "ae"]), ("ay", &["aa", "ah"]), ("ey", &["eh", "ih"]), ("er", &["r", "ax"]),
    ("zh", &["sh", "jh", "z"]), ("z", &["s"]), ("th", &["f", "t"]), ("dh", &["d", "v"]), ("v", &["f", "b"]), ("ng", &["n", "m"]), ("jh", &["ch", "d"]), ("g", &["k", "d"]), ("d", &["t"]), ("b", &["p", "m"]), ("w", &["uw", "l"]), ("y", &["iy"]), ("hh", &["pau"])];

impl Bank {
    /// The unit for a phone pair, or its closest relative.
    pub fn unit(&self, a: &str, b: &str) -> Option<&Unit> {
        let get = |a: &str, b: &str| self.units.get(&(a.to_string(), b.to_string()));
        if let Some(u) = get(a, b) { return Some(u) }
        let near = |x: &str| NEAR.iter().find(|n| n.0 == x).map_or(&[][..], |n| n.1);
        for y in near(b) { if let Some(u) = get(a, y) { return Some(u) } }
        for y in near(a) { if let Some(u) = get(y, b) { return Some(u) } }
        for x in near(a) { for y in near(b) { if let Some(u) = get(x, y) { return Some(u) } } }
        None
    }
}
