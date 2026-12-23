//! The four tabs below the timeline.

use super::*;
use crate::audio::instruments;
use crate::voice::{align::guide, HARMONIES, SINGERS};

fn capital(s: &str) -> String { let mut c = s.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) }

const MODULE_COL: [usize; 7] = [8, 2, 6, 0, 5, 4, 3];

impl App {
    pub(super) fn frame_tab(&mut self, ui: &mut Ui, song: &Arc<Song>) {
        let mut roll = None;
        ScrollArea::vertical().id_salt("frame").auto_shrink([false, false]).show(ui, |ui| {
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

    pub(super) fn instruments_tab(&mut self, ui: &mut Ui, song: &Arc<Song>) {
        let mut wait = None;
        ScrollArea::vertical().id_salt("inst").auto_shrink([false, false]).show(ui, |ui| {
            let sl = ((ui.available_width() - 130.0 - 310.0 - 90.0 - 80.0) / 4.0).clamp(70.0, 170.0);
            Grid::new("mixer").num_columns(7).spacing([14.0, 8.0]).show(ui, |ui| {
                ui.label(""); ui.label(dim("Instrument")); ui.label(dim("Volume")); ui.label(dim("Pan")); ui.label(dim("Space")).on_hover_text("How much reverb and echo"); ui.label(dim("Brightness")); ui.label(""); ui.end_row();
                for i in 0..STEMS {
                    let empty = match i { 0..=7 => song.tracks[i].is_empty(), FX => song.fx.is_empty(), _ => self.score.lines.is_empty() };
                    let c = &mut self.cfg[i];
                    ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover()); ui.painter().rect_filled(r, 3.0, STEM[i].gamma_multiply(if empty { 0.35 } else { 1.0 })); ui.label(if empty { dim(stem_name(i)) } else { RichText::new(stem_name(i)) }); });
                    if i < 8 {
                        let list = instruments::for_role(ROLES[i]);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let mut step = 0i32;
                            if ui.add_sized([28.0, 28.0], Button::new("‹")).on_hover_text("Previous instrument").clicked() { step = -1 }
                            let mut pick = c.inst.clone();
                            ComboBox::from_id_salt(("inst", i)).width(210.0).selected_text(instruments::get(&c.inst).name).show_ui(ui, |ui| {
                                let mut cat = "";
                                for x in &list { if x.cat != cat { if !cat.is_empty() { ui.add_space(6.0) } cat = x.cat; ui.label(dim(cat).small()); } ui.selectable_value(&mut pick, x.id.to_string(), x.name); }
                            });
                            if ui.add_sized([28.0, 28.0], Button::new("›")).on_hover_text("Next instrument").clicked() { step = 1 }
                            if step != 0 { let k = list.iter().position(|x| x.id == c.inst).unwrap_or(0) as i32; pick = list[(k + step).rem_euclid(list.len() as i32) as usize].id.to_string() }
                            if pick != c.inst { c.inst = pick; wait = Some(120) }
                        });
                    } else if i == FX { ui.label(dim("Risers and impacts")); } else { ui.label(dim(if empty { "Add lyrics in the Vocals tab" } else { SINGERS[self.voice.singer].0 })); }
                    ui.spacing_mut().slider_width = sl;
                    let mut s = |ui: &mut Ui, v: &mut f32, r: std::ops::RangeInclusive<f32>, reset: f32, tip: String, ms: u64| { let x = ui.add(Slider::new(v, r.clone()).show_value(false).trailing_fill(*r.start() == 0.0)).on_hover_text(tip + "\nDouble-click to reset"); if x.double_clicked() { *v = reset; wait = Some(ms) } else if x.changed() { wait = Some(ms) } };
                    let t = format!("{:+.1} dB", c.vol); s(ui, &mut c.vol, -24.0..=12.0, 0.0, t, 120);
                    let t = if c.pan.abs() < 0.02 { "Centre".into() } else { format!("{:.0}% {}", c.pan.abs() * 100.0, if c.pan < 0.0 { "left" } else { "right" }) }; s(ui, &mut c.pan, -1.0..=1.0, 0.0, t, 120);
                    let t = pct(c.space); s(ui, &mut c.space, 0.0..=1.0, 0.5, t, 120);
                    if i < 8 { let t = pct(c.bright); s(ui, &mut c.bright, 0.0..=1.0, 0.5, t, 350) } else { ui.label(""); }
                    ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 4.0; if latch(ui, "M", &mut c.mute, WARN, "Mute") | latch(ui, "S", &mut c.solo, STEM[4], "Solo") { wait = Some(40) } });
                    ui.end_row();
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.button("Use the suggested instruments").on_hover_text("Restore the instruments and mix chosen for this song").clicked() { self.cfg = defaults(song); wait = Some(0) }
                if ui.button("Shuffle instruments").on_hover_text("Pick another set that suits this genre").clicked() {
                    let mut r = crate::rng::Rng::new(crate::rng::hash_str(&random_seed()));
                    for i in 0..8 { let l = song.genre().inst[i]; if !l.is_empty() { self.cfg[i].inst = r.pick(l).to_string() } }
                    wait = Some(0);
                }
            });
        });
        if let Some(ms) = wait { self.soon(ms) }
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
            let old = self.voice.clone();
            ScrollArea::vertical().id_salt("voice").auto_shrink([false, false]).show(ui, |ui| {
                let d = self.preset.map_or(VoiceCfg::default(), |p| PRESETS[p].1.clone());
                let v = &mut self.voice;
                ui.spacing_mut().item_spacing.y = 5.0; ui.spacing_mut().interact_size.y = 24.0;
                ui.horizontal_wrapped(|ui| {
                    ui.label(h("Voice", 15.5));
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
                slider(ui, "Pitch correction", "Loose and human to hard-tuned", &mut v.tune, 0.0..=1.0, d.tune, pct);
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
