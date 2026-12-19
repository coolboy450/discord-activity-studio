//! egui/eframe application shell.

mod auto_view;
mod fonts;
pub mod theme;
pub mod tray;
mod update_view;
pub(crate) mod views;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, ViewportCommand};

use crate::autostart::{self, Autostart};
use crate::config_store::ConfigStore;
use crate::core::{AppCore, AppError};
use crate::discord::{IpcEvent, IpcEventKind, IpcWorker, MultiClient};
use crate::i18n::{self, Strings};
use crate::model::{DEFAULT_ACCENT, DiscordTarget, ThemeMode, parse_hex_color};
use crate::scanner;
use crate::validation::Issue;
use tray::{Tray, TrayAction, TrayModel};

/// A short-lived message shown in the bottom-right corner.
pub struct Toast {
    pub text: String,
    pub error: bool,
    pub until: Instant,
}

#[derive(Debug, Clone, Default)]
pub struct StartupOptions {
    /// Started by Windows at login (`--minimized`): stay in the tray.
    pub start_hidden: bool,
}

pub struct StudioApp {
    core: AppCore,
    ipc_events: Receiver<IpcEvent>,
    send_to_all: Arc<AtomicBool>,
    autostart: Box<dyn Autostart>,
    /// `None` when the platform has no autostart support.
    autostart_state: Option<bool>,
    tray: Option<Tray>,
    tray_error: Option<String>,
    window_visible: bool,
    quitting: bool,
    exit_cleanup_done: bool,
    show_settings: bool,
    show_auto: bool,
    editor_tab: views::EditorTab,
    profile_filter: String,
    toasts: Vec<Toast>,
    seen_error: Option<AppError>,
    show_music: bool,
    update: update_view::UpdateUi,
    restart_after_exit: bool,
    media_enabled: Arc<AtomicBool>,
    media_filter: Arc<std::sync::Mutex<String>>,
    media_events: Receiver<Option<crate::media::NowPlaying>>,
    lookup_tx: std::sync::mpsc::Sender<crate::lookup::LookupRequest>,
    lookup_results: Receiver<crate::lookup::LookupResult>,
    editor_enabled: Arc<AtomicBool>,
    editor_filter: Arc<std::sync::Mutex<String>>,
    editor_events: Receiver<crate::editor::EditorInfo>,
    auto_status: Option<String>,
    scan_enabled: Arc<AtomicBool>,
    scan_events: Receiver<Vec<String>>,
    confirm_delete: Option<String>,
    /// Rename buffer: (profile id, text being edited, last validation issue).
    name_edit: Option<(String, String, Option<Issue>)>,
    applied_accent: Option<([u8; 3], bool)>,
}

impl StudioApp {
    pub fn new(cc: &eframe::CreationContext<'_>, store: ConfigStore, opts: StartupOptions) -> Self {
        let ctx = cc.egui_ctx.clone();
        if let Some(font) = fonts::install_thai_fallback(&ctx) {
            log::info!("Thai fallback font: {font}");
        } else {
            log::warn!("no Thai font found; relying on eframe system font fallback");
        }

        let repaint_ctx = ctx.clone();
        let send_to_all = Arc::new(AtomicBool::new(true));
        let (worker, ipc_events) = IpcWorker::spawn(
            MultiClient::system(send_to_all.clone()),
            Box::new(move || repaint_ctx.request_repaint()),
        );
        let scan_enabled = Arc::new(AtomicBool::new(false));
        let scan_ctx = ctx.clone();
        let scan_events = scanner::spawn(
            scan_enabled.clone(),
            Box::new(move || scan_ctx.request_repaint()),
        );
        let media_enabled = Arc::new(AtomicBool::new(false));
        let media_filter = Arc::new(std::sync::Mutex::new(String::new()));
        let media_ctx = ctx.clone();
        let media_events = crate::media::spawn(
            media_enabled.clone(),
            media_filter.clone(),
            Box::new(move || media_ctx.request_repaint()),
        );
        let editor_enabled = Arc::new(AtomicBool::new(false));
        let editor_filter = Arc::new(std::sync::Mutex::new(String::new()));
        let editor_ctx = ctx.clone();
        let editor_events = crate::editor::spawn(
            editor_enabled.clone(),
            editor_filter.clone(),
            Box::new(move || editor_ctx.request_repaint()),
        );
        let lookup_ctx = ctx.clone();
        let (lookup_tx, lookup_results) =
            crate::lookup::spawn(Box::new(move || lookup_ctx.request_repaint()));
        let mut core = AppCore::load(store, Box::new(worker));
        send_to_all.store(
            core.config.settings.discord_target == DiscordTarget::All,
            Ordering::Relaxed,
        );

        let autostart = autostart::system();
        let autostart_state = if autostart.is_supported() {
            match autostart.is_enabled() {
                Ok(on) => {
                    // The registry is the source of truth.
                    if core.config.settings.start_with_windows != on {
                        core.config.settings.start_with_windows = on;
                        core.mark_changed();
                    }
                    Some(on)
                }
                Err(e) => {
                    core.last_error = Some(AppError::Autostart(e));
                    Some(false)
                }
            }
        } else {
            None
        };

        let accent = accent_rgb(&core.config.settings.accent_color);
        let s = i18n::strings(core.config.settings.language);
        let (tray, tray_error) = match Tray::new(&ctx, accent, s.app_title) {
            Ok(t) => (Some(t), None),
            Err(e) => {
                log::warn!("tray unavailable: {e}");
                (None, Some(e))
            }
        };

        let window_visible = !(opts.start_hidden && tray.is_some());
        if !window_visible {
            log::info!("starting hidden in the tray");
        } else if opts.start_hidden {
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        }

        if let Some(Err(b)) = core.startup_apply() {
            log::warn!("startup apply blocked: {b:?}");
        }

        Self {
            core,
            ipc_events,
            send_to_all,
            autostart,
            autostart_state,
            tray,
            tray_error,
            window_visible,
            quitting: false,
            exit_cleanup_done: false,
            show_settings: false,
            show_auto: false,
            editor_tab: views::EditorTab::default(),
            profile_filter: String::new(),
            toasts: Vec::new(),
            seen_error: None,
            show_music: false,
            update: update_view::UpdateUi::new(),
            restart_after_exit: false,
            media_enabled,
            media_filter,
            media_events,
            lookup_tx,
            lookup_results,
            editor_enabled,
            editor_filter,
            editor_events,
            auto_status: None,
            scan_enabled,
            scan_events,
            confirm_delete: None,
            name_edit: None,
            applied_accent: None,
        }
    }

    fn s(&self) -> &'static Strings {
        i18n::strings(self.core.config.settings.language)
    }

    fn accent(&self) -> Color32 {
        theme::accent_color(accent_rgb(&self.core.config.settings.accent_color))
    }

    pub(crate) fn push_toast(&mut self, text: String, error: bool) {
        let secs = if error { 7 } else { 3 };
        self.toasts.push(Toast {
            text,
            error,
            until: Instant::now() + Duration::from_secs(secs),
        });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    /// Feed song and lookup results into the core and keep the reader's switches current.
    fn pump_media(&mut self, ctx: &egui::Context) {
        let s = &self.core.config.settings;
        let wanted = self.show_music
            || self.core.live_uses_media()
            || self
                .core
                .config
                .selected_profile()
                .is_some_and(|p| p.use_now_playing);
        self.media_enabled.store(wanted, Ordering::Relaxed);
        if let Ok(mut f) = self.media_filter.lock()
            && *f != s.media_app_filter
        {
            f.clone_from(&s.media_app_filter);
        }
        let mut latest = None;
        while let Ok(np) = self.media_events.try_recv() {
            latest = Some(np);
        }
        if let Some(np) = latest {
            self.core.handle_now_playing(np);
        }
        for req in std::mem::take(&mut self.core.media.outbox) {
            let _ = self.lookup_tx.send(req);
        }
        while let Ok(r) = self.lookup_results.try_recv() {
            self.core.handle_lookup(r);
        }
        self.core.tick_media();
        let editor_wanted = self
            .core
            .config
            .selected_profile()
            .is_some_and(|p| p.use_editor)
            || self
                .core
                .live
                .as_ref()
                .and_then(|l| self.core.config.profile(&l.profile_id))
                .is_some_and(|p| p.use_editor);
        self.editor_enabled.store(editor_wanted, Ordering::Relaxed);
        if let Ok(mut f) = self.editor_filter.lock()
            && *f != self.core.config.settings.editor_app_filter
        {
            f.clone_from(&self.core.config.settings.editor_app_filter);
        }
        while let Ok(info) = self.editor_events.try_recv() {
            self.core.handle_editor(info);
        }
        if wanted && self.core.media.now.as_ref().is_some_and(|n| n.playing) {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
    }

    fn profile_name(&self, id: &str) -> String {
        self.core
            .config
            .profile(id)
            .map_or_else(|| "?".to_string(), |p| p.name.clone())
    }

    fn toast_for_event(&mut self, kind: &IpcEventKind) {
        let s = self.s();
        match kind {
            IpcEventKind::Applied { profile_id } => {
                let name = self.profile_name(profile_id);
                self.push_toast(s.toast_applied.replace("{name}", &name), false);
            }
            IpcEventKind::Cleared => self.push_toast(s.toast_cleared.to_string(), false),
            IpcEventKind::Failed { op, error } => {
                let text = format!(
                    "{}: {}",
                    i18n::op_name(s, *op),
                    i18n::ipc_error_text(s, error)
                );
                self.push_toast(text, true);
            }
            _ => {}
        }
    }

    fn toast_for_auto(&mut self, action: &crate::autorules::AutoAction) {
        use crate::autorules::AutoAction;
        let s = self.s();
        match action {
            AutoAction::Apply { profile_id, .. } => {
                let name = self.profile_name(profile_id);
                self.push_toast(s.toast_auto.replace("{name}", &name), false);
            }
            AutoAction::Restore => self.push_toast(s.toast_auto_back.to_string(), false),
            AutoAction::Nothing => {}
        }
    }

    fn set_window_visible(&mut self, ctx: &egui::Context, visible: bool) {
        self.window_visible = visible;
        ctx.send_viewport_cmd(ViewportCommand::Visible(visible));
        if visible {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
    }

    fn request_quit(&mut self, ctx: &egui::Context) {
        self.quitting = true;
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }

    fn set_autostart(&mut self, on: bool) {
        match self.autostart.set_enabled(on) {
            Ok(()) => {
                self.autostart_state = Some(on);
                self.core.config.settings.start_with_windows = on;
                self.core.mark_changed();
            }
            Err(e) => {
                log::error!("autostart: {e}");
                self.core.last_error = Some(AppError::Autostart(e));
                self.autostart_state = self.autostart.is_enabled().ok();
            }
        }
    }

    fn handle_tray(&mut self, ctx: &egui::Context) {
        let Some(tray) = self.tray.as_mut() else {
            return;
        };
        for action in tray.poll() {
            match action {
                TrayAction::ToggleWindow => self.set_window_visible(ctx, !self.window_visible),
                TrayAction::ApplyProfile(id) => {
                    let _ = self.core.apply_profile(&id);
                    self.core.mark_changed(); // selection changed
                }
                TrayAction::ApplySelected => {
                    let _ = self.core.apply_selected();
                }
                TrayAction::Clear => self.core.clear(),
                TrayAction::SetAutostart(on) => self.set_autostart(on),
                TrayAction::Quit => self.request_quit(ctx),
            }
        }
    }

    fn sync_tray(&mut self) {
        let s = self.s();
        let live_name = self
            .core
            .live
            .as_ref()
            .and_then(|l| self.core.config.profile(&l.profile_id))
            .map(|p| p.name.clone());
        let model = TrayModel {
            profiles: self
                .core
                .config
                .profiles
                .iter()
                .map(|p| (p.id.clone(), p.name.clone(), p.enabled))
                .collect(),
            selected: self.core.config.selected_profile_id.clone(),
            autostart: self.autostart_state,
            language_key: s.apply,
        };
        if let Some(tray) = self.tray.as_mut() {
            tray.sync(s, model);
            tray.set_tooltip(&tray::tooltip(s, live_name.as_deref()));
        }
    }

    /// Save and stop the IPC worker, waiting briefly so Discord gets the clear.
    fn exit_cleanup(&mut self) {
        if self.exit_cleanup_done {
            return;
        }
        self.exit_cleanup_done = true;
        if self.core.is_dirty() {
            self.core.save_now();
        }
        self.core.shutdown_ipc();
        let deadline = Instant::now() + Duration::from_millis(1500);
        while let Some(left) = deadline.checked_duration_since(Instant::now()) {
            match self.ipc_events.recv_timeout(left) {
                Ok(ev) if ev.kind == IpcEventKind::ShutdownComplete => break,
                Ok(_) => {}
                Err(_) => break,
            }
        }
        // Dropping the tray removes the icon from the notification area.
        self.tray = None;
        log::info!("exit");
        if self.restart_after_exit
            && let Ok(exe) = std::env::current_exe()
        {
            let _ = std::process::Command::new(exe).spawn();
        }
    }
}

pub fn accent_rgb(hex: &str) -> [u8; 3] {
    parse_hex_color(hex)
        .or_else(|| parse_hex_color(DEFAULT_ACCENT))
        .unwrap_or([45, 212, 191])
}

impl eframe::App for StudioApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(ev) = self.ipc_events.try_recv() {
            self.toast_for_event(&ev.kind);
            self.core.handle_event(ev);
        }
        self.scan_enabled
            .store(self.core.config.settings.auto_switch, Ordering::Relaxed);
        let mut latest_scan = None;
        while let Ok(names) = self.scan_events.try_recv() {
            latest_scan = Some(names);
        }
        if let Some(names) = latest_scan {
            let action = self.core.handle_scan(names);
            self.toast_for_auto(&action);
        }
        self.pump_media(ctx);
        self.pump_update(ctx);
        self.handle_tray(ctx);

        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            let to_tray =
                self.core.config.settings.minimize_to_tray_on_close && self.tray.is_some();
            if to_tray {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.set_window_visible(ctx, false);
            } else {
                self.quitting = true;
            }
        }
        if self.quitting {
            self.exit_cleanup();
            return;
        }

        self.send_to_all.store(
            self.core.config.settings.discord_target == DiscordTarget::All,
            Ordering::Relaxed,
        );
        // Blocked actions, save and autostart errors also pop up (IPC errors already did).
        match self.core.last_error.clone() {
            Some(e) if !matches!(e, AppError::Ipc { .. }) => {
                if self.seen_error.as_ref() != Some(&e) {
                    let text = i18n::app_error_text(self.s(), &e);
                    self.push_toast(text, true);
                    self.seen_error = Some(e);
                }
            }
            Some(_) => {}
            None => self.seen_error = None,
        }
        self.core.tick(Instant::now());
        let now = Instant::now();
        self.toasts.retain(|t| t.until > now);
        if !self.toasts.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        if self.core.is_dirty() {
            ctx.request_repaint_after(crate::core::SAVE_DEBOUNCE);
        }

        let accent = accent_rgb(&self.core.config.settings.accent_color);
        let dark = self.core.config.settings.theme == ThemeMode::Dark;
        if self.applied_accent != Some((accent, dark)) {
            theme::set_dark(dark);
            theme::apply(ctx, theme::accent_color(accent));
            self.applied_accent = Some((accent, dark));
        }
        self.sync_tray();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.exit_cleanup();
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        theme::bg().to_normalized_gamma_f32()
    }
}
