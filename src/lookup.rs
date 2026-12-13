//! Optional online lookups for the "now playing" feature. Each one is opt-in
//! and sends only the song title and artist (plus album/length for lyrics)
//! to the named public service, nothing else and no account information.
//!
//! * cover art: Apple iTunes Search API (`itunes.apple.com`, no key)
//! * synced lyrics: LRCLIB (`lrclib.net`, no key)

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use serde_json::Value;

use crate::media::{LyricLine, parse_lrc};

#[derive(Debug, Clone)]
pub struct LookupRequest {
    pub key: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: i64,
    pub want_cover: bool,
    pub want_lyrics: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LookupResult {
    Cover {
        key: String,
        url: Option<String>,
    },
    Lyrics {
        key: String,
        lines: Vec<LyricLine>,
        /// Lyrics exist but without time stamps.
        plain_only: bool,
    },
}

/// Pull a 600px artwork URL out of an iTunes search response.
pub fn parse_itunes(json: &str) -> Option<String> {
    let v: Value = serde_json::from_str(json).ok()?;
    let url = v.pointer("/results/0/artworkUrl100")?.as_str()?;
    if !url.starts_with("https://") {
        return None;
    }
    Some(url.replace("100x100bb", "600x600bb"))
}

/// Synced lyrics (and whether only plain text existed) from an LRCLIB response.
pub fn parse_lrclib(json: &str) -> (Vec<LyricLine>, bool) {
    let Ok(v) = serde_json::from_str::<Value>(json) else {
        return (Vec::new(), false);
    };
    let synced = v
        .get("syncedLyrics")
        .and_then(Value::as_str)
        .map(parse_lrc)
        .unwrap_or_default();
    if !synced.is_empty() {
        return (synced, false);
    }
    let plain = v
        .get("plainLyrics")
        .and_then(Value::as_str)
        .is_some_and(|s| !s.trim().is_empty());
    (Vec::new(), plain)
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        .user_agent(concat!("DiscordActivityStudio/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

fn get_text(agent: &ureq::Agent, url: &str) -> Option<String> {
    let mut resp = agent.get(url).call().ok()?;
    resp.body_mut().read_to_string().ok()
}

fn cover_url(agent: &ureq::Agent, req: &LookupRequest) -> Option<String> {
    let term = format!("{} {}", req.artist, req.title);
    let url = url::Url::parse_with_params(
        "https://itunes.apple.com/search",
        [
            ("term", term.as_str()),
            ("media", "music"),
            ("entity", "song"),
            ("limit", "1"),
        ],
    )
    .ok()?;
    parse_itunes(&get_text(agent, url.as_str())?)
}

fn lyrics(agent: &ureq::Agent, req: &LookupRequest) -> (Vec<LyricLine>, bool) {
    let secs = (req.duration_ms / 1000).to_string();
    let mut params = vec![
        ("artist_name", req.artist.as_str()),
        ("track_name", req.title.as_str()),
    ];
    if !req.album.is_empty() {
        params.push(("album_name", req.album.as_str()));
    }
    if req.duration_ms > 0 {
        params.push(("duration", secs.as_str()));
    }
    let Ok(url) = url::Url::parse_with_params("https://lrclib.net/api/get", params) else {
        return (Vec::new(), false);
    };
    get_text(agent, url.as_str()).map_or((Vec::new(), false), |t| parse_lrclib(&t))
}

/// Start the lookup thread.
pub fn spawn(notify: Box<dyn Fn() + Send>) -> (Sender<LookupRequest>, Receiver<LookupResult>) {
    let (req_tx, req_rx) = mpsc::channel::<LookupRequest>();
    let (res_tx, res_rx) = mpsc::channel();
    let _ = thread::Builder::new().name("lookup".into()).spawn(move || {
        let agent = agent();
        while let Ok(req) = req_rx.recv() {
            if req.want_cover {
                let url = cover_url(&agent, &req);
                if res_tx
                    .send(LookupResult::Cover {
                        key: req.key.clone(),
                        url,
                    })
                    .is_err()
                {
                    return;
                }
                notify();
            }
            if req.want_lyrics {
                let (lines, plain_only) = lyrics(&agent, &req);
                if res_tx
                    .send(LookupResult::Lyrics {
                        key: req.key.clone(),
                        lines,
                        plain_only,
                    })
                    .is_err()
                {
                    return;
                }
                notify();
            }
        }
    });
    (req_tx, res_rx)
}
