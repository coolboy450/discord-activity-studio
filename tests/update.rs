use discord_activity_studio::update::*;

#[test]
fn versions_compare() {
    assert!(is_newer("0.1.0", "v0.2.0"));
    assert!(is_newer("0.1.0", "0.1.1"));
    assert!(!is_newer("0.2.0", "v0.2.0"));
    assert!(!is_newer("1.0.0", "v0.9.9"));
    assert!(!is_newer("0.1.0", "garbage"));
    assert_eq!(version_tuple("v1.2"), Some((1, 2, 0)));
}

#[test]
fn only_github_https_downloads() {
    assert!(allowed_download_url(
        "https://github.com/a/b/releases/download/v1/x.exe"
    ));
    assert!(allowed_download_url(
        "https://objects.githubusercontent.com/x"
    ));
    assert!(!allowed_download_url("http://github.com/x.exe"));
    assert!(!allowed_download_url("https://evil.example/x.exe"));
    assert!(!allowed_download_url(
        "https://github.com.evil.example/x.exe"
    ));
}

#[test]
fn repo_names() {
    assert!(valid_repo("coolboy450/discord-activity-studio"));
    assert!(!valid_repo("a/b/c"));
    assert!(!valid_repo("a"));
    assert!(!valid_repo("a/b c"));
    assert!(!valid_repo("../x"));
}

#[test]
fn release_json() {
    let j = r#"{"tag_name":"v0.2.0","html_url":"https://github.com/a/b/releases/tag/v0.2.0",
      "assets":[{"name":"notes.txt","browser_download_url":"https://github.com/a/b/x.txt"},
      {"name":"App.EXE","browser_download_url":"https://github.com/a/b/releases/download/v0.2.0/App.EXE"},
      ]}"#
        .replace(",\n      ]", "]");
    let r = parse_release(&j).unwrap();
    assert_eq!(r.tag, "v0.2.0");
    assert!(r.exe_url.unwrap().ends_with("App.EXE"));
    let bad = r#"{"tag_name":"v1","assets":[{"name":"a.exe","browser_download_url":"https://evil.example/a.exe"}]}"#;
    assert_eq!(parse_release(bad).unwrap().exe_url, None);
}

#[test]
fn install_swaps_and_rolls_back() {
    let dir = tempfile::tempdir().unwrap();
    let cur = dir.path().join("app.exe");
    std::fs::write(
        &cur,
        b"MZ-old-version-padding-padding-padding-padding-padding-padding-xx",
    )
    .unwrap();
    assert!(pending_file(&cur).is_none());
    let up = update_dir(&cur);
    std::fs::create_dir_all(&up).unwrap();
    let new = up.join("new.exe");
    std::fs::write(
        &new,
        b"MZ-new-version-padding-padding-padding-padding-padding-padding-xx",
    )
    .unwrap();
    assert_eq!(pending_file(&cur), Some(new.clone()));
    install(&new, &cur).unwrap();
    assert!(std::fs::read(&cur).unwrap().starts_with(b"MZ-new"));
    assert!(
        std::fs::read(cur.with_extension("old"))
            .unwrap()
            .starts_with(b"MZ-old")
    );
    assert!(!new.exists());
    cleanup_old(&cur);
    assert!(!cur.with_extension("old").exists());
}

#[test]
fn install_refuses_non_exe() {
    let dir = tempfile::tempdir().unwrap();
    let cur = dir.path().join("app.exe");
    std::fs::write(
        &cur,
        b"MZ-keep-me-padding-padding-padding-padding-padding-padding-padding",
    )
    .unwrap();
    let bad = dir.path().join("bad.exe");
    std::fs::write(
        &bad,
        b"this is not a program, just text, long enough to pass any size check",
    )
    .unwrap();
    assert!(install(&bad, &cur).is_err());
    assert!(std::fs::read(&cur).unwrap().starts_with(b"MZ-keep"));
}
