//! Song overview: sections by energy, every note coloured by part, and the playhead.

use super::theme::*;
use crate::compose::Song;
use crate::voice::align::Score;
use eframe::egui::{self, *};
use std::sync::Arc;

#[derive(Default)]
pub struct Timeline { key: Option<(usize, usize, Rect)>, mesh: Arc<Mesh> }

const HEAD: f32 = 52.0;

fn notes(song: &Song, score: &Score, area: Rect) -> Mesh {
    let mut m = Mesh::default();
    let total = song.total_beats as f32;
    let x = |b: f64| area.left() + b as f32 / total * area.width();
    // Melodic parts share a pitch axis; drums sit in a strip below it.
    let strip = area.height() * 0.2; let top = area.height() - strip - 8.0;
    let all = || song.tracks[..6].iter().flatten().map(|n| n.pitch).chain(score.lines.iter().flatten().map(|n| n.pitch));
    let (lo, hi) = (all().min().unwrap_or(36), all().max().unwrap_or(84)); let hi = hi.max(lo + 12);
    let y = |p: i32| area.top() + 4.0 + (hi - p) as f32 / (hi - lo) as f32 * (top - 6.0);
    let mut bar = |a: f32, b: f32, y: f32, h: f32, c: Color32| m.add_colored_rect(Rect::from_min_max(pos2(a, y), pos2(b.max(a + 1.0), y + h)), c);
    for i in [3, 2, 4, 5, 1, 0] {
        let c = STEM[i].gamma_multiply(match i { 3 => 0.28, 2 => 0.5, 4 => 0.55, 0 => 1.0, _ => 0.8 });
        for n in &song.tracks[i] {
            if i == 0 && score.ranges.iter().any(|(a, b)| n.start >= *a - 0.01 && n.start < *b) { continue }
            bar(x(n.start), x(n.start + n.dur) - 0.5, y(n.pitch), if i == 0 { 3.0 } else { 2.0 }, c)
        }
    }
    for (k, s) in score.lines.iter().flatten().enumerate() { let _ = k; bar(x(s.start), x(s.start + s.dur) - 0.5, y(s.pitch), 3.5, STEM[9]) }
    for i in [7usize, 6] {
        for n in &song.tracks[i] {
            let row = if i == 7 { 3.0 } else { match n.pitch { 35 | 36 | 41 | 43 | 45 | 47 | 48 | 50 => 2.0, 37..=40 => 1.0, _ => 0.0 } };
            bar(x(n.start), x(n.start) + 1.5, area.bottom() - strip + row * strip / 4.0, strip / 4.0 - 2.0, STEM[i].gamma_multiply(0.25 + 0.6 * n.vel.min(1.0)))
        }
    }
    m
}

/// "Pre-chorus 2" becomes "Pre 2" where space is tight.
fn short(l: &str) -> String {
    let (w, n) = match l.rsplit_once(' ') { Some((w, n)) if n.chars().all(|c| c.is_ascii_digit()) => (w, n), _ => (l, "") };
    let w = w.split('-').next().unwrap_or(w); let w: String = w.chars().take(5).collect();
    format!("{w} {n}").trim_end().to_string()
}

impl Timeline {
    /// Draws the overview; returns a position in seconds when the user clicks or drags.
    pub fn show(&mut self, ui: &mut Ui, song: &Arc<Song>, score: &Arc<Score>, at: f64, height: f32) -> Option<f64> {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 8.0, CARD);
        let total = song.total_beats; let bar = song.bar_beats();
        let area = Rect::from_min_max(rect.min + vec2(0.0, HEAD), rect.max - vec2(0.0, 6.0));
        // Laid out in bars, so the grid stays even through tempo changes.
        let x = |b: f64| rect.left() + (b / total) as f32 * rect.width();
        let cur = song.section_at(song.beat(at)); let moving = song.tempo.changes();
        for (i, s) in song.sections.iter().enumerate() {
            let (a, b) = (x(s.start_bar as f64 * bar), x((s.start_bar + s.bars) as f64 * bar));
            let on = i == cur;
            let r = Rect::from_min_max(pos2(a + 1.0, rect.top()), pos2(b - 1.0, rect.bottom()));
            p.rect_filled(r, 0.0, ACCENT.gamma_multiply(0.02 + 0.07 * s.energy + if on { 0.06 } else { 0.0 }));
            let e = Rect::from_min_max(pos2(r.left(), rect.top() + HEAD - 6.0 - 4.0 * s.energy), pos2(r.right(), rect.top() + HEAD - 4.0));
            p.rect_filled(e, 1.0, ACCENT.gamma_multiply(0.25 + 0.7 * s.energy));
            let g = p.layout_no_wrap(s.label.clone(), FontId::new(12.5, bold()), if on { TEXT } else { DIM });
            if g.size().x + 10.0 < r.width() { p.galley(pos2(r.left() + 7.0, rect.top() + 9.0), g, DIM); }
            else {
                let g = p.layout_no_wrap(short(&s.label), FontId::new(12.0, bold()), if on { TEXT } else { DIM });
                if g.size().x + 6.0 < r.width() { p.galley(pos2(r.left() + 5.0, rect.top() + 9.0), g, DIM); }
            }
            if moving {
                let g = p.layout_no_wrap(format!("{:.0} BPM", s.bpm), FontId::proportional(10.5), DIM);
                let g = if g.size().x + 10.0 < r.width() { g } else { p.layout_no_wrap(format!("{:.0}", s.bpm), FontId::proportional(10.5), DIM) };
                if g.size().x + 6.0 < r.width() { p.galley(pos2(r.left() + 6.0, rect.top() + 24.0), g, DIM); }
            }
        }
        let key = (Arc::as_ptr(song) as usize, Arc::as_ptr(score) as usize, area);
        if self.key != Some(key) { self.key = Some(key); self.mesh = Arc::new(notes(song, score, area)) }
        p.add(Shape::Mesh(self.mesh.clone()));
        let px = x(song.beat(at).min(total));
        p.line_segment([pos2(px, rect.top()), pos2(px, rect.bottom())], Stroke::new(2.0, TEXT));
        let hover = ui.input(|i| i.pointer.hover_pos()).filter(|_| resp.hovered());
        let beat = |q: Pos2| ((q.x - rect.left()) / rect.width()).clamp(0.0, 0.9999) as f64 * total;
        if let Some(q) = hover {
            p.line_segment([pos2(q.x, rect.top()), pos2(q.x, rect.bottom())], Stroke::new(1.0, DIM.gamma_multiply(0.6)));
            let b = beat(q); let s = &song.sections[song.section_at(b)]; let c = song.chord_at(b);
            resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text_at_pointer(format!("{}  ·  bar {}  ·  {}\n{} bars, energy {:.0}%, {:.0} BPM\nChord {}", s.label, (b / bar) as usize + 1, clock(song.secs(b)), s.bars, s.energy * 100.0, song.tempo.bpm(b), c.chord.symbol(c.key)));
        }
        if resp.clicked() || resp.dragged() { resp.interact_pointer_pos().map(|q| song.secs(beat(q))) } else { None }
    }
}
