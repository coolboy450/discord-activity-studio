//! AppCore state machine and IPC worker behaviour, with fakes instead of Discord.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime};

use discord_activity_studio::config_store::ConfigStore;
use discord_activity_studio::core::{
    AppCore, AppError, ApplyBlocked, Connection, SAVE_DEBOUNCE, SaveState,
};
use discord_activity_studio::discord::payload::Activity;
use discord_activity_studio::discord::{
    IpcCommand, IpcError, IpcEvent, IpcEventKind, IpcOp, IpcWorker, PresenceClient, PresenceSink,
};
use discord_activity_studio::model::Config;
use discord_activity_studio::validation::Issue;

const APP_ID: &str = "123456789012345678";

#[derive(Clone, Default)]
struct FakeSink(Rc<RefCell<Vec<IpcCommand>>>);
impl PresenceSink for FakeSink {
    fn send(&self, command: IpcCommand) {
        self.0.borrow_mut().push(command);
    }
}

fn core() -> (tempfile::TempDir, AppCore, FakeSink) {
    let dir = tempfile::tempdir().unwrap();
    let sink = FakeSink::default();
    let mut config = Config::with_presets();
    config.settings.application_id = APP_ID.into();
    let core = AppCore::with_config(
        config,
        ConfigStore::in_dir(dir.path()),
        Box::new(sink.clone()),
    );
    (dir, core, sink)
}

fn event(kind: IpcEventKind, connected: bool) -> IpcEvent {
    IpcEvent {
        kind,
        connected,
        clients: vec![],
        at: SystemTime::now(),
    }
}

#[test]
fn apply_sends_selected_profile() {
    let (_d, mut core, sink) = core();
    let id = core.config.selected_profile_id.clone().unwrap();
    core.apply_selected().unwrap();
    assert!(core.is_busy());
    assert_eq!(core.connection, Connection::Busy(IpcOp::Apply));
    match &sink.0.borrow()[0] {
        IpcCommand::Apply {
            application_id,
            profile_id,
            activity,
            ..
        } => {
            assert_eq!(application_id, APP_ID);
            assert_eq!(profile_id, &id);
            assert_eq!(activity.details.as_deref(), Some("กำลังนอนหลับ"));
        }
        other => panic!("{other:?}"),
    }
    core.handle_event(event(
        IpcEventKind::Applied {
            profile_id: id.clone(),
        },
        true,
    ));
    assert!(!core.is_busy());
    assert_eq!(core.connection, Connection::Connected);
    assert_eq!(core.live.as_ref().unwrap().profile_id, id);
    assert!(core.last_update.is_some());
}

#[test]
fn apply_is_blocked_with_reason() {
    let (_d, mut core, sink) = core();

    core.config.clear_selection();
    assert_eq!(core.apply_selected(), Err(ApplyBlocked::NoProfileSelected));

    let id = core.config.profiles[0].id.clone();
    core.config.select_profile(&id);
    core.config.profile_mut(&id).unwrap().enabled = false;
    assert_eq!(core.apply_selected(), Err(ApplyBlocked::ProfileDisabled));
    core.config.profile_mut(&id).unwrap().enabled = true;

    core.config.settings.application_id = "abc".into();
    assert_eq!(
        core.apply_selected(),
        Err(ApplyBlocked::ApplicationId(Issue::ApplicationIdNotNumeric))
    );
    core.config.settings.application_id = APP_ID.into();

    core.config.profile_mut(&id).unwrap().details = "x".into();
    assert!(matches!(core.apply_selected(), Err(ApplyBlocked::InvalidProfile(v)) if v.len() == 1));
    assert!(matches!(core.last_error, Some(AppError::Blocked(_))));
    assert!(sink.0.borrow().is_empty(), "nothing sent while blocked");
}

#[test]
fn clear_resets_live_state() {
    let (_d, mut core, sink) = core();
    let id = core.config.selected_profile_id.clone().unwrap();
    core.apply_selected().unwrap();
    core.handle_event(event(IpcEventKind::Applied { profile_id: id }, true));
    core.clear();
    assert_eq!(sink.0.borrow().last(), Some(&IpcCommand::Clear));
    core.handle_event(event(IpcEventKind::Cleared, true));
    assert!(core.live.is_none());
    assert_eq!(core.connection, Connection::Connected);
}

#[test]
fn discord_unavailable_shows_disconnected_error() {
    let (_d, mut core, _sink) = core();
    core.apply_selected().unwrap();
    core.handle_event(event(
        IpcEventKind::Failed {
            op: IpcOp::Apply,
            error: IpcError::DiscordNotRunning,
        },
        false,
    ));
    assert!(!core.is_busy());
    assert!(core.live.is_none());
    assert_eq!(
        core.connection,
        Connection::Disconnected(Some(IpcError::DiscordNotRunning))
    );
    assert_eq!(
        core.last_error,
        Some(AppError::Ipc {
            op: IpcOp::Apply,
            error: IpcError::DiscordNotRunning
        })
    );
    core.dismiss_error();
    assert!(core.last_error.is_none());
}

#[test]
fn reapplying_live_profile_keeps_timer_and_detects_edits() {
    let (_d, mut core, sink) = core();
    let id = core.config.selected_profile_id.clone().unwrap();
    core.apply_selected().unwrap();
    core.handle_event(event(
        IpcEventKind::Applied {
            profile_id: id.clone(),
        },
        true,
    ));
    let started = core.live.as_ref().unwrap().started_at_ms;
    assert!(!core.live_is_outdated());

    core.config.profile_mut(&id).unwrap().state = "Edited".into();
    assert!(core.live_is_outdated());

    std::thread::sleep(Duration::from_millis(5));
    core.apply_selected().unwrap();
    match sink.0.borrow().last().unwrap() {
        IpcCommand::Apply { activity, .. } => {
            assert_eq!(activity.timestamps.as_ref().unwrap().start, started);
        }
        other => panic!("{other:?}"),
    }
    core.handle_event(event(IpcEventKind::Applied { profile_id: id }, true));
    assert!(!core.live_is_outdated());
}

#[test]
fn applying_another_profile_selects_it() {
    let (_d, mut core, _sink) = core();
    let other = core.config.profiles[3].id.clone();
    core.apply_profile(&other).unwrap();
    assert_eq!(
        core.config.selected_profile_id.as_deref(),
        Some(other.as_str())
    );
}

#[test]
fn startup_apply_respects_setting() {
    let (_d, mut core, sink) = core();
    assert!(core.startup_apply().is_none());
    core.config.settings.start_with_last_profile = true;
    assert_eq!(core.startup_apply(), Some(Ok(())));
    assert_eq!(sink.0.borrow().len(), 1);
}

#[test]
fn autosave_is_debounced() {
    let (dir, mut core, _sink) = core();
    let path = dir.path().join("config.json");
    core.mark_changed();
    assert_eq!(core.save_state, SaveState::Unsaved);
    assert!(!core.tick(Instant::now()));
    assert!(!path.exists());
    assert!(core.tick(Instant::now() + SAVE_DEBOUNCE + Duration::from_millis(1)));
    assert!(path.exists());
    assert!(matches!(core.save_state, SaveState::Saved(_)));
    assert!(!core.is_dirty());
}

#[test]
fn load_saves_first_run_config_immediately() {
    let dir = tempfile::tempdir().unwrap();
    let core = AppCore::load(
        ConfigStore::in_dir(dir.path()),
        Box::new(FakeSink::default()),
    );
    assert_eq!(core.config.profiles.len(), 17);
    assert!(dir.path().join("config.json").exists());
}

// ------------------------------------------------------------------ worker

/// PresenceClient fake: scripted connect results, records activities.
struct FakeClient {
    connect_results: Vec<Result<(), IpcError>>,
    set_results: Vec<Result<(), IpcError>>,
    connected: Option<String>,
}

impl PresenceClient for FakeClient {
    fn connect(&mut self, id: &str) -> Result<(), IpcError> {
        let r = if self.connect_results.is_empty() {
            Ok(())
        } else {
            self.connect_results.remove(0)
        };
        self.connected = r.is_ok().then(|| id.to_string());
        r
    }
    fn set_activity(&mut self, _a: Option<&Activity>) -> Result<(), IpcError> {
        if self.connected.is_none() {
            return Err(IpcError::NotConnected);
        }
        let r = if self.set_results.is_empty() {
            Ok(())
        } else {
            self.set_results.remove(0)
        };
        if matches!(r, Err(IpcError::Io(_))) {
            self.connected = None;
        }
        r
    }
    fn disconnect(&mut self) {
        self.connected = None;
    }
    fn is_connected(&self) -> bool {
        self.connected.is_some()
    }
    fn connected_application_id(&self) -> Option<&str> {
        self.connected.as_deref()
    }
}

fn run_worker(client: FakeClient, commands: Vec<IpcCommand>) -> Vec<IpcEvent> {
    let (mut worker, events) = IpcWorker::spawn(client, Box::new(|| {}));
    let n = commands.len();
    for c in commands {
        worker.send(c);
    }
    let out: Vec<IpcEvent> = (0..n)
        .map(|_| events.recv_timeout(Duration::from_secs(5)).unwrap())
        .collect();
    worker.shutdown();
    worker.join();
    out
}

fn apply_cmd() -> IpcCommand {
    let p = discord_activity_studio::model::Profile::new("P");
    IpcCommand::Apply {
        application_id: APP_ID.into(),
        profile_id: p.id.clone(),
        activity: Box::new(discord_activity_studio::discord::build_activity(&p, 0)),
        overrides: vec![],
    }
}

#[test]
fn worker_reports_discord_not_running() {
    let client = FakeClient {
        connect_results: vec![Err(IpcError::DiscordNotRunning)],
        set_results: vec![],
        connected: None,
    };
    let ev = run_worker(client, vec![apply_cmd()]);
    assert_eq!(
        ev[0].kind,
        IpcEventKind::Failed {
            op: IpcOp::Apply,
            error: IpcError::DiscordNotRunning
        }
    );
    assert!(!ev[0].connected);
}

#[test]
fn worker_clear_without_connection_succeeds() {
    let client = FakeClient {
        connect_results: vec![],
        set_results: vec![],
        connected: None,
    };
    let ev = run_worker(client, vec![IpcCommand::Clear]);
    assert_eq!(ev[0].kind, IpcEventKind::Cleared);
}

#[test]
fn worker_reconnects_once_after_stale_connection() {
    let client = FakeClient {
        connect_results: vec![Ok(()), Ok(())],
        // First apply works, second hits a broken pipe, retry succeeds.
        set_results: vec![Ok(()), Err(IpcError::Io("broken pipe".into())), Ok(())],
        connected: None,
    };
    let ev = run_worker(client, vec![apply_cmd(), apply_cmd()]);
    assert!(matches!(ev[0].kind, IpcEventKind::Applied { .. }));
    assert!(
        matches!(ev[1].kind, IpcEventKind::Applied { .. }),
        "{:?}",
        ev[1].kind
    );
    assert!(ev[1].connected);
}

#[test]
fn worker_shutdown_completes() {
    let client = FakeClient {
        connect_results: vec![],
        set_results: vec![],
        connected: None,
    };
    let (mut worker, events) = IpcWorker::spawn(client, Box::new(|| {}));
    worker.shutdown();
    let kinds: Vec<_> = (0..2)
        .map(|_| events.recv_timeout(Duration::from_secs(5)).unwrap().kind)
        .collect();
    assert_eq!(
        kinds,
        vec![IpcEventKind::Cleared, IpcEventKind::ShutdownComplete]
    );
    worker.join();
}

#[test]
fn generated_icon_has_expected_size() {
    let px = discord_activity_studio::icon::icon_rgba(32, [45, 212, 191]);
    assert_eq!(px.len(), 32 * 32 * 4);
    assert!(px.chunks(4).any(|p| p[3] == 255));
    assert_eq!(px[3], 0, "rounded corner is transparent");
}
