//! Light, calm look: white panels, thin grey dividers,
//! one configurable accent plus fixed status colours.

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle, Visuals};

use std::sync::atomic::{AtomicBool, Ordering};

static DARK: AtomicBool = AtomicBool::new(false);

/// Select the palette used by the colour functions below.
pub fn set_dark(dark: bool) {
    DARK.store(dark, Ordering::Relaxed);
}

pub fn is_dark() -> bool {
    DARK.load(Ordering::Relaxed)
}

fn pick(light: [u8; 3], dark: [u8; 3]) -> Color32 {
    let c = if is_dark() { dark } else { light };
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn bg() -> Color32 {
    pick([243, 245, 248], [9, 12, 16])
}
pub fn panel() -> Color32 {
    pick([255, 255, 255], [13, 17, 23])
}
pub fn panel_raised() -> Color32 {
    pick([236, 240, 245], [19, 25, 33])
}
pub fn field() -> Color32 {
    pick([255, 255, 255], [7, 10, 14])
}
pub fn line() -> Color32 {
    pick([210, 217, 227], [31, 41, 52])
}
pub fn text() -> Color32 {
    pick([38, 48, 62], [218, 226, 235])
}
pub fn text_strong() -> Color32 {
    pick([14, 22, 34], [236, 241, 246])
}
pub fn text_weak() -> Color32 {
    pick([96, 108, 124], [145, 158, 173])
}
/// Text/icons drawn on top of the accent colour (buttons, logo).
pub fn on_accent() -> Color32 {
    Color32::from_rgb(10, 24, 28)
}
pub fn ok() -> Color32 {
    pick([22, 150, 72], [74, 222, 128])
}
pub fn warn() -> Color32 {
    pick([190, 125, 0], [251, 191, 36])
}
pub fn err() -> Color32 {
    pick([205, 40, 40], [248, 113, 113])
}
pub fn hover_fill() -> Color32 {
    pick([226, 231, 239], [26, 34, 44])
}
pub fn hint() -> Color32 {
    pick([150, 160, 174], [70, 80, 92])
}
pub fn error_field() -> Color32 {
    pick([254, 236, 236], [30, 12, 14])
}
pub fn shadow() -> Color32 {
    Color32::from_black_alpha(if is_dark() { 120 } else { 40 })
}
/// Preview card colours.
pub fn card() -> Color32 {
    pick([236, 240, 245], [17, 21, 27])
}
pub fn card_avatar() -> Color32 {
    pick([196, 205, 217], [44, 54, 66])
}
pub fn card_inner() -> Color32 {
    pick([224, 230, 238], [11, 14, 18])
}
pub fn card_chip() -> Color32 {
    pick([210, 217, 227], [36, 44, 54])
}

pub fn accent_color(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

/// Accent at reduced opacity, for selection backgrounds.
pub fn accent_soft(accent: Color32) -> Color32 {
    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 38)
}

pub fn apply(ctx: &egui::Context, accent: Color32) {
    let mut v = if is_dark() {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.panel_fill = panel();
    v.window_fill = panel();
    v.extreme_bg_color = field();
    v.faint_bg_color = panel_raised();
    v.window_stroke = Stroke::new(1.0, line());
    v.window_corner_radius = CornerRadius::same(6);
    v.menu_corner_radius = CornerRadius::same(4);
    v.override_text_color = Some(text());
    v.hyperlink_color = accent;
    v.selection.bg_fill = accent_soft(accent);
    v.selection.stroke = Stroke::new(1.0, accent);
    v.text_edit_bg_color = Some(field());
    v.error_fg_color = err();
    v.warn_fg_color = warn();

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = panel();
    w.noninteractive.bg_stroke = Stroke::new(1.0, line());
    w.noninteractive.fg_stroke = Stroke::new(1.0, text());
    w.inactive.bg_fill = panel_raised();
    w.inactive.weak_bg_fill = panel_raised();
    w.inactive.bg_stroke = Stroke::new(1.0, line());
    w.inactive.fg_stroke = Stroke::new(1.0, text());
    w.hovered.bg_fill = hover_fill();
    w.hovered.weak_bg_fill = hover_fill();
    w.hovered.bg_stroke = Stroke::new(1.0, accent);
    w.hovered.fg_stroke = Stroke::new(1.0, text_strong());
    w.active.bg_fill = accent_soft(accent);
    w.active.weak_bg_fill = accent_soft(accent);
    w.active.bg_stroke = Stroke::new(1.0, accent);
    w.active.fg_stroke = Stroke::new(1.0, text_strong());
    w.open = w.hovered;
    for wv in [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
    ] {
        wv.corner_radius = CornerRadius::same(5);
    }

    ctx.set_visuals(v);
    ctx.global_style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 7.0);
        style.spacing.button_padding = egui::vec2(12.0, 5.0);
        style.spacing.interact_size.y = 28.0;
        style.spacing.window_margin = egui::Margin::same(12);
        style.text_styles = [
            (
                TextStyle::Small,
                FontId::new(12.0, FontFamily::Proportional),
            ),
            (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
            (
                TextStyle::Button,
                FontId::new(14.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Heading,
                FontId::new(16.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Monospace,
                FontId::new(13.0, FontFamily::Monospace),
            ),
        ]
        .into();
    });
}

/// Small uppercase section caption with a hairline under it.
pub fn section(ui: &mut egui::Ui, title: &str, accent: Color32) {
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(3.0, 12.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, 1.0, accent);
        ui.label(
            egui::RichText::new(title)
                .size(12.0)
                .color(text_weak())
                .strong(),
        );
    });
    ui.separator();
}

/// Rounded status pill with a coloured dot.
pub fn pill(ui: &mut egui::Ui, color: Color32, text: &str) -> egui::Response {
    egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(
            color.r(),
            color.g(),
            color.b(),
            24,
        ))
        .stroke(Stroke::new(
            1.0,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 90),
        ))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                ui.painter().circle_filled(rect.center(), 3.5, color);
                ui.label(egui::RichText::new(text).size(12.0).color(color));
            });
        })
        .response
}
