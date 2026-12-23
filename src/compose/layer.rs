//! Extra layers: parts the user stacks on top of the eight generated roles.

use super::*;

/// What an added layer plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Part { Double(Role), Harmony, Drone, Ostinato, Stabs, Runs, Line, Beat }
impl Part {
    pub const ALL: [Part; 15] = [Part::Harmony, Part::Line, Part::Ostinato, Part::Runs, Part::Stabs, Part::Drone, Part::Beat,
        Part::Double(Role::Lead), Part::Double(Role::Counter), Part::Double(Role::Chords), Part::Double(Role::Pad), Part::Double(Role::Arp), Part::Double(Role::Bass), Part::Double(Role::Drums), Part::Double(Role::Perc)];
    pub fn name(self) -> String {
        match self {
            Part::Double(r) => format!("Double the {}", match r { Role::Lead => "lead melody", Role::Counter => "counter-melody", Role::Chords => "chords", Role::Pad => "pad", Role::Arp => "arpeggio", Role::Bass => "bass", Role::Drums => "drums", Role::Perc => "percussion" }),
            Part::Harmony => "Harmony under the melody".into(), Part::Drone => "Drone".into(), Part::Ostinato => "Ostinato".into(), Part::Stabs => "Chord accents".into(), Part::Runs => "Second arpeggio".into(), Part::Line => "Long inner line".into(), Part::Beat => "Extra percussion".into(),
        }
    }
    pub fn blurb(self) -> &'static str {
        match self {
            Part::Double(_) => "The same notes on another instrument", Part::Harmony => "Thirds and sixths below the tune, fitted to each chord", Part::Drone => "Tonic and fifth held through each section",
            Part::Ostinato => "A short figure repeated all the way, bending to the chords", Part::Stabs => "Short chords on the strongest accents of the groove", Part::Runs => "Broken chords in a different order and speed",
            Part::Line => "One slow voice moving by step through the harmony", Part::Beat => "A new rhythm interlocking with the drums",
        }
    }
    /// The role whose balance, instrument list and effects suit this part.
    pub fn role(self) -> Role {
        match self { Part::Double(r) => r, Part::Harmony | Part::Line => Role::Counter, Part::Drone => Role::Pad, Part::Ostinato | Part::Runs => Role::Arp, Part::Stabs => Role::Chords, Part::Beat => Role::Perc }
    }
}

/// Where an added layer plays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Place { #[default] Everywhere, Hooks, Between, Loud, Quiet, SecondHalf, LastHook }
impl Place {
    pub const ALL: [Place; 7] = [Place::Everywhere, Place::Hooks, Place::Between, Place::Loud, Place::Quiet, Place::SecondHalf, Place::LastHook];
    pub fn name(self) -> &'static str { match self { Place::Everywhere => "Whole song", Place::Hooks => "Choruses and drops", Place::Between => "Between choruses", Place::Loud => "Loud sections", Place::Quiet => "Quiet sections", Place::SecondHalf => "Second half", Place::LastHook => "From the last chorus" } }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer { pub part: Part, #[serde(default)] pub octave: i32, #[serde(default)] pub place: Place, #[serde(default)] pub roll: u32 }

/// Sections in which the layer sounds.
pub fn sections(song: &Song, p: Place) -> Vec<bool> {
    let n = song.sections.len();
    let mean = song.sections.iter().map(|s| s.energy).sum::<f32>() / n.max(1) as f32;
    let last = song.sections.iter().rposition(|s| s.kind.is_hook()).unwrap_or(n.saturating_sub(1));
    let total: usize = song.sections.iter().map(|s| s.bars).sum();
    song.sections.iter().enumerate().map(|(i, s)| match p {
        Place::Everywhere => true, Place::Hooks => s.kind.is_hook(), Place::Between => !s.kind.is_hook(), Place::Loud => s.energy >= mean, Place::Quiet => s.energy < mean,
        Place::SecondHalf => s.start_bar * 2 >= total, Place::LastHook => i >= last,
    }).collect()
}

pub fn notes(song: &Song, l: &Layer) -> Vec<Note> {
    let on = sections(song, l.place);
    let bb = song.bar_beats();
    let spb = song.meter.steps();
    let mut r = Rng::stream(song.master, &format!("layer {:?}", l.part), l.roll);
    let w = song.meter.weights();
    let mut out: Vec<Note> = vec![];
    let end = song.sections.last().map_or(0.0, |s| (s.start_bar + s.bars) as f64 * bb);
    match l.part {
        Part::Double(role) => out = song.tracks[ROLES.iter().position(|x| *x == role).unwrap()].clone(),
        Part::Harmony => {
            // Third below by default; a sixth where that fits the chord better.
            let wide = r.chance(0.35);
            let mut last: Option<i32> = None;
            for n in &song.tracks[0] {
                let ch = song.chord_at(n.start); let sc = chord_scale(song.mode, &ch.chord);
                let strong = n.dur >= 0.75 || w[(n.start * 4.0).round() as usize % spb] >= 0.6;
                let want = n.pitch - if wide { 9 } else { 4 };
                let p = (n.pitch - 10..=n.pitch - 2).filter(|p| sc.contains(&(p - ch.key).rem_euclid(12)))
                    .min_by_key(|p| { let d = n.pitch - p; (p - want).abs() * 3 + if strong && !ch.chord.contains(p - ch.key) { 16 } else { 0 } + if matches!(d, 2 | 6 | 10) { 8 } else if matches!(d, 5 | 7) { 3 } else { 0 } + last.map_or(0, |l| (p - l).abs()) });
                if let Some(p) = p { out.push(Note { pitch: p, vel: n.vel * 0.85, slide: 0, ..*n }); last = Some(p) }
            }
        }
        Part::Drone => for (i, s) in song.sections.iter().enumerate() {
            let k = song.chord_at(s.start_bar as f64 * bb).key;
            let mut bar = 0;
            while bar < s.bars { let len = (s.bars - bar).min(4); for (iv, v) in [(48, 0.6), (55, 0.45)] {
                let at = (s.start_bar + bar) as f64 * bb;
                // The fifth gives way where the harmony contradicts it.
                if iv == 55 && song.chords.iter().any(|c| c.section == i && c.start < at + len as f64 * bb && c.start + c.dur > at && (c.chord.contains(6) || c.chord.contains(8))) { continue }
                out.push(Note::new(at, len as f64 * bb * 0.99, k + iv, v * (0.6 + 0.4 * s.energy)));
            } bar += len }
        },
        Part::Ostinato | Part::Runs => {
            let fast = l.part == Part::Runs;
            let step = if fast { *r.pick(&[1usize, 2, 3]) } else { *r.pick(&[2usize, 2, 1]) };
            let len = if fast { *r.pick(&[3usize, 4, 5, 6, 8]) } else { spb / step };
            let mut idx: Vec<i32> = vec![r.int(0, 3)];
            while idx.len() < len { let d = *r.pick(&[-2, -1, -1, 0, 1, 1, 2, 3]); let x = idx.last().unwrap() + d; idx.push(if (-2..=6).contains(&x) { x } else { r.int(0, 3) }) }
            let k = if fast { len } else { (len / 2 + r.below(len / 3 + 1)).min(len) };
            let mask = if fast { vec![true; len] } else { euclid(k, len, 0) };
            let mut q = 0;
            let total = (end * 4.0).round() as usize;
            for st in (0..total).step_by(step) {
                if !fast && st % spb == 0 { q = 0 }
                let j = q % len; q += 1;
                if !mask[j] { continue }
                let t = st as f64 / 4.0; let ch = song.chord_at(t); let s = &song.sections[song.section_at(t)];
                let m = ch.voicing.len() as i32; let i = idx[j];
                let p = ch.voicing[i.rem_euclid(m) as usize] + 12 * i.div_euclid(m) + if fast { 12 } else { 0 };
                let hold = if fast { 1 } else { (1..=len - j).find(|d| j + d >= len || mask[j + d]).unwrap_or(1) };
                out.push(Note::new(t, (hold * step) as f64 / 4.0 * 0.9, p, (0.42 + 0.3 * w[st % spb]) * (0.6 + 0.4 * s.energy)));
            }
        }
        Part::Stabs => {
            let k = r.int(2, 5) as usize;
            let mut rank: Vec<usize> = (0..spb * 2).filter(|s| s % 2 == 0).collect();
            let kick = |s: usize| song.tracks[6].iter().filter(|n| n.pitch == 36 && ((n.start * 4.0).round() as usize) % (spb * 2) == s).count() as f32;
            let top = rank.iter().map(|s| kick(*s)).fold(1.0, f32::max);
            let sc: Vec<f32> = (0..spb * 2).map(|s| w[s % spb] * 0.4 + 0.4 * kick(s) / top + 0.7 * r.f()).collect();
            rank.sort_by(|a, b| sc[*b].total_cmp(&sc[*a]));
            let hits = &rank[..k];
            for st in 0..(end * 4.0).round() as usize {
                if !hits.contains(&(st % (spb * 2))) { continue }
                let t = st as f64 / 4.0; let ch = song.chord_at(t); let s = &song.sections[song.section_at(t)];
                for p in &ch.voicing { out.push(Note::new(t, 0.3, *p, 0.6 + 0.3 * s.energy)) }
            }
        }
        Part::Line => {
            let mut prev = r.int(55, 67);
            for c in song.chords.iter().filter(|c| c.start < end - 1e-6) {
                let lead = song.tracks[0].iter().rev().find(|n| n.start <= c.start + 0.1).map(|n| n.pitch);
                let p = (50..=74).filter(|p| c.chord.contains(p - c.key)).min_by_key(|p| ((p - prev).abs() * 2 + if *p == prev { 3 } else { 0 } + if lead.map_or(false, |l| (l - p).abs() < 3) { 7 } else { 0 }, *p)).unwrap_or(prev);
                if p == prev && out.last().map_or(false, |n: &Note| (n.start + n.dur - c.start).abs() < 0.1 && n.dur < 12.0) { let n = out.last_mut().unwrap(); n.dur = c.start + c.dur - n.start } else { out.push(Note::new(c.start, c.dur, p, 0.55)) }
                prev = p;
            }
        }
        Part::Beat => {
            let a = *r.pick(&[70, 54, 82, 69, 56, 75]); let b = *r.pick(&[63, 60, 76, 62, 39]);
            let (k1, k2) = (*r.pick(&[4usize, 5, 7, 8]), *r.pick(&[2usize, 3, 3, 5]));
            let (e1, e2) = (euclid(k1, spb, r.below(4)), euclid(k2, spb, r.below(spb)));
            for bar in 0..(end / bb).round() as usize { for st in 0..spb { let t = bar as f64 * bb + st as f64 / 4.0; if e1[st] { out.push(Note::new(t, 0.2, a, 0.35 + 0.25 * w[st])) } if e2[st] { out.push(Note::new(t, 0.2, if bar % 2 == 0 { b } else { b + (b == 63 || b == 60 || b == 76) as i32 }, 0.5)) } } }
        }
    }
    let drum = matches!(l.part.role(), Role::Drums | Role::Perc);
    out.retain_mut(|n| {
        if n.start >= end - 1e-6 { return matches!(l.part, Part::Double(_)) && (l.place == Place::Everywhere || *on.last().unwrap()) }
        let i = song.section_at(n.start); let s = &song.sections[i];
        if !on[i] { return false }
        // Layers respect the band's stops, except when they sing with the tune.
        let stop = (s.start_bar + s.bars) as f64 * bb - s.stop;
        if s.stop > 0.0 && !matches!(l.part.role(), Role::Lead | Role::Counter) { if n.start >= stop - 0.01 { return false } n.dur = n.dur.min(stop - n.start) }
        true
    });
    if !drum { for n in &mut out { n.pitch += 12 * l.octave; if n.slide != 0 { n.slide += 12 * l.octave } } }
    out.retain(|n| drum || (12..=120).contains(&n.pitch));
    for n in &mut out { n.dur = n.dur.min(song.total_beats - n.start); n.vel = n.vel.clamp(0.05, 1.0) }
    out
}
