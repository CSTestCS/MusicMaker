//! Singing synthesis. Recorded sound transitions are joined into a continuous spectral envelope,
//! then excited by a pulse train that follows the melody plus shaped breath noise.

use super::align::{Score, Sung};
use super::bank::{self, Bank, Frame, NAP, NB};
use super::g2p::is_vowel;
use super::effects::{line_in, Effects, Snap};
use super::VoiceCfg;
use crate::audio::{db, fast_floats, fx, midi_hz, Buf, SR};
use crate::compose::Song;
use crate::rng::Rng;
use crate::theory::{chord_scale, idx_to_pitch};
use rayon::prelude::*;
use rustfft::{num_complex::Complex32 as C, FftPlanner};
use std::f32::consts::{PI, TAU};

const HOP: f32 = 0.005;
const N: usize = 1024;
const CENTRE: [i32; 4] = [67, 66, 58, 53];

#[derive(Clone, Copy)]
struct Nt { t: f32, end: f32, p: f32, vel: f32, fresh: bool }
struct Seg { ph: String, a: f32, b: f32 }

fn unvoiced(p: &str) -> bool { matches!(p, "p" | "t" | "k" | "f" | "th" | "s" | "sh" | "ch" | "hh" | "pau") }
fn sonorant(p: &str) -> bool { is_vowel(p) || matches!(p, "m" | "n" | "ng" | "l" | "r" | "w" | "y") }

/// Lay phones out in time: vowels start on the beat, consonants borrow time before them.
fn layout(b: &Bank, v: &[Sung], nt: &mut [Nt], cfg: &VoiceCfg) -> Vec<Seg> {
    let dc = |p: &String| (b.dur.get(p).copied().unwrap_or(0.07) * (0.72 + 0.35 * cfg.diction)).clamp(0.03, 0.14);
    let idx: Vec<usize> = (0..v.len()).filter(|i| v[*i].syl.is_some()).collect();
    let mut segs: Vec<Seg> = vec![];
    let first = v[idx[0]].syl.as_ref().unwrap();
    let mut t = nt[idx[0]].t - first.onset.iter().map(dc).sum::<f32>();
    for c in &first.onset { let d = dc(c); segs.push(Seg { ph: c.clone(), a: t, b: t + d }); t += d }
    for (k, i) in idx.iter().enumerate() {
        let s = v[*i].syl.as_ref().unwrap();
        let last_note = idx.get(k + 1).map_or(v.len(), |x| *x) - 1;
        let v0 = nt[*i].t;
        let mut e = nt[last_note].end;
        let nx = idx.get(k + 1).map(|j| (nt[*j].t, v[*j].syl.as_ref().unwrap()));
        let mut coda = s.coda.clone();
        let mut onset: Vec<String> = nx.map_or(vec![], |x| x.1.onset.clone());
        let join = nx.map_or(false, |x| x.0 - e < 0.24);
        if join { e = nx.unwrap().0; if coda.last().is_some() && coda.last() == onset.first() { coda.pop(); } }
        if !join { e = v0 + (e - v0) * (0.68 + 0.32 * cfg.legato) }
        let (mut dcod, mut dons): (Vec<f32>, Vec<f32>) = (coda.iter().map(dc).collect(), onset.iter().map(dc).collect());
        let tot: f32 = dcod.iter().sum::<f32>() + if join { dons.iter().sum::<f32>() } else { 0.0 };
        let room = (e - v0) * 0.58;
        if tot > room { let f = room / tot; for x in dcod.iter_mut() { *x *= f } if join { for x in dons.iter_mut() { *x *= f } } }
        let cons: f32 = dcod.iter().sum::<f32>() + if join { dons.iter().sum() } else { 0.0 };
        // Released endings keep the vowel for the written length and let the coda trail off.
        let vend = if join { e - cons } else { (e - cons * 0.5).max(v0 + 0.05) };
        let nuc = if s.nucleus == "ax" && vend - v0 > 0.22 { "ah".to_string() } else { s.nucleus.clone() };
        segs.push(Seg { ph: nuc, a: v0, b: vend });
        let mut t = vend;
        for (c, d) in coda.iter().zip(&dcod) { segs.push(Seg { ph: c.clone(), a: t, b: t + d }); t += d }
        if !join {
            nt[last_note].end = t;
            if let Some((tn, _)) = nx {
                let o: f32 = dons.iter().sum();
                let gap = tn - o;
                if gap > t + 0.03 { segs.push(Seg { ph: "pau".into(), a: t, b: gap }) } else if let Some(l) = segs.last_mut() { l.b = gap.max(l.a + 0.02) }
                t = gap;
            }
        }
        for (c, d) in onset.drain(..).zip(&dons) { segs.push(Seg { ph: c, a: t, b: t + d }); t += d }
    }
    segs
}

fn lerp(a: &Frame, b: &Frame, x: f32) -> Frame {
    Frame { s: std::array::from_fn(|i| a.s[i] + (b.s[i] - a.s[i]) * x), a: std::array::from_fn(|i| a.a[i] + (b.a[i] - a.a[i]) * x), v: if x < 0.5 { a.v } else { b.v } }
}
/// Bend both sides of a join so that they meet halfway.
fn smooth_join(l: &mut [Frame], r: &mut [Frame], span: usize) {
    let (Some(a), Some(b)) = (l.last().copied(), r.first().copied()) else { return };
    let d: Vec<f32> = (0..NB).map(|i| (b.s[i] - a.s[i]) * 0.5).collect();
    let da: Vec<f32> = (0..NAP).map(|i| (b.a[i] - a.a[i]) * 0.5).collect();
    let (nl, nr) = (l.len(), r.len());
    for k in 0..span.min(nl) { let w = 1.0 - k as f32 / span.min(nl) as f32; let f = &mut l[nl - 1 - k]; for i in 0..NB { f.s[i] += d[i] * w } for i in 0..NAP { f.a[i] += da[i] * w } }
    for k in 0..span.min(nr) { let w = 1.0 - k as f32 / span.min(nr) as f32; let f = &mut r[k]; for i in 0..NB { f.s[i] -= d[i] * w } for i in 0..NAP { f.a[i] -= da[i] * w } }
}

fn envelope(b: &Bank, segs: &[Seg], t0: f32, n: usize, r: &mut Rng) -> Vec<Frame> {
    let quiet = Frame { s: [-120.0; NB], a: [1.0; NAP], v: 0.0 };
    let mut out = vec![quiet; n];
    for (i, s) in segs.iter().enumerate() {
        if s.ph == "pau" { continue }
        let prev = if i > 0 { segs[i - 1].ph.as_str() } else { "pau" };
        let next = segs.get(i + 1).map_or("pau", |x| x.ph.as_str());
        let mut l: Vec<Frame> = b.unit(prev, &s.ph).map_or(vec![], |u| u.frames[u.boundary..].to_vec());
        let mut rr: Vec<Frame> = b.unit(&s.ph, next).map_or(vec![], |u| u.frames[..u.boundary].to_vec());
        let vowel = is_vowel(&s.ph);
        let want = ((s.b - s.a) / HOP).max(1.0);
        let sus = b.sustain.get(&s.ph);
        if vowel { let m = (want * 0.42) as usize; if l.len() > m.max(6) { l.truncate(m.max(6)) } if rr.len() > m.max(6) { let k = rr.len() - m.max(6); rr.drain(..k); } }
        let have = l.len() + rr.len();
        let mut src: Vec<Frame>;
        if let (Some(su), true) = (sus, want as usize > have + 6) {
            // Hold the steady part, wandering slowly through it so the tone stays alive.
            let k = want as usize - have;
            let m = su.len() as f32 - 1.0;
            let (mut u, mut dir) = (r.f() * m, 1.0f32);
            let mut mid: Vec<Frame> = (0..k).map(|_| { u += dir * r.range(0.15, 0.5); if u >= m { u = m; dir = -1.0 } if u <= 0.0 { u = 0.0; dir = 1.0 } let q = (u as usize).min(su.len() - 2); lerp(&su[q], &su[q + 1], u - q as f32) }).collect();
            let sp = 18.min(k / 2 + 1);
            smooth_join(&mut l, &mut mid, sp);
            smooth_join(&mut mid, &mut rr, sp);
            src = l; src.extend(mid); src.extend(rr);
        } else { smooth_join(&mut l, &mut rr, 8); src = l; src.extend(rr) }
        if src.is_empty() { if let Some(su) = sus { src = su.clone() } else { continue } }
        // Voicing follows the phone, not the recording's accidents.
        let ns = src.len();
        let ref_ap = sus.map(|s| s[s.len() / 2].a);
        for (k, f) in src.iter_mut().enumerate() {
            if unvoiced(&s.ph) { f.v = 0.0 } else if sonorant(&s.ph) || k * 5 < ns * 4 && matches!(s.ph.as_str(), "v" | "dh" | "z" | "zh" | "b" | "d" | "g" | "jh") { if f.v < 0.5 { f.v = 1.0; if let Some(a) = ref_ap { f.a = a } else { f.a = [0.15, 0.3, 0.6, 0.8, 0.9] } } }
        }
        let i0 = ((s.a - t0) / HOP).round() as i64; let i1 = ((s.b - t0) / HOP).round() as i64;
        for k in i0.max(0)..i1.min(n as i64) {
            let x = (k - i0) as f32 / (i1 - i0).max(1) as f32 * (ns - 1) as f32;
            let q = (x as usize).min(ns - 1);
            out[k as usize] = lerp(&src[q], &src[(q + 1).min(ns - 1)], x - q as f32);
        }
        // let the final sound die away
        if next == "pau" { let last = out[(i1 - 1).clamp(0, n as i64 - 1) as usize]; for k in 0..16i64 { let j = i1 + k; if j >= 0 && (j as usize) < n { let mut f = last; for v in f.s.iter_mut() { *v -= 3.0 * (k + 1) as f32 } out[j as usize] = f } } }
        if prev == "pau" { for k in 0..5i64 { let j = i0 + k; if j >= 0 && (j as usize) < n { for v in out[j as usize].s.iter_mut() { *v -= 2.5 * (5 - k) as f32 } } } }
    }
    let c = out.clone();
    for k in 1..n.saturating_sub(1) { if c[k].v == c[k - 1].v && c[k].v == c[k + 1].v { for i in 0..NB { out[k].s[i] = 0.5 * c[k].s[i] + 0.25 * (c[k - 1].s[i] + c[k + 1].s[i]) } } }
    out
}

fn pitch_track(nt: &[Nt], t0: f32, n: usize, c: &VoiceCfg, r: &mut Rng) -> Vec<f32> {
    let loose = 1.0 - c.tune;
    let mut out = vec![nt[0].p; n];
    for (i, x) in nt.iter().enumerate() {
        let next = nt.get(i + 1).map_or(f32::MAX, |y| y.t);
        let i0 = if i == 0 { 0 } else { ((x.t - t0) / HOP) as usize };
        for k in i0..n { let t = t0 + k as f32 * HOP; if t >= next { break } out[k] = x.p }
    }
    // Glides, centred slightly ahead of the beat as singers do.
    let step = out.clone();
    for i in 1..nt.len() {
        let (a, b) = (nt[i - 1], nt[i]);
        if a.p == b.p && b.t - a.end < 0.24 { continue }
        let g = (0.022 + 0.2 * c.glide * (0.25 + 0.75 * loose)).min(0.45 * (b.t - a.t).min(b.end - b.t));
        let far = b.t - a.end > 0.24;
        let from = if far { b.p - (0.5 + 1.8 * c.glide) * loose * r.f() } else { a.p };
        let m = b.t - 0.15 * g;
        for k in ((m - g - t0) / HOP).max(0.0) as usize..(((m + g - t0) / HOP) as usize + 1).min(n) { let x = ((t0 + k as f32 * HOP - m) / g + 1.0) * 0.5; let s = x.clamp(0.0, 1.0); let s = s * s * (3.0 - 2.0 * s); out[k] = from + (b.p - from) * s }
    }
    let _ = step;
    let scoop = (0.4 + 1.6 * c.glide) * loose; let k1 = ((nt[0].t + 0.09 - t0) / HOP) as usize;
    for k in 0..k1.min(n) { out[k] -= scoop * (1.0 - k as f32 / k1 as f32).powi(2) }
    for x in nt.iter().enumerate().map(|(i, x)| { let mut y = *x; if let Some(z) = nt.get(i + 1) { if z.t - y.end < 0.24 { y.end = z.t } } y }) {
        let on = x.t + 0.08 + c.vib_delay * 0.9;
        if x.end - on < 0.12 { continue }
        let rate = c.vib_rate * r.range(0.95, 1.05); let dep = 0.95 * c.vib_depth * (1.0 - 0.7 * c.tune.powi(3));
        for k in ((on - t0) / HOP) as usize..(((x.end - t0) / HOP) as usize).min(n) { let t = t0 + k as f32 * HOP - on; let env = (t / 0.3).min(1.0) * ((x.end - on - t) / 0.08).clamp(0.0, 1.0); out[k] += dep * env * (TAU * rate * t * (1.0 + 0.03 * (t * 1.3).sin())).sin() }
    }
    let (p1, p2, p3) = (r.f() * TAU, r.f() * TAU, r.f() * TAU);
    for (k, x) in out.iter_mut().enumerate() { let t = k as f32 * HOP; *x += loose * 0.07 * ((TAU * 0.7 * t + p1).sin() + 0.7 * (TAU * 1.9 * t + p2).sin() + 0.4 * (TAU * 4.1 * t + p3).sin()) }
    out
}

/// Render one line. Returns the start time and mono samples.
fn line(song: &Song, v: &[Sung], pitch: &[i32], cfg: &VoiceCfg, detune: f32, seed: u64, snap: Option<&Snap>) -> (f32, Vec<f32>) {
    fast_floats();
    let b = bank::get(cfg.singer);
    let mut r = Rng::new(seed);
    let loose = 1.0 - cfg.tune;
    let mut nt: Vec<Nt> = v.iter().zip(pitch).map(|(s, p)| { let j = 0.012 * loose * r.gauss(); Nt { t: song.onset(s.start) as f32 + j, end: song.onset(s.start + s.dur) as f32, p: *p as f32 + detune, vel: s.vel, fresh: s.syl.is_some() } }).collect();
    let segs = layout(b, v, &mut nt, cfg);
    let t0 = segs[0].a - 0.06;
    let t1 = segs.last().unwrap().b.max(nt.last().unwrap().end) + 0.12;
    let n = ((t1 - t0) / HOP) as usize + 1;
    let env = envelope(b, &segs, t0, n, &mut r);
    let mut f0 = pitch_track(&nt, t0, n, cfg, &mut r);
    if let Some(s) = snap { s.apply(&mut f0, t0, HOP, detune, |t| nt[nt.partition_point(|x| x.t <= t).saturating_sub(1)].p - detune) }
    // Tuning also irons out the tiny irregularities of a living voice.
    let loose = loose * (1.0 - 0.8 * snap.map_or(0.0, |s| s.strength()));
    // Loudness: note velocity, a gentle phrase arch, swells on long notes.
    let (pa, pb) = (nt[0].t, nt.last().unwrap().end);
    let mut gain = vec![0.0f32; n];
    let mut ni = 0;
    for (k, g) in gain.iter_mut().enumerate() {
        let t = t0 + k as f32 * HOP;
        while ni + 1 < nt.len() && nt[ni + 1].t - 0.04 <= t { ni += 1 }
        let x = ((t - pa) / (pb - pa).max(0.1)).clamp(0.0, 1.0);
        let d = nt[ni].end - nt[ni].t; let y = ((t - nt[ni].t) / d.max(0.05)).clamp(0.0, 1.0);
        *g = 7.0 * (nt[ni].vel - 0.8) + 2.0 * (x * PI).sin() - 1.0 + if d > 0.6 { 2.0 * (y * PI).sin() - 1.5 * y } else { 0.0 } + if nt[ni].fresh { 0.0 } else { -0.5 };
    }
    let g0 = gain.clone(); for k in 0..n { let a = k.saturating_sub(6); let z = (k + 7).min(n); gain[k] = g0[a..z].iter().sum::<f32>() / (z - a) as f32 }
    // Consonant emphasis.
    for s in &segs { if !is_vowel(&s.ph) { let a = ((s.a - t0) / HOP) as usize; let z = (((s.b - t0) / HOP) as usize).min(n); let e = (cfg.diction - 0.5) * if unvoiced(&s.ph) { 9.0 } else { 6.0 } + if unvoiced(&s.ph) { 1.5 } else { 1.0 }; for g in &mut gain[a.min(z)..z] { *g += e } } }

    let len = ((t1 - t0) * SR) as usize + N;
    let mut out = vec![0.0f32; len];
    let mut pl = FftPlanner::<f32>::new();
    let (fw, bw) = (pl.plan_fft_forward(N), pl.plan_fft_inverse(N));
    let half = N / 2;
    let alpha = 2f32.powf(cfg.formant / 12.0);
    let mel = |f: f32| 2595.0 * (1.0 + f / 700.0).log10(); let top = mel(8000.0);
    // Static timbre curve and band lookup per bin.
    struct Bin { q: usize, x: f32, over: f32, eq: f32, aq: usize, ax: f32, br: f32, hz: f32 }
    let bins: Vec<Bin> = (0..=half).map(|k| {
        let hz = k as f32 * SR / N as f32; let f = hz / alpha;
        let m = (mel(f.min(7300.0)) / top * (NB - 1) as f32).min(NB as f32 - 1.001);
        let oct = (hz.max(100.0) / 1000.0).log2();
        let bell = |c: f32, w: f32| (-((hz.max(20.0) / c).log2() / w).powi(2)).exp();
        let eq = (cfg.bright - 0.45) * 5.0 * oct.clamp(-2.0, 3.5) + (cfg.power - 0.5) * (3.6 * oct.clamp(-1.5, 2.0) + 9.0 * bell(2900.0 * alpha.sqrt(), 0.45)) + 2.5 * bell(3000.0, 0.5);
        let ac = [500.0, 1500.0, 3000.0, 5000.0, 7000.0]; let mut aq = 0; while aq < 3 && f > ac[aq + 1] { aq += 1 }
        Bin { q: m as usize, x: m.fract(), over: (f / 7300.0).max(1.0).log2(), eq, aq, ax: ((f - ac[aq]) / (ac[aq + 1] - ac[aq])).clamp(0.0, 1.0), br: ((hz - 300.0) / 4500.0).clamp(0.0, 1.0).powf(0.7), hz }
    }).collect();
    let z = C::new(0.0, 0.0);
    let (mut cep, mut nz, mut sp) = (vec![z; N], vec![z; N], vec![z; N]);
    let mut sc = vec![z; fw.get_inplace_scratch_len().max(bw.get_inplace_scratch_len())];
    let mut pos = 0.0f64; let mut np = 0usize;
    while (pos as usize) < len - N {
        let fi = pos as f32 / SR / HOP; let k = (fi as usize).min(n - 1); let k2 = (k + 1).min(n - 1);
        let f = lerp(&env[k], &env[k2], fi.fract());
        let voiced = f.v > 0.5;
        let hz = midi_hz(f0[k] + (f0[k2] - f0[k]) * fi.fract()) * (1.0 + (0.004 * loose + 0.03 * cfg.growl) * r.gauss());
        let per = if voiced { SR / hz.clamp(50.0, 1200.0) } else { SR * 0.004 };
        let lvl = gain[k] - b.mean;
        if f.s.iter().cloned().fold(f32::MIN, f32::max) + lvl > -75.0 {
            // Minimum-phase response of the envelope.
            for (i, bn) in bins.iter().enumerate() {
                let slope = if voiced { 16.0 } else { 7.0 };
                let mut d = f.s[bn.q] + (f.s[bn.q + 1] - f.s[bn.q]) * bn.x - slope * bn.over + lvl + bn.eq;
                if voiced && bn.hz < 1.4 * hz { d += (0.5 - cfg.power) * 7.0 }
                let l = d.max(-140.0) * 0.115_129_25;
                cep[i] = C::new(l, 0.0); if i > 0 && i < half { cep[N - i] = C::new(l, 0.0) }
            }
            bw.process_with_scratch(&mut cep, &mut sc);
            let s = 1.0 / N as f32;
            cep[0] = C::new(cep[0].re * s, 0.0); cep[half] = C::new(cep[half].re * s, 0.0);
            for i in 1..half { cep[i] = C::new(cep[i].re * 2.0 * s, 0.0); cep[half + i] = z }
            fw.process_with_scratch(&mut cep, &mut sc);
            let m = (per as usize).clamp(8, N);
            for (i, x) in nz.iter_mut().enumerate() { *x = if i < m { C::new(r.gauss(), 0.0) } else { z } }
            fw.process_with_scratch(&mut nz, &mut sc);
            let frac = pos.fract() as f32;
            let rough = if cfg.growl > 0.0 && voiced { if np % 2 == 0 { 1.0 + 0.35 * cfg.growl } else { 1.0 - 0.6 * cfg.growl } } else { 1.0 };
            for i in 0..=half {
                let bn = &bins[i];
                let mag = cep[i].re.exp();
                let h = C::from_polar(mag, cep[i].im);
                let ap = if voiced { let a = f.a[bn.aq] + (f.a[bn.aq + 1] - f.a[bn.aq]) * bn.ax; let a = a * (0.75 + 0.3 * cfg.breath) + (1.0 - a) * cfg.breath * 0.75 * bn.br + 0.18 * cfg.growl * bn.br; (a + (bn.over * 0.5).min(0.5)).clamp(0.0, 1.0) } else { 1.0 };
                let pulse = if voiced { C::from_polar((1.0 - ap * ap).sqrt() * per.sqrt() * rough, -TAU * i as f32 * frac / N as f32) } else { z };
                let y = h * (pulse + nz[i] * ap * if voiced { 0.8 } else { 0.7 });
                sp[i] = y; if i > 0 && i < half { sp[N - i] = y.conj() }
            }
            sp[0].im = 0.0; sp[half].im = 0.0;
            bw.process_with_scratch(&mut sp, &mut sc);
            let o = pos as usize;
            for i in 0..N { let w = if i > N * 3 / 4 { 1.0 - (i - N * 3 / 4) as f32 / (N / 4) as f32 } else { 1.0 }; out[o + i] += sp[i].re * s * w }
        }
        pos += per as f64; np += 1;
    }
    (t0, out)
}

fn harmony(song: &Song, v: &[Sung], kind: usize, layer: usize) -> Vec<i32> {
    v.iter().map(|s| {
        if kind >= 3 { return s.pitch + if kind == 3 { -12 } else { 12 } }
        let c = song.chord_at(s.start); let sc = chord_scale(song.mode, &c.chord);
        let ton = c.key + 24;
        let k = (0..60).min_by_key(|k| (ton + idx_to_pitch(&sc, *k) - s.pitch).abs()).unwrap();
        let step = match (kind, layer) { (1, _) => -2, (2, 1) => 4, _ => 2 };
        let mut p = ton + idx_to_pitch(&sc, k + step);
        // Long notes settle on chord tones.
        if s.dur >= 0.9 && !c.chord.contains(p - c.key) { for d in [1, -1, 2, -2] { let q = ton + idx_to_pitch(&sc, k + step + d); if c.chord.contains(q - c.key) && (q - s.pitch).abs() > 2 { p = q; break } } }
        p
    }).collect()
}

/// Lines already sung, so that an edit only re-sings what it touches.
pub type Cache = std::collections::HashMap<u64, std::sync::Arc<(f32, Vec<f32>)>>;

pub fn sing(song: &Song, sc: &Score, cfg: &VoiceCfg, len: usize) -> Buf { sing_cached(song, sc, cfg, len, &mut Cache::new()) }

pub fn sing_cached(song: &Song, sc: &Score, cfg: &VoiceCfg, len: usize, cache: &mut Cache) -> Buf { perform(song, sc, cfg, &Effects::default(), len, cache) }

/// Sing the whole score into a stereo buffer of `len` samples, auto-tuned if asked, without the other effects.
pub fn perform(song: &Song, sc: &Score, cfg: &VoiceCfg, e: &Effects, len: usize, cache: &mut Cache) -> Buf {
    let mut out = Buf::new(len);
    if sc.lines.is_empty() { return out }
    bank::get(cfg.singer);
    // Move the tune by octaves into the singer's comfortable range.
    let (mut sum, mut w) = (0.0, 0.0);
    for l in &sc.lines { for s in l { sum += s.pitch as f64 * s.dur; w += s.dur } }
    let mean = (sum / w) as i32; let centre = CENTRE[cfg.singer.min(3)];
    let shift = ((centre - mean) as f32 / 12.0).round() as i32 * 12 + 12 * cfg.octave;
    let hooks = song.sections.iter().any(|s| s.kind.is_hook());
    struct Job<'a> { v: &'a [Sung], p: Vec<i32>, det: f32, g: f32, pan: f32, delay: f32, seed: u64 }
    let mut jobs = vec![];
    for (i, l) in sc.lines.iter().enumerate() {
        let seed = song.master ^ (i as u64 + 1) * 7919;
        let hook = !hooks || song.sections[song.section_at(l[l.len() - 1].start + 0.01)].kind.is_hook();
        let base: Vec<i32> = l.iter().map(|s| s.pitch + shift).collect();
        jobs.push(Job { v: l, p: base.clone(), det: 0.0, g: 1.0, pan: 0.0, delay: 0.0, seed });
        if cfg.double > 0.02 { for (k, s) in [(1u64, -1.0f32), (2, 1.0)] { jobs.push(Job { v: l, p: base.clone(), det: 0.07 * s, g: 0.55 * cfg.double, pan: 0.75 * s, delay: 0.011 + 0.008 * k as f32, seed: seed + k * 101 }) } }
        if cfg.harmony > 0.02 && hook { for k in 0..if cfg.harmony_kind == 2 { 2 } else { 1 } { let p: Vec<i32> = harmony(song, l, cfg.harmony_kind, k).iter().map(|x| x + shift).collect(); let s = if k == 0 { -1.0 } else { 1.0 }; jobs.push(Job { v: l, p, det: 0.04 * s, g: 0.75 * cfg.harmony, pan: 0.5 * s, delay: 0.008, seed: seed + 977 + k as u64 }) } }
    }
    // The layer settings only change which lines are sung and how loudly, not how a line sounds.
    let lone = VoiceCfg { double: 0.0, harmony: 0.0, harmony_kind: 0, octave: 0, ..cfg.clone() };
    let bufs: Vec<(u64, std::sync::Arc<(f32, Vec<f32>)>)> = jobs.par_iter().map(|j| {
        let (a, z) = (j.v[0].start, j.v[j.v.len() - 1].start);
        let snap = e.tuning().filter(|x| line_in(song, x.1, z)).map(|x| Snap::new(song, x.0, a, z + j.v[j.v.len() - 1].dur));
        let key = crate::rng::hash_str(&format!("{:?}{:?}{}{}{lone:?}{}{}{}{snap:?}", j.v, j.p, j.det, j.seed, song.onset(j.v[0].start), j.v.iter().map(|s| song.onset(s.start + s.dur)).sum::<f64>(), song.swing_8ths));
        (key, cache.get(&key).cloned().unwrap_or_else(|| std::sync::Arc::new(line(song, j.v, &j.p, cfg, j.det, j.seed, snap.as_ref()))))
    }).collect();
    *cache = bufs.iter().cloned().collect();
    for (j, (_, tb)) in jobs.iter().zip(&bufs) {
        let (t, b) = &**tb;
        let at = ((t + j.delay) * SR) as i64;
        let (gl, gr) = (j.g * (1.0 - j.pan).min(1.0), j.g * (1.0 + j.pan).min(1.0));
        for (k, x) in b.iter().enumerate() { let i = at + k as i64; if i >= 0 && (i as usize) < len { out.l[i as usize] += x * gl; out.r[i as usize] += x * gr } }
    }
    let p = out.peak().max(1e-6); fx::each(&mut out, |l, r| (l / p * 0.8, r / p * 0.8));
    // Vocal chain.
    fx::highpass(&mut out, if cfg.singer < 2 { 120.0 } else { 80.0 });
    let l = fx::loudness(&out); let g = db(-18.0 - l); fx::each(&mut out, |a, b| (a * g, b * g));
    fx::compress(&mut out, -20.0, 3.0, 5.0, 90.0, 2.0);
    fx::saturate(&mut out, 0.04 + 0.12 * cfg.growl + 0.05 * cfg.power);
    out
}
