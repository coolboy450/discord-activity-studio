//! Per-account activities: READY user capture, overrides in MultiClient, and AppCore wiring.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{self, Cursor, Read, Write};
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use discord_activity_studio::config_store::ConfigStore;
use discord_activity_studio::core::AppCore;
use discord_activity_studio::discord::ipc::{
    Connector, IpcError, IpcStream, OP_FRAME, encode_frame,
};
use discord_activity_studio::discord::{
    AccountInfo, AccountOverride, ClientInfo, IpcCommand, IpcEvent, IpcEventKind, MultiClient,
    PresenceClient, PresenceSink, build_activity,
};
use discord_activity_studio::model::{AccountMode, AccountRule, Config, Profile};
use serde_json::{Value, json};

type Written = Arc<Mutex<Vec<u8>>>;
/// (endpoint number, READY user (id, name), scripted SET_ACTIVITY replies)
type Spec<'a> = (usize, Option<(&'a str, &'a str)>, u64);

struct Stream {
    input: Cursor<Vec<u8>>,
    written: Written,
}
impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.input.read(buf)
    }
}
impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.written.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct Pipe {
    script: Option<Vec<u8>>,
    written: Written,
}
impl Connector for Pipe {
    fn connect(&mut self) -> Result<Box<dyn IpcStream>, IpcError> {
        let script = self.script.take().ok_or(IpcError::DiscordNotRunning)?;
        Ok(Box::new(Stream {
            input: Cursor::new(script),
            written: self.written.clone(),
        }))
    }
}

fn script(user: Option<(&str, &str)>, replies: u64) -> Vec<u8> {
    let data = match user {
        Some((id, name)) => json!({ "user": { "id": id, "username": name, "global_name": null } }),
        None => json!({}),
    };
    let mut frames = vec![json!({ "cmd": "DISPATCH", "evt": "READY", "data": data })];
    for n in 1..=replies {
        let nonce = format!("das-{}-{n}", std::process::id());
        frames.push(json!({ "cmd": "SET_ACTIVITY", "evt": null, "nonce": nonce, "data": {} }));
    }
    frames
        .iter()
        .flat_map(|f| encode_frame(OP_FRAME, f))
        .collect()
}

struct Fake {
    pipes: Arc<Mutex<HashMap<usize, Pipe>>>,
    written: HashMap<usize, Written>,
}

impl Fake {
    fn new(pipes: &[Spec]) -> Self {
        let mut map = HashMap::new();
        let mut written = HashMap::new();
        for &(index, user, replies) in pipes {
            let w: Written = Arc::default();
            written.insert(index, w.clone());
            map.insert(
                index,
                Pipe {
                    script: Some(script(user, replies)),
                    written: w,
                },
            );
        }
        Self {
            pipes: Arc::new(Mutex::new(map)),
            written,
        }
    }

    fn client(&self) -> MultiClient {
        let pipes = self.pipes.clone();
        MultiClient::new(
            Box::new(move |i| {
                let taken = pipes.lock().unwrap().remove(&i);
                match taken {
                    Some(p) => Box::new(p) as Box<dyn Connector>,
                    None => Box::new(Pipe {
                        script: None,
                        written: Arc::default(),
                    }),
                }
            }),
            Arc::new(AtomicBool::new(true)),
        )
    }

    /// `details` of every SET_ACTIVITY this fake Discord received (null = cleared).
    fn shown(&self, index: usize) -> Vec<Value> {
        let bytes = self.written[&index].lock().unwrap().clone();
        let mut r = Cursor::new(bytes.clone());
        let mut out = Vec::new();
        while (r.position() as usize) < bytes.len() {
            let frame = discord_activity_studio::discord::ipc::read_frame(&mut r)
                .unwrap()
                .1;
            if frame["cmd"] == json!("SET_ACTIVITY") {
                out.push(
                    frame
                        .pointer("/args/activity/details")
                        .cloned()
                        .unwrap_or(Value::Null),
                );
            }
        }
        out
    }
}

fn activity(details: &str) -> Box<discord_activity_studio::discord::Activity> {
    let mut p = Profile::new("P");
    p.details = details.into();
    Box::new(build_activity(&p, 1))
}

const APP: &str = "123456789012345678";

#[test]
fn ready_user_is_captured_per_client() {
    let fake = Fake::new(&[(0, Some(("111", "alice")), 0), (1, None, 0)]);
    let mut client = fake.client();
    client.connect(APP).unwrap();
    let infos = client.clients();
    assert_eq!(infos.len(), 2);
    assert_eq!(infos[0].account_key(), "111");
    assert_eq!(infos[0].label(), "alice");
    assert_eq!(infos[1].account_key(), "pipe-1");
    assert_eq!(infos[1].label(), "Discord #1");
}

#[test]
fn overrides_change_what_each_account_shows() {
    let fake = Fake::new(&[
        (0, Some(("111", "alice")), 1),
        (1, Some(("222", "bob")), 1),
        (2, Some(("333", "carol")), 1),
    ]);
    let mut client = fake.client();
    client.connect(APP).unwrap();
    client.set_overrides(vec![
        AccountOverride {
            account_key: "222".into(),
            activity: Some(activity("bob-only")),
        },
        AccountOverride {
            account_key: "333".into(),
            activity: None,
        },
    ]);
    client.set_activity(Some(&activity("default"))).unwrap();
    assert_eq!(fake.shown(0), vec![json!("default")]);
    assert_eq!(fake.shown(1), vec![json!("bob-only")]);
    assert_eq!(fake.shown(2), vec![Value::Null], "'off' account is cleared");
}

#[test]
fn clear_clears_every_account_even_with_overrides() {
    let fake = Fake::new(&[(0, Some(("111", "a")), 1), (1, Some(("222", "b")), 1)]);
    let mut client = fake.client();
    client.connect(APP).unwrap();
    client.set_overrides(vec![AccountOverride {
        account_key: "222".into(),
        activity: Some(activity("pinned")),
    }]);
    client.set_activity(None).unwrap();
    assert_eq!(fake.shown(0), vec![Value::Null]);
    assert_eq!(fake.shown(1), vec![Value::Null]);
}

#[test]
fn account_info_display_prefers_global_name() {
    let a = AccountInfo {
        id: "1".into(),
        username: "user".into(),
        global_name: Some("Nice Name".into()),
    };
    assert_eq!(a.display_name(), "Nice Name");
    let b = AccountInfo {
        global_name: Some("  ".into()),
        ..a
    };
    assert_eq!(b.display_name(), "user");
}

// ---- AppCore wiring -------------------------------------------------------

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
    config.settings.application_id = APP.into();
    let core = AppCore::with_config(
        config,
        ConfigStore::in_dir(dir.path()),
        Box::new(sink.clone()),
    );
    (dir, core, sink)
}

fn client(pipe: usize, id: &str, name: &str) -> ClientInfo {
    ClientInfo {
        pipe,
        account: Some(AccountInfo {
            id: id.into(),
            username: name.into(),
            global_name: None,
        }),
    }
}

fn connected_event(clients: Vec<ClientInfo>) -> IpcEvent {
    IpcEvent {
        kind: IpcEventKind::Connected,
        connected: true,
        clients,
        at: SystemTime::now(),
    }
}

fn last_overrides(sink: &FakeSink) -> Vec<AccountOverride> {
    match sink.0.borrow().last().unwrap() {
        IpcCommand::Apply { overrides, .. } => overrides.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn new_accounts_are_remembered_and_follow_by_default() {
    let (_d, mut core, sink) = core();
    core.handle_event(connected_event(vec![client(0, "111", "alice")]));
    let rules = &core.config.settings.accounts;
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0].account_id, "111");
    assert_eq!(rules[0].name, "alice");
    assert_eq!(rules[0].mode, AccountMode::Follow);
    assert!(core.is_dirty());
    core.apply_selected().unwrap();
    assert!(last_overrides(&sink).is_empty());
}

#[test]
fn pinned_and_off_accounts_become_overrides() {
    let (_d, mut core, sink) = core();
    let work = core.config.profiles[1].id.clone();
    core.config.settings.accounts = vec![
        AccountRule {
            account_id: "111".into(),
            mode: AccountMode::Profile,
            profile_id: Some(work),
            ..AccountRule::default()
        },
        AccountRule {
            account_id: "222".into(),
            mode: AccountMode::Off,
            ..AccountRule::default()
        },
        AccountRule {
            account_id: "333".into(),
            ..AccountRule::default()
        },
    ];
    core.apply_selected().unwrap();
    let o = last_overrides(&sink);
    assert_eq!(o.len(), 2);
    assert_eq!(o[0].account_key, "111");
    assert_eq!(
        o[0].activity.as_ref().unwrap().details.as_deref(),
        Some("กำลังทำงาน")
    );
    assert_eq!(o[1].account_key, "222");
    assert!(o[1].activity.is_none());
}

#[test]
fn deleting_a_pinned_profile_makes_the_account_follow_again() {
    let (_d, mut core, _s) = core();
    let work = core.config.profiles[1].id.clone();
    core.config.settings.accounts = vec![AccountRule {
        account_id: "111".into(),
        mode: AccountMode::Profile,
        profile_id: Some(work.clone()),
        ..AccountRule::default()
    }];
    core.config.delete_profile(&work);
    assert_eq!(core.config.settings.accounts[0].mode, AccountMode::Follow);
    assert!(core.config.settings.accounts[0].profile_id.is_none());
}

#[test]
fn auto_switch_applies_restores_and_clears() {
    let (_d, mut core, sink) = core();
    core.config.settings.auto_switch = true;
    let vscode = core
        .config
        .profiles
        .iter()
        .find(|p| p.name == "VS Code")
        .unwrap()
        .id
        .clone();
    let manual = core.config.profiles[0].id.clone();
    let selected_before = core.config.selected_profile_id.clone();

    // Nothing running: nothing happens.
    core.handle_scan(vec!["explorer.exe".into()]);
    assert!(sink.0.borrow().is_empty());

    // VS Code starts: its profile is applied, the selection is untouched.
    core.handle_scan(vec!["Code.exe".into()]);
    match sink.0.borrow().last().unwrap() {
        IpcCommand::Apply { profile_id, .. } => assert_eq!(profile_id, &vscode),
        other => panic!("{other:?}"),
    }
    assert_eq!(core.config.selected_profile_id, selected_before);
    let n = sink.0.borrow().len();
    core.handle_scan(vec!["Code.exe".into(), "x.exe".into()]);
    assert_eq!(sink.0.borrow().len(), n, "no re-apply while still matching");

    // VS Code closes and the user had applied nothing by hand: cleared.
    core.handle_scan(vec![]);
    assert!(matches!(sink.0.borrow().last().unwrap(), IpcCommand::Clear));

    // With a manual profile, it comes back after the app closes.
    core.apply_profile(&manual).unwrap();
    core.handle_scan(vec!["Code.exe".into()]);
    core.handle_scan(vec![]);
    match sink.0.borrow().last().unwrap() {
        IpcCommand::Apply { profile_id, .. } => assert_eq!(profile_id, &manual),
        other => panic!("{other:?}"),
    }
}

#[test]
fn auto_switch_off_does_nothing_and_keeps_names_in_memory_only() {
    let (_d, mut core, sink) = core();
    assert!(!core.config.settings.auto_switch);
    core.handle_scan(vec!["Code.exe".into()]);
    assert!(sink.0.borrow().is_empty());
    assert_eq!(core.running, vec!["Code.exe".to_string()]);
    let json = serde_json::to_string(&core.config).unwrap();
    assert!(!json.contains("explorer"));
}

#[test]
fn label_includes_username_when_display_name_differs() {
    let c = client_with_global("222", "xcvryn_official", Some("xcvryn"));
    assert_eq!(c.label(), "xcvryn (@xcvryn_official)");
    let same = client_with_global("1", "alice", Some("alice"));
    assert_eq!(same.label(), "alice");
}

fn client_with_global(id: &str, user: &str, global: Option<&str>) -> ClientInfo {
    ClientInfo {
        pipe: 0,
        account: Some(AccountInfo {
            id: id.into(),
            username: user.into(),
            global_name: global.map(str::to_string),
        }),
    }
}
