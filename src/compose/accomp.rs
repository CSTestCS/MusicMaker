//! Bass lines, chord figuration, pads and arpeggios.

use super::*;

fn low(pc: i32) -> i32 { let p = pc.rem_euclid(12); 28 + (p - 4).rem_euclid(12) }

pub fn bass(r: &mut Rng, c: &Ctx, song: &mut Song, kicks: &[f64]) {
    let g = c.g;
    let style = r.weighted(g.bass);
    song.styles.bass = Some(style);
    // a hook section may switch to a busier relative of the main style
    // The hook may use a busier relative of the same line, never an unrelated one.
    let alt = if r.chance(0.35) { match style { Bass::Root => Bass::Pulse, Bass::RootFifth => Bass::Pulse, Bass::Pulse => Bass::Octave, Bass::Pedal => Bass::Root, Bass::Offbeat => Bass::Octave, o => o } } else { style };
    let bb = c.meter.beats();
    let spb = c.meter.steps();
    let acc = |s: usize| c.accent[s % c.accent.len()];
    // Seeded riff: rhythm from the accent signature, intervals from the pentatonic frame.
    let dens = 0.35 + 0.5 * c.dna.density;
    let mut riff: Vec<(usize, i32, bool)> = vec![(0, 0, false)];
    for s in 1..spb * 2 {
        let on = acc(s) * if s % 2 == 0 { 1.0 } else { 0.6 };
        if on > 0.28 && r.chance(on * dens * 1.5) || s == spb {
            let iv = if s == spb && r.chance(0.6) { 0 } else { *r.pick(&[0, 0, 0, 7, 7, 12, 10, 5, 3, -2]) };
            riff.push((s, iv, r.chance(0.25)));
        }
    }
    let arp: Vec<i32> = r.pick(&[vec![0, 7, 12, 7], vec![0, 0, 12, 0], vec![0, 12, 7, 12], vec![0, 7, 12, 15], vec![0, 12, 0, 7], vec![0, 0, 7, 12]]).clone();
    let acid = euclid(*r.pick(&[9usize, 11, 13, 7]), 16, r.below(4));
    let acid_p: Vec<i32> = (0..16).map(|_| *r.pick(&[0, 0, 0, 0, 12, 12, 3, 7, 10, 1])).collect();
    let fifth_first = r.chance(0.2);
    let mut out: Vec<Note> = vec![];
    let ch = song.chords.clone();
    let end_bars = song.sections.iter().map(|s| s.bars).sum::<usize>() as f64 * bb;
    for (i, ev) in ch.iter().enumerate() {
        let s = &song.sections[ev.section];
        if ev.start >= end_bars - 1e-6 { out.push(Note::new(ev.start, ev.dur * 0.95, low(ev.key + ev.chord.bass), 0.85)); continue }
        if s.layers[5] <= 0.0 { continue }
        let v = (0.6 + 0.35 * s.energy) * s.layers[5].max(0.7);
        let root = low(ev.key + ev.chord.bass);
        let croot = low(ev.key + ev.chord.root);
        let next = ch.get(i + 1).map_or(root, |n| low(n.key + n.chord.bass));
        let iv = ev.chord.qual.intervals();
        let fifth = iv.iter().find(|x| (6..=8).contains(*x)).copied().unwrap_or(7);
        let third = iv.iter().find(|x| (3..=4).contains(*x)).copied().unwrap_or(5);
        let sty = if s.kind.is_hook() { alt } else { style };
        let sty = if s.energy < 0.4 && !matches!(sty, Bass::Pedal | Bass::Walking | Bass::Dub | Bass::Sub808 | Bass::Reese) { Bass::Root } else { sty };
        let (a, b) = (ev.start, ev.start + ev.dur);
        let mut put = |t: f64, d: f64, p: i32, vel: f32, slide: i32| if t < b - 1e-6 && t >= a - 1e-6 {
            let p = if p < 27 { p + 12 } else { p };
            out.push(Note { start: t, dur: d.min(b - t + 0.02), pitch: p, vel: vel * v, slide }) };
        let steps = || { let n = (ev.dur * 4.0).round() as usize; let s0 = (a * 4.0).round() as usize; (0..n).map(move |k| (a + k as f64 / 4.0, s0 + k)) };
        match sty {
            Bass::Root => {
                let mut t = a;
                while t < b - 1e-6 { let e = ((t / bb + 1e-6).floor() + 1.0) * bb; put(t, (e.min(b) - t) * 0.96, root, 0.85, 0); t = e }
                if s.energy > 0.6 && ev.dur >= bb { put(b - 0.5, 0.45, root + if fifth_first { fifth - 12 } else { fifth }, 0.6, 0) }
            }
            Bass::Pulse => for (t, k) in steps() { if k % 2 == 0 { put(t, 0.42, root, 0.68 + 0.27 * acc(k % (spb * 2)), 0) } },
            Bass::Offbeat => for (t, k) in steps() { if g.name == "Trance" { if k % 4 != 0 { put(t, 0.22, root, if k % 4 == 2 { 0.9 } else { 0.65 }, 0) } } else if k % 4 == 2 { put(t, 0.42, root, 0.9, 0) } else if k % 4 == 3 && acc(k) > 0.5 { put(t, 0.2, root + 12, 0.6, 0) } },
            Bass::Octave => for (t, k) in steps() { if k % 2 == 0 { put(t, 0.38, root + if k % 4 == 2 { 12 } else { 0 }, if k % 4 == 0 { 0.88 } else { 0.7 }, 0) } },
            Bass::Walking => {
                let n = ev.dur.round().max(1.0) as i32;
                let mut p = root;
                for q in 0..n {
                    let t = a + q as f64;
                    if q == 0 { p = root } else if q == n - 1 {
                        // approach the next root by half step or from its fifth
                        let tgt = if (next - p).abs() > 7 && next + 12 <= 50 { next + 12 } else { next };
                        p = tgt + *r.pick(&[-1, 1, 1, -1, 2, -2]);
                    } else {
                        let up = next + 12 * ((p - next) / 8).max(0) >= p;
                        let mut opts: Vec<i32> = (p - 5..=p + 5).filter(|x| *x != p && (28..=50).contains(x) && ev.chord.contains(x - ev.key)).collect();
                        if opts.is_empty() { opts.push(p + 2) }
                        let w: Vec<f32> = opts.iter().map(|x| if (*x > p) == up { 2.0 } else { 0.8 }).collect();
                        p = opts[r.weighted_idx(&w)];
                    }
                    put(t, 0.92, p, if q % 2 == 1 { 0.82 } else { 0.76 }, 0);
                    if song.swing > 0.3 && r.chance(0.1 + 0.12 * c.dna.ornament) { put(t + 0.5, 0.3, p, 0.45, 0) }
                }
            }
            Bass::Sub808 => {
                let ks: Vec<f64> = kicks.iter().cloned().filter(|k| *k >= a - 1e-6 && *k < b - 1e-6).collect();
                let ks = if ks.is_empty() || ks[0] > a + 0.6 { let mut x = vec![a]; x.extend(ks); x } else { ks };
                for (j, k) in ks.iter().enumerate() {
                    let e = ks.get(j + 1).copied().unwrap_or(b);
                    let hop = j > 0 && j == ks.len() - 1 && r.chance(0.3 + 0.3 * c.dna.ornament);
                    put(*k, (e - k).min(3.0) * 0.96, root + if hop { *r.pick(&[12, 7, 3]) } else { 0 }, 0.95, if hop { root } else { 0 });
                }
            }
            Bass::Arp => for (t, k) in steps() { let rate = if c.bpm > 120.0 { 2 } else { 1 }; if k % rate == 0 { put(t, 0.22 * rate as f64, root + arp[(k / rate) % 4] - if arp[(k / rate) % 4] == 15 { 15 - 12 - third } else { 0 }, 0.65 + 0.25 * acc(k), 0) } },
            Bass::RootFifth => {
                let beats: Vec<f64> = { let mut q = a; let mut v = vec![]; while q < b - 1e-6 { v.push(q); q += if c.meter == Meter::M44 { 2.0 } else if c.meter == Meter::M68 { 1.5 } else { bb } } v };
                for (j, t) in beats.iter().enumerate() { let f = j % 2 == 1; put(*t, if c.meter == Meter::M44 { 1.4 } else { 1.2 }, if f { if croot + fifth > 40 { croot + fifth - 12 } else { croot + fifth } } else { root }, if f { 0.72 } else { 0.86 }, 0) }
                if ev.dur >= bb && r.chance(0.35) { let d = (next - root).signum(); if d != 0 && c.meter == Meter::M44 { put(b - 1.0, 0.45, next - d * 3, 0.6, 0); put(b - 0.5, 0.45, next - d * if (next - root).abs() > 2 { 2 } else { 1 }, 0.65, 0) } }
            }
            Bass::Riff => for (t, k) in steps() {
                let q = k % (spb * 2);
                if t == a && !riff.iter().any(|x| x.0 == q) { put(t, 0.45, root, 0.85, 0) }
                if let Some((_, x, sl)) = riff.iter().find(|x| x.0 == q) {
                    let nx = riff.iter().map(|y| y.0).filter(|y| *y > q).min().unwrap_or(spb * 2);
                    let x = if t == a { 0 } else if *x == 7 { fifth } else if *x == 3 { third } else if *x == 10 && !iv.contains(&10) { if iv.contains(&11) { 12 } else { 7.min(fifth) } } else if *x == 5 && iv.contains(&6) { 3 } else { *x };
                    put(t, ((nx - q) as f64 / 4.0 * 0.85).min(1.2), root + x, 0.68 + 0.27 * acc(q), if *sl && x != 0 { root + x - 2 } else { 0 });
                }
            },
            Bass::Pedal => { let p = low(ev.key + if ev.chord.contains(0) || ev.chord.bass == 0 { 0 } else { ev.chord.bass }); put(a, ev.dur, p, 0.75, 0) }
            Bass::Tumbao => {
                let nb = (ev.dur / 2.0).round().max(1.0) as usize;
                for j in 0..nb {
                    let t = a + 2.0 * j as f64;
                    if j == 0 { put(t, 1.4, root, 0.75, 0) }
                    put(t + 1.5, 0.9, croot + if croot + fifth > 43 { fifth - 12 } else { fifth }, 0.72, 0);
                    if j + 1 < nb { put(t + 1.0, 0.45, root, 0.5, 0) }
                }
            }
            Bass::Dub => for (t, k) in steps() {
                let q = k % (spb * 2);
                if let Some((_, x, _)) = riff.iter().find(|x| x.0 == q && q % 2 == 0) {
                    let x = match *x { 7 => fifth, 3 | 10 => third, -2 | 5 => fifth - 12, o => o };
                    put(t, 0.7, root + x, 0.9, 0);
                }
            },
            Bass::Reese => { put(a, ev.dur.min(bb) * 0.98, root, 0.9, 0); let mut t = a + bb; while t < b - 0.1 { let d = bb.min(b - t); put(t, d * 0.6, root, 0.85, 0); put(t + d * 0.625, d * 0.36, root + *r.pick(&[0, 12, fifth]), 0.8, root); t += bb } }
            Bass::Melodic => {
                let n = ((ev.dur * 1.0).round() as i32).max(1);
                let sc = chord_scale(c.mode, &ev.chord);
                put(a, if n > 2 { 1.45 } else { 0.95 }, root, 0.85, 0);
                if n >= 2 {
                    let d = (next - root).signum(); let d = if d == 0 { 1 } else { d };
                    let mut path = vec![]; let mut p = next;
                    for _ in 0..(n - 1).min(2 + (c.dna.density * 2.0) as i32) { p -= d; while !sc.iter().any(|x| (*x - p + ev.key).rem_euclid(12) == 0) { p -= d } path.push(p) }
                    path.reverse();
                    let l = path.len();
                    for (j, p) in path.iter().enumerate() { put(b - (l - j) as f64 * if n > 3 { 1.0 } else { 0.5 }, if n > 3 { 0.9 } else { 0.45 }, *p, 0.7, 0) }
                }
            }
            Bass::Acid => for (t, k) in steps() { let q = k % 16; if acid[q] { let p = acid_p[q]; let p = if p == 3 { third } else if p == 1 { if c.mode.scale()[1] == 1 { 1 } else { 0 } } else { p }; put(t, if acid[(q + 1) % 16] { 0.24 } else { 0.4 }, root + p, 0.5 + 0.45 * acc(k), if q % 5 == 3 { root } else { 0 }) } },
        }
    }
    // Walk into the next section, so that the bass ties the two together.
    if !matches!(style, Bass::Pedal | Bass::Walking | Bass::Dub) {
        for i in 1..song.sections.len() {
            let at = song.sections[i].start_bar as f64 * bb;
            if song.sections[i - 1].layers[5] <= 0.0 || song.sections[i].layers[5] <= 0.0 || !r.chance(0.6) { continue }
            let Some(to) = out.iter().filter(|n| n.start >= at - 1e-6).min_by(|a, b| a.start.total_cmp(&b.start)).map(|n| n.pitch) else { continue };
            let ev = &ch[ch.partition_point(|c| c.start < at - 0.01).saturating_sub(1)];
            if ev.dur < 1.99 { continue }
            let from = out.iter().filter(|n| n.start < at - 1.01).max_by(|a, b| a.start.total_cmp(&b.start)).map_or(to, |n| n.pitch);
            let dir = if from > to || to - 4 < 28 { 1 } else { -1 };
            let sc = chord_scale(c.mode, &ev.chord);
            let step = |p: i32| { let mut p = p + dir; while !sc.iter().any(|x| (*x - p + ev.key).rem_euclid(12) == 0) { p += dir } p };
            let near = step(to); let far = step(near);
            out.retain(|n| n.start < at - 1.01 || n.start >= at - 1e-6);
            for n in out.iter_mut() { if n.start < at - 1.0 && n.start + n.dur > at - 1.0 { n.dur = at - 1.0 - n.start } }
            let v = 0.68 + 0.2 * song.sections[i].energy;
            out.push(Note::new(at - 1.0, 0.47, far, v)); out.push(Note::new(at - 0.5, 0.47, near, v));
        }
        out.sort_by(|a, b| a.start.total_cmp(&b.start));
    }
    song.tracks[5] = out;
    let nm = |b: Bass| match b { Bass::Root => "sustained roots", Bass::Pulse => "eighth-note pulse", Bass::Offbeat => "offbeat bass", Bass::Octave => "octave bounce", Bass::Walking => "walking line", Bass::Sub808 => "808 locked to the kick",
        Bass::Arp => "arpeggiated bass", Bass::RootFifth => "root–fifth alternation", Bass::Riff => "accent-built riff", Bass::Pedal => "pedal point", Bass::Tumbao => "tumbao (anticipated bass)", Bass::Dub => "dub line with rests", Bass::Reese => "long reese notes", Bass::Melodic => "stepwise connecting line", Bass::Acid => "acid sequence" };
    song.formulas.push(Formula {
        module: M_BASS, headline: if alt == style { nm(style).to_string() } else { format!("{}, {} in the hook", nm(style), nm(alt)) },
        detail: match style {
            Bass::Walking => "Root on beat one, chord tones between, half-step approach into the next root.".into(),
            Bass::Riff | Bass::Dub => format!("Rhythm drawn from the accent signature ({} hits in two bars); intervals bend to each chord.", riff.len()),
            Bass::Melodic => "Scale steps lead from each root to the next.".into(),
            _ => "Follows chord roots and inversions; phrase ends lead into the next chord.".into(),
        },
    });
}

pub fn chords(r: &mut Rng, c: &Ctx, song: &mut Song) {
    let g = c.g;
    let style = r.weighted(g.comp);
    song.styles.comp = Some(style);
    let alt = if r.chance(0.4) { match style { Comp::Block => Comp::Quarter, Comp::Ballad => Comp::Broken, Comp::Broken => Comp::Ballad, Comp::Alberti => Comp::Broken, Comp::Charleston => Comp::Stab, Comp::Pump => Comp::Gate, o => o } } else { style };
    let spb = c.meter.steps();
    let n2 = spb * 2;
    let bb = c.meter.beats();
    let acc = |s: usize| c.accent[s % c.accent.len()];
    // Rhythm masks fixed for the whole song.
    let k = 3 + (c.dna.density * 5.0) as usize + r.below(2);
    let mut rank: Vec<usize> = (0..n2).filter(|s| s % 2 == 0 || c.dna.syncopation > 0.55).collect();
    let jit: Vec<f32> = (0..n2).map(|_| r.f() * 0.35).collect();
    rank.sort_by(|a, b| (acc(*b) + jit[*b]).total_cmp(&(acc(*a) + jit[*a])));
    let mut stab = vec![false; n2];
    for s in rank.iter().take(k) { stab[*s] = true }
    let charl: Vec<usize> = r.pick(&[vec![0, 6], vec![0, 6, 20, 26], vec![2, 8, 22], vec![0, 14, 22], vec![6, 14, 20], vec![4, 10, 22, 28], vec![0, 6, 12, 22], vec![2, 14, 24]]).clone();
    let strum: Vec<(usize, bool)> = r.pick(&[
        vec![(0, true), (4, true), (6, false), (10, false), (12, true), (14, false)], vec![(0, true), (2, true), (4, true), (6, true), (8, true), (10, true), (12, true), (14, true)],
        vec![(0, true), (3, false), (6, true), (8, true), (11, false), (14, true)], vec![(0, true), (6, false), (8, true), (12, true), (14, false)], vec![(0, true), (4, true), (7, false), (8, true), (12, true), (15, false)],
        vec![(0, true), (4, true), (6, false), (8, true), (12, true), (14, false)]]).clone();
    let gate = euclid(*r.pick(&[7usize, 9, 10, 11, 5]), 16, r.below(16));
    let brk: Vec<usize> = { let mut v: Vec<usize> = (0..8).map(|_| r.below(4)).collect(); if r.chance(0.5) { v = vec![0, 1, 2, 3, 2, 1, 2, 3] } else if r.chance(0.4) { v = vec![0, 2, 1, 2, 3, 2, 1, 2] } v[0] = 0; v };
    let scr: Vec<f32> = (0..16).map(|s| if acc(s) > 0.5 { 0.75 } else if r.chance(0.55) { 0.25 } else { 0.0 }).collect();
    let mont: Vec<usize> = r.pick(&[vec![0, 3, 6, 8, 10, 12, 14], vec![0, 2, 6, 10, 12, 16, 18, 22, 26, 28], vec![2, 6, 8, 10, 14], vec![0, 4, 6, 10, 14]]).clone();
    let bossa: Vec<usize> = r.pick(&[vec![0, 6, 12, 20, 26], vec![0, 4, 10, 16, 22, 26], vec![2, 8, 14, 20, 26], vec![0, 6, 10, 16, 22, 28]]).clone();
    let mut out: Vec<Note> = vec![];
    let end_bars = song.sections.iter().map(|s| s.bars).sum::<usize>() as f64 * bb;
    for ev in &song.chords {
        let s = &song.sections[ev.section];
        if ev.start >= end_bars - 1e-6 { for (i, p) in ev.voicing.iter().enumerate() { out.push(Note::new(ev.start + i as f64 * 0.02, ev.dur * 0.95, *p, 0.75)) } continue }
        if s.layers[2] <= 0.0 { continue }
        let v = (0.5 + 0.38 * s.energy) * s.layers[2].max(0.7);
        let mut sty = if s.kind.is_hook() { alt } else { style };
        if s.energy < 0.38 && matches!(sty, Comp::Chug | Comp::Scratch | Comp::Montuno | Comp::Stab | Comp::Gate) { sty = if c.dna.space > 0.5 { Comp::Block } else { Comp::Broken } }
        let vo = &ev.voicing;
        let (a, b) = (ev.start, ev.start + ev.dur);
        let s0 = (a * 4.0).round() as usize;
        let n = (ev.dur * 4.0).round() as usize;
        let hit = |out: &mut Vec<Note>, t: f64, d: f64, vel: f32, up: bool, spread: f64| {
            let m = vo.len();
            for i in 0..m { let j = if up { m - 1 - i } else { i }; let t2 = t + i as f64 * spread; if t2 < b { out.push(Note::new(t2, d.min(b - t2), vo[j], vel * v * if up { 0.85 } else { 1.0 })) } }
        };
        match sty {
            Comp::Block => { let mut t = a; while t < b - 1e-6 { let d = (b - t).min(bb * 2.0); hit(&mut out, t, d * 0.97, 0.8, false, 0.012); t += d } }
            Comp::Quarter => for k in 0..n { let st = (s0 + k) % spb; if st % 4 == 0 { hit(&mut out, a + k as f64 / 4.0, 0.85, if st == 0 { 0.82 } else { 0.66 }, false, 0.0) } },
            Comp::Skank => for k in 0..n { if (s0 + k) % 4 == 2 { hit(&mut out, a + k as f64 / 4.0, 0.22, 0.85, (s0 + k) % 8 == 6, 0.008); } else if (s0 + k) % 8 == 7 && c.dna.density > 0.6 { hit(&mut out, a + k as f64 / 4.0, 0.15, 0.4, true, 0.0) } },
            Comp::Strum => {
                let mut any = false;
                for k in 0..n { let st = (s0 + k) % spb;
                    let h = if spb == 16 { strum.iter().find(|x| x.0 == st).map(|x| x.1) } else if st % 2 == 0 && (st % (if c.meter == Meter::M68 { 6 } else { 4 }) == 0 || acc(st) > 0.3) { Some(st % 4 == 0) } else { None };
                    if let Some(down) = h { let first = k == 0; any |= first; hit(&mut out, a + k as f64 / 4.0, if down { 0.9 } else { 0.45 }, if first { 0.85 } else if down { 0.68 } else { 0.5 }, !down, 0.022) } }
                if !any { hit(&mut out, a, 0.9, 0.8, false, 0.022) }
            }
            Comp::Broken | Comp::Alberti => {
                let rate = if sty == Comp::Alberti && c.bpm < 100.0 && c.dna.density > 0.5 { 1 } else { 2 };
                let m = vo.len();
                for k in (0..n).step_by(rate) {
                    let q = (s0 + k) / rate;
                    let i = if sty == Comp::Alberti { [0, m - 1, m / 2, m - 1][q % 4] } else { brk[q % 8] };
                    let p = if i >= m { vo[i % m] + 12 } else { vo[i] };
                    let t = a + k as f64 / 4.0;
                    hit_one(&mut out, t, if sty == Comp::Alberti { 0.25 * rate as f64 } else { (b - t).min(1.0) }, p, v * if (s0 + k) % 4 == 0 { 0.72 } else { 0.58 });
                }
            }
            Comp::Charleston => { let mut any = false; for k in 0..n { let st = (s0 + k) % n2; if charl.contains(&st) { any = true; hit(&mut out, a + k as f64 / 4.0, if st % 8 == 0 { 0.9 } else { 0.4 }, 0.6 + 0.2 * acc(st), false, 0.0) } } if !any { hit(&mut out, a + if ev.dur > 1.0 { 0.5 } else { 0.0 }, 0.6, 0.6, false, 0.0) } }
            Comp::Stab => { let mut any = false; for k in 0..n { let st = (s0 + k) % n2; if stab[st] { any = true; hit(&mut out, a + k as f64 / 4.0, 0.32, 0.6 + 0.3 * acc(st), false, 0.0) } } if !any { hit(&mut out, a, 0.5, 0.75, false, 0.0) } }
            Comp::Gate => for k in 0..n { if gate[(s0 + k) % 16] || k == 0 { hit(&mut out, a + k as f64 / 4.0, 0.2, 0.55 + 0.3 * acc(s0 + k), false, 0.0) } },
            Comp::Scratch => for k in 0..n { let x = scr[(s0 + k) % 16]; if x > 0.0 || k == 0 { let g = x < 0.5 && k > 0; hit(&mut out, a + k as f64 / 4.0, if g { 0.07 } else { 0.24 }, if g { 0.3 } else { 0.82 }, (s0 + k) % 2 == 1, 0.004) } },
            Comp::Chug => {
                let root = { let x = (ev.key + ev.chord.root).rem_euclid(12); 40 + (x - 4).rem_euclid(12) };
                let fifth = if ev.chord.qual.intervals().contains(&6) { 6 } else { 7 };
                for k in 0..n {
                    let st = (s0 + k) % n2; let t = a + k as f64 / 4.0;
                    let open = k == 0 || stab[st];
                    let chug = !open && (st % 2 == 0 || c.dna.density > 0.6 && g.name == "Metal" && acc(st) > 0.15);
                    if open { let mut l = 1; while k + l < n && !stab[(st + l) % n2] && l < 6 { l += 1 } let d = if s.kind.is_hook() { l as f64 / 4.0 } else { 0.45 }; for (iv, x) in [(0, 1.0), (fifth, 0.95), (12, 0.8)] { out.push(Note::new(t, d.min(b - t), root + iv, 0.88 * v * x)) } }
                    else if chug && !s.kind.is_hook() { for iv in [0, fifth] { out.push(Note::new(t, 0.16, root + iv, 0.5 * v)) } }
                }
            }
            Comp::Montuno => for k in 0..n { let st = (s0 + k) % n2; if mont.contains(&st) || mont.contains(&(st % 16)) && mont.iter().all(|x| *x < 16) || k == 0 { let i = st / 2; let t = a + k as f64 / 4.0; if i % 2 == 0 { hit(&mut out, t, 0.4, 0.72, false, 0.0) } else { let p = vo[i % vo.len()]; hit_one(&mut out, t, 0.4, p, 0.7 * v); hit_one(&mut out, t, 0.4, p + 12, 0.65 * v) } } },
            Comp::Ballad => {
                let m = vo.len();
                for k in 0..n { let st = (s0 + k) % spb; let t = a + k as f64 / 4.0;
                    if k == 0 { hit_one(&mut out, t, ev.dur.min(bb) * 0.95, vo[0] - 12, 0.7 * v); hit(&mut out, t, 0.95, 0.68, false, 0.015) } else if st % 4 == 0 { hit(&mut out, t, 0.9, 0.55, false, 0.01) } else if st % 4 == 2 && acc(st) > 0.35 { hit_one(&mut out, t, 0.5, vo[(st / 2) % m] , 0.5 * v) } }
            }
            Comp::Pump => for k in 0..n { let q = (s0 + k) % 4; if q == 2 || q == 3 && c.dna.density > 0.5 { hit(&mut out, a + k as f64 / 4.0, 0.24, if q == 2 { 0.85 } else { 0.6 }, false, 0.0) } },
            Comp::Bossa => { let mut any = false; for k in 0..n { let st = (s0 + k) % n2; if bossa.contains(&st) { any = true; hit(&mut out, a + k as f64 / 4.0, 0.7, 0.65, false, 0.006) } } if !any { hit(&mut out, a, 0.6, 0.65, false, 0.006) } }
        }
    }
    song.tracks[2] = out;
    let nm = |b: Comp| match b { Comp::Block => "held block chords", Comp::Quarter => "quarter-note chords", Comp::Skank => "offbeat skank", Comp::Strum => "strummed pattern", Comp::Broken => "broken chords", Comp::Alberti => "Alberti figure", Comp::Charleston => "Charleston comping", Comp::Stab => "accent stabs", Comp::Gate => "Euclidean gate",
        Comp::Scratch => "sixteenth scratch", Comp::Chug => "power-chord chug", Comp::Montuno => "montuno", Comp::Ballad => "ballad piano figure", Comp::Pump => "offbeat pump", Comp::Bossa => "bossa comping" };
    song.formulas.push(Formula {
        module: M_ACCOMP, headline: if alt == style { nm(style).into() } else { format!("{}, {} in the hook", nm(style), nm(alt)) },
        detail: format!("Voicings follow the shortest voice-leading path{}.", if g.strict_voices { ", avoiding parallel fifths and octaves" } else { "" }),
    });
}

fn hit_one(out: &mut Vec<Note>, t: f64, d: f64, p: i32, v: f32) { out.push(Note::new(t, d, p, v)) }

pub fn pad(_r: &mut Rng, c: &Ctx, song: &mut Song) {
    let mut out: Vec<Note> = vec![];
    let mut held: Vec<(i32, usize)> = vec![];
    for ev in &song.chords {
        let s = &song.sections[ev.section];
        if s.layers[3] <= 0.0 { held.clear(); continue }
        let v = (0.4 + 0.35 * s.energy) * s.layers[3].max(0.7);
        let mut now = vec![];
        for p in &ev.voicing {
            // common tones are tied over, as a string section would
            if let Some((_, i)) = held.iter().find(|h| h.0 == *p) {
                let i = *i;
                if out[i].dur + ev.dur <= 16.0 { out[i].dur = ev.start + ev.dur - out[i].start; now.push((*p, i)); continue }
            }
            out.push(Note::new(ev.start, ev.dur, *p, v));
            now.push((*p, out.len() - 1));
        }
        held = now;
    }
    song.tracks[3] = out;
    let _ = c;
}

pub fn arp(r: &mut Rng, c: &Ctx, song: &mut Song) {
    let order: Vec<i32> = match r.below(7) { 0 => vec![0, 1, 2, 3], 1 => vec![3, 2, 1, 0], 2 => vec![0, 1, 2, 3, 2, 1], 3 => vec![0, 3, 1, 2], 4 => vec![0, 2, 1, 3, 2, 4], 5 => vec![0, 1, 2, 4, 3, 1, 2, 5], _ => (0..8).map(|_| r.int(0, 5)).collect() };
    let rate = if c.bpm > 128.0 && !matches!(c.g.name, "Trance" | "Techno" | "Chiptune") || c.g.name == "Ambient" || r.chance(0.3) { 2usize } else { 1 };
    let ln = 16 / rate;
    let mask = if r.chance(0.5) { vec![true; ln] } else { euclid((ln * 5 / 8 + r.below(ln / 4 + 1)).min(ln), ln, r.below(ln)) };
    let oct = if r.chance(0.6) { 12 } else { 0 };
    let long = c.g.name == "Ambient" || c.g.name == "Cinematic";
    let mut out: Vec<Note> = vec![];
    for ev in &song.chords {
        let s = &song.sections[ev.section];
        if s.layers[4] <= 0.0 { continue }
        let v = (0.38 + 0.35 * s.energy) * s.layers[4].max(0.7);
        let s0 = (ev.start * 4.0).round() as usize;
        let n = (ev.dur * 4.0).round() as usize;
        let m = ev.voicing.len() as i32;
        if m == 0 { continue }
        for k in (0..n).step_by(rate) {
            let q = (s0 + k) / rate;
            if !mask[q % ln] { continue }
            let i = order[q % order.len()];
            let p = ev.voicing[(i % m) as usize] + 12 * (i / m) + oct;
            out.push(Note::new(ev.start + k as f64 / 4.0, 0.25 * rate as f64 * if long { 2.0 } else { 0.9 }, p, v * (0.7 + 0.35 * c.accent[(s0 + k) % c.accent.len()])));
        }
    }
    song.tracks[4] = out;
    if song.sections.iter().any(|s| s.layers[4] > 0.0) {
        let o = order.iter().map(|x| (x + 1).to_string()).collect::<Vec<_>>().join("-");
        if let Some(f) = song.formulas.iter_mut().find(|f| f.module == M_ACCOMP) { f.detail += &format!(" Arpeggio order {o} in {}.", if rate == 1 { "sixteenths" } else { "eighths" }) }
    }
}
