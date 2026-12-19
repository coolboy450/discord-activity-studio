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
            editor: None,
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
            editor: None,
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
            editor: None,
        };
        assert_eq!(
            substitute("{artist} - {title}", &view, 128),
            "CAIO KLIN - Keep Going"
        );
    }
}

mod editor_and_offset {
    use discord_activity_studio::discord::{build_activity, build_activity_media};
    use discord_activity_studio::editor::{EditorInfo, parse_title, substitute};
    use discord_activity_studio::media::MediaView;
    use discord_activity_studio::model::Profile;

    #[test]
    fn parses_vscode_titles() {
        let i =
            parse_title("module-importer.cjs - noob-dev-portfolio - Visual Studio Code").unwrap();
        assert_eq!(i.file, "module-importer.cjs");
        assert_eq!(i.workspace, "noob-dev-portfolio");
        assert_eq!(i.lang_key(), "js");
        let i = parse_title("● app.rs - proj - Visual Studio Code").unwrap();
        assert_eq!((i.file.as_str(), i.lang_key()), ("app.rs", "rust"));
        let i = parse_title("proj - Visual Studio Code").unwrap();
        assert_eq!((i.file.as_str(), i.workspace.as_str()), ("", "proj"));
        assert_eq!(i.lang_key(), "code");
        assert!(parse_title("Untitled - Notepad").is_none());
        assert!(parse_title("Visual Studio Code").is_none());
    }

    #[test]
    fn editor_placeholders_fill_the_card() {
        let mut p = Profile::new("c");
        p.use_editor = true;
        p.details = "In {workspace}".into();
        p.state = "Working on {file}".into();
        p.large_image_key = "{lang}".into();
        let view = MediaView {
            now: None,
            cover_url: None,
            lyric: None,
            editor: Some(EditorInfo {
                file: "a.ts".into(),
                workspace: "web".into(),
                ..EditorInfo::default()
            }),
        };
        let a = build_activity_media(&p, 0, Some(&view), 0);
        assert_eq!(a.details.as_deref(), Some("In web"));
        assert_eq!(a.state.as_deref(), Some("Working on a.ts"));
        assert_eq!(a.assets.unwrap().large_image.as_deref(), Some("ts"));
        assert_eq!(substitute("{file}", None), "");
    }

    #[test]
    fn extension_state_gives_cursor_and_problems() {
        use discord_activity_studio::editor::parse_state;
        let json = r#"{"v":1,"updated":1000000,"file":"a.cjs","workspace":"web","line":12,"col":3,"errors":2,"warnings":1}"#;
        let i = parse_state(json, 1_005_000).unwrap();
        assert_eq!((i.line, i.col, i.problems()), (Some(12), Some(3), Some(3)));
        assert_eq!(
            substitute(
                "{file}:{line}:{col} {problems} problems ({errors}e)",
                Some(&i)
            ),
            "a.cjs:12:3 3 problems (2e)"
        );
        // stale or malformed state is ignored
        assert!(parse_state(json, 1_100_000).is_none());
        assert!(parse_state("not json", 0).is_none());
        // title-only info leaves the numbers empty
        let t = parse_title("a.ts - web - Visual Studio Code").unwrap();
        assert_eq!(substitute("{line}{problems}", Some(&t)), "");
    }

    #[test]
    fn elapsed_offset_moves_the_start_back() {
        let mut p = Profile::new("t");
        p.show_elapsed = true;
        p.elapsed_offset_secs = 100;
        let a = build_activity(&p, 1_000_000);
        assert_eq!(a.timestamps.unwrap().start, 900_000);
    }
}
