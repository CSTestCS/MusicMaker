//! Applies the tune rules to melodies of real songs, prepared by tools/prepare_corpus.py.
//! Each line: name, minor (0/1), notes "t,len,rel,pitch;..." and chords "t,root,pc.pc.pc;...", tab-separated.
use musicmaker::compose::appeal::*;
fn main() {
    let text = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let mut all: Vec<Tune> = vec![];
    for l in text.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        let n: Vec<Tone> = f[2].split(';').map(|x| { let v: Vec<i32> = x.split(',').map(|y| y.parse().unwrap()).collect(); Tone { t: v[0], len: v[1], rel: v[2], p: v[3] } }).collect();
        let c: Vec<(i32, u16)> = f[3].split(';').map(|x| { let v: Vec<&str> = x.split(',').collect(); (v[0].parse().unwrap(), v[2].split('.').fold(0, |m, y| m | 1 << y.parse::<u16>().unwrap())) }).collect();
        all.push(tune(&n, 16, 4, f[1] == "1", &|t| { let k = c.partition_point(|x| x.0 <= t).saturating_sub(1); c[k].1 }, true));
    }
    let q = |name: &str, g: &dyn Fn(&Tune) -> f32| { let mut v: Vec<f32> = all.iter().map(g).collect(); v.sort_by(f32::total_cmp); println!("{name:14} {}", [0.02, 0.05, 0.1, 0.25, 0.5, 0.75, 0.9, 0.95, 0.98].map(|p| format!("{:7.2}", v[(p * v.len() as f64) as usize])).join("")) };
    println!("{} songs        2%     5%    10%    25%    50%    75%    90%    95%    98%", all.len());
    q("motion", &|t| t.motion); q("leaps", &|t| t.leaps); q("repeats", &|t| t.repeats); q("range", &|t| t.range as f32); q("per bar", &|t| t.per_bar); q("phrase notes", &|t| t.phrase_notes); q("phrase beats", &|t| t.phrase_beats);
    q("home", &|t| t.home); q("arched", &|t| t.arched); q("fit", &|t| t.fit); q("grate", &|t| t.grate); q("bits", &|t| t.bits); q("heard", &|t| t.heard); q("rhythm heard", &|t| t.rhythm_heard); q("fresh", &|t| t.fresh); q("focus", &|t| t.focus);
    for (name, _, ok, _) in TUNE_RULES { println!("{name:32} {:.0}%", 100.0 * all.iter().filter(|t| ok(t)).count() as f32 / all.len() as f32) }
    println!("rules kept: {:.1}%", 100.0 * all.iter().map(|t| TUNE_RULES.iter().filter(|x| x.2(t)).count()).sum::<usize>() as f32 / (all.len() * TUNE_RULES.len()) as f32);
}
