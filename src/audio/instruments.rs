//! The instrument catalogue shown to the user.

use crate::compose::Role;

pub struct Inst { pub id: &'static str, pub name: &'static str, pub cat: &'static str, pub lo: i32, pub hi: i32 }
const fn i(id: &'static str, name: &'static str, cat: &'static str, lo: i32, hi: i32) -> Inst { Inst { id, name, cat, lo, hi } }

pub const INSTRUMENTS: &[Inst] = &[
    i("piano", "Grand piano", "Keys", 28, 100), i("epiano", "Electric piano", "Keys", 36, 96), i("fm_ep", "FM electric piano", "Keys", 36, 96), i("clav", "Clavinet", "Keys", 36, 84),
    i("harpsi", "Harpsichord", "Keys", 36, 89), i("organ", "Drawbar organ", "Keys", 36, 96), i("rockorgan", "Rock organ", "Keys", 36, 96), i("church", "Church organ", "Keys", 36, 96), i("accordion", "Accordion", "Keys", 45, 92),
    i("celesta", "Celesta", "Mallets & bells", 60, 104), i("glock", "Glockenspiel", "Mallets & bells", 67, 105), i("musicbox", "Music box", "Mallets & bells", 60, 100), i("vibes", "Vibraphone", "Mallets & bells", 53, 89),
    i("marimba", "Marimba", "Mallets & bells", 45, 96), i("bells", "Tubular bells", "Mallets & bells", 55, 84), i("kalimba", "Kalimba", "Mallets & bells", 53, 88), i("steeldrum", "Steel drums", "Mallets & bells", 55, 88), i("fm_bell", "FM bell", "Mallets & bells", 55, 100),
    i("nylon", "Nylon guitar", "Guitars & plucked", 40, 84), i("steel", "Steel-string guitar", "Guitars & plucked", 40, 84), i("jazzgtr", "Jazz guitar", "Guitars & plucked", 40, 84), i("cleangtr", "Clean electric guitar", "Guitars & plucked", 40, 86),
    i("mutegtr", "Palm-muted guitar", "Guitars & plucked", 40, 84), i("overdrive", "Overdriven guitar", "Guitars & plucked", 40, 88), i("distgtr", "Distortion guitar", "Guitars & plucked", 40, 88), i("ukulele", "Ukulele", "Guitars & plucked", 55, 84),
    i("mandolin", "Mandolin", "Guitars & plucked", 55, 90), i("banjo", "Banjo", "Guitars & plucked", 48, 84), i("sitar", "Sitar", "Guitars & plucked", 48, 80), i("koto", "Koto", "Guitars & plucked", 48, 88), i("harp", "Harp", "Guitars & plucked", 36, 100),
    i("violin", "Violin", "Strings", 55, 98), i("cello", "Cello", "Strings", 36, 76), i("contrabass", "Contrabass section", "Strings", 28, 60), i("strings", "String ensemble", "Strings", 36, 96), i("slowstrings", "Slow strings", "Strings", 36, 96),
    i("tremolo", "Tremolo strings", "Strings", 36, 96), i("pizz", "Pizzicato strings", "Strings", 36, 96), i("fiddle", "Fiddle", "Strings", 55, 96),
    i("trumpet", "Trumpet", "Brass & winds", 54, 86), i("mutetrumpet", "Muted trumpet", "Brass & winds", 54, 86), i("trombone", "Trombone", "Brass & winds", 40, 74), i("horns", "French horns", "Brass & winds", 41, 77), i("brass", "Brass section", "Brass & winds", 41, 86),
    i("sopsax", "Soprano sax", "Brass & winds", 56, 88), i("altosax", "Alto sax", "Brass & winds", 49, 81), i("tenorsax", "Tenor sax", "Brass & winds", 44, 77), i("oboe", "Oboe", "Brass & winds", 58, 91), i("clarinet", "Clarinet", "Brass & winds", 50, 91),
    i("flute", "Flute", "Brass & winds", 60, 96), i("panflute", "Pan flute", "Brass & winds", 60, 96), i("harmonica", "Harmonica", "Brass & winds", 55, 91),
    i("choir", "Choir aahs", "Voices", 43, 84), i("oohs", "Voice oohs", "Voices", 43, 84),
    i("saw_lead", "Saw lead", "Synth leads", 40, 100), i("square_lead", "Square lead", "Synth leads", 40, 100), i("soft_lead", "Soft lead", "Synth leads", 40, 100), i("supersaw", "Supersaw", "Synth leads", 36, 100), i("poly_brass", "Poly brass", "Synth leads", 36, 96),
    i("pluck", "Pluck", "Synth leads", 36, 100), i("digital_pluck", "Digital pluck", "Synth leads", 36, 100), i("dub_stab", "Dub stab", "Synth leads", 36, 90),
    i("warm_pad", "Warm pad", "Synth pads", 36, 96), i("string_machine", "String machine", "Synth pads", 36, 96), i("air_pad", "Air pad", "Synth pads", 36, 100), i("glass_pad", "Glass pad", "Synth pads", 36, 100), i("dark_pad", "Dark pad", "Synth pads", 30, 90),
    i("upright", "Upright bass", "Basses", 28, 60), i("fingerbass", "Fingered bass", "Basses", 28, 60), i("pickbass", "Picked bass", "Basses", 28, 60), i("fretless", "Fretless bass", "Basses", 28, 60), i("slapbass", "Slap bass", "Basses", 28, 60), i("pizz_bass", "Pizzicato bass", "Basses", 28, 60),
    i("sub", "Sub bass", "Basses", 26, 60), i("saw_bass", "Saw bass", "Basses", 26, 60), i("moog_bass", "Ladder bass", "Basses", 26, 60), i("fm_bass", "FM bass", "Basses", 26, 60), i("organ_bass", "Organ bass", "Basses", 26, 60), i("warm_bass", "Warm bass", "Basses", 26, 60),
    i("reese", "Reese bass", "Basses", 26, 60), i("acid", "Acid bass", "Basses", 26, 72), i("808", "808 bass", "Basses", 26, 60),
    i("chip_pulse", "8-bit pulse", "Chip", 36, 100), i("chip_thin", "8-bit thin pulse", "Chip", 36, 100), i("chip_soft", "8-bit soft pulse", "Chip", 36, 100), i("chip_arp", "8-bit blip", "Chip", 36, 100), i("chip_tri", "8-bit triangle", "Chip", 24, 96),
    i("kit_standard", "Acoustic kit", "Drum kits", 0, 127), i("kit_room", "Room kit", "Drum kits", 0, 127), i("kit_power", "Power kit", "Drum kits", 0, 127), i("kit_jazz", "Jazz kit", "Drum kits", 0, 127), i("kit_brush", "Brush kit", "Drum kits", 0, 127), i("kit_orch", "Orchestral percussion", "Drum kits", 0, 127),
    i("kit_909", "909-style kit", "Drum kits", 0, 127), i("kit_808", "808-style kit", "Drum kits", 0, 127), i("kit_trap", "Trap kit", "Drum kits", 0, 127), i("kit_techno", "Techno kit", "Drum kits", 0, 127), i("kit_dnb", "Drum & bass kit", "Drum kits", 0, 127), i("kit_gated", "Gated eighties kit", "Drum kits", 0, 127),
    i("kit_lofi", "Lo-fi kit", "Drum kits", 0, 127), i("kit_boombap", "Boom-bap kit", "Drum kits", 0, 127), i("kit_chip", "8-bit kit", "Drum kits", 0, 127),
    i("perc_world", "Hand percussion", "Percussion", 0, 127), i("perc_electro", "Electronic percussion", "Percussion", 0, 127), i("perc_orch", "Orchestral drums", "Percussion", 0, 127), i("kit_taiko", "Taiko ensemble", "Percussion", 0, 127),
];

pub fn get(id: &str) -> &'static Inst { INSTRUMENTS.iter().find(|x| x.id == id).unwrap_or(&INSTRUMENTS[0]) }

/// Instruments that make sense for a role.
pub fn for_role(role: Role) -> Vec<&'static Inst> {
    INSTRUMENTS.iter().filter(|x| {
        let drum = matches!(x.cat, "Drum kits" | "Percussion");
        match role { Role::Drums => x.cat == "Drum kits" || x.id == "kit_taiko", Role::Perc => drum, Role::Bass => !drum && x.lo <= 40, _ => !drum && x.cat != "Basses" || x.id == "acid" && role == Role::Arp }
    }).collect()
}
