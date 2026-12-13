//! "Updates" block in Settings: manual GitHub check, download, and install of
//! a file staged in the `update` folder. See `crate::update`.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use eframe::egui::{self, RichText, TextEdit};

use super::StudioApp;
use super::theme;
use crate::i18n::Strings;
use crate::update::{self, ReleaseInfo};

enum Msg {
    Checked(Result<ReleaseInfo, String>),
    Downloaded(Result<PathBuf, String>),
}

pub struct UpdateUi {
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    busy: bool,
    release: Option<ReleaseInfo>,
    /// `Some(true)` = error text, `Some(false)` = info text.
    status: Option<(String, bool)>,
    pending: Option<PathBuf>,
    scanned: bool,
}

impl UpdateUi {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            busy: false,
            release: None,
            status: None,
            pending: None,
            scanned: false,
        }
    }
}

fn current_exe() -> Option<PathBuf> {
    std::env::current_exe().ok()
}

impl StudioApp {
    /// Receive results of the background check/download.
    pub(super) fn pump_update(&mut self, ctx: &egui::Context) {
        let exe = current_exe();
        if !self.update.scanned {
            self.update.scanned = true;
            if let Some(exe) = &exe {
                update::cleanup_old(exe);
                self.update.pending = update::pending_file(exe);
            }
        }
        while let Ok(msg) = self.update.rx.try_recv() {
            self.update.busy = false;
            match msg {
                Msg::Checked(Ok(r)) => {
                    let newer = update::is_newer(env!("CARGO_PKG_VERSION"), &r.tag);
                    self.update.status = (!newer).then(|| (String::new(), false));
                    self.update.release = newer.then_some(r);
                }
                Msg::Checked(Err(e)) => {
                    log::warn!("update check failed: {e}");
                    self.update.status = Some((e, true));
                }
                Msg::Downloaded(Ok(p)) => {
                    self.update.pending = Some(p);
                    self.update.release = None;
                    self.update.status = None;
                }
                Msg::Downloaded(Err(e)) => {
                    log::warn!("update download failed: {e}");
                    self.update.status = Some((e, true));
                }
            }
            ctx.request_repaint();
        }
    }

    pub(super) fn update_section(&mut self, ui: &mut egui::Ui, s: &'static Strings) -> bool {
        let mut repo_changed = false;
        ui.label(RichText::new(s.update_title).strong());
        ui.label(
            RichText::new(format!(
                "{}: {}",
                s.update_current,
                env!("CARGO_PKG_VERSION")
            ))
            .size(12.0),
        );

        // A staged file (dropped by hand or downloaded) can be installed.
        if let Some(p) = self.update.pending.clone() {
            ui.label(RichText::new(s.update_pending).color(theme::ok()));
            if ui.button(s.update_install).clicked() {
                match current_exe().map(|exe| update::install(&p, &exe)) {
                    Some(Ok(())) => {
                        self.restart_after_exit = true;
                        self.quitting = true;
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    other => {
                        let e = match other {
                            Some(Err(e)) => e.to_string(),
                            _ => "unknown".into(),
                        };
                        log::warn!("update install failed: {e}");
                        self.update.status =
                            Some((format!("{}: {e}", s.update_install_failed), true));
                    }
                }
            }
        }

        ui.horizontal(|ui| {
            ui.label(RichText::new(s.update_repo).size(12.0));
            repo_changed |= ui
                .add(
                    TextEdit::singleline(&mut self.core.config.settings.update_repo)
                        .desired_width(240.0),
                )
                .changed();
        });

        if self.update.busy {
            ui.label(RichText::new(s.update_checking).color(theme::text_weak()));
        } else if ui.button(s.update_check).clicked() {
            self.update.busy = true;
            self.update.status = None;
            let repo = self.core.config.settings.update_repo.clone();
            let tx = self.update.tx.clone();
            let ctx = ui.ctx().clone();
            thread::spawn(move || {
                let _ = tx.send(Msg::Checked(update::check_latest(&repo)));
                ctx.request_repaint();
            });
        }

        if let Some(r) = self.update.release.clone() {
            ui.label(
                RichText::new(format!("{}: {}", s.update_available, r.tag)).color(theme::ok()),
            );
            match r.exe_url {
                Some(url) if !self.update.busy => {
                    if ui.button(s.update_download).clicked() {
                        self.update.busy = true;
                        let tx = self.update.tx.clone();
                        let ctx = ui.ctx().clone();
                        thread::spawn(move || {
                            let res = current_exe()
                                .ok_or_else(|| "no exe path".to_string())
                                .and_then(|exe| update::download(&url, &exe));
                            let _ = tx.send(Msg::Downloaded(res));
                            ctx.request_repaint();
                        });
                    }
                }
                Some(_) => {}
                None => {
                    ui.label(RichText::new(s.update_no_exe).color(theme::warn()));
                }
            }
        }
        match &self.update.status {
            Some((e, true)) => {
                ui.label(
                    RichText::new(format!("{}: {e}", s.update_failed))
                        .size(11.0)
                        .color(theme::err()),
                );
            }
            Some((_, false)) => {
                ui.label(RichText::new(s.update_latest).color(theme::ok()));
            }
            None => {}
        }
        ui.label(
            RichText::new(s.update_hint)
                .size(11.0)
                .color(theme::text_weak()),
        );
        repo_changed
    }
}
