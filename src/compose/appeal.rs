//! What makes music appealing, as rules that can be measured.
//!
//! Every range comes from a study of listeners or from real chart songs (see docs/APPEAL.md). The
//! composer uses the same measurements to choose between its drafts and to check the finished song.

use super::hits::*;
use super::*;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

/// A melody note on the grid: sixteenth, length, semitones above the tonic, pitch.
#[derive(Clone, Copy, Debug)]
pub struct Tone { pub t: i32, pub len: i32, pub rel: i32, pub p: i32 }

pub const DEGREE: [usize; 12] = [0, 1, 1, 2, 2, 3, 3, 4, 5, 5, 6, 6];
/// Kind of a melodic move, as the tables in `hits` count it.
pub fn class(d: i32) -> usize { match d { 0 => 0, 1 => 1, -1 => 2, d if d > 1 => 3, _ => 4 } }

#[derive(Clone, Debug, Default)]
pub struct Tune {
    pub notes: usize,
    /// Mean distance between neighbouring notes in semitones, and the share of leaps of a fourth or more.
    pub motion: f32, pub leaps: f32, pub repeats: f32,
    /// Distance that covers the middle nine tenths of the notes.
    pub range: i32,
    pub per_bar: f32,
    pub phrase_notes: f32, pub phrase_beats: f32,
    /// Phrases that end on a note of the home chord, and that arch or fall.
    pub home: f32, pub arched: f32,
    /// Notes on the beat that belong to the chord, and time spent on notes that grate against it.
    pub fit: f32, pub grate: f32,
    /// Average surprise per note in bits, judged by the melodies of real songs.
    pub bits: f32,
    /// How closely a bar matches the most similar bar before it: note for note, and in rhythm.
    pub heard: f32, pub rhythm_heard: f32,
    /// Share of different bars among the first 32.
    pub fresh: f32,
    /// Weight of the three most used degrees.
    pub focus: f32,
}

/// Pitch classes of a chord above the tonic, one bit each.
pub fn mask(c: &Chord) -> u16 { (0..12).filter(|p| c.contains(*p)).fold(0, |m, p| m | 1 << p) }

/// `chord(t)` gives the chord's pitch classes at a sixteenth (see `mask`).
pub fn tune(n: &[Tone], spb: i32, beat: i32, minor: bool, chord: &dyn Fn(i32) -> u16, whole: bool) -> Tune {
    let mut o = Tune { notes: n.len(), ..Default::default() };
    if n.len() < 3 { return o }
    let f = n.len() as f32;
    let iv: Vec<i32> = n.windows(2).filter(|w| w[1].t - w[0].t <= 8).map(|w| w[1].p - w[0].p).collect();
    let m = iv.len().max(1) as f32;
    o.motion = iv.iter().map(|i| i.abs()).sum::<i32>() as f32 / m;
    o.leaps = iv.iter().filter(|i| i.abs() >= 5).count() as f32 / m;
    o.repeats = iv.iter().filter(|i| **i == 0).count() as f32 / m;
    let mut ps: Vec<i32> = n.iter().map(|x| x.p).collect(); ps.sort();
    o.range = ps[(ps.len() as f32 * 0.95) as usize] - ps[(ps.len() as f32 * 0.05) as usize];
    // Phrases end where at least a beat and a half passes before the next note.
    let mut ph: Vec<Vec<Tone>> = vec![vec![n[0]]];
    for w in n.windows(2) { if w[1].t - w[0].t >= 6 { ph.push(vec![]) } ph.last_mut().unwrap().push(w[1]) }
    ph.retain(|p| p.len() >= 3);
    if !ph.is_empty() {
        let k = ph.len() as f32;
        o.phrase_notes = ph.iter().map(|p| p.len()).sum::<usize>() as f32 / k;
        o.phrase_beats = ph.iter().map(|p| (p[p.len() - 1].t - p[0].t) as f32 / beat as f32).sum::<f32>() / k;
        o.home = ph.iter().filter(|p| matches!(p[p.len() - 1].rel.rem_euclid(12), 0 | 3 | 4 | 7)).count() as f32 / k;
        let long: Vec<bool> = ph.iter().filter(|p| p.len() >= 5).map(|p| {
            let c = p.len() / 3; let avg = |x: &[Tone]| x.iter().map(|x| x.p).sum::<i32>() as f32 / x.len() as f32;
            let (a, b, z) = (avg(&p[..c]), avg(&p[c..p.len() - c]), avg(&p[p.len() - c..]));
            b >= a && b >= z || z < a
        }).collect();
        o.arched = if long.is_empty() { 0.6 } else { long.iter().filter(|x| **x).count() as f32 / long.len() as f32 };
    }
    let (mut on, mut fit, mut grate, mut held) = (0, 0, 0, 0);
    let mut deg = [0; 12];
    for x in n {
        let pcs = chord(x.t);
        let pc = x.rel.rem_euclid(12); deg[pc as usize] += 1;
        let has = |p: i32| pcs >> p.rem_euclid(12) & 1 == 1; let ct = has(pc);
        if x.t % beat == 0 { on += 1; fit += ct as i32 }
        if x.len >= 4 { held += x.len; if !ct && has(pc + 11) { grate += x.len } }
    }
    o.fit = if on == 0 { 0.7 } else { fit as f32 / on as f32 };
    o.grate = grate as f32 / held.max(1) as f32;
    deg.sort(); o.focus = deg[9..].iter().sum::<i32>() as f32 / f;
    let (mut b, mut bn, mut prev) = (0.0, 0, 0);
    for w in n.windows(2) {
        if w[1].t - w[0].t > 7 { prev = 0; continue }
        let k = |r: i32| r.div_euclid(12) * 7 + DEGREE[r.rem_euclid(12) as usize] as i32;
        let (x, y) = (k(w[0].rel), k(w[1].rel));
        b += surprise(minor, prev, x, y - x); bn += 1; prev = y - x;
    }
    o.bits = b / bn.max(1) as f32;
    let mut bars: Vec<(i32, Vec<(i32, i32)>)> = vec![];
    for x in n { let b = x.t.div_euclid(spb); if bars.last().map_or(true, |l| l.0 != b) { bars.push((b, vec![])) } bars.last_mut().unwrap().1.push((x.t.rem_euclid(spb), x.p)) }
    o.per_bar = f / bars.len() as f32;
    if !whole { return o }
    let (mut h, mut rh) = (0.0, 0.0);
    for i in 1..bars.len() {
        let a = &bars[i].1;
        let (mut x, mut y) = (0.0f32, 0.0f32);
        for (_, b) in &bars[i.saturating_sub(48)..i] {
            let same = a.iter().filter(|q| b.contains(q)).count() as f32 / a.len().max(b.len()) as f32;
            let r = a.iter().filter(|q| b.iter().any(|z| z.0 == q.0)).count() as f32;
            x = x.max(same); y = y.max(r / (a.len() + b.len()) as f32 / (1.0 - r / (a.len() + b.len()) as f32));
        }
        h += x; rh += y;
    }
    let k = (bars.len() - 1).max(1) as f32; o.heard = h / k; o.rhythm_heard = rh / k;
    let k = bars.len().min(32); o.fresh = bars[..k].iter().map(|b| b.1.clone()).collect::<HashSet<_>>().len() as f32 / k as f32;
    o
}

/// Chance of a melodic move of `d` scale steps from scale index `from`, after a move `prev`.
pub fn likely(minor: bool, prev: i32, from: i32, d: i32) -> f32 {
    static T: OnceLock<Vec<f32>> = OnceLock::new();
    let t = T.get_or_init(|| STEPS.iter().flatten().flatten().flat_map(|row| { let s = row.iter().map(|x| *x as f32).sum::<f32>() + 7.5; row.iter().map(move |c| (*c as f32 + 0.5) / s).chain([0.5 / s]) }).collect());
    t[((minor as usize * 5 + class(prev)) * 7 + from.rem_euclid(7) as usize) * 16 + if d.abs() <= 7 { (d + 7) as usize } else { 15 }]
}
/// Surprise of a melodic move of `d` scale steps from scale index `from`, in bits.
pub fn surprise(minor: bool, prev: i32, from: i32, d: i32) -> f32 {
    -likely(minor, prev, from, d).log2()
}

/// A chord as the move table counts it.
pub fn code(c: &Chord) -> u8 { (c.root.rem_euclid(12) + if c.qual.is_minor() { 12 } else { 0 }) as u8 }
/// Surprise of a chord after another one, judged by 890 chart songs, in bits.
pub fn chord_surprise(a: u8, b: u8) -> f32 {
    static T: OnceLock<(HashMap<(u8, u8), f32>, HashMap<u8, f32>)> = OnceLock::new();
    let (m, s) = T.get_or_init(|| { let mut s = HashMap::new(); for x in MOVES { *s.entry(x.0).or_insert(0.0) += x.2 as f32 } (MOVES.iter().map(|x| ((x.0, x.1), x.2 as f32)).collect(), s) });
    -((m.get(&(a, b)).unwrap_or(&0.0) + 0.5) / (s.get(&a).unwrap_or(&0.0) + 12.0)).log2()
}

/// Syncopation of a set of onsets, per bar: weak onsets held over a stronger beat that stays silent
/// (after Longuet-Higgins and Lee).
pub fn syncopation(on: &[i32], m: Meter) -> f32 {
    let w = m.weights(); let spb = m.steps() as i32;
    // Metrical depth from the weights: 0 for the downbeat, up to 4 for sixteenths.
    let lv = |t: i32| -> f32 { let t = t.rem_euclid(spb); if t % 2 == 1 { -4.0 } else if t == 0 { 0.0 } else { -4.0 + 3.0 * w[t as usize].min(1.0) } };
    let mut v = on.to_vec(); v.sort(); v.dedup();
    if v.is_empty() { return 0.0 }
    let bars = v.iter().map(|t| t.div_euclid(spb)).collect::<HashSet<_>>().len() as f32;
    v.iter().enumerate().map(|(i, t)| {
        let nx = v.get(i + 1).copied().unwrap_or(t + spb).min(t + spb);
        let top = (t + 1..nx).map(lv).fold(-9.0, f32::max);
        (top - lv(*t)).max(0.0)
    }).sum::<f32>() / bars
}

/// One rule applied to a song.
#[derive(Clone, Debug)]
pub struct Check { pub name: &'static str, pub why: &'static str, pub found: String, pub pass: bool }

/// Notes of the lead as the rules see them, without solos.
pub fn lead(s: &Song) -> Vec<Tone> {
    let bb = s.bar_beats();
    s.tracks[0].iter().filter(|n| s.sections[s.section_at(n.start)].kind != Kind::Solo && n.start < s.sections.last().map_or(0.0, |x| (x.start_bar + x.bars) as f64 * bb) - 0.01)
        .map(|n| Tone { t: (n.start * 4.0).round() as i32, len: (n.dur * 4.0).round() as i32, rel: n.pitch - s.chord_at(n.start).key, p: n.pitch }).collect()
}
pub fn song_tune(s: &Song) -> Tune {
    let beat = if s.meter == Meter::M68 { 6 } else { 4 };
    tune(&lead(s), s.meter.steps() as i32, beat, s.mode.is_minor(), &|t| mask(&s.chord_at(t as f64 / 4.0).chord), true)
}

/// How many rules about the tune a song breaks, before its other parts are written.
pub fn tune_misses(s: &Song) -> usize { let mut v = vec![]; tune_rules(s, &mut v); hook_rules(s, &mut v); v.iter().filter(|x| !x.pass).count() }

/// Rules about the chords, for a song or a draft of its harmony.
pub fn chord_misses(chords: &[ChordEv], sections: usize, key: i32) -> usize { let mut v = vec![]; chord_rules(chords, sections, key, &mut v); v.iter().filter(|x| !x.pass).count() }

fn pct(x: f32) -> String { format!("{:.0}%", x.max(0.0) * 100.0) }

/// Every rule that applies to a song. Rules about hooks, tunes or drums are left out where there are none.
pub fn check(s: &Song) -> Vec<Check> {
    let mut o: Vec<Check> = vec![];
    let bb = s.bar_beats();
    let total = s.duration_secs();
    let at = |i: usize| s.secs(s.sections[i].start_bar as f64 * bb);

    tune_rules(s, &mut o); hook_rules(s, &mut o);
    let mut rule = |name: &'static str, why: &'static str, pass: bool, found: String| o.push(Check { name, why, found, pass });
    // The arc.
    if !matches!(s.function().form, FormKind::Loop | FormKind::Bed | FormKind::Drift | FormKind::Jingle) && s.sections.len() >= 4 {
        let top = (0..s.sections.len()).rev().max_by(|a, b| s.sections[*a].energy.total_cmp(&s.sections[*b].energy)).unwrap();
        let end = at(top) + s.secs((s.sections[top].start_bar + s.sections[top].bars) as f64 * bb) - s.secs(s.sections[top].start_bar as f64 * bb);
        rule("The peak comes late", "Tension that builds and is then released is what gives chills", end >= total * 0.6, format!("the strongest section ends at {:.0}% of the song", end / total * 100.0));
    }
    if s.sections.len() >= 3 {
        let enters = (1..s.sections.len()).filter(|i| (0..8).any(|l| s.sections[*i].layers[l] > 0.0 && (s.sections[*i - 1].layers[l] <= 0.0 || s.sections[*i].late[l]))).count();
        rule("New sounds arrive", "The entry of an instrument is one of the most common triggers of chills", enters >= 1, format!("in {enters} section{}", if enters == 1 { "" } else { "s" }));
    }

    chord_rules(&s.chords, s.sections.len(), s.key, &mut o);
    let mut rule = |name: &'static str, why: &'static str, pass: bool, found: String| o.push(Check { name, why, found, pass });
    // The groove.
    let kit: Vec<(i32, i32)> = s.tracks[6].iter().map(|n| ((n.start * 4.0).round() as i32, n.pitch)).collect();
    if kit.len() > 40 && !matches!(s.genre().name, "Classical" | "Ambient") && s.function().drums >= 0.4 {
        let on = |t: usize, f: &dyn Fn(&Note) -> bool| s.tracks[t].iter().filter(|n| f(n)).map(|n| (n.start * 4.0).round() as i32).collect::<Vec<_>>();
        let v: Vec<f32> = [on(6, &|n| n.pitch == 36), on(5, &|_| true), on(2, &|_| true), on(0, &|_| true)].iter().filter(|x| x.len() > 8).map(|x| syncopation(x, s.meter)).collect();
        let v = v.iter().sum::<f32>() / v.len().max(1) as f32;
        rule("The groove has some syncopation", "Medium syncopation gives the most pleasure and the strongest urge to move", (0.25..=4.5).contains(&v), format!("{v:.1} per bar and part"));
        let spb = s.meter.steps() as i32; let on: HashSet<i32> = kit.iter().map(|x| x.0).collect();
        let bars: HashSet<i32> = on.iter().map(|t| t.div_euclid(spb)).collect();
        let hit = bars.iter().map(|b| (0..spb).step_by(4).filter(|k| on.contains(&(b * spb + k))).count()).sum::<usize>() as f32 / (bars.len() * (spb as usize).div_ceil(4)) as f32;
        rule("The beat is steady", "A regular pulse is what lets listeners predict and move", hit >= 0.5, format!("{} of beats are sounded", pct(hit)));
    }
    o
}

/// Name, reason, limits and wording of each rule about a tune.
pub type TuneRule = (&'static str, &'static str, fn(&Tune) -> bool, fn(&Tune) -> String);
pub const TUNE_RULES: [TuneRule; 10] = [
    ("The tune moves in small steps", "Songs around the world move mostly by small intervals", |t| (0.9..=2.8).contains(&t.motion) && t.leaps <= 0.18, |t| format!("{:.1} semitones on average, {} leaps", t.motion, pct(t.leaps))),
    ("Surprise in the right amount", "Listeners like tunes that are neither obvious nor unpredictable", |t| (1.6..=2.75).contains(&t.bits), |t| format!("{:.1} bits per note; most chart songs have 1.9 to 2.7", t.bits)),
    ("The tune can be sung", "Songs that people sing stay within a comfortable range", |t| (4..=18).contains(&t.range), |t| format!("{} semitones", t.range)),
    ("The tune breathes", "Short phrases are common to music everywhere", |t| (3.5..=12.5).contains(&t.phrase_notes) && t.phrase_beats <= 7.0, |t| format!("{:.0} notes per phrase", t.phrase_notes)),
    ("Phrases arch or fall", "The usual contours of song, and those of tunes that stick", |t| t.arched >= 0.65, |t| format!("{} of phrases", pct(t.arched))),
    ("Phrases come home", "Endings on stable notes give a sense of rest", |t| t.home >= 0.45 && t.focus >= 0.5, |t| format!("{} end on a note of the home chord", pct(t.home))),
    ("The tune fits its chords", "Clashes are fine in passing, not when held", |t| t.fit >= 0.5 && t.grate <= 0.1, |t| format!("{} of notes on the beat", pct(t.fit))),
    ("The tune repeats itself", "Repeated passages are enjoyed more and remembered better", |t| t.heard >= 0.55, |t| format!("{} of a typical bar was heard before", pct(t.heard))),
    ("The rhythm repeats itself", "Songs everywhere are built on a few rhythmic patterns", |t| t.rhythm_heard >= 0.58, |t| format!("{} of a typical bar", pct(t.rhythm_heard))),
    ("The tune still develops", "Too much repetition wears out", |t| (0.2..=0.97).contains(&t.fresh), |t| format!("{} of its first bars differ", pct(t.fresh))),
];

fn tune_rules(s: &Song, o: &mut Vec<Check>) {
    let mut rule = |name: &'static str, why: &'static str, pass: bool, found: String| o.push(Check { name, why, found, pass });
    let total = s.duration_secs();
    let drift = s.function().form == FormKind::Drift;
    // The tune.
    let t = song_tune(s);
    if t.notes >= 16 {
        for (name, why, ok, found) in TUNE_RULES { rule(name, why, ok(&t), found(&t)) }
    }
    if !drift { if let Some(n) = s.tracks[0].first() { rule("The tune starts soon", "Listeners decide within seconds whether to stay", s.secs(n.start) <= 25.0f64.max(total * 0.2), format!("after {:.0} s", s.secs(n.start))) } }
}

fn hook_rules(s: &Song, o: &mut Vec<Check>) {
    let mut rule = |name: &'static str, why: &'static str, pass: bool, found: String| o.push(Check { name, why, found, pass });
    let (bb, total) = (s.bar_beats(), s.secs(s.total_beats));
    let at = |i: usize| s.secs(s.sections[i].start_bar as f64 * bb);
    // The hook.
    let hooks: Vec<usize> = (0..s.sections.len()).filter(|i| s.sections[*i].kind.is_hook()).collect();
    let song_form = matches!(s.function().form, FormKind::Song | FormKind::Dance | FormKind::Short);
    if song_form && !hooks.is_empty() && total > 40.0 {
        let first = at(hooks[0]);
        rule("The hook comes early", "Half of all chart songs reach the chorus within 46 seconds, nine in ten within 85", first <= 85.0f64.min(total * 0.45), format!("after {first:.0} s"));
        rule("The hook comes back", "Songs with more repetition climb the charts faster", hooks.len() >= if total > 100.0 { 2 } else { 1 }, format!("{} time{}", hooks.len(), if hooks.len() > 1 { "s" } else { "" }));
        let mean = |hook: bool| { let v: Vec<f32> = lead(s).iter().filter(|n| { let k = s.sections[s.section_at(n.t as f64 / 4.0)].kind; if hook { k.is_hook() } else { matches!(k, Kind::Verse | Kind::Theme) } }).map(|n| n.p as f32).collect(); (v.len() > 5).then(|| v.iter().sum::<f32>() / v.len() as f32) };
        let verse = s.sections.iter().filter(|x| matches!(x.kind, Kind::Verse | Kind::Theme)).map(|x| x.energy).fold(0.0, f32::max);
        if let (Some(h), Some(v)) = (mean(true), mean(false)) {
            let e = hooks.iter().map(|i| s.sections[*i].energy).fold(0.0, f32::max);
            rule("The hook stands out", "Choruses are louder and higher than verses", h - v > -0.5 && h - v < 9.5 && e > verse, format!("{:+.1} semitones, {:+.0}% energy", h - v, (e - verse) * 100.0));
        }
    }
}

fn chord_rules(chords: &[ChordEv], sections: usize, key: i32, o: &mut Vec<Check>) {
    let mut rule = |name: &'static str, why: &'static str, pass: bool, found: String| o.push(Check { name, why, found, pass });
    if sections >= 3 {
        let set = |i: usize| chords.iter().filter(|c| c.section == i).map(|c| code(&c.chord) as i32 + (c.key - key).rem_euclid(12) * 24).collect::<HashSet<_>>();
        let v: Vec<f32> = (1..sections).map(|i| { let (a, b) = (set(i - 1), set(i)); a.intersection(&b).count() as f32 / a.len().min(b.len()).max(1) as f32 }).collect();
        let m = v.iter().sum::<f32>() / v.len() as f32;
        rule("Sections belong together", "Recurring material makes music easier to follow and to like", m >= 0.5, format!("neighbours share {} of their chords", pct(m)));
    }
    // The chords.
    let mut ch: Vec<(u8, f64)> = vec![];
    for c in chords { let k = ((code(&c.chord) % 12 + (c.key - key).rem_euclid(12) as u8) % 12) + code(&c.chord) / 12 * 12; if ch.last().map_or(true, |l| l.0 != k) { ch.push((k, 0.0)) } ch.last_mut().unwrap().1 += c.dur }
    if ch.len() >= 6 {
        let b: Vec<f32> = ch.windows(2).map(|w| chord_surprise(w[0].0, w[1].0)).collect();
        let m = b.iter().sum::<f32>() / b.len() as f32;
        rule("The chords feel familiar", "Pleasure peaks when expectations are mostly met", (1.5..=4.3).contains(&m), format!("{m:.1} bits per chord; most chart songs have 1.9 to 3.6"));
        let odd = b.iter().filter(|x| **x > 6.0).count() as f32 / b.len() as f32;
        rule("Surprising chords are rare", "A surprise pleases when the music around it is predictable", odd <= 0.2, pct(odd));
    }
    if ch.len() >= 2 {
        let home: f64 = chords.iter().filter(|c| c.chord.root == 0).map(|c| c.dur).sum::<f64>() / chords.iter().map(|c| c.dur).sum::<f64>();
        rule("There is a home chord", "A clear key lets listeners sense departure and return", home >= 0.12, format!("{} of the time", pct(home as f32)));
    }
}
