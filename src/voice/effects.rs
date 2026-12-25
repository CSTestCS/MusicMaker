//! Effects on the finished vocal. Auto-tune reshapes the pitch curve before the voice is rendered; everything else is a chain of
//! processors behind it, in the order a studio would use.

use super::align::Score;
use crate::audio::{db, fast_floats, fx::{self, Svf}, midi_hz, mix::echo_in_time, Buf, SR};
use crate::compose::{layer::{sections, Place}, profile::Ending, Song};
use crate::rng::Rng;
use crate::theory::{chord_scale, idx_to_pitch};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

macro_rules! effect { ($(#[$d:meta])* $n:ident { $($(#[$c:meta])* $f:ident: $t:ty = $v:expr),* $(,)? }) => {
    $(#[$d])* #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] #[serde(default)]
    pub struct $n { pub on: bool, $($(#[$c])* pub $f: $t),* }
    impl Default for $n { fn default() -> Self { $n { on: false, $($f: $v),* } } }
} }

pub const SNAP_TO: [(&str, &str); 4] = [("Melody", "The written notes. The tune stays exactly as composed"), ("Scale", "The scale of the moment. Slides turn into quick steps, the best-known auto-tune sound"), ("Chromatic", "Every semitone, for the finest steps"), ("Chord", "Only notes of the current chord. This changes the tune")];
pub const CARRIERS: [(&str, &str); 3] = [("Chords", "The voice speaks through the song's chords"), ("Melody", "A synthesizer sings the tune"), ("Drone", "One low note, the classic robot")];
pub const DRIVES: [(&str, &str); 3] = [("Warm", "Soft saturation"), ("Fuzz", "Hard, buzzing distortion"), ("Crushed", "Low resolution, like an old game console")];
pub const MOTIONS: [(&str, &str); 4] = [("Chorus", "A shimmering crowd"), ("Flanger", "A jet-like sweep"), ("Phaser", "A soft, swirling sweep"), ("Tape wobble", "Unsteady pitch, like a worn cassette")];
pub const GATES: [(&str, f64); 4] = [("1/8", 0.5), ("1/16", 0.25), ("Triplets", 1.0 / 3.0), ("3-3-2", 0.0)];
/// Length in quarter notes; zero is a fixed short slap.
pub const ECHOES: [(&str, f32); 6] = [("Slap", 0.0), ("1/16", 0.25), ("1/8", 0.5), ("Dotted 1/8", 0.75), ("1/4", 1.0), ("1/2", 2.0)];
/// Name, decay in seconds, damping, pre-delay in milliseconds.
pub const SPACES: [(&str, f32, f32, f32); 5] = [("Room", 0.55, 6500.0, 4.0), ("Plate", 1.6, 8500.0, 18.0), ("Hall", 3.0, 5500.0, 32.0), ("Cathedral", 6.0, 3800.0, 50.0), ("Reverse", 1.4, 7000.0, 0.0)];

effect!(/// Pulls the sung pitch onto notes.
Tune { amount: f32 = 1.0, /// Milliseconds to reach the note; 0 jumps.
    speed: f32 = 0.0, /// Lets held notes keep their vibrato.
    human: f32 = 0.0, notes: usize = 1 });
effect!(/// A synthesizer that speaks the words.
Vocoder { kind: usize = 0, amount: f32 = 0.8, clarity: f32 = 0.5 });
effect!(/// Compression, de-essing and tone.
Polish { compress: f32 = 0.45, deess: f32 = 0.4, warmth: f32 = 0.3, air: f32 = 0.4 });
effect!(Filter { low: f32 = 300.0, high: f32 = 3400.0, peak: f32 = 0.2 });
effect!(Drive { kind: usize = 0, amount: f32 = 0.4 });
effect!(Motion { kind: usize = 0, speed: f32 = 0.6, depth: f32 = 0.5 });
effect!(/// Chops the voice in time with the song.
Gate { kind: usize = 1, depth: f32 = 0.9 });
effect!(Echo { kind: usize = 3, amount: f32 = 0.35, repeats: f32 = 0.4, /// Only the last word of each line echoes.
    ends: bool = false });
effect!(Space { kind: usize = 1, amount: f32 = 0.35 });

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Effects {
    /// Hear the voice without any of them.
    pub bypass: bool,
    pub place: Place,
    pub tune: Tune, pub vocoder: Vocoder, pub polish: Polish, pub filter: Filter, pub drive: Drive, pub motion: Motion, pub gate: Gate, pub echo: Echo, pub space: Space,
}

impl Effects {
    /// Switches of all effects, in the order of the signal.
    pub fn active(&self) -> [bool; 9] { [self.tune.on, self.vocoder.on, self.polish.on, self.filter.on, self.drive.on, self.motion.on, self.gate.on, self.echo.on, self.space.on] }
    pub fn count(&self) -> usize { self.active().iter().filter(|x| **x).count() }
    /// The part that shapes the singing itself, as opposed to the chain behind it.
    pub fn tuning(&self) -> Option<(&Tune, Place)> { (self.tune.on && !self.bypass && self.tune.amount > 0.0).then_some((&self.tune, self.place)) }
    /// Bring values from a file into their ranges.
    pub fn repair(&mut self) {
        let u = |x: &mut f32| *x = x.clamp(0.0, 1.0);
        for x in [&mut self.tune.amount, &mut self.tune.human, &mut self.vocoder.amount, &mut self.vocoder.clarity, &mut self.polish.compress, &mut self.polish.deess, &mut self.polish.warmth, &mut self.polish.air, &mut self.filter.peak,
            &mut self.drive.amount, &mut self.motion.depth, &mut self.gate.depth, &mut self.echo.amount, &mut self.echo.repeats, &mut self.space.amount] { u(x) }
        self.tune.speed = self.tune.speed.clamp(0.0, 400.0); self.motion.speed = self.motion.speed.clamp(0.05, 8.0);
        self.filter.low = self.filter.low.clamp(20.0, 2000.0); self.filter.high = self.filter.high.clamp(500.0, 18000.0);
        for (k, n) in [(&mut self.tune.notes, SNAP_TO.len()), (&mut self.vocoder.kind, CARRIERS.len()), (&mut self.drive.kind, DRIVES.len()), (&mut self.motion.kind, MOTIONS.len()), (&mut self.gate.kind, GATES.len()), (&mut self.echo.kind, ECHOES.len()), (&mut self.space.kind, SPACES.len())] { *k = (*k).min(n - 1) }
    }
}

/// Ready-made combinations: name, description, settings.
pub fn looks() -> Vec<(&'static str, &'static str, Effects)> {
    let e = Effects::default;
    let polish = |compress, deess, warmth, air| Polish { on: true, compress, deess, warmth, air };
    let tune = |amount, speed, human, notes| Tune { on: true, amount, speed, human, notes };
    let echo = |kind, amount, repeats, ends| Echo { on: true, kind, amount, repeats, ends };
    let space = |kind, amount| Space { on: true, kind, amount };
    let drive = |kind, amount| Drive { on: true, kind, amount };
    let filter = |low, high, peak| Filter { on: true, low, high, peak };
    let motion = |kind, speed, depth| Motion { on: true, kind, speed, depth };
    vec![
        ("None", "The plain voice", e()),
        ("Natural room", "Light polish in a small room", Effects { polish: polish(0.3, 0.3, 0.3, 0.2), space: space(0, 0.3), ..e() }),
        ("Polished pop", "Even, bright and close, with a plate behind it", Effects { tune: tune(0.8, 60.0, 0.6, 0), polish: polish(0.55, 0.45, 0.25, 0.55), echo: echo(2, 0.14, 0.25, false), space: space(1, 0.3), ..e() }),
        ("Smooth auto-tune", "Gliding, clearly tuned but gentle", Effects { tune: tune(1.0, 35.0, 0.35, 1), polish: polish(0.5, 0.4, 0.4, 0.4), echo: echo(3, 0.18, 0.35, false), space: space(1, 0.32), ..e() }),
        ("Hard auto-tune", "Notes snap instantly and slides turn into steps", Effects { tune: tune(1.0, 0.0, 0.0, 1), polish: polish(0.65, 0.5, 0.2, 0.6), space: space(1, 0.2), ..e() }),
        ("Trap lead", "Hard auto-tune with dark echoes after each line", Effects { tune: tune(1.0, 4.0, 0.0, 1), polish: polish(0.7, 0.5, 0.35, 0.5), drive: drive(0, 0.2), echo: echo(3, 0.5, 0.5, true), space: space(2, 0.22), ..e() }),
        ("Robot choir", "The voice speaks through the song's chords", Effects { vocoder: Vocoder { on: true, kind: 0, amount: 0.95, clarity: 0.6 }, polish: polish(0.5, 0.2, 0.2, 0.5), space: space(1, 0.25), ..e() }),
        ("Robot", "One low, mechanical note", Effects { vocoder: Vocoder { on: true, kind: 2, amount: 1.0, clarity: 0.55 }, motion: motion(1, 0.25, 0.35), ..e() }),
        ("Rock grit", "Saturated and pushed forward, with a short slap", Effects { polish: polish(0.7, 0.35, 0.4, 0.35), drive: drive(0, 0.6), echo: echo(0, 0.25, 0.1, false), space: space(0, 0.25), ..e() }),
        ("Eighties", "Chorus and a big plate", Effects { polish: polish(0.45, 0.4, 0.1, 0.6), motion: motion(0, 0.7, 0.55), echo: echo(4, 0.2, 0.35, false), space: space(1, 0.5), ..e() }),
        ("Club chop", "Cut into sixteenths, in time with the beat", Effects { tune: tune(1.0, 10.0, 0.0, 0), polish: polish(0.6, 0.4, 0.0, 0.5), gate: Gate { on: true, kind: 1, depth: 0.95 }, echo: echo(3, 0.3, 0.45, false), space: space(2, 0.3), ..e() }),
        ("Stadium", "Long echoes in a large hall", Effects { polish: polish(0.55, 0.45, 0.2, 0.5), echo: echo(4, 0.32, 0.45, false), space: space(2, 0.5), ..e() }),
        ("Dub echo", "Line endings trail off into the distance", Effects { polish: polish(0.4, 0.3, 0.5, 0.1), echo: echo(3, 0.75, 0.75, true), space: space(1, 0.25), ..e() }),
        ("Cathedral", "Stone walls and a long tail", Effects { polish: polish(0.25, 0.4, 0.2, 0.2), space: space(3, 0.5), ..e() }),
        ("Dream", "Soft movement and swells that arrive before the words", Effects { polish: polish(0.4, 0.5, 0.2, 0.5), motion: motion(0, 0.35, 0.7), echo: echo(4, 0.25, 0.5, false), space: space(4, 0.55), ..e() }),
        ("Lo-fi tape", "Narrow, warm and slightly unsteady", Effects { filter: filter(160.0, 4800.0, 0.1), drive: drive(0, 0.45), motion: motion(3, 0.7, 0.4), space: space(0, 0.3), ..e() }),
        ("Telephone", "A thin line with a little grit", Effects { filter: filter(420.0, 3000.0, 0.4), drive: drive(0, 0.5), ..e() }),
        ("Megaphone", "Loud, harsh and outdoors", Effects { filter: filter(550.0, 4200.0, 0.7), drive: drive(1, 0.6), echo: echo(0, 0.35, 0.2, false), ..e() }),
        ("8-bit", "A voice from an old console", Effects { tune: tune(1.0, 0.0, 0.0, 1), drive: drive(2, 0.5), filter: filter(150.0, 7000.0, 0.0), ..e() }),
    ]
}
/// The combination usually heard in a genre, as an index into `looks`.
pub fn usual(genre: &str) -> usize {
    let n = match genre { "Pop" | "Latin" | "Funk / Disco" => "Polished pop", "Rock" | "Metal" => "Rock grit", "House" | "Drum & Bass" => "Club chop", "Techno" => "Robot choir", "Trance" => "Stadium", "Synthwave" => "Eighties", "Trap" => "Trap lead",
        "Hip-Hop" | "R&B / Soul" => "Smooth auto-tune", "Lo-Fi" => "Lo-fi tape", "Reggae" => "Dub echo", "Classical" | "Cinematic" => "Cathedral", "Ambient" => "Dream", "Chiptune" => "8-bit", _ => "Natural room" };
    looks().iter().position(|l| l.0 == n).unwrap()
}

// ---------------------------------------------------------------- auto-tune

/// Auto-tune prepared for one line: which pitch classes may sound from which moment on.
#[derive(Clone, Debug)]
pub struct Snap { amount: f32, speed: f32, human: f32, melody: bool, sets: Vec<(f32, u16)> }
impl Snap {
    pub fn new(song: &Song, t: &Tune, from: f64, to: f64) -> Snap {
        let sets = if t.notes == 0 { vec![] } else { song.chords.iter().filter(|c| c.start < to + 1.0 && c.start + c.dur > from - 1.0).map(|c| {
            let bit = |p: i32| 1u16 << p.rem_euclid(12);
            let m = match t.notes { 1 => { let s = chord_scale(song.mode, &c.chord); (0..7).fold(0, |m, k| m | bit(c.key + idx_to_pitch(&s, k))) } 3 => (0..12).filter(|p| c.chord.contains(*p)).fold(0, |m, p| m | bit(c.key + p)), _ => 0xfff };
            (song.secs(c.start) as f32, m)
        }).collect() };
        Snap { amount: t.amount, speed: t.speed * 0.001, human: t.human, melody: t.notes == 0, sets }
    }
    pub fn strength(&self) -> f32 { self.amount }
    /// Pull a pitch curve onto the allowed notes. `written` gives the composed note at a time; `hop` is the frame length in seconds.
    pub fn apply(&self, curve: &mut [f32], t0: f32, hop: f32, detune: f32, written: impl Fn(f32) -> f32) {
        let (mut goal, mut fix, mut held, mut i) = (f32::NAN, 0.0f32, 0.0f32, 0usize);
        for (k, p) in curve.iter_mut().enumerate() {
            let t = t0 + k as f32 * hop; let x = *p - detune; let w = written(t);
            let want = if self.melody || self.sets.is_empty() { w } else {
                while i + 1 < self.sets.len() && self.sets[i + 1].0 <= t { i += 1 }
                let mut m = self.sets[i].1; if self.sets[i].1.count_ones() > 5 { m |= 1 << (w.round() as i32).rem_euclid(12) } // the tune's own notes always count, except when only chord notes may sound
                let ok = |n: i32| m >> n.rem_euclid(12) & 1 == 1;
                let near = (0..12).flat_map(|d| [x.round() as i32 - d, x.round() as i32 + d]).filter(|n| ok(*n)).min_by(|a, b| (*a as f32 - x).abs().total_cmp(&(*b as f32 - x).abs())).unwrap_or(w as i32) as f32;
                // Stay on a note until another is clearly closer, or it would chatter between the two.
                if !goal.is_nan() && ok(goal as i32) && (goal - x).abs() < (near - x).abs() + 0.12 { goal } else { near }
            };
            if want != goal { held = 0.0; goal = want } else { held += hop }
            let tau = self.speed + self.human * 0.3 * ((held - 0.12) / 0.25).clamp(0.0, 1.0);
            let a = if tau < 1e-3 { 1.0 } else { 1.0 - (-hop / tau).exp() };
            if k == 0 { fix = goal - x } else { fix += (goal - x - fix) * a }
            *p += self.amount * fix;
        }
    }
}

// ---------------------------------------------------------------- the chain

/// Spans of samples in which the effects apply, one per sung line.
fn spans(song: &Song, sc: &Score, place: Place, n: usize) -> Vec<(usize, usize)> {
    let on = sections(song, place); let at = |t: f64| (t.max(0.0) * SR as f64) as usize;
    let edge: Vec<(f64, f64, bool)> = sc.lines.iter().map(|l| { let e = l.last().unwrap(); (song.onset(l[0].start), song.onset(e.start + e.dur), on[song.section_at(e.start + 0.01)]) }).collect();
    edge.iter().enumerate().filter(|x| x.1.2).map(|(i, e)| {
        // Reach out to the middle of the gap on either side, for early consonants and late breaths.
        let a = if i == 0 { e.0 - 0.6 } else { (edge[i - 1].1 + e.0) * 0.5 }.max(e.0 - 0.6);
        let z = edge.get(i + 1).map_or(e.1 + 0.6, |x| (x.0 + e.1) * 0.5).min(e.1 + 0.6);
        (at(a).min(n), at(z).min(n))
    }).filter(|(a, z)| a < z).collect()
}

pub fn line_in(song: &Song, place: Place, end: f64) -> bool { sections(song, place)[song.section_at(end + 0.01)] }

/// Run the vocal through every effect that is switched on.
pub fn apply(song: &Song, sc: &Score, e: &Effects, mut b: Buf) -> Buf {
    if e.bypass || sc.lines.is_empty() || !e.active()[1..].contains(&true) { return b }
    fast_floats();
    let n = b.len();
    let ext = if song.ending == Ending::Loop { (6.0 * SR) as usize } else { 0 };
    b.l.resize(n + ext, 0.0); b.r.resize(n + ext, 0.0);
    let on = spans(song, sc, e.place, n);
    if on.is_empty() { b.l.truncate(n); b.r.truncate(n); return b }
    // Take out the passages to be treated, with short crossfades.
    let fade = (0.02 * SR) as usize;
    let mut wet = Buf::new(b.len());
    for (a, z) in &on { for k in *a..*z { let g = ((k - a).min(z - 1 - k) as f32 / fade as f32).min(1.0); wet.l[k] = b.l[k] * g; wet.r[k] = b.r[k] * g; b.l[k] -= wet.l[k]; b.r[k] -= wet.r[k] } }
    let was = fx::loudness(&wet);
    if e.vocoder.on { vocode(song, sc, &e.vocoder, &mut wet, &on) }
    if e.polish.on { polish(&e.polish, &mut wet) }
    if e.filter.on { filter(&e.filter, &mut wet) }
    if e.drive.on { drive(&e.drive, &mut wet) }
    if e.motion.on { motion(&e.motion, &mut wet) }
    if e.gate.on { gate(song, &e.gate, &mut wet) }
    // Louder is not better: the treated voice keeps the level it came in with.
    let now = fx::loudness(&wet);
    if was > -65.0 && now > -69.0 { let g = db((was - now).clamp(-30.0, 30.0)); fx::each(&mut wet, |l, r| (l * g, r * g)) }
    let (ech, rev) = rayon::join(|| { fast_floats(); e.echo.on.then(|| echo(song, sc, &e.echo, &wet)) }, || { fast_floats(); e.space.on.then(|| space(&e.space, &wet)) });
    b.add(&wet, 0, 1.0);
    if let Some(x) = &rev { b.add(x, 0, 1.0) }
    if let Some(x) = &ech { b.add(x, 0, 1.0); if e.space.on { b.add(&space(&Space { amount: e.space.amount * 0.6, ..e.space.clone() }, x), 0, 1.0) } }
    // A looping song carries the tail over to its start.
    for k in 0..ext.min(n) { let (l, r) = (b.l[n + k], b.r[n + k]); b.l[k] += l; b.r[k] += r }
    b.l.truncate(n); b.r.truncate(n);
    b
}

/// Channel vocoder: the voice's loudness in 26 bands is imposed on a synthesizer.
fn vocode(song: &Song, sc: &Score, c: &Vocoder, b: &mut Buf, on: &[(usize, usize)]) {
    const BANDS: usize = 26;
    // Carrier notes by time.
    let mut plan: Vec<(f32, Vec<f32>)> = vec![];
    match c.kind {
        0 => for ch in &song.chords {
            let root = 41 + (ch.key + ch.chord.root - 41).rem_euclid(12);
            let mut v = vec![root as f32]; for p in (0..12).filter(|p| ch.chord.contains(*p)) { v.push((53 + (ch.key + p - 53).rem_euclid(12)) as f32) }
            let top = v[1..].iter().cloned().fold(0.0, f32::max); v.push(top + 12.0 * if top < 60.0 { 1.0 } else { 0.0 });
            plan.push((song.secs(ch.start) as f32, v));
        },
        1 => for s in sc.lines.iter().flatten() { let p = (50 + (s.pitch - 50).rem_euclid(12)) as f32; plan.push((song.onset(s.start) as f32, vec![p, p + 12.0])) },
        _ => { let k = song.chords.first().map_or(song.key, |c| c.key); let p = (41 + (k - 41).rem_euclid(12)) as f32; plan.push((0.0, vec![p])) }
    }
    if plan.is_empty() { return }
    let parts: Vec<(usize, Vec<f32>, Vec<f32>)> = on.par_iter().map(|(a, z)| {
        fast_floats();
        let n = z - a; let mut r = Rng::new(*a as u64 + 1);
        let voice: Vec<f32> = (*a..*z).map(|k| 0.5 * (b.l[k] + b.r[k])).collect();
        // Two slightly detuned saws per note, one leaning to each side, plus air for the consonants.
        let (mut cl, mut cr) = (vec![0.0f32; n], vec![0.0f32; n]);
        let mut i = plan.partition_point(|x| x.0 * SR <= *a as f32).saturating_sub(1);
        let mut ph = [0.0f32; 16]; for p in &mut ph { *p = r.f() }
        for k in 0..n {
            while i + 1 < plan.len() && plan[i + 1].0 * SR <= (a + k) as f32 { i += 1 }
            let v = &plan[i].1;
            for (j, p) in v.iter().take(8).enumerate() { for s in 0..2 {
                let dt = midi_hz(p + if s == 0 { -0.07 } else { 0.07 }) / SR; let q = &mut ph[j * 2 + s]; *q += dt; if *q >= 1.0 { *q -= 1.0 }
                let blep = if *q < dt { let x = *q / dt; x + x - x * x - 1.0 } else if *q > 1.0 - dt { let x = (*q - 1.0) / dt; x * x + x + x + 1.0 } else { 0.0 };
                let y = 2.0 * *q - 1.0 - blep; let (g, h) = if s == 0 { (0.8, 0.35) } else { (0.35, 0.8) }; cl[k] += g * y; cr[k] += h * y;
            } }
        }
        let noise: Vec<f32> = (0..n).map(|_| r.gauss()).collect();
        let (mut ol, mut or) = (vec![0.0f32; n], vec![0.0f32; n]);
        for j in 0..BANDS {
            let hz = 110.0 * (9500.0f32 / 110.0).powf(j as f32 / (BANDS - 1) as f32); let q = 5.2;
            let new = || Svf::new(hz, q);
            let (mut m1, mut m2, mut l1, mut l2, mut r1, mut r2, mut env) = (new(), new(), new(), new(), new(), new(), Svf::new(38.0, 0.6));
            let hiss = ((hz - 2500.0) / 4000.0).clamp(0.0, 1.0);
            let e: Vec<f32> = voice.iter().map(|x| env.lp(m2.bp(m1.bp(*x)).abs()).max(0.0)).collect();
            let y: Vec<(f32, f32)> = (0..n).map(|k| { let w = noise[k] * hiss * 0.5; (l2.bp(l1.bp(cl[k] + w)), r2.bp(r1.bp(cr[k] + w))) }).collect();
            // Flatten the synthesizer, so that the voice alone decides the colour.
            let rms = (y.iter().map(|x| x.0 * x.0 + x.1 * x.1).sum::<f32>() / (2 * n) as f32).sqrt().max(0.004);
            for k in 0..n { ol[k] += y[k].0 / rms * e[k]; or[k] += y[k].1 / rms * e[k] }
        }
        let e = |v: &[f32]| v.iter().map(|x| x * x).sum::<f32>();
        let g = (2.0 * e(&voice) / (e(&ol) + e(&or)).max(1e-9)).sqrt();
        let (mut h1, mut h2) = (Svf::new(5500.0, 0.707), Svf::new(5500.0, 0.707)); let cl2 = c.clarity;
        for k in 0..n { let s = h2.hp(h1.hp(voice[k])) * cl2 * 1.4; ol[k] = ol[k] * g + s; or[k] = or[k] * g + s }
        (*a, ol, or)
    }).collect();
    let dry = (1.0 - c.amount).sqrt();
    for (a, l, r) in parts { for k in 0..l.len() { b.l[a + k] = b.l[a + k] * dry + l[k] * c.amount; b.r[a + k] = b.r[a + k] * dry + r[k] * c.amount } }
}

fn polish(c: &Polish, b: &mut Buf) {
    if c.warmth > 0.0 { fx::bell(b, 210.0, 0.8, 5.0 * c.warmth) }
    if c.compress > 0.0 {
        // Two gentle stages sound smoother than one hard one.
        fx::compress(b, -20.0 - 6.0 * c.compress, 1.5 + 2.5 * c.compress, 12.0, 140.0, 0.0);
        fx::compress(b, -16.0 - 6.0 * c.compress, 1.5 + 4.0 * c.compress, 1.5, 60.0, 0.0);
    }
    if c.air > 0.0 { fx::high_shelf(b, 7500.0, 7.0 * c.air); fx::bell(b, 3600.0, 0.8, 1.5 * c.air) }
    if c.deess > 0.0 {
        // Turn the hiss band down whenever it dominates.
        let (mut hl, mut hr) = (Svf::new(5200.0, 0.707), Svf::new(5200.0, 0.707)); let (mut eh, mut ea, mut g) = (0.0f32, 0.0f32, 1.0f32);
        let c1 = (-1.0 / (0.004 * SR)).exp(); let c2 = (-1.0 / (0.012 * SR)).exp(); let lim = 0.85 - 0.6 * c.deess;
        fx::each(b, |l, r| {
            let (x, y) = (hl.hp(l), hr.hp(r));
            eh = eh * c1 + (1.0 - c1) * (x * x + y * y); ea = ea * c1 + (1.0 - c1) * (l * l + r * r);
            let q = (eh / ea.max(1e-9)).sqrt(); let want = if q > lim { (lim / q).powf(1.0 + 1.5 * c.deess) } else { 1.0 };
            g = want + (g - want) * c2; (l - x * (1.0 - g), r - y * (1.0 - g))
        });
    }
}

fn filter(c: &Filter, b: &mut Buf) {
    let hi = c.high.max(c.low * 1.5); let q = 0.707 + 1.6 * c.peak;
    for q in [0.707, q] { let (mut a, mut d, mut e, mut f) = (Svf::new(c.low, q), Svf::new(c.low, q), Svf::new(hi, q), Svf::new(hi, q)); fx::each(b, |l, r| (e.lp(a.hp(l)), f.lp(d.hp(r)))) }
}

fn drive(c: &Drive, b: &mut Buf) {
    let l = fx::loudness(b); if l < -65.0 { return }
    let k = db(-16.0 - l);
    match c.kind {
        2 => {
            let hold = 1.0 + 13.0 * c.amount * c.amount; let steps = 2f32.powf(9.0 - 5.5 * c.amount); let (mut n, mut y) = (0.0f32, (0.0f32, 0.0f32));
            fx::each(b, |l, r| { n += 1.0; if n >= hold { n -= hold; let q = |x: f32| ((x * k).clamp(-1.0, 1.0) * steps).round() / steps; y = (q(l), q(r)) } y });
        }
        _ => {
            let hard = c.kind == 1; let g = k * if hard { 3.0 + 30.0 * c.amount } else { 1.0 + 7.0 * c.amount };
            // Harmonics are made from the middle of the voice, or the hiss would turn to sand.
            let (mut p, mut o, mut s, mut d) = (Svf::new(4500.0, 0.6), Svf::new(4500.0, 0.6), Svf::new(if hard { 5500.0 } else { 9000.0 }, 0.7), Svf::new(if hard { 5500.0 } else { 9000.0 }, 0.7));
            let f = |x: f32| if hard { (x * g + 0.25).clamp(-1.0, 1.0) * 0.8 + 0.2 * (x * g).tanh() - 0.2 } else { (x * g + 0.15).tanh() - 0.149 };
            let mix = if hard { 1.0 } else { 0.35 + 0.5 * c.amount };
            fx::each(b, |l, r| { let (a, z) = (s.lp(f(p.lp(l))), d.lp(f(o.lp(r)))); (l * k * (1.0 - mix) + a * mix, r * k * (1.0 - mix) + z * mix) });
            fx::highpass(b, 70.0);
        }
    }
}

/// A delay line whose length moves. Times in milliseconds.
fn sweep(b: &mut Buf, base: f32, depth: f32, rate: f32, flutter: f32, fb: f32, dry: f32, wet: f32) {
    let n = 4096usize; let ms = 0.001 * SR; let (mut dl, mut dr) = (vec![0.0f32; n], vec![0.0f32; n]); let mut i = 0usize; let (mut p, mut p2) = (0.0f32, 0.0f32);
    let spread = if flutter > 0.0 { 0.0 } else { 0.25 };
    fx::each(b, |l, r| {
        p = (p + rate / SR).fract(); p2 = (p2 + 6.3 / SR).fract();
        let rd = |d: &[f32], ph: f32| { let del = ((base + depth * (0.5 + 0.5 * (TAU * (p + ph)).sin()) + flutter * (TAU * p2).sin()) * ms).clamp(1.0, n as f32 - 3.0); let q = (i + n) as f32 - del; let k = q as usize; let x = q - k as f32; d[k % n] * (1.0 - x) + d[(k + 1) % n] * x };
        let (x, y) = (rd(&dl, 0.0), rd(&dr, spread));
        dl[i % n] = l + fb * x; dr[i % n] = r + fb * y; i = (i + 1) % n;
        (l * dry + x * wet, r * dry + y * wet)
    });
}

fn motion(c: &Motion, b: &mut Buf) {
    let d = c.depth;
    match c.kind {
        0 => { let mut two = b.clone(); sweep(b, 9.0, 1.0 + 5.0 * d, c.speed, 0.0, 0.0, 1.0 - 0.25 * d, 0.25 + 0.5 * d); sweep(&mut two, 15.0, 1.0 + 6.0 * d, c.speed * 1.31, 0.0, 0.0, 0.0, 0.5 * d); std::mem::swap(&mut two.l, &mut two.r); b.add(&two, 0, 1.0) }
        1 => sweep(b, 0.4, 0.5 + 4.5 * d, c.speed, 0.0, 0.35 + 0.4 * d, 0.7, 0.7),
        3 => sweep(b, 2.0, 7.0 * d / c.speed.max(0.4), c.speed, 0.07 * d, 0.0, 0.0, 1.0),
        _ => {
            let mut z = [[0.0f32; 6]; 2]; let mut last = [0.0f32; 2]; let mut p = 0.0f32; let mut a = [0.0f32; 2]; let mut i = 0usize;
            fx::each(b, |l, r| {
                p = (p + c.speed / SR).fract();
                if i % 16 == 0 { for (s, a) in a.iter_mut().enumerate() { let hz = 350.0 * 9.0f32.powf(0.5 + 0.5 * (TAU * (p + 0.2 * s as f32)).sin()); let t = (std::f32::consts::PI * hz / SR).tan(); *a = (t - 1.0) / (t + 1.0) } } i += 1;
                let mut run = |x: f32, s: usize| { let mut y = x + 0.45 * d * last[s]; for m in &mut z[s] { let v = y - a[s] * *m; y = a[s] * v + *m; *m = v } last[s] = y; x * (1.0 - 0.5 * d) + y * 0.5 * d.sqrt() };
                (run(l, 0), run(r, 1))
            });
        }
    }
}

fn gate(song: &Song, c: &Gate, b: &mut Buf) {
    let step = GATES[c.kind].1; let k = 1.0 - (-1.0 / (0.003 * SR)).exp(); let mut g = 1.0f32; let n = b.len(); let block = 128usize;
    for a in (0..n).step_by(block) {
        let (p, q) = (song.beat(a as f64 / SR as f64), song.beat((a + block) as f64 / SR as f64));
        for i in a..(a + block).min(n) {
            let beat = p + (q - p) * (i - a) as f64 / block as f64;
            // Three, three and two sixteenths against the half bar.
            let x = if step > 0.0 { (beat / step).rem_euclid(1.0) } else { let y = beat.rem_euclid(2.0); if y < 0.75 { y / 0.75 } else if y < 1.5 { (y - 0.75) / 0.75 } else { (y - 1.5) / 0.5 } };
            let want = if x < 0.55 { 1.0 } else { 1.0 - c.depth }; g += (want - g) * k; b.l[i] *= g; b.r[i] *= g;
        }
    }
}

fn echo(song: &Song, sc: &Score, c: &Echo, b: &Buf) -> Buf {
    let mut send = Buf::new(b.len());
    if c.ends {
        for l in &sc.lines {
            let Some(s) = l.iter().rev().find(|s| s.syl.is_some()) else { continue }; let e = l.last().unwrap();
            let at = |t: f64| ((t.max(0.0) * SR as f64) as usize).min(b.len()); let (a, z) = (at(song.onset(s.start) - 0.04), at(song.onset(e.start + e.dur) + 0.3)); let f = 0.02 * SR;
            for k in a..z { let g = ((k - a).min(z - k) as f32 / f).min(1.0); send.l[k] = b.l[k] * g; send.r[k] = b.r[k] * g }
        }
    } else { send = b.clone() }
    let len = ECHOES[c.kind].1; let fb = 0.85 * c.repeats;
    let mut out = if len == 0.0 { fx::delay(&send, 0.095, fb) } else { echo_in_time(song, &send, |bpm| 60.0 / bpm * len, fb) };
    let g = 1.1 * c.amount; let slap = len == 0.0;
    fx::each(&mut out, |l, r| if slap { let m = (l + r) * g * 0.8; (m, m) } else { (l * g, r * g) });
    out
}

fn space(c: &Space, b: &Buf) -> Buf {
    let (_, secs, damp, pre) = SPACES[c.kind]; let back = c.kind == 4;
    let mut i = b.clone(); fx::highpass(&mut i, 200.0);
    if back { i.l.reverse(); i.r.reverse() }
    let mut w = fx::reverb(&i, secs, damp, pre);
    if back { w.l.reverse(); w.r.reverse() }
    let g = c.amount * [0.75, 0.6, 0.5, 0.42, 0.65][c.kind]; fx::each(&mut w, |l, r| (l * g, r * g)); w
}
