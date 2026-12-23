//! Visualiser frames, drawn straight into YUV planes and compressed with OpenH264.

use super::mp4::Video;
use super::{Progress, Res, CANCELLED};
use crate::audio::{Buf, SR};
use crate::compose::Song;
use crate::voice::align::Score;
use ab_glyph::{Font, FontRef, ScaleFont};
use rayon::prelude::*;

pub const FONT: &[u8] = include_bytes!("../../assets/fonts/Inter-SemiBold.otf");
const W: usize = 1280;
const H: usize = 720;
const FPS: u32 = 30;
const BARS: usize = 72;

pub struct Scene { pub title: String, pub sub: String, pub hue: f32, pub sections: Vec<(f32, f32, String, f32)>, pub lines: Vec<(f32, f32, String)>, pub secs: f32 }

impl Scene {
    pub fn new(song: &Song, title: &str, score: &Score) -> Scene {
        let bar = |b: usize| song.secs(b as f64 * song.bar_beats()) as f32;
        let lines = score.lines.iter().map(|l| {
            let mut s = String::new();
            for n in l { if let Some(y) = &n.syl { if y.word_start && !s.is_empty() { s.push(' ') } s.push_str(&y.text) } }
            (song.secs(l[0].start) as f32 - 0.2, song.secs(l.last().unwrap().start + l.last().unwrap().dur) as f32 + 0.25, s)
        }).collect();
        Scene { title: title.into(), sub: format!("{}  ·  {}  ·  {} BPM", song.genre().name, song.key_name(), song.bpm_text()), hue: ((song.key * 7) % 12) as f32 / 12.0,
            sections: song.sections.iter().map(|s| (bar(s.start_bar), bar(s.start_bar + s.bars) - bar(s.start_bar), s.label.clone(), s.energy)).collect(), lines, secs: song.duration_secs() as f32 }
    }
}

type Yuv = [f32; 3];
pub fn hsl(h: f32, s: f32, l: f32) -> [f32; 3] {
    let f = |n: f32| { let k = (n + h * 12.0) % 12.0; l - s * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0) };
    [f(0.0), f(8.0), f(4.0)]
}
fn yuv(c: [f32; 3]) -> Yuv { let [r, g, b] = c; let y = 0.2126 * r + 0.7152 * g + 0.0722 * b; [16.0 + 219.0 * y, 128.0 + 224.0 * (b - y) / 1.8556, 128.0 + 224.0 * (r - y) / 1.5748] }

#[derive(Clone)]
struct Frame { y: Vec<u8>, u: Vec<u8>, v: Vec<u8> }
impl Frame {
    fn blend(&mut self, x: usize, y: usize, c: Yuv, a: f32) {
        if x >= W || y >= H { return }
        let mix = |p: &mut u8, v: f32, a: f32| *p = (*p as f32 + (v - *p as f32) * a) as u8;
        mix(&mut self.y[y * W + x], c[0], a);
        if x % 2 == 0 && y % 2 == 0 { let i = y / 2 * (W / 2) + x / 2; mix(&mut self.u[i], c[1], a); mix(&mut self.v[i], c[2], a) }
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Yuv, a: f32) {
        for j in y.max(0.0) as usize..(y + h).ceil().clamp(0.0, H as f32) as usize { let cy = ((j as f32 + 1.0).min(y + h) - (j as f32).max(y)).clamp(0.0, 1.0); for i in x.max(0.0) as usize..(x + w).ceil().clamp(0.0, W as f32) as usize { let cx = ((i as f32 + 1.0).min(x + w) - (i as f32).max(x)).clamp(0.0, 1.0); self.blend(i, j, c, a * cx * cy) } }
    }
    fn stamp(&mut self, m: &Mask, x: f32, y: f32, c: Yuv, a: f32) { for j in 0..m.h { for i in 0..m.w { let k = m.a[j * m.w + i]; if k > 0.01 { self.blend(x as usize + i, y as usize + j, c, k * a) } } } }
}
impl openh264::formats::YUVSource for Frame {
    fn dimensions(&self) -> (usize, usize) { (W, H) }
    fn strides(&self) -> (usize, usize, usize) { (W, W / 2, W / 2) }
    fn y(&self) -> &[u8] { &self.y }
    fn u(&self) -> &[u8] { &self.u }
    fn v(&self) -> &[u8] { &self.v }
}

struct Mask { w: usize, h: usize, a: Vec<f32> }
fn text(s: &str, px: f32, max: f32) -> Mask {
    let font = FontRef::try_from_slice(FONT).expect("embedded font");
    let width = |px: f32| { let f = font.as_scaled(px); let mut x = 0.0; let mut last = None; for c in s.chars() { let g = f.glyph_id(c); if let Some(l) = last { x += f.kern(l, g) } x += f.h_advance(g); last = Some(g) } x };
    let px = px * (max / width(px).max(1.0)).min(1.0);
    let f = font.as_scaled(px);
    let (w, h) = (width(px).ceil() as usize + 4, (f.ascent() - f.descent()).ceil() as usize + 4);
    let mut m = Mask { w, h, a: vec![0.0; w * h] };
    let mut x = 0.0; let mut last = None;
    for c in s.chars() {
        let g = f.glyph_id(c); if let Some(l) = last { x += f.kern(l, g) } last = Some(g);
        if let Some(o) = f.outline_glyph(g.with_scale_and_position(px, ab_glyph::point(x, f.ascent()))) { let b = o.px_bounds(); o.draw(|i, j, v| { let (a, b) = ((b.min.x + i as f32) as i32, (b.min.y + j as f32) as i32); if a >= 0 && b >= 0 && (a as usize) < w && (b as usize) < h { let k = b as usize * w + a as usize; m.a[k] = (m.a[k] + v).min(1.0) } }) }
        x += f.h_advance(g);
    }
    m
}

fn spectra(b: &Buf, frames: usize) -> Vec<[f32; BARS]> {
    use rustfft::{num_complex::Complex32 as C, FftPlanner};
    const N: usize = 4096;
    let fft = FftPlanner::<f32>::new().plan_fft_forward(N);
    let raw: Vec<[f32; BARS]> = (0..frames).into_par_iter().map(|f| {
        let c = (f as f32 / FPS as f32 * SR) as i64;
        let mut x: Vec<C> = (0..N).map(|i| { let k = c + i as i64 - N as i64 / 2; let s = if k >= 0 && (k as usize) < b.len() { b.l[k as usize] + b.r[k as usize] } else { 0.0 }; let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos(); C::new(s * w, 0.0) }).collect();
        fft.process(&mut x);
        std::array::from_fn(|k| {
            let lo = 45.0 * 260f32.powf(k as f32 / BARS as f32); let hi = 45.0 * 260f32.powf((k + 1) as f32 / BARS as f32);
            let (a, z) = ((lo / SR * N as f32) as usize, ((hi / SR * N as f32) as usize).max((lo / SR * N as f32) as usize + 1));
            let p = x[a..z.min(N / 2)].iter().map(|c| c.norm()).fold(0.0f32, f32::max) / N as f32;
            ((20.0 * (p + 1e-6).log10() + 62.0 + k as f32 * 0.3) / 52.0).clamp(0.0, 1.0)
        })
    }).collect();
    let mut out = raw; for i in 1..out.len() { for k in 0..BARS { let p = out[i - 1][k] - 0.035; if out[i][k] < p { out[i][k] = p } } }
    out
}

pub fn encode(s: &Scene, b: &Buf, prog: Progress) -> Res<Video> {
    use openh264::encoder::*;
    let frames = (b.len() as f32 / SR * FPS as f32).ceil() as usize;
    let sp = spectra(b, frames);
    let (bg0, bg1) = (hsl(s.hue, 0.42, 0.10), hsl((s.hue + 0.09) % 1.0, 0.5, 0.045));
    let mut base = Frame { y: vec![0; W * H], u: vec![0; W * H / 4], v: vec![0; W * H / 4] };
    let mut dz = crate::rng::Rng::new(5);
    for y in 0..H { for x in 0..W { let t = (y as f32 / H as f32 * 0.8 + x as f32 / W as f32 * 0.2).clamp(0.0, 1.0); let c = yuv(std::array::from_fn(|i| bg0[i] + (bg1[i] - bg0[i]) * t)); let k = y * W + x; base.y[k] = (c[0] + dz.f()) as u8; if x % 2 == 0 && y % 2 == 0 { let i = y / 2 * (W / 2) + x / 2; base.u[i] = (c[1] + 0.5) as u8; base.v[i] = (c[2] + 0.5) as u8 } } }
    let (white, soft) = (yuv([0.96, 0.96, 0.94]), yuv(hsl(s.hue, 0.25, 0.68)));
    let cols: Vec<Yuv> = (0..BARS).map(|k| yuv(hsl((s.hue + 0.02 + 0.2 * k as f32 / BARS as f32) % 1.0, 0.72, 0.62))).collect();
    base.stamp(&text(&s.title, 58.0, 1080.0), 80.0, 66.0, white, 1.0);
    base.stamp(&text(&s.sub, 24.0, 1080.0), 82.0, 142.0, soft, 1.0);
    // Song map along the bottom.
    let total = s.secs.max(1.0); let mapw = W as f32 - 160.0;
    for (a, d, _, e) in &s.sections { base.rect(80.0 + a / total * mapw, 640.0 - 22.0 * e, d / total * mapw - 3.0, 22.0 * e + 4.0, soft, 0.35) }
    let names: Vec<Mask> = s.sections.iter().map(|x| text(&x.2, 22.0, 400.0)).collect();
    let lyr: Vec<Mask> = s.lines.iter().map(|x| text(&x.2, 34.0, 1120.0)).collect();
    let cfg = EncoderConfig::new().bitrate(BitRate::from_bps(2_600_000)).max_frame_rate(FrameRate::from_hz(FPS as f32)).skip_frames(false).rate_control_mode(RateControlMode::Quality).intra_frame_period(IntraFramePeriod::from_num_frames(FPS * 4)).vui(VuiConfig::bt709()).usage_type(UsageType::CameraVideoRealTime);
    let err = |e: openh264::Error| format!("Video encoder: {e}");
    let mut enc = Encoder::with_api_config(openh264::OpenH264API::from_source(), cfg).map_err(err)?;
    let mut v = Video { w: W as u16, h: H as u16, fps: FPS, sps: vec![], pps: vec![], frames: Vec::with_capacity(frames) };
    // Frames are drawn in parallel batches and compressed in order.
    for (ci, c) in (0..frames).collect::<Vec<_>>().chunks(24).enumerate() {
        let drawn: Vec<Frame> = c.par_iter().map(|f| {
            let t = *f as f32 / FPS as f32; let mut fr = base.clone();
            let bw = (W as f32 - 160.0) / BARS as f32;
            for k in 0..BARS { let h = 6.0 + 250.0 * sp[*f][k].powf(1.25); let x = 80.0 + k as f32 * bw; fr.rect(x, 470.0 - h, bw - 5.0, h, cols[k], 0.95); fr.rect(x, 474.0, bw - 5.0, h * 0.28, cols[k], 0.16) }
            if let Some(i) = s.sections.iter().rposition(|x| x.0 <= t + 0.01) { let x = &s.sections[i]; let nx = 80.0 + x.0 / total * mapw; fr.stamp(&names[i], nx.min(W as f32 - 90.0 - names[i].w as f32), 660.0, white, 0.9); fr.rect(nx, 640.0 - 22.0 * x.3, x.1 / total * mapw - 3.0, 22.0 * x.3 + 4.0, white, 0.35) }
            fr.rect(80.0 + (t / total).min(1.0) * mapw, 610.0, 3.0, 38.0, white, 1.0);
            for (i, l) in s.lines.iter().enumerate() { if t >= l.0 && t < l.1 { let a = ((t - l.0) / 0.15).min((l.1 - t) / 0.15).clamp(0.0, 1.0); fr.stamp(&lyr[i], (W - lyr[i].w) as f32 / 2.0, 540.0, white, a) } }
            fr
        }).collect();
        for fr in &drawn {
            let bs = enc.encode(fr).map_err(err)?;
            let raw = bs.to_vec();
            let mut out = vec![]; let mut key = false;
            for n in nals(&raw) { match n[0] & 31 { 7 => v.sps = n.to_vec(), 8 => v.pps = n.to_vec(), t => { key |= t == 5; out.extend((n.len() as u32).to_be_bytes()); out.extend(n) } } }
            v.frames.push((out, key));
        }
        if !prog((ci * 24) as f32 / frames as f32) { return Err(CANCELLED.into()) }
    }
    if v.sps.len() < 4 || v.pps.is_empty() { return Err("Video encoder produced no stream header".into()) }
    Ok(v)
}

/// Split an Annex B stream at its start codes.
fn nals(b: &[u8]) -> Vec<&[u8]> {
    let mut st = vec![]; let mut i = 0;
    while i + 3 <= b.len() { if b[i] == 0 && b[i + 1] == 0 && b[i + 2] == 1 { st.push(i + 3); i += 3 } else { i += 1 } }
    (0..st.len()).map(|k| { let e = if k + 1 < st.len() { let mut e = st[k + 1] - 3; while e > st[k] && b[e - 1] == 0 { e -= 1 } e } else { b.len() }; &b[st[k]..e] }).filter(|n| !n.is_empty()).collect()
}
