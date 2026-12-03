//! Thème sombre inspiré de Resolume Arena.

use egui::{vec2, Color32, CornerRadius, FontId, Stroke, TextStyle, Ui};

pub const BG: Color32 = Color32::from_rgb(20, 20, 20);
pub const PANEL: Color32 = Color32::from_rgb(30, 30, 30);
pub const HEADER: Color32 = Color32::from_rgb(42, 42, 42);
pub const WIDGET: Color32 = Color32::from_rgb(50, 50, 50);
pub const HOVER: Color32 = Color32::from_rgb(64, 64, 64);
pub const ACTIVE: Color32 = Color32::from_rgb(78, 78, 78);
pub const TEXT: Color32 = Color32::from_rgb(196, 196, 196);
pub const TEXT_DIM: Color32 = Color32::from_rgb(130, 130, 130);
pub const ACCENT: Color32 = Color32::from_rgb(64, 210, 195);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(28, 98, 92);

pub fn apply(ctx: &egui::Context) {
    ctx.style_mut(|s| {
        let v = &mut s.visuals;
        *v = egui::Visuals::dark();
        v.panel_fill = PANEL;
        v.window_fill = Color32::from_rgb(36, 36, 36);
        v.extreme_bg_color = BG;
        v.faint_bg_color = Color32::from_rgb(34, 34, 34);
        v.code_bg_color = BG;
        v.window_stroke = Stroke::new(1.0_f32, Color32::from_rgb(60, 60, 60));
        v.window_corner_radius = CornerRadius::same(3);
        v.menu_corner_radius = CornerRadius::same(3);
        v.override_text_color = None;
        v.selection.bg_fill = ACCENT_DIM;
        v.selection.stroke = Stroke::new(1.0_f32, ACCENT);
        v.hyperlink_color = ACCENT;
        v.slider_trailing_fill = true;

        let r = CornerRadius::same(2);
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = PANEL;
        w.noninteractive.weak_bg_fill = PANEL;
        w.noninteractive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(46, 46, 46));
        w.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
        w.noninteractive.corner_radius = r;
        w.inactive.bg_fill = WIDGET;
        w.inactive.weak_bg_fill = WIDGET;
        w.inactive.bg_stroke = Stroke::NONE;
        w.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
        w.inactive.corner_radius = r;
        w.hovered.bg_fill = HOVER;
        w.hovered.weak_bg_fill = HOVER;
        w.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(90, 90, 90));
        w.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
        w.hovered.corner_radius = r;
        w.active.bg_fill = ACTIVE;
        w.active.weak_bg_fill = ACTIVE;
        w.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
        w.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
        w.active.corner_radius = r;
        w.open = w.active;

        s.spacing.item_spacing = vec2(6.0, 5.0);
        s.spacing.button_padding = vec2(8.0, 3.0);
        s.spacing.interact_size.y = 20.0;
        s.spacing.slider_width = 140.0;
        s.text_styles.insert(TextStyle::Body, FontId::proportional(12.5));
        s.text_styles.insert(TextStyle::Button, FontId::proportional(12.5));
        s.text_styles.insert(TextStyle::Small, FontId::proportional(10.5));
        s.text_styles.insert(TextStyle::Heading, FontId::proportional(15.0));
        s.text_styles.insert(TextStyle::Monospace, FontId::monospace(12.0));
    });
}

/// Bandeau de titre de panneau, en majuscules, comme dans Resolume.
pub fn header(ui: &mut Ui, title: &str, right: impl FnOnce(&mut Ui)) {
    let h = 24.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, HEADER);
    ui.painter().text(
        rect.left_center() + vec2(8.0, 0.0),
        egui::Align2::LEFT_CENTER,
        title.to_uppercase(),
        FontId::proportional(11.0),
        TEXT,
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(6.0, 2.0)))
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    right(&mut child);
}

/// Bouton principal turquoise.
pub fn accent_button(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(text).color(Color32::BLACK).strong())
            .fill(ACCENT)
            .min_size(vec2(0.0, 26.0)),
    )
}

/// Petit bouton à bascule.
pub fn toggle(ui: &mut Ui, on: bool, text: &str) -> egui::Response {
    let t = if on { egui::RichText::new(text).color(Color32::BLACK) } else { egui::RichText::new(text) };
    ui.add(egui::Button::new(t).fill(if on { ACCENT } else { WIDGET }))
}
