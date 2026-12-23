//! Fit lyrics to the song: stanzas to sections, lines to phrases, syllables to notes.

use super::g2p::{syllables, Syl};
use crate::compose::{Kind, Note, Phrase, Song};
use crate::theory::{chord_scale, idx_to_pitch};

#[derive(Clone, Debug)]
pub struct Sung { pub start: f64, pub dur: f64, pub pitch: i32, pub vel: f32, /// None continues the previous syllable on a new pitch.
    pub syl: Option<Syl>, pub line: usize }

#[derive(Clone, Debug, Default)]
pub struct Score { pub lines: Vec<Vec<Sung>>, pub ranges: Vec<(f64, f64)>, pub notes: Vec<String> }

#[derive(Clone, Copy, Debug, PartialEq)]
enum Part { Verse, Pre, Chorus, Bridge, Any }
struct Stanza { part: Part, lines: Vec<String> }

fn tag(s: &str) -> Option<Part> {
    let t = s.trim();
    let inner = if let Some(x) = t.strip_prefix('[').and_then(|x| x.strip_suffix(']')) { x } else if let Some(x) = t.strip_prefix('(').and_then(|x| x.strip_suffix(')')) { x } else if let Some(x) = t.strip_suffix(':') { x } else { t };
    let bracketed = inner.len() < t.len();
    let l = inner.trim().to_lowercase();
    let word = l.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ' || c == '#');
    let p = match word { "verse" | "v" => Part::Verse, "chorus" | "hook" | "refrain" | "drop" => Part::Chorus, "pre-chorus" | "prechorus" | "pre chorus" | "pre" | "build" => Part::Pre, "bridge" | "middle eight" | "breakdown" | "outro" | "intro" => Part::Bridge, _ => return if bracketed && t.starts_with('[') { Some(Part::Any) } else { None } };
    if bracketed || word.len() > 3 { Some(p) } else { None }
}

fn parse(text: &str) -> Vec<Stanza> {
    let mut out: Vec<Stanza> = vec![];
    let mut cur: Option<Stanza> = None;
    let mut tagged = false;
    for l in text.lines().chain([""]) {
        let l = l.trim();
        if let Some(p) = tag(l) { if let Some(s) = cur.take() { if !s.lines.is_empty() { out.push(s) } } cur = Some(Stanza { part: p, lines: vec![] }); tagged = true; continue }
        if l.is_empty() { if cur.as_ref().map_or(false, |s| !s.lines.is_empty()) { out.push(cur.take().unwrap()) } continue }
        cur.get_or_insert(Stanza { part: Part::Any, lines: vec![] }).lines.push(l.to_string());
    }
    if !tagged {
        // A repeated stanza is the chorus; otherwise verses and choruses alternate.
        let n = out.len();
        let rep: Vec<bool> = (0..n).map(|i| (0..n).any(|j| j != i && out[j].lines == out[i].lines)).collect();
        let any = rep.iter().any(|x| *x);
        for i in 0..n { out[i].part = if any { if rep[i] { Part::Chorus } else { Part::Verse } } else if n > 1 && i % 2 == 1 { Part::Chorus } else { Part::Verse } }
        if n >= 5 && !any { out[4].part = Part::Bridge }
    } else { for s in &mut out { if s.part == Part::Any { s.part = Part::Verse } } }
    // A chorus repeated in the text only needs to be stored once.
    let mut uniq: Vec<Stanza> = vec![];
    for s in out { if s.part != Part::Chorus || !uniq.iter().any(|u| u.part == Part::Chorus && u.lines == s.lines) { uniq.push(s) } }
    uniq
}

fn part_of(k: Kind) -> Part {
    match k { Kind::Verse | Kind::Theme | Kind::Development => Part::Verse, Kind::PreChorus => Part::Pre, Kind::Chorus | Kind::Drop | Kind::Climax | Kind::PostChorus => Part::Chorus, Kind::Bridge | Kind::Breakdown | Kind::Resolution => Part::Bridge, _ => Part::Any }
}

fn line_syls(l: &str) -> Vec<Syl> { l.split(|c: char| c.is_whitespace() || c == '-' || c == '—' || c == '/').flat_map(syllables).collect() }

/// Fit exactly these syllables onto a phrase of the melody.
fn fit(song: &Song, p: &Phrase, len: f64, syls: &[Syl], line: usize) -> Vec<Sung> {
    let mut ns: Vec<Note> = p.notes.iter().filter(|n| n.start < p.start + len).cloned().collect();
    if ns.is_empty() || syls.is_empty() { return vec![] }
    let w = song.meter.weights();
    let wt = |b: f64| w[((b * 4.0).round() as usize) % w.len()];
    let end = p.start + len;
    let min = (0.12 / song.beat_len(p.start)).max(0.24);
    // Too few notes: use the breathing space, then divide the longest notes on the grid.
    let limit = 6.0 * syls.len() as f64;
    let mut guard = 0.0;
    while ns.len() < syls.len() && guard < limit {
        guard += 1.0;
        let last = *ns.last().unwrap();
        let free = end - 0.5 - (last.start + last.dur);
        let need = syls.len() - ns.len();
        let (k, d) = ns.iter().enumerate().map(|(i, n)| (i, n.dur)).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        if free >= 0.5 && (need > 2 || d < 1.0) {
            let step = if need > 4 { 0.5 } else { 1.0f64.min(free) };
            ns.push(Note::new(last.start + last.dur, step, next_tone(song, last.start + last.dur, last.pitch, 0), last.vel));
            continue;
        }
        let q = if d >= 1.0 { ((d / 2.0) * 2.0).round() / 2.0 } else if d >= 0.5 { ((d / 2.0) * 4.0).round() / 4.0 } else { d / 2.0 };
        let q = q.clamp(d * 0.25, d * 0.75);
        if d * 0.5 < min * 0.6 { break }
        let n = ns[k];
        ns[k].dur = q;
        let dir = ns.get(k + 1).map_or(0, |m| (m.pitch - n.pitch).signum());
        let pitch = if (k + guard as usize) % 2 == 0 { n.pitch } else { next_tone(song, n.start + q, n.pitch, dir) };
        ns.insert(k + 1, Note { start: n.start + q, dur: d - q, pitch, vel: n.vel * 0.95, slide: 0 });
    }
    // Still too dense: squeeze evenly.
    if ns.len() < syls.len() {
        let a = ns[0].start; let d = (end - 0.25 - a) / syls.len() as f64;
        let src = ns.clone();
        ns = (0..syls.len()).map(|i| { let t = a + i as f64 * d; let m = src.iter().rev().find(|n| n.start <= t + 1e-6).unwrap_or(&src[0]); Note { start: t, dur: d, ..*m } }).collect();
    }
    let (n, m) = (syls.len(), ns.len());
    // Choose which notes start a syllable: stressed syllables want strong, long notes.
    let sal: Vec<f32> = ns.iter().map(|x| wt(x.start) + 0.35 * (x.dur as f32).min(2.0)).collect();
    let mut dp = vec![vec![f32::MIN; m + 1]; n + 1];
    let mut take = vec![vec![false; m + 1]; n + 1];
    for j in 0..=m { dp[0][j] = -0.45 * j as f32 }
    for i in 1..=n { for j in i..=m {
        let st = if syls[i - 1].stress > 0 { 1.0 } else { 0.25 };
        let a = dp[i - 1][j - 1] + st * sal[j - 1] - (1.0 - st) * 0.25 * sal[j - 1];
        let b = if j > i { dp[i][j - 1] - 0.3 * sal[j - 1] } else { f32::MIN };
        if a >= b { dp[i][j] = a; take[i][j] = true } else { dp[i][j] = b }
    } }
    let mut on = vec![false; m];
    let (mut i, mut j) = (n, m);
    while i > 0 && j > 0 { if take[i][j] { on[j - 1] = true; i -= 1 } j -= 1 }
    let mut out: Vec<Sung> = vec![];
    let mut k = 0;
    let slack = m as f32 / n as f32;
    for (j, x) in ns.iter().enumerate() {
        if on[j] { out.push(Sung { start: x.start, dur: x.dur, pitch: x.pitch, vel: x.vel, syl: Some(syls[k].clone()), line }); k += 1 } else if let Some(l) = out.last_mut() {
            // Unused notes become a short melisma on an open syllable, or are absorbed.
            let joined = x.start - (l.start + l.dur) < 0.3;
            if joined && slack < 1.7 && x.dur >= 0.4 && l.pitch != x.pitch && l.syl.is_some() { out.push(Sung { start: x.start, dur: x.dur, pitch: x.pitch, vel: x.vel, syl: None, line }) }
            else if joined { l.dur = x.start + x.dur - l.start }
        }
    }
    for i in 0..out.len() { let lim = out.get(i + 1).map_or(end - 0.1, |x| x.start); if out[i].start + out[i].dur > lim { out[i].dur = (lim - out[i].start).max(0.05) } }
    out
}

fn next_tone(song: &Song, b: f64, p: i32, dir: i32) -> i32 {
    if dir == 0 { return p }
    let c = song.chord_at(b);
    let sc = chord_scale(song.mode, &c.chord);
    (0..40).map(|k| c.key + 24 + idx_to_pitch(&sc, k)).filter(|x| (x - p) * dir > 0).min_by_key(|x| (x - p).abs()).unwrap_or(p)
}

pub fn align(song: &Song, lyrics: &str) -> Score {
    let st = parse(lyrics);
    let mut sc = Score::default();
    if st.is_empty() { return sc }
    let of = |p: Part| st.iter().enumerate().filter(|(_, s)| s.part == p).map(|(i, _)| i).collect::<Vec<_>>();
    let (verses, pres, choruses, bridges) = (of(Part::Verse), of(Part::Pre), of(Part::Chorus), of(Part::Bridge));
    let has = |p: Part| song.sections.iter().any(|s| part_of(s.kind) == p);
    let mut line_no = 0;
    let (mut vi, mut ci, mut pi, mut bi) = (0, 0, 0, 0);
    let mut unsung = vec![false; st.len()]; for u in &mut unsung { *u = true }
    let nverse = song.sections.iter().filter(|s| part_of(s.kind) == Part::Verse).count();
    for (si, s) in song.sections.iter().enumerate() {
        let ph: Vec<&Phrase> = song.phrases.iter().filter(|p| p.section == si && !p.notes.is_empty()).collect();
        if ph.is_empty() || !s.kind.singable() { continue }
        let mut part = part_of(s.kind);
        // Forms without a chorus (or verse) sing what there is, in order.
        if part == Part::Verse && verses.is_empty() || part == Part::Verse && !has(Part::Chorus) && vi >= verses.len() && ci < choruses.len() { part = Part::Chorus }
        if part == Part::Chorus && choruses.is_empty() { part = Part::Verse }
        let mut pick: Vec<usize> = vec![];
        match part {
            Part::Verse if !verses.is_empty() => { pick.push(verses[vi % verses.len()]); vi += 1; if ph.len() >= 2 * st[pick[0]].lines.len() && verses.len() > nverse { pick.push(verses[vi % verses.len()]); vi += 1 } }
            Part::Chorus if !choruses.is_empty() => { pick.push(choruses[ci % choruses.len()]); ci += 1 }
            Part::Pre if !pres.is_empty() => { pick.push(pres[pi % pres.len()]); pi += 1 }
            Part::Bridge if !bridges.is_empty() => { pick.push(bridges[bi.min(bridges.len() - 1)]); bi += 1 }
            _ => continue,
        }
        for p in &pick { unsung[*p] = false }
        let mut lines: Vec<Vec<Syl>> = pick.iter().flat_map(|p| st[*p].lines.iter()).map(|l| line_syls(l)).filter(|l| !l.is_empty()).collect();
        if lines.is_empty() { continue }
        let np = ph.len();
        let rate = |n: usize, beats: f64| n as f64 / (beats * song.beat_len(ph[0].start));
        // Pair up short lines when there are more lines than phrases.
        while lines.len() > np {
            let k = (0..lines.len() - 1).min_by_key(|i| lines[*i].len() + lines[i + 1].len()).unwrap();
            if rate(lines[k].len() + lines[k + 1].len(), ph[0].len) > 7.5 { lines.pop(); let m = format!("{}: some lines did not fit and were left out", s.label); if !sc.notes.contains(&m) { sc.notes.push(m) } continue }
            let b = lines.remove(k + 1); lines[k].extend(b);
        }
        let nl = lines.len();
        // Spread lines over phrases: repeat in choruses, leave answering space in verses.
        let slots: Vec<Option<usize>> = if np >= 2 * nl { if part == Part::Chorus || np >= 4 * nl { (0..np).map(|i| if i < np / nl * nl { Some(i % nl) } else { None }).collect() } else { (0..np).map(|i| if i % (np / nl) == 0 && i / (np / nl) < nl { Some(i / (np / nl)) } else { None }).collect() } } else { (0..np).map(|i| if i < nl { Some(i) } else { None }).collect() };
        for (i, sl) in slots.iter().enumerate() {
            let Some(l) = sl else { continue };
            // A crowded line may run on into a following empty phrase.
            let run = slots.get(i + 1).map_or(false, |x| x.is_none()) && rate(lines[*l].len(), ph[i].len) > 4.2;
            let mut p = ph[i].clone();
            if run { p.notes.extend(ph[i + 1].notes.iter().cloned()); p.len += ph[i + 1].len }
            let len = p.len;
            let v = fit(song, &p, len, &lines[*l], line_no);
            if v.is_empty() { continue }
            sc.ranges.push((p.start, p.start + len));
            sc.lines.push(v);
            line_no += 1;
        }
    }
    let left = unsung.iter().filter(|x| **x).count();
    if left > 0 { sc.notes.push(format!("{left} stanza{} found no matching section in this form. Re-roll the form or retag {}.", if left == 1 { "" } else { "s" }, if left == 1 { "it" } else { "them" })) }
    sc
}

/// What the melody has room for: heading, sections, phrases per section, and typical syllables per phrase.
pub fn guide(song: &Song) -> Vec<(&'static str, usize, usize, usize)> {
    [(Part::Verse, "[Verse]"), (Part::Pre, "[Pre-chorus]"), (Part::Chorus, "[Chorus]"), (Part::Bridge, "[Bridge]")].into_iter().filter_map(|(p, name)| {
        let per: Vec<Vec<usize>> = song.sections.iter().enumerate().filter(|(_, s)| s.kind.singable() && part_of(s.kind) == p)
            .map(|(i, _)| song.phrases.iter().filter(|x| x.section == i && !x.notes.is_empty()).map(|x| x.notes.len()).collect::<Vec<_>>()).filter(|v| !v.is_empty()).collect();
        let n = per.iter().flatten().count(); if n == 0 { return None }
        Some((name, per.len(), per.iter().map(|v| v.len()).max().unwrap(), (per.iter().flatten().sum::<usize>() as f32 / n as f32).round() as usize))
    }).collect()
}
