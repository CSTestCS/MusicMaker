//! Form and arrangement: which sections exist, how long they are, how energy flows, who plays.

use super::*;
use Kind::*;

fn template(r: &mut Rng, c: &Ctx) -> (Vec<Kind>, String) {
    let g = c.g.name;
    let pick = |r: &mut Rng, v: &[(&[Kind], &str, f32)]| {
        let i = r.weighted_idx(&v.iter().map(|x| x.2).collect::<Vec<_>>());
        (v[i].0.to_vec(), v[i].1.to_string())
    };
    match c.f.form {
        FormKind::Song => {
            if matches!(g, "Jazz" | "Blues") && r.chance(0.75) {
                return pick(r, &[
                    (&[Intro, Theme, Theme, Solo, Solo, Theme, Outro], "head - solos - head", 3.0),
                    (&[Theme, Theme, Bridge, Theme, Solo, Solo, Bridge, Theme, Tag], "AABA head with solos and tag", 3.0),
                    (&[Intro, Theme, Solo, Interlude, Solo, Theme, Tag], "head - solo - interlude - solo - head", 2.0),
                ]);
            }
            if matches!(g, "Classical" | "Ambient" | "Cinematic") && r.chance(0.8) {
                return pick(r, &[
                    (&[Theme, Theme, Development, Theme, Tag], "ternary A A B A", 3.0),
                    (&[Theme, Development, Theme, Bridge, Theme, Tag], "rondo A B A C A", 3.0),
                    (&[Intro, Theme, Bridge, Development, Climax, Theme, Outro], "sonata-like arch", 2.0),
                    (&[Theme, Theme, Bridge, Bridge, Tag], "binary A A B B", 1.5),
                    (&[Theme, Theme, Theme, Climax, Outro], "theme and variations", 1.5),
                ]);
            }
            pick(r, &[
                (&[Intro, Verse, PreChorus, Chorus, Verse, PreChorus, Chorus, Bridge, Chorus, Outro], "verse / pre / chorus with bridge", 4.0),
                (&[Intro, Verse, Chorus, Verse, Chorus, Bridge, Chorus, Chorus, Outro], "verse-chorus with double last chorus", 4.0),
                (&[Chorus, Verse, PreChorus, Chorus, Verse, PreChorus, Chorus, Solo, Chorus], "cold open on the hook", 2.5),
                (&[Intro, Verse, Verse, Chorus, Verse, Chorus, Solo, Chorus, Outro], "double first verse with solo", 3.0),
                (&[Intro, Verse, Verse, Bridge, Verse, Solo, Bridge, Verse, Tag], "AABA song form", 2.0),
                (&[Intro, Verse, PreChorus, Chorus, PostChorus, Verse, PreChorus, Chorus, PostChorus, Bridge, Chorus, PostChorus], "post-chorus hook form", 2.5),
                (&[Verse, Chorus, Interlude, Verse, Chorus, Bridge, Solo, Chorus, Outro], "straight in, long middle section", 2.0),
                (&[Intro, Chorus, Verse, Interlude, Verse, Chorus, Breakdown, Chorus, Tag], "chorus first, late breakdown", 1.5),
            ])
        }
        FormKind::Dance => pick(r, &[
            (&[Intro, Verse, Build, Drop, Breakdown, Build, Drop, Outro], "build and drop, twice", 4.0),
            (&[Intro, Verse, Breakdown, Build, Drop, Drop, Interlude, Breakdown, Build, Drop, Outro], "extended club arc", 2.5),
            (&[Intro, Drop, Verse, Build, Drop, Breakdown, Build, Drop, Outro], "early drop", 2.0),
            (&[Intro, Verse, Verse, Drop, Interlude, Breakdown, Drop, Outro], "groove form without risers", 2.0),
            (&[Intro, Breakdown, Build, Drop, Verse, Breakdown, Build, Drop, Drop, Outro], "melodic opening", 2.0),
        ]),
        FormKind::Film => pick(r, &[
            (&[Intro, Theme, Development, Climax, Resolution], "slow burn", 3.0),
            (&[Theme, Development, Climax, Breakdown, Theme, Climax, Resolution], "two peaks", 2.5),
            (&[Intro, Theme, Bridge, Theme, Development, Climax, Outro], "arch with reprise", 2.5),
            (&[Climax, Breakdown, Theme, Development, Climax, Resolution], "in medias res", 1.5),
            (&[Intro, Development, Theme, Development, Climax, Theme, Outro], "question then answer", 2.0),
        ]),
        FormKind::Loop => pick(r, &[
            (&[Theme, Theme, Bridge, Theme], "A A B A loop", 3.0),
            (&[Theme, Theme, Bridge, Development], "A A B C loop", 3.0),
            (&[Theme, Bridge, Theme, Development, Climax], "A B A C D loop", 2.5),
            (&[Verse, Theme, Theme, Breakdown, Theme], "loop with quiet lap", 2.0),
            (&[Theme, Climax, Bridge, Climax], "battle loop", 1.5),
        ]),
        FormKind::Trailer => pick(r, &[
            (&[Intro, Theme, Development, Climax], "three-act rise", 3.0),
            (&[Climax, Breakdown, Build, Climax], "hook, breath, hit", 2.5),
            (&[Theme, Build, Climax, Breakdown, Climax], "false ending", 2.0),
        ]),
        FormKind::Bed => pick(r, &[
            (&[Intro, Theme, Bridge, Theme, Interlude, Theme, Outro], "A B A bed with breathers", 3.0),
            (&[Theme, Theme, Bridge, Theme, Bridge, Outro], "alternating bed", 3.0),
            (&[Intro, Verse, Theme, Verse, Theme, Interlude, Theme], "two-colour loop", 2.5),
            (&[Theme, Interlude, Bridge, Theme, Development, Theme], "wandering bed", 1.5),
        ]),
        FormKind::Drift => pick(r, &[
            (&[Intro, Theme, Interlude, Theme, Resolution], "tide form", 3.0),
            (&[Intro, Theme, Bridge, Interlude, Theme, Outro], "two shores", 2.5),
            (&[Theme, Development, Interlude, Resolution], "single long exhale", 2.0),
        ]),
        FormKind::Jingle => pick(r, &[
            (&[Theme, Climax], "statement and answer", 3.0),
            (&[Climax], "single hook", 1.0),
            (&[Intro, Climax], "pickup and hook", 2.0),
            (&[Theme, Build, Climax], "ramp to logo", 1.5),
        ]),
        FormKind::Short => pick(r, &[
            (&[Chorus, Verse, Chorus], "hook sandwich", 3.0),
            (&[Verse, Build, Drop], "ramp and drop", 2.5),
            (&[Intro, Chorus, Chorus], "double hook", 2.0),
            (&[Chorus, Breakdown, Chorus], "hook, breath, hook", 1.5),
        ]),
    }
}

/// Relative length of a section in units.
fn rel(k: Kind) -> f32 {
    match k {
        Intro | PreChorus | PostChorus | Interlude | Build | Tag => 0.5,
        Outro | Breakdown | Resolution => 0.75,
        _ => 1.0,
    }
}

fn base_energy(k: Kind) -> f32 {
    match k {
        Intro => 0.3, Verse => 0.48, PreChorus => 0.6, Chorus => 0.86, PostChorus => 0.8, Bridge => 0.5, Solo => 0.78, Build => 0.62,
        Drop => 0.96, Breakdown => 0.3, Interlude => 0.4, Outro => 0.35, Theme => 0.58, Development => 0.68, Climax => 0.95, Resolution => 0.34, Tag => 0.55,
    }
}

fn material(k: Kind, r: &mut Rng) -> usize {
    match k {
        Verse => 0, Chorus | Drop => 1, PreChorus | Build => 2, Bridge => 3, Theme => 4, Development => 5,
        Climax => if r.chance(0.5) { 4 } else { 1 },
        Solo => *r.pick(&[0, 1, 1]), PostChorus => 1, Interlude | Intro | Outro | Tag => 6, Breakdown => 7, Resolution => 4,
    }
}

pub fn build(r: &mut Rng, c: &Ctx, secs: u32, out: &mut Vec<Formula>) -> (Vec<Section>, Ending) {
    let (mut kinds, name) = template(r, c);
    let mut twists: Vec<&str> = vec![];
    // Seeded mutations of the template.
    let has = |k: &[Kind], x: Kind| k.contains(&x);
    if c.f.form == FormKind::Song && kinds.len() > 6 {
        if r.chance(0.25) && kinds[0] == Intro { kinds.remove(0); twists.push("no intro") }
        if r.chance(0.3) {
            if let Some(p) = kinds.iter().position(|k| *k == Bridge) { kinds[p] = *r.pick(&[Solo, Breakdown, Interlude]); twists.push("bridge swapped") }
        }
        if r.chance(0.25) && has(&kinds, Chorus) {
            let p = kinds.iter().rposition(|k| *k == Chorus).unwrap();
            if p > 0 && !matches!(kinds[p - 1], Breakdown | Interlude) { kinds.insert(p, Breakdown); twists.push("breakdown before the last chorus") }
        }
        if r.chance(0.2) && kinds.last() == Some(&Outro) { *kinds.last_mut().unwrap() = Tag; twists.push("tag ending") }
    } else if r.chance(0.3) && kinds.len() > 4 {
        let p = r.int(1, kinds.len() as i32 - 2) as usize;
        kinds.insert(p, *r.pick(&[Interlude, Bridge])); twists.push("extra episode")
    }
    let bar_secs = c.meter.beats() * 60.0 / c.bpm as f64;
    let target_bars = secs as f64 / bar_secs;
    let blues = c.g.name == "Blues" && secs > 50;
    let sizes: &[usize] = if blues { &[12, 12, 24] } else if matches!(c.f.form, FormKind::Jingle) { &[4, 8] } else { &[8, 16, 32] };
    let tot = |k: &[Kind], u: usize| k.iter().map(|x| ((rel(*x) * u as f32) as usize).max(2) as f64).sum::<f64>();
    let mut unit = *sizes.iter().min_by(|a, b| (tot(&kinds, **a) - target_bars).abs().total_cmp(&(tot(&kinds, **b) - target_bars).abs())).unwrap();
    // Trim or extend whole sections until the length is close to the target.
    let mut guard = 0;
    while tot(&kinds, unit) > target_bars * 1.22 && guard < 20 {
        guard += 1;
        if kinds.len() <= 3 {
            if unit > 4 && !blues { unit /= 2; continue } else if kinds.len() > 1 && !blues { kinds.remove(0); continue } else { break }
        }
        let p = 1 + r.below(kinds.len() - 2);
        if kinds[p].is_hook() && kinds.iter().filter(|k| k.is_hook()).count() <= 1 { continue }
        kinds.remove(p);
    }
    while tot(&kinds, unit) < target_bars * 0.8 && guard < 40 {
        guard += 1;
        let body: Vec<Kind> = kinds.iter().cloned().filter(|k| !matches!(k, Intro | Outro | Tag | Resolution)).collect();
        let n = body.len().min(3);
        let s = r.below(body.len() - n + 1);
        let at = kinds.iter().rposition(|k| !matches!(k, Outro | Tag | Resolution)).map_or(kinds.len(), |p| p + 1);
        for (i, k) in body[s..s + n].iter().enumerate() { kinds.insert(at + i, *k) }
    }
    let mut sections: Vec<Section> = vec![];
    let mut counts = std::collections::HashMap::new();
    let mut passes = std::collections::HashMap::new();
    let n = kinds.len();
    let odd = r.chance(0.08 + 0.22 * c.dna.adventure) && !blues && !matches!(c.f.form, FormKind::Dance | FormKind::Short | FormKind::Jingle);
    let mut bar = 0;
    for (i, k) in kinds.iter().enumerate() {
        let mut bars = ((rel(*k) * unit as f32) as usize).max(2);
        if blues && matches!(k, Intro | Outro | Tag | Interlude) { bars = 4 }
        if bars % 2 == 1 { bars += 1 }
        if odd && matches!(k, Bridge | Interlude | Tag | Development | Intro) && bars >= 4 { bars += 2 }
        let mat = material(*k, r);
        let pass = { let e = passes.entry((mat, k.is_hook())).or_insert(0usize); *e += 1; *e - 1 };
        let num = { let e = counts.entry(*k).or_insert(0); *e += 1; *e };
        let arc = i as f32 / (n.max(2) - 1) as f32;
        let mut e = base_energy(*k) + c.f.energy * 0.4 + (arc - 0.5) * (0.1 + 0.2 * c.dna.drama) + pass as f32 * 0.04;
        if c.f.variety < 0.4 { e = 0.5 + (e - 0.5) * 0.55 + c.f.energy * 0.3 }
        if c.f.form == FormKind::Trailer { e += arc * 0.15 }
        let many = kinds.iter().filter(|x| *x == k).count() > 1;
        sections.push(Section {
            kind: *k, label: if many { format!("{} {num}", k.name()) } else { k.name().to_string() }, start_bar: bar, bars,
            energy: e.clamp(0.08, 1.0), material: mat, key_shift: 0, pass, layers: [0.0; 8], last: i == n - 1,
        });
        bar += bars;
    }
    let ending = r.weighted(c.f.endings);
    let sk: Vec<String> = sections.iter().map(|s| format!("{} ({})", s.label, s.bars)).collect();
    let tw = if twists.is_empty() { String::new() } else { format!(" Seeded twist: {}.", twists.join(", ")) };
    out.push(Formula {
        module: M_FORM, headline: format!("{name}, {bar} bars of {}", c.meter.name()),
        detail: format!("{}.{tw} Ending: {}.", sk.join("  →  "), match ending { Ending::Big => "grand final chord", Ending::Cadence => "resolved cadence", Ending::Fade => "fade-out", Ending::Loop => "seamless loop", Ending::Sting => "short final hit" }),
    });
    (sections, ending)
}

/// Decide which layers sound in each section. Energy opens layers in a seeded order.
pub fn arrange(r: &mut Rng, c: &Ctx, sections: &mut [Section], out: &mut Vec<Formula>) {
    // threshold at which a layer enters; seed shuffles the texture
    let g = c.g;
    let mut th = [0.38f32, 0.72, 0.24, 0.5, 0.55, 0.36, 0.42, 0.7];
    for t in th.iter_mut() { *t += r.range(-0.18, 0.18) }
    let present = [
        true,
        r.chance(0.35 + 0.65 * g.counter * c.f.variety.max(0.4)),
        true,
        r.chance(g.pad),
        r.chance(g.arp),
        true,
        !matches!(g.drums[0].0, Drum::None) || r.chance(0.2),
        r.chance(0.35 + 0.4 * c.dna.density) && c.f.drums > 0.4 && g.name != "Classical",
    ];
    let choices: Vec<usize> = [2usize, 3, 4, 5, 6, 2, 0].into_iter().filter(|l| present[*l]).collect();
    let opener = *r.pick(&choices);
    let device = r.below(4);
    let n = sections.len();
    for (i, s) in sections.iter_mut().enumerate() {
        for l in 0..8 {
            let mut on = present[l] && s.energy >= th[l];
            match (s.kind, l) {
                (Intro, 0) => on = opener == 0,
                (Intro, _) if l == opener => on = present[l],
                (Breakdown | Interlude, 6) => on = on && r.chance(0.35),
                (Breakdown, 5) => on = r.chance(0.45),
                (Breakdown, 3) => on = present[3] || g.pad > 0.2,
                (Verse | Theme | Chorus | PostChorus | Solo | Climax | Development, 0) => on = true,
                (Drop, 0) => on = true,
                (Build, 0) => on = r.chance(0.4),
                (Bridge, 6) => on = on && r.chance(0.8),
                (Bridge, 4) => on = present[4] && r.chance(0.6),
                (Outro, 0) => on = r.chance(0.3),
                (Resolution | Tag, 0) => on = true,
                _ => {}
            }
            if s.kind.is_hook() && matches!(l, 2 | 5) { on = true }
            if s.kind.is_hook() && l == 6 && present[6] { on = true }
            if c.f.form == FormKind::Dance && l == 6 && matches!(s.kind, Intro | Outro) { on = true }
            s.layers[l] = if on { (0.55 + 0.5 * s.energy).min(1.0) } else { 0.0 };
        }
        // never leave a section without harmony
        if s.layers[2] + s.layers[3] + s.layers[4] == 0.0 { s.layers[if present[3] && r.chance(0.5) { 3 } else { 2 }] = 0.6 }
        // one seeded arrangement device on repeats
        if s.pass > 0 && i + 1 < n && !s.kind.is_hook() {
            match device {
                0 => s.layers[4] = if s.layers[4] > 0.0 { 0.0 } else if present[4] { 0.6 } else { 0.0 },
                1 => s.layers[7] = if present[7] { 0.7 } else { 0.0 },
                2 => s.layers[1] = if present[1] { 0.6 } else { 0.0 },
                _ => {}
            }
        }
        if c.f.drums < 0.4 { s.layers[6] *= 0.6 }
        s.layers[0] *= 0.8 + 0.2 * c.f.melody.min(1.0);
    }
    let names: Vec<&str> = ROLES.iter().enumerate().filter(|(i, _)| present[*i]).map(|(_, r)| r.name()).collect();
    out.push(Formula {
        module: M_ARRANGE,
        headline: format!("{} layers, opened by {}", names.len(), ROLES[opener].name().to_lowercase()),
        detail: format!("Layers enter when section energy passes their threshold. In use: {}. On repeats: {}.", names.join(", "),
            ["toggle the arpeggio", "add percussion", "add the counter-melody", "keep the texture"][device]),
    });
}

pub fn effects(song: &mut Song) {
    let bb = song.bar_beats();
    let quiet = song.function().energy < -0.15 || song.genre().strict_voices && song.genre().name == "Classical";
    if quiet { return }
    let electronic = song.genre().sidechain > 0.0;
    let mut fx = vec![];
    for i in 1..song.sections.len() {
        let (p, s) = (&song.sections[i - 1], &song.sections[i]);
        let at = s.start_bar as f64 * bb;
        let jump = s.energy - p.energy;
        if jump > 0.18 {
            if electronic || song.genre().name == "Cinematic" { fx.push(Fx::Impact { at }) }
            let len = (p.bars as f64 * bb).min(if p.kind == Build { 8.0 * bb } else { 2.0 * bb });
            if electronic { fx.push(Fx::Riser { start: at - len, len }) } else { fx.push(Fx::Swell { end: at, len: bb.min(4.0) }) }
        } else if jump < -0.25 && electronic {
            fx.push(Fx::Fall { at })
        }
    }
    song.fx = fx;
}
