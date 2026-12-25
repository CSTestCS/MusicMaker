//! Instruments must suit the genre, the role, the notes and each other.
use musicmaker::audio::instruments;
use musicmaker::compose::{band::{self, fam, sustains, Fam}, compose, profile::*, Settings, Song, ROLES};
use musicmaker::rng::Rng;
use rayon::prelude::*;
use std::collections::HashSet;

fn song(g: usize, f: usize, seed: usize) -> Song { compose(&Settings { genre: g, function: f, bpm: GENRES[g].bpm.1 as f32, seed: format!("band {seed}"), ..Default::default() }) }
fn family(id: &str) -> Fam { fam(&instruments::get(id)) }

#[test]
fn every_player_exists_and_belongs_in_the_chair() {
    for b in band::BANDS {
        assert!(GENRES.iter().any(|g| g.name == b.genre), "{}: unknown genre {}", b.name, b.genre);
        for (r, l) in b.cast.iter().enumerate() {
            assert!(!l.is_empty());
            for x in l.split_whitespace() {
                let id = x.split(':').next().unwrap();
                assert!(instruments::for_role(ROLES[r]).iter().any(|i| i.id == id), "{}: {id} is not offered for {}", b.name, ROLES[r].name());
                // A pad is a sustained sound by definition; the chip has nothing else.
                if r == 3 && b.genre != "Lo-Fi" { assert!(sustains(id), "{}: {id} cannot hold a pad", b.name) }
            }
        }
    }
    for g in GENRES { assert!(band::BANDS.iter().filter(|b| b.genre == g.name).count() >= 2, "{} has too few bands", g.name) }
}

#[test]
fn line_ups_suit_genre_role_and_purpose() {
    let mut jobs = vec![]; for g in 0..GENRES.len() { for f in 0..FUNCTIONS.len() { for s in 0..2 { jobs.push((g, f, s)) } } }
    let res: Vec<(String, f32, f32, f32)> = jobs.par_iter().map(|(g, f, k)| {
        let s = song(*g, *f, *k); let c = &s.suggested; let (gn, fun) = (s.genre().name, s.function().name);
        let who = format!("{gn} / {fun} / {k}: {c:?}"); let on = |r: usize| !s.tracks[r].is_empty();
        let has = |x: Fam| (0..5).any(|r| on(r) && family(&c[r]) == x);
        // Melody, chords and arpeggio must be told apart.
        // One pianist may play both the tune and the chords.
        for (a, b) in [(0, 1), (0, 2), (1, 2), (2, 4), (0, 4)] { if on(a) && on(b) && gn != "Chiptune" && !(b == 2 && c[a] == "piano") { assert!(c[a] != c[b], "{} and {} are the same: {who}", ROLES[a].name(), ROLES[b].name()) } }
        if gn == "Trap" { assert_eq!(c[5], "808", "{who}") }
        if gn == "Chiptune" { assert!(matches!(&*c[6], "kit_chip" | "kit_analog"), "{who}") }
        if gn == "Metal" { assert_eq!(family(&c[2]), Fam::Dist, "{who}") }
        if matches!(gn, "Jazz" | "Classical" | "Cinematic" | "Country / Folk" | "Latin" | "Ambient" | "Lo-Fi") { assert!(!has(Fam::Dist), "{who}") }
        if matches!(gn, "Jazz" | "Classical" | "Blues" | "Country / Folk") { assert!(!has(Fam::Lead) && !has(Fam::Pad) && family(&c[5]) != Fam::SynBass || c[5] == "organ_bass", "synthesizer: {who}") }
        if matches!(gn, "House" | "Techno" | "Trance" | "Synthwave") { assert!(!has(Fam::Ethnic) && !has(Fam::AcGtr) && family(&c[5]) == Fam::SynBass, "{who}") }
        if s.styles.drums == Some(Drum::Brushes) && on(6) { assert_eq!(c[6], "kit_brush", "{who}") }
        if s.styles.comp == Some(Comp::Chug) && gn == "Rock" && !matches!(fun, "Children" | "Relaxation" | "Study / focus" | "Ceremony") { assert!(matches!(family(&c[2]), Fam::Dist | Fam::Clean | Fam::AcGtr | Fam::Piano), "{who}") }
        if matches!(fun, "Relaxation" | "Children" | "Ceremony") && !matches!(gn, "Metal" | "Rock" | "Blues") { assert!(!has(Fam::Dist), "{who}") }
        let (fit, pair, _) = band::check(&s, c);
        // The control seats players of the same genre at random, one by one, as version 2.2 did.
        let mut r = Rng::new(*k as u64 + 77); let all: Vec<_> = band::BANDS.iter().filter(|b| b.genre == gn).collect();
        let loose: [String; 8] = std::array::from_fn(|i| { let v: Vec<&str> = all.iter().flat_map(|b| b.cast[i].split_whitespace()).map(|x| x.split(':').next().unwrap()).collect(); r.pick(&v).to_string() });
        (who, fit, pair, band::check(&s, &loose).0)
    }).collect();
    let n = res.len() as f32; let poor: Vec<_> = res.iter().filter(|x| x.1 < 0.5).collect();
    for p in &poor { println!("{:.2} {}", p.1, p.0) }
    let loose = res.iter().filter(|x| x.3 < 0.5).count();
    println!("{n} songs; a part that lies badly: {} chosen, {loose} at random; mean pairing {:.2}", poor.len(), res.iter().map(|x| x.2).sum::<f32>() / n);
    assert!((poor.len() as f32) < n * 0.05 && poor.len() * 4 < loose, "{} of {n} songs have a part that does not lie on its instrument", poor.len());
    assert!(res.iter().all(|x| x.1 > 0.1));
}

#[test]
fn a_hundred_songs_do_not_share_one_band() {
    let f = 0;
    for name in ["Pop", "Rock", "Jazz", "Lo-Fi", "Cinematic"] {
        let g = GENRES.iter().position(|x| x.name == name).unwrap();
        let v: Vec<_> = (0..100).into_par_iter().map(|k| song(g, f, k).suggested).collect();
        let sets: HashSet<_> = v.iter().map(|c| c[..6].to_vec()).collect(); let leads: HashSet<_> = v.iter().map(|c| c[0].clone()).collect();
        println!("{name}: {} line-ups, {} lead instruments", sets.len(), leads.len());
        assert!(sets.len() > 65 && leads.len() >= 5, "{name}: {} line-ups, {} leads", sets.len(), leads.len());
    }
}
