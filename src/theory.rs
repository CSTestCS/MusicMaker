//! Music theory primitives: modes, chords, harmonic function, metre and voice leading.

use serde::{Deserialize, Serialize};

pub const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Mode {
    Ionian,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Aeolian,
    HarmonicMinor,
    MelodicMinor,
    PhrygianDominant,
}
pub const ALL_MODES: [Mode; 9] = [
    Mode::Ionian, Mode::Dorian, Mode::Phrygian, Mode::Lydian, Mode::Mixolydian, Mode::Aeolian,
    Mode::HarmonicMinor, Mode::MelodicMinor, Mode::PhrygianDominant,
];

impl Mode {
    pub fn scale(self) -> [i32; 7] {
        match self {
            Mode::Ionian => [0, 2, 4, 5, 7, 9, 11],
            Mode::Dorian => [0, 2, 3, 5, 7, 9, 10],
            Mode::Phrygian => [0, 1, 3, 5, 7, 8, 10],
            Mode::Lydian => [0, 2, 4, 6, 7, 9, 11],
            Mode::Mixolydian => [0, 2, 4, 5, 7, 9, 10],
            Mode::Aeolian => [0, 2, 3, 5, 7, 8, 10],
            Mode::HarmonicMinor => [0, 2, 3, 5, 7, 8, 11],
            Mode::MelodicMinor => [0, 2, 3, 5, 7, 9, 11],
            Mode::PhrygianDominant => [0, 1, 4, 5, 7, 8, 10],
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Mode::Ionian => "major (Ionian)",
            Mode::Dorian => "Dorian",
            Mode::Phrygian => "Phrygian",
            Mode::Lydian => "Lydian",
            Mode::Mixolydian => "Mixolydian",
            Mode::Aeolian => "natural minor (Aeolian)",
            Mode::HarmonicMinor => "harmonic minor",
            Mode::MelodicMinor => "melodic minor",
            Mode::PhrygianDominant => "Phrygian dominant",
        }
    }
    pub fn is_minor(self) -> bool {
        self.scale()[2] == 3
    }
    /// Scale degree (0-based) that gives the mode its colour, if it is not plain major/minor.
    pub fn colour_degree(self) -> Option<usize> {
        match self {
            Mode::Dorian => Some(3),
            Mode::Phrygian | Mode::PhrygianDominant => Some(1),
            Mode::Lydian => Some(1),
            Mode::Mixolydian => Some(6),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Qual {
    Maj, Min, Dim, Aug, Sus2, Sus4, Power,
    Maj7, Min7, Dom7, HalfDim, Dim7, MinMaj7, Six, Min6,
    Add9, MinAdd9, Maj9, Min9, Dom9, Min11, Dom13, Dom7b9, Dom7s9, Dom7sus, Maj7s11, Aug7,
}
use Qual::*;

impl Qual {
    pub fn intervals(self) -> &'static [i32] {
        match self {
            Maj => &[0, 4, 7], Min => &[0, 3, 7], Dim => &[0, 3, 6], Aug => &[0, 4, 8],
            Sus2 => &[0, 2, 7], Sus4 => &[0, 5, 7], Power => &[0, 7],
            Maj7 => &[0, 4, 7, 11], Min7 => &[0, 3, 7, 10], Dom7 => &[0, 4, 7, 10],
            HalfDim => &[0, 3, 6, 10], Dim7 => &[0, 3, 6, 9], MinMaj7 => &[0, 3, 7, 11],
            Six => &[0, 4, 7, 9], Min6 => &[0, 3, 7, 9],
            Add9 => &[0, 4, 7, 14], MinAdd9 => &[0, 3, 7, 14],
            Maj9 => &[0, 4, 7, 11, 14], Min9 => &[0, 3, 7, 10, 14], Dom9 => &[0, 4, 7, 10, 14],
            Min11 => &[0, 3, 7, 10, 14, 17], Dom13 => &[0, 4, 7, 10, 14, 21],
            Dom7b9 => &[0, 4, 7, 10, 13], Dom7s9 => &[0, 4, 7, 10, 15], Dom7sus => &[0, 5, 7, 10],
            Maj7s11 => &[0, 4, 7, 11, 18], Aug7 => &[0, 4, 8, 10],
        }
    }
    pub fn suffix(self) -> &'static str {
        match self {
            Maj => "", Min => "m", Dim => "°", Aug => "+", Sus2 => "sus2", Sus4 => "sus4", Power => "5",
            Maj7 => "maj7", Min7 => "m7", Dom7 => "7", HalfDim => "m7b5", Dim7 => "°7", MinMaj7 => "m(maj7)",
            Six => "6", Min6 => "m6", Add9 => "add9", MinAdd9 => "m(add9)", Maj9 => "maj9", Min9 => "m9",
            Dom9 => "9", Min11 => "m11", Dom13 => "13", Dom7b9 => "7b9", Dom7s9 => "7#9", Dom7sus => "7sus4",
            Maj7s11 => "maj7#11", Aug7 => "7#5",
        }
    }
    pub fn is_minor(self) -> bool {
        self.intervals().contains(&3)
    }
    pub fn is_dominant(self) -> bool {
        matches!(self, Dom7 | Dom9 | Dom13 | Dom7b9 | Dom7s9 | Dom7sus | Aug7)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Func {
    Tonic,
    Predominant,
    Dominant,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chord {
    /// Semitones above the tonic, 0..12.
    pub root: i32,
    pub qual: Qual,
    /// Bass note, semitones above the tonic (differs from the root for inversions and pedals).
    pub bass: i32,
    pub func: Func,
    pub roman: String,
}

impl Chord {
    pub fn new(root: i32, qual: Qual, func: Func, roman: impl Into<String>) -> Self {
        let r = root.rem_euclid(12);
        Chord { root: r, qual, bass: r, func, roman: roman.into() }
    }
    pub fn pcs(&self) -> Vec<i32> {
        self.qual.intervals().iter().map(|i| (self.root + i).rem_euclid(12)).collect()
    }
    pub fn contains(&self, pc_from_tonic: i32) -> bool {
        let p = pc_from_tonic.rem_euclid(12);
        self.qual.intervals().iter().any(|i| (self.root + i).rem_euclid(12) == p)
    }
    pub fn symbol(&self, key: i32) -> String {
        let r = NOTE_NAMES[(self.root + key).rem_euclid(12) as usize];
        if self.bass != self.root {
            format!("{r}{}/{}", self.qual.suffix(), NOTE_NAMES[(self.bass + key).rem_euclid(12) as usize])
        } else {
            format!("{r}{}", self.qual.suffix())
        }
    }
}

pub fn degree_func(mode: Mode, deg: usize) -> Func {
    match deg % 7 {
        0 | 2 | 5 => Func::Tonic,
        3 => Func::Predominant,
        1 => if mode.scale()[1] == 1 { Func::Dominant } else { Func::Predominant },
        _ => Func::Dominant,
    }
}

const ROMAN: [&str; 7] = ["I", "II", "III", "IV", "V", "VI", "VII"];

pub fn roman(deg: usize, acc: i32, q: Qual) -> String {
    let base = ROMAN[deg % 7];
    let lower = q.is_minor();
    let b = if lower { base.to_lowercase() } else { base.to_string() };
    let a = match acc { -1 => "b", 1 => "#", _ => "" };
    let s = match q {
        Maj | Min => "", Min7 | Dom7 => "7", Min9 | Dom9 => "9", Min11 => "11", MinAdd9 | Add9 => "add9", Min6 => "6",
        HalfDim => "ø7", MinMaj7 => "(maj7)",
        o => o.suffix(),
    };
    format!("{a}{b}{s}")
}

/// Diatonic chord built by stacking thirds on a scale degree. `ext`: 0 triad, 1 seventh, 2 ninth.
pub fn diatonic(mode: Mode, deg: usize, ext: u8) -> Chord {
    let s = mode.scale();
    let at = |k: usize| s[(deg + k) % 7] + 12 * ((deg + k) / 7) as i32 - s[deg];
    let (t, f, v, n) = (at(2), at(4), at(6), at(8));
    let tri = match (t, f) {
        (4, 7) => Maj, (3, 7) => Min, (3, 6) => Dim, (4, 8) => Aug,
        _ => Maj,
    };
    let q = if ext == 0 { tri } else {
        match (tri, v) {
            (Maj, 11) => if ext > 1 && n == 14 { Maj9 } else { Maj7 },
            (Maj, 10) => if ext > 1 && n == 14 { Dom9 } else if ext > 1 && n == 13 { Dom7b9 } else { Dom7 },
            (Min, 10) => if ext > 1 && n == 14 { Min9 } else { Min7 },
            (Min, _) => MinMaj7,
            (Dim, 10) => HalfDim,
            (Dim, _) => Dim7,
            (Aug, _) => Aug,
            _ => tri,
        }
    };
    Chord::new(s[deg], q, degree_func(mode, deg), roman(deg, 0, q))
}

/// Seven-note scale that fits a chord: the home scale with any clashing degree bent to the chord tone.
pub fn chord_scale(mode: Mode, c: &Chord) -> [i32; 7] {
    let mut s = mode.scale();
    for pc in c.pcs() {
        if s.iter().any(|x| x % 12 == pc) {
            continue;
        }
        // bend the closest degree that is not itself a chord tone
        let mut best = None;
        for (i, x) in s.iter().enumerate() {
            let d = ((x - pc + 18).rem_euclid(12) - 6).abs();
            if !c.contains(*x) && best.map_or(true, |(bd, _)| d < bd) {
                best = Some((d, i));
            }
        }
        if let Some((d, i)) = best {
            if d <= 2 {
                let delta = (pc - s[i] + 18).rem_euclid(12) - 6;
                s[i] += delta;
            }
        }
    }
    s
}

/// Pitch (relative to a tonic at 0) of a diatonic index that may span octaves.
pub fn idx_to_pitch(scale: &[i32; 7], idx: i32) -> i32 {
    scale[idx.rem_euclid(7) as usize] + 12 * idx.div_euclid(7)
}

// ---------------------------------------------------------------- metre

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Meter {
    M44,
    M34,
    M68,
    M54,
    M78,
}

impl Meter {
    /// Bar length in sixteenth-note steps.
    pub fn steps(self) -> usize {
        match self { Meter::M44 => 16, Meter::M34 | Meter::M68 => 12, Meter::M54 => 20, Meter::M78 => 14 }
    }
    /// How the bar divides into beats (in steps).
    pub fn groups(self) -> &'static [usize] {
        match self {
            Meter::M44 => &[4, 4, 4, 4],
            Meter::M34 => &[4, 4, 4],
            Meter::M68 => &[6, 6],
            Meter::M54 => &[4, 4, 4, 4, 4],
            Meter::M78 => &[4, 4, 6],
        }
    }
    pub fn beats(self) -> f64 {
        self.steps() as f64 / 4.0
    }
    pub fn name(self) -> &'static str {
        match self { Meter::M44 => "4/4", Meter::M34 => "3/4", Meter::M68 => "6/8", Meter::M54 => "5/4", Meter::M78 => "7/8" }
    }
    /// Metrical weight of each step (Lerdahl & Jackendoff style grid), 0..1.
    pub fn weights(self) -> &'static [f32] {
        static W: std::sync::OnceLock<Vec<(Meter, Vec<f32>)>> = std::sync::OnceLock::new();
        let all = W.get_or_init(|| [Meter::M44, Meter::M34, Meter::M68, Meter::M54, Meter::M78].map(|m| (m, m.make_weights())).into());
        &all.iter().find(|x| x.0 == self).unwrap().1
    }
    fn make_weights(self) -> Vec<f32> {
        let n = self.steps();
        let mut w = vec![0.12f32; n];
        let mut p = 0;
        for (gi, g) in self.groups().iter().enumerate() {
            for k in 0..*g {
                w[p + k] = if k == 0 {
                    0.66
                } else if *g == 6 {
                    if k % 2 == 0 { 0.36 } else { 0.1 }
                } else if k == g / 2 {
                    0.36
                } else {
                    0.12
                };
            }
            if gi == 0 {
                w[p] = 1.0;
            }
            p += g;
        }
        match self {
            Meter::M44 => w[8] = 0.82,
            Meter::M54 => w[12] = 0.82,
            Meter::M68 => w[6] = 0.82,
            Meter::M78 => w[8] = 0.8,
            _ => {}
        }
        w
    }
}

/// Euclidean rhythm (Bjorklund): `k` onsets spread as evenly as possible over `n` steps.
pub fn euclid(k: usize, n: usize, rot: usize) -> Vec<bool> {
    (0..n).map(|i| { let j = (i + rot) % n; (j * k) % n < k }).collect()
}

// ---------------------------------------------------------------- voice leading

/// Candidate voicings of a chord within [lo, hi] (absolute MIDI), 3-5 voices.
fn voicings(c: &Chord, key: i32, lo: i32, hi: i32, voices: usize) -> Vec<Vec<i32>> {
    let iv = c.qual.intervals();
    // Rich chords drop the least informative tones first: the fifth, then the root (the bass has it).
    let mut tones: Vec<i32> = iv.to_vec();
    if tones.len() > voices {
        tones.retain(|t| *t != 7);
    }
    if tones.len() > voices {
        tones.retain(|t| *t != 0);
    }
    tones.truncate(voices.max(3));
    let mut pcs: Vec<i32> = tones.iter().map(|t| (c.root + key + t).rem_euclid(12)).collect();
    if pcs.len() < 3 {
        pcs.push((c.root + key).rem_euclid(12));
    }
    let n = pcs.len();
    let mut out = Vec::new();
    let mut order: Vec<i32> = pcs.clone();
    order.sort();
    for inv in 0..n {
        let start = order[inv];
        let mut base = start + 12 * ((lo - start + 11).div_euclid(12));
        while base <= hi {
            let mut v = vec![base];
            for k in 1..n {
                let pc = order[(inv + k) % n];
                let last = *v.last().unwrap();
                let mut p = pc + 12 * ((last - pc).div_euclid(12));
                while p <= last {
                    p += 12;
                }
                v.push(p);
            }
            let mut push = |mut x: Vec<i32>| {
                x.sort();
                if *x.last().unwrap() <= hi && x[0] >= lo {
                    out.push(x);
                }
            };
            push(v.clone());
            if n >= 4 {
                // drop-2: second voice from the top falls an octave for an open sound
                let mut d = v.clone();
                d[n - 2] -= 12;
                push(d);
            } else {
                let mut o = v.clone();
                o[1] += 12;
                push(o);
            }
            base += 12;
        }
    }
    out
}

fn lead_cost(a: &[i32], b: &[i32], strict: bool) -> f32 {
    let mut cost = 0.0;
    for x in b {
        let d = a.iter().map(|y| (x - y).abs()).min().unwrap_or(0) as f32;
        cost += d + if d > 4.0 { d - 4.0 } else { 0.0 };
    }
    cost += 0.8 * (a.last().unwrap() - b.last().unwrap()).abs() as f32;
    if strict && a.len() == b.len() {
        for i in 0..a.len() {
            for j in i + 1..a.len() {
                let (p, q) = ((a[j] - a[i]) % 12, (b[j] - b[i]) % 12);
                if a[i] != b[i] && p == q && (p == 7 || p == 0) {
                    cost += 5.0; // parallel fifths / octaves
                }
            }
        }
    }
    cost
}

/// Smoothest path through a chord sequence (Viterbi over all voicings).
pub fn voice_lead(chords: &[Chord], keys: &[i32], centre: i32, voices: usize, strict: bool) -> Vec<Vec<i32>> {
    if chords.is_empty() {
        return vec![];
    }
    let cands: Vec<Vec<Vec<i32>>> = chords.iter().zip(keys).map(|(c, k)| {
        let v = voicings(c, *k, centre - 13, centre + 15, voices);
        if v.is_empty() { vec![c.pcs().iter().map(|p| p + k + 60).collect()] } else { v }
    }).collect();
    let own = |v: &Vec<i32>| {
        let mean = v.iter().sum::<i32>() as f32 / v.len() as f32;
        let mut c = (mean - centre as f32).abs() * 0.7;
        for w in v.windows(2) {
            if w[1] - w[0] < 3 && w[0] < 55 { c += 6.0 } // muddy low clusters
            if w[1] - w[0] > 12 { c += 3.0 }
            if w[1] - w[0] == 1 { c += 1.5 }
        }
        c
    };
    let mut score: Vec<Vec<(f32, usize)>> = vec![cands[0].iter().map(|v| (own(v), 0)).collect()];
    for i in 1..cands.len() {
        let row = cands[i].iter().map(|v| {
            let (mut b, mut bi) = (f32::MAX, 0);
            for (j, p) in cands[i - 1].iter().enumerate() {
                let c = score[i - 1][j].0 + lead_cost(p, v, strict);
                if c < b { b = c; bi = j; }
            }
            (b + own(v), bi)
        }).collect();
        score.push(row);
    }
    let last = score.len() - 1;
    let mut j = (0..score[last].len()).min_by(|a, b| score[last][*a].0.total_cmp(&score[last][*b].0)).unwrap();
    let mut out = vec![vec![]; chords.len()];
    for i in (0..=last).rev() {
        out[i] = cands[i][j].clone();
        j = score[i][j].1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diatonic_chords_of_major() {
        let q: Vec<_> = (0..7).map(|d| diatonic(Mode::Ionian, d, 0).roman).collect();
        assert_eq!(q, ["I", "ii", "iii", "IV", "V", "vi", "vii°"]);
        assert_eq!(diatonic(Mode::Ionian, 4, 1).qual, Dom7);
        assert_eq!(diatonic(Mode::Ionian, 6, 1).qual, HalfDim);
        assert_eq!(diatonic(Mode::HarmonicMinor, 4, 1).qual, Dom7);
    }
    #[test]
    fn tresillo_is_euclidean() {
        let s: String = euclid(3, 8, 0).iter().map(|b| if *b { 'x' } else { '.' }).collect();
        assert_eq!(s, "x..x..x.");
    }
    #[test]
    fn secondary_dominant_bends_the_scale() {
        let c = Chord::new(2, Dom7, Func::Predominant, "V7/V"); // D7 in C: F becomes F#
        assert_eq!(chord_scale(Mode::Ionian, &c), [0, 2, 4, 6, 7, 9, 11]);
    }
    #[test]
    fn voice_leading_is_smooth() {
        let cs: Vec<_> = [0usize, 5, 3, 4, 0].iter().map(|d| diatonic(Mode::Ionian, *d, 0)).collect();
        let v = voice_lead(&cs, &[0; 5], 64, 4, true);
        for w in v.windows(2) {
            assert!((w[0].last().unwrap() - w[1].last().unwrap()).abs() <= 5);
        }
    }
}
