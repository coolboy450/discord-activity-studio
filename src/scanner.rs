//! Background scanner for running process names (auto-switch).
//!
//! It only runs while auto-switch is enabled. Names are handed to the app
//! over a channel and compared with the user's rules; they are never logged
//! or sent anywhere.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

pub const SCAN_INTERVAL: Duration = Duration::from_secs(3);

/// Names of all running processes, sorted and de-duplicated.
pub fn running_process_names(system: &mut System) -> Vec<String> {
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    let mut names: Vec<String> = system
        .processes()
        .values()
        .map(|p| p.name().to_string_lossy().into_owned())
        .collect();
    names.sort_unstable_by_key(|n| n.to_lowercase());
    names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    names
}

/// Start the scanner thread. It sends a new list only when it changed.
pub fn spawn(enabled: Arc<AtomicBool>, on_change: Box<dyn Fn() + Send>) -> Receiver<Vec<String>> {
    let (tx, rx) = mpsc::channel();
    let _ = thread::Builder::new()
        .name("process-scanner".into())
        .spawn(move || {
            let mut system = System::new();
            let mut last: Option<Vec<String>> = None;
            loop {
                if enabled.load(Ordering::Relaxed) {
                    let names = running_process_names(&mut system);
                    if last.as_ref() != Some(&names) {
                        last = Some(names.clone());
                        if tx.send(names).is_err() {
                            return; // app closed
                        }
                        on_change();
                    }
                } else if last.take().is_some() {
                    // Tell the app nothing is being watched any more.
                    if tx.send(Vec::new()).is_err() {
                        return;
                    }
                    on_change();
                }
                thread::sleep(SCAN_INTERVAL);
            }
        });
    rx
}
