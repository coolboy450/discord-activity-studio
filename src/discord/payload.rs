//! Converts a [`Profile`] into the activity object sent with `SET_ACTIVITY`.

use serde::Serialize;

use crate::model::{MAX_BUTTONS, Profile};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Activity {
    #[serde(rename = "type")]
    pub kind: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timestamps: Option<Timestamps>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assets: Option<Assets>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buttons: Option<Vec<Button>>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Timestamps {
    /// Unix time in milliseconds.
    pub start: i64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Assets {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub large_image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub large_text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub small_image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub small_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Button {
    pub label: String,
    pub url: String,
}

fn opt(s: &str) -> Option<String> {
    let t = s.trim();
    (!t.is_empty()).then(|| t.to_string())
}

/// Build the activity. `started_at_ms` is used only when the profile shows elapsed time.
/// Tooltips are dropped when their image is missing (Discord never shows them),
/// buttons are capped at two and incomplete buttons are skipped.
/// Call [`crate::validation::blocking_issues`] first; this function does not reject input.
pub fn build_activity(profile: &Profile, started_at_ms: i64) -> Activity {
    let large_image = opt(&profile.large_image_key);
    let small_image = opt(&profile.small_image_key);
    let assets = Assets {
        large_text: large_image
            .as_ref()
            .and_then(|_| opt(&profile.large_image_text)),
        small_text: small_image
            .as_ref()
            .and_then(|_| opt(&profile.small_image_text)),
        large_image,
        small_image,
    };
    let buttons: Vec<Button> = profile
        .buttons
        .iter()
        .filter_map(|b| {
            Some(Button {
                label: opt(&b.label)?,
                url: opt(&b.url)?,
            })
        })
        .take(MAX_BUTTONS)
        .collect();

    Activity {
        kind: profile.activity_type.discord_code(),
        name: opt(&profile.activity_name),
        details: opt(&profile.details),
        state: opt(&profile.state),
        timestamps: profile.show_elapsed.then_some(Timestamps {
            start: started_at_ms,
        }),
        assets: (assets != Assets::default()).then_some(assets),
        buttons: (!buttons.is_empty()).then_some(buttons),
    }
}
