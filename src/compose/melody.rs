//! Melody. Short ideas are drafted with the rhythms and the motion of real songs, repeated and
//! varied the way songs do it, and the drafts are judged by the rules in `appeal`.

use super::appeal::{self, Tone, Tune};
use super::hits::*;
use super::*;
use std::collections::HashMap;

/// A short tune: onsets with lengths in sixteenths, and scale steps from the centre of the voice.
#[derive(Clone, Debug)]
struct Idea { on: Vec<(usize, usize)>, k: Vec<i32>, shape: usize }

const SHAPES: [&str; 6] = ["arched", "falling", "rising", "waving", "dipping", "level"];
fn shape_val(k: usize, x: f32) -> f32 {
    match k {
        0 => (x * std::f32::consts::PI).sin() * 1.2 - 0.4,
        1 => 0.7 - 1.4 * x,
        2 => -0.6 + 1.3 * x,
        3 => (x * std::f32::consts::TAU).sin() * 0.7,
        4 => 0.5 - (x * std::f32::consts::PI).sin() * 1.0,
        _ => if x > 0.75 { -(x - 0.75) * 3.0 } else { 0.15 },
    }
}

/// What a seed wants from its tunes. Every target lies inside the range of real songs.
struct Taste { per_bar: f32, repeat: f32, leap: f32, syn: f32, space: f32, bits: f32, echo: f32 }

/// The rhythmic vocabulary of a song: a handful of one-bar rhythms that suit its speed and accents.
fn bank(r: &mut Rng, c: &Ctx, want: f32, syn: f32, n: usize) -> Vec<u32> {
    let spb = c.meter.steps();
    let src: Vec<(u32, f32)> = match c.meter {
        Meter::M68 => BARS68.iter().map(|x| (x.0 as u32, x.1 as f32)).collect(),
        // Other metres borrow the bars of 4/4 and drop or repeat a beat.
        _ if spb < 16 => BARS.iter().map(|x| (x.0 as u32 & ((1 << spb) - 1), x.1 as f32)).filter(|x| x.0 != 0).collect(),
        _ if spb > 16 => BARS.iter().map(|x| (x.0 as u32 | (x.0 as u32 & 15) << 16, x.1 as f32)).collect(),
        _ => BARS.iter().map(|x| (x.0 as u32, x.1 as f32)).collect(),
    };
    let quick = 15.0 / c.bpm; // seconds per sixteenth
    let mut w: Vec<f32> = src.iter().map(|(m, songs)| {
        let on: Vec<i32> = (0..spb as i32).filter(|t| m >> t & 1 == 1).collect();
        let k = on.len() as f32;
        let acc = on.iter().map(|t| c.accent[*t as usize % c.accent.len()]).sum::<f32>() / k;
        let odd = on.iter().filter(|t| *t % 2 == 1).count() as f32 / k;
        let s = appeal::syncopation(&on, c.meter);
        songs.powf(if want < 3.6 || c.f.form == FormKind::Drift { 0.2 } else { 0.45 }) * (-((k - want) / 1.3).powi(2)).exp() * (acc * 1.6).exp() * (-((s - syn) / 1.5).powi(2)).exp() * if quick < 0.125 { (1.0 - odd * 1.8).max(0.02) } else if quick > 0.15 { 1.0 + 3.0 * odd } else { 1.0 }
    }).map(|x| x + 1e-6).collect();
    let mut out = vec![];
    for _ in 0..n { let i = r.weighted_idx(&w); out.push(src[i].0); for (j, x) in src.iter().enumerate() { if x.0 == src[i].0 { w[j] = 0.0 } } }
    out
}

/// Rhythm of one idea: bars from the vocabulary, often answering each other, with a breath at the end.
fn rhythm(r: &mut Rng, c: &Ctx, bank: &[u32], bars: usize, tw: &Taste, breath: usize) -> Vec<(usize, usize)> {
    let spb = c.meter.steps(); let total = spb * bars;
    let a = r.below(bank.len()); let b = r.below(bank.len());
    let mut m: Vec<u32> = (0..bars).map(|i| if i % 2 == 0 { bank[a] } else if r.chance(tw.echo) { bank[a] } else { bank[b] }).collect();
    // The last bar often just lands.
    if bars > 1 && r.chance(0.35) { let l = m.len() - 1; m[l] &= 0b11111; if m[l] == 0 { m[l] = 1 } }
    let mut on: Vec<usize> = m.iter().enumerate().flat_map(|(b, m)| (0..spb).filter(move |t| m >> t & 1 == 1).map(move |t| t + b * spb)).collect();
    on.retain(|t| *t + breath <= total);
    // Long stretches of notes get a breath in the middle.
    if on.len() > 9 || bars > 2 {
        let mid = total / 2;
        if on.iter().filter(|t| **t < mid).count() >= 3 { on.retain(|t| *t >= mid || *t + 6 <= mid) }
    }
    // Anticipation: a note on a strong beat may arrive an eighth early.
    let wt = c.meter.weights();
    for i in 1..on.len() { if wt[on[i] % spb] > 0.6 && on[i] - on[i - 1] > 2 && r.chance(tw.syn * 0.085) { on[i] -= 2 } }
    let mut out: Vec<(usize, usize)> = on.iter().enumerate().map(|(i, t)| { let nx = on.get(i + 1).copied().unwrap_or(total); let gap = nx - t; (*t, if gap <= 8 { gap } else { 8 }) }).collect();
    // Breathe between phrases.
    for i in 0..out.len() { let nx = out.get(i + 1).map_or(total, |x| x.0); if nx - out[i].0 >= 6 && out[i].0 + out[i].1 >= nx { out[i].1 -= if out[i].1 > 6 { 2 } else { 1 } } }
    out
}

struct Fit<'a> { c: &'a Ctx<'a>, chords: &'a [ChordEv], masks: &'a [u16], scales: &'a [[i32; 7]], mids: std::cell::Cell<[i8; 12]>, centre: i32, span: i32 }

impl Fit<'_> {
    fn at(&self, b: f64) -> usize { self.chords.partition_point(|c| c.start <= b + 1e-6).saturating_sub(1) }
    fn chord_at(&self, b: f64) -> &ChordEv { &self.chords[self.at(b)] }
    fn tonic(&self, key: i32) -> i32 {
        // tonic pitch closest below the melodic centre
        let mut t = key + 48;
        while t + 12 <= self.centre + 3 { t += 12 }
        t
    }
    /// The scale index in the middle of the voice.
    fn middle(&self, key: i32) -> i32 {
        let mut m = self.mids.get(); let i = key.rem_euclid(12) as usize;
        if m[i] == i8::MAX {
            let (t, sc) = (self.tonic(key), self.c.mode.scale());
            m[i] = (-14..21).min_by_key(|k| (t + idx_to_pitch(&sc, *k) - self.centre).abs()).unwrap() as i8;
            self.mids.set(m);
        }
        m[i] as i32
    }
    fn strong(&self, s: usize) -> bool { self.c.meter.weights()[s % self.c.meter.steps()] >= 0.5 }

    /// Pitches for a rhythm: each note follows from the one before it the way it does in real songs,
    /// pulled towards a contour and towards the harmony.
    fn sing(&self, r: &mut Rng, on: Vec<(usize, usize)>, start: f64, shape: usize, amp: f32, lift: f32, tw: &Taste) -> Idea {
        let minor = self.c.mode.is_minor(); let m = minor as usize;
        let mid = self.middle(self.chord_at(start).key);
        let last = on.last().map_or(1, |x| x.0.max(1)) as f32;
        let mut k: Vec<i32> = vec![]; let mut prev = 0;
        for (i, (t, len)) in on.iter().enumerate() {
            let ci = self.at(start + *t as f64 / 4.0); let (ch, sc, mask) = (&self.chords[ci], &self.scales[ci], self.masks[ci]);
            let strong = self.strong(*t);
            let has = |p: i32| mask >> p.rem_euclid(12) & 1 == 1;
            let root = appeal::DEGREE[ch.chord.root.rem_euclid(12) as usize];
            let want = mid as f32 + lift + shape_val(shape, *t as f32 / last) * amp;
            let rest = i > 0 && t - on[i - 1].0 >= 6;
            if rest { prev = 0 }
            let from = k.last().copied();
            let opts: Vec<i32> = match from { Some(f) => (f - 7..=f + 7).collect(), None => (mid - 6..=mid + 6).collect() };
            let w: Vec<f32> = opts.iter().map(|x| {
                let deg = x.rem_euclid(7) as usize;
                let mut p = match from {
                    Some(f) if !rest => { let d = x - f; appeal::likely(minor, prev, f, d) * if d == 0 { 0.5 + 1.3 * tw.repeat } else if d.abs() > 2 { 0.35 + 1.1 * tw.leap } else { 1.0 } }
                    Some(f) => (FIRST[m][deg] as f32 + 2.0) / 100.0 * (-((x - f).abs() as f32 - 1.0).max(0.0) / 2.0).exp(),
                    None => (FIRST[m][deg] as f32 + 2.0) / 100.0,
                };
                let d = *x as f32 - want; p *= (-d * d / 9.0).exp();
                let ct = has(sc[deg]);
                if strong || *len >= 4 {
                    let row = &ON_BEAT[m][root]; let sum: u16 = row.iter().sum();
                    p *= 0.25 + 4.0 * row[deg] as f32 / sum.max(1) as f32;
                    p *= if ct { 1.5 } else if *len >= 4 && has(sc[deg] - 1) { 0.03 } else { 0.8 };
                }
                // Pentatonic leaning avoids the half-step degrees.
                if if minor { deg == 1 || deg == 5 } else { deg == 3 || deg == 6 } { p *= 1.0 - 0.6 * self.c.g.penta }
                p + 1e-9
            }).collect();
            let x = opts[r.weighted_idx(&w)];
            prev = from.map_or(0, |f| if rest { 0 } else { x - f });
            k.push(x);
        }
        for x in &mut k { *x -= mid }
        Idea { on, k, shape }
    }

    /// Give an idea an ending: 1 at rest on the home chord, 2 open.
    fn end(&self, i: &Idea, start: f64, how: i32) -> Idea {
        let mut i = i.clone();
        if how == 0 || i.k.is_empty() { return i }
        let l = i.k.len() - 1;
        let ci = self.at(start + i.on[l].0 as f64 / 4.0); let (ch, sc) = (&self.chords[ci], &self.scales[ci]);
        let mid = self.middle(self.chord_at(start).key);
        let cur = i.k[l] + mid;
        let cost = |x: i32| {
            let deg = x.rem_euclid(7) as usize; let ct = ch.chord.contains(sc[deg]);
            let near = (x - cur).abs() + if l > 0 { ((x - i.k[l - 1] - mid).abs() - 2).max(0) * 2 } else { 0 };
            near * 2 + if ct { 0 } else if ch.chord.contains(sc[deg] - 1) { 30 } else if how == 3 { 24 } else { 5 } + match (how.min(3) % 2 + (how == 2) as i32 * 2, deg) { (1, 0) => 0, (1, 2) => 3, (1, 4) => 4, (1, _) => 9, (2, 0) => 7, (2, 1 | 4) => 0, (2, 2) => 1, _ => 4 }
        };
        let x = (cur - 5..=cur + 5).min_by_key(|x| cost(*x)).unwrap();
        i.k[l] = x - mid;
        if l > 1 && (i.k[l] - i.k[l - 1]).abs() > 3 { i.k[l - 1] = i.k[l] + (i.k[l - 1] - i.k[l]).signum() * 2 }
        i
    }

    fn realise(&self, i: &Idea, start: f64) -> Vec<Note> {
        let w = self.c.meter.weights(); let spb = self.c.meter.steps();
        let mid = self.middle(self.chord_at(start).key);
        let mut out: Vec<Note> = vec![];
        for ((s, l), k) in i.on.iter().zip(&i.k) {
            let b = start + *s as f64 / 4.0;
            let ci = self.at(b); let (ch, sc) = (&self.chords[ci], &self.scales[ci]); let ton = self.tonic(ch.key);
            let mut k = k + mid;
            // A repeated tune keeps its notes over new chords. Only a held clash gives way.
            let pc = |k: i32| sc[k.rem_euclid(7) as usize];
            if (*l >= 4 || self.strong(*s) && *l >= 2) && !ch.chord.contains(pc(k)) && ch.chord.contains(pc(k) - 1) {
                let d = out.last().map_or(-1, |q: &Note| if q.pitch > ton + idx_to_pitch(sc, k) { 1 } else { -1 });
                k += if ch.chord.contains(pc(k + d)) { d } else { -d };
            }
            let mut p = ton + idx_to_pitch(sc, k);
            while p > self.centre + self.span { p -= 12 }
            while p < self.centre - self.span { p += 12 }
            out.push(Note::new(b, *l as f64 / 4.0, p, 0.62 + 0.3 * w[s % spb]));
        }
        out
    }

    fn measure(&self, ns: &[Note], whole: bool) -> Tune {
        let v: Vec<Tone> = ns.iter().map(|n| Tone { t: (n.start * 4.0).round() as i32, len: (n.dur * 4.0).round() as i32, rel: n.pitch - self.chord_at(n.start).key, p: n.pitch }).collect();
        appeal::tune(&v, self.c.meter.steps() as i32, if self.c.meter == Meter::M68 { 6 } else { 4 }, self.c.mode.is_minor(), &|t| self.masks[self.chords.partition_point(|c| c.start <= t as f64 / 4.0 + 1e-6).saturating_sub(1)], whole)
    }
}

/// How well a draft does: 0 is perfect. Outside the range of real songs costs a lot, missing the seed's own target a little.
fn cost(t: &Tune, tw: &Taste, whole: bool, solo: bool) -> f32 {
    let out = |x: f32, lo: f32, hi: f32| ((lo - x).max(x - hi).max(0.0)) / (hi - lo);
    let mut c = 0.0;
    c += 5.0 * out(t.motion, 1.3, if solo { 2.9 } else { 2.4 }) + 3.0 * out(t.leaps, 0.0, if solo { 0.2 } else { 0.13 }) + 1.0 * (t.motion - (1.5 + 0.8 * tw.leap)).abs();
    c += 6.0 * out(t.bits, 1.85, 2.5) + 1.2 * (t.bits - tw.bits).abs();
    c += 1.5 * out(t.repeats, 0.12, 0.5) + 0.8 * (t.repeats - (0.14 + 0.3 * tw.repeat)).abs();
    c += 3.0 * out(t.fit, 0.55, 0.92) + 6.0 * t.grate;
    c += 0.25 * (t.per_bar - tw.per_bar).abs();
    c += 1.8 * out(t.phrase_notes, 4.2, 10.0) + 1.0 * out(t.phrase_beats, 1.5, 6.0);
    if whole {
        c += 1.6 * out(t.home, 0.6, 1.0) + 2.4 * out(t.arched, 0.75, 1.0) + 2.0 * out(t.focus, 0.6, 0.9) + if solo { 0.0 } else { 1.5 * out(t.heard, 0.5, 1.0) };
        c += 1.0 * out(t.range as f32, 5.0, if solo { 19.0 } else { 14.0 });
    }
    c
}

/// Plans of four phrases: which idea, and what happens to it (0 as it is, 1 comes to rest, 2 stays open, 3 a step up, 4 a step down).
type Plan = (&'static str, [(usize, u8); 4], f32);
const HOOK_PLANS: &[Plan] = &[
    ("a a a b", [(0, 2), (0, 2), (0, 2), (1, 1)], 2.0),
    ("a b a b", [(0, 2), (1, 2), (0, 2), (1, 1)], 4.0),
    ("a a b a", [(0, 2), (0, 1), (1, 2), (0, 1)], 2.5),
    ("a a a a, only the ending changes", [(0, 2), (0, 1), (0, 2), (0, 1)], 1.5),
    ("a, twice falling by a step, b", [(0, 0), (0, 4), (0, 0), (1, 1)], 1.3),
    ("a, a step up, a, b", [(0, 2), (0, 3), (0, 2), (1, 1)], 1.3),
];
const VERSE_PLANS: &[Plan] = &[
    ("a a b b", [(0, 2), (0, 1), (1, 2), (1, 1)], 1.2),
    ("a b a c", [(0, 2), (1, 2), (0, 2), (2, 1)], 3.5),
    ("a a b a", [(0, 2), (0, 1), (1, 2), (0, 1)], 1.8),
    ("a b a b", [(0, 2), (1, 2), (0, 2), (1, 1)], 1.6),
    ("a a b c", [(0, 2), (0, 2), (1, 2), (2, 1)], 3.0),
    ("a a a b", [(0, 2), (0, 2), (0, 2), (1, 1)], 1.0),
];
const LIFT_PLANS: &[Plan] = &[
    ("a, rising a step, rising again, open", [(0, 0), (0, 3), (0, 0), (0, 3)], 2.0),
    ("a a a b, left open", [(0, 0), (0, 0), (0, 3), (1, 2)], 2.0),
    ("a b a b, left open", [(0, 0), (1, 2), (0, 3), (1, 2)], 1.0),
];

fn vary(i: &Idea, how: u8) -> Idea {
    let mut i = i.clone();
    match how { 3 => for k in &mut i.k { *k += 1 }, 4 => for k in &mut i.k { *k -= 1 }, _ => {} }
    i
}
/// The changes a singer makes for other words: a held note split in two, or two equal notes joined.
fn reword(r: &mut Rng, i: &mut Idea) {
    if r.chance(0.6) {
        if let Some(j) = (0..i.on.len()).filter(|j| i.on[*j].1 >= 4 && *j + 1 < i.on.len()).min_by_key(|j| (*j * 7 + r.clone().below(9)) % 5) {
            let (t, l) = i.on[j]; let h = if l >= 6 { 4 } else { 2 };
            i.on[j].1 = h; i.on.insert(j + 1, (t + h, l - h)); let k = i.k[j]; i.k.insert(j + 1, k);
        }
    } else if let Some(j) = (1..i.on.len().saturating_sub(1)).find(|j| i.k[*j] == i.k[*j - 1] && i.on[*j - 1].0 + i.on[*j - 1].1 == i.on[*j].0) {
        i.on[j - 1].1 += i.on[j].1; i.on.remove(j); i.k.remove(j);
    }
}
/// The same tune at half speed: its first half stretched over the whole phrase.
fn stretched(i: &Idea) -> Idea {
    let end = i.on.last().map_or(16, |x| x.0 + x.1).div_ceil(4) * 4;
    let n = i.on.iter().take_while(|x| x.0 * 2 + 4 <= end).count();
    if n < 2 { return i.clone() }
    Idea { on: i.on[..n].iter().map(|o| (o.0 * 2, (o.1 * 2).min(end - o.0 * 2))).collect(), k: i.k[..n].to_vec(), shape: i.shape }
}

pub fn unit_bars(c: &Ctx) -> usize {
    let two = c.meter.beats() * 2.0 * 60.0 / c.bpm as f64;
    if two < 3.0 { 4 } else if two > 6.4 && c.f.form != FormKind::Drift { 1 } else { 2 }
}

/// A phrase as the plan asks for it, with its ending.
fn phrase(fit: &Fit, i: &Idea, how: u8, start: f64, last: bool) -> Idea {
    let v = vary(i, how);
    fit.end(&v, start, if last { 3 } else { match how { 1 => 1, 2 => 2, _ => 0 } })
}

struct Mel { ideas: Vec<Idea>, plan: Plan, pickup: usize }

/// Write the tune, check it against the rules as a whole, and write it again if it misses any.
pub fn build(r: &mut Rng, c: &Ctx, song: &mut Song) {
    let mut best: Option<(usize, Vec<Note>, Vec<Phrase>, Formula)> = None;
    for _ in 0..6 {
        compose_tune(r, c, song);
        let miss = appeal::tune_misses(song);
        let f = song.formulas.pop().unwrap();
        if best.as_ref().map_or(true, |b| miss < b.0) { best = Some((miss, std::mem::take(&mut song.tracks[0]), std::mem::take(&mut song.phrases), f)) }
        if miss == 0 { break }
    }
    let (_, t, p, f) = best.unwrap();
    song.tracks[0] = t; song.phrases = p; song.formulas.push(f);
}

fn compose_tune(r: &mut Rng, c: &Ctx, song: &mut Song) {
    let g = c.g;
    let dens = (g.density.0 + (g.density.1 - g.density.0) * c.dna.density).clamp(0.0, 1.0);
    let syn = g.sync.0 + (g.sync.1 - g.sync.0) * c.dna.syncopation;
    let ub = unit_bars(c);
    let centre = 66 + (c.dna.register * 8.0) as i32 - 3;
    let chords = song.chords.clone();
    let masks: Vec<u16> = chords.iter().map(|c| appeal::mask(&c.chord)).collect();
    let scales: Vec<[i32; 7]> = chords.iter().map(|x| chord_scale(c.mode, &x.chord)).collect();
    let bar_secs = (c.meter.beats() * 60.0 / c.bpm as f64) as f32;
    let drift = c.f.form == FormKind::Drift;
    // Chart melodies run at 1.6 to 3 notes a second.
    let per_bar = ((1.45 + 1.5 * dens) * bar_secs * if drift { 0.6 } else { 1.0 }).clamp(2.2, 8.0);
    let taste = |per_bar: f32, echo: f32| Taste { echo: echo + 0.3 * c.dna.repetition, per_bar, repeat: c.dna.repetition, leap: c.dna.leap, syn: 0.6 + 4.6 * syn, space: c.dna.space, bits: 2.0 + 0.4 * c.dna.adventure };
    let (tv, th) = (taste(per_bar, 0.12), taste(per_bar * r.range(0.72, 1.0), 0.45));
    let ts = taste((per_bar * 1.5).min(9.0), 0.2);
    // Verse and hook share part of their rhythms, so that they speak the same language.
    let voc_v = bank(r, c, tv.per_bar, tv.syn, if c.f.form == FormKind::Dance { 4 } else { 6 });
    let voc_h = { let mut v = bank(r, c, th.per_bar, th.syn, 3); v[2] = voc_v[r.below(3)]; if r.chance(if c.f.form == FormKind::Dance { 0.8 } else { 0.5 }) { v[1] = voc_v[2] } v };
    let voc_s = bank(r, c, ts.per_bar, ts.syn, 6);
    let mut cache: HashMap<(usize, bool), Mel> = HashMap::new();
    let sections = song.sections.clone();
    let mut phrases: Vec<Phrase> = vec![];
    let mut germ: Option<Idea> = None;
    let mut hook_idea: Option<(Idea, i32)> = None;
    // Average height of the first verse and the first hook: the hook sits above.
    let mut height: [Option<f32>; 2] = [None; 2];
    let mut used: Vec<&str> = vec![];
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
        let ctr = centre + if hook { 2 } else if s.kind == Kind::Verse { -1 } else { 0 };
        let fit = Fit { c, chords: &chords, masks: &masks, scales: &scales, mids: std::cell::Cell::new([i8::MAX; 12]), centre: ctr, span: if solo { 13 } else { 10 } };
        let key = (s.material + if solo { 20 } else { 0 }, hook);
        let blue = g.blue * (0.6 + 0.8 * c.dna.ornament);
        if !cache.contains_key(&key) {
            let (v, tw) = if solo { (&voc_s, &ts) } else if hook { (&voc_h, &th) } else { (&voc_v, &tv) };
            let plans = if hook { HOOK_PLANS } else if s.material == 2 { LIFT_PLANS } else { VERSE_PLANS };
            let mut pw: Vec<f32> = plans.iter().map(|p| p.2 * if used.contains(&p.0) { 0.35 } else { 1.0 }).collect();
            if hook { pw[3] *= 0.4 + 1.2 * c.dna.repetition }
            // Solos and pieces without a hook lean on plans that bring a third idea.
            if solo || !sections.iter().any(|x| x.kind.is_hook()) { for (w, p) in pw.iter_mut().zip(plans) { if !p.1.iter().any(|x| x.0 == 2) { *w *= 0.3 } } }
            let breath = 6 + (4.0 * tw.space * r.f()) as usize;
            let amp = 1.6 + 1.6 * c.dna.leap + if solo { 1.5 } else { 0.0 };
            // Where a later tune comes from: the first tune's rhythm, or its outline.
            let kin = if solo || germ.is_none() { 0 } else { match r.f() { x if x < if hook { 0.36 } else { 0.45 } + if c.f.form == FormKind::Dance { 0.12 } else { 0.0 } => 1, x if x < 0.78 => 2, _ => 0 } };
            // A finale, a breakdown or a middle section may bring the hook back in another light.
            let recall = match (&hook_idea, s.material) { (Some(h), 7) => Some(h.clone()), (Some(h), 8) if r.chance(0.5) => Some(h.clone()), (Some(h), 3 | 5) if r.chance(0.25) => Some(h.clone()), _ => None };
            let shape_w = |second: bool| if second { [1.6, 3.0, 0.3, 0.8, 0.3, 0.8] } else if s.material == 2 { [0.8, 0.1, 3.0, 0.5, 0.3, 0.5] } else if hook { [3.0, 1.6, 1.2, 0.8, 0.2, 1.4] } else { [2.4, 1.6, 1.4, 1.0, 0.5, 1.8] };
            let idea = |r: &mut Rng, n: usize, first: Option<&Idea>| -> Idea {
                let shape = r.weighted_idx(&shape_w(n > 0));
                let at = start + if units > n { n as f64 * ulen } else { 0.0 };
                let mut on = vec![];
                match (n, kin, &germ, first) {
                    (0, 1, Some(g), _) => on = g.on.clone(),
                    // A contrasting idea often keeps the rhythm of the first.
                    (_, _, _, Some(f)) if r.chance(if hook { 0.3 } else { 0.18 }) => on = f.on.clone(),
                    _ => {}
                }
                // A tune that says little and repeats it needs at least five notes to be its own.
                for _ in 0..8 { if on.len() >= if drift { 5 } else { 3 } { break } on = rhythm(r, c, v, ub, tw, breath) }
                if on.is_empty() { on.push((0, 6)) }
                let lift = if n == 0 { 0.0 } else { r.range(-1.5, 1.8) };
                let mut i = fit.sing(r, on, at, shape, amp, lift, tw);
                if let (0, 2, Some(g)) = (n, kin, &germ) {
                    // Same outline over another rhythm.
                    let m = i.k.len(); if g.k.len() >= 3 { i.k = (0..m).map(|j| g.k[j * g.k.len() / m]).collect(); i.shape = g.shape }
                }
                i
            };
            let judge = |i: &Idea, n: usize| cost(&fit.measure(&fit.realise(i, start + if units > n { n as f64 * ulen } else { 0.0 }), false), tw, false, solo);
            let mut firsts: Vec<(f32, Idea)> = (0..if recall.is_some() { 1 } else { 40 }).map(|_| match &recall {
                Some((h, m)) => { let mut h = if s.material == 7 || r.chance(0.5) { stretched(h) } else { h.clone() }; let d = m - fit.middle(fit.chord_at(start).key); for k in &mut h.k { *k += d } (0.0, h) }
                None => { let i = idea(r, 0, None); (judge(&i, 0) + if drift { 1.5 * r.f() } else { 0.0 }, i) }
            }).collect();
            firsts.sort_by(|a, b| a.0.total_cmp(&b.0)); firsts.truncate(if drift { 12 } else { 7 });
            let mut best: Option<(f32, Mel)> = None;
            let shown = units.min(4);
            // Answers to them, and closing ideas.
            let mut pool = |n: usize| { let mut v: Vec<(f32, Idea)> = (0..26).map(|_| { let k = r.below(firsts.len()); let i = idea(r, n, Some(&firsts[k].1)); (judge(&i, n), i) }).collect(); v.sort_by(|a, b| a.0.total_cmp(&b.0)); v.truncate(9); v };
            let (seconds, thirds) = (pool(1), pool(2));
            for (_, a) in &firsts { for _ in 0..56 / firsts.len() {
                let ideas = vec![a.clone(), seconds[r.below(seconds.len())].1.clone(), thirds[r.below(thirds.len())].1.clone()];
                let plan = plans[r.weighted_idx(&pw)];
                let mut ns: Vec<Note> = vec![];
                for u in 0..shown { let (i, how) = plan.1[u]; let st = start + u as f64 * ulen; ns.extend(fit.realise(&phrase(&fit, &ideas[i], how, st, u + 1 == units), st)) }
                let t = fit.measure(&ns, true);
                let mut sc = cost(&t, tw, true, solo);
                if hook {
                    // A hook has one clear high point, begins with conviction and keeps to few notes.
                    let hi = ns.iter().map(|n| n.pitch).max().unwrap_or(0);
                    if ns.iter().filter(|n| n.pitch == hi).count() > 4 { sc += 0.3 }
                    sc += (0.45 - t.heard).max(0.0) * 1.5;
                    if a.on[0].0 > 4 { sc += 0.3 }
                }
                let avg = ns.iter().map(|n| n.pitch as f32).sum::<f32>() / ns.len().max(1) as f32;
                if !solo { if let Some(o) = height[!hook as usize] { let gap = if hook { avg - o } else { o - avg }; sc += 0.5 * (1.0 - gap).max(0.0) + 0.3 * (gap - 7.0).max(0.0) } }
                if hook && ns.len() > 6 {
                    // Tunes that stick tend to climb first and then come back down.
                    let slope = |p: &Idea| { let h = p.k.len() / 2; let m = |v: &[i32]| v.iter().sum::<i32>() as f32 / v.len().max(1) as f32; m(&p.k[h..]) - m(&p.k[..h.max(1)]) };
                    let (x, y) = (slope(&ideas[plan.1[0].0]), slope(&ideas[plan.1[1].0]));
                    sc += 0.8 * (0.3 - x).clamp(0.0, 1.5) + 0.8 * (y + 0.3).clamp(0.0, 1.5);
                }
                // Sparse tunes have fewer ways to differ, so the seed gets more say in them.
                sc += if drift { 1.3 } else if tw.per_bar < 3.6 { 0.7 } else { 0.35 } * r.f();
                if best.as_ref().map_or(true, |b| sc < b.0) { best = Some((sc, Mel { ideas, plan, pickup: 0 })) }
            } }
            let mut mel = best.unwrap().1;
            if !solo && height[hook as usize].is_none() {
                let v: Vec<f32> = (0..shown).flat_map(|u| { let (i, how) = mel.plan.1[u]; let st = start + u as f64 * ulen; fit.realise(&phrase(&fit, &mel.ideas[i], how, st, u + 1 == units), st) }).map(|n| n.pitch as f32).collect();
                height[hook as usize] = Some(v.iter().sum::<f32>() / v.len().max(1) as f32);
            }
            mel.pickup = if solo || drift { 0 } else if r.chance(0.42) { *r.pick(&[1usize, 2, 2, 3]) } else { 0 };
            used.push(mel.plan.0);
            let nm = if s.material == 8 { "Finale" } else if solo { "Solo" } else if hook { "Hook" } else { s.kind.name() };
            let a = &mel.ideas[0];
            told.push(format!("{nm}: {} · {} idea of {} notes{}{}", mel.plan.0, SHAPES[a.shape], a.on.len(),
                if recall.is_some() { ", brought back from the hook" } else { ["", ", on the rhythm of the first tune", ", on the outline of the first tune"][kin] },
                if mel.pickup > 0 { format!(", {}-note pickup", mel.pickup) } else { String::new() }));
            if germ.is_none() && !solo { germ = Some(a.clone()) }
            if hook && hook_idea.is_none() { hook_idea = Some((a.clone(), fit.middle(fit.chord_at(start).key))) }
            cache.insert(key, mel);
        }
        let mel = &cache[&key];
        for u in 0..units {
            let (i, how) = mel.plan.1[u % 4];
            let st = start + u as f64 * ulen;
            let mut m = mel.ideas[i].clone();
            // A longer solo moves on instead of starting over.
            if solo && u >= 4 { let on = rhythm(r, c, &voc_s, ub, &ts, 6); m = fit.sing(r, on, st, [0, 1, 5][u % 3], 3.0, 1.0, &ts); if m.on.len() < 3 { m = mel.ideas[i].clone() } }
            // Verses change a little with their words. The hook always returns as it was.
            if !hook && !drift && (u >= 4 || s.pass > 0 || u > 0 && mel.plan.1[..u % 4].iter().any(|x| x.0 == i)) && r.chance(0.55) { reword(r, &mut m) }
            let mut ns = fit.realise(&phrase(&fit, &m, how, st, u + 1 == units), st);
            for n in ns.iter_mut() {
                if blue > 0.0 && r.chance(blue * 0.5) {
                    let rel = (n.pitch - fit.chord_at(n.start).key).rem_euclid(12);
                    if rel == 4 || rel == 7 && n.dur >= 0.75 { n.slide = n.pitch - 1 } else if n.dur >= 1.0 { n.slide = n.pitch - 2 }
                }
            }
            // Ornaments: quick neighbour before longer notes.
            if r.chance(c.dna.ornament * 0.25) && !solo && !hook {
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
            if up > 0.0 && (u % 2 == 0 || r.chance(0.5)) && p.notes[0].start - st < 0.01 && st - up > 0.0 && phrases.last().map_or(false, |q| q.start + q.len > st - 1e-6 && q.notes.iter().filter(|n| n.start < st - up - 1.45).count() >= 3) {
                let q = phrases.last_mut().unwrap();
                q.notes.retain(|n| n.start < st - up - 1.45);
                for n in &mut q.notes { n.dur = n.dur.min(st - up - 0.45 - n.start) }
                q.len -= up;
                // The shortened phrase still comes to rest.
                let l = q.notes.last_mut().unwrap(); let i = fit.at(l.start); let k = chords[i].key;
                if let Some(d) = [0, -1, 1, -2, 2, -3, 3].into_iter().find(|d| masks[i] >> (l.pitch + d - k).rem_euclid(12) & 1 == 1) { if d != 0 { l.pitch += d; l.slide = 0 } }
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
        headline: format!("{} rhythms, {} motion", if syn > 0.6 { "syncopated" } else if syn > 0.3 { "lightly syncopated" } else { "on-beat" }, if c.dna.leap > 0.65 { "lively" } else if c.dna.leap > 0.35 { "balanced" } else { "smooth" }),
        detail: format!("{}\nThe best of several hundred drafts, judged by how real songs move, repeat and breathe.", told.join("\n")),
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
