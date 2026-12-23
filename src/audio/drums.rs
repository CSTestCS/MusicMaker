//! Drum synthesis (analogue-style kits). Notes use General MIDI drum numbers.

use super::fx::*;
use super::*;
use crate::rng::Rng;
use std::f32::consts::TAU;

struct Kit { kick: (f32, f32, f32, f32), snare: (f32, f32, f32), clap: f32, hat: (f32, f32), oh: f32, drive: f32, dark: f32, gate: f32, chip: bool }
fn kit(id: &str) -> Kit {
    // kick: base Hz, sweep, decay, click · snare: tone Hz, body decay, noise decay
    let b = Kit { kick: (48.0, 5.0, 0.32, 0.5), snare: (190.0, 0.10, 0.16), clap: 0.18, hat: (0.035, 9000.0), oh: 0.28, drive: 0.15, dark: 0.0, gate: 0.0, chip: false };
    match id {
        "kit_808" => Kit { kick: (46.0, 3.0, 0.75, 0.2), snare: (175.0, 0.12, 0.14), hat: (0.045, 8000.0), oh: 0.35, ..b },
        "kit_trap" => Kit { kick: (44.0, 6.0, 0.38, 0.6), snare: (200.0, 0.08, 0.2), clap: 0.22, hat: (0.028, 9500.0), drive: 0.3, ..b },
        "kit_techno" => Kit { kick: (46.0, 7.0, 0.34, 0.7), snare: (180.0, 0.07, 0.13), hat: (0.03, 8500.0), oh: 0.2, drive: 0.5, ..b },
        "kit_dnb" => Kit { kick: (56.0, 5.0, 0.2, 0.8), snare: (215.0, 0.09, 0.2), hat: (0.03, 8000.0), oh: 0.2, drive: 0.35, ..b },
        "kit_gated" => Kit { kick: (52.0, 4.0, 0.28, 0.5), snare: (185.0, 0.14, 0.5), clap: 0.3, gate: 0.26, drive: 0.2, ..b },
        "kit_lofi" => Kit { kick: (54.0, 3.0, 0.2, 0.3), snare: (180.0, 0.08, 0.12), hat: (0.03, 6500.0), oh: 0.18, drive: 0.35, dark: 1.0, ..b },
        "kit_boombap" => Kit { kick: (58.0, 3.5, 0.2, 0.7), snare: (195.0, 0.11, 0.17), hat: (0.04, 6500.0), oh: 0.2, drive: 0.5, dark: 0.45, ..b },
        "kit_chip" => Kit { chip: true, ..b },
        _ => b,
    }
}

pub fn is_synth_kit(id: &str) -> bool { matches!(id, "kit_808" | "kit_909" | "kit_trap" | "kit_techno" | "kit_dnb" | "kit_gated" | "kit_lofi" | "kit_boombap" | "kit_chip" | "perc_electro") }

pub fn render(id: &str, note: i32, var: u64) -> Buf {
    fast_floats();
    let k = kit(id);
    let mut r = Rng::new(note as u64 * 977 + var * 31 + crate::rng::hash_str(id));
    let mut noise = move || r.f() * 2.0 - 1.0;
    let v = 1.0 + (var as f32 - 1.0) * 0.012;
    let sr = |s: f32| (s * SR) as usize;
    let mut m: Vec<f32>;
    let mut pan = 0.0f32;
    if k.chip {
        // stepped noise and pitch-dropped squares
        let (len, per, tone) = match note { 36 => (0.16, 0, 150.0), 38 | 39 | 37 => (0.14, 6, 0.0), 42 | 44 => (0.03, 1, 0.0), 46 => (0.14, 1, 0.0), 49 | 51 | 52 => (0.5, 2, 0.0), n => (0.16, 0, 70.0 + (n - 40) as f32 * 14.0) };
        m = vec![0.0; sr(len)];
        let (mut ph, mut h) = (0.0f32, 0.0);
        let n = m.len();
        for i in 0..n { let t = i as f32 / n as f32; let x = if tone > 0.0 { ph += tone * (1.0 - 0.75 * t) / SR; if ph.fract() < 0.5 { 1.0 } else { -1.0 } } else { if i % (per * 4) as usize == 0 { h = if noise() > 0.0 { 1.0 } else { -1.0 } } h }; m[i] = x * ((1.0 - t) * 15.0).round() / 15.0 * 0.5 }
    } else {
        match note {
            35 | 36 => {
                let (f, sw, d, cl) = k.kick; m = vec![0.0; sr(d * 2.2 + 0.05)]; let mut ph = 0.0f32; let mut lp = Svf::new(5000.0, 0.7);
                for i in 0..m.len() { let t = i as f32 / SR; let fr = f * v * (1.0 + sw * (-t / 0.018).exp() + 0.6 * (-t / 0.06).exp()); ph += fr / SR; let e = (-t / d * 2.6).exp() * (t / 0.001).min(1.0); m[i] = ((TAU * ph).sin() * (1.0 + 2.0 * k.drive)).tanh() * e + lp.lp(noise()) * cl * (-t / 0.004).exp() * 0.5 }
            }
            38 | 40 => {
                let (f, bd, nd) = k.snare; m = vec![0.0; sr(nd * 3.0 + 0.1)]; let (mut p1, mut p2) = (0.0f32, 0.0f32); let mut hp = Svf::new(1400.0, 0.7); let mut bp = Svf::new(3600.0, 0.8);
                for i in 0..m.len() { let t = i as f32 / SR; let sw = 1.0 + 0.5 * (-t / 0.012).exp(); p1 += f * v * sw / SR; p2 += f * 1.62 * v * sw / SR; let body = ((TAU * p1).sin() + 0.6 * (TAU * p2).sin()) * (-t / bd * 2.3).exp() * 0.55; let x = noise(); let nz = (hp.hp(x) * 0.6 + bp.bp(x) * 0.9) * (-t / nd * 2.3).exp(); m[i] = (body + nz * 0.8) * (t / 0.0007).min(1.0) }
                if k.gate > 0.0 { let g = sr(k.gate); for i in g..m.len() { m[i] *= (-((i - g) as f32) / (0.012 * SR)).exp() } }
            }
            39 => { m = vec![0.0; sr(k.clap * 2.5 + 0.05)]; let mut bp = Svf::new(1500.0 * v, 1.1); let mut hp = Svf::new(700.0, 0.7); for i in 0..m.len() { let t = i as f32 / SR; let burst = [0.0, 0.011, 0.022].iter().map(|o| if t >= *o { (-(t - o) / 0.0045).exp() } else { 0.0 }).fold(0.0f32, f32::max); let tail = if t > 0.03 { (-(t - 0.03) / k.clap * 2.6).exp() * 0.8 } else { 0.0 }; m[i] = hp.hp(bp.bp(noise())) * burst.max(tail) * 2.6 } }
            37 => { m = vec![0.0; sr(0.07)]; for i in 0..m.len() { let t = i as f32 / SR; m[i] = ((TAU * 1720.0 * v * t).sin() * 0.6 + (TAU * 820.0 * t).sin() * 0.5) * (-t / 0.012).exp() + noise() * 0.25 * (-t / 0.003).exp() } }
            42 | 44 | 46 | 49 | 51 | 52 | 53 | 57 | 54 => {
                let d = match note { 42 => k.hat.0, 44 => k.hat.0 * 0.8, 46 => k.oh, 54 => 0.09, 51 => 0.5, 53 => 0.7, _ => 1.1 };
                m = vec![0.0; sr(d * 3.2 + 0.02)];
                let fs = [205.3f32, 304.4, 369.6, 522.7, 800.0, 540.0]; let mut ph = [0.0f32; 6];
                let mut hp = Svf::new(if note >= 49 && note != 54 { 4200.0 } else { k.hat.1 * 0.75 }, 0.9); let mut hp2 = Svf::new(if note >= 49 { 3000.0 } else { 5500.0 }, 0.7);
                for i in 0..m.len() { let t = i as f32 / SR; let mut x = 0.0; for (p, f) in ph.iter_mut().zip(fs) { *p += f * 1.95 * v / SR; x += if p.fract() < 0.5 { 0.17 } else { -0.17 } } let x = x * 0.7 + noise() * if note == 49 || note == 57 { 0.7 } else { 0.4 }; let e = (-t / d * 2.4).exp() * (t / 0.0006).min(1.0); let bell = if note == 53 || note == 51 { (TAU * 1180.0 * t).sin() * 0.12 * (-t / 0.3).exp() } else { 0.0 }; m[i] = hp2.hp(hp.hp(x)) * e * 1.4 + bell }
                pan = if note == 51 { 0.3 } else if note == 49 { -0.3 } else { 0.18 };
            }
            56 => { m = vec![0.0; sr(0.3)]; let mut bp = Svf::new(1000.0, 1.5); for i in 0..m.len() { let t = i as f32 / SR; let q = |f: f32| if (f * t).fract() < 0.5 { 1.0 } else { -1.0 }; m[i] = bp.bp(q(562.0) + q(845.0)) * 0.5 * ((-t / 0.02).exp() * 0.5 + (-t / 0.11).exp() * 0.5) } pan = 0.25 }
            70 | 69 | 82 | 81 => { m = vec![0.0; sr(0.09)]; let mut hp = Svf::new(6000.0, 0.8); for i in 0..m.len() { let t = i as f32 / SR; m[i] = hp.hp(noise()) * (t / 0.012).min(1.0) * (-(t - 0.012).max(0.0) / 0.022).exp() * 0.7 } pan = -0.3 }
            75 | 76 | 77 => { m = vec![0.0; sr(0.08)]; let f = match note { 75 => 2450.0, 76 => 1250.0, _ => 880.0 }; for i in 0..m.len() { let t = i as f32 / SR; m[i] = (TAU * f * v * t).sin() * (-t / 0.018).exp() * 0.7 } pan = -0.25 }
            n => { // toms, congas and bongos
                let f = match n { 60 => 330.0, 61 => 245.0, 62 => 290.0, 63 => 220.0, 64 => 165.0, n => 78.0 + (n - 41).clamp(0, 12) as f32 * 11.0 }; let d = if n >= 60 { 0.13 } else { 0.28 };
                m = vec![0.0; sr(d * 2.6)]; let mut ph = 0.0f32; for i in 0..m.len() { let t = i as f32 / SR; ph += f * v * (1.0 + 0.45 * (-t / 0.03).exp()) / SR; m[i] = (TAU * ph).sin() * (-t / d * 2.6).exp() * 0.85 + noise() * 0.15 * (-t / 0.008).exp() } pan = (n % 5) as f32 * 0.15 - 0.3;
            }
        }
    }
    let an = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
    let mut b = Buf { l: m.iter().map(|x| x * an.cos() * 1.41).collect(), r: m.iter().map(|x| x * an.sin() * 1.41).collect() };
    if k.drive > 0.0 && !k.chip { saturate(&mut b, k.drive * 0.35) }
    if k.dark > 0.0 { lowpass(&mut b, 11000.0 - 5500.0 * k.dark); let st = 2f32.powi(11 - (k.dark * 2.0) as i32); each(&mut b, |l, r| ((l * st).round() / st, (r * st).round() / st)) }
    let n = b.len(); for i in 0..n.min(200) { let g = i as f32 / 200.0; b.l[n - 1 - i] *= g; b.r[n - 1 - i] *= g }
    // even out levels between instruments of the kit
    let lvl = match note { 35 | 36 => 1.0, 38 | 40 => 0.8, 39 => 0.7, 37 => 0.5, 42 | 44 => 0.36, 46 => 0.36, 49 | 57 | 52 => 0.42, 51 | 53 => 0.3, _ => 0.5 };
    let p = b.peak().max(1e-3); each(&mut b, |l, r| (l / p * lvl, r / p * lvl));
    b
}
