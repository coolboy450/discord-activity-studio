use discord_activity_studio::discord::build_activity;
use discord_activity_studio::model::{ActivityButton, ActivityType, Profile};
use serde_json::json;

#[test]
fn elapsed_timestamp_on_and_off() {
    let mut p = Profile::new("P");
    p.details = "Working".into();
    p.show_elapsed = true;
    let a = build_activity(&p, 1_700_000_000_000);
    assert_eq!(a.timestamps.as_ref().unwrap().start, 1_700_000_000_000);
    assert_eq!(
        serde_json::to_value(&a).unwrap()["timestamps"],
        json!({"start": 1_700_000_000_000i64})
    );

    p.show_elapsed = false;
    let a = build_activity(&p, 1_700_000_000_000);
    assert!(a.timestamps.is_none());
    assert!(
        serde_json::to_value(&a)
            .unwrap()
            .get("timestamps")
            .is_none()
    );
}

#[test]
fn activity_type_codes() {
    let codes: Vec<u8> = ActivityType::ALL.iter().map(|t| t.discord_code()).collect();
    assert_eq!(codes, [0, 2, 3, 5]);
    let mut p = Profile::new("P");
    p.activity_type = ActivityType::Watching;
    assert_eq!(
        serde_json::to_value(build_activity(&p, 0)).unwrap()["type"],
        json!(3)
    );
}

#[test]
fn empty_fields_are_omitted_and_text_trimmed() {
    let mut p = Profile::new("P");
    p.show_elapsed = false;
    p.details = "  Details  ".into();
    p.state = "   ".into();
    let v = serde_json::to_value(build_activity(&p, 0)).unwrap();
    assert_eq!(v, json!({ "type": 0, "details": "Details" }));
}

#[test]
fn tooltips_need_images() {
    let mut p = Profile::new("P");
    p.large_image_text = "Large tip".into();
    p.small_image_key = "dot".into();
    p.small_image_text = "Small tip".into();
    let a = build_activity(&p, 0);
    let assets = a.assets.unwrap();
    assert_eq!(assets.large_image, None);
    assert_eq!(assets.large_text, None);
    assert_eq!(assets.small_image.as_deref(), Some("dot"));
    assert_eq!(assets.small_text.as_deref(), Some("Small tip"));
}

#[test]
fn at_most_two_complete_buttons_are_sent() {
    let mut p = Profile::new("P");
    p.buttons = vec![
        ActivityButton::new("", "https://skip.example"),
        ActivityButton::new("One", "https://1.example"),
        ActivityButton::new("Two", "https://2.example"),
        ActivityButton::new("Three", "https://3.example"),
    ];
    let v = serde_json::to_value(build_activity(&p, 0)).unwrap();
    assert_eq!(
        v["buttons"],
        json!([{"label": "One", "url": "https://1.example"}, {"label": "Two", "url": "https://2.example"}])
    );
    p.buttons.clear();
    assert!(build_activity(&p, 0).buttons.is_none());
}

mod now_playing {
    use discord_activity_studio::discord::build_activity_media;
    use discord_activity_studio::media::{
        LyricLine, MediaView, NowPlaying, current_line, parse_lrc, substitute,
    };
    use discord_activity_studio::model::Profile;

    fn song() -> NowPlaying {
        NowPlaying {
            title: "Keep Going".into(),
            artist: "CAIO KLIN".into(),
            album: "Album".into(),
            playing: true,
            position_ms: 36_000,
            duration_ms: 164_000,
            taken_at_ms: 1_000_000,
        }
    }

    #[test]
    fn placeholders_and_progress_bar() {
        let mut p = Profile::new("m");
        p.use_now_playing = true;
        p.details = "{title}".into();
        p.state = "{artist}".into();
        let view = MediaView {
            now: Some(song()),
            cover_url: None,
            lyric: None,
        };
        let a = build_activity_media(&p, 0, Some(&view), 1_000_000);
        assert_eq!(a.details.as_deref(), Some("Keep Going"));
        assert_eq!(a.state.as_deref(), Some("CAIO KLIN"));
        let ts = a.timestamps.expect("timestamps");
        assert_eq!(ts.end.unwrap() - ts.start, 164_000);
    }

    #[test]
    fn plain_profile_ignores_media() {
        let mut p = Profile::new("m");
        p.details = "{title}".into();
        let view = MediaView {
            now: Some(song()),
            cover_url: None,
            lyric: None,
        };
        let a = build_activity_media(&p, 0, Some(&view), 1_000_000);
        assert_eq!(a.details.as_deref(), Some("{title}"));
    }

    #[test]
    fn lrc_parsing_and_current_line() {
        let lines: Vec<LyricLine> = parse_lrc("[00:01.50]a\n[00:05.00]b\n[bad]x");
        assert_eq!(lines.len(), 2);
        assert_eq!(current_line(&lines, 0), None);
        assert_eq!(current_line(&lines, 2_000), Some(0));
        assert_eq!(current_line(&lines, 9_000), Some(1));
    }

    #[test]
    fn substitute_fills_values() {
        let view = MediaView {
            now: Some(song()),
            cover_url: None,
            lyric: None,
        };
        assert_eq!(
            substitute("{artist} - {title}", &view, 128),
            "CAIO KLIN - Keep Going"
        );
    }
}
