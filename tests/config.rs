use std::fs;

use discord_activity_studio::config_store::{
    ConfigStore, LoadNotice, load_from_str, migrate_v1_to_v2,
};
use discord_activity_studio::model::{
    ActivityButton, ActivityType, CURRENT_SCHEMA_VERSION, Config, DEFAULT_ACCENT, Language,
};
use serde_json::{Value, json};

fn store() -> (tempfile::TempDir, ConfigStore) {
    let dir = tempfile::tempdir().unwrap();
    let store = ConfigStore::in_dir(dir.path());
    (dir, store)
}

#[test]
fn missing_file_gives_presets_and_first_run_notice() {
    let (_d, store) = store();
    let out = store.load();
    assert_eq!(out.notices, vec![LoadNotice::FirstRun]);
    assert_eq!(
        out.config.profiles.len(),
        6 + discord_activity_studio::autorules::dev_pack_names().len()
    );
    assert_eq!(out.config.schema_version, CURRENT_SCHEMA_VERSION);
}

#[test]
fn json_save_and_load_round_trip() {
    let (dir, store) = store();
    let mut c = Config::with_presets();
    c.settings.application_id = "123456789012345678".into();
    c.settings.language = Language::English;
    c.settings.accent_color = "#22D3EE".into();
    let id = c.add_profile("Mine");
    {
        let p = c.profile_mut(&id).unwrap();
        p.activity_type = ActivityType::Competing;
        p.details = "รายละเอียด".into();
        p.show_elapsed = false;
        p.add_button(ActivityButton::new("Docs", "https://example.com/docs"));
    }
    store.save(&c).unwrap();

    let out = store.load();
    assert!(out.notices.is_empty(), "{:?}", out.notices);
    assert_eq!(out.config, c);
    // Atomic write leaves no temp file; a second save keeps a .bak of the previous file.
    assert!(!dir.path().join("config.json.tmp").exists());
    store.save(&c).unwrap();
    assert!(dir.path().join("config.json.bak").exists());
    // Written as UTF-8 JSON with the schema version.
    let text = fs::read_to_string(store.path()).unwrap();
    let v: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["schema_version"], json!(CURRENT_SCHEMA_VERSION));
    assert!(text.contains("รายละเอียด"));
}

#[test]
fn unknown_fields_are_preserved() {
    let text = json!({
        "schema_version": 2,
        "future_top": {"a": 1},
        "settings": { "application_id": "123456789012345678", "future_setting": true },
        "profiles": [ { "id": "p1", "name": "One", "future_profile_field": [1, 2],
                        "buttons": [ { "label": "L", "url": "https://x.example", "future_button": "b" } ] } ],
        "selected_profile_id": "p1"
    })
    .to_string();
    let out = load_from_str(&text);
    let saved = serde_json::to_value(&out.config).unwrap();
    assert_eq!(saved["future_top"], json!({"a": 1}));
    assert_eq!(saved["settings"]["future_setting"], json!(true));
    assert_eq!(saved["profiles"][0]["future_profile_field"], json!([1, 2]));
    assert_eq!(
        saved["profiles"][0]["buttons"][0]["future_button"],
        json!("b")
    );
}

#[test]
fn malformed_file_is_backed_up_and_defaults_load() {
    let (dir, store) = store();
    fs::write(store.path(), "{ this is not json").unwrap();
    let out = store.load();
    assert_eq!(
        out.config.profiles.len(),
        6 + discord_activity_studio::autorules::dev_pack_names().len()
    );
    let backup = match &out.notices[..] {
        [LoadNotice::Corrupt { backup: Some(b) }] => b.clone(),
        other => panic!("unexpected notices {other:?}"),
    };
    assert_eq!(fs::read_to_string(&backup).unwrap(), "{ this is not json");
    assert!(backup.starts_with(dir.path()));
    assert!(
        !store.path().exists(),
        "corrupt file moved aside, not overwritten"
    );
}

#[test]
fn non_object_json_is_treated_as_corrupt() {
    for text in ["[]", "42", "null", "\"x\""] {
        let out = load_from_str(text);
        assert!(
            matches!(out.notices[..], [LoadNotice::Corrupt { .. }]),
            "{text}"
        );
    }
}

#[test]
fn partially_bad_config_is_repaired_not_discarded() {
    let text = json!({
        "schema_version": 2,
        "settings": { "application_id": 5, "accent_color": "#12" },
        "profiles": [
            { "id": "good", "name": "Good" },
            { "id": "bad", "name": 123 },
            { "id": "good", "name": "" },
            { "id": "many", "name": "Many", "buttons": [
                {"label": "1", "url": "https://a.example"},
                {"label": "2", "url": "https://b.example"},
                {"label": "3", "url": "https://c.example"} ] }
        ],
        "selected_profile_id": "does-not-exist"
    })
    .to_string();
    let out = load_from_str(&text);
    let c = &out.config;
    assert!(matches!(
        out.notices.last(),
        Some(LoadNotice::Repaired { .. })
    ));
    assert_eq!(c.profiles.len(), 3, "invalid profile skipped");
    assert_eq!(c.profiles[0].id, "good");
    assert_ne!(c.profiles[1].id, "good", "duplicate id replaced");
    assert_eq!(c.profiles[1].name, "Profile 2", "empty name filled");
    assert_eq!(c.profiles[2].buttons.len(), 2, "buttons capped at two");
    assert_eq!(c.selected_profile_id.as_deref(), Some("good"));
    // Wrong settings type → defaults.
    assert_eq!(c.settings.accent_color, DEFAULT_ACCENT);
    assert_eq!(c.settings.application_id, "");
}

#[test]
fn migrates_version_1() {
    let v1 = json!({
        "version": 1,
        "client_id": "123456789012345678",
        "minimize_to_tray": false,
        "language": "en",
        "accent": "#4ADE80",
        "selected": "a2",
        "window": {"x": 10},
        "activities": [
            { "id": "a1", "title": "Old work", "type": "watching", "details": "Docs",
              "state": "Reading", "large_image": "logo", "large_text": "Logo",
              "timestamp": false, "enabled": true,
              "button1_label": "Site", "button1_url": "https://example.com" },
            { "id": "a2", "title": "Old game", "type": 5, "small_image": "dot", "small_text": "Online",
              "button1_label": "A", "button1_url": "https://a.example",
              "button2_label": "B", "button2_url": "https://b.example", "legacy": 1 }
        ]
    });
    let out = load_from_str(&v1.to_string());
    assert_eq!(out.notices, vec![LoadNotice::Migrated { from: 1 }]);
    let c = out.config;
    assert_eq!(c.schema_version, CURRENT_SCHEMA_VERSION);
    assert_eq!(c.settings.application_id, "123456789012345678");
    assert!(!c.settings.minimize_to_tray_on_close);
    assert_eq!(c.settings.language, Language::English);
    assert_eq!(c.settings.accent_color, "#4ADE80");
    assert_eq!(c.selected_profile_id.as_deref(), Some("a2"));
    assert_eq!(c.extra["window"], json!({"x": 10}));

    let p1 = c.profile("a1").unwrap();
    assert_eq!(p1.name, "Old work");
    assert_eq!(p1.activity_type, ActivityType::Watching);
    assert_eq!(p1.large_image_key, "logo");
    assert_eq!(p1.large_image_text, "Logo");
    assert!(!p1.show_elapsed);
    assert_eq!(
        p1.buttons,
        vec![ActivityButton::new("Site", "https://example.com")]
    );

    let p2 = c.profile("a2").unwrap();
    assert_eq!(p2.activity_type, ActivityType::Competing);
    assert_eq!(p2.small_image_text, "Online");
    assert_eq!(p2.buttons.len(), 2);
    assert_eq!(p2.extra["legacy"], json!(1));
}

#[test]
fn unversioned_file_with_activities_is_v1() {
    let migrated = migrate_v1_to_v2(json!({ "activities": [] }));
    assert_eq!(migrated["schema_version"], json!(2));
    let out = load_from_str(r#"{ "activities": [ { "title": "X" } ] }"#);
    assert_eq!(out.notices, vec![LoadNotice::Migrated { from: 1 }]);
    assert_eq!(out.config.profiles[0].name, "X");
}

#[test]
fn migrated_file_saves_as_current_version() {
    let (_d, store) = store();
    fs::write(
        store.path(),
        r#"{"version":1,"client_id":"123456789012345678","activities":[]}"#,
    )
    .unwrap();
    let out = store.load();
    store.save(&out.config).unwrap();
    let v: Value = serde_json::from_str(&fs::read_to_string(store.path()).unwrap()).unwrap();
    assert_eq!(v["schema_version"], json!(2));
    assert_eq!(v["settings"]["application_id"], json!("123456789012345678"));
    assert!(v.get("client_id").is_none());
}

#[test]
fn newer_version_is_loaded_and_backed_up() {
    let (dir, store) = store();
    let text =
        json!({ "schema_version": 99, "profiles": [ { "id": "x", "name": "X" } ] }).to_string();
    fs::write(store.path(), &text).unwrap();
    let out = store.load();
    assert_eq!(out.config.profiles[0].name, "X");
    match &out.notices[..] {
        [
            LoadNotice::NewerVersion {
                found: 99,
                backup: Some(b),
            },
        ] => {
            assert_eq!(b, &dir.path().join("config.json.v99.bak"));
            assert_eq!(fs::read_to_string(b).unwrap(), text);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn save_creates_missing_directory() {
    let dir = tempfile::tempdir().unwrap();
    let store = ConfigStore::in_dir(&dir.path().join("nested").join("DiscordActivityStudio"));
    store.save(&Config::default()).unwrap();
    assert!(store.path().exists());
}

#[test]
fn discord_target_defaults_to_all_and_round_trips() {
    use discord_activity_studio::model::DiscordTarget;
    // Old v2 files without the field get the default.
    let out = load_from_str(r#"{"schema_version":2,"settings":{},"profiles":[]}"#);
    assert_eq!(out.config.settings.discord_target, DiscordTarget::All);
    let out = load_from_str(
        r#"{"schema_version":2,"settings":{"discord_target":"first"},"profiles":[]}"#,
    );
    assert_eq!(out.config.settings.discord_target, DiscordTarget::First);
    let v = serde_json::to_value(&out.config).unwrap();
    assert_eq!(v["settings"]["discord_target"], json!("first"));
}

#[test]
fn theme_defaults_to_light_and_round_trips() {
    use discord_activity_studio::model::ThemeMode;
    let (_d, store) = store();
    assert_eq!(store.load().config.settings.theme, ThemeMode::Light);
    fs::write(
        store.path(),
        r#"{"schema_version":2,"settings":{"theme":"dark"},"profiles":[]}"#,
    )
    .unwrap();
    assert_eq!(store.load().config.settings.theme, ThemeMode::Dark);
}
