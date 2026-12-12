//! Validation of settings and profile fields against Discord's documented limits.
//!
//! Lengths are counted in Unicode scalar values (`char`s).

use crate::model::{MAX_BUTTONS, Profile};

pub const PROFILE_NAME_MAX: usize = 64;
/// Discord's minimum and maximum for details, state, tooltips and activity name.
pub const TEXT_MIN: usize = 2;
pub const TEXT_MAX: usize = 128;
pub const IMAGE_KEY_MAX: usize = 256;
pub const BUTTON_LABEL_MAX: usize = 32;
pub const BUTTON_URL_MAX: usize = 512;
/// Discord snowflakes are 17–20 decimal digits.
pub const APP_ID_MIN_DIGITS: usize = 17;
pub const APP_ID_MAX_DIGITS: usize = 20;

/// Schemes accepted for button URLs and image URLs.
pub const SAFE_URL_SCHEMES: [&str; 1] = ["https"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    ApplicationId,
    ProfileName,
    ActivityName,
    Details,
    State,
    LargeImageKey,
    LargeImageText,
    SmallImageKey,
    SmallImageText,
    Buttons,
    ButtonLabel(usize),
    ButtonUrl(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Issue {
    Required,
    TooShort {
        min: usize,
    },
    TooLong {
        max: usize,
    },
    ApplicationIdNotNumeric,
    ApplicationIdLength,
    UrlUnsafeScheme,
    UrlInvalid,
    ContainsControlCharacters,
    TooManyButtons {
        max: usize,
    },
    ProfileNotFound,
    /// Warning: a tooltip without its image is never shown by Discord.
    TooltipWithoutImage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// Blocks Apply.
    Error,
    /// Shown to the user, does not block Apply.
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldIssue {
    pub field: Field,
    pub issue: Issue,
}

impl FieldIssue {
    pub fn severity(&self) -> Severity {
        match self.issue {
            Issue::TooltipWithoutImage => Severity::Warning,
            _ => Severity::Error,
        }
    }
}

fn len(s: &str) -> usize {
    s.chars().count()
}

fn has_control(s: &str) -> bool {
    s.chars().any(char::is_control)
}

pub fn validate_application_id(id: &str) -> Result<(), Issue> {
    let id = id.trim();
    if id.is_empty() {
        return Err(Issue::Required);
    }
    if !id.chars().all(|c| c.is_ascii_digit()) {
        return Err(Issue::ApplicationIdNotNumeric);
    }
    if !(APP_ID_MIN_DIGITS..=APP_ID_MAX_DIGITS).contains(&id.len()) {
        return Err(Issue::ApplicationIdLength);
    }
    // Snowflakes must fit in a u64.
    id.parse::<u64>()
        .map(|_| ())
        .map_err(|_| Issue::ApplicationIdLength)
}

pub fn validate_profile_name(name: &str) -> Result<(), Issue> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Issue::Required);
    }
    if has_control(name) {
        return Err(Issue::ContainsControlCharacters);
    }
    if len(name) > PROFILE_NAME_MAX {
        return Err(Issue::TooLong {
            max: PROFILE_NAME_MAX,
        });
    }
    Ok(())
}

/// Validate a URL entered by the user. Only `https://` URLs with a host are accepted.
pub fn validate_safe_url(raw: &str, max: usize) -> Result<(), Issue> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err(Issue::Required);
    }
    if len(raw) > max {
        return Err(Issue::TooLong { max });
    }
    if raw.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(Issue::UrlInvalid);
    }
    let parsed = url::Url::parse(raw).map_err(|_| Issue::UrlInvalid)?;
    if !SAFE_URL_SCHEMES.contains(&parsed.scheme()) {
        return Err(Issue::UrlUnsafeScheme);
    }
    match parsed.host_str() {
        Some(h) if !h.is_empty() => {}
        _ => return Err(Issue::UrlInvalid),
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        // Credentials embedded in a URL would be shown to everyone who sees the button.
        return Err(Issue::UrlInvalid);
    }
    Ok(())
}

pub fn validate_button_url(raw: &str) -> Result<(), Issue> {
    validate_safe_url(raw, BUTTON_URL_MAX)
}

/// Optional text: empty is fine, otherwise 2–128 characters.
fn optional_text(s: &str) -> Result<(), Issue> {
    let s = s.trim();
    if s.is_empty() {
        return Ok(());
    }
    if has_control(s) {
        return Err(Issue::ContainsControlCharacters);
    }
    match len(s) {
        n if n < TEXT_MIN => Err(Issue::TooShort { min: TEXT_MIN }),
        n if n > TEXT_MAX => Err(Issue::TooLong { max: TEXT_MAX }),
        _ => Ok(()),
    }
}

/// Image key: empty, an asset key from the Developer Portal, or an `https://` URL.
fn optional_image_key(s: &str) -> Result<(), Issue> {
    let s = s.trim();
    if s.is_empty() {
        return Ok(());
    }
    if s.contains("://") {
        return validate_safe_url(s, IMAGE_KEY_MAX);
    }
    if s.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(Issue::ContainsControlCharacters);
    }
    if len(s) > IMAGE_KEY_MAX {
        return Err(Issue::TooLong { max: IMAGE_KEY_MAX });
    }
    Ok(())
}

fn button_label(s: &str) -> Result<(), Issue> {
    let s = s.trim();
    if s.is_empty() {
        return Err(Issue::Required);
    }
    if has_control(s) {
        return Err(Issue::ContainsControlCharacters);
    }
    if len(s) > BUTTON_LABEL_MAX {
        return Err(Issue::TooLong {
            max: BUTTON_LABEL_MAX,
        });
    }
    Ok(())
}

/// Validate every field of a profile. Empty result = valid.
pub fn validate_profile(profile: &Profile) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    let mut check = |field: Field, result: Result<(), Issue>| {
        if let Err(issue) = result {
            issues.push(FieldIssue { field, issue });
        }
    };

    check(Field::ProfileName, validate_profile_name(&profile.name));
    check(Field::ActivityName, optional_text(&profile.activity_name));
    check(Field::Details, optional_text(&profile.details));
    check(Field::State, optional_text(&profile.state));
    check(
        Field::LargeImageKey,
        optional_image_key(&profile.large_image_key),
    );
    check(
        Field::LargeImageText,
        optional_text(&profile.large_image_text),
    );
    check(
        Field::SmallImageKey,
        optional_image_key(&profile.small_image_key),
    );
    check(
        Field::SmallImageText,
        optional_text(&profile.small_image_text),
    );

    if profile.buttons.len() > MAX_BUTTONS {
        check(
            Field::Buttons,
            Err(Issue::TooManyButtons { max: MAX_BUTTONS }),
        );
    }
    for (i, b) in profile.buttons.iter().enumerate() {
        check(Field::ButtonLabel(i), button_label(&b.label));
        check(Field::ButtonUrl(i), validate_button_url(&b.url));
    }

    if profile.large_image_key.trim().is_empty() && !profile.large_image_text.trim().is_empty() {
        check(Field::LargeImageText, Err(Issue::TooltipWithoutImage));
    }
    if profile.small_image_key.trim().is_empty() && !profile.small_image_text.trim().is_empty() {
        check(Field::SmallImageText, Err(Issue::TooltipWithoutImage));
    }
    issues
}

/// Only issues that block Apply.
pub fn blocking_issues(profile: &Profile) -> Vec<FieldIssue> {
    validate_profile(profile)
        .into_iter()
        .filter(|i| i.severity() == Severity::Error)
        .collect()
}
