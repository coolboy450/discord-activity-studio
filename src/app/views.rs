//! Panels and windows.

use std::time::SystemTime;

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Key, Layout, Margin, Modifiers, RichText,
    Sense, Stroke, TextEdit,
};

use super::StudioApp;
use super::theme;
use crate::core::{Connection, SaveState, unix_ms};
use crate::i18n::{self, Strings};
use crate::model::{
    ACCENT_PRESETS, ActivityButton, ActivityType, DiscordTarget, Language, MAX_BUTTONS, Profile,
    ThemeMode, format_hex_color,
};
use crate::validation::{self, Field, FieldIssue, Severity};

fn fmt_time(t: SystemTime) -> String {
    chrono::DateTime::<chrono::Local>::from(t)
        .format("%H:%M:%S")
        .to_string()
}

fn fmt_elapsed(ms: i64) -> String {
    let secs = (ms / 1000).max(0);
    format!(
        "{:02}:{:02}:{:02}",
        secs / 3600,
        (secs / 60) % 60,
        secs % 60
    )
}

/// Label row with a right-aligned character counter, a single-line edit and an issue line.
fn text_field(
    ui: &mut egui::Ui,
    s: &Strings,
    label: &str,
    value: &mut String,
    max: usize,
    hint: &str,
    issue: Option<&FieldIssue>,
) -> bool {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(12.0).color(theme::text_weak()));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let n = value.trim().chars().count();
            let color = if n > max {
                theme::err()
            } else {
                theme::text_weak()
            };
            ui.label(
                RichText::new(format!("{n}/{max}"))
                    .size(11.0)
                    .color(color)
                    .monospace(),
            );
        });
    });
    let mut edit = TextEdit::singleline(value)
        .hint_text(RichText::new(hint).color(theme::hint()))
        .desired_width(f32::INFINITY)
        .margin(Margin::symmetric(6, 4));
    if issue.is_some_and(|i| i.severity() == Severity::Error) {
        edit = edit.background_color(theme::error_field());
    }
    let changed = ui.add(edit).changed();
    if let Some(i) = issue {
        let color = if i.severity() == Severity::Error {
            theme::err()
        } else {
            theme::warn()
        };
        ui.label(
            RichText::new(i18n::issue_text(s, &i.issue))
                .size(11.0)
                .color(color),
        );
    }
    ui.add_space(2.0);
    changed
}

/// Which editor tab is showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum EditorTab {
    #[default]
    General,
    Images,
    TimeButtons,
}

/// Underlined tab strip; a red dot marks a tab that holds an error.
fn tab_bar(
    ui: &mut egui::Ui,
    accent: Color32,
    tabs: &[(EditorTab, &str, bool)],
    current: &mut EditorTab,
) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (tab, label, error) in tabs {
            let selected = *current == *tab;
            let color = if selected {
                theme::text_strong()
            } else {
                theme::text_weak()
            };
            let resp = ui.add(
                egui::Button::new(RichText::new(*label).size(14.0).strong().color(color))
                    .frame(false)
                    .min_size(egui::vec2(88.0, 30.0)),
            );
            if selected {
                let r = resp.rect;
                ui.painter().rect_filled(
                    egui::Rect::from_min_max(
                        egui::pos2(r.left() + 6.0, r.bottom() - 2.0),
                        egui::pos2(r.right() - 6.0, r.bottom()),
                    ),
                    1.0,
                    accent,
                );
            }
            if *error {
                ui.painter().circle_filled(
                    resp.rect.right_top() + egui::vec2(-8.0, 8.0),
                    3.5,
                    theme::err(),
                );
            }
            if resp.clicked() {
                *current = *tab;
            }
        }
    });
    ui.separator();
}

fn find(issues: &[FieldIssue], f: Field) -> Option<&FieldIssue> {
    issues.iter().find(|i| i.field == f)
}

impl StudioApp {
    pub(super) fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.shortcuts(&ctx);

        egui::Panel::top("top_bar")
            .exact_size(46.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::bg())
                    .inner_margin(Margin::symmetric(12, 6)),
            )
            .show(ui, |ui| self.top_bar(ui));
        egui::Panel::bottom("status_bar")
            .exact_size(26.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::bg())
                    .inner_margin(Margin::symmetric(12, 4)),
            )
            .show(ui, |ui| self.status_bar(ui));
        egui::Panel::left("profiles")
            .resizable(true)
            .default_size(236.0)
            .size_range(190.0..=360.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::panel())
                    .inner_margin(Margin::same(10)),
            )
            .show(ui, |ui| self.sidebar(ui));
        egui::Panel::right("preview")
            .resizable(true)
            .default_size(320.0)
            .size_range(280.0..=440.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::panel())
                    .inner_margin(Margin::same(12)),
            )
            .show(ui, |ui| self.preview(ui));
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::bg())
                    .inner_margin(Margin::symmetric(18, 12)),
            )
            .show(ui, |ui| self.editor(ui));

        self.settings_window(&ctx);
        self.music_window(&ctx);
        self.toast_layer(&ctx);
        self.auto_window(&ctx);
        self.delete_modal(&ctx);

        if self
            .core
            .live
            .as_ref()
            .is_some_and(|l| l.snapshot.show_elapsed)
        {
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
    }

    /// Bottom-right popups. Click one to dismiss it.
    fn toast_layer(&mut self, ctx: &egui::Context) {
        if self.toasts.is_empty() {
            return;
        }
        let mut dismiss = None;
        egui::Area::new(egui::Id::unique("toasts"))
            .anchor(Align2::RIGHT_BOTTOM, egui::vec2(-16.0, -40.0))
            .order(egui::Order::Tooltip)
            .show(ctx, |ui| {
                ui.set_max_width(360.0);
                for (i, t) in self.toasts.iter().enumerate().rev() {
                    let color = if t.error { theme::err() } else { theme::ok() };
                    let resp = egui::Frame::new()
                        .fill(theme::panel_raised())
                        .stroke(Stroke::new(1.0, color))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(14, 10))
                        .shadow(egui::Shadow {
                            offset: [0, 4],
                            blur: 14,
                            spread: 0,
                            color: theme::shadow(),
                        })
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(if t.error { "⚠" } else { "✓" })
                                        .color(color)
                                        .strong(),
                                );
                                ui.label(
                                    RichText::new(&t.text)
                                        .color(theme::text_strong())
                                        .size(14.0),
                                );
                            });
                        })
                        .response
                        .interact(Sense::click());
                    if resp.clicked() {
                        dismiss = Some(i);
                    }
                    ui.add_space(6.0);
                }
            });
        if let Some(i) = dismiss {
            self.toasts.remove(i);
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let (apply, new) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::COMMAND, Key::Enter),
                i.consume_key(Modifiers::COMMAND, Key::N),
            )
        });
        if apply && !self.core.is_busy() {
            let _ = self.core.apply_selected();
        }
        if new {
            self.new_profile();
        }
    }

    fn new_profile(&mut self) {
        let s = self.s();
        self.core.config.add_profile(s.new_profile_name);
        self.core.mark_changed();
    }

    // ---------------------------------------------------------------- top bar

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let s = self.s();
        let accent = self.accent();
        ui.horizontal_centered(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), Sense::hover());
            ui.painter().rect_filled(rect, 4.0, accent);
            ui.painter().line_segment(
                [
                    rect.left_center() + egui::vec2(4.0, 1.0),
                    rect.right_center() + egui::vec2(-4.0, 1.0),
                ],
                Stroke::new(2.0, theme::on_accent()),
            );
            ui.label(
                RichText::new("DISCORD ACTIVITY STUDIO")
                    .strong()
                    .size(13.0)
                    .color(theme::text_strong()),
            );
            ui.separator();

            let (color, text) = match &self.core.connection {
                Connection::Idle => (theme::text_weak(), s.status_idle),
                Connection::Busy(_) => (theme::warn(), s.status_working),
                Connection::Connected => (theme::ok(), s.status_connected),
                Connection::Disconnected(_) => (theme::err(), s.status_disconnected),
            };
            let pill = theme::pill(ui, color, text);
            if let Connection::Disconnected(Some(e)) = &self.core.connection {
                pill.on_hover_text(i18n::ipc_error_text(s, e));
            }
            if self.core.is_busy() {
                ui.spinner();
            }
            ui.separator();

            let selected = self
                .core
                .config
                .selected_profile()
                .map_or(s.none.to_string(), |p| p.name.clone());
            ui.label(
                RichText::new(s.current_profile)
                    .size(12.0)
                    .color(theme::text_weak()),
            );
            ui.label(RichText::new(selected).strong());

            if let Some(live) = &self.core.live {
                let name = self
                    .core
                    .config
                    .profile(&live.profile_id)
                    .map_or("?".to_string(), |p| p.name.clone());
                if self.core.live_is_outdated() {
                    theme::pill(ui, theme::warn(), &format!("{}: {name}", s.live_now))
                        .on_hover_text(s.live_outdated);
                } else {
                    theme::pill(ui, theme::ok(), &format!("{}: {name}", s.live_now));
                }
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(format!("⚙ {}", s.settings)).clicked() {
                    self.show_settings = !self.show_settings;
                }
                let music_label = if self.core.live_uses_media() {
                    RichText::new(s.music_button).color(theme::ok())
                } else {
                    RichText::new(s.music_button)
                };
                if ui.button(music_label).clicked() {
                    self.show_music = !self.show_music;
                }
                let auto_label = if self.core.config.settings.auto_switch {
                    RichText::new(s.auto_button).color(theme::ok())
                } else {
                    RichText::new(s.auto_button)
                };
                if ui.button(auto_label).clicked() {
                    self.show_auto = !self.show_auto;
                }
                let busy = self.core.is_busy();
                if ui
                    .add_enabled(!busy, egui::Button::new(s.clear))
                    .on_hover_text(s.tray_clear)
                    .clicked()
                {
                    self.core.clear();
                }
                let blocker = self.core.apply_blocker();
                let apply =
                    egui::Button::new(RichText::new(s.apply).strong().color(theme::on_accent()))
                        .fill(accent)
                        .min_size(egui::vec2(74.0, 24.0));
                let mut resp = ui.add_enabled(blocker.is_none() && !busy, apply);
                if let Some(b) = &blocker {
                    resp = resp.on_disabled_hover_text(i18n::blocked_text(s, b));
                } else {
                    resp = resp.on_hover_text("Ctrl+Enter");
                }
                if resp.clicked() {
                    let _ = self.core.apply_selected();
                }
                if matches!(
                    self.core.connection,
                    Connection::Disconnected(_) | Connection::Idle
                ) && ui
                    .add_enabled(!busy, egui::Button::new(s.connect))
                    .clicked()
                {
                    let _ = self.core.connect();
                }
            });
        });
    }

    // ------------------------------------------------------------- status bar

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        let s = self.s();
        ui.horizontal_centered(|ui| {
            let small = |t: String, c: Color32| RichText::new(t).size(11.5).color(c);
            match &self.core.save_state {
                SaveState::Saved(t) => ui.label(small(
                    format!("● {} {}", s.saved, fmt_time(*t)),
                    theme::ok(),
                )),
                SaveState::Unsaved => ui.label(small(format!("● {}", s.unsaved), theme::warn())),
                SaveState::Failed(e) => {
                    ui.label(small(format!("● {}: {e}", s.save_failed), theme::err()))
                }
            };
            ui.separator();
            let ipc = match &self.core.connection {
                Connection::Idle => (s.status_idle.to_string(), theme::text_weak()),
                Connection::Busy(op) => (
                    format!("{} {}", i18n::op_name(s, *op), s.status_working),
                    theme::warn(),
                ),
                Connection::Connected => (s.status_connected.to_string(), theme::ok()),
                Connection::Disconnected(_) => (s.status_disconnected.to_string(), theme::err()),
            };
            ui.label(small(format!("{}: {}", s.ipc, ipc.0), ipc.1));
            ui.separator();

            let mut dismiss = false;
            if let Some(err) = &self.core.last_error {
                ui.label(small(
                    format!("{}: {}", s.last_error, i18n::app_error_text(s, err)),
                    theme::err(),
                ));
                dismiss = ui.small_button("✕").on_hover_text(s.dismiss).clicked();
            } else if let Some(notice) = self.core.load_notices.first() {
                ui.label(small(i18n::notice_text(s, notice), theme::text_weak()));
                if ui.small_button("✕").on_hover_text(s.dismiss).clicked() {
                    self.core.load_notices.remove(0);
                }
            }
            if dismiss {
                self.core.dismiss_error();
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let t = self.core.last_update.map_or(s.none.to_string(), fmt_time);
                ui.label(small(format!("{}: {t}", s.last_update), theme::text_weak()));
            });
        });
    }

    // ---------------------------------------------------------------- sidebar

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let s = self.s();
        let accent = self.accent();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(s.profiles)
                    .size(11.0)
                    .strong()
                    .color(theme::text_weak()),
            );
            ui.label(
                RichText::new(self.core.config.profiles.len().to_string())
                    .size(11.0)
                    .monospace()
                    .color(accent),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(s.new_profile).on_hover_text("Ctrl+N").clicked() {
                    self.new_profile();
                }
            });
        });
        ui.add(
            TextEdit::singleline(&mut self.profile_filter)
                .hint_text(s.search_profiles)
                .desired_width(f32::INFINITY)
                .margin(Margin::symmetric(8, 5)),
        );
        ui.add_space(4.0);

        if self.core.config.profiles.is_empty() {
            ui.add_space(24.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(s.empty_profiles_title)
                        .strong()
                        .color(theme::text_strong()),
                );
                ui.label(
                    RichText::new(s.empty_profiles_body)
                        .size(12.0)
                        .color(theme::text_weak()),
                );
                ui.add_space(8.0);
                if ui.button(s.create_profile).clicked() {
                    self.new_profile();
                }
            });
            return;
        }

        let live_id = self.core.live.as_ref().map(|l| l.profile_id.clone());
        let mut clicked = None;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                let needle = self.profile_filter.trim().to_lowercase();
                let mut shown = 0;
                for p in &self.core.config.profiles {
                    if !needle.is_empty()
                        && !p.name.to_lowercase().contains(&needle)
                        && !p.details.to_lowercase().contains(&needle)
                    {
                        continue;
                    }
                    shown += 1;
                    let selected =
                        self.core.config.selected_profile_id.as_deref() == Some(p.id.as_str());
                    let (rect, resp) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 46.0),
                        Sense::click(),
                    );
                    let painter = ui.painter_at(rect);
                    if selected {
                        painter.rect_filled(rect, 3.0, theme::accent_soft(accent));
                        painter.rect_filled(
                            egui::Rect::from_min_size(rect.min, egui::vec2(3.0, rect.height())),
                            1.0,
                            accent,
                        );
                    } else if resp.hovered() {
                        painter.rect_filled(rect, 3.0, theme::panel_raised());
                    }
                    let dim = !p.enabled;
                    let name_color = if dim {
                        theme::text_weak()
                    } else {
                        theme::text_strong()
                    };
                    let badge_w = 44.0;
                    let text_clip = egui::Rect::from_min_max(
                        rect.min,
                        egui::pos2(rect.max.x - badge_w, rect.max.y),
                    );
                    let tp = ui.painter_at(text_clip);
                    tp.text(
                        rect.left_top() + egui::vec2(12.0, 7.0),
                        Align2::LEFT_TOP,
                        &p.name,
                        FontId::proportional(14.5),
                        name_color,
                    );
                    let secondary = format!(
                        "{} · {}",
                        i18n::activity_type_name(s, p.activity_type),
                        if p.details.trim().is_empty() {
                            s.none
                        } else {
                            p.details.trim()
                        }
                    );
                    tp.text(
                        rect.left_top() + egui::vec2(12.0, 26.0),
                        Align2::LEFT_TOP,
                        secondary,
                        FontId::proportional(12.0),
                        theme::text_weak(),
                    );
                    let badge = if live_id.as_deref() == Some(p.id.as_str()) {
                        Some((s.live_tag, theme::ok()))
                    } else if dim {
                        Some((s.disabled_tag, theme::text_weak()))
                    } else {
                        None
                    };
                    if let Some((text, color)) = badge {
                        painter.text(
                            rect.right_center() - egui::vec2(8.0, 0.0),
                            Align2::RIGHT_CENTER,
                            text,
                            FontId::monospace(10.0),
                            color,
                        );
                    }
                    if resp.clicked() {
                        clicked = Some(p.id.clone());
                    }
                    resp.on_hover_text(&p.name);
                }
                if shown == 0 {
                    ui.add_space(12.0);
                    ui.label(RichText::new(s.no_search_results).color(theme::text_weak()));
                }
            });
        if let Some(id) = clicked {
            self.core.config.select_profile(&id);
            self.core.mark_changed();
        }
    }

    // ----------------------------------------------------------------- editor

    fn editor(&mut self, ui: &mut egui::Ui) {
        let s = self.s();
        let accent = self.accent();
        let Some(id) = self.core.config.selected_profile_id.clone() else {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new(s.no_selection).color(theme::text_weak()));
            });
            return;
        };

        // Rename buffer follows the selection.
        if self.name_edit.as_ref().map(|(i, _, _)| i.as_str()) != Some(id.as_str()) {
            let name = self
                .core
                .config
                .profile(&id)
                .map(|p| p.name.clone())
                .unwrap_or_default();
            self.name_edit = Some((id.clone(), name, None));
        }

        // Header: name + actions.
        let mut action: Option<&str> = None;
        ui.horizontal(|ui| {
            let (_, buf, issue) = self.name_edit.as_mut().expect("set above");
            let resp = ui.add(
                TextEdit::singleline(buf)
                    .font(FontId::proportional(18.0))
                    .desired_width(ui.available_width() - 330.0)
                    .margin(Margin::symmetric(6, 4)),
            );
            if resp.changed() {
                match self.core.config.rename_profile(&id, buf) {
                    Ok(()) => {
                        *issue = None;
                        self.core.mark_changed();
                    }
                    Err(e) => *issue = Some(e),
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .button(RichText::new(s.delete).color(theme::err()))
                    .clicked()
                {
                    action = Some("delete");
                }
                if ui.button("↓").on_hover_text(s.move_down).clicked() {
                    action = Some("down");
                }
                if ui.button("↑").on_hover_text(s.move_up).clicked() {
                    action = Some("up");
                }
                if ui.button(s.duplicate).clicked() {
                    action = Some("duplicate");
                }
            });
        });
        if let Some((_, _, Some(issue))) = &self.name_edit {
            ui.label(
                RichText::new(i18n::issue_text(s, issue))
                    .size(11.0)
                    .color(theme::err()),
            );
        }
        match action {
            Some("delete") => self.confirm_delete = Some(id.clone()),
            Some("up") => {
                self.core.config.move_profile(&id, -1);
                self.core.mark_changed();
            }
            Some("down") => {
                self.core.config.move_profile(&id, 1);
                self.core.mark_changed();
            }
            Some("duplicate") => {
                self.core.config.duplicate_profile(&id, s.copy_suffix);
                self.core.mark_changed();
                return;
            }
            _ => {}
        }

        let Some(profile) = self.core.config.profile_mut(&id) else {
            return;
        };
        let mut changed = false;
        let issues = validation::validate_profile(profile);
        let has_error = |fields: &dyn Fn(&Field) -> bool| {
            issues
                .iter()
                .any(|i| i.severity() == Severity::Error && fields(&i.field))
        };
        let tabs = [
            (
                EditorTab::General,
                s.tab_general,
                has_error(&|f| matches!(f, Field::ActivityName | Field::Details | Field::State)),
            ),
            (
                EditorTab::Images,
                s.tab_images,
                has_error(&|f| {
                    matches!(
                        f,
                        Field::LargeImageKey
                            | Field::LargeImageText
                            | Field::SmallImageKey
                            | Field::SmallImageText
                    )
                }),
            ),
            (
                EditorTab::TimeButtons,
                s.tab_more,
                has_error(&|f| {
                    matches!(
                        f,
                        Field::Buttons | Field::ButtonLabel(_) | Field::ButtonUrl(_)
                    )
                }),
            ),
        ];
        tab_bar(ui, accent, &tabs, &mut self.editor_tab);
        let tab = self.editor_tab;
        // Leave room for the scroll bar; cap line length for readability.
        let content_width = (ui.available_width() - 14.0).clamp(320.0, 760.0);

        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.set_width(content_width);
                if tab == EditorTab::General {
                    changed |= ui.checkbox(&mut profile.enabled, s.enabled).changed();
                    changed |= ui
                        .checkbox(&mut profile.use_now_playing, s.use_now_playing)
                        .changed();
                    changed |= ui.checkbox(&mut profile.use_editor, s.use_editor).changed();
                    if profile.use_editor {
                        ui.label(
                            RichText::new(s.editor_hint)
                                .size(11.0)
                                .color(theme::text_weak()),
                        );
                    }
                    if profile.use_now_playing {
                        ui.label(
                            RichText::new(s.now_playing_hint)
                                .size(11.0)
                                .color(theme::text_weak()),
                        );
                    }

                    theme::section(ui, s.section_activity, accent);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(s.activity_type)
                                .size(12.0)
                                .color(theme::text_weak()),
                        );
                        egui::ComboBox::from_id_salt("activity_type")
                            .selected_text(i18n::activity_type_name(s, profile.activity_type))
                            .width(200.0)
                            .show_ui(ui, |ui| {
                                for t in ActivityType::ALL {
                                    changed |= ui
                                        .selectable_value(
                                            &mut profile.activity_type,
                                            t,
                                            i18n::activity_type_name(s, t),
                                        )
                                        .changed();
                                }
                            });
                    });
                    changed |= text_field(
                        ui,
                        s,
                        s.activity_name,
                        &mut profile.activity_name,
                        validation::TEXT_MAX,
                        s.activity_name_hint,
                        find(&issues, Field::ActivityName),
                    );
                    changed |= text_field(
                        ui,
                        s,
                        s.details,
                        &mut profile.details,
                        validation::TEXT_MAX,
                        "",
                        find(&issues, Field::Details),
                    );
                    changed |= text_field(
                        ui,
                        s,
                        s.state,
                        &mut profile.state,
                        validation::TEXT_MAX,
                        "",
                        find(&issues, Field::State),
                    );
                }
                if tab == EditorTab::Images {
                    theme::section(ui, s.section_images, accent);
                    ui.label(
                        RichText::new(s.images_hint)
                            .size(11.0)
                            .color(theme::text_weak()),
                    );
                    ui.columns(2, |cols| {
                        changed |= text_field(
                            &mut cols[0],
                            s,
                            s.large_image_key,
                            &mut profile.large_image_key,
                            validation::IMAGE_KEY_MAX,
                            "large_logo",
                            find(&issues, Field::LargeImageKey),
                        );
                        changed |= text_field(
                            &mut cols[0],
                            s,
                            s.large_image_text,
                            &mut profile.large_image_text,
                            validation::TEXT_MAX,
                            "",
                            find(&issues, Field::LargeImageText),
                        );
                        changed |= text_field(
                            &mut cols[1],
                            s,
                            s.small_image_key,
                            &mut profile.small_image_key,
                            validation::IMAGE_KEY_MAX,
                            "small_icon",
                            find(&issues, Field::SmallImageKey),
                        );
                        changed |= text_field(
                            &mut cols[1],
                            s,
                            s.small_image_text,
                            &mut profile.small_image_text,
                            validation::TEXT_MAX,
                            "",
                            find(&issues, Field::SmallImageText),
                        );
                    });
                }
                if tab == EditorTab::TimeButtons {
                    theme::section(ui, s.section_time, accent);
                    changed |= ui
                        .checkbox(&mut profile.show_elapsed, s.show_elapsed)
                        .changed();
                    if profile.show_elapsed {
                        let (mut h, mut m, mut sec) = (
                            profile.elapsed_offset_secs / 3600,
                            profile.elapsed_offset_secs / 60 % 60,
                            profile.elapsed_offset_secs % 60,
                        );
                        ui.horizontal(|ui| {
                            ui.label(s.elapsed_start_at);
                            let mut t = false;
                            t |= ui
                                .add(egui::DragValue::new(&mut h).range(0..=999).suffix(" h"))
                                .changed();
                            t |= ui
                                .add(egui::DragValue::new(&mut m).range(0..=59).suffix(" m"))
                                .changed();
                            t |= ui
                                .add(egui::DragValue::new(&mut sec).range(0..=59).suffix(" s"))
                                .changed();
                            if t {
                                profile.elapsed_offset_secs = h * 3600 + m * 60 + sec;
                                changed = true;
                            }
                        });
                        ui.label(
                            RichText::new(s.elapsed_start_hint)
                                .size(11.0)
                                .color(theme::text_weak()),
                        );
                    }

                    theme::section(ui, s.section_buttons, accent);
                    ui.label(
                        RichText::new(s.buttons_hint)
                            .size(11.0)
                            .color(theme::text_weak()),
                    );
                    let mut remove = None;
                    for (i, b) in profile.buttons.iter_mut().enumerate() {
                        egui::Frame::new()
                            .stroke(Stroke::new(1.0, theme::line()))
                            .corner_radius(CornerRadius::same(4))
                            .inner_margin(Margin::same(8))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("#{}", i + 1))
                                            .monospace()
                                            .color(accent),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui.small_button(s.remove).clicked() {
                                            remove = Some(i);
                                        }
                                    });
                                });
                                ui.columns(2, |cols| {
                                    changed |= text_field(
                                        &mut cols[0],
                                        s,
                                        s.button_label,
                                        &mut b.label,
                                        validation::BUTTON_LABEL_MAX,
                                        "",
                                        find(&issues, Field::ButtonLabel(i)),
                                    );
                                    changed |= text_field(
                                        &mut cols[1],
                                        s,
                                        s.button_url,
                                        &mut b.url,
                                        validation::BUTTON_URL_MAX,
                                        "https://example.com",
                                        find(&issues, Field::ButtonUrl(i)),
                                    );
                                });
                            });
                        ui.add_space(4.0);
                    }
                    if let Some(i) = remove {
                        profile.buttons.remove(i);
                        changed = true;
                    }
                    let full = profile.buttons.len() >= MAX_BUTTONS;
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(!full, egui::Button::new(s.add_button))
                            .clicked()
                        {
                            changed |= profile.add_button(ActivityButton::new("", "https://"));
                        }
                        if full {
                            ui.label(
                                RichText::new(s.buttons_max)
                                    .size(11.0)
                                    .color(theme::text_weak()),
                            );
                        }
                    });
                }
                ui.add_space(16.0);
            });

        if changed {
            self.core.mark_changed();
        }
    }

    // ---------------------------------------------------------------- preview

    fn preview(&mut self, ui: &mut egui::Ui) {
        let s = self.s();
        let accent = self.accent();
        ui.horizontal(|ui| {
            egui::Frame::new()
                .fill(accent)
                .corner_radius(CornerRadius::same(3))
                .inner_margin(Margin::symmetric(6, 1))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(s.preview)
                            .size(11.0)
                            .strong()
                            .color(theme::on_accent()),
                    );
                });
        });
        ui.label(
            RichText::new(s.preview_disclaimer)
                .size(11.0)
                .color(theme::text_weak()),
        );
        ui.add_space(8.0);

        let Some(p) = self.core.config.selected_profile() else {
            ui.label(RichText::new(s.no_selection).color(theme::text_weak()));
            return;
        };
        let elapsed_ms = match &self.core.live {
            Some(l) if l.profile_id == p.id => unix_ms(SystemTime::now()) - l.started_at_ms,
            _ => 0,
        };
        let shown = self.preview_profile(p);
        preview_card(ui, s, &shown, accent, elapsed_ms);

        ui.add_space(10.0);
        let issues = validation::blocking_issues(p);
        for i in issues.iter().take(6) {
            ui.label(
                RichText::new(format!("• {}", i18n::field_issue_text(s, i)))
                    .size(11.0)
                    .color(theme::err()),
            );
        }
    }

    /// The profile as Discord would show it: song placeholders filled (or sample text).
    fn preview_profile(&self, p: &Profile) -> Profile {
        let mut p = p.clone();
        if p.use_editor {
            let sample = crate::editor::EditorInfo {
                file: "module-importer.cjs".into(),
                workspace: "noob-dev-portfolio".into(),
                line: Some(1),
                col: Some(1),
                errors: Some(0),
                warnings: Some(0),
            };
            let info = self.core.editor.as_ref().unwrap_or(&sample);
            let fill = |t: &str| crate::editor::substitute(t, Some(info));
            p.details = fill(&p.details);
            p.state = fill(&p.state);
            p.activity_name = fill(&p.activity_name);
            p.large_image_text = fill(&p.large_image_text);
            p.small_image_text = fill(&p.small_image_text);
            p.large_image_key = fill(&p.large_image_key);
            p.small_image_key = fill(&p.small_image_key);
        }
        if !p.use_now_playing {
            return p;
        }
        let p = &p;
        let s = self.s();
        let mut view = self.core.media_view();
        if view.now.is_none() {
            view.now = Some(crate::media::NowPlaying {
                title: s.music_sample_title.into(),
                artist: s.music_sample_artist.into(),
                album: String::new(),
                playing: true,
                position_ms: 0,
                duration_ms: 0,
                taken_at_ms: 0,
            });
        }
        let fill = |t: &str, max| crate::media::substitute(t, &view, max);
        let mut out = p.clone();
        out.details = fill(&p.details, 128);
        out.state = fill(&p.state, 128);
        out.activity_name = fill(&p.activity_name, 128);
        out.large_image_text = fill(&p.large_image_text, 128);
        out.small_image_text = fill(&p.small_image_text, 128);
        out.large_image_key = if p.large_image_key.contains("{cover}") {
            "cover".into()
        } else {
            p.large_image_key.clone()
        };
        out
    }

    // --------------------------------------------------------------- settings

    fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            return;
        }
        let s = self.s();
        let mut open = true;
        let mut changed = false;
        let mut autostart_request = None;
        let mut copy_report = false;
        let account_profiles: Vec<(String, String)> = self
            .core
            .config
            .profiles
            .iter()
            .map(|p| (p.id.clone(), p.name.clone()))
            .collect();
        let online_accounts: Vec<String> =
            self.core.clients.iter().map(|c| c.account_key()).collect();
        egui::Window::new(s.settings_title)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(480.0)
            .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .max_height((ctx.content_rect().height() - 140.0).max(240.0))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let settings = &mut self.core.config.settings;

                        ui.label(RichText::new(s.application_id).strong());
                        changed |= ui
                            .add(
                                TextEdit::singleline(&mut settings.application_id)
                                    .hint_text("123456789012345678")
                                    .desired_width(f32::INFINITY)
                                    .font(egui::TextStyle::Monospace),
                            )
                            .changed();
                        match validation::validate_application_id(&settings.application_id) {
                            Ok(()) => ui.label(RichText::new("✓").color(theme::ok())),
                            Err(issue) => ui.label(
                                RichText::new(i18n::issue_text(s, &issue))
                                    .size(11.0)
                                    .color(theme::err()),
                            ),
                        };
                        ui.label(
                            RichText::new(s.application_id_hint)
                                .size(11.0)
                                .color(theme::text_weak()),
                        );
                        ui.label(
                            RichText::new(s.no_token_note)
                                .size(11.0)
                                .color(theme::text_weak()),
                        );
                        ui.separator();

                        match self.autostart_state {
                            Some(mut on) => {
                                if ui.checkbox(&mut on, s.start_with_windows).changed() {
                                    autostart_request = Some(on);
                                }
                            }
                            None => {
                                ui.add_enabled(
                                    false,
                                    egui::Checkbox::new(&mut false, s.start_with_windows),
                                )
                                .on_disabled_hover_text(s.windows_only);
                            }
                        }
                        changed |= ui
                            .checkbox(&mut settings.start_with_last_profile, s.start_with_last)
                            .changed();
                        let tray_ok = self.tray.is_some();
                        let resp = ui.add_enabled(
                            tray_ok,
                            egui::Checkbox::new(
                                &mut settings.minimize_to_tray_on_close,
                                s.minimize_to_tray,
                            ),
                        );
                        changed |= resp.changed();
                        if let Some(e) = &self.tray_error {
                            resp.on_disabled_hover_text(format!("{} ({e})", s.tray_unavailable));
                        }
                        ui.separator();

                        ui.label(s.discord_target);
                        ui.horizontal(|ui| {
                            changed |= ui
                                .selectable_value(
                                    &mut settings.discord_target,
                                    DiscordTarget::All,
                                    s.target_all,
                                )
                                .changed();
                            changed |= ui
                                .selectable_value(
                                    &mut settings.discord_target,
                                    DiscordTarget::First,
                                    s.target_first,
                                )
                                .changed();
                        });
                        ui.label(
                            RichText::new(s.target_hint)
                                .size(11.0)
                                .color(theme::text_weak()),
                        );
                        ui.separator();
                        changed |= super::auto_view::accounts_section(
                            ui,
                            s,
                            &mut settings.accounts,
                            &account_profiles,
                            &online_accounts,
                        );
                        ui.separator();

                        ui.horizontal(|ui| {
                            ui.label(s.language);
                            changed |= ui
                                .selectable_value(&mut settings.language, Language::Thai, "ไทย")
                                .changed();
                            changed |= ui
                                .selectable_value(
                                    &mut settings.language,
                                    Language::English,
                                    "English",
                                )
                                .changed();
                        });
                        ui.horizontal(|ui| {
                            ui.label(s.theme_label);
                            changed |= ui
                                .selectable_value(
                                    &mut settings.theme,
                                    ThemeMode::Light,
                                    s.theme_light,
                                )
                                .changed();
                            changed |= ui
                                .selectable_value(
                                    &mut settings.theme,
                                    ThemeMode::Dark,
                                    s.theme_dark,
                                )
                                .changed();
                        });
                        ui.horizontal(|ui| {
                            ui.label(s.accent);
                            for (name, hex) in ACCENT_PRESETS {
                                let rgb = super::accent_rgb(hex);
                                let selected = settings.accent_color.eq_ignore_ascii_case(hex);
                                let (rect, resp) =
                                    ui.allocate_exact_size(egui::vec2(18.0, 18.0), Sense::click());
                                ui.painter()
                                    .rect_filled(rect, 3.0, theme::accent_color(rgb));
                                if selected {
                                    ui.painter().rect_stroke(
                                        rect.expand(2.0),
                                        4.0,
                                        Stroke::new(1.5, theme::text_strong()),
                                        egui::StrokeKind::Outside,
                                    );
                                }
                                if resp.on_hover_text(name).clicked() {
                                    settings.accent_color = hex.to_string();
                                    changed = true;
                                }
                            }
                            let mut rgb = super::accent_rgb(&settings.accent_color);
                            if ui.color_edit_button_srgb(&mut rgb).changed() {
                                settings.accent_color = format_hex_color(rgb);
                                changed = true;
                            }
                        });
                        ui.separator();

                        ui.label(RichText::new(s.editor_filter).size(12.0));
                        changed |= ui
                            .add(
                                TextEdit::singleline(
                                    &mut self.core.config.settings.editor_app_filter,
                                )
                                .desired_width(200.0),
                            )
                            .changed();
                        ui.separator();
                        changed |= self.update_section(ui, s);
                        ui.separator();
                        ui.horizontal(|ui| {
                            if ui.button(s.copy_report).clicked() {
                                copy_report = true;
                            }
                        });
                        ui.label(
                            RichText::new(s.copy_report_hint)
                                .size(11.0)
                                .color(theme::text_weak()),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(s.config_file)
                                .size(12.0)
                                .color(theme::text_weak()),
                        );
                        let path = self.core.store().path().to_path_buf();
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(path.display().to_string())
                                    .monospace()
                                    .size(11.0),
                            );
                            if ui.small_button(s.open_folder).clicked()
                                && let Some(dir) = path.parent()
                            {
                                open_folder(dir);
                            }
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui.button(s.quit).clicked() {
                                self.quitting = true;
                                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        });
                    });
            });
        if !open {
            self.show_settings = false;
        }
        if changed {
            self.core.mark_changed();
        }
        if copy_report {
            let log = std::fs::read_to_string(crate::paths::log_dir().join("app.log"))
                .unwrap_or_default();
            let text = crate::report::build_report(&self.core, s, &log);
            ctx.copy_text(text);
            self.push_toast(s.toast_report_copied.to_string(), false);
        }
        if let Some(on) = autostart_request {
            self.set_autostart(on);
        }
    }

    fn delete_modal(&mut self, ctx: &egui::Context) {
        let Some(id) = self.confirm_delete.clone() else {
            return;
        };
        let s = self.s();
        let Some(name) = self.core.config.profile(&id).map(|p| p.name.clone()) else {
            self.confirm_delete = None;
            return;
        };
        let mut decided: Option<bool> = None;
        let modal = egui::Modal::new(egui::Id::unique("confirm_delete")).show(ctx, |ui| {
            ui.set_width(340.0);
            ui.label(RichText::new(s.confirm_delete_title).strong().size(15.0));
            ui.label(i18n::with_name(s.confirm_delete_body, &name));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let del = egui::Button::new(
                    RichText::new(i18n::with_name(s.confirm_delete_button, &name))
                        .color(theme::text_strong()),
                )
                .fill(Color32::from_rgb(127, 29, 29));
                if ui.add(del).clicked() {
                    decided = Some(true);
                }
                if ui.button(s.cancel).clicked() {
                    decided = Some(false);
                }
            });
        });
        if modal.should_close() && decided.is_none() {
            decided = Some(false);
        }
        match decided {
            Some(true) => {
                self.core.config.delete_profile(&id);
                self.core.mark_changed();
                self.confirm_delete = None;
            }
            Some(false) => self.confirm_delete = None,
            None => {}
        }
    }
}

fn open_folder(dir: &std::path::Path) {
    #[cfg(windows)]
    let cmd = "explorer";
    #[cfg(not(windows))]
    let cmd = "xdg-open";
    if let Err(e) = std::process::Command::new(cmd).arg(dir).spawn() {
        log::warn!("open folder: {e}");
    }
}

/// Mock profile card. Deliberately generic: it shows what will be sent, not Discord's real UI.
fn preview_card(ui: &mut egui::Ui, s: &Strings, p: &Profile, accent: Color32, elapsed_ms: i64) {
    egui::Frame::new()
        .fill(theme::card())
        .stroke(Stroke::new(1.0, theme::line()))
        .corner_radius(CornerRadius::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Banner + avatar placeholder.
            let (banner, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 54.0), Sense::hover());
            ui.painter().rect_filled(
                banner,
                CornerRadius {
                    nw: 8,
                    ne: 8,
                    sw: 0,
                    se: 0,
                },
                theme::accent_soft(accent),
            );
            let avatar = egui::pos2(banner.left() + 40.0, banner.bottom());
            ui.painter().circle_filled(avatar, 26.0, theme::card());
            ui.painter()
                .circle_filled(avatar, 22.0, theme::card_avatar());
            ui.painter()
                .circle_filled(avatar + egui::vec2(15.0, 15.0), 6.0, theme::ok());

            egui::Frame::new()
                .inner_margin(Margin {
                    left: 14,
                    right: 14,
                    top: 30,
                    bottom: 14,
                })
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(s.preview_you)
                            .strong()
                            .size(15.0)
                            .color(theme::text_strong()),
                    );
                    ui.add_space(8.0);
                    egui::Frame::new()
                        .fill(theme::card_inner())
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(
                                    i18n::activity_type_verb(s, p.activity_type).to_uppercase(),
                                )
                                .size(11.0)
                                .strong()
                                .color(theme::text_weak()),
                            );
                            ui.add_space(4.0);
                            ui.horizontal_top(|ui| {
                                image_placeholder(
                                    ui,
                                    &p.large_image_key,
                                    &p.small_image_key,
                                    accent,
                                );
                                ui.vertical(|ui| {
                                    let name = p.activity_name.trim();
                                    ui.label(
                                        RichText::new(if name.is_empty() {
                                            s.preview_app_name
                                        } else {
                                            name
                                        })
                                        .strong()
                                        .color(
                                            if name.is_empty() {
                                                theme::text_weak()
                                            } else {
                                                theme::text_strong()
                                            },
                                        ),
                                    );
                                    let mut any = false;
                                    for line in [p.details.trim(), p.state.trim()] {
                                        if !line.is_empty() {
                                            ui.label(
                                                RichText::new(line).size(12.0).color(theme::text()),
                                            );
                                            any = true;
                                        }
                                    }
                                    if !any {
                                        ui.label(
                                            RichText::new(s.preview_empty)
                                                .size(12.0)
                                                .italics()
                                                .color(theme::text_weak()),
                                        );
                                    }
                                    if p.show_elapsed {
                                        ui.label(
                                            RichText::new(format!(
                                                "{} {}",
                                                fmt_elapsed(
                                                    elapsed_ms
                                                        + p.elapsed_offset_secs as i64 * 1000
                                                ),
                                                s.elapsed
                                            ))
                                            .size(11.5)
                                            .monospace()
                                            .color(theme::ok()),
                                        );
                                    }
                                });
                            });
                            let buttons: Vec<_> = p
                                .buttons
                                .iter()
                                .filter(|b| !b.label.trim().is_empty())
                                .take(MAX_BUTTONS)
                                .collect();
                            if !buttons.is_empty() {
                                ui.add_space(6.0);
                                for b in buttons {
                                    let btn = egui::Button::new(b.label.trim())
                                        .fill(theme::card_chip())
                                        .min_size(egui::vec2(ui.available_width(), 26.0));
                                    ui.add(btn).on_hover_text(b.url.trim());
                                }
                            }
                        });
                });
        });
}

fn image_placeholder(ui: &mut egui::Ui, large: &str, small: &str, accent: Color32) {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(64.0, 64.0), Sense::hover());
    let painter = ui.painter();
    let large = large.trim();
    let small = small.trim();
    if large.is_empty() {
        painter.rect_stroke(
            rect,
            6.0,
            Stroke::new(1.0, theme::line()),
            egui::StrokeKind::Inside,
        );
    } else {
        painter.rect_filled(rect, 6.0, theme::card_chip());
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "IMG",
            FontId::monospace(11.0),
            theme::text_weak(),
        );
    }
    if !small.is_empty() {
        let c = rect.right_bottom() - egui::vec2(9.0, 9.0);
        painter.circle_filled(c, 10.0, theme::card_inner());
        painter.circle_filled(c, 8.0, accent);
    }
    let tip = [large, small]
        .iter()
        .filter(|k| !k.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" / ");
    if !tip.is_empty() {
        resp.on_hover_text(tip);
    }
}
