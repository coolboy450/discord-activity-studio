//! "Copy problem report": a text the user can paste to whoever helps them.
//!
//! It is built locally and only copied to the clipboard, never sent anywhere.
//! It contains no Application ID, account names, profile text or process
//! names, and user-name parts of file paths are masked.

use crate::core::{AppCore, Connection};
use crate::i18n::{self, Strings};

/// Mask the account-name part of Windows/Unix home paths.
pub fn redact_paths(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    loop {
        let hit = ["\\Users\\", "/Users/", "/home/"]
            .iter()
            .filter_map(|m| rest.find(m).map(|i| (i, *m)))
            .min_by_key(|(i, _)| *i);
        let Some((i, marker)) = hit else {
            out.push_str(rest);
            return out;
        };
        let after = i + marker.len();
        out.push_str(&rest[..after]);
        let tail = &rest[after..];
        let end = tail
            .find(['\\', '/', ' ', '"', '\'', '\n'])
            .unwrap_or(tail.len());
        if end > 0 {
            out.push_str("<user>");
        }
        rest = &tail[end..];
    }
}

/// Last `n` lines of `text`.
pub fn tail_lines(text: &str, n: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

pub fn build_report(core: &AppCore, s: &Strings, log_text: &str) -> String {
    let c = &core.config;
    let conn = match &core.connection {
        Connection::Idle => "idle".to_string(),
        Connection::Busy(op) => format!("busy ({op:?})"),
        Connection::Connected => "connected".to_string(),
        Connection::Disconnected(Some(e)) => format!("disconnected ({e})"),
        Connection::Disconnected(None) => "disconnected".to_string(),
    };
    let last_error = core
        .last_error
        .as_ref()
        .map_or("-".to_string(), |e| i18n::app_error_text(s, e));
    let report = format!(
        "Discord Activity Studio {} ({} {})\n\
         connection: {conn}\n\
         last error: {last_error}\n\
         discord clients: {} | accounts remembered: {}\n\
         profiles: {} | auto rules: {} | auto-switch: {}\n\
         theme: {:?} | language: {:?} | target: {:?}\n\
         \n--- log (last lines) ---\n{}\n",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        core.clients.len(),
        c.settings.accounts.len(),
        c.profiles.len(),
        c.auto_rules.len(),
        c.settings.auto_switch,
        c.settings.theme,
        c.settings.language,
        c.settings.discord_target,
        tail_lines(log_text, 60),
    );
    redact_paths(&report)
}
