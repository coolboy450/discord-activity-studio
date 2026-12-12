//! Configuration data model (schema version 2).
//!
//! Every struct keeps unknown JSON keys in an `extra` map (`#[serde(flatten)]`)
//! so that fields written by a newer build, or added by hand, survive a
//! load/save round trip.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Schema version written by this build.
pub const CURRENT_SCHEMA_VERSION: u32 = 2;

/// Discord allows at most two buttons on an activity.
pub const MAX_BUTTONS: usize = 2;

/// Activity types that Discord accepts from Rich Presence clients.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityType {
    #[default]
    Playing,
    Listening,
    Watching,
    Competing,
}

impl ActivityType {
    pub const ALL: [ActivityType; 4] = [
        ActivityType::Playing,
        ActivityType::Listening,
        ActivityType::Watching,
        ActivityType::Competing,
    ];

    /// Numeric value used in the Discord activity object.
    pub fn discord_code(self) -> u8 {
        match self {
            ActivityType::Playing => 0,
            ActivityType::Listening => 2,
            ActivityType::Watching => 3,
            ActivityType::Competing => 5,
        }
    }
}

/// Interface language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    Thai,
    English,
}

/// Which running Discord clients receive the activity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscordTarget {
    /// Every Discord client found on this PC (Stable, PTB, Canary, extra instances).
    #[default]
    All,
    /// Only the first client that answers.
    First,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ActivityButton {
    pub label: String,
    pub url: String,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl ActivityButton {
    pub fn new(label: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            url: url.into(),
            extra: Map::new(),
        }
    }
}

/// One saved activity profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    /// Stable identifier (UUID v4 string).
    pub id: String,
    /// Name shown in the profile list and the tray menu.
    pub name: String,
    /// Disabled profiles stay saved but cannot be applied.
    pub enabled: bool,
    pub activity_type: ActivityType,
    /// Optional activity name. Discord usually shows the application name instead.
    pub activity_name: String,
    pub details: String,
    pub state: String,
    pub large_image_key: String,
    pub large_image_text: String,
    pub small_image_key: String,
    pub small_image_text: String,
    /// Show an "elapsed" timer that starts when the profile is applied.
    pub show_elapsed: bool,
    /// At most [`MAX_BUTTONS`] buttons.
    pub buttons: Vec<ActivityButton>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            enabled: true,
            activity_type: ActivityType::Playing,
            activity_name: String::new(),
            details: String::new(),
            state: String::new(),
            large_image_key: String::new(),
            large_image_text: String::new(),
            small_image_key: String::new(),
            small_image_text: String::new(),
            show_elapsed: true,
            buttons: Vec::new(),
            extra: Map::new(),
        }
    }
}

impl Profile {
    /// A blank, enabled profile with a fresh id.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: new_profile_id(),
            name: name.into(),
            ..Self::default()
        }
    }

    /// Add a button if fewer than [`MAX_BUTTONS`] exist. Returns `false` when full.
    pub fn add_button(&mut self, button: ActivityButton) -> bool {
        if self.buttons.len() >= MAX_BUTTONS {
            return false;
        }
        self.buttons.push(button);
        true
    }
}

pub fn new_profile_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// User settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Discord Application ID (a public snowflake, not a secret).
    pub application_id: String,
    pub start_with_windows: bool,
    /// Apply the last selected profile automatically at startup.
    pub start_with_last_profile: bool,
    pub minimize_to_tray_on_close: bool,
    pub discord_target: DiscordTarget,
    pub language: Language,
    /// Accent colour as `#RRGGBB`.
    pub accent_color: String,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

pub const DEFAULT_ACCENT: &str = "#2DD4BF";

/// Accent presets offered in Settings (name, hex).
pub const ACCENT_PRESETS: [(&str, &str); 6] = [
    ("Teal", "#2DD4BF"),
    ("Cyan", "#22D3EE"),
    ("Green", "#4ADE80"),
    ("Blurple", "#7C8CF8"),
    ("Amber", "#FBBF24"),
    ("Red", "#F87171"),
];

impl Default for Settings {
    fn default() -> Self {
        Self {
            application_id: String::new(),
            start_with_windows: false,
            start_with_last_profile: false,
            minimize_to_tray_on_close: true,
            discord_target: DiscordTarget::All,
            language: Language::Thai,
            accent_color: DEFAULT_ACCENT.to_string(),
            extra: Map::new(),
        }
    }
}

/// Parse `#RRGGBB` (case-insensitive, `#` optional) into RGB bytes.
pub fn parse_hex_color(s: &str) -> Option<[u8; 3]> {
    let hex = s.trim().trim_start_matches('#');
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

pub fn format_hex_color(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

/// Whole configuration file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub schema_version: u32,
    pub settings: Settings,
    pub profiles: Vec<Profile>,
    pub selected_profile_id: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for Config {
    /// An empty configuration. Use [`Config::with_presets`] for first launch.
    fn default() -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            settings: Settings::default(),
            profiles: Vec::new(),
            selected_profile_id: None,
            extra: Map::new(),
        }
    }
}

impl Config {
    /// First-launch configuration with the editable starter presets.
    pub fn with_presets() -> Self {
        let profiles = crate::presets::starter_presets();
        let selected_profile_id = profiles.first().map(|p| p.id.clone());
        Self {
            profiles,
            selected_profile_id,
            ..Self::default()
        }
    }
}
