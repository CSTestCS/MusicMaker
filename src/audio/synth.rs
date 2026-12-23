//! Virtual-analogue, FM and chip voices, described as data.

use super::fx::Svf;
use super::*;
use crate::compose::Note;
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq)]
pub enum W { Saw, Square, Tri, Sine, Pulse(f32), Tri4 }

#[derive(Clone, Copy)]
pub struct Patch {
    /// wave, semitone offset, level
    pub osc: &'static [(W, f32, f32)],
    pub voices: usize,
    /// detune spread in cents
    pub det: f32,
    pub noise: f32,
    /// base cutoff Hz (0 = open), envelope amount in octaves, resonance
    pub cut: f32, pub env: f32, pub q: f32, pub slope24: bool,
    pub amp: [f32; 4],
    pub fil: [f32; 3],
    /// vibrato cents and tremolo depth
    pub vib: f32,
    pub trem: f32,
    /// FM: ratio, index, index decay secs, sustain share
    pub fm: Option<(f32, f32, f32, f32)>,
    pub drive: f32,
    pub width: f32,
    /// slow filter motion, octaves
    pub drift: f32,
    /// chord arpeggiation in chip style
    pub chip: bool,
}
const B: Patch = Patch { osc: &[(W::Saw, 0.0, 1.0)], voices: 1, det: 0.0, noise: 0.0, cut: 0.0, env: 0.0, q: 0.8, slope24: false, amp: [0.004, 0.2, 0.8, 0.12], fil: [0.002, 0.3, 0.2], vib: 0.0, trem: 0.0, fm: None, drive: 0.0, width: 0.5, drift: 0.0, chip: false };

pub fn patch(id: &str) -> Option<Patch> {
    use W::*;
    Some(match id {
        "saw_lead" => Patch { osc: &[(Saw, 0.0, 0.7), (Saw, -12.0, 0.3)], voices: 3, det: 14.0, cut: 1800.0, env: 1.8, q: 1.2, amp: [0.006, 0.3, 0.75, 0.16], fil: [0.01, 0.5, 0.5], vib: 14.0, drive: 0.15, width: 0.5, ..B },
        "square_lead" => Patch { osc: &[(Square, 0.0, 0.6), (Pulse(0.3), 0.05, 0.4)], voices: 1, cut: 2600.0, env: 1.0, q: 1.0, amp: [0.005, 0.2, 0.7, 0.12], vib: 16.0, ..B },
        "soft_lead" => Patch { osc: &[(Tri4, 0.0, 0.8), (Sine, 12.0, 0.2)], cut: 3200.0, env: 0.5, amp: [0.02, 0.3, 0.8, 0.2], vib: 12.0, ..B },
        "supersaw" => Patch { osc: &[(Saw, 0.0, 1.0)], voices: 7, det: 26.0, cut: 5200.0, env: 0.8, q: 0.8, amp: [0.006, 0.4, 0.75, 0.22], fil: [0.005, 0.4, 0.4], width: 0.95, ..B },
        "pluck" => Patch { osc: &[(Saw, 0.0, 0.6), (Square, 0.08, 0.4)], voices: 2, det: 10.0, cut: 500.0, env: 3.6, q: 1.6, amp: [0.002, 0.35, 0.0, 0.2], fil: [0.001, 0.16, 0.0], width: 0.6, ..B },
        "digital_pluck" => Patch { osc: &[(Pulse(0.25), 0.0, 0.6), (Tri, 12.0, 0.4)], voices: 2, det: 7.0, cut: 900.0, env: 3.0, q: 2.4, amp: [0.001, 0.26, 0.05, 0.14], fil: [0.001, 0.1, 0.05], width: 0.7, ..B },
        "fm_bell" => Patch { osc: &[(Sine, 0.0, 1.0)], voices: 2, det: 5.0, fm: Some((3.5, 2.6, 0.7, 0.05)), amp: [0.002, 1.6, 0.0, 0.9], width: 0.6, ..B },
        "fm_ep" => Patch { osc: &[(Sine, 0.0, 0.9), (Sine, 12.0, 0.12)], voices: 2, det: 6.0, fm: Some((1.0, 1.5, 0.45, 0.25)), amp: [0.003, 1.8, 0.25, 0.25], trem: 0.12, width: 0.6, ..B },
        "warm_pad" => Patch { osc: &[(Saw, 0.0, 0.7), (Saw, -12.0, 0.35), (Tri, 0.0, 0.3)], voices: 4, det: 16.0, cut: 700.0, env: 0.8, amp: [0.45, 1.0, 0.85, 0.9], fil: [0.8, 1.5, 0.6], width: 0.9, drift: 0.5, ..B },
        "string_machine" => Patch { osc: &[(Saw, 0.0, 0.6), (Saw, 12.0, 0.4)], voices: 5, det: 18.0, cut: 3000.0, env: 0.3, amp: [0.16, 0.6, 0.9, 0.5], fil: [0.3, 1.0, 0.8], width: 0.95, ..B },
        "air_pad" => Patch { osc: &[(Tri, 0.0, 0.6), (Sine, 12.0, 0.4), (Saw, 0.0, 0.18)], voices: 3, det: 12.0, noise: 0.05, cut: 2400.0, env: 0.4, amp: [0.8, 1.0, 0.9, 1.4], fil: [1.2, 2.0, 0.7], width: 1.0, drift: 0.9, ..B },
        "glass_pad" => Patch { osc: &[(Sine, 0.0, 0.8), (Sine, 19.0, 0.12)], voices: 3, det: 9.0, fm: Some((2.0, 1.1, 2.5, 0.35)), amp: [0.3, 1.5, 0.7, 1.4], width: 0.9, ..B },
        "dark_pad" => Patch { osc: &[(Saw, 0.0, 0.6), (Square, -12.0, 0.4)], voices: 4, det: 20.0, cut: 330.0, env: 0.7, q: 1.2, amp: [0.6, 1.0, 0.9, 1.0], fil: [1.0, 2.0, 0.6], width: 0.8, drift: 0.8, ..B },
        "poly_brass" => Patch { osc: &[(Saw, 0.0, 1.0)], voices: 3, det: 13.0, cut: 600.0, env: 2.6, amp: [0.03, 0.4, 0.75, 0.2], fil: [0.06, 0.35, 0.45], width: 0.7, ..B },
        "dub_stab" => Patch { osc: &[(Saw, 0.0, 0.6), (Square, 0.1, 0.4)], voices: 3, det: 12.0, cut: 480.0, env: 2.2, q: 1.8, amp: [0.002, 0.28, 0.0, 0.25], fil: [0.002, 0.18, 0.0], width: 0.7, ..B },
        "sub" => Patch { osc: &[(Sine, 0.0, 0.9), (Tri, 0.0, 0.25)], amp: [0.006, 0.4, 0.85, 0.07], drive: 0.12, width: 0.0, ..B },
        "warm_bass" => Patch { osc: &[(Tri, 0.0, 0.8), (Sine, -12.0, 0.4)], cut: 600.0, amp: [0.05, 0.8, 0.85, 0.4], width: 0.0, ..B },
        "saw_bass" => Patch { osc: &[(Saw, 0.0, 0.6), (Square, -12.0, 0.45)], voices: 1, cut: 260.0, env: 2.6, q: 1.3, slope24: true, amp: [0.003, 0.25, 0.7, 0.07], fil: [0.002, 0.18, 0.25], drive: 0.25, width: 0.0, ..B },
        "moog_bass" => Patch { osc: &[(Saw, 0.0, 0.5), (Saw, 0.07, 0.4), (Square, -12.0, 0.4)], cut: 180.0, env: 3.0, q: 1.6, slope24: true, amp: [0.003, 0.3, 0.65, 0.06], fil: [0.002, 0.22, 0.2], drive: 0.3, width: 0.0, ..B },
        "fm_bass" => Patch { osc: &[(Sine, 0.0, 1.0)], fm: Some((1.0, 3.2, 0.18, 0.25)), amp: [0.002, 0.4, 0.6, 0.06], drive: 0.15, width: 0.0, ..B },
        "organ_bass" => Patch { osc: &[(Sine, 0.0, 0.8), (Sine, 12.0, 0.45), (Sine, 19.0, 0.18)], amp: [0.002, 0.25, 0.55, 0.05], drive: 0.2, width: 0.0, ..B },
        "reese" => Patch { osc: &[(Saw, 0.0, 0.7), (Sine, -12.0, 0.5)], voices: 3, det: 34.0, cut: 420.0, env: 0.5, q: 1.1, slope24: true, amp: [0.012, 0.4, 0.95, 0.1], drive: 0.4, width: 0.25, drift: 1.3, ..B },
        "acid" => Patch { osc: &[(Saw, 0.0, 1.0)], cut: 260.0, env: 3.2, q: 6.5, slope24: true, amp: [0.002, 0.3, 0.5, 0.04], fil: [0.001, 0.16, 0.05], drive: 0.45, width: 0.0, drift: 0.9, ..B },
        "808" => Patch { osc: &[(Sine, 0.0, 1.0)], amp: [0.002, 1.6, 0.35, 0.12], drive: 0.35, width: 0.0, ..B },
        "chip_pulse" => Patch { osc: &[(Pulse(0.5), 0.0, 1.0)], amp: [0.001, 0.1, 0.75, 0.02], vib: 18.0, width: 0.0, chip: true, ..B },
        "chip_thin" => Patch { osc: &[(Pulse(0.125), 0.0, 1.0)], amp: [0.001, 0.12, 0.6, 0.02], vib: 14.0, width: 0.0, chip: true, ..B },
        "chip_soft" => Patch { osc: &[(Pulse(0.25), 0.0, 0.8)], amp: [0.02, 0.4, 0.5, 0.05], width: 0.0, chip: true, ..B },
        "chip_arp" => Patch { osc: &[(Pulse(0.25), 0.0, 1.0)], amp: [0.001, 0.09, 0.3, 0.02], width: 0.0, chip: true, ..B },
        "chip_tri" => Patch { osc: &[(Tri4, 0.0, 1.0)], amp: [0.001, 0.05, 0.95, 0.02], width: 0.0, chip: true, ..B },
        _ => return None,
    })
}

#[inline]
fn blep(t: f32, dt: f32) -> f32 {
    if t < dt { let x = t / dt; x + x - x * x - 1.0 } else if t > 1.0 - dt { let x = (t - 1.0) / dt; x * x + x + x + 1.0 } else { 0.0 }
}
#[inline]
fn wave(w: W, p: f32, dt: f32) -> f32 {
    match w {
        W::Saw => 2.0 * p - 1.0 - blep(p, dt),
        W::Square => wave(W::Pulse(0.5), p, dt),
        W::Pulse(d) => { let mut q = p + 1.0 - d; if q >= 1.0 { q -= 1.0 } (if p < d { 1.0 } else { -1.0 }) + blep(p, dt) - blep(q, dt) - (2.0 * d - 1.0) }
        W::Tri => 1.0 - 4.0 * (p - 0.5).abs(),
        W::Sine => (TAU * p).sin(),
        W::Tri4 => ((1.0 - 4.0 * (p - 0.5).abs()) * 7.5).round() / 7.5 * 0.6 + (1.0 - 4.0 * (p - 0.5).abs()) * 0.4,
    }
}

pub fn render(p: &Patch, n: &Note, secs: f32, bright: f32, seed: u64) -> Buf {
    fast_floats();
    let [a, d, s, r] = p.amp;
    let len = ((secs + r * 1.6) * SR) as usize + 64;
    let mut out = Buf::new(len);
    let mut rng = crate::rng::Rng::new(seed);
    let nv = p.voices.max(1);
    let f0 = midi_hz(n.pitch as f32);
    struct V { ph: f32, inc: f32, w: W, gl: f32, gr: f32, fmph: f32 }
    let mut vs: Vec<V> = vec![];
    for (w, semi, lv) in p.osc {
        for v in 0..nv {
            let x = if nv > 1 { v as f32 / (nv - 1) as f32 * 2.0 - 1.0 } else { 0.0 };
            let cents = x * p.det + semi * 100.0;
            let g = lv / (nv as f32).sqrt() * if nv > 1 { 1.0 - 0.25 * x.abs() } else { 1.0 };
            let pan = x * p.width * if v % 2 == 0 { 1.0 } else { -1.0 };
            let an = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
            vs.push(V { ph: if p.chip || nv == 1 { 0.0 } else { rng.f() }, inc: f0 * 2f32.powf(cents / 1200.0) / SR, w: *w, gl: g * an.cos() * 1.3, gr: g * an.sin() * 1.3, fmph: 0.0 });
        }
    }
    let (mut f1, mut f2, mut f3, mut f4) = (Svf::default(), Svf::default(), Svf::default(), Svf::default());
    let vel = n.vel.powf(1.3);
    let slide = if n.slide != 0 { (n.slide - n.pitch) as f32 } else { 0.0 };
    let is808 = p.osc.len() == 1 && p.osc[0].0 == W::Sine && p.fm.is_none() && p.drive > 0.3;
    let dg = 1.0 + p.drive * 5.0;
    let lfo0 = rng.f();
    let key = (f0 / 261.6).powf(0.45);
    let kd = 5.0 / d.max(0.01);
    let mut rel_lv = 0.0f32;
    let mut pm = 1.0f32;
    for i in 0..len {
        let t = i as f32 / SR;
        if i % 32 == 0 {
            let mut c = 0.0;
            if slide != 0.0 { c += slide * 100.0 * (-t / 0.035).exp() }
            if p.vib > 0.0 && t > 0.22 { c += p.vib * ((t - 0.22) / 0.4).min(1.0) * (TAU * 5.4 * t).sin() }
            if is808 { c += 2400.0 * (-t / 0.012).exp() }
            pm = 2f32.powf(c / 1200.0);
            if p.cut > 0.0 {
                let [fa, fd, fs] = p.fil;
                let e = if t < fa { t / fa } else { fs + (1.0 - fs) * (-(t - fa) / fd * 2.5).exp() };
                let lf = if p.drift > 0.0 { p.drift * 0.5 * (TAU * (0.11 * t + lfo0)).sin() } else { 0.0 };
                let fc = (p.cut * key * bright * 2f32.powf(p.env * e * (0.55 + 0.45 * n.vel) + lf)).clamp(40.0, 18000.0);
                f1.set(fc, p.q); f2.set(fc, p.q);
                if p.slope24 { f3.set(fc, 0.7); f4.set(fc, 0.7) }
            }
        }
        let mut e = if t < a { t / a } else { s + (1.0 - s) * (-(t - a) * kd).exp() };
        if t >= secs { if rel_lv == 0.0 { rel_lv = e.max(1e-4) } e = rel_lv * (-(t - secs) / r * 4.6).exp() }
        let (mut l, mut rr) = (0.0, 0.0);
        for v in vs.iter_mut() {
            let inc = v.inc * pm;
            let y = if let Some((ratio, ix, dec, su)) = p.fm {
                v.fmph += inc * ratio; if v.fmph >= 1.0 { v.fmph -= 1.0 }
                let k = ix * (0.4 + 0.6 * n.vel) * (su + (1.0 - su) * (-t / dec * 2.5).exp()) * bright.min(1.5) / (1.0 + f0 / 1800.0);
                (TAU * v.ph + k * (TAU * v.fmph).sin()).sin()
            } else { wave(v.w, v.ph, inc) };
            v.ph += inc; if v.ph >= 1.0 { v.ph -= 1.0 }
            l += y * v.gl; rr += y * v.gr;
        }
        if p.noise > 0.0 { l += p.noise * (rng.f() * 2.0 - 1.0); rr += p.noise * (rng.f() * 2.0 - 1.0) }
        if p.cut > 0.0 { l = f1.lp(l); rr = f2.lp(rr); if p.slope24 { l = f3.lp(l); rr = f4.lp(rr) } }
        if p.drive > 0.0 { l = (l * dg).tanh() * 0.8; rr = (rr * dg).tanh() * 0.8 }
        let tr = if p.trem > 0.0 { 1.0 - p.trem * (0.5 + 0.5 * (TAU * 4.8 * t).sin()) } else { 1.0 };
        let g = e * vel * tr * 0.5 * ((len - i) as f32 / 256.0).min(1.0);
        out.l[i] = l * g; out.r[i] = rr * g;
    }
    out
}
