//! Instruments the user adds: SoundFonts (SF2, SF3), SFZ, single samples and folders of samples.
//! Only the index is read when a file is added; audio is loaded when a part first plays it.

use super::sampler::{Bank, Smp, Src, Zone};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

/// One playable instrument from a user file.
#[derive(Clone, Debug, PartialEq)]
pub struct User { pub id: String, pub name: String, pub file: PathBuf, pub lo: i32, pub hi: i32, pub kit: bool, /// A sound without definite pitch, always played as recorded.
    pub shot: bool }

struct Pack { serial: u64, file: PathBuf, bank: Arc<Bank>, list: Vec<User> }
static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
static PACKS: RwLock<Vec<Pack>> = RwLock::new(vec![]);

pub const AUDIO: [&str; 4] = ["wav", "flac", "ogg", "wave"];
pub const FILES: [&str; 7] = ["sf2", "sf3", "sfz", "wav", "wave", "flac", "ogg"];

fn ext(p: &Path) -> String { p.extension().map_or(String::new(), |e| e.to_string_lossy().to_lowercase()) }
fn stem(p: &Path) -> String { p.file_stem().or(p.file_name()).map_or("Instrument".into(), |e| e.to_string_lossy().replace('_', " ").trim().to_string()) }
/// The file part of a "user:<file>|<preset>" id.
pub fn file_of(id: &str) -> Option<PathBuf> { Some(PathBuf::from(id.strip_prefix("user:")?.rsplit_once('|')?.0)) }

pub fn all() -> Vec<User> { PACKS.read().unwrap().iter().flat_map(|p| p.list.clone()).collect() }
pub fn files() -> Vec<(PathBuf, usize)> { PACKS.read().unwrap().iter().map(|p| (p.file.clone(), p.list.len())).collect() }
pub fn get(id: &str) -> Option<User> { PACKS.read().unwrap().iter().flat_map(|p| &p.list).find(|u| u.id == id).cloned() }
/// Changes whenever the file behind an instrument is read again.
pub fn serial(id: &str) -> u64 { if !id.starts_with("user:") { return 0 } PACKS.read().unwrap().iter().find(|p| p.bank.presets.contains_key(id)).map_or(0, |p| p.serial) }
pub fn bank(id: &str) -> Option<Arc<Bank>> { PACKS.read().unwrap().iter().find(|p| p.bank.presets.contains_key(id)).map(|p| p.bank.clone()) }
pub fn remove(file: &Path) { PACKS.write().unwrap().retain(|p| p.file != file) }

/// Add a file or folder. Returns the instruments found; adding the same file again reloads it.
pub fn add(path: &Path) -> Result<Vec<User>, String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
    if path.is_dir() {
        let mut found = vec![]; walk(path, 0, &mut found); found.sort();
        let whole: Vec<&PathBuf> = found.iter().filter(|p| matches!(ext(p).as_str(), "sf2" | "sf3" | "sfz")).collect();
        if !whole.is_empty() {
            let r: Vec<Result<Vec<User>, String>> = whole.iter().take(200).map(|p| add(p)).collect();
            let err = r.iter().find_map(|x| x.as_ref().err().cloned());
            let ok: Vec<User> = r.into_iter().flatten().flatten().collect();
            return if ok.is_empty() { Err(err.unwrap_or_default()) } else { Ok(ok) };
        }
        let audio: Vec<PathBuf> = found.into_iter().filter(|p| AUDIO.contains(&ext(p).as_str())).take(600).collect();
        if audio.is_empty() { return Err(format!("{name} has no SF2, SF3, SFZ, WAV, FLAC or OGG files in it")) }
        return register(path, folder(path, &audio).map_err(|e| format!("{name}: {e}"))?);
    }
    let r = match ext(path).as_str() {
        "sf2" | "sf3" => soundfont(path), "sfz" => sfz(path), e if AUDIO.contains(&e) => folder(path, &[path.to_path_buf()]),
        _ => Err("this kind of file is not supported. Use SF2, SF3, SFZ, WAV, FLAC or OGG".into()),
    };
    register(path, r.map_err(|e| format!("{name}: {e}"))?)
}

fn walk(d: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(d) else { return };
    for e in rd.flatten() { if out.len() > 5000 { return } let p = e.path(); if p.is_dir() { if depth < 4 { walk(&p, depth + 1, out) } } else if FILES.contains(&ext(&p).as_str()) { out.push(p) } }
}

struct Found { key: String, name: String, kit: bool, shot: bool, zones: Vec<Zone> }
type Parsed = (Vec<Found>, Vec<Smp>);

fn register(file: &Path, (found, samples): Parsed) -> Result<Vec<User>, String> {
    let mut bank = Bank { samples, ..Default::default() };
    let mut list = vec![];
    for f in found {
        if f.zones.is_empty() { continue }
        let id = format!("user:{}|{}", file.display(), f.key);
        let (a, b) = f.zones.iter().fold((127, 0), |a, z| (a.0.min(z.k[0]), a.1.max(z.k[1])));
        // Stay close to the recorded pitches even if the file stretches its outer zones across the keyboard.
        let (r0, r1) = f.zones.iter().fold((127, 0), |a, z| (a.0.min(z.root), a.1.max(z.root)));
        let (mut lo, mut hi) = (a.max(r0 - 14).max(12), b.min(r1 + 14).min(115));
        if hi - lo < 12 && !f.kit { lo = lo.min(hi - 12).max(0); hi = hi.max(lo + 12) }
        list.push(User { id: id.clone(), name: f.name, file: file.to_path_buf(), lo, hi, kit: f.kit, shot: f.shot });
        bank.presets.insert(id, f.zones);
    }
    if list.is_empty() { return Err(format!("{} has no playable instruments in it", file.file_name().unwrap_or_default().to_string_lossy())) }
    let mut g = PACKS.write().unwrap();
    g.retain(|p| p.file != file);
    g.push(Pack { serial: SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed), file: file.to_path_buf(), bank: Arc::new(bank), list: list.clone() });
    Ok(list)
}

// ---------------------------------------------------------------- the remembered list

fn list_file() -> Option<PathBuf> {
    let base = std::env::var_os("MUSICMAKER_DATA").map(PathBuf::from).or_else(|| std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("MusicMaker"))).or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".config/musicmaker")))?;
    Some(base.join("instruments.json"))
}
fn listed() -> Vec<String> { list_file().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
static LIST: Mutex<()> = Mutex::new(());
/// Save the list of files. Entries that are not loaded, say because a drive is unplugged, stay on it
/// until they are forgotten.
pub fn remember(forget: Option<&Path>) -> Result<(), String> {
    let _one = LIST.lock().unwrap();
    let p = list_file().ok_or("no folder for settings")?;
    std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
    let mut v = listed();
    for f in files() { let f = f.0.to_string_lossy().to_string(); if !v.contains(&f) { v.push(f) } }
    if let Some(f) = forget { v.retain(|x| Path::new(x) != f); MISSING.lock().unwrap().retain(|x| x != f) }
    std::fs::write(p, serde_json::to_string_pretty(&v).unwrap()).map_err(|e| e.to_string())
}
static MISSING: Mutex<Vec<PathBuf>> = Mutex::new(vec![]);
/// Remembered files that could not be read.
pub fn missing() -> Vec<PathBuf> { let on = files(); MISSING.lock().unwrap().iter().filter(|p| !on.iter().any(|f| f.0 == **p)).cloned().collect() }
/// Load the instruments added in earlier sessions; returns the files that could not be read.
pub fn restore() -> Vec<String> {
    let lost: Vec<PathBuf> = listed().into_iter().map(PathBuf::from).filter(|p| std::panic::catch_unwind(|| add(p)).map_or(true, |r| r.is_err())).collect();
    let names = lost.iter().map(|p| p.file_name().unwrap_or_default().to_string_lossy().to_string()).collect();
    *MISSING.lock().unwrap() = lost; names
}

// ---------------------------------------------------------------- audio files

pub struct Wave { pub channels: Vec<Vec<f32>>, pub rate: f32, pub root: Option<(i32, f32)>, pub lp: Option<[u32; 2]> }
const LONGEST: usize = 60;

pub fn read_audio(p: &Path) -> Result<Wave, String> {
    let size = std::fs::metadata(p).map_err(|e| e.to_string())?.len();
    if size > 600 << 20 { return Err("the sample is too large".into()) }
    let split = |v: Vec<f32>, ch: usize| -> Vec<Vec<f32>> { (0..ch.min(2)).map(|c| v.iter().skip(c).step_by(ch).copied().collect()).collect() };
    match ext(p).as_str() {
        "flac" => {
            let mut r = claxon::FlacReader::open(p).map_err(|e| e.to_string())?;
            let i = r.streaminfo(); let k = 1.0 / (1u64 << (i.bits_per_sample - 1)) as f32; let ch = i.channels as usize;
            let mut v = vec![]; for s in r.samples().take(LONGEST * i.sample_rate as usize * ch) { v.push(s.map_err(|e| e.to_string())? as f32 * k) }
            Ok(Wave { channels: split(v, ch), rate: i.sample_rate as f32, root: None, lp: None })
        }
        "ogg" => {
            let f = std::fs::File::open(p).map_err(|e| e.to_string())?;
            let mut r = lewton::inside_ogg::OggStreamReader::new(std::io::BufReader::new(f)).map_err(|e| e.to_string())?;
            let (ch, rate) = (r.ident_hdr.audio_channels as usize, r.ident_hdr.audio_sample_rate);
            let mut v = vec![]; while let Some(q) = r.read_dec_packet_itl().map_err(|e| e.to_string())? { v.extend(q.iter().map(|x| *x as f32 / 32768.0)); if v.len() > LONGEST * rate as usize * ch { break } }
            Ok(Wave { channels: split(v, ch.max(1)), rate: rate as f32, root: None, lp: None })
        }
        _ => wav(&std::fs::read(p).map_err(|e| e.to_string())?),
    }
}

fn wav(d: &[u8]) -> Result<Wave, String> {
    let u32at = |o: usize| d.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let u16at = |o: usize| d.get(o..o + 2).map(|b| u16::from_le_bytes(b.try_into().unwrap()));
    if d.get(..4) != Some(b"RIFF") || d.get(8..12) != Some(b"WAVE") { return Err("this is not a WAV file".into()) }
    let (mut fmt, mut data, mut root, mut lp) = (None, None, None, None);
    let mut p = 12;
    while let (Some(id), Some(n)) = (d.get(p..p + 4), u32at(p + 4)) {
        let (a, n) = (p + 8, n as usize);
        match id {
            b"fmt " => { let mut tag = u16at(a).unwrap_or(0); if tag == 0xfffe { tag = u16at(a + 24).unwrap_or(1) } fmt = Some((tag, u16at(a + 2).unwrap_or(1) as usize, u32at(a + 4).unwrap_or(44100), u16at(a + 14).unwrap_or(16))) }
            b"data" => data = d.get(a..(a + n).min(d.len())),
            b"smpl" => {
                if let Some(k) = u32at(a + 12).filter(|k| *k > 0 && *k < 128) { root = Some((k as i32, u32at(a + 16).unwrap_or(0) as f32 / 4294967296.0 * 100.0)) }
                if u32at(a + 28).unwrap_or(0) > 0 { if let (Some(x), Some(y)) = (u32at(a + 44), u32at(a + 48)) { if y > x + 8 { lp = Some([x, y]) } } }
            }
            _ => {}
        }
        p = a.saturating_add(n).saturating_add(n & 1);
    }
    let ((tag, ch, rate, bits), data) = fmt.zip(data).ok_or("the WAV file is incomplete")?;
    if ch == 0 || rate == 0 { return Err("the WAV file is damaged".into()) }
    let w = bits as usize / 8;
    let get: fn(&[u8]) -> f32 = match (tag, bits) {
        (1, 8) => |b| (b[0] as f32 - 128.0) / 128.0, (1, 16) => |b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0, (1, 24) => |b| (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8388608.0,
        (1, 32) => |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2147483648.0, (3, 32) => |b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]), (3, 64) => |b| f64::from_le_bytes(b[..8].try_into().unwrap()) as f32,
        _ => return Err("this WAV file uses a compressed format. Save it as plain PCM".into()),
    };
    let n = (data.len() / (w * ch)).min(LONGEST * rate as usize);
    let channels = (0..ch.min(2)).map(|c| (0..n).map(|i| { let x = get(&data[(i * ch + c) * w..]); if x.is_finite() { x } else { 0.0 } }).collect()).collect();
    Ok(Wave { channels, rate: rate as f32, root, lp: lp.map(|l| [l[0].min(n as u32), l[1].min(n as u32)]).filter(|l| l[1] > l[0] + 8) })
}

/// Fundamental as a fractional MIDI note, or None for noise and drums (YIN).
pub fn pitch(w: &Wave) -> Option<f32> {
    let n = w.channels.first()?.len();
    let mono: Vec<f32> = (0..n).map(|i| w.channels.iter().map(|c| c[i]).sum::<f32>()).collect();
    let top = mono.iter().fold(0.0f32, |a, x| a.max(x.abs()));
    if top < 1e-4 { return None }
    let on = mono.iter().position(|x| x.abs() > top * 0.3)?;
    let (short, long) = ((w.rate / 2200.0) as usize, (w.rate / 32.0) as usize);
    let mut got: Vec<f32> = vec![];
    for k in 0..5 {
        let a = on + (w.rate * (0.06 + 0.07 * k as f32)) as usize;
        let win = (w.rate * 0.05) as usize;
        if a + win + long + 2 > n { break }
        let x = &mono[a..];
        if x[..win].iter().fold(0.0f32, |a, v| a.max(v.abs())) < top * 0.02 { continue }
        let (mut d, mut sum) = (vec![1.0f32; long + 1], 0.0f32);
        for t in 1..=long { let e: f32 = (0..win).step_by(2).map(|i| (x[i] - x[i + t]).powi(2)).sum(); sum += e; d[t] = if sum > 0.0 { e * t as f32 / sum } else { 1.0 } }
        let Some(mut t) = (short..long).find(|t| d[*t] < 0.12) else { continue };
        while t + 1 < long && d[t + 1] < d[t] { t += 1 }
        let (l, c, r) = (d[t - 1], d[t], d[t + 1]);
        let q = t as f32 + if l + r - 2.0 * c > 1e-6 { 0.5 * (l - r) / (l + r - 2.0 * c) } else { 0.0 };
        got.push(69.0 + 12.0 * (w.rate / q / 440.0).log2());
    }
    if got.len() < 2 { return None }
    got.sort_by(|a, b| a.total_cmp(b));
    let m = got[got.len() / 2];
    (got.iter().filter(|x| (**x - m).abs() < 0.4).count() * 3 >= got.len() * 2).then_some(m)
}

/// "Piano_C#4", "a3", "Bb2 soft": a note name written in a file name.
fn named_note(s: &str) -> Option<i32> {
    s.split(|c: char| !(c.is_ascii_alphanumeric() || c == '#' || c == '-')).filter_map(note).last()
}
/// A note as a name (c4 = 60) or a number.
fn note(s: &str) -> Option<i32> {
    let b = s.trim().to_lowercase(); let mut c = b.chars();
    let base = match c.next()? { 'c' => 0, 'd' => 2, 'e' => 4, 'f' => 5, 'g' => 7, 'a' => 9, 'b' => 11, _ => return None };
    let r = c.as_str();
    let (acc, r) = if let Some(x) = r.strip_prefix('#').or(r.strip_prefix('s')) { (1, x) } else if let Some(x) = r.strip_prefix('b') { (-1, x) } else { (0, r) };
    if r.is_empty() || r.len() > 2 { return None }
    let o: i32 = r.parse().ok()?;
    (-1..=9).contains(&o).then_some((o + 1) * 12 + base + acc).filter(|n| (0..128).contains(n))
}

/// General MIDI drum key suggested by a file name.
fn drum(name: &str) -> Option<i32> {
    let s = name.to_lowercase();
    let words: Vec<&str> = s.split(|c: char| !c.is_ascii_alphabetic()).filter(|w| !w.is_empty()).collect();
    let has = |k: &[&str]| k.iter().any(|x| s.contains(x)); let word = |k: &[&str]| k.iter().any(|x| words.contains(x));
    Some(if has(&["kick", "bassdrum", "bass drum", "bass_drum"]) || word(&["bd", "kik"]) { 36 } else if has(&["rimshot", "sidestick", "side stick", "rim"]) || word(&["rs"]) { 37 } else if has(&["snare"]) || word(&["sd", "sn", "snr"]) { 38 }
        else if has(&["clap"]) || word(&["cp"]) { 39 } else if has(&["openhat", "open hat", "open_hat", "open-hat", "hatopen", "hat_open", "hat open", "hihat open", "hihat_open"]) || word(&["oh", "ohh", "hho"]) { 46 } else if has(&["hat", "hihat", "hi-hat"]) || word(&["hh", "ch", "chh", "hhc"]) { 42 }
        else if has(&["crash"]) || word(&["cr", "cy"]) { 49 } else if has(&["ride"]) || word(&["rd"]) { 51 } else if has(&["tom"]) || word(&["lt", "mt", "ht"]) { if has(&["low", "floor"]) || word(&["lt"]) { 41 } else if has(&["high", "hi"]) || word(&["ht"]) { 50 } else { 47 } }
        else if has(&["tamb"]) { 54 } else if has(&["cowbell"]) || word(&["cb"]) { 56 } else if has(&["shaker", "cabasa"]) { 82 } else if has(&["maraca"]) || word(&["ma"]) { 70 } else if has(&["conga"]) { 63 } else if has(&["bongo"]) { 60 } else if has(&["clave", "stick"]) || word(&["cl"]) { 75 } else if has(&["block"]) { 76 } else if has(&["triangle"]) { 81 } else { return None })
}

/// Zones for one channel or a stereo pair.
fn pair(samples: &mut Vec<Smp>, path: &Path, channels: usize, z: Zone) -> Vec<Zone> {
    (0..channels.clamp(1, 2)).map(|c| { samples.push(Smp { src: Src::File { path: path.to_path_buf(), channel: c }, rate: 44100.0, ls: 0, le: 0 }); Zone { s: samples.len() - 1, pan: if channels > 1 { [-1.0, 1.0][c] } else { z.pan }, ..z.clone() } }).collect()
}

/// One instrument from a sample or a folder of samples: a drum kit when the names say so, otherwise a keyboard map.
fn folder(path: &Path, files: &[PathBuf]) -> Result<Parsed, String> {
    use rayon::prelude::*;
    struct One { path: PathBuf, ch: usize, root: Option<(i32, f32)>, drum: Option<i32>, level: f32 }
    let read: Vec<Result<One, String>> = files.par_iter().map(|p| {
        let w = read_audio(p)?;
        let n = w.channels.first().map_or(0, |c| c.len()); if n < 32 { return Err("the sample is empty".into()) }
        let name = stem(p);
        let heard = pitch(&w);
        // A written note name wins, then the file's own root key, then what is heard.
        let near = |r: i32| heard.map(|h| { let d = h - r as f32; d - (d / 12.0).round() * 12.0 }).filter(|d| d.abs() < 0.6).map_or(0.0, |d| -d * 100.0);
        let root = named_note(&name).map(|r| (r, near(r))).or_else(|| w.root.filter(|r| r.0 != 60 || heard.map_or(true, |h| (h - 60.0).abs() < 1.0)).filter(|_| heard.is_some()).map(|r| (r.0, -r.1)))
            .or_else(|| heard.map(|h| (h.round() as i32, -(h - h.round()) * 100.0)));
        let level = (w.channels[0].iter().map(|x| x * x).sum::<f32>() / n as f32).sqrt();
        Ok(One { path: p.clone(), ch: w.channels.len(), root, drum: drum(&name), level })
    }).collect();
    let err = read.iter().find_map(|r| r.as_ref().err().cloned());
    let mut v: Vec<One> = read.into_iter().flatten().collect();
    if v.is_empty() { return Err(err.unwrap_or("no readable samples".into())) }
    let mut samples = vec![]; let name = stem(path);
    let hits = v.iter().filter(|o| o.drum.is_some()).count();
    if v.len() > 1 && hits * 2 > v.len() {
        let mut used: HashMap<i32, usize> = HashMap::new(); let mut zones = vec![];
        for o in &v {
            let Some(k) = o.drum else { continue };
            let n = used.entry(k).or_insert(0); *n += 1;
            // Spare sounds of a kind go to the neighbouring keys that General MIDI reserves for it.
            let key = match (k, *n) { (_, 1) => k, (36, 2) => 35, (38, 2) => 40, (47, 2) => 45, (47, 3) => 48, (49, 2) => 57, (51, 2) => 53, (63, 2) => 64, (60, 2) => 61, (50, 2) => 48, (41, 2) => 43, _ => continue };
            zones.extend(pair(&mut samples, &o.path, o.ch, Zone { k: [key, key], root: key, lp: 8, ..Default::default() }));
        }
        return Ok((vec![Found { key: "kit".into(), name, kit: true, shot: false, zones }], samples));
    }
    if v.len() == 1 {
        let o = &v[0]; let shot = o.root.is_none(); let (r, t) = o.root.unwrap_or((60, 0.0));
        let zones = pair(&mut samples, &o.path, o.ch, Zone { root: r, tune: t, ..Default::default() });
        return Ok((vec![Found { key: "sample".into(), name, kit: false, shot, zones }], samples));
    }
    v.retain(|o| o.root.is_some());
    if v.is_empty() { return Err("no pitch could be recognised in these samples. Add note names such as C4 to the file names, or drum names such as kick and snare".into()) }
    v.sort_by(|a, b| a.root.unwrap().0.cmp(&b.root.unwrap().0).then(a.level.total_cmp(&b.level)));
    let mut roots: Vec<i32> = v.iter().map(|o| o.root.unwrap().0).collect(); roots.dedup();
    let mut zones = vec![];
    for (i, r) in roots.iter().enumerate() {
        let lo = if i == 0 { 0 } else { (roots[i - 1] + r) / 2 + 1 }; let hi = if i + 1 == roots.len() { 127 } else { (r + roots[i + 1]) / 2 };
        let same: Vec<&One> = v.iter().filter(|o| o.root.unwrap().0 == *r).collect(); let m = same.len().min(8) as i32;
        for (j, o) in same.iter().take(8).enumerate() { let j = j as i32; zones.extend(pair(&mut samples, &o.path, o.ch, Zone { k: [lo, hi], v: [j * 128 / m, (j + 1) * 128 / m - 1], root: *r, tune: o.root.unwrap().1, ..Default::default() })) }
    }
    Ok((vec![Found { key: "samples".into(), name, kit: false, shot: false, zones }], samples))
}

// ---------------------------------------------------------------- SFZ

fn sfz(path: &Path) -> Result<Parsed, String> {
    let dir = path.parent().unwrap_or(Path::new("")).to_path_buf();
    fn load(p: &Path, dir: &Path, defs: &mut Vec<(String, String)>, depth: usize) -> Result<String, String> {
        let raw = std::fs::read(p).map_err(|e| format!("{} could not be read: {e}", p.file_name().unwrap_or_default().to_string_lossy()))?;
        if raw.len() > 32 << 20 { return Err("the SFZ file is too large".into()) }
        let mut t = String::from_utf8_lossy(&raw).replace('\r', "\n");
        while let Some(a) = t.find("/*") { let b = t[a..].find("*/").map_or(t.len(), |x| a + x + 2); t.replace_range(a..b, " ") }
        let mut out = String::new();
        for l in t.lines() {
            let mut l = l.split("//").next().unwrap_or("").to_string();
            // Longer names first, so that $KEY2 is not read as $KEY followed by 2.
            for (k, v) in defs.iter() { if l.contains('$') && !l.trim_start().starts_with("#define") { l = l.replace(k, v) } }
            let s = l.trim();
            if let Some(r) = s.strip_prefix("#define") { let mut w = r.split_whitespace(); if let (Some(k), Some(v)) = (w.next(), w.next()) { defs.retain(|d| d.0 != k); defs.push((k.into(), v.into())); defs.sort_by_key(|d| std::cmp::Reverse(d.0.len())) } }
            else if let Some(r) = s.strip_prefix("#include") { if depth < 8 { let f = r.trim().trim_matches('"').replace('\\', "/"); out += &load(&resolve(dir, &f), dir, defs, depth + 1)?; } }
            else { out += &l; out.push('\n') }
        }
        Ok(out)
    }
    let text = load(path, &dir, &mut vec![], 0)?;
    type Ops = HashMap<String, String>;
    let (mut control, mut global, mut master, mut group) = (Ops::new(), Ops::new(), Ops::new(), Ops::new());
    let mut regions: Vec<Ops> = vec![];
    let mut cur = String::new();
    for part in text.split('<').skip(1) {
        let Some((h, body)) = part.split_once('>') else { continue };
        let ops = opcodes(body); cur.clear(); cur.push_str(h.trim());
        match cur.as_str() {
            "control" => control.extend(ops), "global" => { global = ops; master.clear(); group.clear() } "master" => { master = ops; group.clear() } "group" => group = ops,
            "region" => { let mut o = global.clone(); o.extend(master.clone()); o.extend(group.clone()); o.extend(ops); regions.push(o) }
            _ => {}
        }
    }
    let num = |o: &Ops, k: &str| o.get(k).and_then(|v| v.trim().parse::<f32>().ok());
    let shift = num(&control, "note_offset").unwrap_or(0.0) as i32 + 12 * num(&control, "octave_offset").unwrap_or(0.0) as i32;
    let key = |o: &Ops, k: &str| o.get(k).and_then(|v| v.trim().parse::<i32>().ok().or_else(|| note(v))).map(|n| n + shift);
    // Key switches choose an articulation: keep the default one, or the first.
    let switch = regions.iter().find_map(|o| key(o, "sw_default")).or_else(|| regions.iter().find_map(|o| key(o, "sw_last")));
    let base = control.get("default_path").cloned().unwrap_or_default().replace('\\', "/");
    let mut samples: Vec<Smp> = vec![]; let mut index: HashMap<(PathBuf, usize), usize> = HashMap::new(); let mut stereo: HashMap<PathBuf, usize> = HashMap::new();
    let (mut zones, mut missing) = (vec![], 0);
    for o in &regions {
        let Some(f) = o.get("sample") else { continue }; if f.starts_with('*') { continue }
        if o.get("trigger").map_or(false, |t| t.starts_with("release") || t == "legato") || num(o, "seq_position").map_or(false, |x| x > 1.0) || num(o, "lorand").map_or(false, |x| x > 0.0) { continue }
        if key(o, "sw_last").is_some() && key(o, "sw_last") != switch { continue }
        if o.keys().any(|k| k.starts_with("on_locc") || k.starts_with("on_hicc")) { continue }
        // Controllers rest at zero unless the file sets them.
        if o.iter().any(|(k, v)| { let v: f32 = v.trim().parse().unwrap_or(0.0); let at = |n: &str| num(&control, &format!("set_cc{n}")).unwrap_or(0.0); if let Some(n) = k.strip_prefix("locc") { at(n) < v } else if let Some(n) = k.strip_prefix("hicc") { at(n) > v } else { false } }) { continue }
        let file = resolve(&dir, &format!("{base}{}", f.replace('\\', "/")));
        let ch = match stereo.get(&file) { Some(c) => *c, None => { let c = channels(&file); stereo.insert(file.clone(), c); c } };
        if ch == 0 { missing += 1; continue }
        let one = key(o, "key"); let one_shot = o.get("loop_mode").map_or(false, |m| m == "one_shot");
        let (lo, hi) = (key(o, "lokey").or(one).unwrap_or(0), key(o, "hikey").or(one).unwrap_or(127));
        if hi < 0 || lo > hi { continue }
        let sus = num(o, "ampeg_sustain").unwrap_or(100.0).clamp(0.0, 100.0); let sus_db = (-20.0 * (sus / 100.0).max(1e-5).log10()).min(100.0);
        let e = |k: &str, d: f32| num(o, k).unwrap_or(d).clamp(0.0, 60.0);
        let lp = match o.get("loop_mode").or(o.get("loopmode")).map(|s| s.as_str()) { Some("one_shot") => 8, Some("no_loop") => 0, Some("loop_continuous" | "loop_sustain") => 1, _ => 4 };
        let pts = num(o, "loop_start").or(num(o, "loopstart")).zip(num(o, "loop_end").or(num(o, "loopend"))).map(|(a, b)| [a as u32, b as u32]);
        let z = Zone {
            k: [lo.max(0), hi.min(127)], v: [num(o, "lovel").unwrap_or(0.0) as i32, num(o, "hivel").unwrap_or(127.0) as i32], root: key(o, "pitch_keycenter").or(one).unwrap_or(60),
            tune: num(o, "tune").or(num(o, "pitch")).unwrap_or(0.0) + 100.0 * num(o, "transpose").unwrap_or(0.0), scale: num(o, "pitch_keytrack").unwrap_or(100.0), att: -num(o, "volume").unwrap_or(0.0).clamp(-60.0, 24.0), pan: num(o, "pan").unwrap_or(0.0).clamp(-100.0, 100.0) / 100.0,
            lp: if lp == 1 && pts.is_none() { 4 } else if lp == 4 && pts.is_some() { 1 } else { lp }, env: [e("ampeg_delay", 0.0), e("ampeg_attack", 0.0).max(0.002), e("ampeg_hold", 0.0), if sus_db > 0.1 { e("ampeg_decay", 0.0) * 100.0 / sus_db } else { 0.0 }, sus_db, if one_shot { 0.05 } else { e("ampeg_release", 0.05) }],
            fc: num(o, "cutoff").filter(|_| o.get("fil_type").map_or(true, |t| t.starts_with("lpf"))).map_or(13500.0, |c| 1200.0 * (c.max(20.0) / 8.176).log2()), q: num(o, "resonance").unwrap_or(0.0) * 10.0, off: num(o, "offset").unwrap_or(0.0).max(0.0) as usize, pts, ..Default::default()
        };
        for c in 0..ch.min(2) {
            let s = *index.entry((file.clone(), c)).or_insert_with(|| { samples.push(Smp { src: Src::File { path: file.clone(), channel: c }, rate: 44100.0, ls: 0, le: 0 }); samples.len() - 1 });
            zones.push(Zone { s, pan: if ch > 1 { ([-1.0, 1.0][c] + z.pan).clamp(-1.0, 1.0) } else { z.pan }, ..z.clone() });
        }
    }
    if zones.is_empty() { return Err(if missing > 0 { format!("its {missing} sample files were not found next to it. Unpack the whole instrument, then add the SFZ again") } else { "no playable regions were found".into() }) }
    let name = stem(path); let low = name.to_lowercase();
    let single = zones.iter().filter(|z| z.k[0] == z.k[1]).count() * 10 > zones.len() * 8 && zones.iter().any(|z| (35..=38).contains(&z.k[0]));
    let kit = ["drum", "kit", "perc"].iter().any(|w| low.contains(w)) || single && zones.iter().filter(|z| z.lp == 8 || z.scale == 0.0).count() * 2 > zones.len();
    if kit { for z in &mut zones { if z.lp != 0 { z.lp = 8 } } }
    Ok((vec![Found { key: "sfz".into(), name, kit, shot: false, zones }], samples))
}

/// `key=value` pairs; sample names may contain spaces.
fn opcodes(s: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for l in s.lines() {
        let eq: Vec<(usize, usize)> = l.match_indices('=').filter_map(|(e, _)| { let a = l[..e].rfind(|c: char| c.is_whitespace()).map_or(0, |x| x + l[x..].chars().next().unwrap().len_utf8()); (a < e && l[a..e].chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).then_some((a, e)) }).collect();
        for (i, (a, e)) in eq.iter().enumerate() { let end = eq.get(i + 1).map_or(l.len(), |x| x.0); out.insert(l[*a..*e].to_lowercase(), l[e + 1..end].trim().to_string()); }
    }
    out
}

/// Join and, where the exact name is missing, match without regard to case as Windows does.
fn resolve(dir: &Path, rel: &str) -> PathBuf {
    let p = dir.join(rel); if p.exists() { return p }
    let mut cur = dir.to_path_buf();
    for c in Path::new(rel).components() {
        let n = cur.join(c); if n.exists() { cur = n; continue }
        let want = c.as_os_str().to_string_lossy().to_lowercase();
        match std::fs::read_dir(&cur).ok().and_then(|r| r.flatten().find(|e| e.file_name().to_string_lossy().to_lowercase() == want)) { Some(e) => cur = e.path(), None => return p }
    }
    cur
}

/// Channel count from the header alone; 0 when the file is missing or unreadable.
fn channels(p: &Path) -> usize {
    use std::io::Read;
    let Ok(f) = std::fs::File::open(p) else { return 0 };
    match ext(p).as_str() {
        "flac" => claxon::FlacReader::open(p).map_or(0, |r| r.streaminfo().channels as usize),
        "ogg" => lewton::inside_ogg::OggStreamReader::new(std::io::BufReader::new(f)).map_or(0, |r| r.ident_hdr.audio_channels as usize),
        "wav" | "wave" => { let mut b = vec![]; if f.take(65536).read_to_end(&mut b).is_err() || b.get(..4) != Some(b"RIFF") { return 0 } b.windows(4).position(|w| w == b"fmt ").and_then(|i| b.get(i + 10)).map_or(0, |c| *c as usize) }
        _ => 0,
    }
}

// ---------------------------------------------------------------- SoundFont 2 and 3

fn soundfont(path: &Path) -> Result<Parsed, String> {
    use std::io::{Read, Seek, SeekFrom};
    let bad = || "the SoundFont is damaged or incomplete".to_string();
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let size = f.metadata().map_err(|e| e.to_string())?.len();
    let mut head = [0u8; 12]; f.read_exact(&mut head).map_err(|_| bad())?;
    if &head[..4] != b"RIFF" || &head[8..12] != b"sfbk" { return Err("this is not a SoundFont".into()) }
    // Walk the chunks, keeping only the index in memory.
    let mut ch: HashMap<[u8; 4], (u64, u64)> = HashMap::new();
    let (mut at, end) = (12u64, size);
    while at + 8 <= end {
        let mut h = [0u8; 8]; f.seek(SeekFrom::Start(at)).map_err(|_| bad())?; if f.read_exact(&mut h).is_err() { break }
        let id: [u8; 4] = h[..4].try_into().unwrap(); let n = u32::from_le_bytes(h[4..].try_into().unwrap()) as u64;
        if &id == b"LIST" { at += 12; continue }
        ch.insert(id, (at + 8, n.min(end.saturating_sub(at + 8)))); at += 8 + n + (n & 1);
    }
    let mut load = |id: &[u8; 4], rec: usize| -> Result<Vec<Vec<u8>>, String> { let (o, n) = *ch.get(id).ok_or_else(bad)?; if n > 256 << 20 { return Err(bad()) } let mut b = vec![0; n as usize]; f.seek(SeekFrom::Start(o)).map_err(|_| bad())?; f.read_exact(&mut b).map_err(|_| bad())?; Ok(b.chunks_exact(rec).map(|c| c.to_vec()).collect()) };
    let u = |b: &[u8], o: usize| u16::from_le_bytes([b[o], b[o + 1]]) as usize; let u4 = |b: &[u8], o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let (phdr, pbag, pgen, inst, ibag, igen, shdr) = (load(b"phdr", 38)?, load(b"pbag", 4)?, load(b"pgen", 4)?, load(b"inst", 22)?, load(b"ibag", 4)?, load(b"igen", 4)?, load(b"shdr", 46)?);
    let (smpl, _) = *ch.get(b"smpl").ok_or_else(bad)?;
    type Gen = HashMap<usize, i32>;
    let zones = |bags: &[Vec<u8>], gens: &[Vec<u8>], a: usize, b: usize, term: usize| -> Vec<Gen> {
        let (mut glob, mut out) = (Gen::new(), vec![]);
        for k in a..b.min(bags.len().saturating_sub(1)) {
            let (x, y) = (u(&bags[k], 0), u(&bags[k + 1], 0)); let g: Gen = gens.get(x..y).unwrap_or(&[]).iter().map(|g| (u(g, 0), i16::from_le_bytes([g[2], g[3]]) as i32)).collect();
            if g.contains_key(&term) { let mut z = glob.clone(); z.extend(g); out.push(z) } else if k == a { glob = g }
        }
        out
    };
    let tc = |v: i32| 2f32.powf(v.max(-12000) as f32 / 1200.0);
    let mut samples = vec![]; let mut used: HashMap<usize, usize> = HashMap::new(); let mut found = vec![];
    let mut order: Vec<usize> = (0..phdr.len().saturating_sub(1)).collect(); order.sort_by_key(|i| (u(&phdr[*i], 22), u(&phdr[*i], 20)));
    for p in order.into_iter().take(1000) {
        let (prog, bank) = (u(&phdr[p], 20), u(&phdr[p], 22)); let kit = bank == 128;
        let name = String::from_utf8_lossy(phdr[p][..20].split(|c| *c == 0).next().unwrap()).trim().to_string();
        let mut zs = vec![];
        for pz in zones(&pbag, &pgen, u(&phdr[p], 24), u(&phdr[p + 1], 24), 41) {
            let ii = pz[&41] as u16 as usize; if ii + 1 >= inst.len() { continue }
            for iz in zones(&ibag, &igen, u(&inst[ii], 20), u(&inst[ii + 1], 20), 53) {
                let s = iz[&53] as u16 as usize; if s + 1 >= shdr.len() { continue }
                let g = |n: usize, d: i32| iz.get(&n).copied().unwrap_or(d) + pz.get(&n).copied().unwrap_or(0);
                let rng = |z: &Gen, n: usize| z.get(&n).map_or([0, 127], |v| [v & 255, (v >> 8) & 255]); let both = |n: usize| { let (a, b) = (rng(&iz, n), rng(&pz, n)); [a[0].max(b[0]), a[1].min(b[1])] };
                let (k, v) = (both(43), both(44)); if k[0] > k[1] || v[0] > v[1] { continue }
                let h = &shdr[s]; let (a, b, la, lb, rate, kind) = (u4(h, 20) as u64, u4(h, 24) as u64, u4(h, 28), u4(h, 32), u4(h, 36), u(h, 44));
                if b <= a || rate == 0 || kind & 0x8000 != 0 { continue }
                let id = *used.entry(s).or_insert_with(|| {
                    let ogg = kind & 0x10 != 0;
                    samples.push(if ogg { Smp { src: Src::OggIn { path: path.to_path_buf(), at: smpl + a, len: b - a }, rate: rate as f32, ls: la, le: lb } } else { Smp { src: Src::Pcm16 { path: path.to_path_buf(), at: smpl + a * 2, len: (b - a) * 2 }, rate: rate as f32, ls: la.saturating_sub(a as u32), le: lb.saturating_sub(a as u32) } });
                    samples.len() - 1
                });
                let root = iz.get(&58).copied().filter(|r| *r >= 0).unwrap_or(h[40] as i32);
                zs.push(Zone {
                    k, v, s: id, root: if root > 127 { 60 } else { root }, tune: (g(51, 0) * 100 + g(52, 0) + h[41] as i8 as i32) as f32, scale: g(56, 100) as f32, att: g(48, 0) as f32 * 0.04, pan: (g(17, 0) as f32 / 500.0).clamp(-1.0, 1.0), lp: (g(54, 0) & 1) as u8,
                    env: [tc(g(33, -12000)), tc(g(34, -12000)), tc(g(35, -12000)), tc(g(36, -12000)), g(37, 0).clamp(0, 1440) as f32 / 10.0, tc(g(38, -12000))], fc: g(8, 13500) as f32, q: g(9, 0) as f32, menv: g(11, 0) as f32, md: tc(g(28, -12000)), lo: [g(2, 0) + 32768 * g(45, 0), g(3, 0) + 32768 * g(50, 0)], off: g(0, 0).max(0) as usize, pts: None,
                });
            }
        }
        found.push(Found { key: format!("{bank}-{prog}"), name: if name.is_empty() { format!("Preset {bank}:{prog}") } else { name }, kit, shot: false, zones: zs });
    }
    Ok((found, samples))
}
