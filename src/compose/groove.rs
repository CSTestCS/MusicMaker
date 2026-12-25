//! Groove: accent signature, drum kit patterns, fills and percussion.

use super::*;

/// Two-bar accent curve that every rhythmic part listens to. Built from the metrical grid,
/// a Euclidean or clave timeline and the seed's syncopation.
pub fn accent_signature(r: &mut Rng, g: &Genre, dna: &Dna, m: Meter) -> Vec<f32> {
    let spb = m.steps();
    let w = m.weights();
    let syn = g.sync.0 + (g.sync.1 - g.sync.0) * dna.syncopation;
    let n = spb * 2;
    let line: Vec<bool> = if m == Meter::M44 && (g.name == "Latin" || r.chance(0.25)) {
        // son / rumba / bossa claves, either way round
        let c: [&[usize]; 4] = [&[0, 3, 6, 10, 12], &[0, 3, 7, 10, 12], &[0, 3, 6, 10, 13], &[0, 4, 6, 10, 12]];
        let k = c[r.below(4)];
        let mut v = vec![false; 16];
        // stored on eighths over two bars, so double the positions
        for x in k { v[*x] = true }
        let mut out: Vec<bool> = (0..32).map(|i| i % 2 == 0 && v[i / 2]).collect();
        if r.chance(0.5) { out.rotate_left(16) }
        out
    } else {
        let k = *r.pick(if spb == 16 { &[3usize, 5, 5, 6, 7, 7, 9] } else { &[3usize, 5, 7, 4, 5, 7, 7] });
        let len = if r.chance(0.5) { spb } else { n };
        let k = if len == n { k + r.below(4) + 2 } else { k };
        let rot = if r.chance(0.6) { 0 } else { r.below(len) };
        let e = euclid(k, len, rot);
        (0..n).map(|i| e[i % len]).collect()
    };
    (0..n).map(|i| (w[i % spb] * (1.0 - 0.75 * syn) + if line[i] { 0.75 * syn } else { 0.0 } + 0.05 * r.f()).clamp(0.0, 1.0)).collect()
}

#[derive(Clone, Default)]
struct Pat { hits: Vec<(usize, i32, f32)> } // step, GM note, velocity (two bars)
impl Pat {
    fn hit(&mut self, s: usize, n: i32, v: f32) { self.hits.push((s, n, v)) }
}

const K: i32 = 36; const SN: i32 = 38; const RIM: i32 = 37; const CLAP: i32 = 39; const CH: i32 = 42; const OH: i32 = 46; const PH: i32 = 44;
const CRASH: i32 = 49; const RIDE: i32 = 51; const BELL: i32 = 53; const T1: i32 = 48; const T2: i32 = 45; const T3: i32 = 41;

/// Build a two-bar pattern. `lvl` 0 = light, 1 = normal, 2 = full.
fn pattern(r: &mut Rng, c: &Ctx, d: Drum, lvl: usize, sig: &Sig) -> Pat {
    let mut p = Pat::default();
    let m = c.meter;
    let spb = m.steps();
    let acc = |s: usize| c.accent[s % c.accent.len()];
    let dens = c.dna.density;
    let mut beats = vec![]; { let mut q = 0; for g in m.groups() { beats.push(q); q += g } }
    if m != Meter::M44 && !matches!(d, Drum::None | Drum::Orchestral | Drum::Sparse) {
        // Generic compound / odd-metre groove from the beat grouping.
        for b in 0..2 {
            let o = b * spb;
            for (i, s) in beats.iter().enumerate() {
                let back = match m { Meter::M34 => i > 0 && (sig.waltz || i == 2), Meter::M68 => i == 1, Meter::M54 => i == 3 || (i == 1 && sig.waltz), Meter::M78 => i == 1 || (i == 2 && sig.waltz), _ => false };
                if back { p.hit(o + s, if lvl == 0 { RIM } else { SN }, if i == beats.len() - 1 || m == Meter::M68 { 0.85 } else { 0.55 }) } else { p.hit(o + s, K, if i == 0 { 0.95 } else { 0.7 }) }
            }
            let cym = if matches!(d, Drum::Swing | Drum::Brushes) || lvl == 2 && sig.ride { RIDE } else { CH };
            for s in (0..spb).step_by(2) { p.hit(o + s, cym, if beats.contains(&s) { 0.7 } else { 0.45 }) }
            for s in (0..spb).filter(|s| s % 2 == 0 && !beats.contains(s)) { if acc(o + s) > 0.45 && r.chance(0.2 + 0.4 * dens) { p.hit(o + s, K, 0.7) } }
            if d == Drum::Metal && lvl == 2 { for s in 0..spb { p.hit(o + s, K, 0.7) } }
        }
        return p;
    }
    let hats = |p: &mut Pat, step: usize, off: usize, n: i32, hi: f32, lo: f32| for s in (off..32).step_by(step) { p.hit(s, n, if s % 4 == 0 { hi } else { lo }) };
    let extra_kicks = |p: &mut Pat, r: &mut Rng, lim: f32, ban: &[usize]| for s in 0..32 {
        if s % 8 == 0 || ban.contains(&(s % 16)) { continue }
        let q = acc(s) * if s % 2 == 0 { 1.0 } else { 0.55 };
        if q > 0.3 && r.chance(q * lim) { p.hit(s, K, 0.72) }
    };
    let ghosts = |p: &mut Pat, r: &mut Rng, pr: f32| for s in 0..32usize { if s % 8 != 4 && s % 2 == 1 && r.chance(pr) { p.hit(s, SN, 0.22 + 0.1 * r.f()) } };
    match d {
        Drum::House | Drum::Techno | Drum::Trance | Drum::Disco => {
            for s in (0..32).step_by(4) { p.hit(s, K, 0.95) }
            if lvl >= 1 { for s in [4, 12, 20, 28] { p.hit(s, if sig.clap { CLAP } else { SN }, if d == Drum::Techno { 0.5 } else { 0.8 }) } }
            hats(&mut p, 4, 2, OH, 0.7, 0.62);
            if lvl >= 1 {
                match d {
                    Drum::Disco => hats(&mut p, 2, 0, CH, 0.6, 0.4),
                    Drum::Trance => hats(&mut p, 1, 0, CH, 0.45, 0.28),
                    _ => for s in 0..32usize { if s % 4 != 2 && acc(s) > 0.32 && r.chance(0.3 + 0.6 * dens) { p.hit(s, CH, 0.35 + 0.25 * acc(s)) } },
                }
            }
            if d == Drum::House && lvl == 2 { for s in 0..32usize { if s % 4 == 3 && acc(s) > 0.35 && r.chance(0.35) { p.hit(s, sig.aux, 0.45) } } }
            if d == Drum::Techno { let e = euclid(sig.euc, 16, sig.rot); for s in 0..32 { if e[s % 16] { p.hit(s, if sig.clap { T2 } else { RIM }, 0.38 + 0.2 * acc(s)) } } if lvl == 2 { hats(&mut p, 4, 0, RIDE, 0.45, 0.4) } }
            if r.chance(0.35) { p.hit(31, K, 0.55) }
        }
        Drum::Breaks => {
            let base: &[(usize, i32, f32)] = match sig.kind % 3 { 0 => &[(0, K, 0.95), (10, K, 0.85), (4, SN, 0.9), (12, SN, 0.9)], 1 => &[(0, K, 0.95), (2, K, 0.75), (10, K, 0.85), (4, SN, 0.9), (12, SN, 0.9), (7, SN, 0.3), (9, SN, 0.35)], _ => &[(0, K, 0.95), (11, K, 0.85), (4, SN, 0.9), (13, SN, 0.85)] };
            for b in 0..2 { for (s, n, v) in base { p.hit(s + b * 16, *n, *v) } }
            if r.chance(0.6) { p.hit(16 + 6, K, 0.7) }
            hats(&mut p, 2, 0, if lvl == 2 && sig.ride { RIDE } else { CH }, 0.6, 0.45);
            if lvl > 0 { ghosts(&mut p, r, 0.12 + 0.2 * dens); for s in 0..32 { if s % 2 == 1 && r.chance(0.25 * dens) { p.hit(s, CH, 0.3) } } }
        }
        Drum::Rock | Drum::Soul | Drum::Funk | Drum::Chip | Drum::Synthwave => {
            p.hit(0, K, 0.95); p.hit(16, K, 0.95);
            for s in [4, 12, 20, 28] { p.hit(s, if lvl == 0 && d == Drum::Soul { RIM } else { SN }, 0.88) }
            match d {
                Drum::Synthwave => { for s in [8, 24] { p.hit(s, K, 0.9) } if sig.clap { for s in [4, 12, 20, 28] { p.hit(s, CLAP, 0.5) } } extra_kicks(&mut p, r, 0.35, &[4, 12]) }
                Drum::Rock | Drum::Chip => { if sig.kind % 2 == 0 { p.hit(8, K, 0.85); p.hit(24, K, 0.85) } extra_kicks(&mut p, r, 0.6 + 0.3 * dens, &[4, 12, 3, 11]) }
                _ => { extra_kicks(&mut p, r, 0.95, &[4, 12]); if lvl > 0 { ghosts(&mut p, r, 0.18 + 0.3 * dens) } }
            }
            let cym = if lvl == 2 && sig.ride { RIDE } else { CH };
            let step = match d { Drum::Funk => 1, Drum::Soul if sig.kind % 2 == 0 => 1, Drum::Synthwave if sig.kind % 3 == 0 => 1, Drum::Chip if dens > 0.5 => 1, _ => if c.bpm > 150.0 && lvl < 2 { 4 } else { 2 } };
            for s in (0..32).step_by(step) { let a = if s % 4 == 0 { 0.68 } else if s % 2 == 0 { 0.52 } else { 0.32 }; p.hit(s, cym, a * (0.8 + 0.4 * acc(s))) }
            if lvl >= 1 && r.chance(0.6) { let s = *r.pick(&[14, 30, 6, 22, 10]); p.hits.retain(|h| !(h.0 == s && h.1 == CH)); p.hit(s, OH, 0.6) }
        }
        Drum::HalfTime => {
            for b in [0, 16] { p.hit(b, K, 0.95); p.hit(b + 8, SN, 0.92) }
            extra_kicks(&mut p, r, 0.7, &[8]);
            hats(&mut p, if dens > 0.6 { 1 } else { 2 }, 0, if lvl == 2 && sig.ride { RIDE } else { CH }, 0.65, 0.42);
        }
        Drum::Metal => {
            let ks = if sig.kind % 3 == 0 { 1 } else { 2 };
            for s in (0..32).step_by(ks) { if lvl == 2 || acc(s) > 0.35 { p.hit(s, K, if s % 4 == 0 { 0.95 } else { 0.8 }) } }
            let blast = lvl == 2 && sig.kind % 4 == 1;
            for s in if blast { (2..32).step_by(4).collect::<Vec<_>>() } else { vec![4, 12, 20, 28] } { p.hit(s, SN, 0.92) }
            hats(&mut p, if lvl == 2 { 4 } else { 2 }, 0, if lvl == 2 { if sig.ride { RIDE } else { 52 } } else { CH }, 0.75, 0.55);
        }
        Drum::BoomBap | Drum::Lofi => {
            p.hit(0, K, 0.95); p.hit(16, K, 0.92);
            for s in [4, 12, 20, 28] { p.hit(s, SN, 0.85) }
            extra_kicks(&mut p, r, 0.8, &[4, 12]);
            if !p.hits.iter().any(|h| h.1 == K && h.0 % 16 > 5) { p.hit(10, K, 0.8); p.hit(27, K, 0.7) }
            for s in (0..32).step_by(2) { if d == Drum::BoomBap || r.chance(0.85) { p.hit(s, CH, if s % 4 == 0 { 0.6 } else { 0.42 }) } }
            if lvl >= 1 { ghosts(&mut p, r, 0.1); if r.chance(0.5) { p.hit(30, OH, 0.5) } }
        }
        Drum::Trap => {
            p.hit(8, CLAP, 0.9); p.hit(24, CLAP, 0.9); p.hit(8, SN, 0.6); p.hit(24, SN, 0.6);
            p.hit(0, K, 0.95);
            extra_kicks(&mut p, r, 0.75, &[8, 9]);
            for s in (0..32).step_by(2) { p.hit(s, CH, 0.5 + 0.15 * acc(s)) }
            // rolls written as extra 1/16 and handled as 1/32 ratchets by velocity marker
            for _ in 0..1 + (dens * 3.0) as usize { let s = r.below(16) * 2; let l = *r.pick(&[1usize, 2, 4]); for k in s..(s + l).min(32) { p.hit(k, -CH, 0.45) } }
            if lvl >= 1 && r.chance(0.6) { p.hit(*r.pick(&[6, 14, 22, 30]), OH, 0.55) }
            if r.chance(0.4) { p.hit(*r.pick(&[11, 15, 27, 31]), RIM, 0.5) }
        }
        Drum::Swing | Drum::Brushes => {
            // spang-a-lang ride on swung eighths, feathered kick, hi-hat on two and four
            for b in [0, 16] { for (s, v) in [(0, 0.62), (4, 0.75), (6, 0.5), (8, 0.62), (12, 0.75), (14, 0.5)] { if v > 0.55 || r.chance(0.85) { p.hit(b + s, if d == Drum::Brushes && lvl == 0 { SN } else { RIDE }, v * if d == Drum::Brushes { 0.7 } else { 1.0 }) } } for s in [4, 12] { p.hit(b + s, PH, 0.55) } for s in [0, 4, 8, 12] { p.hit(b + s, K, 0.25) } }
            for s in 0..32usize { if s % 2 == 0 && s % 8 != 4 && acc(s) > 0.4 && r.chance(0.2 + 0.35 * dens) { p.hit(s, if r.chance(0.7) { SN } else { K }, 0.32 + 0.3 * r.f()) } }
            if d == Drum::Brushes { for s in [4, 12, 20, 28] { p.hit(s, SN, 0.5) } }
        }
        Drum::Shuffle => {
            for b in [0, 16] { p.hit(b, K, 0.92); p.hit(b + 8, K, 0.85); p.hit(b + 4, SN, 0.88); p.hit(b + 12, SN, 0.9); if sig.kind % 2 == 0 { p.hit(b + 6, K, 0.65) } }
            for s in (0..32).step_by(2) { p.hit(s, if lvl == 2 || sig.ride { RIDE } else { CH }, if s % 4 == 0 { 0.65 } else { 0.42 }) }
        }
        Drum::Train => {
            for s in (0..32).step_by(4) { p.hit(s, if s % 8 == 0 { K } else { SN }, if s % 8 == 0 { 0.85 } else { 0.7 }) }
            for s in (0..32usize).step_by(if c.bpm > 118.0 { 2 } else { 1 }) { if s % 8 != 4 { p.hit(s, SN, 0.24 + 0.18 * acc(s)) } }
            if lvl == 2 { hats(&mut p, 4, 2, CH, 0.4, 0.4) }
        }
        Drum::OneDrop | Drum::Steppers => {
            if d == Drum::OneDrop { for s in [8, 24] { p.hit(s, K, 0.92); p.hit(s, RIM, 0.8) } } else { for s in (0..32).step_by(4) { p.hit(s, K, 0.85) } for s in [8, 24] { p.hit(s, RIM, 0.85) } }
            hats(&mut p, 2, 0, CH, 0.42, 0.6);
            if r.chance(0.6) { p.hit(*r.pick(&[14, 30, 22]), OH, 0.5) }
            if lvl == 2 { for s in [11, 27] { p.hit(s, SN, 0.4) } }
        }
        Drum::Bossa => {
            for b in [0, 16] { p.hit(b, K, 0.75); p.hit(b + 6, K, 0.55); p.hit(b + 8, K, 0.7); p.hit(b + 14, K, 0.5) }
            for s in 0..32 { if c.accent[s % c.accent.len()] > 0.5 && s % 2 == 0 { p.hit(s, RIM, 0.62) } }
            hats(&mut p, 2, 0, if lvl == 2 { RIDE } else { CH }, 0.45, 0.36);
        }
        Drum::Salsa => {
            for b in [0, 16] { p.hit(b + 6, K, 0.7); p.hit(b + 12, K, 0.55) }
            for (s, v) in [(0, 0.7), (4, 0.6), (6, 0.5), (8, 0.7), (10, 0.45), (12, 0.6), (14, 0.5), (16, 0.7), (18, 0.45), (20, 0.6), (22, 0.5), (24, 0.7), (26, 0.45), (28, 0.6), (30, 0.5)] { p.hit(s, if lvl == 2 { 56 } else { RIDE }, v * 0.75) }
            for s in 0..32 { if c.accent[s % c.accent.len()] > 0.5 && s % 2 == 0 { p.hit(s, 75, 0.6) } }
            if lvl > 0 { for s in [12, 14, 28, 30] { p.hit(s, T1, 0.5) } }
        }
        Drum::Dembow => {
            for s in (0..32).step_by(4) { p.hit(s, K, 0.9) }
            for b in [0, 8, 16, 24] { p.hit(b + 3, SN, 0.75); p.hit(b + 6, SN, 0.85) }
            if lvl > 0 { hats(&mut p, 2, 0, CH, 0.45, 0.35) }
        }
        Drum::Orchestral => {
            let e = euclid(sig.euc.min(m.steps() / 2), m.steps(), 0);
            for s in 0..m.steps() * 2 { if e[s % m.steps()] && s % 2 == 0 && lvl > 0 { p.hit(s, if s % m.steps() == 0 { T3 } else { T2 }, 0.45 + 0.4 * acc(s)) } }
            p.hit(0, K, 0.9);
            if lvl == 2 { p.hit(m.steps(), K, 0.85); for s in (0..m.steps() * 2).step_by(2) { if acc(s) > 0.35 { p.hit(s, SN, 0.3 + 0.35 * acc(s)) } } }
        }
        Drum::Sparse => {
            p.hit(0, K, 0.6);
            for s in 1..m.steps() * 2 { if s % 2 == 0 && acc(s) > 0.55 && r.chance(0.4) { p.hit(s, *r.pick(&[RIM, CH, RIDE, T1]), 0.35) } }
        }
        Drum::None => {}
    }
    p
}

struct Sig { clap: bool, ride: bool, waltz: bool, aux: i32, euc: usize, rot: usize, kind: usize }

fn drum_name(d: Drum) -> &'static str {
    match d {
        Drum::House => "four-on-the-floor house", Drum::Techno => "techno pulse", Drum::Trance => "driving trance", Drum::Breaks => "chopped breakbeat", Drum::Rock => "backbeat",
        Drum::HalfTime => "half-time", Drum::Metal => "double-kick", Drum::BoomBap => "boom-bap", Drum::Trap => "trap", Drum::Lofi => "dusty boom-bap", Drum::Soul => "ghost-note soul",
        Drum::Funk => "sixteenth funk", Drum::Disco => "disco", Drum::Swing => "ride-cymbal swing", Drum::Shuffle => "shuffle", Drum::Train => "train beat", Drum::OneDrop => "one-drop",
        Drum::Steppers => "steppers", Drum::Bossa => "bossa nova", Drum::Dembow => "dembow", Drum::Salsa => "salsa cáscara", Drum::Synthwave => "gated eighties", Drum::Orchestral => "orchestral pulse",
        Drum::Chip => "8-bit beat", Drum::Sparse => "sparse hits", Drum::Brushes => "brushes", Drum::None => "no drum kit",
    }
}

/// Returns kick onsets (beats) so the bass can lock to them.
pub fn drums(r: &mut Rng, c: &Ctx, song: &mut Song) -> Vec<f64> {
    let g = c.g;
    let mut style = r.weighted(g.drums);
    if style == Drum::None && song.sections.iter().any(|s| s.layers[6] > 0.0) { style = if c.f.energy > 0.0 { Drum::Orchestral } else { Drum::Sparse } }
    song.styles.drums = Some(style);
    let sig = Sig { clap: r.chance(0.6), ride: r.chance(0.5), waltz: r.chance(0.5), aux: *r.pick(&[56, 37, 54, 75, 39]), euc: *r.pick(&[3, 5, 7, 5, 6, 9]), rot: r.below(16), kind: r.below(12) };
    // One groove for the whole song. Light sections thin it out and full ones add cymbals to it; the
    // kick and snare underneath stay the same.
    let pats: Vec<Pat> = {
        let start = r.clone();
        let core = pattern(r, c, style, 1, &sig);
        let mut full = pattern(&mut start.clone(), c, style, 2, &sig);
        let frame = |h: &(usize, i32, f32)| matches!(h.1, 36 | 38 | 37 | 39);
        if !matches!(style, Drum::Metal | Drum::Orchestral) { full.hits.retain(|h| !frame(h)) }
        for h in core.hits.iter().filter(|h| frame(h)) { if !full.hits.iter().any(|x| x.0 == h.0 && x.1 == h.1) { full.hits.push(*h) } }
        let mut light = core.clone();
        light.hits.retain(|h| !(h.1 == SN && h.2 < 0.4) && !(h.1 == K && h.2 < 0.7 && h.0 % 4 != 0) && !(h.1 == OH && matches!(style, Drum::Rock | Drum::Funk | Drum::Soul)));
        for h in &mut light.hits { h.2 *= if h.1 == K { 0.95 } else { 0.85 } }
        vec![light, core, full]
    };
    // Change of feel: the beat drops to half time, or doubles, while the tempo stays put.
    let backbeat = matches!(style, Drum::Rock | Drum::Funk | Drum::Soul | Drum::Metal | Drum::Breaks | Drum::Chip | Drum::Synthwave | Drum::Disco | Drum::BoomBap | Drum::Train) && c.meter == Meter::M44;
    let half = pattern(r, c, Drum::HalfTime, 1, &sig);
    let double = backbeat && c.bpm < 118.0 && r.chance(0.06);
    let fast = if double { let mut p = pats[2].clone(); p.hits.retain(|h| h.1 != SN); for s in (2..32).step_by(4) { p.hit(s, SN, 0.85) } p } else { Pat::default() };
    let feel: Vec<u8> = { let a = r.chance(0.12); let lh = song.sections.iter().rposition(|s| s.kind.is_hook());
        song.sections.iter().enumerate().map(|(i, s)| if !backbeat { 0 } else if a && matches!(s.kind, Kind::Bridge | Kind::Breakdown | Kind::Development) { 1 } else if double && Some(i) == lh { 2 } else { 0 }).collect() };
    let spb = c.meter.steps();
    let bb = c.meter.beats();
    let mut out: Vec<Note> = vec![];
    let fill_kind = r.below(5);
    let mut order: Vec<i32> = vec![50, 48, 45, 43, 41]; if r.chance(0.3) { order = vec![38, 48, 38, 45, 41] }
    let n = song.sections.len();
    for si in 0..n {
        let s = song.sections[si].clone();
        if s.layers[6] <= 0.0 { continue }
        let lvl = if s.energy < 0.46 { 0 } else if s.energy < 0.74 { 1 } else { 2 };
        let build = s.kind == Kind::Build;
        let v = (0.55 + 0.45 * s.energy) * c.f.drums.min(1.1);
        // Fills announce something: most borders without a lift just play on.
        let rise = song.sections.get(si + 1).map_or(0.0, |q| q.energy - s.energy);
        let announce = rise > 0.06 || r.chance(0.3);
        // Drums that were not there before come in with a short pickup and settle over a few bars.
        let fresh = si > 0 && song.sections[si - 1].layers[6] <= 0.0 && !matches!(style, Drum::None | Drum::Sparse);
        let parting = song.sections.get(si + 1).map_or(false, |q| q.layers[6] <= 0.0);
        if fresh && !matches!(style, Drum::Orchestral) { let at = s.start_bar as f64 * bb; for (k, x) in [(4, CH), (3, SN), (2, SN), (1, K)] { out.push(Note::new(at - k as f64 * 0.25, 0.2, x, (0.6 - 0.07 * k as f32) * v)) } }
        let v0 = v;
        for bar in 0..s.bars {
            let ease = if fresh && !s.kind.is_hook() { 0.7 + 0.3 * (bar as f32 / 4.0).min(1.0) } else { 1.0 } * if parting && s.bars - bar <= 2 { 0.7 + 0.1 * (s.bars - bar) as f32 } else { 1.0 };
            let v = v0 * ease;
            let b0 = (s.start_bar + bar) as f64 * bb;
            let last = bar == s.bars - 1;
            let prog = bar as f32 / s.bars as f32;
            let fill = last && announce && si + 1 < n && !build && !matches!(style, Drum::None | Drum::Sparse) || (bar % 8 == 7 && !build && r.chance(0.4 * c.dna.ornament + 0.15));
            let cut = if fill { spb - *r.pick(&[4usize, 4, 8, 6]).min(&spb) } else { spb };
            if build {
                // accelerating snare roll, kick drops out for the last bar
                let step = if prog < 0.5 { 4 } else if prog < 0.75 { 2 } else { 1 };
                for st in (0..spb).step_by(step) { out.push(Note::new(b0 + st as f64 / 4.0, 0.2, SN, 0.25 + 0.6 * prog)) }
                if !last { for st in (0..spb).step_by(4) { out.push(Note::new(b0 + st as f64 / 4.0, 0.2, K, 0.8)) } }
                continue;
            }
            for (st, note, vel) in match feel[si] { 1 => &half.hits, 2 => &fast.hits, _ => &pats[lvl].hits } {
                if st / spb != bar % 2 { continue }
                let st = st % spb;
                if st >= cut && *note != K { continue }
                if s.kind == Kind::Intro && si == 0 && c.f.form == FormKind::Dance && prog < 0.5 && !matches!(note.abs(), 36 | 42) { continue }
                let b = b0 + st as f64 / 4.0;
                if *note < 0 { for k in 0..2 { out.push(Note::new(b + k as f64 * 0.125, 0.1, -note, vel * v * (0.8 + 0.2 * k as f32))) } }
                else { out.push(Note::new(b, 0.25, *note, vel * v)) }
            }
            if fill && cut < spb {
                let len = spb - cut;
                let step = if fill_kind == 1 && c.bpm < 130.0 { 1 } else if fill_kind == 4 { 3 } else { 2 - (fill_kind == 2 && c.bpm < 150.0) as usize };
                for (i, st) in (cut..spb).step_by(step).enumerate() {
                    let k = i * order.len() / (len / step + 1).max(1);
                    let nt = if matches!(style, Drum::House | Drum::Techno | Drum::Trance | Drum::Trap) { if fill_kind % 2 == 0 { SN } else { CLAP } } else { order[k.min(4)] };
                    out.push(Note::new(b0 + st as f64 / 4.0, 0.25, nt, (0.5 + 0.4 * i as f32 * step as f32 / len as f32) * v));
                }
            }
            if bar == 0 && s.energy > 0.55 && si > 0 && s.energy > song.sections[si - 1].energy + 0.06 && !matches!(style, Drum::Sparse | Drum::None) { out.push(Note::new(b0, 1.0, CRASH, 0.75 * v)) }
            if style == Drum::Swing && lvl == 2 && bar % 4 == 0 { out.push(Note::new(b0, 0.3, BELL, 0.4)) }
        }
    }
    let end = song.sections.last().map(|s| (s.start_bar + s.bars) as f64 * bb).unwrap();
    if song.total_beats > end + 0.1 && !matches!(style, Drum::None | Drum::Sparse) && song.sections.last().unwrap().energy > 0.35 {
        out.push(Note::new(end, 1.0, K, 0.9)); out.push(Note::new(end, 2.0, CRASH, 0.75));
    }
    // merge doubled hits
    out.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)).then(b.vel.total_cmp(&a.vel)));
    out.dedup_by(|a, b| a.pitch == b.pitch && (a.start - b.start).abs() < 1e-4);
    let kicks = out.iter().filter(|n| n.pitch == K && n.vel > 0.4).map(|n| n.start).collect();
    song.tracks[6] = out;

    // Percussion: interlocking Euclidean timelines.
    let menu: &[(i32, i32)] = match g.name { "Latin" | "Reggae" | "House" => &[(63, 64), (60, 61), (70, 70), (56, 56), (62, 63)], "Cinematic" | "Classical" | "Metal" => &[(47, 43), (41, 41), (81, 81), (54, 54)], _ => &[(70, 70), (54, 54), (82, 82), (63, 64), (75, 77), (60, 61)] };
    let a = *r.pick(menu); let b = *r.pick(menu);
    let (k1, k2) = (*r.pick(&[5usize, 7, 9, 11, 13]), *r.pick(&[3usize, 5, 7]));
    let (e1, e2) = (euclid(k1.min(spb), spb, r.below(spb)), euclid(k2, spb, r.below(spb)));
    let mut perc = vec![];
    for s in &song.sections {
        if s.layers[7] <= 0.0 { continue }
        for bar in 0..s.bars { for st in 0..spb {
            let t = (s.start_bar + bar) as f64 * bb + st as f64 / 4.0;
            let ac = c.accent[(bar % 2 * spb + st) % c.accent.len()];
            if e1[st] { perc.push(Note::new(t, 0.2, a.0, (0.28 + 0.3 * ac) * s.layers[7])) }
            if e2[st] && s.energy > 0.5 { perc.push(Note::new(t, 0.2, if bar % 2 == 0 { b.0 } else { b.1 }, (0.35 + 0.3 * ac) * s.layers[7])) }
        } }
    }
    song.tracks[7] = perc;
    let grid: String = c.accent.iter().take(spb).map(|a| if *a > 0.6 { '●' } else if *a > 0.35 { '○' } else { '·' }).collect();
    song.formulas.push(Formula {
        module: M_GROOVE,
        headline: format!("{} in {}{}", if c.meter == Meter::M44 || matches!(style, Drum::None | Drum::Orchestral | Drum::Sparse) { drum_name(style) } else { match c.meter { Meter::M34 => "waltz groove", Meter::M68 => "rolling compound groove", _ => "odd-metre groove" } }, c.meter.name(), if song.swing > 0.01 { format!(", {:.0}% swing", 50.0 + 25.0 * song.swing) } else { ", straight".into() }),
        detail: format!("Accent signature {grid} (shared by every part). Percussion: Euclid({}, {spb}) against Euclid({k2}, {spb}).{}", k1.min(spb), {
            let on = |k: u8| song.sections.iter().zip(&feel).filter(|(s, f)| **f == k && s.layers[6] > 0.0).map(|(s, _)| s.label.to_lowercase()).collect::<Vec<_>>().join(", ");
            let (h, d) = (on(1), on(2)); format!("{}{}", if h.is_empty() { String::new() } else { format!(" Half-time feel in {h}.") }, if d.is_empty() { String::new() } else { format!(" Double-time feel in {d}.") }) }),
    });
    kicks
}
