//! The four tabs below the timeline.

use super::*;
use crate::audio::{import, instruments};
use crate::compose::{band, layer::{self, Layer, Part, Place}, Note, Role};
use crate::voice::{align::guide, effects::*, HARMONIES, SINGERS};

fn capital(s: &str) -> String { let mut c = s.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) }

/// Instrument chooser with a search field. Returns true when the choice changed.
fn choose(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, role: Role, inst: &mut String, find: &mut String, width: f32, fits: impl FnOnce() -> Vec<String>) -> bool {
    let mut pick = inst.clone();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let mut step = 0i32;
        if ui.add_sized([28.0, 28.0], Button::new("‹")).on_hover_text("Previous instrument").clicked() { step = -1 }
        let now = instruments::get(inst);
        let r = ComboBox::from_id_salt(id).width(width).truncate().close_behavior(PopupCloseBehavior::CloseOnClickOutside).height(460.0).selected_text(now.name.to_string()).show_ui(ui, |ui| {
            let f = ui.add(TextEdit::singleline(find).hint_text("Search").desired_width(f32::INFINITY));
            if ui.memory(|m| m.focused().is_none()) { f.request_focus() }
            let want = find.to_lowercase(); let mut cat = ""; let mut any = false;
            let best: Vec<_> = if want.is_empty() { fits().iter().take(8).map(|id| instruments::get(id)).collect() } else { vec![] };
            if !best.is_empty() { ui.label(dim("Suits this song").small()); }
            for x in &best { any = true; if ui.push_id("fit", |ui| ui.selectable_label(*inst == x.id, x.name.to_string())).inner.clicked() { pick = x.id.to_string(); ui.close() } }
            if !best.is_empty() { ui.separator(); }
            for x in instruments::for_role(role).iter().filter(|x| want.is_empty() || x.name.to_lowercase().contains(&want) || x.cat.to_lowercase().contains(&want)) {
                any = true;
                if x.cat != cat { if !cat.is_empty() { ui.add_space(6.0) } cat = x.cat; ui.label(dim(cat).small()); }
                if ui.selectable_label(*inst == x.id, x.name.to_string()).clicked() { pick = x.id.to_string(); find.clear(); ui.close() }
            }
            if !any { ui.label(dim("Nothing found")); }
        });
        if r.inner.is_none() && r.response.clicked() { find.clear() }
        if ui.add_sized([28.0, 28.0], Button::new("›")).on_hover_text("Next instrument").clicked() { step = 1 }
        if step != 0 { let list = instruments::for_role(role); let k = list.iter().position(|x| x.id == *inst).unwrap_or(0) as i32; pick = list[(k + step).rem_euclid(list.len() as i32) as usize].id.to_string() }
    });
    let new = pick != *inst; *inst = pick; new
}

/// Volume, pan, space and brightness. Returns a delay in milliseconds when something moved.
fn strip(ui: &mut Ui, c: &mut TrackCfg, bright: bool) -> Option<u64> {
    let mut wait = None;
    let mut s = |ui: &mut Ui, v: &mut f32, r: std::ops::RangeInclusive<f32>, reset: f32, tip: String, ms: u64| { let x = ui.add(Slider::new(v, r.clone()).show_value(false).trailing_fill(*r.start() == 0.0)).on_hover_text(tip + "\nDouble-click to reset"); if x.double_clicked() { *v = reset; wait = Some(ms) } else if x.changed() { wait = Some(ms) } };
    let t = format!("Volume {:+.1} dB", c.vol); s(ui, &mut c.vol, -24.0..=12.0, 0.0, t, 120);
    let t = if c.pan.abs() < 0.02 { "Pan: centre".into() } else { format!("Pan {:.0}% {}", c.pan.abs() * 100.0, if c.pan < 0.0 { "left" } else { "right" }) }; s(ui, &mut c.pan, -1.0..=1.0, 0.0, t, 120);
    let t = format!("Space {}", pct(c.space)); s(ui, &mut c.space, 0.0..=1.0, 0.5, t, 120);
    if bright { let t = format!("Brightness {}", pct(c.bright)); s(ui, &mut c.bright, 0.0..=1.0, 0.5, t, 350) } else { ui.label(""); }
    ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 4.0; if latch(ui, "M", &mut c.mute, WARN, "Mute") | latch(ui, "S", &mut c.solo, STEM[4], "Solo") { wait = Some(40) } });
    wait
}

/// Instruments for a role that suit the song and everything playing except strip `skip`, best first.
fn fits(song: &Song, role: Role, notes: &[Note], cfg: &[TrackCfg], skip: Option<usize>) -> Vec<String> {
    let at = |r: Role| ROLES.iter().position(|x| *x == r).unwrap();
    let playing: Vec<(usize, &str)> = cfg.iter().enumerate().filter(|(i, c)| Some(*i) != skip && !c.mute && (c.layer.is_some() || *i < 8 && !song.tracks[*i].is_empty())).map(|(i, c)| (c.layer.map_or(i, |l| at(l.part.role())), &*c.inst)).collect();
    band::rank(song, at(role), notes, &playing)
}
fn suggest(song: &Song, layer: &Layer, cfg: &[TrackCfg], skip: Option<usize>) -> String { fits(song, layer.part.role(), &layer::notes(song, layer), cfg, skip).swap_remove(0) }

const MODULE_COL: [usize; 7] = [8, 2, 6, 0, 5, 4, 3];

/// A row of choices for an effect.
fn pick<'a>(ui: &mut Ui, label: &str, now: &mut usize, of: impl Iterator<Item = (&'a str, &'a str)>) {
    ui.horizontal_wrapped(|ui| { cell(ui, label); ui.spacing_mut().item_spacing.x = 2.0; ui.spacing_mut().button_padding.x = 8.0; for (i, (n, d)) in of.enumerate() { let r = ui.selectable_value(now, i, n); if !d.is_empty() { r.on_hover_text(d); } } });
}
/// A slider for frequencies, even to the ear.
fn hertz(ui: &mut Ui, label: &str, hint: &str, v: &mut f32, lo: f32, hi: f32, reset: f32) {
    let mut x = v.log2(); if slider(ui, label, hint, &mut x, lo.log2()..=hi.log2(), reset.log2(), |x| { let f = 2f32.powf(x); if f < 1000.0 { format!("{f:.0} Hz") } else { format!("{:.1} kHz", f / 1000.0) } }) { *v = 2f32.powf(x) }
}

/// The vocal effects. Returns true when something changed.
fn effects_panel(ui: &mut Ui, song: &Song, e: &mut Effects) -> bool {
    let old = e.clone(); let looks = looks();
    ScrollArea::vertical().id_salt("effects").auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 5.0; ui.spacing_mut().interact_size.y = 24.0;
        let same = |a: &Effects, b: &Effects| Effects { place: Place::Everywhere, bypass: false, ..a.clone() } == *b;
        let put = |e: &mut Effects, i: usize| *e = Effects { place: e.place, bypass: false, ..looks[i].2.clone() };
        let now = looks.iter().position(|l| same(e, &l.2));
        ui.horizontal_wrapped(|ui| {
            cell(ui, "Preset");
            ComboBox::from_id_salt("looks").width(170.0).height(460.0).selected_text(now.map_or("Custom", |i| looks[i].0)).show_ui(ui, |ui| for (i, l) in looks.iter().enumerate() { if ui.selectable_label(now == Some(i), l.0).on_hover_text(l.1).clicked() { put(e, i) } });
            let u = usual(song.genre().name);
            if now != Some(u) && ui.button(format!("Try {}", looks[u].0)).on_hover_text(format!("Often heard in {}. {}", song.genre().name, looks[u].1)).clicked() { put(e, u) }
        });
        ui.horizontal(|ui| {
            cell(ui, "Where").on_hover_text("The parts of the song that get the effects");
            ComboBox::from_id_salt("fxplace").width(170.0).selected_text(e.place.name()).show_ui(ui, |ui| for p in Place::ALL { ui.selectable_value(&mut e.place, p, p.name()); });
            if e.count() > 0 { ui.checkbox(&mut e.bypass, "Bypass").on_hover_text("Hear the voice without effects, to compare"); }
        });
        ui.add_space(4.0);
        let head = |ui: &mut Ui, on: &mut bool, t: &str, d: &str| { ui.add_space(3.0); ui.horizontal(|ui| { ui.checkbox(on, h(t, 13.5)); if !*on { ui.add(Label::new(dim(d).size(12.5)).truncate()); } }); *on };
        let d = Effects::default(); let none = |n| (n, "");

        let (c, d1) = (&mut e.tune, &d.tune);
        if head(ui, &mut c.on, "Auto-tune", "Snaps the voice to the notes") {
            pick(ui, "Snap to", &mut c.notes, SNAP_TO.into_iter());
            slider(ui, "Speed", "How long the voice takes to reach a note. Instant is the hard, robotic sound; from about 50 ms it sounds natural", &mut c.speed, 0.0..=200.0, d1.speed, |x| if x < 1.0 { "Instant".into() } else { format!("{x:.0} ms") });
            slider(ui, "Strength", "How far the pitch is pulled to the note", &mut c.amount, 0.0..=1.0, d1.amount, pct);
            slider(ui, "Humanize", "Lets held notes keep their vibrato", &mut c.human, 0.0..=1.0, d1.human, pct);
        }
        let (c, d1) = (&mut e.vocoder, &d.vocoder);
        if head(ui, &mut c.on, "Vocoder", "A synthesizer speaks the words") {
            pick(ui, "Synthesizer", &mut c.kind, CARRIERS.into_iter());
            slider(ui, "Amount", "Voice to synthesizer", &mut c.amount, 0.0..=1.0, d1.amount, pct);
            slider(ui, "Clarity", "Real consonants on top, so the words stay clear", &mut c.clarity, 0.0..=1.0, d1.clarity, pct);
        }
        let (c, d1) = (&mut e.polish, &d.polish);
        if head(ui, &mut c.on, "Studio polish", "Even level, soft S sounds, warmth and air") {
            slider(ui, "Compression", "Evens out loud and quiet words", &mut c.compress, 0.0..=1.0, d1.compress, pct);
            slider(ui, "De-ess", "Softens sharp S sounds", &mut c.deess, 0.0..=1.0, d1.deess, pct);
            slider(ui, "Warmth", "More body", &mut c.warmth, 0.0..=1.0, d1.warmth, pct);
            slider(ui, "Air", "More shine", &mut c.air, 0.0..=1.0, d1.air, pct);
        }
        let (c, d1) = (&mut e.filter, &d.filter);
        if head(ui, &mut c.on, "Filter", "Telephone, radio or underwater") {
            hertz(ui, "Low cut", "Removes everything below", &mut c.low, 20.0, 2000.0, d1.low);
            hertz(ui, "High cut", "Removes everything above", &mut c.high, 500.0, 18000.0, d1.high);
            slider(ui, "Resonance", "Emphasis at the edges", &mut c.peak, 0.0..=1.0, d1.peak, pct);
        }
        let (c, d1) = (&mut e.drive, &d.drive);
        if head(ui, &mut c.on, "Distortion", "Warm, fuzzy or crushed") {
            pick(ui, "Type", &mut c.kind, DRIVES.into_iter());
            slider(ui, "Amount", "Clean to destroyed", &mut c.amount, 0.0..=1.0, d1.amount, pct);
        }
        let (c, d1) = (&mut e.motion, &d.motion);
        if head(ui, &mut c.on, "Movement", "Chorus, flanger, phaser or tape wobble") {
            pick(ui, "Type", &mut c.kind, MOTIONS.into_iter());
            slider(ui, "Speed", "Sweeps per second", &mut c.speed, 0.05..=5.0, d1.speed, |x| format!("{x:.2} Hz"));
            slider(ui, "Depth", "Subtle to extreme", &mut c.depth, 0.0..=1.0, d1.depth, pct);
        }
        let (c, d1) = (&mut e.gate, &d.gate);
        if head(ui, &mut c.on, "Rhythm gate", "Chops the voice in time") {
            pick(ui, "Pattern", &mut c.kind, GATES.into_iter().map(|g| none(g.0)));
            slider(ui, "Depth", "Gentle pulse to full stops", &mut c.depth, 0.0..=1.0, d1.depth, pct);
        }
        let (c, d1) = (&mut e.echo, &d.echo);
        if head(ui, &mut c.on, "Echo", "Repeats in time with the song") {
            pick(ui, "Timing", &mut c.kind, ECHOES.into_iter().map(|g| none(g.0)));
            slider(ui, "Amount", "Level of the echoes", &mut c.amount, 0.0..=1.0, d1.amount, pct);
            slider(ui, "Repeats", "How long they carry on", &mut c.repeats, 0.0..=1.0, d1.repeats, pct);
            ui.horizontal(|ui| { cell(ui, ""); ui.checkbox(&mut c.ends, "Only the last word of each line"); });
        }
        let (c, d1) = (&mut e.space, &d.space);
        if head(ui, &mut c.on, "Reverb", "From a small room to a cathedral") {
            pick(ui, "Space", &mut c.kind, SPACES.into_iter().map(|g| (g.0, if g.0 == "Reverse" { "Swells up before each word" } else { "" })));
            slider(ui, "Amount", "Close to far away", &mut c.amount, 0.0..=1.0, d1.amount, pct);
        }
    });
    *e != old
}

impl App {
    pub(super) fn frame_tab(&mut self, ui: &mut Ui, song: &Arc<Song>) {
        let mut roll = None;
        ScrollArea::vertical().id_salt("frame").auto_shrink([false, false]).show(ui, |ui| {
            self.tempo_card(ui, song);
            self.appeal_card(ui, song);
            ui.add_space(2.0);
            ui.label(dim("The formulas this seed selected, module by module. Re-roll one to replace that part and leave the others as they are."));
            let order: [&[usize]; 2] = [&[M_FORM, M_MELODY, M_BASS, M_ARRANGE], &[M_HARMONY, M_GROOVE, M_ACCOMP]];
            ui.columns(2, |cols| for (c, list) in order.into_iter().enumerate() {
                for &m in list {
                    let ui = &mut cols[c];
                    card().show(ui, |ui| ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover()); ui.painter().rect_filled(r, 3.0, STEM[MODULE_COL[m]]);
                            ui.label(h(MODULES[m], 15.5));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let n = song.settings.rolls[m];
                                if ui.button("Re-roll").on_hover_text(format!("Choose new {} formulas from the same seed", MODULES[m].to_lowercase())).clicked() { roll = Some(m) }
                                if n > 0 { ui.label(dim(format!("variation {}", n + 1)).small()); }
                            });
                        });
                        for f in song.formulas.iter().filter(|f| f.module == m) {
                            ui.add(Label::new(RichText::new(capital(&f.headline))).wrap());
                            if !f.detail.is_empty() { ui.add(Label::new(dim(&f.detail).size(13.0)).wrap()); }
                        }
                    }));
                }
            });
        });
        if let Some(m) = roll { self.reroll(m) }
    }

    /// Which rules of appealing music the song keeps, and what was measured.
    fn appeal_card(&mut self, ui: &mut Ui, song: &Arc<Song>) {
        if !self.appeal.as_ref().map_or(false, |a| Arc::ptr_eq(&a.0, song)) { self.appeal = Some((song.clone(), crate::compose::appeal::check(song))) }
        let v = &self.appeal.as_ref().unwrap().1;
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(h("Appeal check", 15.5));
                ui.label(format!("{} of {} rules kept", v.iter().filter(|c| c.pass).count(), v.len()));
                ui.label(dim("from research on what listeners enjoy. Hover over a rule for its reason.").size(13.0));
            });
            let per = ((ui.available_width() / 330.0) as usize).max(1);
            let w = ui.available_width() / per as f32;
            ui.spacing_mut().item_spacing = vec2(0.0, 5.0);
            // Read down the columns: the tune first, then hook, chords and groove.
            let rows = v.len().div_ceil(per);
            for r in 0..rows { ui.horizontal(|ui| for c in v.iter().skip(r).step_by(rows) {
                let (rect, resp) = ui.allocate_exact_size(vec2(w, 36.0), Sense::hover());
                let (o, p) = (rect.left_top() + vec2(2.0, 5.0), ui.painter());
                if c.pass { p.line(vec![o + vec2(0.0, 5.0), o + vec2(3.5, 9.0), o + vec2(10.5, 0.5)], Stroke::new(2.0, STEM[2])); }
                else { p.line_segment([o + vec2(1.0, 5.0), o + vec2(10.0, 5.0)], Stroke::new(2.0, WARN)); }
                let ui = &mut ui.new_child(UiBuilder::new().max_rect(rect.with_min_x(rect.left() + 20.0).with_max_x(rect.right() - 10.0)).layout(Layout::top_down(Align::LEFT)));
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add(Label::new(RichText::new(c.name).size(13.5)).truncate().selectable(false));
                ui.add(Label::new(dim(&c.found).size(12.0)).truncate().selectable(false));
                resp.on_hover_text(format!("{}.\n{}: {}", c.why, if c.pass { "Kept" } else { "Missed" }, c.found));
            }); }
        });
    }

    /// Tempo of every section, either from the seed or set by hand.
    fn tempo_card(&mut self, ui: &mut Ui, song: &Arc<Song>) {
        let mut st = self.pending.as_ref().map_or_else(|| song.settings.clone(), |p| p.0.clone());
        let before = st.clone();
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(h("Tempo by section", 15.5));
                ComboBox::from_id_salt("tempo2").width(170.0).selected_text(st.tempo.name()).show_ui(ui, |ui| for p in TempoPlan::ALL { ui.selectable_value(&mut st.tempo, p, p.name()).on_hover_text(p.blurb()); });
                ui.checkbox(&mut st.tempo_glide, "Glide between tempos").on_hover_text("Lean into the next tempo during the last bar of a section. Off: change on the downbeat.");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| if !st.section_bpm.is_empty() && ui.button("Reset all").on_hover_text("Go back to the tempos the seed chose").clicked() { st.section_bpm.clear() });
            });
            // Even tiles; wrapping would not know the size of a framed cell in advance.
            let per = (((ui.available_width() + 6.0) / 124.0) as usize).max(1);
            let w = (ui.available_width() + 6.0) / per as f32 - 6.0;
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            let all: Vec<(usize, &Section)> = song.sections.iter().enumerate().collect();
            for row in all.chunks(per) { ui.horizontal(|ui| for (i, s) in row {
                let hand = st.section_bpm.get(i).copied();
                let (rect, _) = ui.allocate_exact_size(vec2(w, 57.0), Sense::hover());
                ui.painter().rect_filled(rect, 6.0, if hand.is_some() { ACCENT.gamma_multiply(0.24) } else { BG.gamma_multiply(0.6) });
                let ui = &mut ui.new_child(UiBuilder::new().max_rect(rect.shrink2(vec2(8.0, 5.0))).layout(Layout::top_down(Align::LEFT)));
                ui.spacing_mut().item_spacing = vec2(3.0, 2.0);
                ui.add(Label::new(dim(&s.label).size(12.0)).truncate());
                ui.horizontal(|ui| {
                    let mut v = hand.unwrap_or(s.bpm); let room = w - 16.0 - if hand.is_some() { 27.0 } else { 0.0 };
                    if ui.add_sized([room, 24.0], DragValue::new(&mut v).range(tempo::MIN_BPM..=tempo::MAX_BPM).speed(0.4).max_decimals(0).suffix(" BPM")).on_hover_text("Drag, or click to type").changed() { st.section_bpm.insert(*i, v); }
                    if hand.is_some() && ui.add_sized([24.0, 24.0], Button::new("×")).on_hover_text("Use the tempo from the seed").clicked() { st.section_bpm.remove(i); }
                });
            }); }
        });
        if st != before {
            let same = st == song.settings;
            self.pending = if same { None } else { Some((st, Instant::now() + Duration::from_millis(450))) };
        }
    }

    pub(super) fn instruments_tab(&mut self, ui: &mut Ui, song: &Arc<Song>) {
        let mut wait = None;
        ScrollArea::vertical().id_salt("inst").auto_shrink([false, false]).show(ui, |ui| {
            let sl = ((ui.available_width() - 130.0 - 310.0 - 90.0 - 80.0) / 4.0).clamp(70.0, 170.0);
            Grid::new("mixer").num_columns(7).spacing([14.0, 8.0]).show(ui, |ui| {
                ui.label(""); ui.label(dim("Instrument")); ui.label(dim("Volume")); ui.label(dim("Pan")); ui.label(dim("Space")).on_hover_text("How much reverb and echo"); ui.label(dim("Brightness")); ui.label(""); ui.end_row();
                for i in 0..STEMS {
                    let empty = match i { 0..=7 => song.tracks[i].is_empty(), FX => song.fx.is_empty(), _ => self.score.lines.is_empty() };
                    let all = self.cfg.clone(); let c = &mut self.cfg[i];
                    ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover()); ui.painter().rect_filled(r, 3.0, STEM[i].gamma_multiply(if empty { 0.35 } else { 1.0 })); ui.label(if empty { dim(stem_name(i)) } else { RichText::new(stem_name(i)) }); });
                    if i < 8 { if choose(ui, ("inst", i), ROLES[i], &mut c.inst, &mut self.find, 210.0, || fits(song, ROLES[i], &song.tracks[i], &all, Some(i))) { wait = Some(120) } }
                    else if i == FX { ui.label(dim("Risers and impacts")); } else { ui.label(dim(if empty { "Add lyrics in the Vocals tab" } else { SINGERS[self.voice.singer].0 })); }
                    ui.spacing_mut().slider_width = sl;
                    wait = strip(ui, c, i < 8).or(wait);
                    ui.end_row();
                }
            });
            self.layers(ui, song, &mut wait);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.button("Use the suggested instruments").on_hover_text("Restore the instruments and mix chosen for this song").clicked() { let extra = self.cfg.split_off(STEMS); self.cfg = defaults(song); self.cfg.extend(extra); wait = Some(0) }
                if ui.button("Shuffle instruments").on_hover_text("Call another band that suits this song").clicked() {
                    let mut r = crate::rng::Rng::new(crate::rng::hash_str(&random_seed()));
                    for (c, id) in self.cfg.iter_mut().zip(band::pick(song, &mut r).1) { c.inst = id }
                    for i in STEMS..self.cfg.len() { let l = self.cfg[i].layer.unwrap(); let v = fits(song, l.part.role(), &layer::notes(song, &l), &self.cfg, Some(i)); let n = v.len().min(4); self.cfg[i].inst = v[r.below(n)].clone() }
                    wait = Some(0);
                }
            });
            ui.add_space(6.0);
            self.library(ui, song, &mut wait);
        });
        if let Some(ms) = wait { self.soon(ms) }
    }

    /// Parts added on top of the generated ones.
    fn layers(&mut self, ui: &mut Ui, song: &Arc<Song>, wait: &mut Option<u64>) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(h("Added instruments", 15.5));
            let full = self.cfg.len() >= STEMS + 16;
            if ui.add_enabled(!full, Button::new("Add an instrument")).on_hover_text("Put another part on top of this song").on_disabled_hover_text("Sixteen added parts is the limit").clicked() {
                let used: Vec<Part> = self.cfg.iter().filter_map(|c| c.layer.map(|l| l.part)).collect();
                let part = Part::ALL.into_iter().find(|p| !used.contains(p)).unwrap_or(Part::Harmony);
                self.add_layer(song, part, None); *wait = Some(0);
            }
            if self.cfg.len() == STEMS { ui.add(Label::new(dim("Extra parts that follow this song's chords and groove")).truncate()); }
        });
        let mut gone = None;
        for i in STEMS..self.cfg.len() {
            let all = self.cfg.clone(); let c = &mut self.cfg[i];
            let Some(mut l) = c.layer else { continue };
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    if choose(ui, ("layer", i), l.part.role(), &mut c.inst, &mut self.find, 190.0, || fits(song, l.part.role(), &layer::notes(song, &l), &all, Some(i))) { *wait = Some(120) }
                    ui.label(dim("plays"));
                    let mut part = l.part;
                    ComboBox::from_id_salt(("part", i)).width(200.0).selected_text(part.name()).show_ui(ui, |ui| for p in Part::ALL { ui.selectable_value(&mut part, p, p.name()).on_hover_text(p.blurb()); });
                    ComboBox::from_id_salt(("place", i)).width(150.0).selected_text(l.place.name()).show_ui(ui, |ui| for p in Place::ALL { ui.selectable_value(&mut l.place, p, p.name()); });
                    if part != l.part {
                        l.part = part;
                        if !instruments::for_role(part.role()).iter().any(|x| x.id == c.inst) { c.inst = suggest(song, &l, &all, Some(i)) }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Remove").clicked() { gone = Some(i) }
                        if matches!(l.part, Part::Ostinato | Part::Runs | Part::Stabs | Part::Beat | Part::Harmony | Part::Line) && ui.button("New pattern").on_hover_text("Generate this part again").clicked() { l.roll += 1 }
                    });
                });
                ui.horizontal(|ui| {
                    ui.spacing_mut().slider_width = ((ui.available_width() - 560.0) / 4.0).clamp(60.0, 130.0);
                    for (n, k) in [("Volume", 0), ("Pan", 1), ("Space", 2), ("Brightness", 3)] {
                        ui.label(dim(n).size(12.5));
                        let (v, r, d, ms) = match k { 0 => (&mut c.vol, -24.0..=12.0, 0.0, 120), 1 => (&mut c.pan, -1.0..=1.0, 0.0, 120), 2 => (&mut c.space, 0.0..=1.0, 0.5, 120), _ => (&mut c.bright, 0.0..=1.0, 0.5, 350) };
                        let x = ui.add(Slider::new(v, r).show_value(false).trailing_fill(k > 1)).on_hover_text("Double-click to reset");
                        if x.double_clicked() { *v = d; *wait = Some(ms) } else if x.changed() { *wait = Some(ms) }
                    }
                    if !matches!(l.part.role(), Role::Drums | Role::Perc) {
                        ui.label(dim("Octave").size(12.5));
                        ui.add(DragValue::new(&mut l.octave).range(-3..=3).speed(0.03).custom_formatter(|v, _| if v == 0.0 { "0".into() } else { format!("{v:+.0}") }));
                    }
                    if latch(ui, "M", &mut c.mute, WARN, "Mute") | latch(ui, "S", &mut c.solo, STEM[4], "Solo") { *wait = Some(40) }
                });
            });
            if c.layer != Some(l) { c.layer = Some(l); *wait = Some(150) }
        }
        if let Some(i) = gone { self.cfg.remove(i); *wait = Some(0) }
    }

    fn add_layer(&mut self, song: &Song, part: Part, inst: Option<String>) {
        let inst = inst.unwrap_or_else(|| suggest(song, &Layer { part, octave: 0, place: Place::Everywhere, roll: 0 }, &self.cfg, None));
        let n = self.cfg.len() - STEMS;
        self.cfg.push(TrackCfg { inst, pan: [0.3, -0.3, 0.5, -0.5][n % 4], layer: Some(Layer { part, octave: 0, place: Place::Everywhere, roll: 0 }), ..Default::default() });
    }

    /// Instrument files brought in by the user.
    fn library(&mut self, ui: &mut Ui, song: &Arc<Song>, wait: &mut Option<u64>) {
        ui.horizontal(|ui| {
            ui.label(h("My instruments", 15.5));
            let free = self.importing.is_none();
            if ui.add_enabled(free, Button::new("Add files")).on_hover_text("SoundFont (SF2, SF3), SFZ, or single WAV, FLAC and OGG samples").clicked() { self.ask = Some(Ask::AddFiles) }
            if ui.add_enabled(free, Button::new("Add a folder")).on_hover_text("A folder of samples becomes one instrument, or a drum kit when the files are named kick, snare and so on").clicked() { self.ask = Some(Ask::AddFolder) }
            if !free { ui.spinner(); ui.label(dim("Reading")); }
        });
        let files = import::files();
        let away = import::missing();
        if files.is_empty() && away.is_empty() { ui.label(dim("Add SoundFonts, SFZ instruments or your own samples and they appear in every instrument list. You can also drop files on this window.")); return }
        let all = import::all(); let mut gone = None; let mut add = None;
        let name = |ui: &mut Ui, t: RichText, f: &std::path::Path| { ui.allocate_ui_with_layout(vec2(280.0, 26.0), Layout::left_to_right(Align::Center), |ui| { ui.set_min_width(280.0); ui.add(Label::new(t).truncate()).on_hover_text(f.display().to_string()) }); };
        for (f, n) in &files {
            ui.horizontal(|ui| {
                let mine: Vec<&import::User> = all.iter().filter(|u| u.file == *f).collect();
                let title = if *n == 1 { mine[0].name.clone() } else { format!("{}, {n} instruments", f.file_stem().unwrap_or_default().to_string_lossy()) };
                name(ui, RichText::new(title), f);
                if *n == 1 { if ui.button("Add as a part").clicked() { add = Some(mine[0].clone()) } }
                else { ComboBox::from_id_salt(("addp", f)).width(180.0).height(420.0).selected_text("Add one as a part").show_ui(ui, |ui| for u in &mine { if ui.selectable_label(false, &u.name).clicked() { add = Some((*u).clone()) } }); }
                if ui.button("Forget").on_hover_text("Take it out of the lists. The file stays where it is.").clicked() { gone = Some(f.clone()) }
            });
        }
        for f in &away {
            ui.horizontal(|ui| {
                name(ui, dim(f.file_name().unwrap_or_default().to_string_lossy()), f);
                ui.label(RichText::new("Not found").color(WARN));
                if ui.button("Forget").on_hover_text("Stop looking for this file").clicked() { gone = Some(f.clone()) }
            });
        }
        if let Some(u) = add { if self.cfg.len() < STEMS + 16 { self.add_layer(song, if u.kit || u.shot { Part::Beat } else { Part::Harmony }, Some(u.id)); *wait = Some(0) } }
        if let Some(f) = gone {
            import::remove(&f); if let Err(e) = import::remember(Some(&f)) { self.fail(format!("The list could not be saved: {e}")) }
            if !heal(&mut self.cfg, song).is_empty() { *wait = Some(0) }
        }
    }

    pub(super) fn vocals_tab(&mut self, ui: &mut Ui, song: &Arc<Song>) {
        let mut wait = None;
        let hgt = ui.available_height();
        ui.columns(2, |c| {
            let ui = &mut c[0];
            ui.set_height(hgt);
            ui.horizontal(|ui| {
                ui.label(h("Lyrics", 15.5));
                if ui.checkbox(&mut self.vocals, "Sing them").changed() { wait = Some(0) }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.lyrics.trim().is_empty() {
                        if ui.button("Example").on_hover_text("Fill in sample lyrics to hear the singer").clicked() { self.lyrics = EXAMPLE.into(); wait = Some(0) }
                        if ui.button("Outline").on_hover_text("Insert headings that match this song").clicked() { self.lyrics = guide(song).iter().map(|g| format!("{}\n\n", g.0)).collect() }
                    }
                });
            });
            let g = guide(song);
            if g.is_empty() { ui.label(dim("This song form has no sung sections. Try the Performance function, or a longer length.")); }
            else { ui.add(Label::new(dim(g.iter().map(|(n, s, p, y)| format!("{n} {p} lines, about {y} syllables each{}", if *s > 1 { format!(", heard {s} times") } else { String::new() })).collect::<Vec<_>>().join("\n")).size(12.5)).halign(Align::LEFT).wrap()); }
            let notes: Vec<String> = if self.vocals { self.score.notes.clone() } else { vec![] };
            let foot = if notes.is_empty() { 0.0 } else { 18.0 * notes.len().min(3) as f32 + 10.0 };
            let left = (ui.available_height() - foot).max(80.0);
            ScrollArea::vertical().id_salt("lyr").max_height(left).auto_shrink([false, false]).show(ui, |ui| {
                let r = ui.add(TextEdit::multiline(&mut self.lyrics).desired_width(f32::INFINITY).min_size(vec2(0.0, left - 4.0)).margin(Margin::same(10)).hint_text("Type or paste lyrics, one sung line per row.\n\nPut [Verse], [Chorus], [Pre-chorus] or [Bridge] above each part, or leave a blank line between parts and they are matched to the song for you."));
                if r.changed() { wait = Some(900) }
            });
            for n in notes.iter().take(3) { ui.add(Label::new(RichText::new(n).size(12.5).color(WARN)).truncate()).on_hover_text(n); }

            let ui = &mut c[1];
            ui.horizontal(|ui| {
                let n = if self.effects.bypass { 0 } else { self.effects.count() };
                ui.selectable_value(&mut self.fx_open, false, "Voice").on_hover_text("Who sings, and how");
                ui.selectable_value(&mut self.fx_open, true, if n > 0 { format!("Effects ({n})") } else { "Effects".into() }).on_hover_text("Auto-tune, echo, reverb and more");
            });
            if self.fx_open { if effects_panel(ui, song, &mut self.effects) { wait = Some(300) } return }
            let old = self.voice.clone();
            ScrollArea::vertical().id_salt("voice").auto_shrink([false, false]).show(ui, |ui| {
                let d = self.preset.map_or(VoiceCfg::default(), |p| PRESETS[p].1.clone());
                let v = &mut self.voice;
                ui.spacing_mut().item_spacing.y = 5.0; ui.spacing_mut().interact_size.y = 24.0;
                ui.horizontal_wrapped(|ui| {
                    cell(ui, "Preset");
                    let name = self.preset.map_or("Custom", |p| PRESETS[p].0); let edited = self.preset.is_some() && *v != d;
                    ComboBox::from_id_salt("preset").width(170.0).selected_text(if edited { format!("{name} (edited)") } else { name.into() }).show_ui(ui, |ui| for (i, p) in PRESETS.iter().enumerate() { if ui.selectable_label(self.preset == Some(i), p.0).clicked() { *v = p.1.clone(); self.preset = Some(i) } });
                    if edited && ui.button("Reset").clicked() { *v = d.clone() }
                });
                ui.horizontal(|ui| { cell(ui, "Singer"); for (i, s) in SINGERS.iter().enumerate() { ui.selectable_value(&mut v.singer, i, s.0).on_hover_text(s.1); } });
                ui.horizontal(|ui| { cell(ui, "Register"); for (o, n) in [(-1, "Octave down"), (0, "Natural"), (1, "Octave up")] { ui.selectable_value(&mut v.octave, o, n); } });
                let head = |ui: &mut Ui, t: &str| { ui.add_space(4.0); ui.label(h(t, 13.5)); };
                head(ui, "Character");
                slider(ui, "Voice size", "Shape of the throat: left is larger and darker, right is smaller and younger", &mut v.formant, -5.0..=5.0, d.formant, |x| format!("{x:+.1} st"));
                slider(ui, "Breath", "Air in the tone, up to a whisper", &mut v.breath, 0.0..=1.0, d.breath, pct);
                slider(ui, "Brightness", "Dark and round to clear and present", &mut v.bright, 0.0..=1.0, d.bright, pct);
                slider(ui, "Power", "Gentle to belted", &mut v.power, 0.0..=1.0, d.power, pct);
                slider(ui, "Growl", "Roughness and grit", &mut v.growl, 0.0..=1.0, d.growl, pct);
                head(ui, "Pitch");
                slider(ui, "Pitch accuracy", "How closely the singer hits the notes. Auto-tune is under Effects", &mut v.tune, 0.0..=1.0, d.tune, pct);
                slider(ui, "Glide", "How far notes slide into each other", &mut v.glide, 0.0..=1.0, d.glide, pct);
                slider(ui, "Vibrato depth", "How wide the pitch wavers on held notes", &mut v.vib_depth, 0.0..=1.0, d.vib_depth, pct);
                slider(ui, "Vibrato speed", "Wavers per second", &mut v.vib_rate, 3.0..=8.0, d.vib_rate, |x| format!("{x:.1} Hz"));
                slider(ui, "Vibrato onset", "How long a note is held before vibrato begins", &mut v.vib_delay, 0.0..=1.0, d.vib_delay, |x| format!("{x:.2} s"));
                head(ui, "Delivery");
                slider(ui, "Diction", "Soft to crisp consonants", &mut v.diction, 0.0..=1.0, d.diction, pct);
                slider(ui, "Sustain", "Clipped words to connected phrases", &mut v.legato, 0.0..=1.0, d.legato, pct);
                head(ui, "Layers");
                slider(ui, "Double tracking", "Two extra takes panned left and right", &mut v.double, 0.0..=1.0, d.double, pct);
                slider(ui, "Harmony", "Backing harmony in the choruses", &mut v.harmony, 0.0..=1.0, d.harmony, pct);
                ui.horizontal(|ui| { cell(ui, "Harmony part"); ComboBox::from_id_salt("harm").width(190.0).selected_text(HARMONIES[v.harmony_kind]).show_ui(ui, |ui| for (i, n) in HARMONIES.iter().enumerate() { ui.selectable_value(&mut v.harmony_kind, i, *n); }); });
            });
            if self.voice != old { wait = Some(350) }
        });
        if let Some(ms) = wait { self.soon(ms) }
    }

    pub(super) fn export_tab(&mut self, ui: &mut Ui, song: &Arc<Song>) {
        ScrollArea::vertical().id_salt("export").auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(640.0);
            for (f, t, d) in [(Format::Mp4Video, "MP4 video", "The song with an animated visualiser, section map and sung lyrics, 1280 × 720"), (Format::Mp4Audio, "MP4 audio only", "The song alone in an MP4 file, for players and phones"), (Format::Ogg, "OGG", "Ogg Vorbis audio, a good fit for game engines")] {
                let on = self.format == f;
                let r = Frame::new().fill(CARD).stroke(Stroke::new(1.5, if on { ACCENT } else { Color32::TRANSPARENT })).corner_radius(8).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| { ui.set_width(ui.available_width()); ui.spacing_mut().item_spacing.y = 3.0; ui.label(h(t, 15.0)); ui.label(dim(d).size(13.0)); }).response.interact(Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                if r.clicked() { self.format = f }
            }
            ui.add_space(4.0);
            let secs = self.mix.as_ref().map_or(song.duration_secs(), |m| m.len() as f64 / crate::audio::SR as f64);
            ui.horizontal(|ui| {
                ui.label("Audio quality");
                for (k, n) in [(128, "Small"), (192, "Good"), (256, "High"), (320, "Best")] { ui.selectable_value(&mut self.kbps, k, n).on_hover_text(format!("{k} kbit/s")); }
                let mb = secs * (self.kbps as f64 + if self.format == Format::Mp4Video { 1300.0 } else { 0.0 }) / 8000.0;
                ui.label(dim(format!("{} long, about {:.0} MB", clock(secs), mb.max(1.0))));
            });
            if song.ending == Ending::Loop { ui.label(dim("This song is a seamless loop: the end leads straight back to the start.")); }
            if self.cfg.iter().any(|c| c.solo || c.mute) { ui.label(RichText::new("Some parts are muted or soloed. The export sounds the way it plays now.").color(WARN)); }
            ui.add_space(6.0);
            if let Some(j) = self.job.clone() {
                let f = f32::from_bits(j.frac.load(Relaxed));
                ui.horizontal(|ui| { ui.add(ProgressBar::new(f).desired_width(360.0).fill(ACCENT).text(format!("Exporting, {:.0}%", f * 100.0))); if ui.button("Cancel").clicked() { j.cancel.store(true, Relaxed) } });
            } else {
                let ready = self.mix.is_some() && !self.busy();
                ui.horizontal(|ui| { if primary(ui, if ready { "Export song" } else { "Waiting for the latest changes" }, ready, 220.0).clicked() { self.ask = Some(Ask::Export) } });
                if let Some(p) = self.exported.clone() {
                    ui.horizontal(|ui| { ui.add(Label::new(dim(format!("Saved to {}", p.display()))).truncate()); });
                    #[cfg(windows)]
                    if ui.button("Show in folder").clicked() { use std::os::windows::process::CommandExt; let _ = std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", p.display())).spawn(); }
                }
            }
        });
    }
}
