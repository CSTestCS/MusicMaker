//! Colours, fonts and small shared widgets.

use eframe::egui::{self, *};

pub const BG: Color32 = Color32::from_rgb(0x14, 0x16, 0x1c);
pub const PANEL: Color32 = Color32::from_rgb(0x1b, 0x1e, 0x26);
pub const CARD: Color32 = Color32::from_rgb(0x22, 0x26, 0x30);
pub const FIELD: Color32 = Color32::from_rgb(0x2b, 0x30, 0x3c);
pub const LINE: Color32 = Color32::from_rgb(0x33, 0x39, 0x46);
pub const TEXT: Color32 = Color32::from_rgb(0xe9, 0xea, 0xee);
pub const DIM: Color32 = Color32::from_rgb(0xa3, 0xa9, 0xb8);
pub const ACCENT: Color32 = Color32::from_rgb(0xff, 0x92, 0x5c);
pub const INK: Color32 = Color32::from_rgb(0x24, 0x12, 0x08);
pub const WARN: Color32 = Color32::from_rgb(0xf3, 0xc3, 0x5b);

/// Stem colours: lead, counter, chords, pad, arp, bass, drums, percussion, transitions, vocals.
pub const STEM: [Color32; 10] = [
    Color32::from_rgb(0xff, 0x92, 0x5c), Color32::from_rgb(0xf2, 0xc1, 0x4e), Color32::from_rgb(0x6c, 0xb8, 0xff), Color32::from_rgb(0x8b, 0x8d, 0xf0), Color32::from_rgb(0x4f, 0xd1, 0xc5),
    Color32::from_rgb(0x7c, 0xcf, 0x72), Color32::from_rgb(0xc4, 0xc9, 0xd6), Color32::from_rgb(0x98, 0xa1, 0xb3), Color32::from_rgb(0xb0, 0x8a, 0x6e), Color32::from_rgb(0xff, 0x7a, 0xb0),
];

pub fn bold() -> FontFamily { FontFamily::Name("bold".into()) }
pub fn h(s: impl Into<String>, size: f32) -> RichText { RichText::new(s).font(FontId::new(size, bold())).color(TEXT) }
pub fn dim(s: impl Into<String>) -> RichText { RichText::new(s).color(DIM) }

pub fn install(ctx: &egui::Context) {
    let mut f = FontDefinitions::default();
    f.font_data.insert("inter".into(), std::sync::Arc::new(FontData::from_static(include_bytes!("../../assets/fonts/Inter-Regular.otf"))));
    f.font_data.insert("inter-sb".into(), std::sync::Arc::new(FontData::from_static(crate::export::video::FONT)));
    f.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "inter".into());
    let mut b = vec!["inter-sb".to_string()]; b.extend(f.families[&FontFamily::Proportional].iter().skip(1).cloned());
    f.families.insert(bold(), b);
    ctx.set_fonts(f);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.text_styles.insert(TextStyle::Body, FontId::proportional(14.0));
        s.text_styles.insert(TextStyle::Button, FontId::proportional(14.0));
        s.text_styles.insert(TextStyle::Small, FontId::proportional(12.0));
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.button_padding = vec2(12.0, 6.0);
        s.spacing.interact_size.y = 28.0;
        s.spacing.slider_width = 120.0;
        s.spacing.slider_rail_height = 5.0;
        s.spacing.combo_height = 420.0;
        s.interaction.tooltip_delay = 0.4;
        let v = &mut s.visuals;
        v.dark_mode = true;
        v.panel_fill = BG; v.window_fill = CARD; v.extreme_bg_color = FIELD; v.faint_bg_color = CARD;
        v.override_text_color = Some(TEXT);
        v.selection.bg_fill = ACCENT.gamma_multiply(0.45); v.selection.stroke = Stroke::new(1.0, TEXT);
        v.slider_trailing_fill = true;
        v.window_stroke = Stroke::new(1.0, LINE);
        let r = CornerRadius::same(6);
        for (w, fill, line) in [(&mut v.widgets.inactive, FIELD, Color32::TRANSPARENT), (&mut v.widgets.hovered, LINE, DIM.gamma_multiply(0.6)), (&mut v.widgets.active, LINE, ACCENT), (&mut v.widgets.open, LINE, Color32::TRANSPARENT)] {
            w.bg_fill = fill; w.weak_bg_fill = fill; w.bg_stroke = Stroke::new(1.0, line); w.corner_radius = r; w.fg_stroke = Stroke::new(1.5, TEXT); w.expansion = 0.0;
        }
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        v.widgets.noninteractive.corner_radius = r;
    });
}

pub fn card() -> Frame { Frame::new().fill(CARD).corner_radius(8).inner_margin(Margin::same(14)) }

pub fn primary(ui: &mut Ui, text: &str, enabled: bool, width: f32) -> Response {
    let b = Button::new(RichText::new(text).font(FontId::new(15.0, bold())).color(if enabled { INK } else { DIM })).fill(if enabled { ACCENT } else { FIELD }).min_size(vec2(width, 38.0));
    ui.add_enabled_ui(enabled, |ui| ui.add_sized([width, 38.0], b)).inner
}

/// A fixed-width row label.
pub fn cell(ui: &mut Ui, label: &str) -> Response { ui.allocate_ui_with_layout(vec2(112.0, 20.0), Layout::left_to_right(Align::Center), |ui| { ui.set_min_width(112.0); ui.label(label) }).inner }

/// A labelled slider filling the available width, with the value at its right.
pub fn slider(ui: &mut Ui, label: &str, hint: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, reset: f32, fmt: impl Fn(f32) -> String) -> bool {
    let w = ui.available_width();
    let r = ui.horizontal(|ui| {
        cell(ui, label).on_hover_text(hint);
        ui.spacing_mut().slider_width = (w - 112.0 - 76.0).max(60.0);
        let r = ui.add(Slider::new(v, range.clone()).show_value(false).trailing_fill(*range.start() >= 0.0)).on_hover_text(format!("{hint}\nDouble-click to reset"));
        ui.label(dim(fmt(*v)));
        r
    }).inner;
    if r.double_clicked() { *v = reset; return true }
    r.changed()
}
pub fn pct(v: f32) -> String { format!("{:.0}%", v * 100.0) }

/// A square button with a painted icon.
pub fn icon(ui: &mut Ui, size: f32, on: bool, tip: &str, paint: impl FnOnce(&Painter, Rect, Color32)) -> Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let fill = if on { ACCENT } else if resp.hovered() { LINE } else { FIELD };
    ui.painter().rect_filled(r, 6.0, fill);
    if resp.has_focus() { ui.painter().rect_stroke(r, 6.0, Stroke::new(1.5, TEXT), StrokeKind::Outside); }
    paint(ui.painter(), r.shrink(size * 0.3), if on { INK } else { TEXT });
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, tip));
    resp.on_hover_text(tip)
}
pub fn play_icon(p: &Painter, r: Rect, c: Color32) { p.add(Shape::convex_polygon(vec![r.left_top() + vec2(r.width() * 0.12, 0.0), r.right_center(), r.left_bottom() + vec2(r.width() * 0.12, 0.0)], c, Stroke::NONE)); }
pub fn pause_icon(p: &Painter, r: Rect, c: Color32) { let w = r.width() * 0.3; p.rect_filled(Rect::from_min_size(r.min, vec2(w, r.height())), 1.0, c); p.rect_filled(Rect::from_min_size(pos2(r.right() - w, r.top()), vec2(w, r.height())), 1.0, c); }
pub fn start_icon(p: &Painter, r: Rect, c: Color32) { p.rect_filled(Rect::from_min_size(r.min, vec2(r.width() * 0.2, r.height())), 1.0, c); p.add(Shape::convex_polygon(vec![r.right_top(), r.right_bottom(), pos2(r.left() + r.width() * 0.3, r.center().y)], c, Stroke::NONE)); }
pub fn loop_icon(p: &Painter, r: Rect, c: Color32) {
    let s = Stroke::new(2.0, c); let q = r.shrink2(vec2(0.0, r.height() * 0.14));
    p.rect_stroke(q, q.height() * 0.5, s, StrokeKind::Middle);
    let t = pos2(q.center().x + 3.0, q.top()); p.add(Shape::convex_polygon(vec![t + vec2(-4.0, -4.5), t + vec2(-4.0, 4.5), t + vec2(3.0, 0.0)], c, Stroke::NONE));
}
/// A small latching letter button, for mute and solo.
pub fn latch(ui: &mut Ui, t: &str, on: &mut bool, col: Color32, tip: &str) -> bool {
    let r = ui.add(Button::new(RichText::new(t).font(FontId::new(12.5, bold())).color(if *on { INK } else { DIM })).fill(if *on { col } else { FIELD }).min_size(vec2(28.0, 26.0))).on_hover_text(tip);
    if r.clicked() { *on = !*on; true } else { false }
}
pub fn clock(s: f64) -> String { format!("{}:{:02}", s as u32 / 60, s as u32 % 60) }
