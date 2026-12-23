//! Background rendering. The interface states what it wants; the worker compares that with what it
//! already has and renders only the difference.

use crate::audio::{mix::*, Buf};
use crate::compose::Song;
use crate::voice::{align::{align, Score}, sing::{sing_cached, Cache}, VoiceCfg};
use rayon::prelude::*;
use std::sync::{Arc, Condvar, Mutex};

#[derive(Clone)]
pub struct Want { pub song: Arc<Song>, pub cfg: Vec<TrackCfg>, pub lyrics: String, pub voice: VoiceCfg }

#[derive(Clone)]
pub struct Done { pub song: Arc<Song>, pub mix: Arc<Buf>, pub score: Arc<Score> }

#[derive(Default)]
struct State { want: Option<Want>, done: Option<Done>, task: Option<(String, f32)>, error: Option<String>, quit: bool }

pub struct Engine { s: Arc<(Mutex<State>, Condvar)> }

impl Engine {
    pub fn new(ctx: eframe::egui::Context) -> Engine {
        let s = Arc::new((Mutex::new(State::default()), Condvar::new()));
        let t = s.clone();
        std::thread::Builder::new().name("render".into()).stack_size(8 << 20).spawn(move || worker(&t, &ctx)).expect("start render thread");
        Engine { s }
    }
    pub fn request(&mut self, w: Want) { let mut g = self.s.0.lock().unwrap(); g.want = Some(w); self.s.1.notify_one(); }
    /// What is being rendered right now, with progress.
    pub fn task(&self) -> Option<(String, f32)> { self.s.0.lock().unwrap().task.clone() }
    /// True when the newest request has not been answered yet.
    pub fn pending(&self) -> bool { let g = self.s.0.lock().unwrap(); g.want.is_some() || g.task.is_some() }
    pub fn take(&self) -> Option<Done> { self.s.0.lock().unwrap().done.take() }
    pub fn error(&self) -> Option<String> { self.s.0.lock().unwrap().error.take() }
}
impl Drop for Engine { fn drop(&mut self) { self.s.0.lock().unwrap().quit = true; self.s.1.notify_one() } }

#[derive(Default)]
struct Have { song: Option<Arc<Song>>, stems: Vec<Option<Stem>>, keys: Vec<Option<String>>, lyrics: Option<String>, score: Arc<Score>, cache: Cache }

fn worker(s: &(Mutex<State>, Condvar), ctx: &eframe::egui::Context) {
    let mut h = Have::default();
    loop {
        let w = {
            let mut g = s.0.lock().unwrap();
            while g.want.is_none() && !g.quit { g = s.1.wait(g).unwrap() }
            if g.quit { return }
            g.want.take().unwrap()
        };
        let say = |t: &str, p: f32| { s.0.lock().unwrap().task = Some((t.into(), p)); ctx.request_repaint() };
        let newer = || { let g = s.0.lock().unwrap(); g.want.is_some() || g.quit };
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| render(&mut h, &w, &say, &newer)));
        let mut g = s.0.lock().unwrap();
        g.task = None;
        match r {
            Ok(Some(mix)) => g.done = Some(Done { song: w.song, mix: Arc::new(mix), score: h.score.clone() }),
            Ok(None) => {}
            Err(_) => { h = Have::default(); g.error = Some("Rendering failed for this combination. Try another instrument or seed.".into()) }
        }
        drop(g); ctx.request_repaint();
    }
}

/// None when a newer request arrived; everything finished so far is kept for it.
fn render(h: &mut Have, w: &Want, say: &dyn Fn(&str, f32), newer: &dyn Fn() -> bool) -> Option<Buf> {
    if !h.song.as_ref().map_or(false, |s| Arc::ptr_eq(s, &w.song)) {
        // Free the previous song before building the next one.
        h.stems = (0..STEMS).map(|_| None).collect(); h.keys = vec![None; STEMS]; h.lyrics = None; h.song = Some(w.song.clone());
    }
    if h.lyrics.as_ref() != Some(&w.lyrics) { h.score = Arc::new(align(&w.song, &w.lyrics)); h.lyrics = Some(w.lyrics.clone()) }
    let key = |i: usize| match i {
        FX => "fx".to_string(),
        VOX => format!("{:?}{:?}", w.voice, h.score.lines),
        _ => format!("{}|{}|{:?}", w.cfg[i].inst, w.cfg[i].bright, if i == 0 { &h.score.ranges[..] } else { &[] }),
    };
    let stale: Vec<usize> = (0..VOX).filter(|i| h.keys[*i].as_ref() != Some(&key(*i))).collect();
    let sing = h.keys[VOX].as_ref() != Some(&key(VOX));
    let total = stale.len() as f32 + if sing && !h.score.lines.is_empty() { 5.0 } else { 0.0 } + 1.5;
    let mut done = 0.0;
    for c in stale.chunks(3) {
        if newer() { return None }
        say(&if stale.len() > 3 { "Playing the instruments".to_string() } else { format!("Rendering {}", c.iter().map(|i| stem_name(*i).to_lowercase()).collect::<Vec<_>>().join(", ")) }, done / total);
        let r: Vec<Stem> = c.par_iter().map(|i| render_stem(&w.song, *i, &w.cfg[*i], &h.score.ranges)).collect();
        for (i, s) in c.iter().zip(r) { h.stems[*i] = Some(s); h.keys[*i] = Some(key(*i)) }
        done += c.len() as f32;
    }
    if sing {
        if newer() { return None }
        if h.score.lines.is_empty() { h.stems[VOX] = None }
        else { say("Singing", done / total); let b = sing_cached(&w.song, &h.score, &w.voice, song_len(&w.song), &mut h.cache); h.stems[VOX] = Some(vocal_stem(&b)) }
        h.keys[VOX] = Some(key(VOX));
    }
    if newer() { return None }
    say("Mixing", 1.0 - 1.5 / total);
    Some(mixdown(&w.song, &h.stems, &w.cfg))
}
