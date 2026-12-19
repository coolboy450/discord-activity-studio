//! "What am I editing" for the Discord card, read **locally**:
//! 1. from the optional VS Code extension's state file (adds `{line}` `{col}`
//!    `{problems}` `{errors}` `{warnings}`), else
//! 2. from the title of the focused editor window (`file - folder - Visual Studio Code`).
//!
//! No network is involved; the text only reaches Discord if a profile contains
//! one of the placeholders.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EditorInfo {
    /// Active file name, e.g. `module-importer.cjs` (empty when no file is open).
    pub file: String,
    /// Folder / workspace name, e.g. `noob-dev-portfolio`.
    pub workspace: String,
    /// Cursor line / column (1-based) and problem counts. Only known when the
    /// optional VS Code extension is installed; `None` otherwise.
    pub line: Option<u32>,
    pub col: Option<u32>,
    pub errors: Option<u32>,
    pub warnings: Option<u32>,
}

pub const PLACEHOLDERS: [&str; 8] = [
    "{file}",
    "{workspace}",
    "{lang}",
    "{line}",
    "{col}",
    "{problems}",
    "{errors}",
    "{warnings}",
];

/// The extension's state older than this is ignored.
const STATE_MAX_AGE_MS: i64 = 20_000;

pub fn has_placeholder(text: &str) -> bool {
    PLACEHOLDERS.iter().any(|p| text.contains(p))
}

impl EditorInfo {
    /// Errors + warnings, like the VS Code status bar; `None` without the extension.
    pub fn problems(&self) -> Option<u32> {
        match (self.errors, self.warnings) {
            (None, None) => None,
            (e, w) => Some(e.unwrap_or(0) + w.unwrap_or(0)),
        }
    }

    pub fn extension(&self) -> Option<&str> {
        let (stem, ext) = self.file.rsplit_once('.')?;
        (!stem.is_empty() && !ext.is_empty()).then_some(ext)
    }

    /// Image key for the file type (`js`, `ts`, `python` …); `code` when unknown.
    pub fn lang_key(&self) -> &'static str {
        match self
            .extension()
            .map(str::to_ascii_lowercase)
            .as_deref()
            .unwrap_or("")
        {
            "js" | "cjs" | "mjs" | "jsx" => "js",
            "ts" | "tsx" | "mts" | "cts" => "ts",
            "py" | "pyw" | "ipynb" => "python",
            "rs" => "rust",
            "html" | "htm" => "html",
            "css" | "scss" | "sass" | "less" => "css",
            "json" | "jsonc" => "json",
            "md" | "mdx" => "markdown",
            "cs" => "csharp",
            "c" | "h" => "c",
            "cpp" | "cc" | "cxx" | "hpp" => "cpp",
            "java" => "java",
            "go" => "go",
            "php" => "php",
            "rb" => "ruby",
            "sh" | "bash" | "zsh" | "ps1" | "bat" => "shell",
            "yml" | "yaml" | "toml" => "yaml",
            "sql" => "sql",
            "vue" => "vue",
            "gd" | "gdscript" => "godot",
            _ => "code",
        }
    }
}

/// Replace `{file}`, `{workspace}`, `{lang}`; missing values become empty.
pub fn substitute(template: &str, info: Option<&EditorInfo>) -> String {
    let (file, workspace, lang) = match info {
        Some(i) => (i.file.as_str(), i.workspace.as_str(), i.lang_key()),
        None => ("", "", "code"),
    };
    let num = |n: Option<u32>| n.map(|n| n.to_string()).unwrap_or_default();
    template
        .replace("{file}", file)
        .replace("{workspace}", workspace)
        .replace("{lang}", lang)
        .replace("{line}", &num(info.and_then(|i| i.line)))
        .replace("{col}", &num(info.and_then(|i| i.col)))
        .replace("{problems}", &num(info.and_then(EditorInfo::problems)))
        .replace("{errors}", &num(info.and_then(|i| i.errors)))
        .replace("{warnings}", &num(info.and_then(|i| i.warnings)))
}

/// Parse the state file written by the VS Code extension. `None` when it is
/// malformed or older than 20 s (VS Code closed / not focused for a while).
pub fn parse_state(json: &str, now_ms: i64) -> Option<EditorInfo> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let updated = v.get("updated")?.as_i64()?;
    if (now_ms - updated).abs() > STATE_MAX_AGE_MS {
        return None;
    }
    let text = |k: &str| {
        v.get(k)
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .chars()
            .take(128)
            .collect::<String>()
    };
    let num = |k: &str| {
        v.get(k)
            .and_then(serde_json::Value::as_u64)
            .map(|n| n.min(u64::from(u32::MAX)) as u32)
    };
    Some(EditorInfo {
        file: text("file"),
        workspace: text("workspace"),
        line: num("line"),
        col: num("col"),
        errors: num("errors"),
        warnings: num("warnings"),
    })
}

fn read_state() -> Option<EditorInfo> {
    let text = std::fs::read_to_string(crate::paths::editor_state_file()).ok()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_millis() as i64;
    parse_state(&text, now)
}

/// Parse a VS Code style title: `● file - folder - Visual Studio Code`,
/// `folder - Visual Studio Code` (nothing open) or `file - Visual Studio Code`.
/// Returns `None` for titles that do not look like an editor window.
pub fn parse_title(title: &str) -> Option<EditorInfo> {
    let parts: Vec<&str> = title.split(" - ").map(str::trim).collect();
    let app = parts.last()?;
    let looks_like_editor = app.contains("Visual Studio Code")
        || app.contains("Cursor")
        || app.contains("VSCodium")
        || app.contains("Windsurf");
    if parts.len() < 2 || !looks_like_editor {
        return None;
    }
    let clean = |s: &str| {
        s.trim_start_matches(['●', '•', '*', ' '])
            .trim_end_matches(" [Administrator]")
            .trim_end_matches(" [Extension Development Host]")
            .trim()
            .to_string()
    };
    let body = &parts[..parts.len() - 1];
    Some(match body {
        [workspace] => EditorInfo {
            workspace: clean(workspace),
            ..EditorInfo::default()
        },
        [file, .., workspace] => EditorInfo {
            file: clean(file),
            workspace: clean(workspace),
            ..EditorInfo::default()
        },
        [] => return None,
    })
}

/// Title of the focused window if it belongs to a program whose name contains
/// `filter` (e.g. `code`). Windows only.
#[cfg(windows)]
fn foreground_title(filter: &str) -> Option<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
    };
    use windows::core::PWSTR;

    // SAFETY: plain Win32 queries on a window handle returned by the OS; all
    // buffers are local and sized as passed.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if !ok {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        let exe = path.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
        let filter = filter.trim().to_lowercase();
        if !filter.is_empty() && !exe.contains(&filter) {
            return None;
        }
        let mut title = [0u16; 512];
        let n = GetWindowTextW(hwnd, &mut title);
        (n > 0).then(|| String::from_utf16_lossy(&title[..n as usize]))
    }
}

#[cfg(not(windows))]
fn foreground_title(_filter: &str) -> Option<String> {
    None
}

pub fn is_supported() -> bool {
    cfg!(windows)
}

/// Poll the focused window (1.5 s) while `enabled`. Sends the editor info when
/// it changes; focusing another program keeps the last value.
pub fn spawn(
    enabled: Arc<AtomicBool>,
    filter: Arc<Mutex<String>>,
    on_change: Box<dyn Fn() + Send>,
) -> Receiver<EditorInfo> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut last: Option<EditorInfo> = None;
        loop {
            thread::sleep(Duration::from_millis(1500));
            if !enabled.load(Ordering::Relaxed) {
                continue;
            }
            let f = filter.lock().map(|f| f.clone()).unwrap_or_default();
            let from_title = || foreground_title(&f).and_then(|t| parse_title(&t));
            let Some(info) = read_state()
                .map(|mut i| {
                    // The extension has no file on Welcome/Settings tabs: use the title's.
                    if i.file.is_empty()
                        && let Some(t) = from_title()
                    {
                        i.file = t.file;
                    }
                    i
                })
                .or_else(from_title)
            else {
                continue;
            };
            if last.as_ref() != Some(&info) {
                last = Some(info.clone());
                if tx.send(info).is_err() {
                    break;
                }
                on_change();
            }
        }
    });
    rx
}
