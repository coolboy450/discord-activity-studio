//! "What am I editing" for the Discord card, read **locally** from the title of
//! the focused editor window (VS Code shows `file - folder - Visual Studio Code`).
//! No extension and no network are involved; the text only reaches Discord if a
//! profile contains `{file}`, `{workspace}` or `{lang}`.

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
}

pub const PLACEHOLDERS: [&str; 3] = ["{file}", "{workspace}", "{lang}"];

pub fn has_placeholder(text: &str) -> bool {
    PLACEHOLDERS.iter().any(|p| text.contains(p))
}

impl EditorInfo {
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
    template
        .replace("{file}", file)
        .replace("{workspace}", workspace)
        .replace("{lang}", lang)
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
            file: String::new(),
            workspace: clean(workspace),
        },
        [file, .., workspace] => EditorInfo {
            file: clean(file),
            workspace: clean(workspace),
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
            let Some(info) = foreground_title(&f).and_then(|t| parse_title(&t)) else {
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
