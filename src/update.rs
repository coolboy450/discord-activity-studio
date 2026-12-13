//! Self-update, in two ways that share one mechanism:
//!
//! * **File based**: put a newer `discord-activity-studio.exe` in the `update`
//!   folder next to the app; the app offers to install it.
//! * **GitHub based** (button, never automatic): asks the public GitHub
//!   Releases API for the latest release of the configured repository and
//!   downloads its `.exe` asset into that same `update` folder.
//!
//! Installing renames the running exe to `*.old`, copies the new one in its
//! place and restarts. No data is sent except the plain HTTPS request itself
//! (GitHub sees the IP address, as with any download).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

/// Largest download accepted.
const MAX_DOWNLOAD: u64 = 150 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag: String,
    pub page_url: String,
    pub exe_url: Option<String>,
}

/// `v1.2.3` / `1.2` → `(1, 2, 3)` / `(1, 2, 0)`.
pub fn version_tuple(text: &str) -> Option<(u64, u64, u64)> {
    let t = text.trim().trim_start_matches(['v', 'V']);
    let core = t.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().map_or(Some(0), |p| p.parse().ok())?;
    let patch = parts.next().map_or(Some(0), |p| p.parse().ok())?;
    Some((major, minor, patch))
}

pub fn is_newer(current: &str, latest: &str) -> bool {
    match (version_tuple(current), version_tuple(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

/// Downloads are only accepted from GitHub over https.
pub fn allowed_download_url(url: &str) -> bool {
    let Ok(u) = url::Url::parse(url) else {
        return false;
    };
    let host = u.host_str().unwrap_or("");
    u.scheme() == "https"
        && (host == "github.com"
            || host.ends_with(".github.com")
            || host.ends_with(".githubusercontent.com"))
}

/// `owner/name` with the characters GitHub allows.
pub fn valid_repo(repo: &str) -> bool {
    let mut it = repo.split('/');
    let ok = |p: &str| {
        !p.is_empty()
            && p != "."
            && p != ".."
            && p.len() <= 100
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    matches!((it.next(), it.next(), it.next()), (Some(a), Some(b), None) if ok(a) && ok(b))
}

pub fn parse_release(json: &str) -> Option<ReleaseInfo> {
    let v: Value = serde_json::from_str(json).ok()?;
    let tag = v.get("tag_name")?.as_str()?.to_string();
    let page_url = v
        .get("html_url")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let exe_url = v
        .get("assets")
        .and_then(Value::as_array)
        .and_then(|assets| {
            assets.iter().find_map(|a| {
                let name = a.get("name")?.as_str()?;
                let url = a.get("browser_download_url")?.as_str()?;
                (name.to_ascii_lowercase().ends_with(".exe") && allowed_download_url(url))
                    .then(|| url.to_string())
            })
        });
    Some(ReleaseInfo {
        tag,
        page_url,
        exe_url,
    })
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(120)))
        .user_agent(concat!("DiscordActivityStudio/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

/// Ask GitHub for the latest release. Fails with a readable reason
/// (a private repository answers 404).
pub fn check_latest(repo: &str) -> Result<ReleaseInfo, String> {
    if !valid_repo(repo) {
        return Err("invalid repository name".into());
    }
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let mut resp = agent()
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| match e {
            ureq::Error::StatusCode(404) => {
                "no public release found (repository private or no release yet)".to_string()
            }
            other => other.to_string(),
        })?;
    let body = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    parse_release(&body).ok_or_else(|| "unexpected answer from GitHub".into())
}

/// Plausible Windows executable (MZ header, not tiny).
pub fn looks_like_exe(bytes: &[u8]) -> bool {
    bytes.len() >= 64 && bytes.starts_with(b"MZ")
}

/// `<exe dir>/update`
pub fn update_dir(current_exe: &Path) -> PathBuf {
    current_exe
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("update")
}

/// A staged new exe in the update folder, if any.
pub fn pending_file(current_exe: &Path) -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(update_dir(current_exe))
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")))
        .collect();
    found.sort();
    found.pop()
}

/// Download a release asset into the update folder.
pub fn download(url: &str, current_exe: &Path) -> Result<PathBuf, String> {
    if !allowed_download_url(url) {
        return Err("download address not allowed".into());
    }
    let mut resp = agent().get(url).call().map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    resp.body_mut()
        .as_reader()
        .take(MAX_DOWNLOAD + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_DOWNLOAD {
        return Err("file too large".into());
    }
    if !looks_like_exe(&bytes) {
        return Err("downloaded file is not a Windows program".into());
    }
    let dir = update_dir(current_exe);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dest = dir.join("discord-activity-studio-new.exe");
    std::fs::write(&dest, &bytes).map_err(|e| e.to_string())?;
    Ok(dest)
}

/// Swap in `new_exe`: the running exe is renamed to `*.old` (allowed on
/// Windows even while running), the new file takes its place. On any failure
/// the old exe is put back.
pub fn install(new_exe: &Path, current_exe: &Path) -> std::io::Result<()> {
    let head = {
        let mut f = std::fs::File::open(new_exe)?;
        let mut buf = [0u8; 64];
        let n = f.read(&mut buf)?;
        buf[..n].to_vec()
    };
    if !looks_like_exe(&head) {
        return Err(std::io::Error::other("not a Windows program"));
    }
    let old = current_exe.with_extension("old");
    let _ = std::fs::remove_file(&old);
    std::fs::rename(current_exe, &old)?;
    if let Err(e) = std::fs::copy(new_exe, current_exe) {
        let _ = std::fs::remove_file(current_exe);
        let _ = std::fs::rename(&old, current_exe);
        return Err(e);
    }
    let _ = std::fs::remove_file(new_exe);
    Ok(())
}

/// Remove the leftover `*.old` from a previous update.
pub fn cleanup_old(current_exe: &Path) {
    let _ = std::fs::remove_file(current_exe.with_extension("old"));
}
