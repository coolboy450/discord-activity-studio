//! "Now playing": read the current track from Windows media controls (the
//! same source as the volume flyout), fill `{title}` / `{artist}` / `{album}` /
//! `{cover}` / `{lyric}` placeholders, and parse synced lyrics.
//!
//! Reading the track is local only. Cover art and lyrics are optional online
//! lookups handled in [`crate::lookup`].

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    /// Position when the snapshot was taken, in milliseconds.
    pub position_ms: i64,
    /// 0 when unknown.
    pub duration_ms: i64,
    /// Wall-clock time (unix ms) the position refers to.
    pub taken_at_ms: i64,
}

impl NowPlaying {
    /// Identity of the track, ignoring position and play state.
    pub fn track_key(&self) -> String {
        format!("{}\u{1f}{}\u{1f}{}", self.artist, self.title, self.album)
    }

    /// Position now, advancing while playing.
    pub fn position_at(&self, now_ms: i64) -> i64 {
        let pos = if self.playing {
            self.position_ms + (now_ms - self.taken_at_ms).max(0)
        } else {
            self.position_ms
        };
        if self.duration_ms > 0 {
            pos.clamp(0, self.duration_ms)
        } else {
            pos.max(0)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricLine {
    pub at_ms: i64,
    pub text: String,
}

/// Everything the placeholders can use.
#[derive(Debug, Clone, Default)]
pub struct MediaView {
    pub now: Option<NowPlaying>,
    /// https URL of the album art, when looked up.
    pub cover_url: Option<String>,
    /// Current lyric line, when lyrics are available.
    pub lyric: Option<String>,
    /// Focused editor window (VS Code), when read.
    pub editor: Option<crate::editor::EditorInfo>,
}

pub const PLACEHOLDERS: [&str; 5] = ["{title}", "{artist}", "{album}", "{cover}", "{lyric}"];

pub fn has_placeholder(text: &str) -> bool {
    PLACEHOLDERS.iter().any(|p| text.contains(p))
}

/// Replace placeholders. Missing values become empty; `max` chars are kept.
pub fn substitute(template: &str, view: &MediaView, max: usize) -> String {
    let now = view.now.as_ref();
    let out = template
        .replace("{title}", now.map_or("", |n| n.title.as_str()))
        .replace("{artist}", now.map_or("", |n| n.artist.as_str()))
        .replace("{album}", now.map_or("", |n| n.album.as_str()))
        .replace("{cover}", view.cover_url.as_deref().unwrap_or(""))
        .replace("{lyric}", view.lyric.as_deref().unwrap_or(""));
    let out = out.trim();
    out.chars().take(max).collect()
}

/// Parse `[mm:ss.xx] text` lines (LRC). Lines without a time stamp are ignored.
pub fn parse_lrc(text: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for raw in text.lines() {
        let mut rest = raw.trim();
        let mut stamps = Vec::new();
        while let Some(stripped) = rest.strip_prefix('[') {
            let Some(end) = stripped.find(']') else { break };
            match parse_stamp(&stripped[..end]) {
                Some(ms) => stamps.push(ms),
                None => break,
            }
            rest = stripped[end + 1..].trim_start();
        }
        for at_ms in stamps {
            lines.push(LyricLine {
                at_ms,
                text: rest.to_string(),
            });
        }
    }
    lines.sort_by_key(|l| l.at_ms);
    lines
}

fn parse_stamp(s: &str) -> Option<i64> {
    let (m, rest) = s.split_once(':')?;
    let minutes: i64 = m.trim().parse().ok()?;
    let (sec, frac) = match rest.split_once('.') {
        Some((a, b)) => (a, b),
        None => (rest, ""),
    };
    let seconds: i64 = sec.trim().parse().ok()?;
    let millis: i64 = if frac.is_empty() {
        0
    } else {
        let digits: String = frac.chars().take(3).collect();
        let n: i64 = digits.parse().ok()?;
        n * 10_i64.pow(3 - digits.len() as u32)
    };
    Some((minutes * 60 + seconds) * 1000 + millis)
}

/// Index of the line that is current at `pos_ms`.
pub fn current_line(lines: &[LyricLine], pos_ms: i64) -> Option<usize> {
    lines.iter().rposition(|l| l.at_ms <= pos_ms)
}

// ---------------------------------------------------------------- reading

/// Whether `app_id` (e.g. `Spotify.exe`) matches the user's filter.
pub fn source_matches(filter: &str, app_id: &str) -> bool {
    let f = filter.trim().to_lowercase();
    f.is_empty() || app_id.to_lowercase().contains(&f)
}

pub fn now_unix_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(windows)]
fn poll_system(filter: &str) -> Option<NowPlaying> {
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };
    let manager = Manager::RequestAsync().ok()?.join().ok()?;
    let sessions = manager.GetSessions().ok()?;
    let mut paused: Option<NowPlaying> = None;
    for session in sessions {
        let app = session.SourceAppUserModelId().ok()?.to_string_lossy();
        if !source_matches(filter, &app) {
            continue;
        }
        let props = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
        let title = props.Title().ok()?.to_string_lossy();
        if title.trim().is_empty() {
            continue;
        }
        let status = session.GetPlaybackInfo().ok()?.PlaybackStatus().ok()?;
        let timeline = session.GetTimelineProperties().ok();
        let ticks_to_ms = |t: windows::Foundation::TimeSpan| t.duration / 10_000;
        let (position_ms, duration_ms) = timeline
            .as_ref()
            .map(|t| {
                let pos = t.Position().map(ticks_to_ms).unwrap_or(0);
                let end = t.EndTime().map(ticks_to_ms).unwrap_or(0);
                let start = t.StartTime().map(ticks_to_ms).unwrap_or(0);
                (pos - start, (end - start).max(0))
            })
            .unwrap_or((0, 0));
        // The timeline is a snapshot taken at `LastUpdatedTime`; move it to "now".
        let taken_at_ms = timeline
            .as_ref()
            .and_then(|t| t.LastUpdatedTime().ok())
            .map(|d| d.universal_time / 10_000 - 11_644_473_600_000)
            .filter(|ms| *ms > 0)
            .unwrap_or_else(now_unix_ms);
        let np = NowPlaying {
            title,
            artist: props
                .Artist()
                .map(|s| s.to_string_lossy())
                .unwrap_or_default(),
            album: props
                .AlbumTitle()
                .map(|s| s.to_string_lossy())
                .unwrap_or_default(),
            playing: status == Status::Playing,
            position_ms,
            duration_ms,
            taken_at_ms,
        };
        if np.playing {
            return Some(np);
        }
        paused.get_or_insert(np);
    }
    paused
}

#[cfg(not(windows))]
fn poll_system(_filter: &str) -> Option<NowPlaying> {
    None
}

/// True when this platform can read the current track.
pub const fn is_supported() -> bool {
    cfg!(windows)
}

/// Poll while `enabled` is set. A message is sent when the track or play state
/// changes, or when the position jumps (seek). `filter` is read each round.
pub fn spawn(
    enabled: Arc<AtomicBool>,
    filter: Arc<std::sync::Mutex<String>>,
    on_change: Box<dyn Fn() + Send>,
) -> Receiver<Option<NowPlaying>> {
    let (tx, rx) = mpsc::channel();
    let _ = thread::Builder::new().name("media".into()).spawn(move || {
        #[cfg(windows)]
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_MULTITHREADED,
            );
        }
        let mut last: Option<Option<NowPlaying>> = None;
        loop {
            if enabled.load(Ordering::Relaxed) {
                let f = filter.lock().map(|g| g.clone()).unwrap_or_default();
                let np = poll_system(&f);
                if changed(last.as_ref(), &np) {
                    last = Some(np.clone());
                    if tx.send(np).is_err() {
                        return;
                    }
                    on_change();
                }
            } else {
                last = None;
            }
            thread::sleep(Duration::from_secs(2));
        }
    });
    rx
}

/// Did something other than normal playback progress happen?
pub fn changed(last: Option<&Option<NowPlaying>>, new: &Option<NowPlaying>) -> bool {
    match (last, new) {
        (None, _) => true,
        (Some(None), None) => false,
        (Some(Some(a)), Some(b)) => {
            if a.track_key() != b.track_key() || a.playing != b.playing {
                return true;
            }
            // A seek: the position differs from where playback would be now.
            let expected = a.position_at(b.taken_at_ms);
            (expected - b.position_ms).abs() > 3_000 || a.duration_ms != b.duration_ms
        }
        _ => true,
    }
}
