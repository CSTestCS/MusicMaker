//! Melody: motifs from a per-song rhythm vocabulary, developed by classical transformations,
//! fitted to the harmony and ranked by a critic.

use super::*;
use std::collections::HashMap;

type Cell = &'static [i8]; // durations in sixteenths; negative = rest
const CELLS4: &[(Cell, f32, f32)] = &[ // cell, density, syncopation
    (&[4], 0.1, 0.0), (&[2, 2], 0.45, 0.1), (&[3, 1], 0.5, 0.3), (&[1, 3], 0.5, 0.7), (&[2, 1, 1], 0.75, 0.2), (&[1, 1, 2], 0.75, 0.35),
    (&[1, 1, 1, 1], 1.0, 0.2), (&[1, 2, 1], 0.75, 0.9), (&[-2, 2], 0.2, 0.7), (&[-1, 3], 0.2, 0.9), (&[-2, 1, 1], 0.5, 0.6), (&[-1, 1, 2], 0.5, 0.7), (&[-4], 0.0, 0.1),
];
const CELLS8: &[(Cell, f32, f32)] = &[
    (&[8], 0.0, 0.0), (&[3, 3, 2], 0.35, 0.8), (&[6, 2], 0.15, 0.2), (&[2, 6], 0.15, 0.4), (&[2, 4, 2], 0.35, 0.6), (&[3, 5], 0.15, 0.8), (&[2, 2, 4], 0.35, 0.1),
    (&[4, 2, 2], 0.35, 0.1), (&[1, 2, 2, 3], 0.6, 1.0), (&[-2, 2, 2, 2], 0.45, 0.5), (&[3, 2, 3], 0.4, 0.9), (&[-2, 3, 3], 0.25, 0.9), (&[2, 1, 2, 1, 2], 0.8, 0.9), (&[5, 1, 2], 0.4, 0.4), (&[-4, 2, 2], 0.2, 0.2),
];
const CELLS6: &[(Cell, f32, f32)] = &[
    (&[6], 0.0, 0.0), (&[4, 2], 0.3, 0.1), (&[2, 4], 0.3, 0.5), (&[2, 2, 2], 0.55, 0.0), (&[3, 1, 2], 0.6, 0.2), (&[2, 1, 1, 2], 0.8, 0.2), (&[-2, 2, 2], 0.35, 0.4), (&[-2, 4], 0.1, 0.6), (&[3, 3], 0.3, 0.9), (&[1, 1, 2, 2], 0.85, 0.2),
];

#[derive(Clone)]
struct Vocab { c4: Vec<Cell>, c8: Vec<Cell>, c6: Vec<Cell> }

fn vocab(r: &mut Rng, dens: f32, syn: f32) -> Vocab {
    let mut pick = |src: &[(Cell, f32, f32)], n: usize, lone: f32| {
        let mut w: Vec<f32> = src.iter().map(|(_, d, s)| (-((d - dens) / 0.33).powi(2)).exp() * (-((s - syn) / 0.45).powi(2)).exp() + 0.015).collect();
        let mut out = vec![];
        for _ in 0..n { let i = r.weighted_idx(&w); out.push(src[i].0); w[i] *= lone }
        out
    };
    Vocab { c4: pick(CELLS4, 3, 0.05), c8: pick(CELLS8, 3, 0.05), c6: pick(CELLS6, 4, 0.05) }
}

/// Onsets as (step, duration) over `bars` bars.
fn rhythm(r: &mut Rng, c: &Ctx, v: &Vocab, bars: usize, syn: f32, breath: usize) -> Vec<(usize, usize)> {
    let spb = c.meter.steps();
    let total = spb * bars;
    let mut out: Vec<(usize, usize)> = vec![];
    let groups: Vec<usize> = (0..bars).flat_map(|_| c.meter.groups().iter().cloned()).collect();
    let (mut p, mut gi) = (0, 0);
    while gi < groups.len() {
        let g = groups[gi];
        let double = g == 4 && gi + 1 < groups.len() && groups[gi + 1] == 4 && r.chance(0.55);
        let pool = if g == 6 { &v.c6 } else if double { &v.c8 } else { &v.c4 };
        let sc: Vec<f32> = pool.iter().map(|cell| {
            let (mut q, mut s, mut n) = (p, 0.0, 0.0);
            for d in cell.iter() { if *d > 0 { s += c.accent[q % c.accent.len()]; n += 1.0 } q += d.unsigned_abs() as usize }
            if n > 0.0 { s / n } else { 0.15 }
        }).collect();
        let cell = pool[r.softmax(&sc, 0.35)];
        for d in cell.iter() {
            let l = d.unsigned_abs() as usize;
            if *d > 0 { out.push((p, l)) }
            p += l;
        }
        gi += if double { 2 } else { 1 };
    }
    // Anticipation: pull some strong onsets an eighth early across the beat.
    let wts = c.meter.weights();
    for i in 1..out.len() {
        let (s, l) = out[i];
        if wts[s % spb] > 0.6 && s >= 2 && out[i - 1].0 + 2 <= s.saturating_sub(1) && r.chance(syn * 0.4) {
            out[i] = (s - 2, l + 2);
            if out[i - 1].0 + out[i - 1].1 > s - 2 { out[i - 1].1 = s - 2 - out[i - 1].0 }
        }
    }
    let end = total - breath;
    out.retain(|(s, l)| *s < end && *l > 0);
    if let Some(l) = out.last_mut() { l.1 = (end - l.0).min(l.1.max(4)) }
    if out.is_empty() { out.push((0, 8)) }
    out
}

#[derive(Clone, Debug)]
struct Motif { on: Vec<(usize, usize)>, steps: Vec<i32>, shape: &'static str }

const SHAPES: [&str; 6] = ["arch", "falling", "rising", "wave", "valley", "plateau"];
fn shape_val(k: usize, x: f32) -> f32 {
    match k {
        0 => (x * std::f32::consts::PI).sin() * 1.1 - 0.2,
        1 => 0.7 - 1.3 * x,
        2 => -0.5 + 1.3 * x,
        3 => (x * std::f32::consts::TAU).sin() * 0.7,
        4 => 0.6 - (x * std::f32::consts::PI).sin() * 1.1,
        _ => if x < 0.25 { x * 3.0 - 0.4 } else if x > 0.8 { 0.35 - (x - 0.8) * 3.0 } else { 0.35 },
    }
}

fn contour(r: &mut Rng, c: &Ctx, n: usize, shape: usize, amp: f32) -> Vec<i32> {
    let lp = 0.25 + 0.9 * c.dna.leap;
    let mut cur = (shape_val(shape, 0.0) * amp).round() as i32;
    let mut out = vec![cur];
    let mut last = 0i32;
    for i in 1..n {
        let x = i as f32 / (n.max(2) - 1) as f32;
        let want = shape_val(shape, x) * amp;
        let mut w = vec![];
        for d in -5..=5i32 {
            let base = match d.abs() { 0 => 0.55 + 0.4 * c.dna.repetition, 1 => 3.0, 2 => 1.5 * lp, 3 => 0.75 * lp, 4 => 0.5 * lp, _ => 0.22 * lp };
            let dist = (cur + d) as f32 - want;
            let mut p = base * (-(dist * dist) / 9.0).exp();
            // Gap-fill: after a leap, step back the other way.
            if last.abs() >= 3 { p *= if d.signum() == -last.signum() && d.abs() <= 2 { 3.0 } else if d.signum() == last.signum() { 0.15 } else { 0.7 } }
            w.push(p);
        }
        last = r.weighted_idx(&w) as i32 - 5;
        cur += last;
        out.push(cur);
    }
    out
}

/// A relative of a tune that has been heard: it keeps the rhythm, the opening or the outline, and changes the rest.
fn sibling(g: &Motif, own: Motif, t: usize, c: &Ctx, r: &mut Rng) -> Motif {
    let outline = |n: usize| (0..n).map(|i| g.steps[i * g.steps.len() / n]).collect::<Vec<i32>>();
    match t % 4 {
        // same rhythm, new line
        0 | 1 => { let k = SHAPES.iter().position(|x| *x == own.shape).unwrap(); Motif { on: g.on.clone(), steps: contour(r, c, g.on.len(), k, 1.5 + 3.5 * c.dna.leap.max(0.15)), shape: own.shape } }
        // same opening, new ending
        2 => {
            let cut = g.on[g.on.len() / 2].0;
            let (mut on, mut steps) = (vec![], vec![]);
            for (o, s) in g.on.iter().zip(&g.steps).filter(|x| x.0.0 < cut) { on.push(*o); steps.push(*s) }
            if let Some(l) = on.last_mut() { l.1 = l.1.min(cut - l.0) }
            let from = steps.last().copied().unwrap_or(0); let first = own.on.iter().position(|o| o.0 >= cut);
            if let Some(f) = first { for (o, s) in own.on[f..].iter().zip(&own.steps[f..]) { on.push(*o); steps.push(from + s - own.steps[f] + r.int(-1, 1)) } }
            if on.is_empty() { own } else { Motif { on, steps, shape: g.shape } }
        }
        // same outline, new rhythm
        _ => { let steps = outline(own.on.len()); Motif { on: own.on, steps, shape: g.shape } }
    }
}

fn transform(m: &Motif, how: &str, r: &mut Rng) -> Motif {
    let mut m = m.clone();
    match how {
        "inversion" => { let a = m.steps[0]; for s in &mut m.steps { *s = 2 * a - *s } }
        "sequence up" => for s in &mut m.steps { *s += 1 },
        "sequence down" => for s in &mut m.steps { *s -= 1 },
        "retrograde" => m.steps.reverse(),
        "fragment" => { let k = (m.on.len() / 2).max(2).min(m.on.len()); let a = m.on[..k].to_vec(); let st = m.steps[..k].to_vec();
            let off = 8usize.max((a.last().unwrap().0 + a.last().unwrap().1).div_ceil(4) * 4); let end = m.on.last().map(|x| x.0 + x.1).unwrap_or(16);
            let (mut on, mut ss) = (a.clone(), st.clone());
            for (o, s) in a.iter().zip(&st) { if o.0 + off < end { on.push((o.0 + off, o.1.min(end - o.0 - off))); ss.push(s + 1) } }
            m.on = on; m.steps = ss; }
        // Same tune at half speed: the first half stretched over the whole unit.
        "augmented" => {
            let end = m.on.last().map_or(16, |x| x.0 + x.1);
            let k = m.on.iter().take_while(|x| x.0 * 2 < end).count();
            // A tune that only starts in the second half has no room to stretch.
            if k > 0 {
                m.on.truncate(k); m.steps.truncate(k);
                for o in &mut m.on { *o = (o.0 * 2, (o.1 * 2).min(end - o.0 * 2)) }
            }
        }
        // Same tune at double speed, said twice, the second time a step higher.
        "diminished" => {
            let end = m.on.last().map_or(16, |x| x.0 + x.1).div_ceil(4) * 4; let half = end / 2;
            if half % 2 == 0 && m.on.iter().all(|x| x.0 % 2 == 0 && x.1 >= 2) {
                let a: Vec<_> = m.on.iter().map(|o| (o.0 / 2, (o.1 / 2).max(1))).collect();
                m.on = a.iter().cloned().chain(a.iter().map(|o| (o.0 + half, o.1))).collect();
                m.steps = m.steps.iter().cloned().chain(m.steps.iter().map(|x| x + 1)).collect();
            }
        }
        "new ending" => { let n = m.steps.len(); for i in n - n / 3..n { m.steps[i] += r.int(-2, 2) } }
        _ => {}
    }
    m
}

/// Lean a phrase upwards (positive) or downwards without touching its rhythm.
fn tilt(m: &mut Motif, by: f32) {
    let n = m.steps.len().max(2) as f32 - 1.0;
    for (i, s) in m.steps.iter_mut().enumerate() { *s += (by * (i as f32 / n * 2.0 - 1.0)).round() as i32 }
}

/// One distinctive leap, answered by a step back: the detail listeners remember.
fn signature_leap(m: &mut Motif, r: &mut Rng) -> i32 {
    let n = m.steps.len();
    if n < 4 { return 0 }
    let i = r.int(1, (n as i32 - 3).max(1)) as usize;
    let want = *r.pick(&[4, 4, 5, 3, 7]);
    let d = want - (m.steps[i] - m.steps[i - 1]);
    for s in &mut m.steps[i..] { *s += d }
    // Fill the gap and come back down over the following notes.
    let back = m.steps[i] - 1;
    let e = back - m.steps[i + 1];
    for (k, s) in m.steps[i + 1..].iter_mut().enumerate() { *s += e - (want * k as i32 / (n - i) as i32) }
    want
}

struct Fit<'a> { c: &'a Ctx<'a>, chords: &'a [ChordEv], centre: i32, span: i32 }

impl Fit<'_> {
    fn chord_at(&self, b: f64) -> &ChordEv {
        let i = self.chords.partition_point(|c| c.start <= b + 1e-6);
        &self.chords[i.saturating_sub(1)]
    }
    fn tonic(&self, key: i32) -> i32 {
        // tonic pitch closest below the melodic centre
        let mut t = key + 48;
        while t + 12 <= self.centre + 3 { t += 12 }
        t
    }
    /// Place a motif on the harmony. `end`: 0 free, 1 closed on the tonic if possible, 2 open away from it.
    fn realise(&self, m: &Motif, start: f64, lift: i32, end: i32, blue: f32, r: &mut Rng) -> Vec<Note> {
        let w = self.c.meter.weights();
        let spb = self.c.meter.steps();
        let mut out: Vec<Note> = vec![];
        let n = m.on.len();
        let minor = self.c.mode.is_minor();
        for i in 0..n {
            let (s, l) = m.on[i];
            let b = start + s as f64 / 4.0;
            let ch = self.chord_at(b);
            let ton = self.tonic(ch.key);
            let sc = chord_scale(self.c.mode, &ch.chord);
            // centre expressed as a scale index
            let ci = (-14..21).min_by_key(|k| (ton + idx_to_pitch(&sc, *k) - self.centre).abs()).unwrap();
            let mut k = ci + lift + m.steps[i];
            let wt = w[s % spb];
            let strong = wt >= 0.6 || l >= 6 || i == n - 1;
            let is_ct = |k: i32| ch.chord.contains(sc[k.rem_euclid(7) as usize]);
            let dir = if i > 0 { (m.steps[i] - m.steps[i - 1]).signum() } else { 1 };
            if strong && !is_ct(k) {
                let d = if dir == 0 { 1 } else { dir };
                k = if is_ct(k + d) { k + d } else if is_ct(k - d) { k - d } else { k + 2 * d };
            } else if !strong && self.c.g.penta > 0.0 && !is_ct(k) {
                // pentatonic leaning avoids the half-step degrees
                let deg = k.rem_euclid(7);
                let avoid = if minor { deg == 1 || deg == 5 } else { deg == 3 || deg == 6 };
                if avoid && r.chance(self.c.g.penta) { k += if dir == 0 { 1 } else { dir } }
            }
            if i == n - 1 && end == 1 {
                let t = (k as f32 / 7.0).round() as i32 * 7;
                if ch.chord.contains(0) { k = t } else if ch.chord.contains(sc[2]) { k = t + 2 }
            }
            if i == n - 1 && end == 2 && k.rem_euclid(7) == 0 {
                // A question ends on another member of the chord.
                if let Some(d) = [-1, 1, -2, 2, -3, 4].into_iter().find(|d| (k + d).rem_euclid(7) != 0 && is_ct(k + d)) { k += d }
            }
            let mut p = ton + idx_to_pitch(&sc, k);
            while p > self.centre + self.span { p -= 12 }
            while p < self.centre - self.span { p += 12 }
            if let Some(q) = out.last() {
                // keep leaps singable
                if (p - q.pitch).abs() > 9 { let alt = p - 12 * (p - q.pitch).signum(); if (alt - self.centre).abs() <= self.span + 2 { p = alt } }
            }
            let mut nt = Note::new(b, l as f64 / 4.0, p, 0.62 + 0.3 * wt);
            if blue > 0.0 && r.chance(blue * 0.5) {
                let rel = (p - ch.key).rem_euclid(12);
                if rel == 4 || rel == 7 && l >= 3 { nt.slide = p - 1 } else if l >= 4 { nt.slide = p - 2 }
            }
            out.push(nt);
        }
        out
    }
    fn critic(&self, ns: &[Note]) -> f32 {
        if ns.len() < 2 { return -1.0 }
        let w = self.c.meter.weights();
        let mut s = 0.0;
        let (mut lo, mut hi) = (127, 0);
        let mut dur = 0.0f64;
        for n in ns {
            let st = ((n.start * 4.0).round() as usize) % self.c.meter.steps();
            let ch = self.chord_at(n.start);
            let ct = ch.chord.contains(n.pitch - ch.key);
            let wt = w[st] * (n.dur as f32).clamp(0.25, 2.0);
            s += if ct { 0.8 * wt } else { -1.0 * wt * wt };
            if !ct && n.dur > 0.6 {
                // a held note a semitone above a chord tone grates
                if ch.chord.contains(n.pitch - ch.key - 1) { s -= 1.5 * n.dur as f32 }
            }
            lo = lo.min(n.pitch); hi = hi.max(n.pitch); dur += n.dur;
        }
        s /= dur.max(1.0) as f32;
        let iv: Vec<i32> = ns.windows(2).map(|p| p[1].pitch - p[0].pitch).collect();
        for p in iv.windows(2) {
            if p[0].abs() > 5 && (p[1].signum() == p[0].signum() || p[1].abs() > 4) { s -= 0.35 }
            if p[0] == 0 && p[1] == 0 { s -= 0.12 }
        }
        for i in &iv { if matches!(i.abs(), 6 | 10 | 11) { s -= 0.3 } if i.abs() > 9 { s -= 0.3 } }
        let r = hi - lo;
        if r < 4 { s -= 0.5 } else if r > 14 { s -= 0.4 }
        if ns.iter().filter(|n| n.pitch == hi).count() == 1 { s += 0.25 } // single climax
        s
    }
}

const PLANS: &[(&str, [usize; 4], [&str; 4])] = &[
    ("sentence a a′ b cadence", [0, 0, 1, 1], ["", "sequence up", "fragment", "new ending"]),
    ("period a b a c", [0, 1, 0, 1], ["", "", "", "inversion"]),
    ("a a b a", [0, 0, 1, 0], ["", "", "", "new ending"]),
    ("a a′ a″ c", [0, 0, 0, 1], ["", "sequence down", "sequence up", ""]),
    ("call and response a b a′ b", [0, 1, 0, 1], ["", "", "sequence up", ""]),
    ("a b b′ a", [0, 1, 1, 0], ["", "", "sequence down", ""]),
    ("a ā b a (with inversion)", [0, 0, 1, 0], ["", "inversion", "", ""]),
    ("chain a b c a", [0, 1, 1, 0], ["", "", "retrograde", ""]),
    ("bar form a a b b′", [0, 0, 1, 1], ["", "", "", "sequence down"]),
    ("statement, echo, chase, release", [0, 0, 0, 1], ["", "sequence down", "diminished", ""]),
    ("a b a, broadened", [0, 1, 0, 0], ["", "", "", "augmented"]),
    ("a b c b, shared refrain", [0, 1, 0, 1], ["", "", "retrograde", ""]),
];

pub fn unit_bars(c: &Ctx) -> usize {
    let two = c.meter.beats() * 2.0 * 60.0 / c.bpm as f64;
    if two < 3.0 { 4 } else if two > 6.4 { 1 } else { 2 }
}

struct Mel { motifs: Vec<Motif>, plan: usize, lift: [i32; 4], tilt: f32, pickup: usize }

pub fn build(r: &mut Rng, c: &Ctx, song: &mut Song) {
    let g = c.g;
    let dens = g.density.0 + (g.density.1 - g.density.0) * c.dna.density;
    let syn = g.sync.0 + (g.sync.1 - g.sync.0) * c.dna.syncopation;
    let ub = unit_bars(c);
    let centre = 66 + (c.dna.register * 8.0) as i32 - 3;
    let chords = song.chords.clone();
    let voc_v = vocab(r, dens, syn);
    let hook_dens = (dens * r.range(0.55, 1.1)).min(1.0);
    // Verse and hook speak the same rhythmic language in most songs.
    let voc_h = { let v = vocab(r, hook_dens, syn); if r.chance(0.8) { voc_v.clone() } else { v } };
    let solo_v = vocab(r, (dens + 0.35).min(1.0), syn);
    let mut cache: HashMap<(usize, bool), Mel> = HashMap::new();
    let mut seeds_used = vec![];
    let sections = song.sections.clone();
    let mut phrases: Vec<Phrase> = vec![];
    let mut first_verse: Option<Motif> = None;
    let mut germ: Option<(Vec<Motif>, usize)> = None;
    let mut first_hook: Option<Motif> = None;
    let last_hook = sections.iter().rposition(|s| s.kind.is_hook());
    let mut told: Vec<String> = vec![];
    for (si, s) in sections.iter().enumerate() {
        let melodic = s.layers[0] > 0.0 || s.kind.singable();
        if !melodic { continue }
        let hook = s.kind.is_hook();
        let solo = s.kind == Kind::Solo;
        let units = (s.bars / ub).max(1);
        let start = s.start_bar as f64 * c.meter.beats();
        let ulen = ub as f64 * c.meter.beats();
        let ctr = centre + if hook { 3 } else if s.kind == Kind::Verse { -2 } else { 0 };
        let fit = Fit { c, chords: &chords, centre: ctr, span: if solo { 12 } else { 9 } };
        let key = (s.material + if solo { 20 } else { 0 }, hook);
        let blue = g.blue * (0.6 + 0.8 * c.dna.ornament);
        if !cache.contains_key(&key) {
            let v = if solo { &solo_v } else if hook { &voc_h } else { &voc_v };
            // Audition motifs against the real harmony and keep a well-scoring pair.
            // Every tune after the first is grown from it.
            let kin = !solo && r.chance(0.9);
            let mut motifs = vec![];
            for mi in 0..2 {
                let mut cand: Vec<(f32, Motif)> = vec![];
                for t in 0..28 {
                    let breath = if solo { r.int(0, 3) as usize } else { (2.0 + 5.0 * c.dna.space + 1.5 * r.f()) as usize };
                    let on = if ub >= 2 && r.chance(0.35 + 0.5 * c.dna.repetition) {
                        // rhythmic repetition: bar one answers itself
                        let half = c.meter.steps() * ub / 2;
                        let a = rhythm(r, c, v, ub / 2, syn, 0);
                        let mut b: Vec<_> = a.iter().map(|x| (x.0 + half, x.1)).filter(|x| x.0 < half * 2 - breath).collect();
                        if let Some(l) = b.last_mut() { l.1 = l.1.min(half * 2 - breath - l.0).max(1) }
                        let mut a = a; a.append(&mut b); a
                    } else { rhythm(r, c, v, ub, syn, breath) };
                    let shape = r.below(6);
                    let amp = 1.5 + 3.5 * c.dna.leap.max(0.15) + if solo { 1.5 } else { 0.0 };
                    let steps = contour(r, c, on.len(), shape, amp);
                    let mut m = Motif { on, steps, shape: SHAPES[shape] };
                    if let Some((g0, _)) = germ.as_ref().filter(|_| kin) { m = sibling(&g0[mi], m, t, c, r) }
                    let ns = fit.realise(&m, start + (mi * ub) as f64 * c.meter.beats() * if units > 1 { 1.0 } else { 0.0 }, 0, 0, 0.0, r);
                    let nn = ns.len() as f32 / (ulen as f32);
                    let mut sc = fit.critic(&ns) - (nn - (0.5 + 1.6 * if solo { 1.0 } else { dens })).abs() * 0.5;
                    if hook && m.on.len() > 14 { sc -= 0.4 }
                    cand.push((sc, m));
                }
                let sc: Vec<f32> = cand.iter().map(|x| x.0).collect();
                let k = r.softmax(&sc, 0.12);
                motifs.push(cand.swap_remove(k).1);
            }
            // Contrasting sections grow from what has already been heard.
            let mut grown = "";
            if matches!(s.material, 3 | 5 | 7 | 8) && !solo && r.chance(0.85) {
                let src = if s.material == 8 { first_hook.as_ref() } else if r.chance(0.5) { first_hook.as_ref().or(first_verse.as_ref()) } else { first_verse.as_ref() };
                if let Some(m) = src {
                    grown = *r.pick(match s.material { 5 => &["diminished", "fragment", "inversion", "sequence up"][..], 7 | 8 => &["augmented", "augmented", "inversion"][..], _ => &["inversion", "retrograde", "augmented", "fragment"][..] });
                    motifs[0] = transform(m, grown, r);
                }
            }
            let mut leap = 0;
            if hook && !solo && r.chance(0.65) { leap = signature_leap(&mut motifs[0], r) }
            if hook && first_hook.is_none() { first_hook = Some(motifs[0].clone()) }
            if first_verse.is_none() { first_verse = Some(motifs[0].clone()) }
            let plan = if let Some((_, p)) = germ.as_ref().filter(|_| kin && r.chance(0.4)) { *p } else { loop { let p = r.below(PLANS.len()); if !seeds_used.contains(&p) || seeds_used.len() >= PLANS.len() { break p } } };
            seeds_used.push(plan);
            let lift = *r.pick(&[[0, 1, 2, 0], [0, 0, 2, 1], [0, 2, 1, 0], [1, 0, 2, 0], [0, -1, 1, 0], [0, 1, 3, 1]]);
            let nm = if s.material == 8 { "Finale" } else if solo { "Solo" } else if hook { "Hook" } else { s.kind.name() };
            // Paired phrases: the first climbs, the second comes home. Common in tunes that stick.
            let tl = if solo { 0.0 } else if hook { if r.chance(0.8) { r.range(1.2, 2.6) } else { 0.0 } } else if r.chance(0.4) { r.range(0.6, 1.8) } else { 0.0 };
            let pickup = if solo || c.f.form == FormKind::Drift { 0 } else if r.chance(0.42) { *r.pick(&[1usize, 2, 2, 3]) } else { 0 };
            told.push(format!("{nm}: {} · {} motif of {} notes{}{}{}{}", PLANS[plan].0, motifs[0].shape, motifs[0].on.len(),
                if grown.is_empty() { String::new() } else { format!(", {} from an earlier tune", if grown == "inversion" { "inverted" } else if grown == "retrograde" { "reversed" } else if grown == "fragment" { "a fragment" } else if grown == "sequence up" { "sequenced" } else { grown }) },
                if leap > 0 { format!(", signature leap of a {}", ["", "", "", "fourth", "fifth", "sixth", "", "octave"][leap as usize]) } else { String::new() },
                if tl > 0.0 { ", phrases rise then fall" } else { "" }, if pickup > 0 { format!(", {pickup}-note pickup") } else { String::new() }));
            if germ.is_none() && !solo { germ = Some((motifs.clone(), plan)) }
            cache.insert(key, Mel { motifs, plan, lift, tilt: tl, pickup });
        }
        let mel = &cache[&key];
        let plan = &PLANS[mel.plan];
        for u in 0..units {
            let k = u % 4;
            let lap = u / 4;
            let mut m = transform(&mel.motifs[plan.1[k]], plan.2[k], r);
            if solo { m = transform(&m, *r.pick(&["", "inversion", "sequence up", "retrograde", "new ending"]), r); if r.chance(0.5) { m.steps = contour(r, c, m.on.len(), r.clone().below(6), 5.0) } }
            // Vary the phrase ending on later laps and repeats.
            if (lap > 0 || s.pass > 0) && k >= 2 && r.chance(0.25 + 0.5 * (1.0 - c.dna.repetition)) { m = transform(&m, "new ending", r) }
            if mel.tilt > 0.0 { tilt(&mut m, if u % 2 == 0 { mel.tilt } else { -mel.tilt }) }
            let lift = mel.lift[k] + if Some(si) == last_hook && si > 0 { 1 } else { 0 };
            let st = start + u as f64 * ulen;
            let end = if k == 3 || u == units - 1 { 1 } else if k == 1 { 2 } else { 0 };
            let mut ns = fit.realise(&m, st, lift, end, blue, r);
            // Ornaments: quick neighbour before longer notes.
            if r.chance(c.dna.ornament * 0.5) && !solo {
                let i = r.below(ns.len());
                if ns[i].dur >= 1.0 {
                    let (n, ch) = (ns[i], fit.chord_at(ns[i].start));
                    let sc = chord_scale(c.mode, &ch.chord);
                    let up = (1..=2).find(|d| sc.contains(&(n.pitch + d - ch.key).rem_euclid(12))).unwrap_or(2);
                    let q = ns[i].dur - 0.5;
                    ns[i].dur = 0.25;
                    ns.insert(i + 1, Note::new(n.start + 0.25, 0.25, n.pitch + up, n.vel * 0.8));
                    ns.insert(i + 2, Note::new(n.start + 0.5, q, n.pitch, n.vel * 0.9));
                }
            }
            for n in &mut ns { n.vel *= 0.72 + 0.3 * s.energy }
            let mut p = Phrase { start: st, len: ulen, section: si, notes: ns };
            // Pickup: short notes that lead into the downbeat, borrowed from the previous phrase's breath.
            // Most sections are led into, so that the tune crosses the border.
            let pk = if u == 0 && si > 0 && mel.pickup == 0 && !solo && c.f.form != FormKind::Drift && r.chance(0.6) { 2 } else { mel.pickup };
            let up = pk as f64 * 0.5;
            if up > 0.0 && (u % 2 == 0 || r.chance(0.5)) && p.notes[0].start - st < 0.01 && st - up > 0.0 && phrases.last().map_or(false, |q| q.start + q.len > st - 1e-6 && q.notes.iter().filter(|n| n.start < st - up - 0.2).count() >= 2) {
                let q = phrases.last_mut().unwrap();
                q.notes.retain(|n| n.start < st - up - 0.2);
                for n in &mut q.notes { n.dur = n.dur.min(st - up - 0.1 - n.start) }
                q.len -= up;
                let first = p.notes[0];
                let from = if q.notes.last().unwrap().pitch > first.pitch { 1 } else { -1 };
                let ch = fit.chord_at(st); let sc = chord_scale(c.mode, &ch.chord); let ton = fit.tonic(ch.key);
                let home = (-14..21).min_by_key(|k| (ton + idx_to_pitch(&sc, *k) - first.pitch).abs()).unwrap();
                for j in (1..=pk).rev() { p.notes.insert(pk - j, Note::new(st - j as f64 * 0.5, 0.48, ton + idx_to_pitch(&sc, home + from * j as i32), first.vel * (0.72 + 0.05 * (pk - j) as f32))) }
                p.start -= up; p.len += up;
            }
            phrases.push(p);
        }
    }
    // The highest note of the piece belongs to the last hook.
    if let Some(h) = last_hook.filter(|h| *h > 0) {
        let top = |f: &dyn Fn(usize) -> bool| phrases.iter().filter(|p| f(p.section)).flat_map(|p| &p.notes).map(|n| n.pitch).max().unwrap_or(0);
        let (before, here) = (top(&|s| s < h), top(&|s| s == h));
        if here <= before && here > 0 {
            // Raise the peak if it stays singable, otherwise fold earlier peaks down to a neighbouring chord tone.
            let lim = centre + 16;
            let pick = phrases.iter().enumerate().filter(|(_, p)| p.section == h).flat_map(|(i, p)| p.notes.iter().enumerate().map(move |(j, n)| (i, j, *n))).filter(|x| x.2.pitch >= here - 2)
                .max_by(|a, b| (a.2.dur + a.2.start * 1e-3).total_cmp(&(b.2.dur + b.2.start * 1e-3)));
            if let Some((i, j, n)) = pick {
                let ch = chords[chords.partition_point(|x| x.start <= n.start + 1e-6).saturating_sub(1)].clone();
                let near = j.checked_sub(1).map_or(n.pitch, |k| phrases[i].notes[k].pitch);
                if let Some(p) = (before + 1..=lim).find(|p| ch.chord.contains(p - ch.key)).filter(|p| p - near <= 9) { phrases[i].notes[j].pitch = p; phrases[i].notes[j].slide = 0 }
                else {
                    let cap = here - 1;
                    for p in phrases.iter_mut().filter(|p| p.section < h) { for n in &mut p.notes { if n.pitch > cap {
                        let ch = &chords[chords.partition_point(|x| x.start <= n.start + 1e-6).saturating_sub(1)];
                        if let Some(q) = (cap - 7..=cap).rev().find(|q| ch.chord.contains(q - ch.key)) { n.pitch = q; n.slide = 0 }
                    } } }
                }
            }
        }
    }
    let quiet = c.f.melody < 0.7;
    let mut lead = vec![];
    for (i, p) in phrases.iter().enumerate() {
        let s = &sections[p.section];
        if s.layers[0] <= 0.0 { continue }
        if quiet && i % 2 == 1 && r.chance(1.1 - c.f.melody) { continue }
        lead.extend(p.notes.iter().cloned());
    }
    if song.total_beats > sections.iter().map(|s| s.bars).sum::<usize>() as f64 * c.meter.beats() + 0.1 {
        // resolve onto the final chord
        let last = chords.last().unwrap();
        let near = lead.last().map_or(centre, |n: &Note| n.pitch);
        let p = (near - 6..=near + 6).filter(|p| last.chord.contains(p - last.key)).min_by_key(|p| ((p - near).abs(), (p - last.key).rem_euclid(12))).unwrap_or(near);
        lead.push(Note::new(last.start, last.dur * 0.9, p, 0.8));
    }
    song.tracks[0] = lead;
    song.phrases = phrases;
    song.formulas.push(Formula {
        module: M_MELODY,
        headline: format!("{} cells, {} intervals", if syn > 0.6 { "syncopated" } else if syn > 0.3 { "lightly syncopated" } else { "on-beat" }, if c.dna.leap > 0.65 { "wide" } else if c.dna.leap > 0.35 { "mixed" } else { "stepwise" }),
        detail: format!("{}\nStrong beats take chord tones, leaps are answered by steps, phrases breathe for {} of a bar.", told.join("\n"), ["1/8", "1/4", "3/8", "1/2"][((c.dna.space * 3.9) as usize).min(3)]),
    });
}

/// Counter-melody: answers in the gaps of the lead, or guide-tone lines moving against it.
pub fn counter(r: &mut Rng, c: &Ctx, song: &mut Song) {
    let kind = r.f();
    let guide = kind < 0.42;
    let canon = kind > 0.8;
    let bb = c.meter.beats();
    let mut out: Vec<Note> = vec![];
    let lead = song.tracks[0].clone();
    let centre = if guide { 60 } else { 72 };
    let mut prev = centre;
    for s in &song.sections {
        if s.layers[1] <= 0.0 { continue }
        let (a, b) = (s.start_bar as f64 * bb, (s.start_bar + s.bars) as f64 * bb);
        if canon && lead.iter().any(|n| n.start >= a && n.start < b) {
            // Imitation: the tune again one bar later, below, bent to the harmony it now meets.
            let mut last: Option<i32> = None;
            for n in lead.iter().filter(|n| n.start >= a && n.start + bb < b - 1e-6) {
                let t = n.start + bb;
                let ch = song.chord_at(t); let sc = chord_scale(c.mode, &ch.chord);
                let strong = (t * 2.0).fract() < 0.01 && n.dur >= 0.5;
                let over = lead.iter().find(|m| (m.start - t).abs() < 0.05).map(|m| m.pitch);
                let want = n.pitch - 12;
                let p = (want - 4..=want + 4).filter(|p| { let x = (p - ch.key).rem_euclid(12); if strong { ch.chord.contains(x) } else { sc.contains(&x) } })
                    .min_by_key(|p| (p - want).abs() * 2 + last.map_or(0, |l| ((p - l).abs() - 5).max(0)) + if over.map_or(false, |o| matches!((o - p).rem_euclid(12), 1 | 2 | 10 | 11)) { 5 } else { 0 });
                if let Some(p) = p { out.push(Note::new(t, n.dur * 0.95, p, 0.52 * s.layers[1])); last = Some(p) }
            }
        } else if guide || lead.iter().all(|n| n.start < a || n.start >= b) {
            for ch in song.chords.iter().filter(|x| x.start >= a - 1e-6 && x.start < b) {
                // guide tones: third and seventh, contrary to the lead where possible
                let l = lead.iter().rev().find(|n| n.start <= ch.start + 0.1).map_or(prev, |n| n.pitch);
                let iv = ch.chord.qual.intervals();
                let p = (centre - 10..=centre + 12).filter(|p| { let x = (p - ch.key - ch.chord.root).rem_euclid(12); iv.iter().skip(1).any(|i| i % 12 == x) })
                    .min_by_key(|p| (p - prev).abs() * 2 + if (p - l).abs() < 3 { 8 } else { 0 } + if *p == prev { 1 } else { 0 }).unwrap_or(prev);
                out.push(Note::new(ch.start, ch.dur * 0.95, p, 0.5 * s.layers[1]));
                prev = p;
            }
        } else {
            let mut inb: Vec<&Note> = lead.iter().filter(|n| n.start >= a && n.start < b).collect();
            inb.sort_by(|x, y| x.start.total_cmp(&y.start));
            for w in inb.windows(2) {
                let end = w[0].start + w[0].dur;
                let gap = w[1].start - end;
                if gap < 0.7 && w[0].dur < 1.9 { continue }
                let mut t = if gap >= 0.7 { (end * 2.0).ceil() / 2.0 } else { w[0].start + 1.0 };
                let stop = w[1].start - 0.2;
                let mut d = *r.pick(&[-1, 1]);
                let ch = song.chord_at(t).clone();
                let sc = chord_scale(c.mode, &ch.chord);
                let ton = ch.key + 60 + if ch.key > 6 { 0 } else { 12 };
                let mut k = (-7..10).filter(|k| ch.chord.contains(sc[(*k as i32).rem_euclid(7) as usize])).min_by_key(|k| (ton + idx_to_pitch(&sc, *k) - (w[0].pitch + if w[0].pitch > 68 { -5 } else { 7 })).abs()).unwrap_or(0);
                let step = if r.chance(0.6) { 0.5 } else { 0.25 };
                let mut i = 0;
                while t < stop && i < 5 {
                    out.push(Note::new(t, step * 0.95, ton + idx_to_pitch(&sc, k), 0.55 * s.layers[1]));
                    t += step; i += 1;
                    if r.chance(0.2) { d = -d }
                    k += d;
                }
            }
        }
    }
    song.tracks[1] = out;
    if song.sections.iter().any(|s| s.layers[1] > 0.0) {
        if let Some(f) = song.formulas.iter_mut().find(|f| f.module == M_MELODY) { f.detail += if canon { " Counter-line imitates the tune one bar later." } else if guide { " Counter-line follows guide tones in contrary motion." } else { " Counter-line answers in the gaps." } }
    }
}
