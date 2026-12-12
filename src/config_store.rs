//! Loading, migrating and atomically saving `config.json`.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::model::{
    AutoRule, CURRENT_SCHEMA_VERSION, Config, DEFAULT_ACCENT, MAX_BUTTONS, Profile, Settings,
    new_profile_id, parse_hex_color,
};

pub const CONFIG_FILE_NAME: &str = "config.json";

/// Something noteworthy that happened while loading. Shown in the status bar and logged.
#[derive(Debug, Clone, PartialEq)]
pub enum LoadNotice {
    /// No config file existed; starter presets were created.
    FirstRun,
    /// The file was not valid JSON. It was moved to `backup` and defaults were used.
    Corrupt { backup: Option<PathBuf> },
    /// The file came from an older schema and was migrated in memory.
    Migrated { from: u32 },
    /// The file was written by a newer build. A copy was kept at `backup`.
    NewerVersion { found: u32, backup: Option<PathBuf> },
    /// Some parts could not be read and were replaced or skipped.
    Repaired { details: Vec<String> },
}

#[derive(Debug, Clone)]
pub struct LoadOutcome {
    pub config: Config,
    pub notices: Vec<LoadNotice>,
}

#[derive(Debug, Clone)]
pub struct ConfigStore {
    path: PathBuf,
}

impl ConfigStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn in_dir(dir: &Path) -> Self {
        Self::new(dir.join(CONFIG_FILE_NAME))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Load the configuration. Never fails: every problem is reported as a notice
    /// and the best available configuration is returned.
    pub fn load(&self) -> LoadOutcome {
        let text = match fs::read_to_string(&self.path) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return LoadOutcome {
                    config: Config::with_presets(),
                    notices: vec![LoadNotice::FirstRun],
                };
            }
            Err(e) => {
                log::error!("cannot read config: {e}");
                let backup = self.backup_corrupt();
                return LoadOutcome {
                    config: Config::with_presets(),
                    notices: vec![LoadNotice::Corrupt { backup }],
                };
            }
        };
        let mut outcome = load_from_str(&text);
        // Keep the original bytes of files we could not fully understand.
        for notice in &mut outcome.notices {
            match notice {
                LoadNotice::Corrupt { backup } => *backup = self.backup_corrupt(),
                LoadNotice::NewerVersion { found, backup } => {
                    let dest = sibling(&self.path, &format!("v{found}.bak"));
                    *backup = fs::copy(&self.path, &dest).ok().map(|_| dest);
                }
                _ => {}
            }
        }
        outcome
    }

    /// Write the configuration atomically: write a temp file in the same
    /// directory, flush it to disk, keep the previous file as `config.json.bak`,
    /// then rename the temp file over `config.json`.
    pub fn save(&self, config: &Config) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut to_write = config.clone();
        to_write.schema_version = CURRENT_SCHEMA_VERSION;
        let json = serde_json::to_string_pretty(&to_write).map_err(io::Error::other)?;

        let tmp = sibling(&self.path, "tmp");
        {
            let mut f = fs::File::create(&tmp)?;
            f.write_all(json.as_bytes())?;
            f.write_all(b"\n")?;
            f.sync_all()?;
        }
        if self.path.exists() {
            // Best effort: a failed backup must not block saving.
            let _ = fs::copy(&self.path, sibling(&self.path, "bak"));
        }
        // On Windows std::fs::rename uses MoveFileExW(MOVEFILE_REPLACE_EXISTING).
        fs::rename(&tmp, &self.path).inspect_err(|_| {
            let _ = fs::remove_file(&tmp);
        })
    }

    /// Move an unreadable config aside so it is not overwritten.
    fn backup_corrupt(&self) -> Option<PathBuf> {
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
        let dest = sibling(&self.path, &format!("corrupt-{stamp}"));
        match fs::rename(&self.path, &dest) {
            Ok(()) => Some(dest),
            Err(e) => {
                log::error!("cannot back up corrupt config: {e}");
                None
            }
        }
    }
}

/// `config.json` + `ext` → `config.json.ext`
fn sibling(path: &Path, ext: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".");
    name.push(ext);
    path.with_file_name(name)
}

/// Parse, migrate and normalise configuration text.
pub fn load_from_str(text: &str) -> LoadOutcome {
    let mut notices = Vec::new();
    let value: Value = match serde_json::from_str(text) {
        Ok(v @ Value::Object(_)) => v,
        Ok(_) | Err(_) => {
            return LoadOutcome {
                config: Config::with_presets(),
                notices: vec![LoadNotice::Corrupt { backup: None }],
            };
        }
    };

    let version = detect_version(&value);
    let value = if version < 2 {
        notices.push(LoadNotice::Migrated { from: version });
        migrate_v1_to_v2(value)
    } else {
        if version > CURRENT_SCHEMA_VERSION {
            notices.push(LoadNotice::NewerVersion {
                found: version,
                backup: None,
            });
        }
        value
    };

    let mut repairs = Vec::new();
    let mut config = lenient_config(value, &mut repairs);
    normalize(&mut config, &mut repairs);
    if !repairs.is_empty() {
        notices.push(LoadNotice::Repaired { details: repairs });
    }
    LoadOutcome { config, notices }
}

fn detect_version(value: &Value) -> u32 {
    let num = |key: &str| value.get(key).and_then(Value::as_u64);
    if let Some(v) = num("schema_version") {
        return u32::try_from(v).unwrap_or(u32::MAX);
    }
    if let Some(v) = num("version") {
        return u32::try_from(v).unwrap_or(u32::MAX);
    }
    // Unversioned files: the v1 layout used "activities", v2 always writes schema_version.
    if value.get("activities").is_some() {
        1
    } else {
        CURRENT_SCHEMA_VERSION
    }
}

/// Convert the version 1 layout (flat settings, `activities` with flat button fields)
/// into the version 2 layout. Unknown keys are carried over unchanged.
///
/// Version 1:
/// ```json
/// { "version": 1, "client_id": "…", "minimize_to_tray": true, "language": "th",
///   "accent": "#22D3EE", "selected": "id",
///   "activities": [ { "id": "…", "title": "…", "type": "playing", "details": "…",
///     "state": "…", "large_image": "…", "large_text": "…", "small_image": "…",
///     "small_text": "…", "timestamp": true, "enabled": true,
///     "button1_label": "…", "button1_url": "…", "button2_label": "…", "button2_url": "…" } ] }
/// ```
pub fn migrate_v1_to_v2(value: Value) -> Value {
    let Value::Object(mut old) = value else {
        return value;
    };
    old.remove("version");
    old.remove("schema_version");

    let mut settings = Map::new();
    let moves = [
        ("client_id", "application_id"),
        ("minimize_to_tray", "minimize_to_tray_on_close"),
        ("autostart", "start_with_windows"),
        ("restore_last", "start_with_last_profile"),
        ("accent", "accent_color"),
    ];
    for (from, to) in moves {
        if let Some(v) = old.remove(from) {
            settings.insert(to.into(), v);
        }
    }
    if let Some(lang) = old.remove("language") {
        let mapped = match lang.as_str() {
            Some("en") | Some("english") => "english",
            _ => "thai",
        };
        settings.insert("language".into(), Value::from(mapped));
    }

    let profiles: Vec<Value> = match old.remove("activities") {
        Some(Value::Array(items)) => items.into_iter().map(migrate_v1_activity).collect(),
        _ => Vec::new(),
    };

    let mut new = Map::new();
    new.insert("schema_version".into(), Value::from(2));
    new.insert("settings".into(), Value::Object(settings));
    new.insert("profiles".into(), Value::Array(profiles));
    if let Some(sel) = old.remove("selected") {
        new.insert("selected_profile_id".into(), sel);
    }
    // Whatever is left is unknown to us: preserve it at top level.
    new.extend(old);
    Value::Object(new)
}

fn migrate_v1_activity(item: Value) -> Value {
    let Value::Object(mut old) = item else {
        return item;
    };
    let mut p = Map::new();
    let renames = [
        ("id", "id"),
        ("title", "name"),
        ("enabled", "enabled"),
        ("name", "activity_name"),
        ("details", "details"),
        ("state", "state"),
        ("large_image", "large_image_key"),
        ("large_text", "large_image_text"),
        ("small_image", "small_image_key"),
        ("small_text", "small_image_text"),
        ("timestamp", "show_elapsed"),
    ];
    for (from, to) in renames {
        if let Some(v) = old.remove(from) {
            p.insert(to.into(), v);
        }
    }
    if let Some(t) = old.remove("type") {
        // v1 stored either the name or Discord's numeric code.
        let mapped = match (t.as_str(), t.as_u64()) {
            (Some(s), _) => s.to_ascii_lowercase(),
            (_, Some(2)) => "listening".into(),
            (_, Some(3)) => "watching".into(),
            (_, Some(5)) => "competing".into(),
            _ => "playing".into(),
        };
        p.insert("activity_type".into(), Value::from(mapped));
    }
    let mut buttons = Vec::new();
    for n in 1..=2 {
        let label = old.remove(&format!("button{n}_label"));
        let url = old.remove(&format!("button{n}_url"));
        if label.is_some() || url.is_some() {
            let mut b = Map::new();
            b.insert("label".into(), label.unwrap_or_else(|| Value::from("")));
            b.insert("url".into(), url.unwrap_or_else(|| Value::from("")));
            buttons.push(Value::Object(b));
        }
    }
    p.insert("buttons".into(), Value::Array(buttons));
    p.extend(old);
    Value::Object(p)
}

/// Deserialize section by section so one bad field does not discard everything.
fn lenient_config(value: Value, repairs: &mut Vec<String>) -> Config {
    let Value::Object(mut obj) = value else {
        return Config::with_presets();
    };
    let mut config = Config::default();

    obj.remove("schema_version");
    if let Some(v) = obj.remove("settings") {
        match serde_json::from_value::<Settings>(v) {
            Ok(s) => config.settings = s,
            Err(e) => repairs.push(format!("settings reset to defaults ({e})")),
        }
    }
    if let Some(v) = obj.remove("profiles") {
        match v {
            Value::Array(items) => {
                for (i, item) in items.into_iter().enumerate() {
                    match serde_json::from_value::<Profile>(item) {
                        Ok(p) => config.profiles.push(p),
                        Err(e) => repairs.push(format!("profile #{} skipped ({e})", i + 1)),
                    }
                }
            }
            _ => repairs.push("profiles was not a list; ignored".into()),
        }
    }
    if let Some(v) = obj.remove("selected_profile_id") {
        config.selected_profile_id = v.as_str().map(str::to_string);
    }
    if let Some(v) = obj.remove("auto_rules") {
        match v {
            Value::Array(items) => {
                for (i, item) in items.into_iter().enumerate() {
                    match serde_json::from_value::<AutoRule>(item) {
                        Ok(r) => config.auto_rules.push(r),
                        Err(e) => repairs.push(format!("auto rule #{} skipped ({e})", i + 1)),
                    }
                }
            }
            _ => repairs.push("auto_rules was not a list; ignored".into()),
        }
    }
    config.extra = obj;
    config
}

/// Enforce invariants the rest of the app relies on.
pub fn normalize(config: &mut Config, repairs: &mut Vec<String>) {
    config.schema_version = CURRENT_SCHEMA_VERSION;

    let mut seen = std::collections::HashSet::new();
    for (i, p) in config.profiles.iter_mut().enumerate() {
        if p.id.trim().is_empty() || !seen.insert(p.id.clone()) {
            p.id = new_profile_id();
            seen.insert(p.id.clone());
        }
        if p.name.trim().is_empty() {
            p.name = format!("Profile {}", i + 1);
        }
        if p.buttons.len() > MAX_BUTTONS {
            repairs.push(format!(
                "profile \"{}\" had {} buttons; kept the first {MAX_BUTTONS}",
                p.name,
                p.buttons.len()
            ));
            p.buttons.truncate(MAX_BUTTONS);
        }
    }

    let mut rule_ids = std::collections::HashSet::new();
    for r in &mut config.auto_rules {
        if r.id.trim().is_empty() || !rule_ids.insert(r.id.clone()) {
            r.id = new_profile_id();
            rule_ids.insert(r.id.clone());
        }
    }

    if let Some(sel) = &config.selected_profile_id
        && config.profile(sel).is_none()
    {
        config.selected_profile_id = None;
    }
    if config.selected_profile_id.is_none() {
        config.selected_profile_id = config.profiles.first().map(|p| p.id.clone());
    }

    if parse_hex_color(&config.settings.accent_color).is_none() {
        repairs.push("invalid accent colour reset".into());
        config.settings.accent_color = DEFAULT_ACCENT.into();
    }
    config.settings.application_id = config.settings.application_id.trim().to_string();
}
