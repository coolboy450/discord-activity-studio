use discord_activity_studio::autorules::{
    AutoAction, AutoState, dev_pack_names, glob_match, pick_rule, rule_matches,
};
use discord_activity_studio::model::{AutoRule, Config};

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn glob_is_case_insensitive_and_allows_missing_exe() {
    assert!(glob_match("Code.exe", "code.EXE"));
    assert!(glob_match("code", "Code.exe"));
    assert!(glob_match("Godot*", "Godot_v4.3-stable_win64.exe"));
    assert!(glob_match("*studio*", "My Studio App.exe"));
    assert!(!glob_match("code", "codex.exe"));
    assert!(!glob_match("", "anything.exe"));
    assert!(!glob_match("Code.exe", "Code - Insiders.exe"));
}

#[test]
fn pattern_lists_split_on_pipe_and_comma() {
    let r = AutoRule::new("a.exe | b.exe, c", "p");
    assert!(rule_matches(&r, &names(&["B.EXE"])));
    assert!(rule_matches(&r, &names(&["c.exe"])));
    assert!(!rule_matches(&r, &names(&["d.exe"])));
}

fn config_with_rules() -> (Config, String, String) {
    let mut c = Config::default();
    let a = c.add_profile("A");
    let b = c.add_profile("B");
    c.auto_rules.push(AutoRule::new("first.exe", a.clone()));
    c.auto_rules.push(AutoRule::new("second.exe", b.clone()));
    (c, a, b)
}

#[test]
fn first_matching_rule_in_list_order_wins() {
    let (c, a, _b) = config_with_rules();
    let r = pick_rule(&c, &names(&["second.exe", "first.exe"])).unwrap();
    assert_eq!(r.profile_id, a);
}

#[test]
fn disabled_rules_and_disabled_or_missing_profiles_are_skipped() {
    let (mut c, a, b) = config_with_rules();
    c.auto_rules[0].enabled = false;
    let r = pick_rule(&c, &names(&["first.exe", "second.exe"])).unwrap();
    assert_eq!(r.profile_id, b);
    c.profile_mut(&b).unwrap().enabled = false;
    assert!(pick_rule(&c, &names(&["first.exe", "second.exe"])).is_none());
    c.auto_rules[0].enabled = true;
    c.delete_profile(&a);
    assert!(c.auto_rules.iter().all(|r| r.profile_id != a));
}

#[test]
fn state_is_edge_triggered() {
    let (c, a, b) = config_with_rules();
    let mut s = AutoState::default();
    assert_eq!(s.evaluate(&c, &names(&["x.exe"])), AutoAction::Nothing);
    let first = s.evaluate(&c, &names(&["first.exe"]));
    assert!(matches!(&first, AutoAction::Apply { profile_id, .. } if *profile_id == a));
    // Still running: nothing new to do (so a manual Apply is not overridden).
    assert_eq!(s.evaluate(&c, &names(&["first.exe"])), AutoAction::Nothing);
    // Another app wins only if it comes earlier in the list; here first.exe still wins.
    assert_eq!(
        s.evaluate(&c, &names(&["first.exe", "second.exe"])),
        AutoAction::Nothing
    );
    let second = s.evaluate(&c, &names(&["second.exe"]));
    assert!(matches!(&second, AutoAction::Apply { profile_id, .. } if *profile_id == b));
    assert_eq!(s.evaluate(&c, &names(&[])), AutoAction::Restore);
    assert_eq!(s.evaluate(&c, &names(&[])), AutoAction::Nothing);
}

#[test]
fn dev_pack_is_idempotent_and_keeps_user_edits() {
    let mut c = Config::default();
    let added = c.add_dev_pack();
    assert_eq!(added, dev_pack_names().len());
    assert_eq!(c.auto_rules.len(), added);
    let vscode = c
        .profiles
        .iter()
        .find(|p| p.name == "VS Code")
        .unwrap()
        .id
        .clone();
    c.profile_mut(&vscode).unwrap().details = "mine".into();
    assert_eq!(c.add_dev_pack(), 0);
    assert_eq!(c.auto_rules.len(), added);
    assert_eq!(c.profile(&vscode).unwrap().details, "mine");
    // Deleting a profile removes its rule; the pack can restore it.
    c.delete_profile(&vscode);
    assert_eq!(c.auto_rules.len(), added - 1);
    assert_eq!(c.add_dev_pack(), 1);
    assert_eq!(c.auto_rules.len(), added);
}

#[test]
fn dev_pack_profiles_validate() {
    let mut c = Config::default();
    c.add_dev_pack();
    for p in &c.profiles {
        assert!(
            discord_activity_studio::validation::blocking_issues(p).is_empty(),
            "{}",
            p.name
        );
    }
}
