//! Per-user locations. Nothing machine-specific is hard-coded.
//!
//! - Config: `%APPDATA%\DiscordActivityStudio\config.json`
//! - Logs:   `%LOCALAPPDATA%\DiscordActivityStudio\logs`
//!
//! `DISCORD_ACTIVITY_STUDIO_CONFIG_DIR` overrides the config folder (portable use, testing).

use std::path::PathBuf;

pub const APP_DIR_NAME: &str = "DiscordActivityStudio";
pub const CONFIG_DIR_ENV: &str = "DISCORD_ACTIVITY_STUDIO_CONFIG_DIR";

pub fn config_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os(CONFIG_DIR_ENV).filter(|v| !v.is_empty()) {
        return PathBuf::from(dir);
    }
    dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join(APP_DIR_NAME)
}

pub fn log_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os(CONFIG_DIR_ENV).filter(|v| !v.is_empty()) {
        return PathBuf::from(dir).join("logs");
    }
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join(APP_DIR_NAME)
        .join("logs")
}

/// File the optional VS Code extension writes (`%LOCALAPPDATA%\DiscordActivityStudio\editor-state.json`).
pub fn editor_state_file() -> PathBuf {
    if let Some(dir) = std::env::var_os(CONFIG_DIR_ENV).filter(|v| !v.is_empty()) {
        return PathBuf::from(dir).join("editor-state.json");
    }
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join(APP_DIR_NAME)
        .join("editor-state.json")
}
