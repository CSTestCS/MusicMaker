//! Audio playback. The callback reads a shared buffer that can be swapped while playing.

use crate::audio::{Buf, SR};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

const NO_SEEK: u64 = u64::MAX;
const FADE: u32 = 1500;

struct Shared { cur: Mutex<(u64, Arc<Buf>)>, trash: Mutex<Vec<Arc<Buf>>>, pos: AtomicU64, seek: AtomicU64, playing: AtomicBool, looping: AtomicBool, vol: AtomicU32, failed: AtomicBool }

pub struct Player { s: Arc<Shared>, stream: Option<cpal::Stream> }

struct Voice { s: Arc<Shared>, id: u64, buf: Arc<Buf>, old: Option<(Arc<Buf>, u32)>, pos: f64, step: f64, gain: f32 }

/// Four-point Hermite interpolation, used when the device does not run at 44.1 kHz.
fn read(v: &[f32], p: f64) -> f32 {
    let i = p as usize; let t = (p - i as f64) as f32;
    let g = |k: usize| v.get(k).copied().unwrap_or(0.0);
    if t == 0.0 { return g(i) }
    let (a, b, c, d) = (if i > 0 { g(i - 1) } else { 0.0 }, g(i), g(i + 1), g(i + 2));
    let (c1, c2, c3) = (0.5 * (c - a), a - 2.5 * b + 2.0 * c - 0.5 * d, 0.5 * (d - a) + 1.5 * (b - c));
    ((c3 * t + c2) * t + c1) * t + b
}

impl Voice {
    fn block(&mut self) {
        if let Ok(c) = self.s.cur.try_lock() {
            if c.0 != self.id {
                let prev = std::mem::replace(&mut self.buf, c.1.clone()); self.id = c.0;
                if let Some((o, _)) = self.old.replace((prev, FADE)) { self.bin(o) }
            }
        }
        let sk = self.s.seek.swap(NO_SEEK, Relaxed);
        if sk != NO_SEEK { self.pos = sk as f64; }
    }
    /// Freeing a song-sized buffer belongs on the interface thread.
    fn bin(&self, b: Arc<Buf>) { if let Ok(mut t) = self.s.trash.try_lock() { t.push(b) } }
    fn next(&mut self) -> (f32, f32) {
        let on = self.s.playing.load(Relaxed);
        self.gain += ((if on { 1.0 } else { 0.0 }) - self.gain) * 0.004;
        if !on && self.gain < 0.001 { self.gain = 0.0; return (0.0, 0.0) }
        let n = self.buf.len() as f64;
        if self.pos >= n {
            if self.s.looping.load(Relaxed) && n > 0.0 { self.pos %= n } else { self.s.playing.store(false, Relaxed); self.pos = 0.0; self.gain = 0.0; return (0.0, 0.0) }
        }
        let (mut l, mut r) = (read(&self.buf.l, self.pos), read(&self.buf.r, self.pos));
        if let Some((o, k)) = &mut self.old {
            let x = *k as f32 / FADE as f32;
            l += (read(&o.l, self.pos) - l) * x; r += (read(&o.r, self.pos) - r) * x;
            *k -= 1;
            if *k == 0 { let o = self.old.take().unwrap().0; self.bin(o) }
        }
        self.pos += self.step;
        (l * self.gain, r * self.gain)
    }
    fn fill<T: cpal::SizedSample + cpal::FromSample<f32>>(&mut self, out: &mut [T], ch: usize) {
        self.block();
        let vol = f32::from_bits(self.s.vol.load(Relaxed));
        for f in out.chunks_mut(ch) {
            let (l, r) = self.next(); let (l, r) = (l * vol, r * vol);
            for (c, x) in f.iter_mut().enumerate() { *x = T::from_sample(match (ch, c) { (1, _) => 0.5 * (l + r), (_, 0) => l, (_, 1) => r, _ => 0.0 }) }
        }
        if self.s.seek.load(Relaxed) == NO_SEEK { self.s.pos.store(self.pos as u64, Relaxed) }
    }
}

impl Player {
    pub fn new() -> Player {
        Player { s: Arc::new(Shared { cur: Mutex::new((0, Arc::new(Buf::new(0)))), trash: Mutex::new(vec![]), pos: AtomicU64::new(0), seek: AtomicU64::new(NO_SEEK), playing: AtomicBool::new(false), looping: AtomicBool::new(false), vol: AtomicU32::new(0.85f32.to_bits()), failed: AtomicBool::new(false) }), stream: None }
    }
    fn open(&self) -> Result<cpal::Stream, String> {
        let dev = cpal::default_host().default_output_device().ok_or("No audio output device was found. You can still export the song.")?;
        let c = dev.default_output_config().map_err(|e| format!("The audio device could not be opened: {e}"))?;
        let (fmt, cfg): (_, cpal::StreamConfig) = (c.sample_format(), c.into());
        let mut v = Voice { s: self.s.clone(), id: 0, buf: Arc::new(Buf::new(0)), old: None, pos: self.s.pos.load(Relaxed) as f64, step: SR as f64 / cfg.sample_rate as f64, gain: 0.0 };
        let ch = cfg.channels as usize; let s = self.s.clone();
        let err = move |e: cpal::Error| if !matches!(e.kind(), cpal::ErrorKind::DeviceChanged | cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied) { s.failed.store(true, Relaxed) };
        macro_rules! go { ($t:ty) => { dev.build_output_stream(cfg, move |d: &mut [$t], _: &cpal::OutputCallbackInfo| v.fill(d, ch), err, None) } }
        use cpal::SampleFormat as F;
        let st = match fmt { F::F32 => go!(f32), F::F64 => go!(f64), F::I16 => go!(i16), F::U16 => go!(u16), F::I24 => go!(cpal::I24), F::I32 => go!(i32), F::U8 => go!(u8), F::I8 => go!(i8), f => return Err(format!("The audio device uses an unsupported format ({f})")) }.map_err(|e| format!("The audio device could not be opened: {e}"))?;
        st.play().map_err(|e| format!("Playback could not start: {e}"))?;
        Ok(st)
    }
    pub fn set(&self, b: Arc<Buf>) { let mut c = self.s.cur.lock().unwrap(); c.0 += 1; c.1 = b; }
    /// Start playing, opening or reopening the device if needed.
    pub fn play(&mut self) -> Result<(), String> {
        if self.s.failed.swap(false, Relaxed) { self.stream = None }
        if self.stream.is_none() { self.stream = Some(self.open()?) }
        self.s.playing.store(true, Relaxed);
        Ok(())
    }
    pub fn pause(&self) { self.s.playing.store(false, Relaxed) }
    pub fn playing(&self) -> bool { self.s.playing.load(Relaxed) }
    /// Call regularly: frees replaced buffers and reports a lost device once.
    pub fn poll(&mut self) -> Option<String> {
        self.s.trash.lock().unwrap().clear();
        if self.playing() && self.s.failed.load(Relaxed) {
            // The device went away; carry on with whatever is now the default.
            self.stream = None;
            if let Err(e) = self.play() { self.pause(); return Some(e) }
        }
        None
    }
    pub fn secs(&self) -> f64 { let s = self.s.seek.load(Relaxed); (if s == NO_SEEK { self.s.pos.load(Relaxed) } else { s }) as f64 / SR as f64 }
    pub fn seek(&self, secs: f64) { let p = (secs.max(0.0) * SR as f64) as u64; self.s.pos.store(p, Relaxed); if self.stream.is_some() { self.s.seek.store(p, Relaxed) } }
    pub fn looping(&self) -> bool { self.s.looping.load(Relaxed) }
    pub fn set_looping(&self, l: bool) { self.s.looping.store(l, Relaxed) }
    pub fn vol(&self) -> f32 { f32::from_bits(self.s.vol.load(Relaxed)) }
    pub fn set_vol(&self, v: f32) { self.s.vol.store(v.to_bits(), Relaxed) }
}
