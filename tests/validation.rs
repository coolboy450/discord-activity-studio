use discord_activity_studio::model::{ActivityButton, Profile};
use discord_activity_studio::validation::{
    Field, Issue, Severity, blocking_issues, validate_application_id, validate_button_url,
    validate_profile,
};

#[test]
fn application_id() {
    assert_eq!(validate_application_id("123456789012345678"), Ok(()));
    assert_eq!(validate_application_id(" 12345678901234567 "), Ok(()));
    assert_eq!(validate_application_id("18446744073709551615"), Ok(()));
    assert_eq!(validate_application_id(""), Err(Issue::Required));
    assert_eq!(
        validate_application_id("12345"),
        Err(Issue::ApplicationIdLength)
    );
    assert_eq!(
        validate_application_id("123456789012345678901"),
        Err(Issue::ApplicationIdLength)
    );
    assert_eq!(
        validate_application_id("99999999999999999999"),
        Err(Issue::ApplicationIdLength)
    );
    assert_eq!(
        validate_application_id("12345678901234567a"),
        Err(Issue::ApplicationIdNotNumeric)
    );
    assert_eq!(
        validate_application_id("-12345678901234567"),
        Err(Issue::ApplicationIdNotNumeric)
    );
    // Something that looks like a token is rejected as an Application ID.
    assert_eq!(
        validate_application_id("MTA0NjY4.Gx1Yz2.abcdefghijklmnopqrstuvwxyz"),
        Err(Issue::ApplicationIdNotNumeric)
    );
}

#[test]
fn button_urls_must_be_https() {
    assert_eq!(validate_button_url("https://example.com"), Ok(()));
    assert_eq!(validate_button_url("https://example.com/a?b=c#d"), Ok(()));
    assert_eq!(validate_button_url("  https://example.com  "), Ok(()));
    assert_eq!(validate_button_url(""), Err(Issue::Required));
    assert_eq!(
        validate_button_url("http://example.com"),
        Err(Issue::UrlUnsafeScheme)
    );
    assert_eq!(
        validate_button_url("javascript:alert(1)"),
        Err(Issue::UrlUnsafeScheme)
    );
    assert_eq!(
        validate_button_url("file:///C:/Windows"),
        Err(Issue::UrlUnsafeScheme)
    );
    assert_eq!(
        validate_button_url("data:text/html,hi"),
        Err(Issue::UrlUnsafeScheme)
    );
    assert_eq!(validate_button_url("example.com"), Err(Issue::UrlInvalid));
    assert_eq!(validate_button_url("https://"), Err(Issue::UrlInvalid));
    assert_eq!(
        validate_button_url("https://exa mple.com"),
        Err(Issue::UrlInvalid)
    );
    assert_eq!(
        validate_button_url("https://user:pw@example.com"),
        Err(Issue::UrlInvalid)
    );
    let long = format!("https://example.com/{}", "a".repeat(600));
    assert_eq!(validate_button_url(&long), Err(Issue::TooLong { max: 512 }));
}

fn valid_profile() -> Profile {
    Profile {
        details: "Writing Rust".into(),
        state: "Focused".into(),
        ..Profile::new("Code")
    }
}

#[test]
fn valid_profile_has_no_issues() {
    assert!(validate_profile(&valid_profile()).is_empty());
    // Every optional field may be empty.
    assert!(validate_profile(&Profile::new("Bare")).is_empty());
}

#[test]
fn text_length_limits() {
    let mut p = valid_profile();
    p.details = "x".into();
    p.state = "ก".repeat(129);
    p.activity_name = "ก".repeat(128);
    let issues = validate_profile(&p);
    assert!(
        issues
            .iter()
            .any(|i| i.field == Field::Details && i.issue == Issue::TooShort { min: 2 })
    );
    assert!(
        issues
            .iter()
            .any(|i| i.field == Field::State && i.issue == Issue::TooLong { max: 128 })
    );
    assert!(!issues.iter().any(|i| i.field == Field::ActivityName));
    p.name = String::new();
    assert!(
        validate_profile(&p)
            .iter()
            .any(|i| i.field == Field::ProfileName && i.issue == Issue::Required)
    );
}

#[test]
fn control_characters_rejected() {
    let mut p = valid_profile();
    p.details = "line\nbreak".into();
    assert!(
        validate_profile(&p)
            .iter()
            .any(|i| i.issue == Issue::ContainsControlCharacters)
    );
}

#[test]
fn image_keys_and_urls() {
    let mut p = valid_profile();
    p.large_image_key = "logo_large".into();
    p.small_image_key = "https://cdn.example.com/a.png".into();
    assert!(validate_profile(&p).is_empty());
    p.small_image_key = "http://cdn.example.com/a.png".into();
    assert!(
        validate_profile(&p)
            .iter()
            .any(|i| i.field == Field::SmallImageKey && i.issue == Issue::UrlUnsafeScheme)
    );
    p.small_image_key = "has space".into();
    assert!(
        validate_profile(&p)
            .iter()
            .any(|i| i.field == Field::SmallImageKey)
    );
}

#[test]
fn tooltip_without_image_is_only_a_warning() {
    let mut p = valid_profile();
    p.large_image_text = "Tooltip".into();
    let issues = validate_profile(&p);
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].issue, Issue::TooltipWithoutImage);
    assert_eq!(issues[0].severity(), Severity::Warning);
    assert!(blocking_issues(&p).is_empty());
}

#[test]
fn button_rules_and_maximum_of_two() {
    let mut p = valid_profile();
    p.buttons
        .push(ActivityButton::new("", "https://ok.example"));
    p.buttons.push(ActivityButton::new(
        "Label that is far too long for Discord",
        "ftp://x",
    ));
    let issues = validate_profile(&p);
    assert!(
        issues
            .iter()
            .any(|i| i.field == Field::ButtonLabel(0) && i.issue == Issue::Required)
    );
    assert!(
        issues
            .iter()
            .any(|i| i.field == Field::ButtonLabel(1) && i.issue == Issue::TooLong { max: 32 })
    );
    assert!(
        issues
            .iter()
            .any(|i| i.field == Field::ButtonUrl(1) && i.issue == Issue::UrlUnsafeScheme)
    );

    // A third button (only possible by editing the file by hand) is an error.
    let mut p = valid_profile();
    for n in 0..3 {
        p.buttons
            .push(ActivityButton::new(format!("B{n}"), "https://ok.example"));
    }
    assert!(
        blocking_issues(&p)
            .iter()
            .any(|i| i.field == Field::Buttons && i.issue == Issue::TooManyButtons { max: 2 })
    );
}

#[test]
fn report_masks_user_names_in_paths() {
    use discord_activity_studio::report::{redact_paths, tail_lines};
    assert_eq!(
        redact_paths(r"C:\Users\acer\AppData\Roaming\x"),
        r"C:\Users\<user>\AppData\Roaming\x"
    );
    assert_eq!(redact_paths("/home/bob/.config"), "/home/<user>/.config");
    assert_eq!(redact_paths("no paths here"), "no paths here");
    assert_eq!(tail_lines("a\nb\nc", 2), "b\nc");
}
