//! The instrument catalogue shown to the user.

use super::import;
use crate::compose::Role;
use std::borrow::Cow;

#[derive(Clone, Debug)]
pub struct Inst { pub id: Cow<'static, str>, pub name: Cow<'static, str>, pub cat: &'static str, pub lo: i32, pub hi: i32 }
const fn i(id: &'static str, name: &'static str, cat: &'static str, lo: i32, hi: i32) -> Inst { Inst { id: Cow::Borrowed(id), name: Cow::Borrowed(name), cat, lo, hi } }
pub const MINE: &str = "My instruments";
pub const MY_KITS: &str = "My drum kits";

pub const INSTRUMENTS: &[Inst] = &[
    i("piano", "Grand piano", "Keys", 28, 100), i("epiano", "Electric piano", "Keys", 36, 96), i("fm_ep", "FM electric piano", "Keys", 36, 96), i("clav", "Clavinet", "Keys", 36, 84),
    i("harpsi", "Harpsichord", "Keys", 36, 89), i("organ", "Drawbar organ", "Keys", 36, 96), i("rockorgan", "Rock organ", "Keys", 36, 96), i("church", "Church organ", "Keys", 36, 96), i("accordion", "Accordion", "Keys", 45, 92),
    i("upright_piano", "Upright piano", "Keys", 28, 104), i("fm_piano", "FM tine piano", "Keys", 36, 96), i("harpsi_it", "Italian harpsichord", "Keys", 36, 86), i("clavisynth", "Clavisynth", "Keys", 36, 96), i("ren_organ", "Renaissance organ", "Keys", 36, 92),
    i("wurli", "Wurlitzer electric piano", "Keys", 33, 96), i("pianet", "Pianet electric piano", "Keys", 29, 90), i("stage_piano", "Electric grand piano", "Keys", 27, 107), i("old_piano", "Old parlour piano", "Keys", 28, 103), i("perc_organ", "Percussive tonewheel organ", "Keys", 36, 90), i("leslie_organ", "Tonewheel organ, rotary speaker", "Keys", 36, 90), i("button_acc", "Button accordion", "Keys", 47, 82),
    i("celesta", "Celesta", "Mallets & bells", 60, 104), i("glock", "Glockenspiel", "Mallets & bells", 67, 105), i("musicbox", "Music box", "Mallets & bells", 60, 100), i("vibes", "Vibraphone", "Mallets & bells", 53, 89),
    i("marimba", "Marimba", "Mallets & bells", 45, 96), i("bells", "Tubular bells", "Mallets & bells", 55, 84), i("kalimba", "Kalimba", "Mallets & bells", 53, 88), i("steeldrum", "Steel drums", "Mallets & bells", 55, 88), i("fm_bell", "FM bell", "Mallets & bells", 55, 100),
    i("soft_vibes", "Soft vibraphone", "Mallets & bells", 53, 89), i("bowed_vibes", "Bowed vibraphone", "Mallets & bells", 55, 89), i("xylophone", "Xylophone", "Mallets & bells", 65, 108), i("balafon", "Balafon", "Mallets & bells", 58, 90), i("mbira", "Mbira", "Mallets & bells", 46, 86), i("kalimba_tz", "Tanzanian kalimba", "Mallets & bells", 43, 92), i("hand_chimes", "Hand chimes", "Mallets & bells", 60, 97), i("wine_glasses", "Wine glasses", "Mallets & bells", 67, 91),
    i("hang", "Hang", "Mallets & bells", 53, 79),
    i("nylon", "Nylon guitar", "Guitars & plucked", 40, 84), i("steel", "Steel-string guitar", "Guitars & plucked", 40, 84), i("jazzgtr", "Jazz guitar", "Guitars & plucked", 40, 84), i("cleangtr", "Clean electric guitar", "Guitars & plucked", 40, 86),
    i("mutegtr", "Palm-muted guitar", "Guitars & plucked", 40, 84), i("overdrive", "Overdriven guitar", "Guitars & plucked", 40, 88), i("distgtr", "Distortion guitar", "Guitars & plucked", 40, 88), i("ukulele", "Ukulele", "Guitars & plucked", 55, 84),
    i("mandolin", "Mandolin", "Guitars & plucked", 55, 90), i("banjo", "Banjo", "Guitars & plucked", 48, 84), i("sitar", "Sitar", "Guitars & plucked", 48, 80), i("koto", "Koto", "Guitars & plucked", 48, 88), i("harp", "Harp", "Guitars & plucked", 36, 100),
    i("ganjo", "Ganjo (guitar banjo)", "Guitars & plucked", 39, 76), i("strumstick", "Strumstick", "Guitars & plucked", 48, 84), i("folk_harp", "Folk harp", "Guitars & plucked", 36, 96), i("dan_tranh", "Đàn tranh", "Guitars & plucked", 46, 86), i("psaltery", "Plucked psaltery", "Guitars & plucked", 65, 93),
    i("spanish_gtr", "Spanish guitar", "Guitars & plucked", 40, 84), i("tenor_uke", "Tenor ukulele", "Guitars & plucked", 55, 84), i("flat_gtr", "Flatwound electric guitar", "Guitars & plucked", 38, 86), i("bridge_gtr", "Bright electric guitar", "Guitars & plucked", 38, 86), i("neck_gtr", "Mellow electric guitar", "Guitars & plucked", 38, 85), i("drive_gtr", "Driven electric guitar", "Guitars & plucked", 38, 86), i("lead_gtr", "Rock lead guitar", "Guitars & plucked", 38, 88), i("amp_crunch", "Crunch rhythm guitars", "Guitars & plucked", 38, 84), i("amp_heavy", "Heavy rhythm guitars", "Guitars & plucked", 36, 80),
    i("violin", "Violin", "Strings", 55, 98), i("cello", "Cello", "Strings", 36, 76), i("contrabass", "Contrabass section", "Strings", 28, 60), i("strings", "String ensemble", "Strings", 36, 96), i("slowstrings", "Slow strings", "Strings", 36, 96),
    i("tremolo", "Tremolo strings", "Strings", 36, 96), i("pizz", "Pizzicato strings", "Strings", 36, 96), i("fiddle", "Fiddle", "Strings", 55, 96),
    i("solo_violin", "Solo violin, vibrato", "Strings", 55, 98), i("violins", "Violin section", "Strings", 55, 90), i("violas", "Viola section", "Strings", 48, 86), i("cellos", "Cello section", "Strings", 36, 79), i("spiccato", "Spiccato violins", "Strings", 55, 90), i("bowed_psaltery", "Bowed psaltery", "Strings", 65, 93),
    i("trumpet", "Trumpet", "Brass & winds", 54, 86), i("mutetrumpet", "Muted trumpet", "Brass & winds", 54, 86), i("trombone", "Trombone", "Brass & winds", 40, 74), i("horns", "French horns", "Brass & winds", 41, 77), i("brass", "Brass section", "Brass & winds", 41, 86),
    i("sopsax", "Soprano sax", "Brass & winds", 56, 88), i("altosax", "Alto sax", "Brass & winds", 49, 81), i("tenorsax", "Tenor sax", "Brass & winds", 44, 77), i("oboe", "Oboe", "Brass & winds", 58, 91), i("clarinet", "Clarinet", "Brass & winds", 50, 91),
    i("vib_trumpet", "Trumpet, vibrato", "Brass & winds", 52, 86), i("straight_trumpet", "Trumpet, straight mute", "Brass & winds", 55, 84), i("vib_trombone", "Trombone, vibrato", "Brass & winds", 40, 67), i("solo_horn", "Solo horn", "Brass & winds", 36, 79), i("mute_horn", "Muted horn", "Brass & winds", 44, 79), i("tuba", "Tuba", "Brass & winds", 28, 64),
    i("flute", "Flute", "Brass & winds", 60, 96), i("panflute", "Pan flute", "Brass & winds", 60, 96), i("harmonica", "Harmonica", "Brass & winds", 55, 91),
    i("warm_tenor", "Tenor sax, warm", "Brass & winds", 44, 87), i("saxello", "Saxello", "Brass & winds", 56, 89), i("vib_oboe", "Oboe, vibrato", "Brass & winds", 58, 91), i("bassoon", "Bassoon", "Brass & winds", 36, 74), i("exp_flute", "Flute, expressive", "Brass & winds", 60, 97), i("piccolo", "Piccolo", "Brass & winds", 74, 105), i("alto_recorder", "Alto recorder", "Brass & winds", 65, 91), i("tenor_recorder", "Tenor recorder", "Brass & winds", 60, 86), i("ocarina", "Ocarina", "Brass & winds", 67, 88),
    i("breathy_alto", "Alto sax, breathy", "Brass & winds", 49, 81), i("solo_tenor", "Tenor sax, solo", "Brass & winds", 44, 77), i("solo_soprano", "Soprano sax, solo", "Brass & winds", 56, 88), i("bari_sax", "Baritone sax", "Brass & winds", 36, 69),
    i("choir", "Choir aahs", "Voices", 43, 84), i("oohs", "Voice oohs", "Voices", 43, 84),
    i("saw_lead", "Saw lead", "Synth leads", 40, 100), i("square_lead", "Square lead", "Synth leads", 40, 100), i("soft_lead", "Soft lead", "Synth leads", 40, 100), i("supersaw", "Supersaw", "Synth leads", 36, 100), i("poly_brass", "Poly brass", "Synth leads", 36, 96),
    i("pluck", "Pluck", "Synth leads", 36, 100), i("digital_pluck", "Digital pluck", "Synth leads", 36, 100), i("dub_stab", "Dub stab", "Synth leads", 36, 90),
    i("analog_brass", "Analog brass", "Synth leads", 36, 96), i("power_brass", "Power brass", "Synth leads", 40, 96),
    i("warm_pad", "Warm pad", "Synth pads", 36, 96), i("string_machine", "String machine", "Synth pads", 36, 96), i("air_pad", "Air pad", "Synth pads", 36, 100), i("glass_pad", "Glass pad", "Synth pads", 36, 100), i("dark_pad", "Dark pad", "Synth pads", 30, 90),
    i("analog_strings", "Analog strings", "Synth pads", 36, 96), i("wide_strings", "Wide synth strings", "Synth pads", 36, 96), i("sweep_pad", "Sweep pad", "Synth pads", 36, 88), i("newage_pad", "New age pad", "Synth pads", 36, 96), i("bowed_pad", "Bowed pad", "Synth pads", 36, 96), i("choir_pad", "Synth choir", "Synth pads", 36, 96),
    i("upright", "Upright bass", "Basses", 28, 60), i("fingerbass", "Fingered bass", "Basses", 28, 60), i("pickbass", "Picked bass", "Basses", 28, 60), i("fretless", "Fretless bass", "Basses", 28, 60), i("slapbass", "Slap bass", "Basses", 28, 60), i("pizz_bass", "Pizzicato bass", "Basses", 28, 60),
    i("growly_bass", "Growly electric bass", "Basses", 25, 62), i("solo_bass", "Bowed double bass", "Basses", 28, 62),
    i("sub", "Sub bass", "Basses", 26, 60), i("saw_bass", "Saw bass", "Basses", 26, 60), i("moog_bass", "Ladder bass", "Basses", 26, 60), i("fm_bass", "FM bass", "Basses", 26, 60), i("organ_bass", "Organ bass", "Basses", 26, 60), i("warm_bass", "Warm bass", "Basses", 26, 60),
    i("reese", "Reese bass", "Basses", 26, 60), i("acid", "Acid bass", "Basses", 26, 72), i("808", "808 bass", "Basses", 26, 60),
    i("flat_bass", "Flatwound bass, fingered", "Basses", 28, 62), i("round_wound", "Roundwound bass", "Basses", 26, 62), i("bridge_pick", "Picked bass, bright", "Basses", 26, 62), i("mute_bass", "Muted picked bass", "Basses", 26, 62), i("double_bass", "Double bass, plucked", "Basses", 24, 60), i("lately_bass", "Glassy FM bass", "Basses", 24, 62), i("rubber_bass", "Rubber synth bass", "Basses", 26, 62), i("round_bass", "Round synth bass", "Basses", 24, 62),
    i("chip_pulse", "8-bit pulse", "Chip", 36, 100), i("chip_thin", "8-bit thin pulse", "Chip", 36, 100), i("chip_soft", "8-bit soft pulse", "Chip", 36, 100), i("chip_arp", "8-bit blip", "Chip", 36, 100), i("chip_tri", "8-bit triangle", "Chip", 24, 96),
    i("kit_standard", "Acoustic kit", "Drum kits", 0, 127), i("kit_room", "Room kit", "Drum kits", 0, 127), i("kit_power", "Power kit", "Drum kits", 0, 127), i("kit_jazz", "Jazz kit", "Drum kits", 0, 127), i("kit_brush", "Brush kit", "Drum kits", 0, 127), i("kit_orch", "Orchestral percussion", "Drum kits", 0, 127),
    i("kit_909", "909-style kit", "Drum kits", 0, 127), i("kit_808", "808-style kit", "Drum kits", 0, 127), i("kit_trap", "Trap kit", "Drum kits", 0, 127), i("kit_techno", "Techno kit", "Drum kits", 0, 127), i("kit_dnb", "Drum & bass kit", "Drum kits", 0, 127), i("kit_gated", "Gated eighties kit", "Drum kits", 0, 127),
    i("kit_studio", "Studio jazz kit", "Drum kits", 0, 127), i("kit_cajon", "Cajón kit", "Drum kits", 0, 127),
    i("kit_lofi", "Lo-fi kit", "Drum kits", 0, 127), i("kit_boombap", "Boom-bap kit", "Drum kits", 0, 127), i("kit_chip", "8-bit kit", "Drum kits", 0, 127),
    i("kit_rock", "Rock studio kit", "Drum kits", 0, 127), i("kit_vintage", "Dry seventies kit", "Drum kits", 0, 127), i("kit_analog", "Analog drum machine", "Drum kits", 0, 127),
    i("perc_world", "Hand percussion", "Percussion", 0, 127), i("perc_electro", "Electronic percussion", "Percussion", 0, 127), i("perc_orch", "Orchestral drums", "Percussion", 0, 127), i("kit_taiko", "Taiko ensemble", "Percussion", 0, 127),
    i("perc_live", "Live hand percussion", "Percussion", 0, 127),
];

pub fn get(id: &str) -> Inst {
    if let Some(u) = import::get(id) { return mine(u) }
    INSTRUMENTS.iter().find(|x| x.id == id).unwrap_or(&INSTRUMENTS[0]).clone()
}
pub fn exists(id: &str) -> bool { INSTRUMENTS.iter().any(|x| x.id == id) || import::get(id).is_some() }
fn mine(u: import::User) -> Inst { Inst { id: u.id.into(), name: u.name.into(), cat: if u.kit { MY_KITS } else { MINE }, lo: u.lo, hi: u.hi } }

/// Instruments that make sense for a role, the user's own first.
pub fn for_role(role: Role) -> Vec<Inst> {
    let drums = matches!(role, Role::Drums | Role::Perc);
    // Single hits work as drums and as pitched sounds; kits only as drums.
    let own = import::all().into_iter().filter(|u| if drums { u.kit || u.shot } else { !u.kit }).map(mine);
    own.chain(INSTRUMENTS.iter().filter(|x| {
        let drum = matches!(x.cat, "Drum kits" | "Percussion");
        match role { Role::Drums => x.cat == "Drum kits" || x.id == "kit_taiko", Role::Perc => drum, Role::Bass => !drum && x.lo <= 40, _ => !drum && x.cat != "Basses" || x.id == "acid" && role == Role::Arp }
    }).cloned()).collect()
}
