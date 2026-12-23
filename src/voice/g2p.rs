//! Words to phones: the CMU Pronouncing Dictionary, with spelling rules for everything else.

use std::collections::HashMap;
use std::io::Read;
use std::sync::OnceLock;

static DICT: &[u8] = include_bytes!("../../assets/cmudict.gz");

fn dict() -> &'static HashMap<&'static str, &'static str> {
    static D: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    D.get_or_init(|| {
        let mut s = String::new();
        flate2::read::GzDecoder::new(DICT).read_to_string(&mut s).expect("embedded dictionary");
        let s: &'static str = Box::leak(s.into_boxed_str());
        s.lines().filter_map(|l| l.split_once(' ')).filter(|(w, _)| !w.ends_with(')')).map(|(w, p)| (w, p.split('#').next().unwrap().trim())).collect()
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Syl { pub text: String, pub onset: Vec<String>, pub nucleus: String, pub coda: Vec<String>, pub stress: u8, pub word_start: bool, pub word_end: bool }

pub fn is_vowel(p: &str) -> bool { matches!(p, "aa" | "ae" | "ah" | "ao" | "aw" | "ax" | "ay" | "eh" | "er" | "ey" | "ih" | "iy" | "ow" | "oy" | "uh" | "uw") }

const EXTRA: &[(&str, &str)] = &[("mmm", "M AH1 M"), ("hmm", "HH AH1 M"), ("ooo", "UW1"), ("oooh", "UW1"), ("whoa", "W OW1"), ("woah", "W OW1"), ("yeah", "Y AE1 AH0"), ("aah", "AA1"), ("ahh", "AA1"), ("ahhh", "AA1"), ("ohh", "OW1"), ("ohhh", "OW1"), ("nah", "N AA1"), ("doo", "D UW1"), ("dah", "D AA1"), ("hey", "HH EY1"),
    ("a", "AH0"), ("the", "DH AH0"), ("i", "AY1"), ("'cause", "K AH1 Z"), ("cuz", "K AH1 Z"), ("'til", "T IH1 L"), ("til", "T IH1 L"), ("em", "EH1 M"), ("'em", "AH0 M"), ("lovin", "L AH1 V IH0 N"), ("alright", "AO0 L R AY1 T")];

/// Phones with stress digits, e.g. ["l", "ah1", "v"].
pub fn phones(word: &str) -> Vec<String> {
    let w: String = word.to_lowercase().replace('’', "'").chars().filter(|c| c.is_alphanumeric() || *c == '\'').collect();
    let out = |s: &str| s.split(' ').filter(|x| !x.is_empty()).map(|x| x.to_lowercase()).collect::<Vec<_>>();
    if w.is_empty() { return vec![] }
    if let Some((_, p)) = EXTRA.iter().find(|e| e.0 == w) { return out(p) }
    if let Some(p) = dict().get(w.as_str()) { return out(p) }
    let t = w.trim_matches('\'');
    if let Some(p) = dict().get(t) { return out(p) }
    if t.chars().all(|c| c.is_ascii_digit()) && !t.is_empty() {
        const D: [&str; 10] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"];
        return t.chars().flat_map(|c| phones(D[c.to_digit(10).unwrap() as usize])).collect();
    }
    // Stretched spellings ("sooo") and dropped g ("runnin").
    let mut sq = String::new(); let mut run = 0; let mut last = ' ';
    for c in t.chars() { if c == last { run += 1 } else { run = 0 } if run < 1 { sq.push(c) } last = c }
    if sq != t { if let Some(p) = dict().get(sq.as_str()) { return out(p) } }
    if let Some(b) = t.strip_suffix("in") { if let Some(p) = dict().get(format!("{b}ing").as_str()) { let mut v = out(p); if let Some(l) = v.last_mut() { *l = "n".into() } return v } }
    // Known stem plus inflection.
    for (suf, voiced, plain) in [("'s", "z", "s"), ("s", "z", "s"), ("ed", "d", "t"), ("d", "d", "t")] {
        if let Some(b) = t.strip_suffix(suf) { if let Some(p) = dict().get(b) { let mut v = out(p); let l = v.last().cloned().unwrap_or_default(); let hiss = matches!(l.as_str(), "s" | "z" | "sh" | "ch" | "jh" | "zh");
            if suf.ends_with('s') && hiss { v.push("ih0".into()); v.push("z".into()) } else if suf.ends_with('d') && matches!(l.as_str(), "t" | "d") { v.push("ih0".into()); v.push("d".into()) } else { v.push(if matches!(l.as_str(), "p" | "t" | "k" | "f" | "th" | "s" | "sh" | "ch") { plain } else { voiced }.into()) } return v } }
    }
    for (suf, ph) in [("ing", "IH0 NG"), ("ly", "L IY0"), ("ness", "N AH0 S"), ("less", "L AH0 S"), ("er", "ER0"), ("y", "IY0")] {
        if let Some(b) = t.strip_suffix(suf) { if b.len() > 2 { for c in [b.to_string(), format!("{b}e")] { if let Some(p) = dict().get(c.as_str()) { let mut v = out(p); v.extend(out(ph)); return v } } } }
    }
    // Compound of two known words.
    for k in (3..t.len().saturating_sub(2)).rev() { if t.is_char_boundary(k) { if let (Some(a), Some(b)) = (dict().get(&t[..k]), dict().get(&t[k..])) { let mut v = out(a); v.extend(out(b)); return v } } }
    spell(t)
}

/// Longest-match letter-to-sound rules.
fn spell(w: &str) -> Vec<String> {
    const R: &[(&str, &str)] = &[("tion", "sh ax n"), ("sion", "zh ax n"), ("ough", "ow"), ("augh", "ao"), ("eigh", "ey"), ("igh", "ay"), ("tch", "ch"), ("dge", "jh"), ("sch", "s k"), ("air", "eh r"), ("ear", "ih r"), ("eer", "ih r"), ("our", "aw r"), ("oor", "ao r"), ("ure", "uh r"), ("ch", "ch"), ("sh", "sh"), ("th", "th"), ("ph", "f"), ("wh", "w"), ("ck", "k"), ("ng", "ng"), ("qu", "k w"), ("gh", "g"), ("kn", "n"), ("wr", "r"),
        ("ee", "iy"), ("ea", "iy"), ("oo", "uw"), ("ou", "aw"), ("ow", "ow"), ("oa", "ow"), ("oi", "oy"), ("oy", "oy"), ("ai", "ey"), ("ay", "ey"), ("au", "ao"), ("aw", "ao"), ("ew", "uw"), ("ie", "iy"), ("ei", "ey"), ("ey", "iy"), ("ue", "uw"), ("ar", "aa r"), ("er", "er"), ("ir", "er"), ("ur", "er"), ("or", "ao r"),
        ("bb", "b"), ("cc", "k"), ("dd", "d"), ("ff", "f"), ("gg", "g"), ("ll", "l"), ("mm", "m"), ("nn", "n"), ("pp", "p"), ("rr", "r"), ("ss", "s"), ("tt", "t"), ("zz", "z"),
        ("a", "ae"), ("b", "b"), ("c", "k"), ("d", "d"), ("e", "eh"), ("f", "f"), ("g", "g"), ("h", "hh"), ("i", "ih"), ("j", "jh"), ("k", "k"), ("l", "l"), ("m", "m"), ("n", "n"), ("o", "aa"), ("p", "p"), ("q", "k"), ("r", "r"), ("s", "s"), ("t", "t"), ("u", "ah"), ("v", "v"), ("w", "w"), ("x", "k s"), ("y", "iy"), ("z", "z")];
    let c: Vec<char> = w.chars().filter(|c| c.is_ascii_alphabetic()).collect();
    let mut v: Vec<String> = vec![]; let mut i = 0; let n = c.len();
    let vow = |x: char| "aeiouy".contains(x);
    while i < n {
        // silent final e lengthens the vowel before it: "vike" -> v ay k
        if c[i] == 'e' && i == n - 1 && v.iter().any(|p| is_vowel(p)) { i += 1; continue }
        if i + 2 == n - 1 && c[n - 1] == 'e' && !vow(c[i + 1]) && "aiou".contains(c[i]) && (i == 0 || !vow(c[i - 1])) { v.push(match c[i] { 'a' => "ey", 'i' => "ay", 'o' => "ow", _ => "uw" }.into()); i += 1; continue }
        if c[i] == 'y' && i == 0 { v.push("y".into()); i += 1; continue }
        if c[i] == 'c' && i + 1 < n && "eiy".contains(c[i + 1]) { v.push("s".into()); i += 1; continue }
        if c[i] == 'o' && i == n - 1 { v.push("ow".into()); i += 1; continue }
        if c[i] == 'a' && i == n - 1 { v.push("ax".into()); i += 1; continue }
        let rest: String = c[i..].iter().collect();
        let (g, p) = R.iter().find(|r| rest.starts_with(r.0)).unwrap();
        v.extend(p.split(' ').map(String::from)); i += g.len();
    }
    if !v.iter().any(|p| is_vowel(p)) { v.push("ax".into()) }
    let mut first = true;
    v.into_iter().map(|p| if is_vowel(&p) { let s = if first { 1 } else { 0 }; first = false; format!("{p}{s}") } else { p }).collect()
}

/// Split a word into sung syllables using the maximal-onset principle.
pub fn syllables(word: &str) -> Vec<Syl> {
    let ph = phones(word);
    let mut parsed: Vec<(String, u8, bool)> = vec![];
    for p in ph { let (b, d) = match p.chars().last() { Some(c) if c.is_ascii_digit() => (p[..p.len() - 1].to_string(), c as u8 - b'0'), _ => (p.clone(), 0) }; let v = is_vowel(&b); let b = if b == "ah" && d == 0 { "ax".into() } else { b }; parsed.push((b, d, v)) }
    let nuc: Vec<usize> = parsed.iter().enumerate().filter(|(_, p)| p.2).map(|(i, _)| i).collect();
    if nuc.is_empty() { return vec![] }
    let ok = |c: &[String]| -> bool {
        match c.len() { 0 => true, 1 => c[0] != "ng",
            2 => matches!((c[0].as_str(), c[1].as_str()), ("p" | "b" | "k" | "g" | "f", "l" | "r") | ("t" | "d" | "th" | "sh", "r") | ("s", "p" | "t" | "k" | "m" | "n" | "l" | "w") | ("t" | "d" | "k" | "g", "w") | ("m" | "k" | "f" | "b" | "p" | "hh" | "v", "y")),
            3 => c[0] == "s" && matches!(c[1].as_str(), "p" | "t" | "k") && matches!(c[2].as_str(), "l" | "r" | "w" | "y"), _ => false }
    };
    let mut out = vec![];
    let mut start = 0;
    for (k, n) in nuc.iter().enumerate() {
        let onset: Vec<String> = parsed[start..*n].iter().map(|p| p.0.clone()).collect();
        let end = if k + 1 < nuc.len() {
            let cs: Vec<String> = parsed[n + 1..nuc[k + 1]].iter().map(|p| p.0.clone()).collect();
            let mut take = 0; while take < cs.len() && !ok(&cs[take..]) { take += 1 } n + 1 + take
        } else { parsed.len() };
        let coda = parsed[n + 1..end].iter().map(|p| p.0.clone()).collect();
        out.push(Syl { text: String::new(), onset, nucleus: parsed[*n].0.clone(), coda, stress: parsed[*n].1, word_start: k == 0, word_end: k + 1 == nuc.len() });
        start = end;
    }
    // Display text: divide the letters roughly evenly at vowel groups.
    let ch: Vec<char> = word.chars().collect(); let m = out.len();
    if m == 1 { out[0].text = word.to_string() } else {
        let mut cuts = vec![0]; let mut i = 0; let v = |c: char| "aeiouyAEIOUY".contains(c);
        while i < ch.len() && cuts.len() < m { while i < ch.len() && !v(ch[i]) { i += 1 } while i < ch.len() && v(ch[i]) { i += 1 } let mut j = i; while j < ch.len() && !v(ch[j]) { j += 1 } if j >= ch.len() { break } cuts.push(if j - i > 1 { i + 1 } else { i }); }
        while cuts.len() < m { cuts.push(ch.len()) } cuts.push(ch.len());
        for k in 0..m { out[k].text = ch[cuts[k].min(ch.len())..cuts[k + 1].max(cuts[k]).min(ch.len())].iter().collect() }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn show(w: &str) -> String { syllables(w).iter().map(|s| format!("{}|{}|{}", s.onset.join(" "), s.nucleus, s.coda.join(" "))).collect::<Vec<_>>().join(" . ") }
    #[test]
    fn dictionary_words_split_on_maximal_onset() {
        assert_eq!(show("tonight"), "t|ax| . n|ay|t");
        assert_eq!(show("extra"), "|eh|k . s t r|ax|");
        assert_eq!(show("singing"), "s|ih|ng . |ih|ng");
    }
    #[test]
    fn unknown_words_still_get_a_pronunciation() {
        for w in ["zorbulate", "runnin'", "sooo", "moonfire", "xqz", "vike", "Beyoncé", "42", "love's"] { assert!(!syllables(w).is_empty(), "{w}") }
        assert_eq!(show("vike"), "v|ay|k");
    }
}
