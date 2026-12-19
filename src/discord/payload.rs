//! Converts a [`Profile`] into the activity object sent with `SET_ACTIVITY`.

use serde::Serialize;

use crate::media::{MediaView, substitute};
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
    /// Together with `start` this makes Discord draw a progress bar.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<i64>,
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
    build_activity_media(profile, started_at_ms, None, 0)
}

/// Like [`build_activity`], but a profile with `use_now_playing` has its placeholders filled
/// from `media` and shows a progress bar for the current song (`now_ms` = current unix time).
pub fn build_activity_media(
    profile: &Profile,
    started_at_ms: i64,
    media: Option<&MediaView>,
    now_ms: i64,
) -> Activity {
    let Some(view) = media.filter(|_| profile.use_now_playing || profile.use_editor) else {
        return build_plain(profile, started_at_ms);
    };
    let fill = |s: &str, max: usize| {
        let s = if profile.use_editor {
            crate::editor::substitute(s, view.editor.as_ref())
        } else {
            s.to_string()
        };
        let out = if profile.use_now_playing {
            substitute(&s, view, max)
        } else {
            s.trim().chars().take(max).collect()
        };
        // Discord needs at least two characters.
        if out.chars().count() == 1 {
            format!("{out}\u{a0}")
        } else {
            out
        }
    };
    let mut p = profile.clone();
    p.activity_name = fill(&p.activity_name, 128);
    p.details = fill(&p.details, 128);
    p.state = fill(&p.state, 128);
    p.large_image_text = fill(&p.large_image_text, 128);
    p.small_image_text = fill(&p.small_image_text, 128);
    p.large_image_key = fill(&p.large_image_key, 256);
    p.small_image_key = fill(&p.small_image_key, 256);
    let mut activity = build_plain(&p, started_at_ms);
    if profile.use_now_playing {
        activity.timestamps = view.now.as_ref().filter(|n| n.playing).map(|n| {
            let start = now_ms - n.position_at(now_ms);
            Timestamps {
                start,
                end: (n.duration_ms > 0).then_some(start + n.duration_ms),
            }
        });
    }
    activity
}

fn build_plain(profile: &Profile, started_at_ms: i64) -> Activity {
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
            // A custom offset makes the timer start already at e.g. 1:40.
            start: started_at_ms
                - (profile.elapsed_offset_secs.min(10 * 365 * 86_400) as i64) * 1000,
            end: None,
        }),
        assets: (assets != Assets::default()).then_some(assets),
        buttons: (!buttons.is_empty()).then_some(buttons),
    }
}
