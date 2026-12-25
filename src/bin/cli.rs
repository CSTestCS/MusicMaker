//! Headless driver used for checks: mm-cli <genre> <function> <seed> [out.wav] [bpm] [stem|all]
use musicmaker::audio::{mix, *};
use musicmaker::compose::*;
use musicmaker::voice;
pub fn wav(path: &str, b: &Buf) {
    let mut o = vec![]; let n = b.len() as u32 * 4;
    o.extend(b"RIFF"); o.extend((36 + n).to_le_bytes()); o.extend(b"WAVEfmt "); o.extend(16u32.to_le_bytes()); o.extend([1, 0, 2, 0]); o.extend(44100u32.to_le_bytes()); o.extend(176400u32.to_le_bytes()); o.extend([4, 0, 16, 0]); o.extend(b"data"); o.extend(n.to_le_bytes());
    for (l, r) in b.l.iter().zip(&b.r) { o.extend(((l * 32767.0) as i16).to_le_bytes()); o.extend(((r * 32767.0) as i16).to_le_bytes()) }
    std::fs::write(path, o).unwrap();
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let g: usize = a[1].parse().unwrap();
    let bpm = a.get(5).and_then(|x| x.parse().ok()).unwrap_or(profile::GENRES[g].bpm.1 as f32);
    // MM_TEMPO=<plan name>, for example Expressive
    let plan = std::env::var("MM_TEMPO").ok().and_then(|n| tempo::TempoPlan::ALL.into_iter().find(|p| p.name() == n)).unwrap_or_default();
    let s = compose(&Settings { genre: g, function: a[2].parse().unwrap(), seed: a[3].clone(), bpm, tempo: plan, ..Default::default() });
    println!("{} BPM", s.bpm_text());
    println!("{} | {} | {} | {:.0}s", s.title, s.genre().name, s.key_name(), s.duration_secs());
    for f in &s.formulas { println!("[{}] {}\n   {}", MODULES[f.module], f.headline, f.detail.replace('\n', "\n   ")) }
    for i in 0..8 { println!("{:16} {:5} notes  {}", ROLES[i].name(), s.tracks[i].len(), s.suggested[i]) }
    if let Some(p) = a.get(4) {
        let t = std::time::Instant::now();
        let mut cfg = mix::defaults(&s);
        // MM_ADD=<file or folder> loads instruments and lets the first one play a harmony, or percussion for a kit
        if let Some(f) = std::env::var_os("MM_ADD") {
            let u = import::add(std::path::Path::new(&f)).unwrap();
            for x in &u { println!("added {} ({}-{})", x.name, x.lo, x.hi) }
            let part = if u[0].kit || u[0].shot { layer::Part::Beat } else { layer::Part::Harmony };
            cfg.push(mix::TrackCfg { inst: u[0].id.clone(), layer: Some(layer::Layer { part, octave: 0, place: layer::Place::Everywhere, roll: 0 }), ..Default::default() });
        }
        // MM_LYRICS=<file> sings; MM_VOICE=<preset index>
        let score = std::env::var("MM_LYRICS").ok().map(|f| voice::align::align(&s, &std::fs::read_to_string(f).unwrap())).unwrap_or_default();
        for n in &score.notes { println!("note: {n}") }
        let mut stems = mix::render_all(&s, &cfg, &score.ranges);
        println!("stems {:.2}s", t.elapsed().as_secs_f32());
        if !score.lines.is_empty() {
            let t = std::time::Instant::now();
            let vc = voice::PRESETS[std::env::var("MM_VOICE").ok().and_then(|x| x.parse().ok()).unwrap_or(0)].1.clone();
            // MM_FX=<name of an effects preset>
            let e = std::env::var("MM_FX").ok().map(|n| voice::effects::looks().into_iter().find(|l| l.0 == n).expect("effects preset").2).unwrap_or_default();
            let v = voice::sing::perform(&s, &score, &vc, &e, mix::song_len(&s), &mut Default::default());
            let t2 = std::time::Instant::now(); let v = voice::effects::apply(&s, &score, &e, v); println!("effects {:.2}s", t2.elapsed().as_secs_f32());
            println!("vocals {:.2}s for {} lines", t.elapsed().as_secs_f32(), score.lines.len());
            wav(&format!("{p}.vox.wav"), &v);
            let t: String = score.lines.iter().flatten().map(|n| format!("{} {} {}\n", s.onset(n.start), s.onset(n.start + n.dur), n.pitch)).collect();
            std::fs::write(format!("{p}.notes"), t).unwrap();
            stems[mix::VOX] = Some(mix::vocal_stem(&v));
        }
        if a.get(6).map_or(false, |x| x == "all") { for i in (0..cfg.len()).filter(|i| *i != mix::VOX) { for (k, c) in cfg.iter_mut().enumerate() { c.solo = k == i } wav(&format!("{p}.{i}.wav"), &mix::mixdown(&s, &stems, &cfg)) } for c in &mut cfg { c.solo = false } }
        let t = std::time::Instant::now();
        let m = mix::mixdown(&s, &stems, &cfg);
        println!("mix {:.2}s  loudness {:.1} LUFS  peak {:.2}", t.elapsed().as_secs_f32(), fx::loudness(&m), m.peak());
        if let Some(kind @ ("ogg" | "mp4" | "m4a")) = p.rsplit('.').next() {
            use musicmaker::export::*;
            let t = std::time::Instant::now();
            let tags = Tags { title: s.title.clone(), genre: s.genre().name.into(), comment: format!("MusicMaker seed {}", s.settings.seed) };
            let path = std::path::Path::new(p);
            let scene = video::Scene::new(&s, &s.title, &score);
            match kind { "ogg" => ogg(path, &m, &tags, 192, &|_| true), _ => mp4(path, &m, &tags, 256, (kind == "mp4").then_some(&scene), &|_| true) }.unwrap();
            println!("export {:.2}s", t.elapsed().as_secs_f32());
        } else { wav(p, &m) }
    }
}
