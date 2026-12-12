//! Light, calm look: white panels, thin grey dividers,
//! one configurable accent plus fixed status colours.

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle, Visuals};

pub const BG: Color32 = Color32::from_rgb(243, 245, 248);
pub const PANEL: Color32 = Color32::from_rgb(255, 255, 255);
pub const PANEL_RAISED: Color32 = Color32::from_rgb(236, 240, 245);
pub const FIELD: Color32 = Color32::from_rgb(255, 255, 255);
pub const LINE: Color32 = Color32::from_rgb(210, 217, 227);
pub const TEXT: Color32 = Color32::from_rgb(38, 48, 62);
pub const TEXT_STRONG: Color32 = Color32::from_rgb(14, 22, 34);
pub const TEXT_WEAK: Color32 = Color32::from_rgb(96, 108, 124);
/// Text/icons drawn on top of the accent colour (buttons, logo).
pub const ON_ACCENT: Color32 = Color32::from_rgb(10, 24, 28);
pub const OK: Color32 = Color32::from_rgb(22, 150, 72);
pub const WARN: Color32 = Color32::from_rgb(190, 125, 0);
pub const ERR: Color32 = Color32::from_rgb(205, 40, 40);

pub fn accent_color(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

/// Accent at reduced opacity, for selection backgrounds.
pub fn accent_soft(accent: Color32) -> Color32 {
    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 38)
}

pub fn apply(ctx: &egui::Context, accent: Color32) {
    let mut v = Visuals::light();
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.extreme_bg_color = FIELD;
    v.faint_bg_color = PANEL_RAISED;
    v.window_stroke = Stroke::new(1.0, LINE);
    v.window_corner_radius = CornerRadius::same(6);
    v.menu_corner_radius = CornerRadius::same(4);
    v.override_text_color = Some(TEXT);
    v.hyperlink_color = accent;
    v.selection.bg_fill = accent_soft(accent);
    v.selection.stroke = Stroke::new(1.0, accent);
    v.text_edit_bg_color = Some(FIELD);
    v.error_fg_color = ERR;
    v.warn_fg_color = WARN;

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = PANEL;
    w.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    w.inactive.bg_fill = PANEL_RAISED;
    w.inactive.weak_bg_fill = PANEL_RAISED;
    w.inactive.bg_stroke = Stroke::new(1.0, LINE);
    w.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    w.hovered.bg_fill = Color32::from_rgb(226, 231, 239);
    w.hovered.weak_bg_fill = Color32::from_rgb(226, 231, 239);
    w.hovered.bg_stroke = Stroke::new(1.0, accent);
    w.hovered.fg_stroke = Stroke::new(1.0, TEXT_STRONG);
    w.active.bg_fill = accent_soft(accent);
    w.active.weak_bg_fill = accent_soft(accent);
    w.active.bg_stroke = Stroke::new(1.0, accent);
    w.active.fg_stroke = Stroke::new(1.0, TEXT_STRONG);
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
                .color(TEXT_WEAK)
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
