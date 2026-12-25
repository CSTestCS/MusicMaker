//! Lyrics to vocals: pronunciation, syllable-to-note alignment and a unit-based singing vocoder.
pub mod align;
pub mod bank;
pub mod effects;
pub mod g2p;
pub mod sing;

use serde::{Deserialize, Serialize};

pub const SINGERS: [(&str, &str); 4] = [("Aria", "bright female"), ("Clara", "warm female"), ("Miles", "clear male"), ("Ronan", "deep male")];

/// Everything the user can shape about the voice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VoiceCfg {
    pub singer: usize,
    /// Octaves above or below the singer's natural range.
    pub octave: i32,
    /// Vocal-tract size in semitones: positive is smaller and younger, negative larger and darker.
    pub formant: f32,
    pub breath: f32,
    pub bright: f32,
    /// Vocal effort: soft and round to pressed and edgy.
    pub power: f32,
    pub growl: f32,
    pub vib_depth: f32,
    pub vib_rate: f32,
    pub vib_delay: f32,
    pub glide: f32,
    /// Pitch correction: 0 is loose and human, 1 is hard-tuned.
    pub tune: f32,
    pub diction: f32,
    /// How connected the words are: low is clipped, high is sustained.
    pub legato: f32,
    pub double: f32,
    pub harmony: f32,
    pub harmony_kind: usize,
}
impl Default for VoiceCfg {
    fn default() -> Self {
        VoiceCfg { singer: 0, octave: 0, formant: 0.0, breath: 0.15, bright: 0.5, power: 0.5, growl: 0.0, vib_depth: 0.4, vib_rate: 5.4, vib_delay: 0.35, glide: 0.35, tune: 0.35, diction: 0.5, legato: 0.8, double: 0.15, harmony: 0.35, harmony_kind: 0 }
    }
}
pub const HARMONIES: [&str; 5] = ["Third above", "Third below", "Third and fifth above", "Octave below", "Octave above"];

pub const PRESETS: &[(&str, VoiceCfg)] = &[
    ("Pop lead", VoiceCfg { singer: 0, octave: 0, formant: 0.0, breath: 0.15, bright: 0.6, power: 0.55, growl: 0.0, vib_depth: 0.35, vib_rate: 5.6, vib_delay: 0.35, glide: 0.3, tune: 0.5, diction: 0.55, legato: 0.8, double: 0.25, harmony: 0.35, harmony_kind: 0 }),
    ("Soft whisper", VoiceCfg { singer: 1, octave: 0, formant: 0.3, breath: 0.75, bright: 0.55, power: 0.15, growl: 0.0, vib_depth: 0.2, vib_rate: 5.0, vib_delay: 0.5, glide: 0.45, tune: 0.3, diction: 0.6, legato: 0.75, double: 0.45, harmony: 0.2, harmony_kind: 1 }),
    ("Soul alto", VoiceCfg { singer: 1, octave: 0, formant: -0.8, breath: 0.2, bright: 0.45, power: 0.65, growl: 0.15, vib_depth: 0.6, vib_rate: 5.2, vib_delay: 0.3, glide: 0.65, tune: 0.15, diction: 0.45, legato: 0.9, double: 0.1, harmony: 0.4, harmony_kind: 2 }),
    ("Male crooner", VoiceCfg { singer: 3, octave: 0, formant: 0.0, breath: 0.25, bright: 0.4, power: 0.4, growl: 0.0, vib_depth: 0.55, vib_rate: 5.0, vib_delay: 0.4, glide: 0.5, tune: 0.2, diction: 0.5, legato: 0.9, double: 0.05, harmony: 0.15, harmony_kind: 1 }),
    ("Rock tenor", VoiceCfg { singer: 2, octave: 0, formant: 0.4, breath: 0.1, bright: 0.7, power: 0.9, growl: 0.45, vib_depth: 0.4, vib_rate: 5.8, vib_delay: 0.35, glide: 0.35, tune: 0.25, diction: 0.55, legato: 0.85, double: 0.3, harmony: 0.3, harmony_kind: 0 }),
    ("Hard-tuned", VoiceCfg { singer: 2, octave: 0, formant: 0.6, breath: 0.05, bright: 0.65, power: 0.6, growl: 0.0, vib_depth: 0.0, vib_rate: 5.5, vib_delay: 0.5, glide: 0.0, tune: 1.0, diction: 0.6, legato: 0.85, double: 0.35, harmony: 0.35, harmony_kind: 3 }),
    ("Child-like", VoiceCfg { singer: 0, octave: 0, formant: 3.2, breath: 0.2, bright: 0.6, power: 0.4, growl: 0.0, vib_depth: 0.1, vib_rate: 5.5, vib_delay: 0.5, glide: 0.25, tune: 0.35, diction: 0.6, legato: 0.75, double: 0.0, harmony: 0.0, harmony_kind: 0 }),
    ("Giant", VoiceCfg { singer: 3, octave: -1, formant: -3.5, breath: 0.15, bright: 0.45, power: 0.7, growl: 0.35, vib_depth: 0.25, vib_rate: 4.6, vib_delay: 0.4, glide: 0.4, tune: 0.4, diction: 0.6, legato: 0.85, double: 0.2, harmony: 0.2, harmony_kind: 4 }),
];
