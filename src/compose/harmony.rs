//! Harmony: progressions grow from functional grammar, root-motion cycles, blues forms, ii-V
//! chains, modal vamps, pedals or historical schemata, then pass through substitution rules.

use super::*;
use std::collections::BTreeMap;
use super::appeal::{chord_surprise, code};
use super::hits::{CHARTED, LOOPS};
use Func::*;
use Qual::*;

#[derive(Clone, Debug)]
struct Slot { bars: f64, chord: Chord }
#[derive(Clone, Debug)]
struct Prog4 { slots: Vec<Slot>, how: String }
impl Prog4 {
    fn bars(&self) -> f64 { self.slots.iter().map(|s| s.bars).sum() }
    fn text(&self) -> String { self.slots.iter().map(|s| s.chord.roman.clone()).collect::<Vec<_>>().join(" – ") }
}

struct H<'a> { c: &'a Ctx<'a>, ext: f32, spice: f32 }

/// Textbook preference for diatonic root motion of -3..=3 steps.
const MOTION: [f32; 7] = [2.0, 2.2, 1.4, 0.12, 2.2, 0.7, 3.2]; // up a 5th, down a 3rd, down a step, same, up a step, up a 3rd, up a 4th
const MOTION_NAME: [&str; 7] = ["rising fifths", "falling thirds", "falling steps", "static roots", "rising steps", "rising thirds", "falling fifths"];

impl H<'_> {
    fn dress(&self, r: &mut Rng, deg: usize) -> Chord {
        let m = self.c.mode;
        let lvl = if r.chance(self.ext) { 1 + r.chance(self.ext - 0.35) as u8 } else { 0 };
        let mut ch = diatonic(m, deg, lvl);
        if lvl == 0 && r.chance(0.1 + 0.25 * self.c.g.ext + 0.12 * self.c.dna.adventure) && !self.c.g.strict_voices {
            let s = m.scale();
            let has = |i: i32| s.iter().any(|x| (*x - ch.root - i).rem_euclid(12) == 0);
            let q = match (ch.qual, r.below(3)) {
                (Maj, 0) if has(2) => Add9, (Maj, 1) if has(5) && ch.func == Dominant => Sus4, (Maj | Min, 2) if has(2) => Sus2,
                (Min, _) if has(2) => MinAdd9, (q, _) => q,
            };
            ch.qual = q;
            ch.roman = if matches!(q, Sus2 | Sus4) { format!("{}{}", ch.roman, q.suffix()) } else { roman(deg, 0, q) };
        }
        ch
    }
    fn dominant(&self, r: &mut Rng) -> Chord {
        let g = self.c.g;
        let q = if r.chance(self.ext) {
            if self.c.mode.is_minor() { *r.pick(&[Dom7, Dom7b9, Dom7s9]) } else { *r.pick(&[Dom7, Dom9, Dom13]) }
        } else if g.strict_voices || r.chance(0.4) { Dom7 } else { Maj };
        Chord::new(7, if g.power_chords { Maj } else { q }, Dominant, roman(4, 0, q))
    }
    fn usable(&self, r: &mut Rng, deg: usize) -> bool {
        diatonic(self.c.mode, deg, 0).qual != Dim && diatonic(self.c.mode, deg, 0).qual != Aug || (self.c.g.strict_voices || self.c.g.ext > 0.8) && r.chance(0.3)
    }
    fn motion_w(&self, k: usize) -> f32 { MOTION[k] * (0.12 + 2.0 * self.c.dna.motion[k] * self.c.dna.motion[k]) }

    /// Loop from root-motion preferences; may begin away from the tonic.
    fn root_loop(&self, r: &mut Rng, n: usize, avoid_start: Option<usize>) -> Prog4 {
        let mut best: Option<(f32, Vec<usize>, Vec<usize>)> = None;
        for _ in 0..14 {
            let mut sw = [5.0, 0.7, 0.5, 2.0, 0.5, 2.6, 0.4];
            if let Some(cd) = self.c.mode.colour_degree() { sw[cd] += 0.6 }
            if let Some(a) = avoid_start { sw[a] *= 0.12 }
            let mut d = vec![r.weighted_idx(&sw)];
            let mut mv = vec![];
            if !self.usable(r, d[0]) { continue }
            let mut guard = 0;
            while d.len() < n && guard < 60 {
                guard += 1;
                let w: Vec<f32> = (0..7).map(|k| self.motion_w(k)).collect();
                let k = r.weighted_idx(&w);
                let x = (*d.last().unwrap() as i32 + k as i32 - 3).rem_euclid(7) as usize;
                if !self.usable(r, x) { continue }
                if d.len() >= 2 && d[d.len() - 2] == x && !r.chance(0.25) { continue }
                d.push(x); mv.push(k);
            }
            if d.len() < n { continue }
            let mut s = 0.0;
            if d.contains(&0) { s += 1.5 }
            let uniq = d.iter().collect::<std::collections::BTreeSet<_>>().len();
            s += uniq as f32 * 0.5;
            if let Some(cd) = self.c.mode.colour_degree() { if d.contains(&cd) { s += 1.0 } }
            if degree_func(self.c.mode, *d.last().unwrap()) != Tonic { s += 0.7 } // pulls back to the top
            s += r.f() * 1.6;
            if best.as_ref().map_or(true, |b| s > b.0) { best = Some((s, d, mv)) }
        }
        let (_, d, mv) = best.unwrap_or((0.0, vec![0, 3, 4, 0][..n.min(4)].to_vec(), vec![6]));
        let mut cnt = [0; 7];
        for k in &mv { cnt[*k] += 1 }
        let top = (0..7).max_by_key(|k| cnt[*k]).unwrap();
        Prog4 { slots: d.iter().map(|x| Slot { bars: 1.0, chord: self.dress(r, *x) }).collect(), how: format!("root-motion loop led by {}", MOTION_NAME[top]) }
    }

    /// Tonic - predominant - dominant grammar, shaped as an antecedent (open) and consequent (closed).
    fn functional(&self, r: &mut Rng, n: usize) -> Prog4 {
        const OPEN: &[[Func; 4]] = &[[Tonic, Tonic, Predominant, Dominant], [Tonic, Predominant, Tonic, Dominant], [Tonic, Dominant, Tonic, Predominant], [Predominant, Tonic, Predominant, Dominant], [Tonic, Predominant, Predominant, Dominant]];
        const SHUT: &[[Func; 4]] = &[[Tonic, Predominant, Dominant, Tonic], [Predominant, Dominant, Tonic, Tonic], [Tonic, Tonic, Dominant, Tonic], [Predominant, Predominant, Dominant, Tonic]];
        let mut plan: Vec<Func> = vec![];
        while plan.len() < n {
            let shut = plan.len() + 4 >= n && n > 4;
            plan.extend(if shut { *r.pick(SHUT) } else { *r.pick(OPEN) });
        }
        plan.truncate(n);
        let m = self.c.mode;
        let mut d: Vec<usize> = vec![];
        for (i, f) in plan.iter().enumerate() {
            let mut w = [0.0f32; 7];
            for k in 0..7 {
                if degree_func(m, k) != *f || !self.usable(r, k) { continue }
                w[k] = match k { 0 => 5.0, 5 => 2.4, 2 => 1.1, 3 => 3.4, 1 => 2.4, 4 => 4.0, _ => 1.4 };
                if m.colour_degree() == Some(k) { w[k] *= 1.8 }
                if let Some(p) = d.last() {
                    let mv = (k as i32 - *p as i32 + 3).rem_euclid(7) as usize;
                    w[k] *= 0.3 + self.motion_w(mv);
                }
                if d.last() == Some(&k) { w[k] *= 0.2 }
            }
            if i == 0 && *f == Tonic { w[0] *= 2.0 }
            if i == n - 1 && *f == Tonic { w = [1.0, 0.0, 0.0, 0.0, 0.0, if r.chance(0.2) { 1.5 } else { 0.0 }, 0.0] }
            d.push(if w.iter().sum::<f32>() > 0.0 { r.weighted_idx(&w) } else { 0 });
        }
        let deceptive = plan.last() == Some(&Tonic) && *d.last().unwrap() == 5;
        let slots = d.iter().map(|k| Slot { bars: 1.0, chord: if *k == 4 && !m.is_minor() { self.dominant(r) } else { self.dress(r, *k) } }).collect();
        let sym: String = plan.iter().map(|f| match f { Tonic => "T", Predominant => "P", Dominant => "D" }).collect::<Vec<_>>().join("-");
        Prog4 { slots, how: format!("functional grammar {sym}{}", if deceptive { " with a deceptive close" } else { "" }) }
    }

    fn vamp(&self, r: &mut Rng) -> Prog4 {
        let m = self.c.mode;
        let mut w = [0.0, 0.8, 0.4, 2.0, 1.2, 1.6, 1.8];
        if let Some(k) = m.colour_degree() { w[k] += 5.0 }
        for k in 1..7 { if !self.usable(r, k) { w[k] = 0.0 } }
        let a = r.weighted_idx(&w);
        w[a] = 0.0;
        let mut d = vec![0, a];
        match r.below(4) { 0 => d.extend([0, r.weighted_idx(&w)]), 1 => d = vec![a, 0], _ => {} }
        Prog4 { slots: d.iter().map(|k| Slot { bars: 1.0, chord: self.dress(r, *k) }).collect(), how: format!("modal vamp on {}", m.name()) }
    }

    fn pedal(&self, r: &mut Rng, n: usize) -> Prog4 {
        let mut p = self.root_loop(r, n, None);
        p.slots[0].chord = self.dress(r, 0);
        for s in &mut p.slots { s.chord.bass = 0; if s.chord.root != 0 { s.chord.roman += "/1" } }
        p.how = "chords shifting over a tonic pedal".into();
        p
    }

    fn schema(&self, r: &mut Rng) -> Prog4 {
        let minor = self.c.mode.is_minor();
        let maj: &[(&str, &[usize])] = &[("Romanesca", &[0, 4, 5, 2, 3, 0, 3, 4]), ("circle of fifths", &[0, 3, 6, 2, 5, 1, 4, 0]), ("Prinner close", &[0, 5, 3, 0, 1, 4, 0, 4]),
            ("doo-wop turnaround", &[0, 5, 3, 4]), ("rising sequence", &[0, 1, 2, 3, 4, 5, 1, 4]), ("falling thirds", &[0, 5, 3, 1, 4, 0, 1, 4]), ("tonic–dominant period", &[0, 4, 0, 4, 0, 3, 4, 0]),
            ("royal road", &[3, 4, 2, 5]), ("plagal sway", &[0, 3, 0, 3, 5, 3, 0, 4]), ("Monte climb", &[3, 0, 4, 1, 5, 3, 4, 0]), ("Quiescenza", &[0, 0, 3, 4, 0, 0, 3, 0])];
        let min: &[(&str, &[usize])] = &[("La Folia", &[0, 4, 0, 6, 2, 6, 0, 4]), ("lament descent", &[0, 6, 5, 4]), ("circle of fifths", &[0, 3, 6, 2, 5, 1, 4, 0]),
            ("passamezzo antico", &[0, 6, 0, 4, 2, 6, 0, 4]), ("minor Romanesca", &[2, 6, 0, 4, 2, 6, 0, 4]), ("falling thirds", &[0, 5, 3, 1, 4, 0, 3, 4]),
            ("rising lament", &[0, 6, 5, 6]), ("Fonte descent", &[3, 6, 2, 5, 1, 4, 0, 4]), ("minor plagal sway", &[0, 3, 0, 3, 5, 3, 0, 4])];
        let (n, d) = *r.pick(if minor { min } else { maj });
        let mut d = d.to_vec();
        if d.len() == 8 && r.chance(0.3) { let h = r.below(2) * 4; d = d[h..h + 4].to_vec() }
        let slots = d.iter().map(|k| Slot { bars: 1.0, chord: if *k == 4 { self.dominant(r) } else { self.dress(r, *k) } }).collect();
        Prog4 { slots, how: format!("{n} schema") }
    }

    /// Neo-Riemannian chain: each step keeps two notes of the triad and moves the third by a step.
    fn riemann(&self, r: &mut Rng, n: usize) -> Prog4 {
        const UP: [&str; 12] = ["I", "bII", "II", "bIII", "III", "IV", "#IV", "V", "bVI", "VI", "bVII", "VII"];
        // P flips the third, L moves by a major third, R by a minor third.
        let step = |(root, minor): (i32, bool), t: usize| match (t, minor) { (0, m) => (root, !m), (1, false) => (root + 4, true), (1, true) => (root + 8, false), (_, false) => (root + 9, true), (_, true) => (root + 3, false) };
        let home = (0, self.c.mode.is_minor());
        let (mut best, mut path, mut word) = (f32::MIN, vec![home], String::new());
        for _ in 0..24 {
            let w = [0.7 + self.c.dna.adventure, 1.4, 1.1];
            let (mut p, mut s, mut last) = (vec![home], String::new(), 9);
            while p.len() < n {
                let mut w = w; if last < 3 { w[last] *= 0.12 }
                let mut x = *p.last().unwrap();
                for _ in 0..1 + r.chance(0.45) as usize { last = r.weighted_idx(&w); x = step(x, last); x.0 = x.0.rem_euclid(12); s.push(['P', 'L', 'R'][last]); w[last] = 0.05 }
                s.push(' '); p.push(x);
            }
            let uniq = p.iter().collect::<std::collections::BTreeSet<_>>().len() as f32;
            // Prefer chains that wander and can still slip back to the start.
            let e = p.last().unwrap(); let back = (0..3).any(|t| { let y = step(*e, t); (y.0.rem_euclid(12), y.1) == home });
            let sc = uniq + if back { 1.2 } else { 0.0 } + r.f() * 1.5;
            if sc > best { best = sc; path = p; word = s }
        }
        let slots = path.iter().map(|(x, m)| {
            let nm = UP[*x as usize]; let q = if self.c.g.power_chords { if *m { Min } else { Maj } } else if self.ext > 0.6 && r.chance(0.4) { if *m { MinAdd9 } else { Add9 } } else if *m { Min } else { Maj };
            Slot { bars: 1.0, chord: Chord::new(*x, q, if *x == 0 { Tonic } else { Predominant }, if *m { nm.to_lowercase() } else { nm.into() }) }
        }).collect();
        Prog4 { slots, how: format!("neo-Riemannian chain {}", word.trim_end().replace(' ', "–")) }
    }

    /// Rule of the octave: a bass line that walks the scale, each step with its traditional chord.
    fn octave_rule(&self, r: &mut Rng) -> Prog4 {
        let up = r.chance(0.35);
        let m = self.c.mode;
        let walk: Vec<usize> = match (up, r.below(3)) { (true, 0) => vec![0, 1, 2, 3], (true, _) => vec![0, 1, 2, 3, 4, 5, 6, 0], (false, 0) => vec![0, 6, 5, 4], (false, 1) => vec![0, 6, 5, 4, 3, 2, 1, 4], (false, _) => vec![5, 4, 3, 2, 3, 4, 0, 0] };
        let sc = m.scale();
        let slots = walk.iter().map(|b| {
            let deg = match b { 0 => 0, 1 => 4, 2 => 0, 3 => if r.chance(0.6) { 3 } else { 1 }, 4 => 4, 5 => if r.chance(0.5) { 3 } else { 5 }, _ => if m.is_minor() && !up { 6 } else { 4 } };
            let deg = if self.usable(r, deg) { deg } else { *b };
            let mut ch = diatonic(m, deg, if self.ext > 0.5 && deg != 0 { 1 } else { 0 });
            let bass = sc[*b];
            if ch.contains(bass) && ch.root != bass { ch.roman += if (bass - ch.root).rem_euclid(12) < 5 { "⁶" } else { "⁶₄" }; ch.bass = bass }
            Slot { bars: 1.0, chord: ch }
        }).collect();
        Prog4 { slots, how: format!("rule of the octave over a {} bass", if up { "rising" } else { "falling" }) }
    }

    fn blues(&self, r: &mut Rng) -> Prog4 {
        let minor = self.c.mode.is_minor();
        let i7 = |r: &mut Rng| if minor { Chord::new(0, if r.chance(0.5) { Min7 } else { Min }, Tonic, "i7") } else { Chord::new(0, *r.pick(&[Dom7, Dom9, Dom13]), Tonic, "I7") };
        let iv = |r: &mut Rng| if minor { Chord::new(5, Min7, Predominant, "iv7") } else { Chord::new(5, *r.pick(&[Dom7, Dom9]), Predominant, "IV7") };
        let v = || Chord::new(7, if minor { Dom7s9 } else { Dom7 }, Dominant, "V7");
        let one = i7(r); let four = iv(r);
        let mut b: Vec<Chord> = vec![one.clone(), one.clone(), one.clone(), one.clone(), four.clone(), four.clone(), one.clone(), one.clone(), v(), four.clone(), one.clone(), one.clone()];
        let mut tags = vec![];
        if r.chance(0.5) { b[1] = four.clone(); tags.push("quick change") }
        if r.chance(0.25 + 0.4 * self.spice) {
            b[7] = Chord::new(9, Dom7, Dominant, "VI7"); b[8] = Chord::new(2, if minor { HalfDim } else { Min7 }, Predominant, "ii7"); b[9] = v(); tags.push("jazz turnaround")
        } else if minor && r.chance(0.5) { b[8] = Chord::new(8, Dom7, Predominant, "bVI7"); b[9] = v(); tags.push("bVI turnaround") }
        else if r.chance(0.25) { b[9] = v(); tags.push("long dominant") }
        if r.chance(0.7) { b[11] = v(); tags.push("dominant lift") }
        if r.chance(0.3 * self.spice + 0.1) { b[5] = Chord::new(6, Dim7, Predominant, "#iv°7"); tags.push("diminished passing chord") }
        Prog4 { slots: b.into_iter().map(|c| Slot { bars: 1.0, chord: c }).collect(), how: format!("twelve-bar blues ({})", if tags.is_empty() { "plain".into() } else { tags.join(", ") }) }
    }

    /// ii-V chains that tonicise a seeded route of targets.
    fn jazz(&self, r: &mut Rng) -> Prog4 {
        let m = self.c.mode;
        let s = m.scale();
        let mut targets: Vec<(i32, bool, &str)> = vec![];
        for d in 1..6usize {
            let q = diatonic(m, d, 0).qual;
            if q == Dim || q == Aug || d == 4 && r.chance(0.5) { continue }
            targets.push((s[d], q == Min, ["", "ii", "iii", "IV", "V", "vi"][d]));
        }
        if self.spice > 0.35 { targets.extend([(8, false, "bVI"), (3, false, "bIII"), (4, false, "III"), (10, false, "bVII")]) }
        r.shuffle(&mut targets);
        let two_five = |r: &mut Rng, t: i32, min: bool, name: &str| -> [Slot; 2] {
            let sub = r.chance(0.3 * self.spice);
            let ii = Chord::new(t + 2, if min { HalfDim } else if r.chance(0.5) { Min9 } else { Min7 }, Predominant, if name.is_empty() { if min { "iiø7".to_string() } else { "ii7".into() } } else { format!("ii/{name}") });
            let v = if sub { Chord::new(t + 1, *r.pick(&[Dom7, Dom9]), Dominant, if name.is_empty() { "subV7".into() } else { format!("subV/{name}") }) }
                else { Chord::new(t + 7, if min { Dom7b9 } else { *r.pick(&[Dom7, Dom9, Dom13]) }, Dominant, if name.is_empty() { "V7".into() } else { format!("V7/{name}") }) };
            [Slot { bars: 0.5, chord: ii }, Slot { bars: 0.5, chord: v }]
        };
        let minor = m.is_minor();
        let tonic = |r: &mut Rng| if minor { Chord::new(0, *r.pick(&[Min9, Min6, Min7]), Tonic, "i") } else { Chord::new(0, *r.pick(&[Maj7, Maj9, Six]), Tonic, "I") };
        let mut sl: Vec<Slot> = vec![];
        let hops = 1 + r.below(3);
        if r.chance(0.6) { sl.push(Slot { bars: 1.0, chord: tonic(r) }) } else { sl.extend(two_five(r, 0, minor, "")); sl.push(Slot { bars: 1.0, chord: tonic(r) }) }
        let mut route = vec![];
        for t in targets.iter().take(hops) {
            sl.extend(two_five(r, t.0, t.1, t.2));
            let q = if t.1 { *r.pick(&[Min7, Min9]) } else if t.2 == "IV" && !minor { Maj7 } else { *r.pick(&[Maj7, Maj9]) };
            sl.push(Slot { bars: 1.0, chord: Chord::new(t.0, q, if t.2 == "IV" || t.2 == "ii" { Predominant } else { Tonic }, format!("{}{}", t.2, if t.1 { "7" } else { "maj7" })) });
            route.push(t.2);
        }
        sl.extend(two_five(r, 0, minor, ""));
        sl.push(Slot { bars: 1.0, chord: tonic(r) });
        // Stretch or trim to 4 or 8 bars.
        let len: f64 = sl.iter().map(|s| s.bars).sum();
        let want = if len > 5.0 { 8.0 } else { 4.0 };
        let mut need = want - len;
        let n = sl.len();
        let mut i = n - 1;
        while need > 0.01 { let add = if sl[i].bars < 1.0 && need >= 0.5 { 0.5 } else { need.min(1.0) }; sl[i].bars += add; need -= add; i = if i == 0 { n - 1 } else { i - 1 } }
        while need < -0.01 { let k = sl.iter().position(|s| s.bars > 0.5).unwrap_or(0); sl[k].bars -= 0.5; need += 0.5 }
        Prog4 { slots: sl, how: format!("ii–V chain visiting {}", if route.is_empty() { "the tonic".into() } else { route.join(", ") }) }
    }

    /// A loop that many chart songs share, in this song's scale.
    fn charted(&self, r: &mut Rng) -> Option<Prog4> {
        let m = self.c.mode; let sc = m.scale(); let minor = m.is_minor();
        let mut opts: Vec<([u8; 4], f32, u16)> = vec![];
        for (l, n) in LOOPS {
            // Charts write the relative minor from the major tonic: vi IV I V is i bVI bIII bVII.
            for turn in 0..if minor { 2 } else { 1 } {
                let q = l.map(|x| if turn == 1 { (x % 12 + 3) % 12 + x / 12 * 12 } else { x });
                let odd = q.iter().filter(|x| { let d = sc.iter().position(|s| *s == (**x % 12) as i32); d.map_or(true, |d| { let t = diatonic(m, d, 0).qual; t.is_minor() != (**x > 11) || t == Dim }) }).count();
                let home = q.iter().any(|x| *x == if minor { 12 } else { 0 });
                if !home || odd > (self.c.dna.adventure > 0.55) as usize { continue }
                let uniq = q.iter().collect::<std::collections::BTreeSet<_>>().len();
                let w = (*n as f32).powf(0.35) * [0.0, 0.3, 1.0, 1.5][uniq - 1] * if odd > 0 { 0.5 } else { 1.0 };
                opts.push((q, w, *n));
            }
        }
        if opts.is_empty() { return None }
        let (q, _, n) = opts[r.weighted_idx(&opts.iter().map(|x| x.1).collect::<Vec<_>>())];
        let mut slots: Vec<Slot> = vec![];
        for (i, x) in q.iter().enumerate() {
            if i > 0 && q[i - 1] == *x { slots.last_mut().unwrap().bars += 1.0; continue }
            let (root, mi) = ((*x % 12) as i32, *x > 11);
            let ch = match sc.iter().position(|s| *s == root).filter(|d| diatonic(m, *d, 0).qual.is_minor() == mi && diatonic(m, *d, 0).qual != Dim) {
                Some(4) if !mi => self.dominant(r),
                Some(d) => self.dress(r, d),
                None => { let nm = ["I", "bII", "II", "bIII", "III", "IV", "#IV", "V", "bVI", "VI", "bVII", "VII"][root as usize]; Chord::new(root, if mi { Min } else { Maj }, if root == 7 { Dominant } else if root == 0 { Tonic } else { Predominant }, if mi { nm.to_lowercase() } else { nm.into() }) }
            };
            slots.push(Slot { bars: 1.0, chord: ch });
        }
        Some(Prog4 { slots, how: format!("a loop shared by {n} of {CHARTED} chart songs") })
    }

    /// How far a progression is from what listeners enjoy: familiar on the whole, a clear home, at
    /// most one surprise. 0 is ideal.
    fn judge(&self, p: &Prog4) -> f32 {
        let q: Vec<u8> = p.slots.iter().map(|s| code(&s.chord)).collect();
        let n = q.len();
        let b: Vec<f32> = (0..n).map(|i| (q[i], q[(i + 1) % n])).filter(|(a, b)| a != b).map(|(a, b)| chord_surprise(a, b)).collect();
        if b.is_empty() { return 1.5 }
        let mean = b.iter().sum::<f32>() / b.len() as f32;
        // Idioms with their own chord language are held to the chart songs more loosely.
        let own = matches!(self.c.g.name, "Jazz" | "Classical" | "Cinematic" | "Ambient" | "Blues");
        let want = 2.0 + 1.3 * self.c.dna.adventure;
        let home = p.slots.iter().filter(|s| s.chord.root == 0).map(|s| s.bars).sum::<f64>() / p.bars();
        let mut c = if own { 0.45 } else { 1.0 } * (mean - want).abs() + 2.5 * (mean - 3.7).max(0.0);
        c += b.iter().filter(|x| **x > 5.0).skip(1).count() as f32 * 0.8 + b.iter().filter(|x| **x > 7.0).count() as f32 * if own { 0.7 } else { 1.0 };
        c += 4.0 * (0.25 - home as f32).max(0.0) + if home == 0.0 { 1.5 } else { 0.0 };
        if p.slots[0].chord.root != 0 { c += 0.3 }
        c
    }

    /// Draft many progressions and keep one of the best.
    fn best(&self, r: &mut Rng, n: usize, mut draft: impl FnMut(&mut Rng) -> Prog4) -> Prog4 {
        let mut v: Vec<(f32, Prog4)> = (0..n).map(|_| { let p = draft(r); (self.judge(&p), p) }).collect();
        let s: Vec<f32> = v.iter().map(|x| -x.0).collect();
        let k = r.softmax(&s, 0.22);
        v.swap_remove(k).1
    }

    fn paced(&self, r: &mut Rng, src: Prog, hook: bool, avoid: Option<usize>) -> Prog4 {
        match src {
            Prog::Blues => return self.blues(r),
            Prog::JazzCycle => { let mut p = self.jazz(r); self.substitute(r, &mut p); return p }
            _ => {}
        }
        let mut pw = self.c.g.pace;
        if self.c.bpm > 140.0 { pw[0] *= 0.35; pw[2] *= 1.5 }
        if self.c.bpm < 80.0 { pw[0] *= 1.6; pw[3] *= 0.5 }
        if self.c.f.form == FormKind::Drift { pw[0] = 0.0; pw[2] *= 2.0; pw[3] += 0.3 }
        if hook { pw[3] *= 0.3 }
        let pace: f64 = [0.5, 1.0, 2.0, 4.0][r.weighted_idx(&pw)];
        let chart = match self.c.g.name { "Jazz" | "Blues" | "Classical" => 0.0, "Cinematic" | "Ambient" | "Latin" => 0.35, "Techno" | "House" | "Trance" => 0.3, "Metal" | "Drum & Bass" => 0.4, _ => 0.55 };
        let mut p = match if matches!(src, Prog::Pedal | Prog::Vamp) || !r.chance(chart) { None } else { self.charted(r) } {
            Some(p) => p,
            None => match src {
            Prog::Functional => { let n = if pace <= 1.0 && r.chance(0.55) { 8 } else { 4 }; self.functional(r, n) }
            Prog::Vamp => self.vamp(r),
            Prog::Pedal => self.pedal(r, if pace >= 4.0 { 2 } else { 4 }),
            Prog::Schema => self.schema(r),
            Prog::Riemann => { let n = *r.pick(&[4, 4, 6, 8]); self.riemann(r, n) }
            Prog::OctaveRule => self.octave_rule(r),
            _ => { let n = *r.pick(&[4, 4, 4, 4, 3, 8, 6, 5]); self.root_loop(r, n, avoid) }
        } };
        let n = p.slots.len();
        // Chords that already last two bars are not stretched further.
        let pace = if p.slots.iter().any(|s| s.bars > 1.5) { pace.min(1.0) } else { pace };
        for s in &mut p.slots { s.bars *= pace }
        // Lengthen odd-sized loops to a whole 4/8-bar phrase by holding their final chords.
        let mut total = p.bars();
        let want = [2.0, 4.0, 8.0, 16.0].into_iter().find(|w| *w >= total - 0.01).unwrap_or(16.0);
        let mut i = n - 1;
        while total < want - 0.01 { let a = pace.min(want - total); p.slots[i].bars += a; total += a; i = if i == 0 { n - 1 } else { i - 1 } }
        // Uneven harmonic rhythm.
        if n >= 4 && pace >= 1.0 && !self.c.g.strict_voices && r.chance(0.15 + 0.45 * self.c.dna.syncopation) {
            let k = r.below(n - 1);
            let d = pace * 0.5 * if r.chance(0.5) { 1.0 } else { -1.0 };
            p.slots[k].bars += d; p.slots[k + 1].bars -= d;
            p.slots.retain(|s| s.bars > 0.01);
            p.how += ", uneven harmonic rhythm";
        }
        self.substitute(r, &mut p);
        p
    }

    /// Chords for another section, grown from the song's own progression: same speed, mostly the same chords.
    fn relative(&self, r: &mut Rng, base: &Prog4, whose: &str, same: f32) -> Prog4 {
        let mut p = base.clone();
        let n = p.slots.len();
        // Chains, pedals and walking basses only make sense whole.
        let whole = ["neo", "rule", "pedal"].iter().any(|x| base.how.contains(x));
        let ways: &[(u8, f32)] = &[(0, same), (1, 0.3), (2, if whole { 0.0 } else { 0.42 }), (3, if whole { 0.0 } else { 0.25 })];
        let way = if n < 3 { 0 } else { r.weighted(ways) };
        match way {
            1 => {
                // Start from the middle of the loop, or wherever it first leaves home.
                let half = p.bars() / 2.0; let mut t = 0.0;
                let mut k = p.slots.iter().position(|s| { let hit = t >= half - 0.01; t += s.bars; hit }).unwrap_or(n / 2);
                if r.chance(0.35) { if let Some(i) = p.slots.iter().position(|s| s.chord.root != 0) { k = i.max(1) } }
                p.slots.rotate_left(k.min(n - 1)); p.how = format!("the {whose} chords, entered from the middle");
            }
            2 => {
                // Same opening, new way out.
                let from = (n * 2).div_ceil(3).max(n.saturating_sub(3)).min(n - 1);
                for i in from..n {
                    let prev = p.slots[i - 1].chord.root; let was = p.slots[i].chord.root;
                    let last = i == n - 1;
                    let mut w = [1.2f32, 1.3, 0.5, 2.2, if last { 2.6 } else { 1.2 }, 1.8, 0.4];
                    let sc = self.c.mode.scale();
                    for (d, x) in w.iter_mut().enumerate() { if sc[d] == prev || sc[d] == was { *x = 0.0 } if !self.usable(r, d) { *x = 0.0 } }
                    if w.iter().sum::<f32>() <= 0.0 { continue }
                    let d = r.weighted_idx(&w);
                    p.slots[i].chord = if d == 4 && self.c.mode.colour_degree().is_none() { self.dominant(r) } else { self.dress(r, d) };
                }
                p.how = format!("opens like the {whose}, ends its own way");
            }
            3 => {
                // One chord traded for its relative.
                let sc = self.c.mode.scale();
                let k = 1 + r.below(n - 1);
                let to = match sc.iter().position(|x| *x == p.slots[k].chord.root) { Some(0) => Some(5), Some(3) => Some(1), Some(5) => Some(3), Some(1) => Some(3), Some(4) => Some(2), Some(2) => Some(0), _ => None };
                if let Some(d) = to { if diatonic(self.c.mode, d, 0).qual != Dim { p.slots[k].chord = self.dress(r, d) } }
                p.how = format!("the {whose} chords with one traded for its relative");
            }
            _ => p.how = format!("same chords as the {whose}"),
        }
        p
    }

    /// A lead-in: the song's own chords, turned so that they climb to the dominant.
    fn climb(&self, r: &mut Rng, base: &Prog4) -> Prog4 {
        let n = base.slots.len();
        let k = base.slots.iter().position(|s| s.chord.root != 0).unwrap_or(0);
        let mut slots: Vec<Slot> = vec![]; let mut t = 0.0; let mut i = 0;
        while t < 3.99 { let mut s = base.slots[(k + i) % n].clone(); s.bars = s.bars.min(4.0 - t); t += s.bars; slots.push(s); i += 1 }
        let top = if self.c.mode.colour_degree().is_some() && self.c.mode != Mode::Lydian { self.dress(r, 6) } else { self.dominant(r) };
        let l = slots.len() - 1;
        if slots[l].bars > 1.01 { slots[l].bars -= 1.0; slots.push(Slot { bars: 1.0, chord: top }) } else { slots[l].chord = top }
        Prog4 { slots, how: "the same chords, turned to climb to the dominant".into() }
    }

    fn substitute(&self, r: &mut Rng, p: &mut Prog4) {
        let c = self.c;
        let g = c.g;
        let minor = c.mode.is_minor();
        let pr = self.spice;
        let mut notes = vec![];
        let pedal = p.how.contains("pedal");
        // Chains and walking basses are defined by every chord; swapping one would break them.
        if p.how.starts_with("neo") || p.how.starts_with("rule") { return }
        // Raised leading tone: minor-key dominants borrow the harmonic minor.
        if minor && matches!(c.mode, Mode::Aeolian | Mode::Dorian) {
            let want = match g.name { "Classical" | "Latin" | "Jazz" => 0.95, "House" | "Techno" | "Drum & Bass" | "Trap" => 0.15, _ => 0.5 };
            if r.chance(want) {
                for s in &mut p.slots { if s.chord.root == 7 && s.chord.qual.is_minor() { let b = s.chord.bass; s.chord = self.dominant(r); if pedal { s.chord.bass = b } } }
            }
        }
        let n = p.slots.len();
        if n >= 3 && !pedal && r.chance(pr) {
            // Secondary dominant leaning into a non-tonic chord.
            let opts: Vec<usize> = (1..n).filter(|i| { let ch = &p.slots[*i].chord; ch.root != 0 && !matches!(ch.qual, Dim | HalfDim | Dim7 | Aug) && !ch.qual.is_dominant() && p.slots[*i - 1].bars >= 1.0 && p.slots[*i - 1].chord.root != ch.root }).collect();
            if !opts.is_empty() {
                let i = *r.pick(&opts);
                let t = p.slots[i].chord.clone();
                let base = t.roman.split(|c: char| c.is_ascii_digit() || c == '(').next().unwrap_or("").replace("maj", "").replace("add", "").replace("sus", "");
                let v = Chord::new(t.root + 7, if self.ext > 0.7 && t.qual.is_minor() { Dom7b9 } else { Dom7 }, Dominant, format!("V7/{base}"));
                let half = p.slots[i - 1].bars / 2.0;
                p.slots[i - 1].bars -= half;
                p.slots.insert(i, Slot { bars: half, chord: v });
                notes.push(format!("secondary dominant of {base}"));
            }
        }
        if !minor && r.chance(pr * 0.8) {
            if let Some(i) = p.slots.iter().position(|s| s.chord.root == 5) {
                p.slots[i].chord = Chord { bass: if pedal { 0 } else { 5 }, ..Chord::new(5, if self.ext > 0.5 { Min6 } else { Min }, Predominant, if self.ext > 0.5 { "iv6" } else { "iv" }) };
                notes.push("borrowed minor iv".into());
            } else if let Some(i) = p.slots.iter().position(|s| s.chord.root == 9 || s.chord.root == 4) {
                let (rt, nm) = *r.pick(&[(8, "bVI"), (10, "bVII"), (3, "bIII")]);
                p.slots[i].chord = Chord::new(rt, if self.ext > 0.6 { Maj7 } else { Maj }, Predominant, nm);
                notes.push(format!("modal interchange {nm}"));
            }
        }
        if matches!(g.name, "Cinematic" | "Metal" | "Ambient" | "Classical" | "Chiptune") && r.chance(pr * 0.7) && p.slots.len() >= 4 {
            let i = 1 + r.below(p.slots.len() - 2);
            let (rt, q, nm) = if minor { *r.pick(&[(1, Maj, "bII (Neapolitan)"), (8, Min, "bvi (chromatic mediant)"), (4, Min, "#iii (chromatic mediant)"), (9, Maj, "VI (chromatic mediant)")]) }
                else { *r.pick(&[(8, Maj, "bVI (chromatic mediant)"), (4, Maj, "III (chromatic mediant)"), (3, Maj, "bIII (chromatic mediant)")]) };
            p.slots[i].chord = Chord::new(rt, q, Predominant, nm);
            notes.push("chromatic mediant colour".into());
        }
        if self.ext > 0.7 && r.chance(pr * 0.5) {
            if let Some(i) = (0..p.slots.len()).find(|i| p.slots[*i].chord.root == 7 && p.slots[*i].chord.qual.is_dominant() && p.slots[(*i + 1) % p.slots.len()].chord.root == 0) {
                p.slots[i].chord = Chord::new(1, if r.chance(0.5) { Dom9 } else { Dom7 }, Dominant, "subV7");
                notes.push("tritone substitution".into());
            }
        }
        // Inversions that turn root leaps into stepwise bass lines.
        if !pedal && !g.power_chords && r.chance(if g.strict_voices { 0.75 } else { 0.12 + 0.3 * pr }) {
            let mut used = false;
            for i in 1..p.slots.len().saturating_sub(1) {
                let (a, b) = (p.slots[i - 1].chord.bass, p.slots[i + 1].chord.root);
                let ch = &p.slots[i].chord;
                let step = |x: i32, y: i32| { let d = ((x - y + 18).rem_euclid(12) - 6).abs(); d == 1 || d == 2 };
                for k in [1usize, 2] {
                    let bs = (ch.root + ch.qual.intervals()[k]).rem_euclid(12);
                    if step(a, bs) && step(bs, b) && !matches!(ch.qual, Sus2 | Sus4) {
                        p.slots[i].chord.bass = bs; p.slots[i].chord.roman += if k == 1 { "⁶" } else { "⁶₄" }; used = true; break;
                    }
                }
            }
            if used { notes.push("inversions for a stepwise bass".into()) }
        }
        if !notes.is_empty() { p.how += &format!("; {}", notes.join(", ")) }
    }
}

/// Start of a fractional bar position in beats, snapped to the metre's own subdivision.
fn bar_pos(m: Meter, x: f64) -> f64 {
    let b = x.floor();
    let f = x - b;
    let half = match m { Meter::M44 => 2.0, Meter::M34 => 2.0, Meter::M68 => 1.5, Meter::M54 => 3.0, Meter::M78 => 2.0 };
    b * m.beats() + if f < 0.01 { 0.0 } else if (f - 0.5).abs() < 0.01 { half } else { (f * m.beats() * 2.0).round() / 2.0 }
}

/// Write the harmony of the whole song, check it against the rules, and write it again if it misses any.
pub fn build(r: &mut Rng, c: &Ctx, sections: &mut [Section], ending: Ending, out: &mut Vec<Formula>) -> Vec<ChordEv> {
    let plain = sections.to_vec();
    let mut best: Option<(usize, Vec<Section>, Vec<ChordEv>, Vec<Formula>)> = None;
    for _ in 0..8 {
        let mut s = plain.clone(); let mut f = vec![];
        let ev = draft(r, c, &mut s, ending, &mut f);
        let miss = super::appeal::chord_misses(&ev, s.len(), c.key);
        if best.as_ref().map_or(true, |b| miss < b.0) { best = Some((miss, s, ev, f)) }
        if miss == 0 { break }
    }
    let (_, s, ev, f) = best.unwrap();
    sections.clone_from_slice(&s); out.extend(f); ev
}

fn draft(r: &mut Rng, c: &Ctx, sections: &mut [Section], ending: Ending, out: &mut Vec<Formula>) -> Vec<ChordEv> {
    let g = c.g;
    let h = H { c, ext: (g.ext + r.range(-0.22, 0.22)).clamp(0.0, 1.0), spice: g.chroma * (0.35 + 1.1 * c.dna.adventure) * if c.f.name == "Children" { 0.2 } else { 1.0 } };
    let mut mats: BTreeMap<usize, Prog4> = BTreeMap::new();
    let src = |r: &mut Rng| { let w: Vec<_> = g.prog.to_vec(); r.weighted(&w) };
    let one_loop = matches!(g.name, "House" | "Techno" | "Trap" | "Hip-Hop" | "Funk / Disco" | "Reggae") && r.chance(0.5) || r.chance(0.15);
    let main = src(r);
    let need: Vec<usize> = { let mut v: Vec<usize> = sections.iter().map(|s| s.material).collect(); v.sort(); v.dedup(); v };
    for m in &need {
        if matches!(m, 6 | 7) { continue }
        let whose = |m: usize| match m { 0 => "verse", 1 => "hook", 4 => "theme", _ => "main" };
        // The first progression is the song's core; every other section grows out of it.
        let p = match mats.iter().next().map(|(k, p)| (*k, p.clone())) {
            None => h.best(r, 14, |r| { let m2 = if matches!(main, Prog::JazzCycle | Prog::Blues) { main } else { src(r) }; h.paced(r, m2, *m == 1, None) }),
            Some((_, core)) if one_loop && !matches!(*m, 2 | 3 | 5) => core,
            Some((_, core)) if *m == 2 => if g.name == "Blues" { core } else { h.climb(r, &core) },
            // The middle eight of a jazz or blues tune visits other keys by tradition.
            Some((_, core)) if matches!(main, Prog::JazzCycle | Prog::Blues) => if *m == 3 { h.paced(r, if main == Prog::Blues { Prog::Functional } else { main }, false, None) } else { core },
            Some((k, core)) if matches!(*m, 3 | 5) => {
                if r.chance(0.2) {
                    // Now and then a middle section brings chords of its own, at the speed the song has set.
                    let mut p = h.paced(r, main, false, None);
                    let per = |p: &Prog4| p.bars() / p.slots.len() as f64;
                    while per(&p) > per(&core) * 1.45 && p.slots.iter().all(|s| s.bars >= 1.0) { for s in &mut p.slots { s.bars /= 2.0 } }
                    while per(&p) < per(&core) / 1.45 { for s in &mut p.slots { s.bars *= 2.0 } }
                    p
                } else { h.best(r, 5, |r| h.relative(r, &core, whose(k), 0.05)) }
            }
            // A finale crowns the hook, so it stands on the hook's chords.
            Some((k, core)) if *m == 8 => match mats.get(&1) { Some(x) => { let x = x.clone(); h.relative(r, &x, "hook", 0.8) } None => h.relative(r, &core, whose(k), 0.8) },
            Some((k, core)) => h.best(r, 5, |r| h.relative(r, &core, whose(k), 0.4)),
        };
        mats.insert(*m, p);
    }
    let base_id = *[0usize, 4, 1].iter().find(|k| mats.contains_key(k)).unwrap_or(mats.keys().next().unwrap_or(&0));
    if mats.is_empty() { mats.insert(0, h.best(r, 14, |r| h.paced(r, main, false, None))); }
    let base = mats.get(&base_id).cloned().unwrap_or_else(|| mats.values().next().unwrap().clone());
    let hook = mats.get(&1).or(mats.get(&5)).cloned().unwrap_or_else(|| base.clone());
    mats.entry(6).or_insert_with(|| if r.chance(0.4) { hook.clone() } else { base.clone() });
    if need.contains(&7) {
        let mut p = if r.chance(0.5) { hook } else { base };
        if r.chance(0.35) && !p.how.contains("pedal") && g.name != "Blues" { for s in &mut p.slots { s.chord.bass = 0 } p.how = "main loop held over a tonic pedal".into() }
        mats.insert(7, p);
    }

    // Modulation plan.
    let n = sections.len();
    let mut shift_note = String::new();
    let hooks: Vec<usize> = (0..n).filter(|i| sections[*i].kind.is_hook()).collect();
    if c.f.form == FormKind::Song && hooks.len() >= 2 && c.f.name != "Children" && r.chance(0.04 + 0.16 * c.dna.drama) {
        let at = *hooks.last().unwrap();
        let k = *r.pick(&[1, 2, 2, 3]);
        for s in &mut sections[at..] { s.key_shift = k }
        shift_note = format!(" Last hook lifts {k} semitone{}.", if k > 1 { "s" } else { "" });
    } else if (g.strict_voices || c.f.form == FormKind::Film) && r.chance(0.35) {
        let k = if g.name == "Classical" { if c.mode.is_minor() { 3 } else { *r.pick(&[7, 7, 5]) } } else { *r.pick(&[3, -3, 5, 5, 7]) };
        let mut any = false;
        for i in 0..n { if matches!(sections[i].kind, Kind::Bridge | Kind::Development) || matches!(sections[i].kind, Kind::Climax) && c.f.form == FormKind::Film && i + 1 < n { sections[i].key_shift = k; any = true } }
        if any { shift_note = format!(" Contrasting sections move {}.", match k.rem_euclid(12) { 7 => "to the dominant key", 5 => "to the subdominant key", 3 => "up a minor third", 4 => "up a major third", 9 => "down a minor third", 8 => "down a major third", _ => "up a whole step" }) }
    }

    let mut ev: Vec<ChordEv> = vec![];
    for i in 0..n {
        let s = sections[i].clone();
        let p = &mats[&s.material];
        let start = s.start_bar as f64;
        let key = (c.key + s.key_shift).rem_euclid(12);
        let mut slots: Vec<Slot> = vec![];
        let mut t = 0.0;
        'fill: loop {
            for sl in &p.slots {
                let d = sl.bars.min(s.bars as f64 - t);
                if d <= 0.01 { break 'fill }
                slots.push(Slot { bars: d, chord: sl.chord.clone() });
                t += d;
            }
        }
        // Relative substitution on later passes keeps repeats fresh.
        if s.pass > 0 && slots.len() >= 4 && g.name != "Blues" && r.chance(0.2 + 0.3 * (1.0 - c.dna.repetition)) {
            let k = slots.len() - 2 - r.below((slots.len() - 2).min(4));
            let sc = c.mode.scale();
            let alt = match sc.iter().position(|x| *x == slots[k].chord.root) { Some(0) => Some(5), Some(3) => Some(1), Some(5) => Some(3), Some(1) => Some(3), _ => None };
            if let Some(a) = alt { if diatonic(c.mode, a, 0).qual != Dim { slots[k].chord = h.dress(r, a) } }
        }
        // Cadential hinge into the next section.
        let next_key = if i + 1 < n { (c.key + sections[i + 1].key_shift).rem_euclid(12) } else { key };
        let next_first = if i + 1 < n { Some(mats[&sections[i + 1].material].slots[0].chord.root) } else if ending == Ending::Fade { None } else { Some(0) };
        let modal = matches!(g.name, "Techno" | "House" | "Ambient" | "Trap" | "Drum & Bass" | "Reggae" | "Funk / Disco");
        let l = slots.len() - 1;
        let changes_key = next_key != key;
        let want = changes_key || i + 1 == n || next_first == Some(0) && slots[l].chord.root == 0 && s.bars >= 4;
        if next_first.is_some() && want && (changes_key || !modal || i + 1 == n && ending != Ending::Loop) && g.name != "Blues" || changes_key {
            let mut dom = if g.name == "Rock" && r.chance(0.4) && !changes_key { Chord::new(10, Maj, Dominant, "bVII") } else if !changes_key && i + 1 == n && r.chance(0.25) { h.dress(r, 3) } else { h.dominant(r) };
            if changes_key { dom = Chord::new(7 + next_key - key, Dom7, Dominant, "V7 of the new key") }
            // Deceptive cadence: the last hook sidesteps its tonic so that the ending has work left to do.
            if !changes_key && i + 1 < n && s.kind.is_hook() && matches!(sections[i + 1].kind, Kind::Tag | Kind::Outro) && r.chance(0.35) {
                dom = if c.mode.is_minor() { Chord::new(8, Maj, Tonic, "bVI (deceptive)") } else { Chord::new(9, Min, Tonic, "vi (deceptive)") };
                if !shift_note.contains("Deceptive") { shift_note += " Deceptive cadence before the ending." }
            }
            if slots[l].bars > 1.0 || slots[l].bars >= 1.0 && s.bars <= 4 && slots.len() < 3 { let d = if slots[l].bars > 1.0 { 1.0 } else { 0.5 }; slots[l].bars -= d; slots.push(Slot { bars: d, chord: dom }) } else { slots[l].chord = dom }
        }
        let mut t = start;
        for sl in slots {
            let a = bar_pos(c.meter, t);
            t += sl.bars;
            let b = bar_pos(c.meter, t);
            if b > a { ev.push(ChordEv { start: a, dur: b - a, chord: sl.chord, key, voicing: vec![], section: i }) }
        }
    }
    let nm = |m: usize| match m { 0 => "Verse", 1 => "Hook", 2 => "Lift", 3 => "Bridge", 4 => "Theme", 5 => "Development", 8 => "Finale", _ => "" };
    let lines: Vec<String> = mats.iter().filter(|(k, _)| (**k < 6 || **k == 8) && need.contains(k)).map(|(k, p)| format!("{}: {} — {}", nm(*k), p.text(), p.how)).collect();
    out.push(Formula { module: M_HARMONY, headline: format!("{} {}{}", NOTE_NAMES[c.key as usize], c.mode.name(), if one_loop { ", main sections share one progression" } else { "" }), detail: format!("{}.{shift_note}", lines.join("\n")) });
    ev
}
