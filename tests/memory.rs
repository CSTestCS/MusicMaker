//! The list of the user's instruments. A process of its own, because the list belongs to the whole program.
use musicmaker::audio::import;
use std::path::PathBuf;

fn wav(p: &PathBuf) {
    let d: Vec<u8> = (0..20000).flat_map(|i| (((i as f32 * 0.047).sin() * 12000.0) as i16).to_le_bytes()).collect();
    let mut b = b"RIFF".to_vec(); b.extend((36 + d.len() as u32).to_le_bytes()); b.extend(b"WAVEfmt "); b.extend(16u32.to_le_bytes());
    for x in [1u16, 1] { b.extend(x.to_le_bytes()) } for x in [44100u32, 88200] { b.extend(x.to_le_bytes()) } for x in [2u16, 16] { b.extend(x.to_le_bytes()) }
    b.extend(b"data"); b.extend((d.len() as u32).to_le_bytes()); b.extend(d); std::fs::write(p, b).unwrap();
}

#[test]
fn remembered_files_survive_a_missing_drive() {
    let d = std::env::temp_dir().join(format!("mm-list-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); std::env::set_var("MUSICMAKER_DATA", d.join("data"));
    let (a, b, c) = (d.join("one.wav"), d.join("two.wav"), d.join("three.wav"));
    for p in [&a, &b, &c] { wav(p) }
    import::add(&a).unwrap(); import::add(&b).unwrap(); import::remember(None).unwrap();
    // One file is away at the next start.
    import::remove(&a); import::remove(&b); let away = d.join("away.wav"); std::fs::rename(&b, &away).unwrap();
    assert_eq!(import::restore(), ["two.wav"]); assert_eq!(import::missing(), [b.clone()]);
    import::add(&c).unwrap(); import::remember(None).unwrap();
    // It comes back by itself.
    std::fs::rename(&away, &b).unwrap(); assert!(import::restore().is_empty() && import::missing().is_empty());
    let on = |p: &PathBuf| import::files().iter().any(|f| f.0 == *p); assert!(on(&a) && on(&b) && on(&c));
    import::remove(&b); import::remember(Some(&b)).unwrap(); assert!(import::restore().is_empty() && on(&a) && !on(&b));
    std::fs::remove_dir_all(&d).unwrap();
}
