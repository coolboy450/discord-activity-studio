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

/// Light or dark interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    Light,
    Dark,
}

/// How one Discord account (one running Discord client) gets its activity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountMode {
    /// Show whatever profile is being applied (the default).
    #[default]
    Follow,
    /// Always show one fixed profile on this account.
    Profile,
    /// Never show anything on this account.
    Off,
}

/// Per-account choice. `account_id` is Discord's user id (or `pipe-N` when unknown).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AccountRule {
    pub account_id: String,
    /// Last seen display name, for the list in Settings.
    pub name: String,
    pub mode: AccountMode,
    /// Used when `mode` is `profile`.
    pub profile_id: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// "When this app is running, show that profile."
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoRule {
    pub id: String,
    /// Process names separated by `|` or `,`, case-insensitive, `*` allowed
    /// (e.g. `Code.exe|Code - Insiders.exe`). `.exe` may be left out.
    pub pattern: String,
    pub profile_id: String,
    pub enabled: bool,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for AutoRule {
    fn default() -> Self {
        Self {
            id: String::new(),
            pattern: String::new(),
            profile_id: String::new(),
            enabled: true,
            extra: Map::new(),
        }
    }
}

impl AutoRule {
    pub fn new(pattern: impl Into<String>, profile_id: impl Into<String>) -> Self {
        Self {
            id: new_profile_id(),
            pattern: pattern.into(),
            profile_id: profile_id.into(),
            ..Self::default()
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
    /// Fill `{title}` `{artist}` `{album}` `{cover}` `{lyric}` from the song playing now
    /// and show a progress bar instead of elapsed time.
    pub use_now_playing: bool,
    /// Fill `{file}` `{workspace}` `{lang}` from the focused editor window (VS Code).
    pub use_editor: bool,
    /// The elapsed timer starts already at this many seconds.
    pub elapsed_offset_secs: u64,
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
            use_now_playing: false,
            use_editor: false,
            elapsed_offset_secs: 0,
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
    /// Switch profiles automatically when a matching app starts or stops.
    pub auto_switch: bool,
    /// Look up album art online (iTunes) for `{cover}`. Off by default.
    pub lookup_cover: bool,
    /// Look up synced lyrics online (LRCLIB). Off by default.
    pub lookup_lyrics: bool,
    /// Only read tracks from apps whose id contains this text (empty = any app).
    pub media_app_filter: String,
    /// GitHub `owner/name` checked by the manual "check for updates" button.
    pub update_repo: String,
    /// Read file/workspace names only from programs whose exe name contains this.
    pub editor_app_filter: String,
    pub theme: ThemeMode,
    pub accounts: Vec<AccountRule>,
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
            auto_switch: false,
            lookup_cover: false,
            lookup_lyrics: false,
            media_app_filter: "spotify".into(),
            update_repo: "coolboy450/discord-activity-studio".into(),
            editor_app_filter: "code".into(),
            theme: ThemeMode::Light,
            accounts: Vec::new(),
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
    pub auto_rules: Vec<AutoRule>,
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
            auto_rules: Vec::new(),
            extra: Map::new(),
        }
    }
}

impl Config {
    /// First-launch configuration: the editable starter presets plus the dev pack and its rules.
    pub fn with_presets() -> Self {
        let mut config = Self {
            profiles: crate::presets::starter_presets(),
            ..Self::default()
        };
        config.add_dev_pack();
        config.selected_profile_id = config.profiles.first().map(|p| p.id.clone());
        config
    }
}
