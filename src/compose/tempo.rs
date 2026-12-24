//! Tempo map: every section has its own tempo, joined by cuts, glides and ritardandi.
//!
//! How much and where the tempo moves follows measured practice. Hit recordings mostly nudge the
//! tempo by a few percent between sections (choruses a little faster, pre-choruses pushed or held
//! back, bridges set apart); large shifts are rarer, sit on formal borders and favour simple ratios.

use super::*;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TempoPlan { #[default] Auto, Steady, Subtle, Expressive, Dramatic }
impl TempoPlan {
    pub const ALL: [TempoPlan; 5] = [TempoPlan::Auto, TempoPlan::Steady, TempoPlan::Subtle, TempoPlan::Expressive, TempoPlan::Dramatic];
    pub fn name(self) -> &'static str { match self { TempoPlan::Auto => "Let the seed decide", TempoPlan::Steady => "Steady", TempoPlan::Subtle => "Subtle", TempoPlan::Expressive => "Expressive", TempoPlan::Dramatic => "Dramatic" } }
    pub fn blurb(self) -> &'static str {
        match self {
            TempoPlan::Auto => "Chosen from the seed, genre and function", TempoPlan::Steady => "One tempo from start to finish", TempoPlan::Subtle => "A few percent between sections, as live bands play",
            TempoPlan::Expressive => "Clear push and pull, with a broad ending", TempoPlan::Dramatic => "Whole sections in a different tempo",
        }
    }
}

pub const MIN_BPM: f32 = 30.0;
pub const MAX_BPM: f32 = 260.0;

#[derive(Clone, Debug)]
struct Seg { b0: f64, b1: f64, v0: f64, v1: f64, t0: f64 }
impl Seg {
    fn slope(&self) -> f64 { if self.b1 > self.b0 { (self.v1 - self.v0) / (self.b1 - self.b0) } else { 0.0 } }
    fn secs(&self, b: f64) -> f64 {
        let (x, k) = (b - self.b0, self.slope());
        self.t0 + if k.abs() < 1e-9 { 60.0 * x / self.v0 } else { 60.0 / k * ((self.v0 + k * x) / self.v0).ln() }
    }
    fn beat(&self, t: f64) -> f64 {
        let (y, k) = (t - self.t0, self.slope());
        self.b0 + if k.abs() < 1e-9 { y * self.v0 / 60.0 } else { self.v0 * ((k * y / 60.0).exp() - 1.0) / k }
    }
}

/// Converts between beats and seconds. The tempo is constant or changes linearly within a segment.
#[derive(Clone, Debug)]
pub struct TempoMap { segs: Vec<Seg> }
impl TempoMap {
    pub fn steady(bpm: f32) -> TempoMap { TempoMap::new(&[(0.0, f64::MAX, bpm as f64, bpm as f64)]) }
    /// Consecutive (start beat, end beat, bpm at the start, bpm at the end).
    pub fn new(parts: &[(f64, f64, f64, f64)]) -> TempoMap {
        let mut segs: Vec<Seg> = vec![];
        for (b0, b1, v0, v1) in parts.iter().cloned() {
            if b1 <= b0 { continue }
            let t0 = segs.last().map_or(0.0, |s: &Seg| s.secs(s.b1));
            segs.push(Seg { b0, b1, v0, v1, t0 });
        }
        TempoMap { segs }
    }
    pub fn secs(&self, b: f64) -> f64 {
        if b <= 0.0 { return b * 60.0 / self.segs[0].v0 }
        let s = &self.segs[self.segs.partition_point(|s| s.b0 <= b).saturating_sub(1)];
        if b > s.b1 { s.secs(s.b1) + (b - s.b1) * 60.0 / s.v1 } else { s.secs(b) }
    }
    pub fn beat(&self, t: f64) -> f64 {
        if t <= 0.0 { return t * self.segs[0].v0 / 60.0 }
        let s = &self.segs[self.segs.partition_point(|s| s.t0 <= t).saturating_sub(1)];
        let b = s.beat(t);
        if b.is_nan() || b > s.b1 { s.b1 + (t - s.secs(s.b1)) * s.v1 / 60.0 } else { b }
    }
    pub fn bpm(&self, b: f64) -> f64 {
        let s = &self.segs[self.segs.partition_point(|s| s.b0 <= b).saturating_sub(1)];
        if b >= s.b1 { s.v1 } else { s.v0 + s.slope() * (b - s.b0).max(0.0) }
    }
    /// Lowest and highest tempo.
    pub fn range(&self) -> (f64, f64) { self.segs.iter().fold((f64::MAX, 0.0), |a, s| (a.0.min(s.v0).min(s.v1), a.1.max(s.v0).max(s.v1))) }
    pub fn changes(&self) -> bool { let (a, b) = self.range(); b - a > 0.05 }
}

/// How freely a style treats time, 0..1.
fn freedom(g: &Genre, f: &Function) -> f32 {
    let a: f32 = match g.name {
        "Classical" => 0.95, "Cinematic" => 0.85, "Ambient" => 0.5, "Country / Folk" => 0.5, "Metal" => 0.6, "Rock" => 0.5, "Jazz" => 0.45, "Blues" => 0.4, "R&B / Soul" => 0.35,
        "Pop" | "Latin" | "Funk / Disco" => 0.35, "Chiptune" | "Reggae" | "Synthwave" => 0.25, _ => 0.14,
    };
    let b = match f.form { FormKind::Song => 1.0, FormKind::Film => 1.3, FormKind::Trailer => 1.2, FormKind::Drift => 0.7, FormKind::Jingle => 0.5, FormKind::Bed => 0.35, FormKind::Dance => 0.25, FormKind::Short => 0.4, FormKind::Loop => 0.3 };
    (a * b).min(1.0)
}

/// Musical meaning of a tempo ratio, when it is one players can feel.
fn ratio_name(q: f32) -> Option<&'static str> {
    [(1.5, "3:2, old triplet quarters become the beat"), (4.0 / 3.0, "4:3, the old dotted eighth becomes the beat"), (0.75, "3:4"), (2.0 / 3.0, "2:3, the old dotted quarter becomes the beat"), (0.5, "half time"), (2.0, "double time")]
        .into_iter().find(|x| (x.0 / q - 1.0f32).abs() < 0.004).map(|x| x.1)
}

pub fn plan(r: &mut Rng, c: &Ctx, st: &Settings, sections: &mut [Section], ending: Ending, total: f64, out: &mut Vec<Formula>) -> TempoMap {
    let base = c.bpm;
    let free = freedom(c.g, c.f) * (0.65 + 0.7 * c.dna.drama);
    // Draw everything first so that changing the plan never disturbs the other choices.
    let u = r.f();
    let (d1, d2, d3) = (r.f(), r.f(), r.f());
    // Big shifts are for music that follows a story; elsewhere the seed only breathes.
    let story = matches!(c.f.form, FormKind::Film | FormKind::Trailer) || matches!(c.g.name, "Classical" | "Cinematic");
    let seeded = if story && u < 0.06 * free { TempoPlan::Dramatic } else if u < if story { 0.4 } else { 0.12 } * free { TempoPlan::Expressive } else if u < 1.9 * free { TempoPlan::Subtle } else { TempoPlan::Steady };
    let plan = if st.tempo == TempoPlan::Auto { seeded } else { st.tempo };
    let n = sections.len();
    let mut q = vec![1.0f32; n];
    let mut told: Vec<String> = vec![];
    let a = match plan { TempoPlan::Subtle => 0.008 + 0.012 * d1, TempoPlan::Expressive => 0.025 + 0.03 * d1, TempoPlan::Dramatic => 0.012 + 0.015 * d1, _ => 0.0 };
    if a > 0.0 {
        let (push, side, drift) = (if d2 < 0.55 { 0.6 } else { -1.2 }, if d3 < 0.5 { 1.5 } else { -1.8 }, a * 0.9 * r.f());
        for (i, s) in sections.iter().enumerate() {
            let k = match s.kind {
                Kind::Chorus | Kind::Drop | Kind::PostChorus => 1.0, Kind::Climax => 1.2, Kind::Solo => 0.9, Kind::PreChorus | Kind::Build => push, Kind::Bridge | Kind::Development => side,
                Kind::Intro => -0.6, Kind::Breakdown | Kind::Interlude => -1.0, Kind::Outro | Kind::Resolution | Kind::Tag => -1.3, _ => 0.0,
            };
            q[i] += a * k + drift * i as f32 / n.max(2) as f32;
        }
        told.push(format!("hook sections run {:.1}% {}{}", a * 100.0, "faster", if push < 0.0 { ", lead-ins hold back" } else { ", lead-ins push" }));
    }
    let mut hard = vec![false; n]; // sections entered without a glide
    let mut ramp: Option<(f32, f32)> = None;
    if plan == TempoPlan::Dramatic && n >= 2 {
        let fits = |x: f32| (48.0..=205.0).contains(&(base * x));
        let hook = sections.iter().rposition(|s| s.kind.is_hook());
        let mid: Vec<usize> = (1..n).filter(|i| matches!(sections[*i].kind, Kind::Bridge | Kind::Development | Kind::Solo | Kind::Breakdown | Kind::Interlude)).collect();
        let mut moves = vec![0, 1, 1, 2, 3];
        r.shuffle(&mut moves);
        moves.dedup();
        let mut done = 0;
        for m in moves {
            if done >= 1 + (d1 > 0.6) as usize { break }
            match m {
                // a slow opening that kicks into tempo
                0 if n >= 3 => {
                    let x = *r.pick(&[0.75, 0.8, 0.85, 2.0 / 3.0]); if !fits(x) { continue }
                    let k = if matches!(sections[0].kind, Kind::Intro | Kind::Interlude) || sections[0].kind == sections[1].kind { 1 } else { 1 + (r.chance(0.3)) as usize };
                    for y in q.iter_mut().take(k) { *y = x } if k < n { hard[k] = r.chance(0.6) }
                    told.push(format!("slow opening at {:.0}% of the tempo", x * 100.0)); done += 1;
                }
                // one contrasting section, usually in a simple ratio
                1 if !mid.is_empty() => {
                    let i = *r.pick(&mid);
                    let opts: Vec<f32> = if base < 100.0 { vec![1.5, 4.0 / 3.0, 1.25, 0.75] } else if base < 140.0 { vec![0.75, 2.0 / 3.0, 1.25, 4.0 / 3.0, 0.8] } else { vec![0.75, 2.0 / 3.0, 0.8, 0.5] };
                    let opts: Vec<f32> = opts.into_iter().filter(|x| fits(*x)).collect(); if opts.is_empty() { continue }
                    let x = *r.pick(&opts);
                    q[i] = x; hard[i] = r.chance(0.7); if i + 1 < n { hard[i + 1] = r.chance(0.5) }
                    told.push(format!("{} at {:.0} BPM{}", sections[i].label.to_lowercase(), base * x, ratio_name(x).map_or(String::new(), |s| format!(" ({s})")))); done += 1;
                }
                // the last hook runs ahead, or broadens
                2 => if let Some(h) = hook {
                    let x = if d2 < 0.6 { *r.pick(&[1.1, 1.15, 1.25]) } else { *r.pick(&[0.85, 0.8, 0.75]) }; if !fits(x) || h == 0 { continue }
                    for y in q.iter_mut().skip(h) { *y = x } hard[h] = r.chance(0.4);
                    told.push(format!("last hook {} to {:.0} BPM", if x > 1.0 { "drives ahead" } else { "broadens" }, base * x)); done += 1;
                },
                3 if n >= 3 && base < 150.0 && c.f.form != FormKind::Drift => {
                    let x = *r.pick(&[1.15, 1.25, 1.4]); if !fits(x) { continue }
                    ramp = Some((0.95, x)); told.push(format!("one long accelerando to {:.0} BPM", base * x)); break;
                }
                _ => {}
            }
        }
    }
    let bb = c.meter.beats();
    let end = sections.last().map_or(0.0, |s| (s.start_bar + s.bars) as f64 * bb);
    let ramp_at = |b: f64| ramp.map_or(1.0, |(x, y)| x as f64 + (y - x) as f64 * (b / end.max(1.0)).clamp(0.0, 1.0));
    let lim = |v: f64| v.clamp(MIN_BPM as f64, MAX_BPM as f64);
    // Start and end tempo of every section; the user's own choice always wins.
    let mut v: Vec<(f64, f64)> = sections.iter().enumerate().map(|(i, s)| match st.section_bpm.get(&i) {
        Some(b) => (lim(*b as f64), lim(*b as f64)),
        None => { let (a, z) = (s.start_bar as f64 * bb, (s.start_bar + s.bars) as f64 * bb); (lim(base as f64 * q[i] as f64 * ramp_at(a)), lim(base as f64 * q[i] as f64 * ramp_at(z))) }
    }).collect();
    if plan == TempoPlan::Steady || plan == TempoPlan::Subtle { for x in &mut v { x.1 = x.0 } }
    for (i, s) in sections.iter_mut().enumerate() { s.bpm = v[i].0 as f32 }
    let mut parts = vec![];
    for (i, s) in sections.iter().enumerate() {
        let (a, z) = (s.start_bar as f64 * bb, (s.start_bar + s.bars) as f64 * bb);
        let next = v.get(i + 1).map(|x| x.0);
        // The last bar leans into the next tempo unless the change is a deliberate cut.
        let glide = st.tempo_glide && next.map_or(false, |x| (x / v[i].1 - 1.0).abs() > 0.003 && !(hard[i + 1] && !st.section_bpm.contains_key(&(i + 1)))) && s.bars > 1;
        if glide { let k = if s.bars >= 8 && (next.unwrap() / v[i].1 - 1.0).abs() > 0.12 { 2.0 } else { 1.0 }; parts.push((a, z - k * bb, v[i].0, v[i].1)); parts.push((z - k * bb, z, v[i].1, next.unwrap())) } else { parts.push((a, z, v[i].0, v[i].1)) }
    }
    // A closing ritardando into the held final chord.
    let last = v.last().map_or(base as f64, |x| x.1);
    let rit = total > end + 0.1 && match plan { TempoPlan::Expressive | TempoPlan::Dramatic => d3 < 0.85, TempoPlan::Subtle => d3 < 0.5, _ => false } && ending != Ending::Sting;
    if rit {
        let slow = last * match plan { TempoPlan::Subtle => 0.88, _ => 0.7 + 0.12 * d2 as f64 };
        if let Some(p) = parts.pop() { let k = (p.1 - bb).max(p.0); parts.push((p.0, k, p.2, p.3)); parts.push((k, p.1, p.3, slow)) }
        parts.push((end, total.max(end + 0.01), slow, slow));
        told.push("ritardando into the final chord".into());
    } else if total > end { parts.push((end, total, last, last)) }
    if !st.section_bpm.is_empty() { told.push(format!("{} section{} set by hand", st.section_bpm.len(), if st.section_bpm.len() == 1 { "" } else { "s" })) }
    let map = if parts.is_empty() { TempoMap::steady(base) } else { TempoMap::new(&parts) };
    if let Some(f) = out.iter_mut().find(|f| f.module == M_FORM) {
        let (lo, hi) = map.range();
        f.detail += &if map.changes() { format!("\nTempo: {:.0}–{:.0} BPM; {}.", lo, hi, told.join("; ")) } else { format!("\nTempo: steady {base:.0} BPM.") };
    }
    map
}

pub type Edits = BTreeMap<usize, f32>;
