//! System tray icon and menu. Windows only; other platforms get a stub that
//! reports the tray as unavailable.
//!
//! Menu events arrive on the UI thread's message loop. They are forwarded
//! through a channel and the UI is woken with `request_repaint`, which makes
//! eframe call `App::logic` even while the window is hidden.

use crate::i18n::Strings;

#[derive(Debug, Clone, PartialEq)]
pub enum TrayAction {
    ToggleWindow,
    ApplyProfile(String),
    ApplySelected,
    Clear,
    SetAutostart(bool),
    Quit,
}

/// What the tray menu shows. Rebuilt only when this changes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TrayModel {
    /// (id, name, enabled)
    pub profiles: Vec<(String, String, bool)>,
    pub selected: Option<String>,
    pub autostart: Option<bool>,
    pub language_key: &'static str,
}

#[cfg(windows)]
mod imp {
    use super::{TrayAction, TrayModel};
    use crate::i18n::Strings;
    use eframe::egui;
    use std::collections::HashMap;
    use std::sync::mpsc::{self, Receiver};
    use tray_icon::menu::{
        CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu,
    };
    use tray_icon::{
        Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    };

    enum TrayMsg {
        Menu(MenuId),
        IconClicked,
    }

    pub struct Tray {
        icon: TrayIcon,
        rx: Receiver<TrayMsg>,
        actions: HashMap<MenuId, TrayAction>,
        autostart_item: Option<(MenuId, CheckMenuItem)>,
        model: Option<TrayModel>,
    }

    impl Tray {
        pub fn new(ctx: &egui::Context, accent: [u8; 3], tooltip: &str) -> Result<Self, String> {
            let (tx, rx) = mpsc::channel();
            let tx_icon = tx.clone();
            let ctx_menu = ctx.clone();
            let ctx_icon = ctx.clone();
            MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
                let _ = tx.send(TrayMsg::Menu(e.id));
                ctx_menu.request_repaint();
            })));
            TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = e
                {
                    let _ = tx_icon.send(TrayMsg::IconClicked);
                    ctx_icon.request_repaint();
                }
            }));

            let size = 32;
            let icon = Icon::from_rgba(crate::icon::icon_rgba(size, accent), size, size)
                .map_err(|e| e.to_string())?;
            let icon = TrayIconBuilder::new()
                .with_icon(icon)
                .with_tooltip(tooltip)
                .with_menu_on_left_click(false)
                .build()
                .map_err(|e| e.to_string())?;
            Ok(Self {
                icon,
                rx,
                actions: HashMap::new(),
                autostart_item: None,
                model: None,
            })
        }

        pub fn sync(&mut self, s: &Strings, model: TrayModel) {
            if self.model.as_ref() == Some(&model) {
                return;
            }
            match build_menu(s, &model) {
                Ok((menu, actions, autostart_item)) => {
                    self.icon.set_menu(Some(Box::new(menu)));
                    self.actions = actions;
                    self.autostart_item = autostart_item;
                    self.model = Some(model);
                }
                Err(e) => log::error!("tray menu: {e}"),
            }
        }

        pub fn poll(&mut self) -> Vec<TrayAction> {
            let mut out = Vec::new();
            while let Ok(msg) = self.rx.try_recv() {
                match msg {
                    TrayMsg::IconClicked => out.push(TrayAction::ToggleWindow),
                    TrayMsg::Menu(id) => {
                        if let Some((auto_id, item)) = &self.autostart_item
                            && *auto_id == id
                        {
                            // muda already flipped the check mark.
                            out.push(TrayAction::SetAutostart(item.is_checked()));
                        } else if let Some(a) = self.actions.get(&id) {
                            out.push(a.clone());
                        }
                    }
                }
            }
            out
        }

        pub fn set_tooltip(&self, text: &str) {
            let _ = self.icon.set_tooltip(Some(text));
        }
    }

    type Built = (
        Menu,
        HashMap<MenuId, TrayAction>,
        Option<(MenuId, CheckMenuItem)>,
    );

    fn build_menu(s: &Strings, m: &TrayModel) -> Result<Built, tray_icon::menu::Error> {
        let menu = Menu::new();
        let mut actions = HashMap::new();
        let mut item = |text: &str, enabled: bool, action: TrayAction| {
            let i = MenuItem::new(text, enabled, None);
            actions.insert(i.id().clone(), action);
            i
        };

        menu.append(&item(s.tray_show_hide, true, TrayAction::ToggleWindow))?;
        menu.append(&PredefinedMenuItem::separator())?;

        let sub = Submenu::new(s.tray_profiles, !m.profiles.is_empty());
        for (id, name, enabled) in &m.profiles {
            let marker = if m.selected.as_deref() == Some(id.as_str()) {
                "● "
            } else {
                "   "
            };
            sub.append(&item(
                &format!("{marker}{name}"),
                *enabled,
                TrayAction::ApplyProfile(id.clone()),
            ))?;
        }
        menu.append(&sub)?;
        menu.append(&item(
            s.tray_apply,
            m.selected.is_some(),
            TrayAction::ApplySelected,
        ))?;
        menu.append(&item(s.tray_clear, true, TrayAction::Clear))?;
        menu.append(&PredefinedMenuItem::separator())?;

        let autostart_item = match m.autostart {
            Some(on) => {
                let c = CheckMenuItem::new(s.start_with_windows, true, on, None);
                menu.append(&c)?;
                Some((c.id().clone(), c))
            }
            None => None,
        };
        menu.append(&PredefinedMenuItem::separator())?;
        menu.append(&item(s.tray_quit, true, TrayAction::Quit))?;
        Ok((menu, actions, autostart_item))
    }
}

#[cfg(not(windows))]
mod imp {
    use super::{TrayAction, TrayModel};
    use crate::i18n::Strings;
    use eframe::egui;

    pub struct Tray;

    impl Tray {
        pub fn new(_ctx: &egui::Context, _accent: [u8; 3], _tooltip: &str) -> Result<Self, String> {
            Err("system tray is only implemented on Windows".into())
        }
        pub fn sync(&mut self, _s: &Strings, _model: TrayModel) {}
        pub fn poll(&mut self) -> Vec<TrayAction> {
            Vec::new()
        }
        pub fn set_tooltip(&self, _text: &str) {}
    }
}

pub use imp::Tray;

/// Keeps `Strings` referenced on all platforms (used by the Windows menu).
pub fn tooltip(s: &Strings, live: Option<&str>) -> String {
    match live {
        Some(name) => format!("{} – {}: {name}", s.app_title, s.live_now),
        None => s.app_title.to_string(),
    }
}
