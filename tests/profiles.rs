use discord_activity_studio::model::{ActivityButton, ActivityType, Config, MAX_BUTTONS, Profile};
use discord_activity_studio::presets;
use discord_activity_studio::validation::Issue;

fn config_with(names: &[&str]) -> Config {
    let mut c = Config::default();
    for n in names {
        c.add_profile(n);
    }
    c
}

#[test]
fn starter_presets_exist_and_are_editable_profiles() {
    let c = Config::with_presets();
    let names: Vec<&str> = c.profiles.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "นอน",
            "ทำงาน",
            "เล่นเกม",
            "เขียนโค้ด",
            "Claude กำลังวางแผน",
            "Codex กำลังลงมือทำ"
        ]
    );
    assert_eq!(names, presets::preset_names());
    assert_eq!(
        c.selected_profile_id.as_deref(),
        Some(c.profiles[0].id.as_str())
    );
    // Unique ids, all enabled, all valid.
    let mut ids: Vec<_> = c.profiles.iter().map(|p| &p.id).collect();
    ids.dedup();
    assert_eq!(ids.len(), 6);
    for p in &c.profiles {
        assert!(p.enabled);
        assert!(
            discord_activity_studio::validation::blocking_issues(p).is_empty(),
            "{}",
            p.name
        );
    }
}

#[test]
fn every_preset_can_be_removed() {
    let mut c = Config::with_presets();
    let ids: Vec<String> = c.profiles.iter().map(|p| p.id.clone()).collect();
    for id in ids {
        assert!(c.delete_profile(&id));
    }
    assert!(c.profiles.is_empty());
    assert_eq!(c.selected_profile_id, None);
}

#[test]
fn create_profile_selects_it_and_makes_name_unique() {
    let mut c = Config::default();
    let a = c.add_profile("Work");
    let b = c.add_profile("Work");
    let blank = c.add_profile("   ");
    assert_eq!(c.profile(&a).unwrap().name, "Work");
    assert_eq!(c.profile(&b).unwrap().name, "Work 2");
    assert_eq!(c.profile(&blank).unwrap().name, "Profile");
    assert_eq!(c.selected_profile_id.as_deref(), Some(blank.as_str()));
    assert_ne!(a, b);
}

#[test]
fn edit_profile_fields() {
    let mut c = config_with(&["A"]);
    let p = c.selected_profile_mut().unwrap();
    p.activity_type = ActivityType::Listening;
    p.details = "Lo-fi".into();
    p.state = "Focus".into();
    assert!(p.add_button(ActivityButton::new("Site", "https://example.com")));
    let p = c.selected_profile().unwrap();
    assert_eq!(p.activity_type, ActivityType::Listening);
    assert_eq!(p.details, "Lo-fi");
    assert_eq!(p.buttons.len(), 1);
}

#[test]
fn duplicate_copies_content_with_new_id_after_original() {
    let mut c = config_with(&["A", "B"]);
    let a = c.profiles[0].id.clone();
    c.profile_mut(&a).unwrap().details = "details".into();
    let copy = c.duplicate_profile(&a, "(copy)").unwrap();
    assert_eq!(c.profiles.len(), 3);
    assert_eq!(c.profiles[1].id, copy);
    assert_ne!(copy, a);
    assert_eq!(c.profiles[1].name, "A (copy)");
    assert_eq!(c.profiles[1].details, "details");
    assert_eq!(c.selected_profile_id.as_deref(), Some(copy.as_str()));
    // Duplicating again keeps names unique.
    c.duplicate_profile(&a, "(copy)").unwrap();
    assert_eq!(c.profiles[1].name, "A (copy) 2");
    assert!(c.duplicate_profile("missing", "(copy)").is_none());
}

#[test]
fn delete_moves_selection_to_neighbour() {
    let mut c = config_with(&["A", "B", "C"]);
    let ids: Vec<String> = c.profiles.iter().map(|p| p.id.clone()).collect();
    c.select_profile(&ids[1]);
    assert!(c.delete_profile(&ids[1]));
    assert_eq!(c.selected_profile_id.as_deref(), Some(ids[2].as_str()));
    // Deleting the last item selects the previous one.
    assert!(c.delete_profile(&ids[2]));
    assert_eq!(c.selected_profile_id.as_deref(), Some(ids[0].as_str()));
    // Deleting an unselected profile keeps the selection.
    let d = c.add_profile("D");
    c.select_profile(&ids[0]);
    assert!(c.delete_profile(&d));
    assert_eq!(c.selected_profile_id.as_deref(), Some(ids[0].as_str()));
    assert!(!c.delete_profile("missing"));
}

#[test]
fn rename_validates() {
    let mut c = config_with(&["A"]);
    let id = c.profiles[0].id.clone();
    assert_eq!(c.rename_profile(&id, "  New name  "), Ok(()));
    assert_eq!(c.profiles[0].name, "New name");
    assert_eq!(c.rename_profile(&id, "   "), Err(Issue::Required));
    assert_eq!(
        c.rename_profile(&id, &"x".repeat(65)),
        Err(Issue::TooLong { max: 64 })
    );
    assert_eq!(
        c.rename_profile("missing", "x"),
        Err(Issue::ProfileNotFound)
    );
    assert_eq!(c.profiles[0].name, "New name");
}

#[test]
fn select_and_clear_selection() {
    let mut c = config_with(&["A", "B"]);
    let a = c.profiles[0].id.clone();
    assert!(c.select_profile(&a));
    assert_eq!(c.selected_profile().unwrap().name, "A");
    assert!(!c.select_profile("missing"));
    assert_eq!(c.selected_profile().unwrap().name, "A");
    c.clear_selection();
    assert!(c.selected_profile().is_none());
}

#[test]
fn move_profile_reorders() {
    let mut c = config_with(&["A", "B", "C"]);
    let b = c.profiles[1].id.clone();
    assert!(c.move_profile(&b, -1));
    assert_eq!(c.profiles[0].name, "B");
    assert!(!c.move_profile(&b, -1));
    assert!(c.move_profile(&b, 2));
    assert_eq!(c.profiles[2].name, "B");
    assert!(!c.move_profile(&b, 1));
}

#[test]
fn add_button_stops_at_two() {
    let mut p = Profile::new("P");
    assert!(p.add_button(ActivityButton::new("1", "https://a.example")));
    assert!(p.add_button(ActivityButton::new("2", "https://b.example")));
    assert!(!p.add_button(ActivityButton::new("3", "https://c.example")));
    assert_eq!(p.buttons.len(), MAX_BUTTONS);
}
