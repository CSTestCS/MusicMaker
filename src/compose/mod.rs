//! The composer. A song is the product of seven formula modules, each with its own random
//! stream derived from the seed: form, harmony, groove, melody, bass, accompaniment, arrangement.

pub mod accomp;
pub mod appeal;
pub mod band;
pub mod form;
pub mod groove;
pub mod harmony;
pub mod hits;
pub mod melody;
pub mod layer;
pub mod profile;
pub mod tempo;

use crate::rng::{hash_str, Rng};
use crate::theory::*;
use profile::*;
use tempo::{TempoMap, TempoPlan};
use serde::{Deserialize, Serialize};

pub const MODULES: [&str; 7] = ["Form", "Harmony", "Groove", "Melody", "Bass", "Accompaniment", "Arrangement"];
pub const M_FORM: usize = 0;
pub const M_HARMONY: usize = 1;
pub const M_GROOVE: usize = 2;
pub const M_MELODY: usize = 3;
pub const M_BASS: usize = 4;
pub const M_ACCOMP: usize = 5;
pub const M_ARRANGE: usize = 6;

/// Instrument roles, in mixer order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Role { Lead, Counter, Chords, Pad, Arp, Bass, Drums, Perc }
pub const ROLES: [Role; 8] = [Role::Lead, Role::Counter, Role::Chords, Role::Pad, Role::Arp, Role::Bass, Role::Drums, Role::Perc];
impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Role::Lead => "Lead melody", Role::Counter => "Counter-melody", Role::Chords => "Chords", Role::Pad => "Pad / sustain",
            Role::Arp => "Arpeggio", Role::Bass => "Bass", Role::Drums => "Drums", Role::Perc => "Percussion",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub genre: usize,
    pub function: usize,
    pub bpm: f32,
    pub seed: String,
    /// None lets the seed decide.
    pub key: Option<i32>,
    pub mode: Option<Mode>,
    /// Target length in seconds; None uses the function's typical length.
    pub length: Option<u32>,
    pub rolls: [u32; 7],
    pub tempo: TempoPlan,
    /// Lean into the next tempo during the last bar of a section.
    pub tempo_glide: bool,
    /// Tempos set by hand, by section number.
    pub section_bpm: tempo::Edits,
}
impl Default for Settings {
    fn default() -> Self {
        Settings { genre: 0, function: 0, bpm: 112.0, seed: "first-light".into(), key: None, mode: None, length: None, rolls: [0; 7], tempo: TempoPlan::Auto, tempo_glide: true, section_bpm: Default::default() }
    }
}

/// Continuous personality of a seed. Each value steers several modules at once, so two seeds
/// differ in character and not only in detail.
#[derive(Clone, Debug)]
pub struct Dna {
    pub adventure: f32,
    pub density: f32,
    pub syncopation: f32,
    pub repetition: f32,
    pub leap: f32,
    pub space: f32,
    pub ornament: f32,
    pub drama: f32,
    pub register: f32,
    /// Personal taste in diatonic root motion: -3..=3 steps (index 0..6).
    pub motion: [f32; 7],
}
impl Dna {
    fn new(r: &mut Rng) -> Dna {
        // Pushed towards the edges: middling values would make seeds sound alike.
        let mut u = || { let x = r.f() * 2.0 - 1.0; 0.5 + 0.5 * x.signum() * x.abs().powf(0.7) };
        Dna {
            adventure: u(), density: u(), syncopation: u(), repetition: u(), leap: u(), space: u(), ornament: u(), drama: u(), register: u(),
            motion: [u(), u(), u(), u(), u(), u(), u()],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind { Intro, Verse, PreChorus, Chorus, PostChorus, Bridge, Solo, Build, Drop, Breakdown, Interlude, Outro, Theme, Development, Climax, Resolution, Tag }
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Intro => "Intro", Kind::Verse => "Verse", Kind::PreChorus => "Pre-chorus", Kind::Chorus => "Chorus", Kind::PostChorus => "Post-chorus",
            Kind::Bridge => "Bridge", Kind::Solo => "Solo", Kind::Build => "Build", Kind::Drop => "Drop", Kind::Breakdown => "Breakdown",
            Kind::Interlude => "Interlude", Kind::Outro => "Outro", Kind::Theme => "Theme", Kind::Development => "Development",
            Kind::Climax => "Climax", Kind::Resolution => "Resolution", Kind::Tag => "Tag",
        }
    }
    pub fn singable(self) -> bool {
        matches!(self, Kind::Verse | Kind::PreChorus | Kind::Chorus | Kind::PostChorus | Kind::Bridge | Kind::Theme | Kind::Climax | Kind::Drop | Kind::Development | Kind::Resolution | Kind::Breakdown)
    }
    /// Sections that carry the hook.
    pub fn is_hook(self) -> bool {
        matches!(self, Kind::Chorus | Kind::Drop | Kind::Climax | Kind::PostChorus)
    }
}

#[derive(Clone, Debug)]
pub struct Section {
    pub kind: Kind,
    pub label: String,
    pub start_bar: usize,
    pub bars: usize,
    pub energy: f32,
    /// Thematic material index; sections sharing it share harmony and melody.
    pub material: usize,
    pub key_shift: i32,
    /// Which repeat of its material this is (0 = first time).
    pub pass: usize,
    pub layers: [f32; 8],
    /// Layers that wait until the second half of the section.
    pub late: [bool; 8],
    /// Layers carried over from the section before that leave half way.
    pub leave: [bool; 8],
    /// Beats of silence from the band at the end of the section.
    pub stop: f64,
    /// Loudness change across the section, as a fraction.
    pub swell: f32,
    pub last: bool,
    pub bpm: f32,
}

#[derive(Clone, Debug)]
pub struct ChordEv {
    pub start: f64,
    pub dur: f64,
    pub chord: Chord,
    pub key: i32,
    pub voicing: Vec<i32>,
    pub section: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    /// Quarter-note beats from the start of the song.
    pub start: f64,
    pub dur: f64,
    pub pitch: i32,
    pub vel: f32,
    /// Slide from this pitch at the start of the note (0 = none).
    pub slide: i32,
}
impl Note {
    pub fn new(start: f64, dur: f64, pitch: i32, vel: f32) -> Note {
        Note { start, dur, pitch, vel, slide: 0 }
    }
}

/// One melodic phrase; also the unit onto which one lyric line is sung.
#[derive(Clone, Debug)]
pub struct Phrase {
    pub start: f64,
    pub len: f64,
    pub section: usize,
    pub notes: Vec<Note>,
}

#[derive(Clone, Debug)]
pub struct Formula {
    pub module: usize,
    pub headline: String,
    pub detail: String,
}

#[derive(Clone, Debug)]
pub enum Fx { Riser { start: f64, len: f64 }, Impact { at: f64 }, Swell { end: f64, len: f64 }, Fall { at: f64 } }

#[derive(Clone, Debug)]
pub struct Song {
    pub settings: Settings,
    pub title: String,
    pub master: u64,
    pub dna: Dna,
    pub key: i32,
    pub mode: Mode,
    pub meter: Meter,
    pub swing: f32,
    /// Swing applies to eighths (true) or sixteenths (false).
    pub swing_8ths: bool,
    pub sections: Vec<Section>,
    pub chords: Vec<ChordEv>,
    pub phrases: Vec<Phrase>,
    pub tracks: [Vec<Note>; 8],
    pub fx: Vec<Fx>,
    pub formulas: Vec<Formula>,
    pub ending: Ending,
    pub total_beats: f64,
    pub tempo: TempoMap,
    /// The line-up chosen for this song, one instrument per role.
    pub suggested: [String; 8],
    pub styles: Styles,
}

/// The rhythm-section styles in use, which instruments are matched to.
#[derive(Clone, Copy, Debug, Default)]
pub struct Styles { pub drums: Option<profile::Drum>, pub bass: Option<profile::Bass>, pub comp: Option<profile::Comp> }

impl Song {
    pub fn genre(&self) -> &'static Genre { &GENRES[self.settings.genre] }
    pub fn function(&self) -> &'static Function { &FUNCTIONS[self.settings.function] }
    pub fn bar_beats(&self) -> f64 { self.meter.beats() }
    /// Seconds from the start to a beat, following every tempo change.
    pub fn secs(&self, beat: f64) -> f64 { self.tempo.secs(beat) }
    /// The beat sounding at a time in seconds.
    pub fn beat(&self, secs: f64) -> f64 { self.tempo.beat(secs) }
    /// Length of one beat at a position.
    pub fn beat_len(&self, beat: f64) -> f64 { 60.0 / self.tempo.bpm(beat) }
    /// When a written note position really sounds, with swing.
    pub fn onset(&self, beat: f64) -> f64 { self.secs(self.swing_beat(beat)) }
    /// "120", or "96–124" when sections differ.
    pub fn bpm_text(&self) -> String {
        let (a, b) = self.sections.iter().fold((f32::MAX, 0.0f32), |a, s| (a.0.min(s.bpm), a.1.max(s.bpm)));
        if b.round() > a.round() { format!("{a:.0}–{b:.0}") } else { format!("{b:.0}") }
    }
    pub fn duration_secs(&self) -> f64 { self.secs(self.total_beats) }
    pub fn key_name(&self) -> String { format!("{} {}", NOTE_NAMES[self.key as usize], self.mode.name()) }
    pub fn chord_at(&self, beat: f64) -> &ChordEv {
        let i = self.chords.partition_point(|c| c.start <= beat + 1e-6);
        &self.chords[i.saturating_sub(1)]
    }
    pub fn section_at(&self, beat: f64) -> usize {
        let bar = (beat / self.bar_beats() + 1e-6) as usize;
        self.sections.iter().rposition(|s| s.start_bar <= bar).unwrap_or(0)
    }
    /// Map a straight-grid beat to its swung position.
    pub fn swing_beat(&self, b: f64) -> f64 {
        if self.swing <= 0.001 { return b; }
        let unit = if self.swing_8ths { 1.0 } else { 0.5 };
        let base = (b / unit).floor() * unit;
        let x = (b - base) / unit;
        let m = 0.5 + 0.5 * self.swing as f64 * 0.5;
        let y = if x < 0.5 { x / 0.5 * m } else { m + (x - 0.5) / 0.5 * (1.0 - m) };
        base + y * unit
    }
}

pub struct Ctx<'a> {
    pub g: &'static Genre,
    pub f: &'static Function,
    pub dna: &'a Dna,
    pub mode: Mode,
    pub key: i32,
    pub meter: Meter,
    pub bpm: f32,
    /// Per-step accent signature shared by drums, bass, chords and melody (two bars).
    pub accent: Vec<f32>,
}

pub fn random_seed() -> String {
    const A: &[&str] = &["amber", "velvet", "silent", "crimson", "lunar", "golden", "hollow", "electric", "paper", "winter", "neon", "distant", "copper", "wild", "gentle", "midnight", "salt", "ivory", "burning", "quiet", "silver", "restless", "marble", "faded", "emerald", "broken", "floating", "scarlet", "ancient", "secret", "violet", "sudden"];
    const B: &[&str] = &["falcon", "harbor", "mirror", "garden", "engine", "river", "lantern", "orchid", "canyon", "satellite", "wolf", "carnival", "compass", "meadow", "cathedral", "tiger", "ocean", "arcade", "comet", "forest", "bridge", "thunder", "window", "desert", "signal", "sparrow", "avenue", "glacier", "ember", "kingdom", "voyage", "planet"];
    let h = std::collections::hash_map::RandomState::new();
    use std::hash::{BuildHasher, Hasher};
    let mut x = h.build_hasher();
    x.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
    let mut r = Rng::new(x.finish());
    format!("{}-{}-{:05}", r.pick(A), r.pick(B), r.below(100_000))
}

fn title(r: &mut Rng, mode: Mode, energy: f32) -> String {
    const DARK: &[&str] = &["Shadow", "Midnight", "Hollow", "Winter", "Ashes", "Gravity", "Ghost", "Undertow", "Eclipse", "Smoke", "Strangers", "Thorns"];
    const LIGHT: &[&str] = &["Sunlight", "Morning", "Golden", "Summer", "Honey", "Horizon", "Paper", "Open Sky", "Bloom", "Coastline", "Daydream", "Lantern"];
    const NOUN: &[&str] = &["Avenue", "Machine", "Letters", "Hearts", "Signals", "Rooms", "Rivers", "Echoes", "Parade", "Atlas", "Engines", "Garden", "Mirrors", "Tides", "Voices", "Satellites", "Promise", "Letters Home", "Weather", "Kingdom"];
    const VERB: &[&str] = &["Chasing", "Leaving", "Holding", "Becoming", "Finding", "Beyond", "Under", "After", "Before", "Between"];
    let a = r.pick(if mode.is_minor() { DARK } else { LIGHT });
    match r.below(if energy > 0.0 { 4 } else { 3 }) {
        0 => format!("{a} {}", r.pick(NOUN)),
        1 => format!("{} the {}", r.pick(VERB), r.pick(NOUN)),
        2 => format!("{} {a}", r.pick(VERB)),
        _ => format!("{} of {a}", r.pick(NOUN)),
    }
}

/// Write a rhythm part, and write it again while it is too square or too busy: listeners want a medium
/// amount of syncopation. Keeps the closest draft.
fn danceable(song: &mut Song, track: usize, mut write: impl FnMut(&mut Song, &mut Rng), r: &mut Rng) {
    let keep = song.formulas.len();
    let mut best: Option<(f32, Vec<Note>, Vec<Formula>, Styles)> = None;
    for _ in 0..8 {
        write(song, r);
        let v = appeal::syncopation(&song.tracks[track].iter().map(|n| (n.start * 4.0).round() as i32).collect::<Vec<_>>(), song.meter);
        let off = (0.9 - v).max(v - 3.5).max(0.0);
        let f = song.formulas.split_off(keep);
        let t = std::mem::take(&mut song.tracks[track]);
        if best.as_ref().map_or(true, |b| off < b.0) { best = Some((off, t, f, song.styles)) }
        if off == 0.0 || matches!(song.genre().name, "Classical" | "Ambient") { break }
    }
    let (_, t, f, s) = best.unwrap();
    song.tracks[track] = t; song.styles = s; song.formulas.extend(f);
}

pub fn compose(st: &Settings) -> Song {
    let g = &GENRES[st.genre.min(GENRES.len() - 1)];
    let f = &FUNCTIONS[st.function.min(FUNCTIONS.len() - 1)];
    // Genre and function salt the seed, so a seed is a different song in each of them.
    let master = hash_str(st.seed.trim()) ^ hash_str(g.name).rotate_left(9) ^ hash_str(f.name).rotate_left(23);
    let rng = |m: usize| Rng::stream(master, MODULES[m], st.rolls[m]);
    let dna = Dna::new(&mut Rng::stream(master, "dna", 0));

    let mut hr = rng(M_HARMONY);
    let seeded_key = hr.int(0, 11);
    let mode_w: Vec<(Mode, f32)> = g.modes.iter().map(|(m, w)| {
        let mut w = *w;
        if m.colour_degree().is_some() { w *= 0.5 + 1.3 * dna.adventure }
        if f.name == "Children" && m.is_minor() { w *= 0.15 }
        if f.name == "Ceremony" && m.is_minor() { w *= 0.4 }
        (*m, w)
    }).collect();
    let seeded_mode = hr.weighted(&mode_w);
    let key = st.key.unwrap_or(seeded_key).rem_euclid(12);
    let mode = st.mode.unwrap_or(seeded_mode);

    let mut gr = rng(M_GROOVE);
    let mut meters = g.meters.to_vec();
    if matches!(f.form, FormKind::Dance | FormKind::Short) { meters.retain(|m| m.0 == Meter::M44) }
    let meter = gr.weighted(&meters);
    let ctx = Ctx { g, f, dna: &dna, mode, key, meter, bpm: st.bpm, accent: groove::accent_signature(&mut gr, g, &dna, meter) };
    let swing = if meter == Meter::M44 && gr.chance(g.swing.0) { gr.range(g.swing.1, g.swing.2) } else { 0.0 };
    let swing_8ths = g.swing.2 > 0.45 || (st.bpm > 118.0 && g.swing.2 > 0.34);

    let mut formulas = Vec::new();
    let mut fr = rng(M_FORM);
    let (mut sections, ending, cumulative) = form::build(&mut fr, &ctx, st.length.unwrap_or(f.secs), &mut formulas);
    let mut chords = harmony::build(&mut hr, &ctx, &mut sections, ending, &mut formulas);
    let bars: usize = sections.iter().map(|s| s.bars).sum();
    // The final chord rings for one extra bar (two for a grand ending) unless the piece loops or fades.
    let bb = meter.beats();
    let mut total = bars as f64 * bb;
    if matches!(ending, Ending::Big | Ending::Cadence | Ending::Sting) {
        let last = chords.last().unwrap();
        let k = last.key;
        let mut c = if g.power_chords { Chord::new(0, Qual::Power, Func::Tonic, "I5") } else { diatonic(mode, 0, if g.ext > 0.6 { 2 } else { 0 }) };
        // Picardy third: a minor piece may close in major.
        if mode.is_minor() && g.strict_voices && dna.adventure > 0.6 { c = Chord::new(0, Qual::Maj, Func::Tonic, "I (Picardy)") }
        let n = if ending == Ending::Big { 2.0 } else { 1.0 };
        chords.push(ChordEv { start: total, dur: n * bb, chord: c, key: k, voicing: vec![], section: sections.len() - 1 });
        total += n * bb;
    }
    let centre = 63 + (dna.register * 4.0) as i32 - 2;
    let nv = if g.ext > 0.6 { 4 } else { 3 + (dna.density > 0.6) as usize };
    let v = voice_lead(&chords.iter().map(|c| c.chord.clone()).collect::<Vec<_>>(), &chords.iter().map(|c| c.key).collect::<Vec<_>>(), centre, nv, g.strict_voices);
    for (c, v) in chords.iter_mut().zip(v) { c.voicing = v }

    let tempo = tempo::plan(&mut Rng::stream(master, "tempo", st.rolls[M_FORM]), &ctx, st, &mut sections, ending, total, &mut formulas);
    form::arrange(&mut rng(M_ARRANGE), &ctx, &mut sections, cumulative, &mut formulas);

    let mut song = Song {
        settings: st.clone(), title: String::new(), master, dna: dna.clone(), key, mode, meter, swing, swing_8ths, sections, chords,
        phrases: vec![], tracks: Default::default(), fx: vec![], formulas, ending, total_beats: total, tempo, suggested: Default::default(), styles: Styles::default(),
    };
    song.title = title(&mut Rng::stream(master, "title", 0), mode, f.energy);
    let mut mr = rng(M_MELODY);
    melody::build(&mut mr, &ctx, &mut song);
    let kick = groove::drums(&mut gr, &ctx, &mut song);
    danceable(&mut song, 5, |s, r| accomp::bass(r, &ctx, s, &kick), &mut rng(M_BASS));
    let mut ar = rng(M_ACCOMP);
    danceable(&mut song, 2, |s, r| accomp::chords(r, &ctx, s), &mut ar);
    accomp::pad(&mut ar, &ctx, &mut song);
    accomp::arp(&mut ar, &ctx, &mut song);
    melody::counter(&mut mr, &ctx, &mut song);
    form::shape(&mut song);
    form::effects(&mut song);
    for t in song.tracks.iter_mut() {
        t.retain(|n| n.dur > 0.0 && n.start < total);
        for n in t.iter_mut() { n.dur = n.dur.min(total - n.start); n.vel = n.vel.clamp(0.05, 1.0) }
        t.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));
    }
    let (who, cast) = band::pick(&song, &mut Rng::stream(master, "instruments", st.rolls[M_ARRANGE]));
    song.formulas.push(band::formula(&song, who, &cast)); song.suggested = cast;
    song.formulas.sort_by_key(|f| f.module);
    song
}
