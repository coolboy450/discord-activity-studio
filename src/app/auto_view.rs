//! Auto-switch window and the per-account section of Settings.

use eframe::egui::{self, Align2, RichText, TextEdit};

use super::StudioApp;
use super::theme;
use crate::i18n::Strings;
use crate::model::{AccountMode, AccountRule, AutoRule};

impl StudioApp {
    pub(super) fn auto_window(&mut self, ctx: &egui::Context) {
        if !self.show_auto {
            return;
        }
        let s = self.s();
        let mut open = true;
        let mut changed = false;
        let profiles: Vec<(String, String)> = self
            .core
            .config
            .profiles
            .iter()
            .map(|p| (p.id.clone(), p.name.clone()))
            .collect();
        let running = self.core.running.clone();
        let mut remove = None;
        let mut swap: Option<(usize, usize)> = None;
        let mut add_pack = false;
        let mut add_rule = false;

        egui::Window::new(s.auto_title)
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(700.0)
            .default_height(460.0)
            .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                changed |= ui
                    .checkbox(
                        &mut self.core.config.settings.auto_switch,
                        RichText::new(s.auto_enable).strong(),
                    )
                    .changed();
                ui.label(
                    RichText::new(s.auto_privacy)
                        .size(11.0)
                        .color(theme::text_weak()),
                );
                ui.label(
                    RichText::new(s.auto_hint)
                        .size(11.0)
                        .color(theme::text_weak()),
                );
                ui.horizontal(|ui| {
                    if ui.button(s.auto_add_rule).clicked() {
                        add_rule = true;
                    }
                    if ui.button(s.auto_add_pack).clicked() {
                        add_pack = true;
                    }
                    if let Some(msg) = &self.auto_status {
                        ui.label(RichText::new(msg).size(11.0).color(theme::ok()));
                    }
                });
                ui.separator();

                if self.core.config.auto_rules.is_empty() {
                    ui.label(RichText::new(s.auto_no_rules).color(theme::text_weak()));
                }
                let count = self.core.config.auto_rules.len();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for i in 0..count {
                            let active = {
                                let rule = &self.core.config.auto_rules[i];
                                self.core.rule_is_active(rule)
                            };
                            let rule = &mut self.core.config.auto_rules[i];
                            ui.horizontal(|ui| {
                                let dot = if active {
                                    theme::ok()
                                } else {
                                    theme::text_weak()
                                };
                                let (r, resp) = ui.allocate_exact_size(
                                    egui::vec2(10.0, 10.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().circle_filled(r.center(), 4.0, dot);
                                resp.on_hover_text(s.auto_running_now);
                                changed |= ui
                                    .checkbox(&mut rule.enabled, "")
                                    .on_hover_text(s.auto_rule_enabled)
                                    .changed();
                                changed |= ui
                                    .add(
                                        TextEdit::singleline(&mut rule.pattern)
                                            .hint_text(s.auto_pattern_hint)
                                            .desired_width(250.0),
                                    )
                                    .changed();
                                pick_menu(
                                    ui,
                                    s.auto_pick,
                                    s.auto_pick_empty,
                                    &running,
                                    rule,
                                    &mut changed,
                                );
                                let current = profiles
                                    .iter()
                                    .find(|(id, _)| *id == rule.profile_id)
                                    .map_or("?".to_string(), |(_, n)| n.clone());
                                egui::ComboBox::from_id_salt(("auto_profile", &rule.id))
                                    .selected_text(current)
                                    .width(150.0)
                                    .show_ui(ui, |ui| {
                                        for (id, name) in &profiles {
                                            changed |= ui
                                                .selectable_value(
                                                    &mut rule.profile_id,
                                                    id.clone(),
                                                    name,
                                                )
                                                .changed();
                                        }
                                    });
                                if ui.small_button("↑").on_hover_text(s.move_up).clicked() && i > 0
                                {
                                    swap = Some((i, i - 1));
                                }
                                if ui.small_button("↓").on_hover_text(s.move_down).clicked()
                                    && i + 1 < count
                                {
                                    swap = Some((i, i + 1));
                                }
                                if ui.small_button("✕").on_hover_text(s.remove).clicked() {
                                    remove = Some(i);
                                }
                            });
                        }
                    });
            });

        if !open {
            self.show_auto = false;
        }
        if add_rule {
            let first = profiles
                .first()
                .map(|(id, _)| id.clone())
                .unwrap_or_default();
            self.core
                .config
                .auto_rules
                .push(AutoRule::new(String::new(), first));
            changed = true;
        }
        if add_pack {
            let n = self.core.config.add_dev_pack();
            self.auto_status = Some(if n == 0 {
                s.auto_pack_none.to_string()
            } else {
                s.auto_pack_added.replace("{n}", &n.to_string())
            });
            changed = true;
        }
        if let Some((a, b)) = swap {
            self.core.config.auto_rules.swap(a, b);
            changed = true;
        }
        if let Some(i) = remove {
            self.core.config.auto_rules.remove(i);
            changed = true;
        }
        if changed {
            self.core.mark_changed();
            if !self.core.config.settings.auto_switch {
                self.core.auto.reset();
            }
        }
    }
}

/// Settings section: one row per known Discord account. Returns true when something changed.
pub(super) fn accounts_section(
    ui: &mut egui::Ui,
    s: &Strings,
    rules: &mut Vec<AccountRule>,
    profiles: &[(String, String)],
    online: &[String],
) -> bool {
    let mut changed = false;
    let mut forget = None;
    ui.label(RichText::new(s.accounts_title).strong());
    ui.label(
        RichText::new(s.accounts_hint)
            .size(11.0)
            .color(theme::text_weak()),
    );
    if rules.is_empty() {
        ui.label(RichText::new(s.accounts_empty).color(theme::text_weak()));
    }
    for (i, rule) in rules.iter_mut().enumerate() {
        let is_online = online.contains(&rule.account_id);
        ui.horizontal(|ui| {
            let (r, resp) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
            ui.painter().circle_filled(
                r.center(),
                4.0,
                if is_online { theme::ok() } else { theme::err() },
            );
            resp.on_hover_text(if is_online {
                s.account_online
            } else {
                s.account_offline
            });
            ui.label(RichText::new(&rule.name).strong());
            let current = match rule.mode {
                AccountMode::Follow => s.account_follow.to_string(),
                AccountMode::Off => s.account_off.to_string(),
                AccountMode::Profile => {
                    let name = profiles
                        .iter()
                        .find(|(id, _)| Some(id) == rule.profile_id.as_ref())
                        .map_or("?", |(_, n)| n.as_str());
                    format!("{}{name}", s.account_pin_prefix)
                }
            };
            egui::ComboBox::from_id_salt(("account", i))
                .selected_text(current)
                .width(210.0)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(rule.mode == AccountMode::Follow, s.account_follow)
                        .clicked()
                    {
                        rule.mode = AccountMode::Follow;
                        rule.profile_id = None;
                        changed = true;
                    }
                    if ui
                        .selectable_label(rule.mode == AccountMode::Off, s.account_off)
                        .clicked()
                    {
                        rule.mode = AccountMode::Off;
                        changed = true;
                    }
                    ui.separator();
                    for (id, name) in profiles {
                        let on = rule.mode == AccountMode::Profile
                            && rule.profile_id.as_deref() == Some(id.as_str());
                        if ui
                            .selectable_label(on, format!("{}{name}", s.account_pin_prefix))
                            .clicked()
                        {
                            rule.mode = AccountMode::Profile;
                            rule.profile_id = Some(id.clone());
                            changed = true;
                        }
                    }
                });
            if !is_online
                && ui
                    .small_button("✕")
                    .on_hover_text(s.account_forget)
                    .clicked()
            {
                forget = Some(i);
            }
        });
    }
    if let Some(i) = forget {
        rules.remove(i);
        changed = true;
    }
    changed
}

fn pick_menu(
    ui: &mut egui::Ui,
    label: &str,
    empty: &str,
    running: &[String],
    rule: &mut AutoRule,
    changed: &mut bool,
) {
    ui.menu_button("▾", |ui| {
        ui.label(RichText::new(label).size(11.0).color(theme::text_weak()));
        if running.is_empty() {
            ui.label(RichText::new(empty).size(11.0));
            return;
        }
        egui::ScrollArea::vertical()
            .max_height(260.0)
            .show(ui, |ui| {
                for name in running {
                    if ui.button(name).clicked() {
                        if !rule.pattern.trim().is_empty() {
                            rule.pattern.push('|');
                        }
                        rule.pattern.push_str(name);
                        *changed = true;
                        ui.close();
                    }
                }
            });
    });
}
