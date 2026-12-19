//! Discord Activity Studio: create and apply custom Discord Rich Presence
//! activities through Discord's local IPC. No user token is ever used.

pub mod app;
pub mod autorules;
pub mod autostart;
pub mod config_store;
pub mod core;
pub mod discord;
pub mod editor;
pub mod i18n;
pub mod icon;
pub mod logging;
pub mod lookup;
pub mod media;
pub mod model;
pub mod paths;
pub mod presets;
pub mod profiles;
pub mod report;
pub mod scanner;
pub mod update;
pub mod validation;
