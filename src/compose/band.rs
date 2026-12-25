//! Who plays: picks a line-up for a song.
//!
//! Instruments are never drawn one by one. A genre has a handful of bands, each a set of players that belong
//! together; a band is chosen to suit the song's groove, purpose and energy, and then every chair is filled
//! by the candidate that suits the notes written for it, the part's job, and the players already seated.
//! The family table `PAIRS` was counted from about 9,600 transcribed songs (see docs/THEORY.md).

use super::profile::{Bass, Comp, Drum};
use super::*;
use crate::audio::instruments::{self, Inst};

/// Lead, counter, chords, pad, arpeggio, bass, drums, percussion: candidates as "id" or "id:weight".
pub struct Band {
    pub genre: &'static str,
    pub name: &'static str,
    pub weight: f32,
    /// -1 for calm songs only, 1 for full-power songs only, 0 for any.
    pub power: f32,
    pub drums: &'static [Drum],
    pub comp: &'static [Comp],
    pub cast: [&'static str; 8],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum Fam { AcBass, AcGtr, Brass, Choir, Church, Clean, Dist, ElBass, EPiano, Ethnic, Harp, Harpsi, JazzGtr, Lead, Mallet, Organ, Pad, Piano, Sax, SynBass, Strings, SynBrass, SynStr, Wood, Chip, Kit }

/// How often two families share a song, in percent of what chance would give within the same genre.
#[rustfmt::skip]
const PAIRS: [[u16; 24]; 24] = [
    [100, 120, 139, 84, 111, 75, 55, 20, 84, 108, 135, 74, 135, 48, 116, 93, 76, 105, 110, 29, 106, 65, 70, 111],
    [120, 100, 91, 108, 93, 98, 100, 108, 109, 116, 93, 80, 118, 79, 102, 100, 102, 97, 93, 65, 112, 77, 102, 114],
    [139, 91, 100, 104, 128, 113, 87, 101, 108, 100, 155, 122, 111, 87, 120, 121, 84, 104, 166, 86, 114, 110, 92, 118],
    [84, 108, 104, 100, 84, 119, 114, 108, 111, 99, 116, 115, 113, 119, 120, 120, 127, 106, 111, 123, 112, 126, 122, 122],
    [111, 93, 128, 84, 100, 100, 126, 100, 82, 127, 108, 152, 71, 121, 139, 136, 115, 82, 106, 107, 90, 92, 109, 81],
    [75, 98, 113, 119, 100, 100, 133, 118, 115, 110, 65, 108, 114, 109, 99, 137, 109, 92, 130, 94, 93, 105, 102, 98],
    [55, 100, 87, 114, 126, 133, 100, 120, 85, 87, 65, 103, 102, 120, 84, 126, 107, 89, 110, 93, 89, 114, 101, 97],
    [20, 108, 101, 108, 100, 118, 120, 100, 113, 105, 89, 103, 105, 99, 102, 109, 105, 98, 109, 46, 106, 97, 104, 101],
    [84, 109, 108, 111, 82, 115, 85, 113, 100, 92, 110, 113, 118, 95, 121, 97, 116, 80, 107, 99, 120, 119, 113, 110],
    [108, 116, 100, 99, 127, 110, 87, 105, 92, 100, 106, 109, 120, 101, 101, 97, 92, 95, 82, 109, 94, 91, 102, 107],
    [135, 93, 155, 116, 108, 65, 65, 89, 110, 106, 100, 121, 98, 64, 158, 56, 120, 96, 91, 82, 159, 110, 122, 163],
    [74, 80, 122, 115, 152, 108, 103, 103, 113, 109, 121, 100, 79, 129, 134, 128, 111, 87, 104, 146, 95, 157, 126, 105],
    [135, 118, 111, 113, 71, 114, 102, 105, 118, 120, 98, 79, 100, 76, 107, 123, 93, 99, 113, 72, 100, 86, 101, 99],
    [48, 79, 87, 119, 121, 109, 120, 99, 95, 101, 64, 129, 76, 100, 97, 117, 139, 88, 86, 187, 95, 151, 135, 83],
    [116, 102, 120, 120, 139, 99, 84, 102, 121, 101, 158, 134, 107, 97, 100, 96, 126, 97, 96, 121, 121, 127, 123, 101],
    [93, 100, 121, 120, 136, 137, 126, 109, 97, 97, 56, 128, 123, 117, 96, 100, 96, 98, 133, 116, 78, 111, 99, 92],
    [76, 102, 84, 127, 115, 109, 107, 105, 116, 92, 120, 111, 93, 139, 126, 96, 100, 96, 87, 157, 112, 143, 117, 116],
    [105, 97, 104, 106, 82, 92, 89, 98, 80, 95, 96, 87, 99, 88, 97, 98, 96, 100, 108, 92, 110, 89, 102, 97],
    [110, 93, 166, 111, 106, 130, 110, 109, 107, 82, 91, 104, 113, 86, 96, 133, 87, 108, 100, 101, 99, 104, 95, 83],
    [29, 65, 86, 123, 107, 94, 93, 46, 99, 109, 82, 146, 72, 187, 121, 116, 157, 92, 101, 100, 98, 204, 167, 100],
    [106, 112, 114, 112, 90, 93, 89, 106, 120, 94, 159, 95, 100, 95, 121, 78, 112, 110, 99, 98, 100, 101, 98, 120],
    [65, 77, 110, 126, 92, 105, 114, 97, 119, 91, 110, 157, 86, 151, 127, 111, 143, 89, 104, 204, 101, 100, 166, 103],
    [70, 102, 92, 122, 109, 102, 101, 104, 113, 102, 122, 126, 101, 135, 123, 99, 117, 102, 95, 167, 98, 166, 100, 111],
    [111, 114, 118, 122, 81, 98, 97, 101, 110, 107, 163, 105, 99, 83, 101, 92, 116, 97, 83, 100, 120, 103, 111, 100]
];

const fn b(genre: &'static str, name: &'static str, weight: f32, power: f32, drums: &'static [Drum], comp: &'static [Comp], cast: [&'static str; 8]) -> Band { Band { genre, name, weight, power, drums, comp, cast } }

/// Every line-up is one you could book for the genre. The first name in a list is the usual choice.
#[rustfmt::skip]
pub const BANDS: &[Band] = &[
    // --- Pop
    b("Pop", "Acoustic pop band", 3.0, -0.3, &[Drum::Rock, Drum::Soul, Drum::HalfTime], &[Comp::Strum, Comp::Broken, Comp::Ballad],
        ["piano:3 bridge_gtr:2 cleangtr:2 solo_violin flute", "strings:3 violins:2 cellos:2 oohs", "steel:5 piano:3", "strings:4 slowstrings:3 oohs", "steel:3 nylon:3 piano:2 glock:0.6", "fingerbass:3 flat_bass:3 fretless", "kit_standard:3 kit_room:2 kit_cajon:1.5", "perc_live:3 perc_world"]),
    b("Pop", "Electronic pop set-up", 4.0, 0.3, &[Drum::House, Drum::Dembow, Drum::Synthwave, Drum::HalfTime], &[Comp::Stab, Comp::Pump, Comp::Quarter, Comp::Block],
        ["soft_lead:3 saw_lead:3 square_lead:2 supersaw", "pluck:3 soft_lead:2 string_machine:2", "piano:3 stage_piano:2 epiano:2 poly_brass", "warm_pad:4 analog_strings:3 wide_strings:2 string_machine:2", "pluck:5 digital_pluck:3", "round_bass:3 warm_bass:3 rubber_bass:2 saw_bass", "kit_909:4 kit_808:2 kit_analog", "perc_electro:3 perc_live"]),
    b("Pop", "Guitar pop band", 3.0, 0.4, &[Drum::Rock, Drum::Soul, Drum::HalfTime], &[Comp::Strum, Comp::Quarter, Comp::Stab, Comp::Block],
        ["bridge_gtr:3 drive_gtr:3 cleangtr:2 piano", "strings:2 bridge_gtr:2 rockorgan leslie_organ", "piano:3 steel:3 cleangtr:3 stage_piano", "strings:2 analog_strings:2 leslie_organ:1.5 warm_pad", "cleangtr:4 bridge_gtr:3 steel", "fingerbass:3 pickbass:2 round_wound:2", "kit_rock:3 kit_standard:3 kit_room:2", "perc_live"]),
    b("Pop", "Piano ballad with strings", 1.6, -0.7, &[Drum::HalfTime, Drum::Soul, Drum::Rock], &[Comp::Ballad, Comp::Broken, Comp::Block, Comp::Quarter],
        ["solo_violin:2 cello:2 flute:2 piano:2", "cellos:2 violins:2 horns oohs", "piano:6 epiano:2", "strings:4 slowstrings:4 choir", "nylon:2 harp:2 piano", "fretless:2 fingerbass:3 flat_bass", "kit_room:2 kit_standard:2 kit_brush", "perc_live"]),
    // --- Rock
    b("Rock", "Classic rock quartet", 4.0, 0.3, &[Drum::Rock, Drum::Shuffle, Drum::Funk], &[Comp::Chug, Comp::Stab, Comp::Block],
        ["lead_gtr:4 drive_gtr:3 overdrive:2 harmonica:0.4", "leslie_organ:3 rockorgan:2 drive_gtr", "amp_crunch:5 overdrive:2 amp_heavy", "leslie_organ:3 rockorgan:3 strings", "bridge_gtr:3 cleangtr:3 steel", "pickbass:3 round_wound:3 bridge_pick:2", "kit_rock:5 kit_power:2 kit_standard:2", "perc_live"]),
    b("Rock", "Folk-rock band", 2.0, -0.4, &[Drum::Rock, Drum::HalfTime, Drum::Shuffle], &[Comp::Strum, Comp::Broken],
        ["bridge_gtr:3 cleangtr:2 harmonica:1.5 drive_gtr:1.5 piano", "strings:2 cellos leslie_organ:2 oohs", "steel:6 bridge_gtr:2", "strings:3 leslie_organ:2 slowstrings", "steel:3 cleangtr:3 nylon mandolin", "fingerbass:3 flat_bass:2 round_wound", "kit_standard:3 kit_room:3 kit_rock", "perc_live"]),
    b("Rock", "Two guitars, bass and drums", 3.0, 0.6, &[Drum::Rock, Drum::HalfTime], &[Comp::Chug, Comp::Stab],
        ["lead_gtr:4 drive_gtr:3 distgtr:2", "drive_gtr:3 bridge_gtr:2 overdrive", "amp_heavy:4 amp_crunch:4", "analog_strings:1 strings:2 rockorgan:2", "bridge_gtr:3 cleangtr:3 mutegtr:2", "pickbass:4 bridge_pick:3 growly_bass", "kit_rock:6 kit_power:3", "perc_live"]),
    b("Rock", "Piano rock band", 1.2, 0.0, &[Drum::Rock, Drum::Shuffle, Drum::HalfTime], &[Comp::Block, Comp::Strum, Comp::Broken, Comp::Stab],
        ["drive_gtr:3 bridge_gtr:2 tenorsax:0.8 lead_gtr:2", "leslie_organ:2 strings:2 bridge_gtr", "piano:5 stage_piano:2 upright_piano", "leslie_organ:3 strings:3", "cleangtr:3 bridge_gtr:2 piano", "fingerbass:3 pickbass:2 round_wound:2", "kit_rock:3 kit_standard:3 kit_room", "perc_live"]),
    // --- Metal
    b("Metal", "Metal band", 5.0, 0.4, &[], &[],
        ["lead_gtr:5 distgtr:3", "distgtr:3 drive_gtr:3 lead_gtr:2", "amp_heavy:8 distgtr:1.5", "choir_pad:2 dark_pad:2 strings:2 analog_strings", "cleangtr:3 bridge_gtr:2 mutegtr:2", "pickbass:4 bridge_pick:4 growly_bass:3", "kit_power:4 kit_rock:4", "perc_orch"]),
    b("Metal", "Symphonic metal band", 2.0, 0.0, &[], &[],
        ["lead_gtr:4 violins:1.5 distgtr:2", "violins:3 choir:2 horns", "amp_heavy:8", "choir:3 strings:4", "spiccato:3 harpsi:1.5 piano:1.5 cleangtr", "pickbass:4 bridge_pick:3", "kit_power:4 kit_rock:3", "perc_orch:3 kit_taiko"]),
    // --- House
    b("House", "Classic piano house", 3.0, 0.3, &[], &[Comp::Stab, Comp::Montuno, Comp::Pump],
        ["saw_lead:2 perc_organ:2 soft_lead:2 pluck", "violins:1 string_machine:2 pluck:2", "piano:6 stage_piano:2 perc_organ:2", "analog_strings:3 string_machine:3 warm_pad:2", "pluck:4 digital_pluck:2", "organ_bass:3 lately_bass:3 round_bass", "kit_909:6 kit_analog", "perc_live:2 perc_electro:3"]),
    b("House", "Deep house rig", 3.0, -0.3, &[], &[Comp::Stab, Comp::Pump, Comp::Gate],
        ["soft_lead:3 wurli:2 epiano:2 breathy_alto:0.8", "pluck:2 vibes:1 soft_lead:2 flute:0.4", "epiano:4 fm_ep:3 wurli:2 dub_stab:3", "warm_pad:5 air_pad:2 sweep_pad", "pluck:3 digital_pluck:2 fm_bell", "sub:3 round_bass:3 organ_bass:2 warm_bass:2", "kit_909:5 kit_808", "perc_live:3 perc_electro:3"]),
    b("House", "Main-room synths", 2.0, 0.7, &[], &[Comp::Stab, Comp::Gate, Comp::Pump],
        ["supersaw:4 saw_lead:3 square_lead", "pluck:3 saw_lead:2 power_brass", "supersaw:3 piano:2 power_brass:1.5 dub_stab", "wide_strings:3 warm_pad:3 sweep_pad:2", "pluck:5 digital_pluck:3", "saw_bass:3 rubber_bass:3 round_bass:2", "kit_909:5 kit_techno", "perc_electro"]),
    // --- Techno
    b("Techno", "Warehouse machines", 4.0, 0.3, &[], &[],
        ["square_lead:3 saw_lead:3 digital_pluck", "digital_pluck:3 fm_bell square_lead:2 soft_lead:2", "dub_stab:6 poly_brass", "dark_pad:4 sweep_pad:3", "digital_pluck:4 pluck:3 acid:2", "acid:3 saw_bass:3 rubber_bass:2 sub:1.5", "kit_techno:5 kit_909:3", "perc_electro"]),
    b("Techno", "Melodic techno rig", 2.5, -0.3, &[], &[],
        ["saw_lead:3 soft_lead:3 pluck:2", "fm_bell:2 pluck:2 soft_lead", "dub_stab:3 fm_ep:2 pluck:2", "warm_pad:3 sweep_pad:3 dark_pad:2 bowed_pad", "pluck:5 digital_pluck:3 fm_bell", "round_bass:3 saw_bass:2 sub:2 moog_bass:2", "kit_techno:3 kit_909:4", "perc_electro"]),
    // --- Trance
    b("Trance", "Uplifting trance rig", 4.0, 0.3, &[], &[],
        ["supersaw:6 saw_lead:3", "pluck:3 strings violins saw_lead:2 soft_lead:2", "supersaw:4 pluck:2 piano:1.5", "wide_strings:3 analog_strings:2 choir_pad:2 warm_pad:3", "pluck:6 digital_pluck:2", "saw_bass:4 rubber_bass:3", "kit_909:5 kit_techno:2", "perc_electro"]),
    b("Trance", "Progressive trance rig", 2.0, -0.4, &[], &[],
        ["saw_lead:3 soft_lead:3 piano:1.5", "pluck:3 fm_bell:2 soft_lead", "pluck:3 supersaw:2 piano:2", "warm_pad:4 sweep_pad:3 air_pad:2", "pluck:5 digital_pluck:3", "round_bass:3 saw_bass:3 rubber_bass:2", "kit_909:5", "perc_electro"]),
    // --- Drum & Bass
    b("Drum & Bass", "Liquid drum & bass rig", 3.0, -0.3, &[], &[Comp::Block, Comp::Broken, Comp::Stab],
        ["soft_lead:3 epiano:2 piano:2 breathy_alto", "pluck:2 strings:2 epiano", "epiano:3 fm_ep:3 piano:3", "warm_pad:4 analog_strings:2 strings:2 air_pad", "pluck:4 digital_pluck:2 epiano", "sub:4 reese:2 warm_bass:2", "kit_dnb", "perc_live:2 perc_electro"]),
    b("Drum & Bass", "Neuro bass rig", 3.0, 0.5, &[], &[Comp::Stab, Comp::Gate],
        ["saw_lead:4 square_lead:3", "digital_pluck:3 saw_lead:2 square_lead:2 soft_lead:1.5 fm_bell", "dub_stab:5 poly_brass:1", "dark_pad:4 sweep_pad:3", "digital_pluck:4 pluck:3", "reese:7 saw_bass:2", "kit_dnb", "perc_electro"]),
    // --- Synthwave
    b("Synthwave", "Night-drive synths", 5.0, 0.1, &[], &[],
        ["saw_lead:4 square_lead:2 soft_lead:2", "analog_brass:2 soft_lead:2 fm_bell:1.5 saw_lead", "poly_brass:3 analog_brass:3 string_machine:2", "analog_strings:3 string_machine:3 warm_pad:3 wide_strings", "digital_pluck:3 pluck:4 fm_bell", "moog_bass:4 saw_bass:3 lately_bass:2 rubber_bass", "kit_gated:6 kit_analog", "perc_electro"]),
    b("Synthwave", "Eighties studio band", 2.0, 0.2, &[], &[],
        ["lead_gtr:2 tenorsax:2 saw_lead:3 solo_tenor", "power_brass:2 saw_lead:2 fm_bell", "fm_piano:3 stage_piano:3 poly_brass:2 analog_brass", "analog_strings:4 string_machine:3 warm_pad:2", "digital_pluck:3 pluck:3 fm_piano", "moog_bass:3 lately_bass:3 saw_bass:2", "kit_gated:6", "perc_electro"]),
    // --- Hip-Hop
    b("Hip-Hop", "Soul-sample loop", 4.0, 0.0, &[], &[],
        ["breathy_alto:1.5 trumpet:1.5 flute:2 epiano:2 wurli:2", "strings:3 mutetrumpet:1.5 vibes:1.5 oohs", "piano:4 epiano:3 wurli:3 old_piano", "strings:4 analog_strings:2 warm_pad:2", "epiano:2 neck_gtr:2 vibes:2 harp", "flat_bass:3 fingerbass:3 upright:2 double_bass", "kit_boombap:6 kit_vintage:2", "perc_live:2 perc_electro"]),
    b("Hip-Hop", "Producer's synth rack", 2.5, 0.4, &[], &[Comp::Stab, Comp::Block],
        ["square_lead:3 soft_lead:3 saw_lead", "strings:2 pluck:2 fm_bell", "epiano:2 piano:3 poly_brass:2 power_brass:1.5", "analog_strings:3 strings:2 dark_pad:2 warm_pad", "pluck:3 fm_bell:2 digital_pluck", "808:4 sub:3 moog_bass:2", "kit_808:3 kit_boombap:3 kit_trap", "perc_electro:2 perc_live"]),
    b("Hip-Hop", "Live band", 1.5, 0.0, &[Drum::Soul, Drum::BoomBap], &[Comp::Charleston, Comp::Stab],
        ["tenorsax:2 trumpet:2 neck_gtr:2 wurli:2", "brass:2 solo_tenor flute", "wurli:4 epiano:4 flat_gtr:1.5", "leslie_organ:2 strings:3 organ", "flat_gtr:3 neck_gtr:2 wurli", "flat_bass:4 fingerbass:3", "kit_vintage:4 kit_boombap:2", "perc_live"]),
    // --- Trap
    b("Trap", "Bells and 808", 4.0, 0.0, &[], &[],
        ["fm_bell:3 soft_lead:2 square_lead:2 pluck:2", "strings:2 choir:1.5 pluck:2 soft_lead", "piano:4 fm_bell:2 epiano:2 pluck", "dark_pad:4 choir_pad:2 warm_pad:2 strings", "pluck:3 fm_bell:3 digital_pluck:2", "808", "kit_trap:6 kit_808:2", "perc_electro"]),
    b("Trap", "Guitar trap", 2.0, -0.4, &[], &[Comp::Broken, Comp::Block],
        ["spanish_gtr:2 soft_lead:3 flute:1.5 nylon", "soft_lead:2 strings:2 flute", "nylon:3 spanish_gtr:3 bridge_gtr:3", "dark_pad:3 warm_pad:3", "bridge_gtr:3 nylon:3 pluck:2", "808", "kit_trap:5 kit_808:2", "perc_electro"]),
    b("Trap", "Orchestral trap", 2.0, 0.5, &[], &[Comp::Stab, Comp::Block],
        ["strings:1 violins:2 square_lead:2 brass:1.5", "brass:2 strings:2 choir", "strings:2 brass:2 piano:3", "choir:3 strings:3 dark_pad:2", "pizz:2 spiccato:2 fm_bell:2", "808", "kit_trap", "perc_electro"]),
    // --- Lo-Fi
    b("Lo-Fi", "Dusty electric piano", 5.0, 0.0, &[], &[],
        ["epiano:2 vibes:2 neck_gtr:3 soft_lead:1.5 breathy_alto", "flute:1.5 vibes:2 neck_gtr:2 mutetrumpet", "wurli:4 pianet:3 epiano:4 fm_ep", "warm_pad:4 strings:2 newage_pad", "neck_gtr:3 vibes:2 nylon:2 kalimba", "warm_bass:3 double_bass:2 flat_bass:3 sub", "kit_lofi:6 kit_boombap", "perc_live"]),
    b("Lo-Fi", "Old piano and vinyl", 3.0, -0.3, &[], &[Comp::Ballad, Comp::Broken, Comp::Block],
        ["old_piano:2 mutetrumpet:2 breathy_alto:2 clarinet:1.5 vibes", "cello:2 clarinet vibes:2 flute", "old_piano:4 upright_piano:4 piano", "strings:3 warm_pad:3 slowstrings", "nylon:3 musicbox:1.5 vibes:2 kalimba", "double_bass:3 upright:3 warm_bass:2", "kit_lofi:6 kit_brush", "perc_live"]),
    b("Lo-Fi", "Bedroom guitar", 3.0, 0.0, &[], &[Comp::Charleston, Comp::Broken, Comp::Stab],
        ["neck_gtr:4 bridge_gtr:2 epiano:2", "vibes:2 flute epiano:2", "neck_gtr:3 flat_gtr:3 nylon:3", "warm_pad:4 pianet air_pad:2", "nylon:3 bridge_gtr:2 kalimba", "flat_bass:3 warm_bass:3 sub", "kit_lofi:6 kit_vintage", "perc_live"]),
    // --- R&B / Soul
    b("R&B / Soul", "Classic soul band", 3.5, 0.2, &[Drum::Soul], &[Comp::Stab, Comp::Scratch, Comp::Charleston],
        ["tenorsax:3 breathy_alto:3 solo_tenor:2 trumpet neck_gtr", "brass:4 strings:2 flute", "wurli:4 epiano:2 piano:3 flat_gtr:2", "leslie_organ:4 strings:4", "flat_gtr:4 bridge_gtr:2 cleangtr:2", "flat_bass:5 fingerbass:3", "kit_vintage:4 kit_standard:2 kit_room", "perc_live"]),
    b("R&B / Soul", "Smooth R&B", 3.5, -0.3, &[Drum::HalfTime, Drum::Soul, Drum::BoomBap], &[Comp::Ballad, Comp::Block, Comp::Charleston],
        ["breathy_alto:3 solo_soprano:2 neck_gtr:2 soft_lead:2 flute", "strings:3 flute oohs:2 neck_gtr", "epiano:5 fm_ep:4 fm_piano:2 piano", "warm_pad:4 strings:3 analog_strings:2", "epiano:2 nylon:2 cleangtr:3 harp", "fretless:3 warm_bass:3 fingerbass:3", "kit_room:3 kit_808:2 kit_standard:2", "perc_live"]),
    b("R&B / Soul", "Modern R&B set-up", 2.0, 0.0, &[Drum::Trap, Drum::HalfTime, Drum::BoomBap], &[],
        ["soft_lead:4 bridge_gtr:1.5 epiano", "pluck:2 soft_lead:2 oohs:2", "epiano:3 pianet:2 fm_ep:3", "warm_pad:4 choir_pad:2 air_pad:2", "pluck:3 bridge_gtr:2 digital_pluck", "sub:3 808:3 round_bass:2", "kit_trap:3 kit_808:4", "perc_electro:2 perc_live"]),
    // --- Funk / Disco
    b("Funk / Disco", "Funk band with horns", 4.0, 0.2, &[Drum::Funk], &[Comp::Scratch, Comp::Stab],
        ["tenorsax:3 altosax:2 trumpet:2 leslie_organ:1.5 solo_tenor:2", "brass:6 bari_sax", "flat_gtr:4 clav:4 cleangtr:2 wurli:2", "leslie_organ:4 organ:2 strings", "clav:3 flat_gtr:3 mutegtr:2", "slapbass:4 fingerbass:3 round_wound:2", "kit_vintage:5 kit_standard:2 kit_studio", "perc_live"]),
    b("Funk / Disco", "Disco orchestra", 3.5, 0.3, &[Drum::Disco], &[Comp::Scratch, Comp::Stab],
        ["violins:3 altosax:2 trumpet flute:1.5", "brass:3 strings:3", "cleangtr:3 flat_gtr:3 epiano:2 piano:2 stage_piano", "strings:5 string_machine:3", "flat_gtr:3 clav:2 cleangtr:2", "fingerbass:4 round_wound:2 mute_bass:2", "kit_room:3 kit_vintage:3 kit_standard:2", "perc_live"]),
    b("Funk / Disco", "Synth-funk crew", 1.6, 0.3, &[], &[Comp::Stab, Comp::Scratch],
        ["saw_lead:3 square_lead:3 soft_lead", "power_brass:3 analog_brass:2 brass", "clavisynth:2 clav:3 wurli:2 poly_brass:2", "string_machine:4 analog_strings:2", "clav:2 pluck:2 digital_pluck", "moog_bass:5 slapbass:2 rubber_bass:2", "kit_808:2 kit_vintage:2 kit_909:2", "perc_electro perc_live:2"]),
    // --- Jazz
    b("Jazz", "Sax quartet", 5.0, 0.1, &[Drum::Swing], &[Comp::Charleston, Comp::Stab],
        ["solo_tenor:3 tenorsax:3 altosax:3 breathy_alto:2 solo_soprano", "trumpet:3 mutetrumpet:2 trombone", "piano:8 upright_piano", "strings:1 organ", "vibes:2 piano", "double_bass:5 upright:4", "kit_jazz:4 kit_studio:4", "perc_live"]),
    b("Jazz", "Trumpet quintet", 3.0, 0.1, &[Drum::Swing], &[Comp::Charleston, Comp::Stab],
        ["trumpet:4 mutetrumpet:3 vib_trumpet:2", "tenorsax:3 solo_tenor:3 trombone:2 altosax:2", "piano:8", "strings", "vibes piano", "double_bass:5 upright:4", "kit_jazz:4 kit_studio:4", "perc_live"]),
    b("Jazz", "Piano trio", 2.0, -0.4, &[Drum::Brushes, Drum::Swing], &[Comp::Charleston],
        ["piano", "vibes:2 neck_gtr:2 clarinet", "neck_gtr:3 jazzgtr:3 piano:1", "strings", "vibes", "double_bass:5 upright:4 fretless:0.5", "kit_brush:5 kit_jazz:2", "perc_live"]),
    b("Jazz", "Guitar and vibes quartet", 2.0, -0.2, &[Drum::Brushes, Drum::Swing], &[],
        ["neck_gtr:4 jazzgtr:4 vibes:3", "vibes:3 clarinet flute", "piano:4 vibes:1 epiano:2", "strings organ", "vibes", "double_bass:5 upright:4", "kit_brush:4 kit_jazz:3", "perc_live"]),
    b("Jazz", "Organ trio", 1.2, 0.3, &[Drum::Swing], &[Comp::Charleston, Comp::Stab],
        ["neck_gtr:4 jazzgtr:3 tenorsax:2 solo_tenor:2", "tenorsax:2 trumpet neck_gtr", "leslie_organ:2 perc_organ:3 organ:4", "leslie_organ", "neck_gtr", "organ_bass:3 double_bass:3", "kit_jazz:4 kit_studio:3", "perc_live"]),
    b("Jazz", "Bossa nova combo", 3.0, -0.3, &[Drum::Bossa], &[Comp::Bossa],
        ["flute:4 breathy_alto:3 solo_tenor:2 spanish_gtr:1.5", "flute:2 mutetrumpet:2 vibes:2", "nylon:4 spanish_gtr:5 piano:2", "strings:3 slowstrings", "vibes piano", "double_bass:4 upright:4", "kit_brush:3 kit_jazz:3", "perc_live"]),
    // --- Blues
    b("Blues", "Electric blues band", 4.0, 0.2, &[Drum::Shuffle, Drum::Rock], &[],
        ["drive_gtr:3 overdrive:3 bridge_gtr:3 harmonica:2.5", "harmonica:3 leslie_organ:2 tenorsax", "piano:3 amp_crunch:2 flat_gtr:2 leslie_organ:2", "leslie_organ:4 organ:3", "flat_gtr", "fingerbass:3 flat_bass:3 round_wound", "kit_standard:3 kit_room:2 kit_vintage:2", "perc_live"]),
    b("Blues", "Barroom piano blues", 2.0, -0.2, &[Drum::Brushes, Drum::Shuffle], &[Comp::Charleston, Comp::Stab],
        ["harmonica:3 old_piano:2 bridge_gtr:2 solo_tenor", "harmonica:2 clarinet trumpet", "old_piano:4 upright_piano:4 piano:2", "organ:3 leslie_organ:2", "steel", "double_bass:4 upright:4", "kit_brush:3 kit_jazz:2 kit_standard:2", "perc_live"]),
    b("Blues", "Horn section blues", 2.0, 0.4, &[Drum::Shuffle], &[],
        ["bridge_gtr:3 drive_gtr:2 tenorsax:3 solo_tenor:2", "brass:5 trumpet bari_sax", "piano:4 leslie_organ:2 flat_gtr:2", "leslie_organ:5 organ:2", "flat_gtr", "flat_bass:3 fingerbass:3 upright", "kit_standard:3 kit_vintage:3", "perc_live"]),
    // --- Country / Folk
    b("Country / Folk", "Nashville band", 3.5, 0.2, &[Drum::Train, Drum::Rock], &[Comp::Strum],
        ["fiddle:3 bridge_gtr:4 harmonica:1.5 mandolin", "fiddle:3 bridge_gtr:2 mandolin:2", "steel:8", "strings:3 organ:2", "banjo:3 steel:3 ganjo bridge_gtr", "fingerbass:4 flat_bass:3 mute_bass", "kit_standard:4 kit_room:2", "perc_live"]),
    b("Country / Folk", "Bluegrass group", 2.0, 0.2, &[Drum::None, Drum::Train], &[Comp::Strum, Comp::Broken],
        ["fiddle:4 mandolin:3 banjo:2", "mandolin:3 fiddle:3", "steel:8", "strings", "banjo:5 ganjo:2 mandolin", "upright:4 double_bass:4", "kit_brush:3 kit_cajon", "perc_live"]),
    b("Country / Folk", "Folk duo with guests", 2.5, -0.5, &[Drum::None, Drum::Brushes], &[Comp::Broken, Comp::Ballad, Comp::Strum],
        ["harmonica:2 fiddle:3 solo_violin:1.5 flute:1.5 piano", "cello:3 fiddle:2 button_acc", "steel:5 nylon:3 spanish_gtr", "strings:3 button_acc:2 slowstrings", "nylon:3 steel:4 mandolin", "upright:3 double_bass:4 flat_bass", "kit_brush:3 kit_cajon:2", "perc_live"]),
    // --- Reggae
    b("Reggae", "Roots reggae band", 5.0, 0.0, &[], &[],
        ["trombone:3 vib_trombone solo_tenor:2 harmonica:1.5 bridge_gtr:2", "trumpet:2 trombone:3 brass:2 leslie_organ", "bridge_gtr:4 cleangtr:4 piano:3", "organ:5 leslie_organ:3", "clav:3 mutegtr:4", "flat_bass:4 fingerbass:4 warm_bass", "kit_room:3 kit_standard:3 kit_vintage:2", "perc_live"]),
    b("Reggae", "Dub sound system", 2.5, -0.3, &[], &[],
        ["harmonica:3 flute:1.5 soft_lead:2 trombone:2", "trombone:2 flute vibes", "cleangtr:3 dub_stab:3 bridge_gtr:3", "organ:4 warm_pad:2", "mutegtr:3 clav:2 pluck", "warm_bass:3 sub:3 flat_bass:3", "kit_room:4 kit_vintage:2", "perc_live"]),
    // --- Latin
    b("Latin", "Salsa orchestra", 4.0, 0.4, &[Drum::Salsa], &[Comp::Montuno],
        ["trumpet:5 trombone:2 flute:2 vib_trumpet", "trombone:3 brass:4 trumpet:2", "piano:9", "strings", "marimba:1 piano:2 vibes", "double_bass:4 upright:4 fretless", "kit_standard:3 kit_studio:2", "perc_live"]),
    b("Latin", "Bossa and samba combo", 3.5, -0.4, &[Drum::Bossa], &[Comp::Bossa],
        ["flute:5 solo_tenor:2 breathy_alto:2 clarinet spanish_gtr", "flute:2 mutetrumpet vibes:2", "nylon:4 spanish_gtr:6 piano", "strings:4 slowstrings:2", "spanish_gtr:2 vibes piano", "double_bass:4 upright:3 fretless:2", "kit_brush:3 kit_studio:3", "perc_live"]),
    b("Latin", "Latin pop band", 2.5, 0.3, &[Drum::Dembow], &[Comp::Strum, Comp::Montuno],
        ["spanish_gtr:3 soft_lead:2 trumpet:2 flute", "strings:2 trumpet:2 button_acc", "piano:3 nylon:3 spanish_gtr:3 steel", "analog_strings:2 strings:3 warm_pad:2", "spanish_gtr:3 nylon:2 pluck:2 marimba", "fingerbass:3 round_bass:2 sub:1.5", "kit_808:3 kit_909 kit_cajon:1.5", "perc_live:3 perc_electro"]),
    b("Latin", "Tango and accordion group", 1.0, -0.2, &[Drum::Bossa, Drum::Salsa], &[Comp::Bossa, Comp::Strum],
        ["button_acc:4 solo_violin:3 accordion:2", "solo_violin:2 violins:2 cello", "piano:4 spanish_gtr:4", "strings:4", "spanish_gtr:3 piano", "double_bass:5 upright:2", "kit_brush:2 kit_cajon:3", "perc_live"]),
    // --- Classical
    b("Classical", "String orchestra", 3.0, 0.0, &[], &[],
        ["violins:4 solo_violin:4 violin:2", "violas:3 cellos:3 cello:2", "strings:3 pizz:2 piano:1 harpsi_it:0.8", "strings:4 violas:2 slowstrings:2", "pizz:3 harp:3 spiccato", "contrabass:4 solo_bass:2 pizz_bass", "kit_orch", "perc_orch"]),
    b("Classical", "Piano with orchestra", 3.5, 0.0, &[], &[Comp::Alberti, Comp::Broken, Comp::Quarter, Comp::Ballad],
        ["violins:3 flute:2 vib_oboe:2 clarinet:2 solo_violin:2", "clarinet:2 cellos:3 horns:2 violas", "piano:9", "strings:5 slowstrings:2", "harp:3 pizz:2", "contrabass:3 cello:2 solo_bass", "kit_orch", "perc_orch"]),
    b("Classical", "Woodwinds and strings", 2.5, -0.2, &[], &[],
        ["flute:3 exp_flute:3 oboe:2 vib_oboe:3 clarinet:3", "clarinet:3 bassoon:3 horns:2 violas", "harp:3 strings:2 pizz:2 piano:2", "strings:5 violas:2", "harp:4 pizz:2", "contrabass:4 pizz_bass:2", "kit_orch", "perc_orch"]),
    b("Classical", "Solo piano with a quartet", 2.0, -0.5, &[], &[Comp::Alberti, Comp::Broken, Comp::Ballad],
        ["piano", "solo_violin:3 cello:4", "piano", "strings:3 violas:2 cellos:2", "piano:1 harp:2", "cello:4 solo_bass:3", "kit_orch", "perc_orch"]),
    b("Classical", "Baroque ensemble", 1.6, 0.0, &[], &[Comp::Alberti, Comp::Broken, Comp::Quarter],
        ["alto_recorder:2 solo_violin:3 vib_oboe:3 violins:2", "vib_oboe:2 violas:2 cello:3 tenor_recorder", "harpsi_it:5 harpsi:4", "strings:4 ren_organ:2", "harpsi_it:2 pizz:2 harp", "cello:5 solo_bass:2 bassoon", "kit_orch", "perc_orch"]),
    // --- Cinematic
    b("Cinematic", "Full orchestra", 4.0, 0.3, &[], &[],
        ["violins:4 horns:4 brass:1 solo_violin", "cellos:4 horns:3 violas", "strings:5 brass:1.5 piano", "strings:4 slowstrings:2 choir:3 tremolo", "spiccato:5 harp:2 pizz:2", "contrabass:7", "kit_orch:3 kit_taiko:2", "perc_orch:3 kit_taiko:2"]),
    b("Cinematic", "Intimate score", 3.0, -0.6, &[], &[Comp::Broken, Comp::Ballad, Comp::Block],
        ["piano:4 cello:3 solo_violin:2 exp_flute vib_oboe:2", "cello:3 clarinet solo_horn violas:2", "piano:5 harp:3 strings:2", "slowstrings:5 strings:3 air_pad:2 choir", "harp:4 piano:3 celesta", "contrabass:5 cello:2 warm_bass", "kit_orch", "perc_orch"]),
    b("Cinematic", "Hybrid orchestra", 3.0, 0.5, &[], &[Comp::Pump, Comp::Chug, Comp::Block],
        ["violins:3 horns:3 choir:1.5 brass", "cellos:3 horns:2 violins", "strings:4 brass:2 power_brass", "choir:2 dark_pad:2 strings:3 sweep_pad:2", "spiccato:4 pluck:2 digital_pluck", "contrabass:3 saw_bass:2 sub:2 reese", "kit_taiko:4 kit_orch:2", "kit_taiko:2 perc_orch:3"]),
    b("Cinematic", "Fantasy ensemble", 1.6, -0.2, &[], &[],
        ["exp_flute:3 vib_oboe:3 solo_horn:2 solo_violin:2 tenor_recorder", "folk_harp clarinet:2 cellos:3 horns:2", "harp:3 folk_harp:3 strings:3", "strings:3 choir:4 slowstrings:2", "folk_harp:3 harp:3 celesta:2 psaltery", "contrabass:6", "kit_orch:3", "perc_orch"]),
    // --- Ambient
    b("Ambient", "Drifting synthesizers", 4.0, 0.0, &[], &[],
        ["soft_lead:3 glass_pad:1 epiano:2 fm_bell:2", "glass_pad:1 soft_lead:2 fm_bell:2 choir_pad", "warm_pad:2 epiano:3 newage_pad:3 glass_pad:3", "air_pad:3 warm_pad:3 sweep_pad:3 bowed_pad:3 choir_pad:2", "fm_bell:3 digital_pluck:1 epiano:2 glass_pad", "warm_bass:4 sub:4", "kit_808:2 kit_lofi", "perc_live perc_electro"]),
    b("Ambient", "Piano and long strings", 3.0, -0.3, &[], &[Comp::Broken, Comp::Ballad, Comp::Block],
        ["piano:4 cello:3 solo_violin:2 flute", "cello:3 vibes:2 violas:2", "piano:6 epiano:2 harp", "slowstrings:4 strings:2 air_pad:3 choir:2", "harp:3 piano:2 vibes:2 soft_vibes", "warm_bass:3 contrabass:3 solo_bass", "kit_brush:2 kit_808", "perc_live"]),
    b("Ambient", "Hang, harp and air", 2.0, -0.2, &[], &[Comp::Broken],
        ["flute:3 exp_flute:3 hang:2 kalimba", "hang:2 bowed_vibes:2 cello:2", "harp:3 nylon:3 epiano:2 hang", "air_pad:4 bowed_pad:3 warm_pad:3 newage_pad:2", "hang:4 kalimba:2 folk_harp:3 harp:2", "warm_bass:4 sub:3", "kit_cajon", "perc_live"]),
    // --- Chiptune
    b("Chiptune", "8-bit console", 5.0, 0.0, &[], &[],
        ["chip_pulse:5 chip_thin:3", "chip_thin:4 chip_pulse:2 chip_soft", "chip_soft:4 chip_arp:3", "chip_soft", "chip_arp:5 chip_thin", "chip_tri", "kit_chip", "kit_chip"]),
    b("Chiptune", "Console with a synth chip", 1.2, 0.3, &[], &[],
        ["square_lead:3 chip_pulse:3", "chip_thin:4 chip_pulse:2", "chip_soft:3 chip_arp:2 pluck", "chip_soft:3 string_machine", "chip_arp:4 digital_pluck", "chip_tri:4 fm_bass:2", "kit_chip:4 kit_analog", "kit_chip"]),
];

/// Extra colours a purpose calls for: function, genres, chair, candidates.
const GUESTS: &[(&str, &[&str], usize, &str)] = &[
    ("Children", &["Pop", "Country / Folk", "Classical", "Latin", "Reggae", "Funk / Disco"], 0, "alto_recorder:3 clarinet:3 xylophone:2 glock:2 flute:3"),
    ("Children", &["Pop", "Country / Folk", "Classical", "Latin", "Reggae", "Funk / Disco"], 1, "glock:3 xylophone:2 clarinet:3 pizz:2"),
    ("Children", &["Pop", "Country / Folk", "Latin", "Reggae"], 2, "tenor_uke:4 piano:3"),
    ("Children", &["Pop", "Country / Folk", "Latin", "Classical"], 4, "musicbox:2 glock:3 marimba:3 tenor_uke:3 pizz:2"),
    ("Ceremony", &["Pop", "Classical", "Cinematic", "Country / Folk", "R&B / Soul"], 0, "solo_violin:4 trumpet:2 cello:2"),
    ("Ceremony", &["Pop", "Classical", "Cinematic", "Country / Folk", "R&B / Soul"], 3, "strings:5 slowstrings:2"),
    ("Ceremony", &["Classical", "Cinematic"], 2, "church:2 harp:3 piano:4"),
    ("Relaxation", &["Pop", "Classical", "Ambient", "Lo-Fi", "Country / Folk", "Cinematic"], 4, "harp:3 kalimba:2 folk_harp:2"),
    ("Relaxation", &["Ambient", "Cinematic"], 0, "panflute:2 exp_flute:3"),
    ("Relaxation", &["Ambient"], 1, "wine_glasses:1.5 bowed_vibes:2"),
    ("Video game", &["Cinematic"], 0, "ocarina:1.5 exp_flute:2"),
    ("Theme / intro jingle", &["Pop"], 1, "glock:2 brass:2"),
];

use Fam::*;
pub fn fam(i: &Inst) -> Fam {
    match &*i.id {
        "epiano" | "fm_ep" | "fm_piano" | "wurli" | "pianet" => EPiano,
        "piano" | "upright_piano" | "stage_piano" | "old_piano" => Piano,
        "clav" | "clavisynth" | "harpsi" | "harpsi_it" => Harpsi,
        "church" | "ren_organ" => Church, "organ" | "rockorgan" | "perc_organ" | "leslie_organ" => Organ,
        "accordion" | "button_acc" | "harmonica" | "fiddle" | "banjo" | "ganjo" | "mandolin" | "sitar" | "koto" | "strumstick" | "dan_tranh" => Ethnic,
        "nylon" | "steel" | "ukulele" | "tenor_uke" | "spanish_gtr" => AcGtr,
        "jazzgtr" | "neck_gtr" => JazzGtr, "cleangtr" | "mutegtr" | "flat_gtr" | "bridge_gtr" => Clean,
        "overdrive" | "distgtr" | "drive_gtr" | "lead_gtr" | "amp_crunch" | "amp_heavy" => Dist,
        "harp" | "folk_harp" | "psaltery" => Harp,
        "poly_brass" | "analog_brass" | "power_brass" => SynBrass, "string_machine" | "analog_strings" | "wide_strings" => SynStr, "choir_pad" => Choir,
        "sopsax" | "altosax" | "tenorsax" | "warm_tenor" | "saxello" | "breathy_alto" | "solo_tenor" | "solo_soprano" | "bari_sax" => Sax,
        "oboe" | "vib_oboe" | "clarinet" | "flute" | "exp_flute" | "panflute" | "piccolo" | "alto_recorder" | "tenor_recorder" | "ocarina" | "bassoon" => Wood,
        "upright" | "double_bass" | "pizz_bass" | "solo_bass" => AcBass, "contrabass" => Strings,
        "fingerbass" | "pickbass" | "fretless" | "slapbass" | "growly_bass" | "flat_bass" | "mute_bass" | "round_wound" | "bridge_pick" => ElBass,
        "pluck" | "digital_pluck" | "dub_stab" => Lead,
        _ => match i.cat { "Keys" => Piano, "Mallets & bells" => Mallet, "Guitars & plucked" => AcGtr, "Strings" => Strings, "Brass & winds" => Brass, "Voices" => Choir, "Synth leads" => Lead, "Synth pads" => Pad, "Basses" => SynBass, "Chip" => Chip, "Drum kits" | "Percussion" | instruments::MY_KITS => Kit, _ => Piano },
    }
}

/// How a sound behaves in time: seconds it needs to speak, and seconds it rings (0 = as long as the key is held).
fn body(i: &Inst, f: Fam) -> (f32, f32) {
    match &*i.id {
        "slowstrings" | "air_pad" | "sweep_pad" => return (0.6, 0.0), "warm_pad" | "dark_pad" | "bowed_pad" | "bowed_vibes" | "wine_glasses" | "newage_pad" => return (0.4, 0.0), "glass_pad" | "string_machine" => return (0.2, 0.0),
        "pizz" | "pizz_bass" | "xylophone" => return (0.0, 0.4), "spiccato" | "mutegtr" | "mute_bass" => return (0.0, 0.35), "marimba" | "balafon" | "dub_stab" | "chip_arp" => return (0.0, 0.7),
        "banjo" | "ganjo" | "ukulele" | "tenor_uke" | "strumstick" | "mandolin" | "clav" | "koto" => return (0.0, 0.9), "pluck" | "digital_pluck" => return (0.0, 0.6),
        "kalimba" | "kalimba_tz" | "mbira" | "musicbox" | "glock" | "steeldrum" | "celesta" => return (0.0, 1.3), "fm_bell" | "hang" | "upright" | "double_bass" => return (0.0, 1.8),
        "lead_gtr" | "drive_gtr" | "overdrive" | "distgtr" | "amp_crunch" | "amp_heavy" => return (0.0, 5.0), "tremolo" => return (0.25, 0.0), _ => {}
    }
    match f { Strings => (0.13, 0.0), SynStr | Choir => (0.18, 0.0), Pad => (0.4, 0.0), Harp | AcGtr | Clean | JazzGtr => (0.0, 2.2), Harpsi => (0.0, 1.6), Mallet => (0.0, 1.8), Piano | EPiano => (0.0, 3.5), AcBass => (0.0, 1.8), ElBass => (0.0, 3.5), Brass | Church => (0.06, 0.0), _ => (0.0, 0.0) }
}

/// Sounds for as long as the key is held.
pub fn sustains(id: &str) -> bool { let i = instruments::get(id); body(&i, fam(&i)).1 == 0.0 }

/// Instruments that sound one note at a time cannot be asked for chords.
fn solo_only(i: &Inst, f: Fam) -> bool { matches!(f, Sax | Wood) || f == Brass && i.id != "brass" && i.id != "horns" || matches!(&*i.id, "harmonica" | "fiddle" | "violin" | "cello" | "solo_violin" | "saw_lead" | "square_lead" | "soft_lead") || matches!(f, AcBass | ElBass | SynBass) }

/// What the notes of a part ask of an instrument.
pub struct Need { pitches: Vec<i32>, held: f32, quick: f32, chords: bool }
impl Need {
    pub fn of(song: &Song, notes: &[Note]) -> Option<Need> {
        if notes.is_empty() { return None }
        let step = (notes.len() / 240).max(1);
        let mut d: Vec<f32> = notes.iter().step_by(step).map(|n| (song.secs(n.start + n.dur) - song.secs(n.start)) as f32).collect(); d.sort_by(f32::total_cmp);
        let pitches: Vec<i32> = notes.iter().step_by(step).map(|n| n.pitch).collect();
        let mut on: Vec<i64> = notes.iter().map(|n| (n.start * 8.0).round() as i64).collect(); on.dedup();
        Some(Need { held: d[d.len() / 2], quick: d[d.len() / 5], chords: notes.len() as f32 > on.len() as f32 * 1.6, pitches })
    }
    /// 1 = the part lies naturally on this instrument, 0 = unplayable.
    pub fn fit(&self, i: &Inst) -> f32 {
        let f = fam(i); if f == Kit { return 1.0 }
        let mut s = 1.0;
        if self.chords && solo_only(i, f) { return 0.0 }
        // Range, after the octave shift the mixer would make.
        let k = [0, 12, -12, 24, -24].into_iter().min_by_key(|k| self.pitches.iter().map(|p| (i.lo - p - k).max(p + k - i.hi).max(0)).sum::<i32>()).unwrap();
        let off = self.pitches.iter().filter(|p| **p + k < i.lo || **p + k > i.hi).count() as f32 / self.pitches.len() as f32;
        s *= (1.0 - off).powi(8) * match k.abs() { 0 => 1.0, 12 => 0.8, _ => 0.4 };
        // Long notes need sustain, quick notes need a quick attack.
        let (speak, ring) = body(i, f);
        if ring > 0.0 && self.held > ring { s *= (ring / self.held).powf(1.2) }
        if speak > 0.0 && self.quick < speak * 1.6 { s *= (self.quick / (speak * 1.6)).powi(2) }
        s
    }
}

/// Seldom or never heard together scores below 1, natural partners above.
fn together(a: Fam, b: Fam) -> f32 {
    if a == Kit || b == Kit { return 1.0 }
    if a == Chip || b == Chip { return if a == b { 1.0 } else { 0.8 } }
    (PAIRS[a as usize][b as usize] as f32 / 100.0).powf(1.5).clamp(0.3, 1.8)
}

/// The groove, the comping figure and the bass style each have instruments they were invented on.
fn idiom(song: &Song, role: usize, i: &Inst, f: Fam) -> f32 {
    use Comp as C; use Bass as L; use Drum as D;
    let id = &*i.id;
    match role {
        2 => match song.styles.comp {
            Some(C::Strum) => match f { AcGtr => 3.0, Clean | JazzGtr => 1.3, Dist => 1.0, _ => 0.45 },
            Some(C::Chug) => match f { Dist => 4.0, Clean => 1.2, Strings => 1.0, _ => 0.4 },
            Some(C::Scratch) => match f { Clean => 3.0, Harpsi => 2.5, _ => 0.4 },
            Some(C::Skank) => match f { Clean => 2.0, Organ | Piano => 1.2, Lead => 1.0, _ => 0.5 },
            Some(C::Montuno) => match f { Piano => 3.0, _ => 0.5 }, Some(C::Bossa) => match f { AcGtr => 3.0, JazzGtr => 1.5, _ => 0.6 },
            Some(C::Alberti) => match f { Piano | Harpsi => 3.0, Harp => 1.5, _ => 0.3 }, Some(C::Ballad) => match f { Piano | EPiano => 3.0, Harp | AcGtr => 1.2, _ => 0.4 },
            Some(C::Charleston) => match f { Piano | EPiano | Organ | JazzGtr => 1.6, Clean => 1.0, _ => 0.6 }, Some(C::Broken) => match f { Piano | Harp | AcGtr | EPiano | Clean | JazzGtr | Chip => 1.8, Lead | Mallet => 1.0, _ => 0.4 },
            Some(C::Gate | C::Pump) => match f { Lead | SynBrass | SynStr | Strings | Pad => 1.6, _ => 0.9 }, Some(C::Block) => match f { Organ | Pad | SynStr | Strings | SynBrass | EPiano | Piano => 1.4, _ => 0.9 },
            Some(C::Quarter) => match f { Piano | EPiano => 1.8, _ => 0.9 }, Some(C::Stab) => match f { Piano | EPiano | SynBrass | Brass | Organ | Dist | Lead => 1.3, _ => 0.8 },
            None => 1.0,
        },
        5 => match song.styles.bass {
            Some(L::Walking | L::Tumbao) => match f { AcBass => 2.5, _ => 0.7 }, Some(L::Sub808) => match id { "808" => 4.0, "sub" => 2.0, _ => 0.4 }, Some(L::Reese) => if id == "reese" { 5.0 } else { 0.5 },
            Some(L::Acid) => if id == "acid" { 6.0 } else { 0.5 }, Some(L::Pedal | L::Root) => match f { SynBass | Strings | ElBass => 1.2, _ => 0.9 }, Some(L::Arp | L::Offbeat) => match f { SynBass => 1.8, _ => 0.8 },
            Some(L::Dub) => match id { "flat_bass" | "warm_bass" | "sub" => 1.8, _ => 1.0 }, Some(L::Octave) => match f { SynBass => 1.5, ElBass => 1.3, _ => 0.7 }, _ => 1.0,
        },
        6 => match song.styles.drums {
            Some(D::Brushes) => if id == "kit_brush" { 5.0 } else { 0.5 }, Some(D::Swing) => if matches!(id, "kit_jazz" | "kit_studio") { 3.0 } else { 0.6 }, Some(D::Bossa) => if matches!(id, "kit_brush" | "kit_jazz" | "kit_studio") { 2.0 } else { 0.8 },
            Some(D::Trap) => if matches!(id, "kit_trap" | "kit_808") { 3.0 } else { 0.4 }, Some(D::BoomBap) => if matches!(id, "kit_boombap" | "kit_vintage") { 2.0 } else { 0.6 }, Some(D::House | D::Trance | D::Dembow) => if matches!(id, "kit_909" | "kit_808" | "kit_analog") { 2.0 } else { 0.6 },
            Some(D::Synthwave) => if matches!(id, "kit_gated" | "kit_909") { 2.0 } else { 0.6 }, Some(D::Rock | D::Shuffle | D::Train | D::Soul) => if matches!(id, "kit_909" | "kit_808" | "kit_analog" | "kit_trap") { 0.4 } else { 1.3 }, _ => 1.0,
        },
        _ => 1.0,
    }
}

/// The purpose of the music leans on some sounds and keeps others out.
fn purpose(song: &Song, role: usize, i: &Inst, f: Fam) -> f32 {
    let front = role < 2; let id = &*i.id;
    match song.function().name {
        "Dance" | "Workout" => match f { Lead | SynBass | SynBrass | Dist | Brass => 1.4, Wood | Harp => 0.5, _ => 1.0 },
        "Movie / TV scene" => match f { Strings | Piano | Choir | Harp | Pad => 1.4, Brass if front => 1.2, _ => 1.0 },
        "Trailer / advert" => match f { Brass | Strings | Dist | Choir | SynBrass => 1.5, Harp => 0.7, _ => if id == "kit_taiko" { 1.6 } else { 1.0 } },
        // Speech lives where reeds, brass and bright leads shout.
        "Podcast / background" => match f { Sax | Brass | Dist | Choir if front => 0.35, Lead if front && id != "soft_lead" => 0.5, EPiano | JazzGtr | AcGtr | Clean | Piano => 1.6, _ => 1.0 },
        "Relaxation" | "Study / focus" => match f { Dist => 0.1, Brass | Organ => 0.4, Sax if front => 0.6, Lead if id != "soft_lead" && id != "pluck" => 0.4, Piano | EPiano | AcGtr | Harp | Pad | JazzGtr | Wood | Mallet => 1.5, _ => 1.0 },
        "Children" => match f { Dist => 0.15, Mallet | Wood | AcGtr | Piano => 1.6, Sax => 0.6, _ => 1.0 },
        "Ceremony" => match f { Dist => 0.15, Strings | Piano | Harp | Church | Brass => 1.6, Lead | SynBass => 0.5, _ => 1.0 },
        "Video game" => match f { Lead | Mallet | Chip => 1.25, _ => 1.0 },
        "Performance" => match f { Dist | Sax | Brass | Piano if front => 1.25, _ => 1.0 },
        _ => 1.0,
    }
}

fn parse(s: &'static str) -> impl Iterator<Item = (&'static str, f32)> { s.split_whitespace().map(|x| x.split_once(':').map_or((x, 1.0), |(a, b)| (a, b.parse().unwrap()))) }

/// Candidates for a chair with the weight each has in this song.
fn candidates(song: &Song, band: &Band, role: usize) -> Vec<(&'static str, f32)> {
    let mut v: Vec<(&str, f32)> = parse(band.cast[role]).collect();
    for (_, _, _, l) in GUESTS.iter().filter(|x| x.0 == song.function().name && x.1.contains(&band.genre) && x.2 == role) {
        for (id, w) in parse(l) { if let Some(x) = v.iter_mut().find(|x| x.0 == id) { x.1 += w } else { v.push((id, w)) } }
    }
    v
}

/// How well an instrument serves one chair beside the players already seated.
fn judge(song: &Song, role: usize, need: Option<&Need>, i: &Inst, seated: &[(usize, Inst)]) -> f32 {
    let f = fam(i);
    let mut s = need.map_or(1.0, |n| n.fit(i)) * idiom(song, role, i, f) * purpose(song, role, i, f);
    for (r, o) in seated {
        let g = fam(o);
        s *= together(f, g).powf(0.6);
        // Voices that move at the same time must be told apart. A pad may repeat the chords' family.
        if o.id == i.id && role != 6 && role != 7 && i.id != "chip_soft" { s *= if role == 0 || *r == 0 { 0.02 } else { 0.03 } }
        else if f == g && f != Kit && f != Chip && (body(i, f).1 > 0.0) == (body(o, g).1 > 0.0) && (role == 0 || *r == 0 || role == 1 || *r == 1) { s *= if matches!(f, Strings | Brass | Wood | Sax) { 0.7 } else if role == 5 || *r == 5 { 1.0 } else { 0.45 } }
    }
    s
}

fn suits(song: &Song, b: &Band) -> f32 {
    let mut w = b.weight;
    if !b.drums.is_empty() { w *= match song.styles.drums { Some(d) if !b.drums.contains(&d) => 0.25, _ => 1.6 } }
    if !b.comp.is_empty() { w *= match song.styles.comp { Some(c) if !b.comp.contains(&c) => 0.35, _ => 1.6 } }
    let f = song.function();
    let e = f.energy * 2.5 + (song.settings.bpm - song.genre().bpm.1 as f32) / 60.0;
    w * (-(b.power - e.clamp(-1.0, 1.0)).powi(2) * 1.1).exp()
}

/// The chairs are filled from the ones that define the band outwards.
const ORDER: [usize; 8] = [2, 5, 6, 0, 3, 4, 1, 7];

/// A complete line-up: the band and one instrument per role.
pub fn pick(song: &Song, r: &mut Rng) -> (&'static Band, [String; 8]) {
    let own: Vec<(&Band, f32)> = BANDS.iter().filter(|b| b.genre == song.genre().name).map(|b| (b, suits(song, b))).collect();
    let band = r.weighted(&own);
    let need: Vec<Option<Need>> = song.tracks.iter().map(|t| Need::of(song, t)).collect();
    let mut seated: Vec<(usize, Inst)> = vec![];
    for role in ORDER {
        let mut pool = candidates(song, band, role);
        // Brushes are a way of playing: whoever drums brings them along.
        if role == 6 && song.styles.drums == Some(Drum::Brushes) && !pool.iter().any(|x| x.0 == "kit_brush") { pool.push(("kit_brush", 4.0)) }
        // Nobody in this band can play the part well: ask the genre's other bands.
        let able = |id: &str| if taken(song, role, id, &seated) { 0.0 } else { need[role].as_ref().map_or(1.0, |n| n.fit(&instruments::get(id))) };
        if pool.iter().all(|x| able(x.0) < 0.6) { for (b, _) in &own { for (id, w) in candidates(song, b, role) { if !pool.iter().any(|x| x.0 == id) { pool.push((id, w * 0.5)) } } } }
        // The notes come first: whoever would struggle with them does not get the part while a colleague manages.
        let best = pool.iter().map(|x| able(x.0)).fold(0.0, f32::max);
        pool.retain(|x| able(x.0) >= best * 0.65);
        let mut v: Vec<(Inst, f32)> = pool.into_iter().map(|(id, w)| { let i = instruments::get(id); let s = w * judge(song, role, need[role].as_ref(), &i, &seated); (i, s) }).collect();
        // Clearly weaker candidates stay at home: variety comes from good alternatives.
        let top = v.iter().map(|x| x.1).fold(0.0, f32::max);
        if top <= 0.0 { let i = v.swap_remove(0).0; seated.push((role, i)); continue }
        v.retain(|x| x.1 > top * 0.12); for x in &mut v { x.1 = x.1.powf(1.2) }
        let mut t = r.f() * v.iter().map(|x| x.1).sum::<f32>();
        let k = v.iter().position(|x| { t -= x.1; t < 0.0 }).unwrap_or(0);
        seated.push((role, v.swap_remove(k).0));
    }
    seated.sort_by_key(|x| x.0);
    let mut it = seated.into_iter();
    (band, std::array::from_fn(|_| it.next().unwrap().1.id.to_string()))
}

/// Tune, answer, chords and arpeggio must be told apart, so no instrument does two of them. A pianist's two hands may, and the
/// three voices of a sound chip have to.
fn taken(song: &Song, role: usize, id: &str, seated: &[(usize, Inst)]) -> bool {
    let voice = |r: usize| matches!(r, 0 | 1 | 2 | 4) && !song.tracks[r].is_empty();
    song.genre().name != "Chiptune" && voice(role) && seated.iter().any(|(r, i)| i.id == id && voice(*r) && !(id == "piano" && matches!((role, *r), (0, 2) | (2, 0))))
}

/// Instruments of all this genre's bands for a role, best first, given what else is playing.
pub fn rank(song: &Song, role: usize, notes: &[Note], others: &[(usize, &str)]) -> Vec<String> {
    let need = Need::of(song, notes);
    let seated: Vec<(usize, Inst)> = others.iter().filter(|x| x.0 < 8 && instruments::exists(x.1)).map(|(r, id)| (*r, instruments::get(id))).collect();
    let mut v: Vec<(String, f32)> = vec![];
    for b in BANDS.iter().filter(|b| b.genre == song.genre().name) {
        let k = suits(song, b);
        for (id, w) in candidates(song, b, role) {
            let i = instruments::get(id); let s = if taken(song, role, id, &seated) { 0.0 } else { k * w * judge(song, role, need.as_ref(), &i, &seated) };
            if let Some(x) = v.iter_mut().find(|x| x.0 == id) { x.1 += s } else { v.push((id.into(), s)) }
        }
    }
    v.sort_by(|a, b| b.1.total_cmp(&a.1)); v.into_iter().map(|x| x.0).collect()
}

/// How well a finished line-up holds together, for tests: the weakest fit of any part, and the mean pairing.
pub fn check(song: &Song, ids: &[String; 8]) -> (f32, f32, [f32; 6]) {
    let v: Vec<Inst> = ids.iter().map(|i| instruments::get(i)).collect();
    let fits: [f32; 6] = std::array::from_fn(|r| Need::of(song, &song.tracks[r]).map_or(1.0, |n| n.fit(&v[r])));
    let used: Vec<usize> = (0..6).filter(|r| !song.tracks[*r].is_empty()).collect();
    let (mut s, mut n) = (0.0f32, 0.0f32);
    for (k, a) in used.iter().enumerate() { for b in &used[k + 1..] { s += together(fam(&v[*a]), fam(&v[*b])).ln(); n += 1.0 } }
    (fits.iter().copied().fold(1.0, f32::min), (s / n.max(1.0)).exp(), fits)
}

pub fn formula(song: &Song, band: &Band, ids: &[String; 8]) -> Formula {
    let n = |r: usize| instruments::get(&ids[r]).name.to_lowercase();
    let mut parts = vec![];
    if !song.tracks[0].is_empty() { parts.push(format!("{} carries the tune", n(0))) }
    if !song.tracks[2].is_empty() { parts.push(format!("{} plays the chords", n(2))) }
    if !song.tracks[5].is_empty() { parts.push(format!("{} holds the low end", n(5))) }
    if !song.tracks[3].is_empty() { parts.push(format!("{} fills behind them", n(3))) }
    let mut d = parts.join(", "); if let Some(c) = d.get(..1).map(str::to_uppercase) { d.replace_range(..1, &c) }
    Formula { module: M_ARRANGE, headline: format!("Line-up: {}", band.name),
        detail: format!("{d}. Players are chosen for this groove, for the range and length of the notes they get, and for how often real songs put them together.") }
}
