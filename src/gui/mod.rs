//! The desktop application.

mod engine;
mod panels;
mod player;
pub mod theme;
mod timeline;

use crate::audio::{import, instruments, mix::*, Buf};
use crate::compose::{profile::*, tempo::{self, TempoPlan}, *};
use crate::export::{self, video::Scene, Tags};
use crate::theory::{ALL_MODES, NOTE_NAMES};
use crate::voice::{align::Score, effects::Effects, VoiceCfg, PRESETS};
use eframe::egui::{self, *};
use engine::{Engine, Want};
use player::Player;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use theme::*;

#[derive(Clone, Copy, PartialEq)]
enum Tab { Frame, Instruments, Vocals, Export }
#[derive(Clone, Copy, PartialEq)]
enum Format { Mp4Video, Mp4Audio, Ogg }
#[derive(Clone, Copy, PartialEq)]
enum Ask { Export, Save, SaveAs, Open, AddFiles, AddFolder }

/// Everything needed to bring a song back exactly.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Project { version: u32, settings: Settings, title: String, mixer: Vec<TrackCfg>, lyrics: String, voice: VoiceCfg, effects: Effects, vocals: bool }

type Imported = Vec<Result<Vec<import::User>, String>>;

struct Job { frac: AtomicU32, cancel: AtomicBool, result: Mutex<Option<Result<PathBuf, String>>> }

pub struct App {
    set: Settings,
    song: Option<Arc<Song>>,
    title: String,
    cfg: Vec<TrackCfg>,
    lyrics: String,
    voice: VoiceCfg,
    effects: Effects,
    /// The effects half of the Vocals tab is showing.
    fx_open: bool,
    vocals: bool,
    preset: Option<usize>,
    keep: bool,
    tab: Tab,
    recent: Vec<(Settings, String)>,
    engine: Engine,
    player: Player,
    timeline: timeline::Timeline,
    /// The finished mix and the song and vocals it belongs to.
    mix: Option<Arc<Buf>>,
    score: Arc<Score>,
    due: Option<Instant>,
    autoplay: bool,
    toast: Option<(String, bool, Instant)>,
    ask: Option<Ask>,
    file: Option<PathBuf>,
    format: Format,
    kbps: u32,
    job: Option<Arc<Job>>,
    exported: Option<PathBuf>,
    credits: bool,
    appeal: Option<(Arc<Song>, Vec<crate::compose::appeal::Check>)>,
    /// Tempo edits waiting for the user to let go of the control.
    pending: Option<(Settings, Instant)>,
    /// The song that the current mix was rendered from.
    heard: Option<Arc<Song>>,
    importing: Option<Arc<Mutex<Option<Imported>>>>,
    lost: Arc<Mutex<Vec<String>>>,
    find: String,
}

pub const EXAMPLE: &str = "[Verse]\nWalking home beneath the silver moon\nEvery window hums a different tune\nI was looking for a reason to believe\nThen you found me when I wanted to leave\n\n[Chorus]\nHold on to the light tonight\nWe are running through the fire\nNothing in the world can stop us now\nWe are only getting higher\n\n[Verse]\nMorning comes and paints the city gold\nAll the stories that we never told\nTake my hand and we can start again\nYou were always more than just a friend\n\n[Bridge]\nAnd if the river takes us far away\nI will remember every word you say";

impl App {
    pub fn new(cc: &eframe::CreationContext, open: Vec<PathBuf>) -> App {
        theme::install(&cc.egui_ctx);
        let mut a = App {
            set: Settings { seed: random_seed(), ..Default::default() }, song: None, title: String::new(), cfg: vec![TrackCfg::default(); STEMS], lyrics: String::new(), voice: PRESETS[0].1.clone(), effects: Effects::default(), fx_open: false, vocals: true, preset: Some(0),
            keep: false, tab: Tab::Frame, recent: vec![], engine: Engine::new(cc.egui_ctx.clone()), player: Player::new(), timeline: Default::default(), mix: None, score: Default::default(), due: None, autoplay: false, toast: None, ask: None, file: None,
            format: Format::Mp4Video, kbps: 256, job: None, exported: None, credits: false, appeal: None, pending: None, heard: None, importing: None, lost: Default::default(), find: String::new(),
        };
        // Files may sit on slow drives, so the remembered instruments load on the side.
        let (lost, ctx) = (a.lost.clone(), cc.egui_ctx.clone());
        std::thread::spawn(move || { let v = import::restore(); *lost.lock().unwrap() = v; ctx.request_repaint() });
        a.set.bpm = GENRES[a.set.genre].bpm.1 as f32;
        if !open.is_empty() { a.receive(open, &cc.egui_ctx) }
        a
    }

    fn say(&mut self, s: impl Into<String>) { self.toast = Some((s.into(), false, Instant::now())) }
    fn fail(&mut self, s: impl Into<String>) { self.toast = Some((s.into(), true, Instant::now())) }

    fn create(&mut self) {
        if self.set.seed.trim().is_empty() { self.set.seed = random_seed() }
        self.set.rolls = [0; 7]; self.set.section_bpm.clear();
        self.file = None;
        self.build(true);
    }

    /// Compose from the current settings. A fresh song replaces the title, mixer and position.
    fn build(&mut self, fresh: bool) {
        let song = Arc::new(compose(&self.set));
        self.pending = None;
        if fresh {
            self.title = song.title.clone();
            if !self.keep || self.song.is_none() { self.cfg = defaults(&song) } else { heal(&mut self.cfg, &song); }
            self.player.pause(); self.player.seek(0.0); self.player.set(Arc::new(Buf::new(0)));
            self.player.set_looping(song.ending == Ending::Loop);
            self.mix = None; self.heard = None; self.score = Default::default(); self.exported = None; self.autoplay = true;
        }
        // Tempo adjustments update the entry of a song instead of adding another.
        let base = |s: &Settings| Settings { section_bpm: Default::default(), tempo: TempoPlan::Auto, tempo_glide: true, ..s.clone() };
        let me = base(&self.set); self.recent.retain(|r| base(&r.0) != me);
        self.recent.insert(0, (self.set.clone(), self.title.clone())); self.recent.truncate(40);
        self.song = Some(song);
        self.push();
    }

    fn reroll(&mut self, module: usize) {
        self.settle();
        self.set = self.song.as_ref().unwrap().settings.clone();
        self.set.rolls[module] += 1;
        // Hand-set tempos belong to sections that no longer exist.
        if module == M_FORM { self.set.section_bpm.clear() }
        self.build(false);
    }

    fn push(&mut self) {
        self.due = None;
        if let Some(s) = &self.song { self.engine.request(Want { song: s.clone(), cfg: self.cfg.clone(), lyrics: if self.vocals { self.lyrics.clone() } else { String::new() }, voice: self.voice.clone(), effects: self.effects.clone() }) }
    }
    /// Re-render shortly, once the user has stopped changing things.
    fn soon(&mut self, ms: u64) { self.due = Some(Instant::now() + Duration::from_millis(ms)) }
    fn busy(&self) -> bool { self.due.is_some() || self.pending.is_some() || self.engine.pending() }

    fn toggle(&mut self) {
        if self.player.playing() { self.player.pause(); self.autoplay = false }
        else if self.mix.is_some() { if let Err(e) = self.player.play() { self.fail(e) } }
        else { self.autoplay = !self.autoplay }
    }

    /// Apply a tempo edit that is still waiting.
    fn settle(&mut self) { if let Some((s, _)) = self.pending.take() { self.set = s; self.build(false) } }

    fn save(&mut self, p: PathBuf) {
        self.settle();
        let Some(s) = &self.song else { return };
        let pr = Project { version: 4, settings: s.settings.clone(), title: self.title.clone(), mixer: self.cfg.clone(), lyrics: self.lyrics.clone(), voice: self.voice.clone(), effects: self.effects.clone(), vocals: self.vocals };
        match serde_json::to_string_pretty(&pr).map_err(|e| e.to_string()).and_then(|t| std::fs::write(&p, t).map_err(|e| e.to_string())) {
            Ok(_) => { self.say(format!("Saved {}", p.file_name().unwrap_or_default().to_string_lossy())); self.file = Some(p) }
            Err(e) => self.fail(format!("The project could not be saved: {e}")),
        }
    }

    fn open(&mut self, p: &std::path::Path) {
        let r = std::fs::read_to_string(p).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str::<Project>(&t).map_err(|_| "it is not a MusicMaker project".to_string()));
        let mut pr = match r { Ok(x) if x.version >= 1 => x, Ok(_) => return self.fail("The project could not be opened: it is not a MusicMaker project"), Err(e) => return self.fail(format!("The project could not be opened: {e}")) };
        let s = &mut pr.settings;
        s.genre = s.genre.min(GENRES.len() - 1); s.function = s.function.min(FUNCTIONS.len() - 1); s.bpm = if s.bpm.is_finite() { s.bpm.clamp(40.0, 220.0) } else { 120.0 };
        s.key = s.key.map(|k| k.rem_euclid(12)); s.length = s.length.map(|l| l.clamp(10, 600));
        s.section_bpm.retain(|_, b| b.is_finite()); for b in s.section_bpm.values_mut() { *b = b.clamp(tempo::MIN_BPM, tempo::MAX_BPM) }
        pr.voice.singer = pr.voice.singer.min(3); pr.voice.harmony_kind = pr.voice.harmony_kind.min(4); pr.voice.octave = pr.voice.octave.clamp(-1, 1);
        self.set = pr.settings; self.lyrics = pr.lyrics; self.vocals = pr.vocals; self.voice = pr.voice; pr.effects.repair(); self.effects = pr.effects;
        self.preset = PRESETS.iter().position(|x| x.1 == self.voice);
        let keep = std::mem::replace(&mut self.keep, false);
        self.build(true);
        self.keep = keep; self.autoplay = false;
        self.title = pr.title;
        self.recent[0].1 = self.title.clone();
        let mut lost = vec![];
        if pr.mixer.len() >= STEMS {
            self.cfg = pr.mixer; self.cfg.truncate(STEMS + 32);
            for (i, c) in self.cfg.iter_mut().enumerate() { if i < STEMS { c.layer = None } else if let Some(l) = &mut c.layer { l.octave = l.octave.clamp(-3, 3) } }
            self.cfg = std::mem::take(&mut self.cfg).into_iter().enumerate().filter(|(i, c)| *i < STEMS || c.layer.is_some()).map(|x| x.1).collect();
            self.locate(p);
            lost = heal(&mut self.cfg, self.song.as_ref().unwrap());
        }
        if !lost.is_empty() { self.fail(format!("Not found: {}. A suggested instrument plays instead. Add the file again under Instruments to get it back.", lost.join(", "))) }
        else if pr.version < 4 { self.fail("This project comes from an earlier version. The composer has changed since, so its seed now plays a different song. Your lyrics, voice and mix settings were kept.") }
        self.file = Some(p.to_path_buf());
        self.push();
    }

    /// Load the instrument files a project mentions, from where they were or from the project's own folder.
    fn locate(&mut self, project: &std::path::Path) {
        for c in &mut self.cfg {
            if instruments::exists(&c.inst) { continue }
            let Some(f) = import::file_of(&c.inst) else { continue };
            if f.exists() && import::add(&f).is_ok() { continue }
            let (Some(dir), Some(name), Some((_, key))) = (project.parent(), f.to_string_lossy().rsplit(['/', '\\']).next().map(|s| s.to_string()), c.inst.rsplit_once('|').map(|x| (x.0, x.1.to_string()))) else { continue };
            let near = dir.join(name); let id = format!("user:{}|{key}", near.display());
            if instruments::exists(&id) || near.exists() && import::add(&near).is_ok() { c.inst = id }
        }
    }

    fn import(&mut self, paths: Vec<PathBuf>, ctx: &egui::Context) {
        if paths.is_empty() || self.importing.is_some() { return }
        let slot = Arc::new(Mutex::new(None)); self.importing = Some(slot.clone());
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = paths.iter().map(|p| std::panic::catch_unwind(|| import::add(p)).unwrap_or_else(|_| Err(format!("{} could not be read", p.display())))).collect();
            *slot.lock().unwrap() = Some(r); ctx.request_repaint();
        });
    }

    /// Files dropped on the window or on the program itself: a project, or instruments.
    fn receive(&mut self, files: Vec<PathBuf>, ctx: &egui::Context) {
        let files: Vec<PathBuf> = files.into_iter().map(|f| std::path::absolute(&f).unwrap_or(f)).collect();
        if let Some(p) = files.iter().find(|p| p.extension().map_or(false, |e| e.eq_ignore_ascii_case("mmsong"))) { self.open(&p.clone()) } else { self.import(files, ctx) }
    }

    fn imported(&mut self, r: Imported) {
        let bad: Vec<String> = r.iter().filter_map(|x| x.as_ref().err().cloned()).collect();
        let ok: Vec<import::User> = r.into_iter().flatten().flatten().collect();
        if !ok.is_empty() { if let Err(e) = import::remember(None) { return self.fail(format!("The instruments work now but could not be remembered for next time: {e}")) } }
        // A reloaded file may have changed.
        if ok.iter().any(|u| self.cfg.iter().any(|c| c.inst == u.id)) { self.soon(0) }
        self.tab = Tab::Instruments;
        if !bad.is_empty() { self.fail(bad.join("\n")) }
        else if ok.len() == 1 { self.say(format!("Added {}. It is at the top of the instrument lists.", ok[0].name)) } else { self.say(format!("Added {} instruments. They are at the top of the instrument lists.", ok.len())) }
    }

    fn export(&mut self, path: PathBuf, ctx: &egui::Context) {
        let (Some(song), Some(mix)) = (self.song.clone(), self.mix.clone()) else { return };
        let job = Arc::new(Job { frac: AtomicU32::new(0), cancel: AtomicBool::new(false), result: Mutex::new(None) });
        self.job = Some(job.clone()); self.exported = None;
        let (score, title, fmt, kbps, ctx) = (self.score.clone(), self.title.clone(), self.format, self.kbps, ctx.clone());
        std::thread::spawn(move || {
            let prog = |f: f32| { job.frac.store(f.to_bits(), Relaxed); ctx.request_repaint(); !job.cancel.load(Relaxed) };
            let tags = Tags { title: title.clone(), genre: song.genre().name.into(), comment: format!("Made with MusicMaker. Seed: {}", song.settings.seed) };
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match fmt {
                Format::Ogg => export::ogg(&path, &mix, &tags, kbps, &prog),
                f => { let scene = (f == Format::Mp4Video).then(|| Scene::new(&song, &title, &score)); export::mp4(&path, &mix, &tags, kbps, scene.as_ref(), &prog) }
            })).unwrap_or_else(|_| Err("The encoder stopped unexpectedly".into()));
            *job.result.lock().unwrap() = Some(r.map(|_| path)); ctx.request_repaint();
        });
    }

    /// File dialogs, opened after the frame has been drawn.
    fn dialogs(&mut self, frame: &eframe::Frame, ctx: &egui::Context) {
        let Some(a) = self.ask.take() else { return };
        let name: String = self.title.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { '_' } else { c }).collect();
        let name = if name.trim().is_empty() { "Song".to_string() } else { name.trim().to_string() };
        let d = rfd::FileDialog::new().set_parent(frame);
        let ext = |p: PathBuf, e: &str| if p.extension().map_or(false, |x| x.eq_ignore_ascii_case(e)) { p } else { let mut s = p.into_os_string(); s.push("."); s.push(e); s.into() };
        match a {
            Ask::Save if self.file.is_some() => { let p = self.file.clone().unwrap(); self.save(p) }
            Ask::Save | Ask::SaveAs => if let Some(p) = d.set_title("Save project").add_filter("MusicMaker project", &["mmsong"]).set_file_name(format!("{name}.mmsong")).save_file() { self.save(ext(p, "mmsong")) },
            Ask::Open => if let Some(p) = d.set_title("Open project").add_filter("MusicMaker project", &["mmsong"]).pick_file() { self.open(&p) },
            Ask::AddFiles => if let Some(v) = d.set_title("Add instruments").add_filter("Instruments and samples", &import::FILES).pick_files() { self.import(v, ctx) },
            Ask::AddFolder => if let Some(p) = d.set_title("Add a folder of samples").pick_folder() { self.import(vec![p], ctx) },
            Ask::Export => {
                let (e, label) = if self.format == Format::Ogg { ("ogg", "Ogg Vorbis audio") } else { ("mp4", "MP4") };
                if let Some(p) = d.set_title("Export song").add_filter(label, &[e]).set_file_name(format!("{name}.{e}")).save_file() { self.export(ext(p, e), ctx) }
            }
        }
    }

    fn tick(&mut self, ctx: &egui::Context) {
        if let Some(d) = self.due { if Instant::now() >= d { self.push() } else { ctx.request_repaint_after(d - Instant::now()) } }
        if let Some(d) = self.engine.take() {
            if self.song.as_ref().map_or(false, |s| Arc::ptr_eq(s, &d.song)) {
                if self.player.secs() * crate::audio::SR as f64 >= d.mix.len() as f64 { self.player.seek(0.0) }
                // Stay at the same place in the music when the tempo has changed.
                if let Some(h) = self.heard.take().filter(|h| !Arc::ptr_eq(h, &d.song) && self.player.secs() > 0.0) { let b = h.beat(self.player.secs()); if b < d.song.total_beats { self.player.seek(d.song.secs(b)) } }
                self.heard = Some(d.song.clone());
                self.player.set(d.mix.clone()); self.mix = Some(d.mix); self.score = d.score;
                if std::mem::take(&mut self.autoplay) { if let Err(e) = self.player.play() { self.fail(e) } }
            }
        }
        if let Some((st, t)) = self.pending.clone() { if Instant::now() >= t { self.pending = Some((st, t)); self.settle() } else { ctx.request_repaint_after(t - Instant::now()) } }
        if let Some(r) = self.importing.as_ref().and_then(|s| s.lock().unwrap().take()) { self.importing = None; self.imported(r) }
        let lost = std::mem::take(&mut *self.lost.lock().unwrap());
        if !lost.is_empty() { self.fail(format!("Some of your instruments could not be loaded: {}", lost.join(", "))) }
        if let Some(e) = self.engine.error() { self.fail(e) }
        if let Some(e) = self.player.poll() { self.fail(e) }
        if let Some(r) = self.job.as_ref().and_then(|j| j.result.lock().unwrap().take()) {
            let cancelled = self.job.take().unwrap().cancel.load(Relaxed);
            match r { Ok(p) => { self.say(format!("Exported {}", p.file_name().unwrap_or_default().to_string_lossy())); self.exported = Some(p) } Err(_) if cancelled => self.say("Export cancelled"), Err(e) => self.fail(e) }
        }
        if self.player.playing() { ctx.request_repaint_after(Duration::from_millis(16)) }
        if self.engine.pending() { ctx.request_repaint_after(Duration::from_millis(60)) }
    }

    fn keys(&mut self, ctx: &egui::Context) {
        let typing = ctx.egui_wants_keyboard_input();
        let (sp, home, save, open) = ctx.input_mut(|i| (!typing && i.consume_key(Modifiers::NONE, Key::Space), !typing && i.consume_key(Modifiers::NONE, Key::Home), i.consume_key(Modifiers::COMMAND, Key::S), i.consume_key(Modifiers::COMMAND, Key::O)));
        if sp && self.song.is_some() { self.toggle() }
        if home { self.player.seek(0.0) }
        if save && self.song.is_some() { self.ask = Some(Ask::Save) }
        if open { self.ask = Some(Ask::Open) }
        let drop: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        self.receive(drop, ctx);
    }

    fn setup(&mut self, ui: &mut Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(h("MusicMaker", 22.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| if ui.add(Button::new(dim("Credits").small()).fill(Color32::TRANSPARENT)).on_hover_text("Samples, voices and libraries used by this app").clicked() { self.credits = true });
        });
        ui.add_space(6.0);
        let w = ui.available_width();
        ui.label(dim("Genre"));
        let before = self.set.genre;
        ComboBox::from_id_salt("genre").width(w).selected_text(GENRES[before].name).show_ui(ui, |ui| for (i, g) in GENRES.iter().enumerate() { ui.selectable_value(&mut self.set.genre, i, g.name).on_hover_text(g.blurb); });
        let g = &GENRES[self.set.genre];
        if before != self.set.genre { self.set.bpm = g.bpm.1 as f32 }
        ui.label(dim(g.blurb).small());
        ui.add_space(4.0);
        ui.label(dim("Function"));
        ComboBox::from_id_salt("function").width(w).selected_text(FUNCTIONS[self.set.function].name).show_ui(ui, |ui| for (i, f) in FUNCTIONS.iter().enumerate() { ui.selectable_value(&mut self.set.function, i, f.name).on_hover_text(f.blurb); });
        let f = &FUNCTIONS[self.set.function];
        ui.label(dim(f.blurb).small());
        ui.add_space(4.0);
        ui.horizontal(|ui| { ui.label(dim("Tempo")); ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(dim(format!("{} suits {}–{}", g.name, g.bpm.0, g.bpm.2)).small())) });
        ui.horizontal(|ui| {
            ui.spacing_mut().slider_width = w - 92.0;
            ui.add(Slider::new(&mut self.set.bpm, 40.0..=220.0).step_by(1.0).show_value(false));
            ui.add_sized([80.0, 28.0], DragValue::new(&mut self.set.bpm).range(40.0..=220.0).max_decimals(0).suffix(" BPM"));
        });
        ui.horizontal(|ui| {
            ui.label(dim("Tempo changes"));
            let t = self.set.tempo;
            ComboBox::from_id_salt("tempo").width(ui.available_width() - 2.0).truncate().selected_text(if t == TempoPlan::Auto { dim(t.name()) } else { RichText::new(t.name()) }).show_ui(ui, |ui| for p in TempoPlan::ALL { ui.selectable_value(&mut self.set.tempo, p, p.name()).on_hover_text(p.blurb()); });
        });
        ui.add_space(4.0);
        let cw = (w - 16.0) / 3.0;
        let mark = |s: String| if s.starts_with("Auto") { RichText::new(s).color(DIM) } else { RichText::new(s) };
        ui.horizontal(|ui| {
            ui.vertical(|ui| { ui.set_width(cw); ui.label(dim("Length"));
                ComboBox::from_id_salt("len").width(cw).selected_text(mark(self.set.length.map_or("Auto".into(), |l| clock(l as f64)))).show_ui(ui, |ui| { ui.selectable_value(&mut self.set.length, None, format!("Auto (about {})", clock(f.secs as f64))); for l in [15, 30, 45, 60, 90, 120, 150, 180, 210, 240, 300] { ui.selectable_value(&mut self.set.length, Some(l), clock(l as f64)); } }) });
            ui.vertical(|ui| { ui.set_width(cw); ui.label(dim("Key"));
                ComboBox::from_id_salt("key").width(cw).selected_text(mark(self.set.key.map_or("Auto".into(), |k| NOTE_NAMES[k as usize].into()))).show_ui(ui, |ui| { ui.selectable_value(&mut self.set.key, None, "Auto (from the seed)"); for k in 0..12 { ui.selectable_value(&mut self.set.key, Some(k), NOTE_NAMES[k as usize]); } }) });
            ui.vertical(|ui| { ui.set_width(cw); ui.label(dim("Scale"));
                ComboBox::from_id_salt("mode").width(cw).truncate().selected_text(mark(self.set.mode.map_or("Auto".into(), |m| m.name().into()))).show_ui(ui, |ui| { ui.selectable_value(&mut self.set.mode, None, "Auto (from the seed)"); for m in ALL_MODES { ui.selectable_value(&mut self.set.mode, Some(m), m.name()); } }) });
        });
        ui.add_space(4.0);
        ui.label(dim("Seed"));
        let mut go = false;
        ui.horizontal(|ui| {
            let r = ui.add_sized([w - 108.0, 30.0], TextEdit::singleline(&mut self.set.seed).hint_text("Any word, name or number").margin(Margin::symmetric(8, 6)));
            go |= r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if ui.add_sized([100.0, 30.0], Button::new("Randomize")).on_hover_text("Fill in a new random seed").clicked() { self.set.seed = random_seed() }
        });
        ui.add_space(6.0);
        let same = self.song.as_ref().map_or(false, |s| s.settings == self.set);
        go |= primary(ui, "Create song", !same, w).clicked();
        if ui.add_sized([w, 32.0], Button::new("Surprise me")).on_hover_text("New random seed, then create").clicked() { self.set.seed = random_seed(); go = true }
        if go && !same || go && self.set.seed.trim().is_empty() { self.create() }
        if same { ui.label(dim("This song is open. Change the seed or a setting for another one.").small()); }
        ui.checkbox(&mut self.keep, "Keep my instruments and mix").on_hover_text("New songs normally arrive with instruments chosen for them");
        if !self.recent.is_empty() {
            ui.add_space(6.0);
            ui.label(dim("Recent songs"));
            let mut pick = None;
            ScrollArea::vertical().id_salt("recent").auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for (s, t) in &self.recent {
                    let on = self.song.as_ref().map_or(false, |x| x.settings == *s);
                    let r = ui.add(Button::selectable(on, RichText::new(t)).truncate().min_size(vec2(ui.available_width(), 26.0)));
                    if r.on_hover_text(format!("{} · {} · {:.0} BPM\nSeed {}{}", GENRES[s.genre].name, FUNCTIONS[s.function].name, s.bpm, s.seed, if s.rolls.iter().any(|x| *x > 0) { "\nWith re-rolled modules" } else if !s.section_bpm.is_empty() { "\nWith tempos set by hand" } else { "" })).clicked() && !on { pick = Some((s.clone(), t.clone())) }
                }
            });
            if let Some((s, t)) = pick { self.set = s; self.file = None; self.build(true); self.title = t.clone(); if let Some(r) = self.recent.first_mut() { r.1 = t } }
        }
    }

    fn header(&mut self, ui: &mut Ui, song: &Arc<Song>) {
        ui.horizontal(|ui| {
            let bw = 250.0;
            ui.vertical(|ui| {
                ui.set_width(ui.available_width() - bw);
                ui.spacing_mut().item_spacing.y = 2.0;
                let r = ui.add(TextEdit::singleline(&mut self.title).font(FontId::new(26.0, bold())).frame(Frame::NONE).desired_width(f32::INFINITY).margin(Margin::ZERO).hint_text("Untitled")).on_hover_text("Click to rename");
                if r.changed() { if let Some(x) = self.recent.iter_mut().find(|x| x.0 == song.settings) { x.1 = self.title.clone() } }
                ui.add(Label::new(dim(format!("{}  ·  {}  ·  {}  ·  {} BPM  ·  {}  ·  seed {}", song.genre().name, song.function().name, song.key_name(), song.bpm_text(), song.meter.name(), song.settings.seed))).truncate());
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Open").on_hover_text("Open a project (Ctrl+O)").clicked() { self.ask = Some(Ask::Open) }
                if ui.button("Save as").clicked() { self.ask = Some(Ask::SaveAs) }
                if ui.button("Save").on_hover_text("Save this project (Ctrl+S)").clicked() { self.ask = Some(Ask::Save) }
            });
        });
    }

    fn transport(&mut self, ui: &mut Ui, song: &Arc<Song>) {
        ui.horizontal(|ui| {
            ui.set_height(38.0);
            if icon(ui, 34.0, false, "Back to the start (Home)", start_icon).clicked() { self.player.seek(0.0) }
            let on = self.player.playing();
            if icon(ui, 38.0, true, if on { "Pause (Space)" } else { "Play (Space)" }, if on { pause_icon } else { play_icon }).clicked() { self.toggle() }
            let l = self.player.looping();
            if icon(ui, 34.0, l, "Repeat", loop_icon).clicked() { self.player.set_looping(!l) }
            ui.add_space(6.0);
            let t = self.player.secs().min(song.duration_secs() - 0.001); let b = song.beat(t);
            ui.label(h(clock(t), 16.0)); ui.label(dim(format!("/ {}", clock(song.duration_secs()))));
            ui.add_space(8.0);
            let c = song.chord_at(b);
            ui.label(dim(format!("{}, bar {}", song.sections[song.section_at(b)].label, (b / song.bar_beats()) as usize + 1)));
            ui.label(h(c.chord.symbol(c.key), 15.0)).on_hover_text("The chord at the playhead");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut v = self.player.vol(); ui.spacing_mut().slider_width = 100.0;
                if ui.add(Slider::new(&mut v, 0.0..=1.0).show_value(false)).on_hover_text("Listening volume. Exports are not affected.").changed() { self.player.set_vol(v) }
                ui.label(dim("Volume"));
                ui.add_space(10.0);
                if let Some((s, f)) = self.engine.task() { let room = ui.available_width(); ui.add(ProgressBar::new(f).desired_width(110.0f32.min(room - 10.0)).desired_height(6.0).fill(ACCENT)).on_hover_text(&s); if room > 330.0 { ui.label(dim(s)); } }
                else if self.due.is_some() && ui.available_width() > 90.0 { ui.label(dim("Updating")); }
            });
        });
    }

    fn welcome(&mut self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.3);
            ui.label(h("Every seed is a different song", 28.0));
            ui.add_space(4.0);
            ui.label(dim("Choose a genre, what the song is for and a tempo on the left, then create it."));
            ui.label(dim("After that you can change the instruments, add lyrics for the singer, and export."));
            ui.add_space(14.0);
            if ui.button("Open a saved project").clicked() { self.ask = Some(Ask::Open) }
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.tick(&ctx); self.keys(&ctx);
        Panel::left("setup").exact_size(316.0).resizable(false).show_separator_line(false).frame(Frame::new().fill(PANEL).inner_margin(Margin::same(16))).show(ui, |ui| {
            if ui.available_height() < 690.0 { ScrollArea::vertical().show(ui, |ui| self.setup(ui)); } else { self.setup(ui) }
        });
        CentralPanel::default().frame(Frame::new().fill(BG).inner_margin(Margin { left: 20, right: 20, top: 16, bottom: 12 })).show(ui, |ui| {
            let Some(song) = self.song.clone() else { return self.welcome(ui) };
            self.header(ui, &song);
            ui.add_space(4.0);
            let hgt = (ui.available_height() * 0.27).clamp(130.0, 260.0);
            if let Some(t) = self.timeline.show(ui, &song, &self.score, self.player.secs(), hgt) { self.player.seek(t) }
            self.transport(ui, &song);
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                for (t, n) in [(Tab::Frame, "Song frame"), (Tab::Instruments, "Instruments"), (Tab::Vocals, "Vocals"), (Tab::Export, "Export")] {
                    let on = self.tab == t;
                    let r = ui.add(Button::new(RichText::new(n).font(FontId::new(15.0, bold())).color(if on { TEXT } else { DIM })).fill(Color32::TRANSPARENT).stroke(Stroke::NONE));
                    if on { ui.painter().line_segment([r.rect.left_bottom() + vec2(12.0, 0.0), r.rect.right_bottom() - vec2(12.0, 0.0)], Stroke::new(2.5, ACCENT)); }
                    if r.clicked() { self.tab = t }
                }
            });
            ui.add_space(4.0);
            match self.tab { Tab::Frame => self.frame_tab(ui, &song), Tab::Instruments => self.instruments_tab(ui, &song), Tab::Vocals => self.vocals_tab(ui, &song), Tab::Export => self.export_tab(ui, &song) }
        });
        if let Some((s, bad, t)) = self.toast.clone() {
            if t.elapsed() > Duration::from_secs(if bad { 12 } else { 4 }) { self.toast = None } else {
                let mut close = false;
                Area::new(Id::unique("toast")).anchor(Align2::RIGHT_BOTTOM, vec2(-20.0, -20.0)).order(Order::Foreground).show(&ctx, |ui| {
                    Frame::new().fill(FIELD).stroke(Stroke::new(1.0, if bad { WARN } else { LINE })).corner_radius(8).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| { ui.set_max_width(460.0); ui.horizontal(|ui| { ui.add(Label::new(s).wrap()); if bad { close = ui.button("Dismiss").clicked() } }) });
                });
                if close { self.toast = None }
                ctx.request_repaint_after(Duration::from_millis(500));
            }
        }
        if self.credits {
            Window::new(h("Credits and licences", 16.0)).id(Id::unique("credits")).open(&mut self.credits).collapsible(false).resizable(false).fixed_size([700.0, 480.0]).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(&ctx, |ui| {
                // Drawn line by line so that only the visible part is laid out.
                let lines: Vec<&str> = include_str!("../../THIRD_PARTY.txt").lines().collect();
                ScrollArea::both().auto_shrink([false, false]).show_rows(ui, 14.0, lines.len(), |ui, r| for l in &lines[r] { ui.add(Label::new(RichText::new(*l).monospace().size(11.5).color(DIM)).extend()); });
            });
        }
        self.dialogs(frame, &ctx);
    }
}

pub fn run() -> Result<(), String> {
    let open = std::env::args_os().skip(1).map(PathBuf::from).collect::<Vec<_>>();
    let start = |renderer: eframe::Renderer| {
        let mut vp = ViewportBuilder::default().with_title("MusicMaker").with_app_id("musicmaker").with_inner_size([1320.0, 860.0]).with_min_inner_size([1040.0, 660.0]).with_drag_and_drop(true);
        if let Ok(i) = eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icon.png")) { vp = vp.with_icon(Arc::new(i)) }
        let o = eframe::NativeOptions { viewport: vp, renderer, centered: true, ..Default::default() };
        let open = open.clone();
        eframe::run_native("MusicMaker", o, Box::new(move |cc| Ok(Box::new(App::new(cc, open)))))
    };
    // OpenGL starts fastest; machines without a usable driver fall back to Direct3D or Vulkan.
    start(eframe::Renderer::Glow).or_else(|a| start(eframe::Renderer::Wgpu).map_err(|b| format!("MusicMaker could not open a window.\n\nOpenGL: {a}\nDirect3D / Vulkan: {b}")))
}
