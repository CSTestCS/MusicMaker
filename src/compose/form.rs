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
            if matches!(g, "Country / Folk" | "Blues" | "Reggae" | "Metal") && r.chance(0.3) {
                return pick(r, &[
                    (&[Intro, Verse, Verse, Interlude, Verse, Verse, Tag], "strophic, every verse closing on the refrain", 2.0),
                    (&[Verse, Verse, Solo, Verse, Solo, Verse, Outro], "strophic with instrumental answers", 2.0),
                ]);
            }
            if matches!(g, "Classical" | "Ambient" | "Cinematic") && r.chance(0.8) {
                return pick(r, &[
                    (&[Theme, Theme, Development, Theme, Tag], "ternary A A B A", 3.0),
                    (&[Theme, Development, Theme, Bridge, Theme, Tag], "rondo A B A C A", 3.0),
                    (&[Intro, Theme, Bridge, Development, Climax, Theme, Outro], "sonata-like arch", 2.0),
                    (&[Theme, Theme, Bridge, Bridge, Tag], "binary A A B B", 1.5),
                    (&[Theme, Theme, Theme, Climax, Outro], "theme and variations", 1.5),
                    (&[Intro, Theme, Theme, Development, Climax, Climax], "cumulative form, every pass adds a layer", 1.8),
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
                (&[Intro, Verse, Chorus, Verse, Chorus, Bridge, Climax], "terminally climactic, a new finale crowns the song", 2.2),
                (&[Verse, PreChorus, Chorus, Verse, PreChorus, Chorus, Interlude, Climax, Climax], "terminally climactic with a long finale", 1.3),
                (&[Intro, Verse, Verse, Chorus, Chorus, Climax, Outro], "cumulative form, every pass adds a layer", 1.3),
            ])
        }
        FormKind::Dance => pick(r, &[
            (&[Intro, Verse, Build, Drop, Breakdown, Build, Drop, Outro], "build and drop, twice", 4.0),
            (&[Intro, Verse, Breakdown, Build, Drop, Drop, Interlude, Breakdown, Build, Drop, Outro], "extended club arc", 2.5),
            (&[Intro, Drop, Verse, Build, Drop, Breakdown, Build, Drop, Outro], "early drop", 2.0),
            (&[Intro, Verse, Verse, Drop, Interlude, Breakdown, Drop, Outro], "groove form without risers", 2.0),
            (&[Intro, Breakdown, Build, Drop, Verse, Breakdown, Build, Drop, Drop, Outro], "melodic opening", 2.0),
            (&[Intro, Verse, Theme, Verse, Theme, Drop, Drop, Outro], "cumulative form, every pass adds a layer", 1.5),
        ]),
        FormKind::Film => pick(r, &[
            (&[Intro, Theme, Development, Climax, Resolution], "slow burn", 3.0),
            (&[Theme, Development, Climax, Breakdown, Theme, Climax, Resolution], "two peaks", 2.5),
            (&[Intro, Theme, Bridge, Theme, Development, Climax, Outro], "arch with reprise", 2.5),
            (&[Climax, Breakdown, Theme, Development, Climax, Resolution], "in medias res", 1.5),
            (&[Intro, Development, Theme, Development, Climax, Theme, Outro], "question then answer", 2.0),
            (&[Theme, Theme, Development, Climax, Climax, Resolution], "cumulative form, every pass adds a layer", 1.8),
        ]),
        FormKind::Loop => pick(r, &[
            (&[Theme, Theme, Bridge, Theme], "A A B A loop", 3.0),
            (&[Theme, Theme, Bridge, Development], "A A B C loop", 3.0),
            (&[Theme, Bridge, Theme, Development, Climax], "A B A C D loop", 2.5),
            (&[Verse, Theme, Theme, Breakdown, Theme], "loop with quiet lap", 2.0),
            (&[Theme, Climax, Bridge, Climax], "battle loop", 1.5),
            (&[Theme, Bridge, Theme, Development, Bridge, Theme], "arch loop A B A C B A", 1.5),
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

/// How far a form is from what keeps listeners: a tune soon, an early hook that returns, a late peak.
fn judge(v: &[Section], c: &Ctx) -> f32 {
    let bar = (c.meter.beats() * 60.0 / c.bpm as f64) as f32;
    let total = v.iter().map(|s| s.bars).sum::<usize>() as f32 * bar;
    let hooks: Vec<usize> = (0..v.len()).filter(|i| v[*i].kind.is_hook()).collect();
    let mut x = 0.0;
    if !matches!(c.f.form, FormKind::Drift | FormKind::Jingle) {
        let wait: f32 = v.iter().take_while(|s| s.kind == Intro).map(|s| s.bars as f32 * bar).sum();
        x += (wait - 20.0).max(0.0) / 10.0;
        // Tension that builds and is released late.
        if v.len() >= 4 {
            let top = (0..v.len()).rev().max_by(|a, b| v[*a].energy.total_cmp(&v[*b].energy)).unwrap();
            x += (0.65 - (v[top].start_bar + v[top].bars) as f32 * bar / total).max(0.0) * 4.0;
        }
    }
    if matches!(c.f.form, FormKind::Song | FormKind::Dance | FormKind::Short) && !hooks.is_empty() {
        let first = v[hooks[0]].start_bar as f32 * bar;
        x += (first - if c.f.form == FormKind::Song { 64.0f32 } else { 78.0 }.min(total * 0.43)).max(0.0) / 15.0;
        // Runs of hooks count once: what matters is that it comes back.
        let visits = hooks.iter().filter(|i| **i == 0 || !v[**i - 1].kind.is_hook()).count();
        x += ((total / 75.0).round().clamp(1.0, 3.0) - visits as f32).max(0.0) * 0.8;
        let last = v[*hooks.last().unwrap()].start_bar as f32 * bar;
        x += (total * 0.5 - last).max(0.0) / total * 3.0;
    }
    x
}

/// Draft several forms and keep the first that does everything a listener needs, or the closest.
pub fn build(r: &mut Rng, c: &Ctx, secs: u32, out: &mut Vec<Formula>) -> (Vec<Section>, Ending, bool) {
    let mut best: Option<(f32, (Vec<Section>, Ending, bool), Vec<Formula>)> = None;
    for _ in 0..24 {
        let mut f = vec![]; let d = draft(r, c, secs, &mut f); let x = judge(&d.0, c);
        if best.as_ref().map_or(true, |b| x < b.0 - 0.01) { best = Some((x, d, f)) }
        if x < 0.02 { break }
    }
    let (_, d, f) = best.unwrap(); out.extend(f); d
}

fn draft(r: &mut Rng, c: &Ctx, secs: u32, out: &mut Vec<Formula>) -> (Vec<Section>, Ending, bool) {
    let (mut kinds, name) = template(r, c);
    let cumulative = name.starts_with("cumulative");
    let finale = name.starts_with("terminally");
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
    } else if r.chance(0.12) && kinds.len() > 4 {
        let p = r.int(1, kinds.len() as i32 - 2) as usize;
        kinds.insert(p, *r.pick(&[Interlude, Bridge])); twists.push("extra episode")
    }
    let bar_secs = c.meter.beats() * 60.0 / c.bpm as f64;
    let target_bars = secs as f64 / bar_secs;
    let blues = c.g.name == "Blues" && secs > 50;
    let sizes: &[usize] = if blues { &[12, 12, 24] } else if matches!(c.f.form, FormKind::Jingle) { &[4, 8] } else { &[8, 16, 32] };
    // Room for a section to unfold: verses, then hooks, may run to twice the unit before any new section is added.
    let wide = |k: Kind, w: u8| 1 + (w > 0 && matches!(k, Verse | Theme | Solo | Development) || w > 1 && matches!(k, Chorus | Drop | Climax)) as usize;
    let span = |k: &[Kind], u: usize, w: u8| k.iter().map(|x| (((rel(*x) * u as f32) as usize).max(2) * wide(*x, w)) as f64).sum::<f64>();
    let tot = |k: &[Kind], u: usize| span(k, u, 0);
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
        // The finale is the point of the form.
        if finale && kinds[p] == Climax && kinds.iter().filter(|k| **k == Climax).count() <= 1 { continue }
        kinds.remove(p);
    }
    let mut w = 0u8;
    while w < 2 && !blues && unit as f64 * 2.0 * bar_secs < 46.0 && !matches!(c.f.form, FormKind::Jingle | FormKind::Short) && span(&kinds, unit, w) < target_bars * 0.8 && span(&kinds, unit, w + 1) < target_bars * 1.25 { w += 1 }
    while span(&kinds, unit, w) < target_bars * 0.8 && guard < 40 {
        guard += 1;
        // Songs that build towards an ending grow before it, all others after their last full section.
        let builds = c.f.form == FormKind::Song && (finale || cumulative);
        let body: Vec<Kind> = kinds.iter().cloned().filter(|k| !matches!(k, Intro | Outro | Tag | Resolution) && !(builds && *k == Climax)).collect();
        if body.is_empty() { break }
        let n = body.len().min(3);
        let s = r.below(body.len() - n + 1);
        let at = if builds { kinds.iter().position(|k| *k == Climax) } else { None }.unwrap_or_else(|| kinds.iter().rposition(|k| !matches!(k, Outro | Tag | Resolution)).map_or(kinds.len(), |p| p + 1));
        // A lead-in or a breather only makes sense when something follows it.
        let mut add = body[s..s + n].to_vec();
        while !builds && add.last().map_or(false, |k| matches!(k, PreChorus | Build | Breakdown | Interlude)) { add.pop(); }
        for (i, k) in add.into_iter().enumerate() { kinds.insert(at + i, k) }
    }
    // Lead-ins that lost their hook go too.
    let lone = |k: &[Kind], i: usize| matches!(k[i], PreChorus | Build) && !k.get(i + 1).map_or(false, |x| x.is_hook() || *x == Build);
    if c.f.form != FormKind::Loop { while let Some(i) = (0..kinds.len()).find(|i| lone(&kinds, *i)).filter(|_| kinds.len() > 2) { kinds.remove(i); } }
    let mut sections: Vec<Section> = vec![];
    let mut counts = std::collections::HashMap::new();
    let mut passes = std::collections::HashMap::new();
    let n = kinds.len();
    let odd = r.chance(0.08 + 0.22 * c.dna.adventure) && !blues && !matches!(c.f.form, FormKind::Dance | FormKind::Short | FormKind::Jingle);
    // A second verse at half length keeps things moving; a last hook at double length pays them off.
    let telescope = c.f.form == FormKind::Song && (unit >= 16 || w > 0) && !blues && r.chance(0.35);
    let payoff = matches!(c.f.form, FormKind::Song | FormKind::Dance) && unit <= 16 && w < 2 && !blues && !finale && r.chance(0.3);
    let last_hook = kinds.iter().rposition(|k| k.is_hook());
    let second_verse = kinds.iter().enumerate().filter(|x| *x.1 == Verse).nth(1).map(|x| x.0).filter(|i| kinds[i - 1] != Verse);
    if telescope && second_verse.is_some() { twists.push("shortened second verse") }
    if payoff && last_hook.map_or(false, |h| h > 2) { twists.push("double-length last hook") }
    let mut bar = 0;
    for (i, k) in kinds.iter().enumerate() {
        let mut bars = ((rel(*k) * unit as f32) as usize).max(2) * wide(*k, w);
        if blues && matches!(k, Intro | Outro | Tag | Interlude) { bars = 4 }
        if bars % 2 == 1 { bars += 1 }
        if odd && matches!(k, Bridge | Interlude | Tag | Development | Intro) && bars >= 4 { bars += 2 }
        if telescope && second_verse == Some(i) { bars = (bars / 2).max(4) }
        if payoff && last_hook == Some(i) && i > 2 { bars *= 2 }
        let mat = if finale && *k == Climax { 8 } else { material(*k, r) };
        let pass = { let e = passes.entry((mat, k.is_hook())).or_insert(0usize); *e += 1; *e - 1 };
        let num = { let e = counts.entry(*k).or_insert(0); *e += 1; *e };
        let arc = i as f32 / (n.max(2) - 1) as f32;
        let mut e = base_energy(*k) + c.f.energy * 0.4 + (arc - 0.5) * (0.1 + 0.2 * c.dna.drama) + pass as f32 * 0.04;
        if c.f.variety < 0.4 { e = 0.5 + (e - 0.5) * 0.55 + c.f.energy * 0.3 }
        if c.f.form == FormKind::Trailer { e += arc * 0.15 }
        // One band plays the whole song: sections differ in degree.
        if !matches!(c.f.form, FormKind::Dance | FormKind::Trailer) { e = 0.58 + (e - 0.58) * 0.72 }
        let many = kinds.iter().filter(|x| *x == k).count() > 1;
        sections.push(Section {
            kind: *k, label: { let n = if mat == 8 { "Finale" } else { k.name() }; if many { format!("{n} {num}") } else { n.to_string() } }, start_bar: bar, bars,
            energy: e.clamp(0.08, 1.0), material: mat, key_shift: 0, pass, layers: [0.0; 8], late: [false; 8], leave: [false; 8], stop: 0.0, swell: 0.0, last: i == n - 1, bpm: c.bpm,
        });
        bar += bars;
    }
    // The last hook is the summit: earlier peaks are held back so that it can arrive.
    if !matches!(c.f.form, FormKind::Loop | FormKind::Bed | FormKind::Drift) {
        if let Some(h) = last_hook.filter(|h| *h > 0) {
            let top = sections.iter().map(|s| s.energy).fold(0.0, f32::max).max(0.6);
            sections[h].energy = top;
            for s in sections[..h].iter_mut() { s.energy = s.energy.min(top - 0.05 - 0.07 * c.dna.drama) }
        }
    }
    // Neighbours stay within reach of each other: quiet sections next to loud ones keep some of their drive.
    if !matches!(c.f.form, FormKind::Dance | FormKind::Trailer) {
        for i in 1..n { let e = sections[i - 1].energy - 0.24; sections[i].energy = sections[i].energy.max(e) }
        for i in (1..n).rev() { let e = sections[i].energy - 0.26; sections[i - 1].energy = sections[i - 1].energy.max(e) }
    }
    let ending = r.weighted(c.f.endings);
    let sk: Vec<String> = sections.iter().map(|s| format!("{} ({})", s.label, s.bars)).collect();
    let tw = if twists.is_empty() { String::new() } else { format!(" Seeded twist: {}.", twists.join(", ")) };
    out.push(Formula {
        module: M_FORM, headline: format!("{name}, {bar} bars of {}", c.meter.name()),
        detail: format!("{}.{tw} Ending: {}.", sk.join("  →  "), match ending { Ending::Big => "grand final chord", Ending::Cadence => "resolved cadence", Ending::Fade => "fade-out", Ending::Loop => "seamless loop", Ending::Sting => "short final hit" }),
    });
    (sections, ending, cumulative)
}

/// Decide which layers sound in each section. Energy opens layers in a seeded order.
pub fn arrange(r: &mut Rng, c: &Ctx, sections: &mut [Section], cumulative: bool, out: &mut Vec<Formula>) {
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
            s.layers[l] = if on { 0.72 + 0.28 * s.energy } else { 0.0 };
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
    let mut told: Vec<String> = vec![];
    let hooks: Vec<usize> = (0..n).filter(|i| sections[*i].kind.is_hook()).collect();
    // Hold something back the first time the hook is heard, and bring everything to the last one.
    if hooks.len() >= 2 {
        let spare: Vec<usize> = [1usize, 4, 7, 3].into_iter().filter(|l| present[*l] && sections[hooks[0]].layers[*l] > 0.0).collect();
        if !spare.is_empty() && r.chance(0.7) {
            let l = *r.pick(&spare);
            sections[hooks[0]].layers[l] = 0.0;
            told.push(format!("the first hook goes without the {}", ROLES[l].name().to_lowercase()));
        }
        let h = *hooks.last().unwrap();
        for l in 1..8 { if present[l] && !(l == 6 && c.f.drums < 0.4) { sections[h].layers[l] = sections[h].layers[l].max(0.85) } }
        if hooks.len() > 1 { told.push("the last hook uses every layer".into()) }
    }
    if cumulative {
        // One more layer with every section until the peak.
        let mut order: Vec<usize> = [5usize, 2, 3, 6, 4, 1, 7].into_iter().filter(|l| present[*l]).collect();
        let k = order.len(); if k > 3 { r.shuffle(&mut order[..k - 1]) }
        let peak = sections.iter().rposition(|s| s.kind.is_hook()).unwrap_or(n - 1).max(1);
        for i in 0..=peak {
            let open = 2 + (k.saturating_sub(2)) * i / peak;
            for (j, l) in order.iter().enumerate() { sections[i].layers[*l] = if j < open { sections[i].layers[*l].max(0.6 + 0.35 * i as f32 / peak as f32) } else { 0.0 } }
            if !order[..open.min(k)].iter().any(|l| matches!(l, 2 | 3 | 4)) { sections[i].layers[2] = 0.6 }
        }
        told.push(format!("layers pile up in the order {}", order.iter().map(|l| ROLES[*l].name().to_lowercase()).collect::<Vec<_>>().join(", ")));
    }
    // Long sections grow from within: one layer waits for the second half.
    let grow = r.chance(0.65);
    let mut grew = false;
    for s in sections.iter_mut().filter(|s| s.bars >= 8 && !s.kind.is_hook()) {
        let can: Vec<usize> = [7usize, 4, 1, 3].into_iter().filter(|l| s.layers[*l] > 0.0).collect();
        let sounding = s.layers.iter().filter(|x| **x > 0.0).count();
        if grow && sounding > 3 && !can.is_empty() && r.chance(0.7) { let l = can[r.below(can.len().min(3))]; if [2, 3, 4].iter().any(|x| *x != l && s.layers[*x] > 0.0) { s.late[l] = true; grew = true } }
    }
    if grew { told.push("long sections gain a layer half way".into()) }
    // A breath before a hook makes the arrival land.
    let stop_p = if matches!(c.f.form, FormKind::Bed | FormKind::Drift) || c.f.drums < 0.4 { 0.0 } else { 0.05 + 0.2 * c.dna.drama };
    let gap = *r.pick(&[1.0, 1.0, 2.0, c.meter.beats()]);
    let mut stops = 0;
    for i in 1..n {
        if sections[i].kind.is_hook() && !sections[i - 1].kind.is_hook() && sections[i - 1].bars >= 4 && r.chance(stop_p) { sections[i - 1].stop = gap; stops += 1 }
    }
    if stops > 0 { told.push(format!("the band stops for {} before {}", if gap >= c.meter.beats() { "a bar".into() } else { format!("{gap:.0} beat{}", if gap > 1.0 { "s" } else { "" }) }, if stops > 1 { "hooks" } else { "a hook" })) }
    // Bass and drums hold the song together. Once in, they stay to the end, apart from one breather.
    {
        let dance = matches!(c.f.form, FormKind::Dance | FormKind::Trailer);
        let first = (0..n).find(|i| sections[*i].kind != Intro).unwrap_or(0);
        let peak = hooks.last().copied().unwrap_or(n - 1);
        if !cumulative {
            if g.strict_voices { if r.chance(0.5) { sections[first].layers[5] = sections[first].layers[5].max(0.8) } } else { sections[first].layers[5] = sections[first].layers[5].max(0.85) }
            if present[6] && c.f.drums >= 0.4 && !g.strict_voices && r.chance(0.75) { sections[first].layers[6] = sections[first].layers[6].max(0.85) }
        }
        let mut rest = r.chance(0.5);
        for l in [5usize, 6] {
            if !present[l] { continue }
            let Some(a) = (0..n).find(|i| sections[*i].layers[l] > 0.0 && sections[*i].kind != Intro) else { continue };
            let z = (a..n).rev().find(|i| sections[*i].layers[l] > 0.0).unwrap_or(a).max(peak);
            for i in a..=z {
                if sections[i].layers[l] > 0.0 || cumulative && i <= peak { continue }
                let breather = matches!(sections[i].kind, Breakdown | Interlude);
                if breather && l == 6 && dance { continue }
                if breather && l == 6 && rest { rest = false; continue }
                sections[i].layers[l] = 0.8;
            }
        }
        // An ending thins out; it does not lose its floor.
        for i in peak.max(1)..n { if sections[i].layers[5] <= 0.0 && sections[i].layers[6] <= 0.0 && sections[i - 1].layers[5] > 0.0 { sections[i].layers[5] = 0.8 } }
    }
    // Parts carry over the borders: only one or two may change at once. Others wait for the middle
    // of the section, or play on.
    let mut held = 0;
    for i in 1..n {
        let end = |s: &Section, l: usize| s.layers[l] > 0.0 && !s.leave[l];
        let turn = |k: Kind| k.is_hook() || matches!(k, Breakdown | Intro | Build);
        let cap = if turn(sections[i].kind) || turn(sections[i - 1].kind) { 2 } else { 1 };
        let mut moved: Vec<usize> = (1..8).filter(|l| end(&sections[i - 1], *l) != (sections[i].layers[*l] > 0.0 && !sections[i].late[*l])).collect();
        if moved.len() <= cap { continue }
        // The rhythm section leads a change; colours follow.
        let hook = sections[i].kind.is_hook();
        moved.sort_by_key(|l| match (*l, hook) { (6, _) => 0, (5, true) => 1, (2, true) => 2, (4, _) => 3, (1, _) => 4, (3, _) => 5, (7, _) => 6, _ => 7 });
        for l in moved.split_off(cap) {
            held += 1;
            let was = sections[i - 1].layers[l];
            let s = &mut sections[i];
            if s.layers[l] > 0.0 { if s.bars >= 4 { s.late[l] = true } else { s.layers[l] = 0.0 } }
            else { s.layers[l] = was * 0.92; if s.bars >= 8 { s.leave[l] = true } }
        }
    }
    // The entry of a sound is one of the surest ways to move a listener: every piece has at least one.
    if n >= 3 && !(1..n).any(|i| (0..8).any(|l| sections[i].layers[l] > 0.0 && (sections[i - 1].layers[l] <= 0.0 || sections[i].late[l]))) {
        let mut at: Vec<usize> = (1..n).filter(|i| sections[*i].bars >= 4).collect();
        at.sort_by_key(|i| (i.abs_diff(n / 2), *i));
        let spot = at.iter().find_map(|i| { let s = &sections[*i]; let on: Vec<usize> = (1..8).filter(|l| s.layers[*l] > 0.0).collect(); let l = on.iter().copied().filter(|l| ![5, 6].contains(l)).last().or(on.last().copied())?; (on.len() >= 2).then_some((*i, l)) });
        if let Some((i, l)) = spot { sections[i].late[l] = true; sections[i].leave[l] = false; if i > 0 { sections[i - 1].leave[l] = true } told.push(format!("{} steps back and returns in the {}", ROLES[l].name().to_lowercase(), sections[i].label.to_lowercase())) }
        else if let Some(i) = (1..n).find(|i| (1..8).any(|l| sections[*i].layers[l] <= 0.0 && present[l])) { let l = (1..8).find(|l| sections[i].layers[*l] <= 0.0 && present[*l]).unwrap(); sections[i].layers[l] = 0.5 }
        else if let Some(l) = [3, 4, 2, 1, 7].into_iter().find(|l| sections[0].layers[*l] <= 0.0) { for s in &mut sections[n / 2..] { s.layers[l] = 0.45 } }
    }
    if held > 0 { told.push("parts enter and leave one or two at a time".into()) }
    // Loudness moves inside sections too.
    for i in 0..n {
        let rise = sections.get(i + 1).map_or(-0.15, |x| x.energy - sections[i].energy);
        sections[i].swell = match sections[i].kind { PreChorus | Build => 0.28, Development => 0.22, Outro | Resolution => -0.2, k if k.is_hook() => 0.05, _ => (rise * 0.4).clamp(-0.12, 0.18) } * (0.6 + 0.8 * c.dna.drama);
    }
    let names: Vec<&str> = ROLES.iter().enumerate().filter(|(i, _)| present[*i]).map(|(_, r)| r.name()).collect();
    out.push(Formula {
        module: M_ARRANGE,
        headline: format!("{} layers, opened by {}", names.len(), ROLES[opener].name().to_lowercase()),
        detail: format!("Layers enter when section energy passes their threshold. In use: {}. On repeats: {}.{}", names.join(", "),
            ["toggle the arpeggio", "add percussion", "add the counter-melody", "keep the texture"][device],
            if told.is_empty() { String::new() } else { let t = told.join("; "); format!(" {}{}.", t[..1].to_uppercase(), &t[1..]) }),
    });
}

/// Applies what `arrange` planned inside sections: late entries, early exits, stops, swells, and colours that fade in and out.
fn shape_note(secs: &[Section], i: usize, bb: f64, l: usize, n: &mut Note) -> bool {
    let s = &secs[i];
    let (a, len, half) = (s.start_bar as f64 * bb, s.bars as f64 * bb, (s.bars / 2) as f64 * bb);
    let x = n.start - a;
    if s.late[l] && x < half - 0.01 { return false }
    if s.leave[l] { if x >= half - 0.01 { return false } n.dur = n.dur.min(half - x) }
    if s.stop > 0.0 && l >= 2 {
        if x >= len - s.stop - 0.01 { return false }
        if x + n.dur > len - s.stop { n.dur = len - s.stop - x }
    }
    if matches!(l, 1 | 3 | 4 | 7) {
        let (from, to) = (if s.late[l] { half } else { 0.0 }, if s.leave[l] { half } else { len });
        let ramp = (4.0 * bb).min((to - from) / 2.0).max(0.01);
        let new = s.late[l] || i > 0 && (secs[i - 1].layers[l] <= 0.0 || secs[i - 1].leave[l]);
        let ends = s.leave[l] || secs.get(i + 1).map_or(false, |q| q.layers[l] <= 0.0 || q.late[l]);
        if new { n.vel *= 0.45 + 0.55 * ((x - from) / ramp).clamp(0.0, 1.0) as f32 }
        if ends { n.vel *= 0.45 + 0.55 * ((to - x) / ramp).clamp(0.0, 1.0) as f32 }
    }
    n.vel *= 1.0 + s.swell * ((x / len) as f32 - 0.5);
    true
}
pub fn shape(song: &mut Song) {
    let bb = song.bar_beats();
    let end = song.sections.last().map_or(0.0, |s| (s.start_bar + s.bars) as f64 * bb);
    let secs = song.sections.clone();
    for (l, t) in song.tracks.iter_mut().enumerate() {
        t.retain_mut(|n| {
            if n.start >= end - 1e-6 { return true }
            let bar = (n.start / bb + 1e-6) as usize;
            let i = secs.iter().rposition(|s| s.start_bar <= bar).unwrap_or(0);
            shape_note(&secs, i, bb, l, n)
        });
    }
    // The first beat after a stop is marked by the whole band.
    if !song.tracks[6].is_empty() {
        for i in 1..secs.len() { if secs[i - 1].stop > 0.0 && secs[i].layers[6] > 0.0 { let at = secs[i].start_bar as f64 * bb; if !song.tracks[6].iter().any(|n| (n.start - at).abs() < 0.01 && n.pitch == 49) { song.tracks[6].push(Note::new(at, 1.0, 49, 0.7)) } } }
    }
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
        if jump > 0.2 {
            if electronic || song.genre().name == "Cinematic" { fx.push(Fx::Impact { at }) }
            let len = (p.bars as f64 * bb).min(if p.kind == Build { 8.0 * bb } else { 2.0 * bb });
            if electronic { fx.push(Fx::Riser { start: at - len, len }) } else { fx.push(Fx::Swell { end: at, len: bb.min(4.0) }) }
        } else if jump < -0.25 && electronic {
            fx.push(Fx::Fall { at })
        }
    }
    song.fx = fx;
}
