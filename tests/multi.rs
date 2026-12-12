//! MultiClient: one activity, several running Discord clients.

use std::collections::HashMap;
use std::io::{self, Cursor, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use discord_activity_studio::discord::ipc::{
    Connector, IpcError, IpcStream, OP_FRAME, encode_frame,
};
use discord_activity_studio::discord::{MultiClient, PresenceClient, build_activity};
use discord_activity_studio::model::Profile;
use serde_json::{Value, json};

type Written = Arc<Mutex<Vec<u8>>>;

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

fn nonce(n: u64) -> String {
    format!("das-{}-{n}", std::process::id())
}

/// READY, then `replies` successful SET_ACTIVITY answers.
fn script(replies: u64) -> Vec<u8> {
    let mut frames = vec![json!({ "cmd": "DISPATCH", "evt": "READY", "data": {} })];
    for n in 1..=replies {
        frames.push(json!({ "cmd": "SET_ACTIVITY", "evt": null, "nonce": nonce(n), "data": {} }));
    }
    frames
        .iter()
        .flat_map(|f| encode_frame(OP_FRAME, f))
        .collect()
}

/// A fake PC: `scripts` maps endpoint number → scripted Discord. Others are not running.
struct Fake {
    pipes: Arc<Mutex<HashMap<usize, Pipe>>>,
    written: HashMap<usize, Written>,
}

impl Fake {
    fn new(scripts: &[(usize, u64)]) -> Self {
        let mut pipes = HashMap::new();
        let mut written = HashMap::new();
        for &(index, replies) in scripts {
            let w: Written = Arc::default();
            written.insert(index, w.clone());
            pipes.insert(
                index,
                Pipe {
                    script: Some(script(replies)),
                    written: w,
                },
            );
        }
        Self {
            pipes: Arc::new(Mutex::new(pipes)),
            written,
        }
    }

    fn client(&self, all: bool) -> (MultiClient, Arc<AtomicBool>) {
        let pipes = self.pipes.clone();
        let flag = Arc::new(AtomicBool::new(all));
        let client = MultiClient::new(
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
            flag.clone(),
        );
        (client, flag)
    }

    /// Frames this fake Discord received, decoded.
    fn received(&self, index: usize) -> Vec<Value> {
        let bytes = self.written[&index].lock().unwrap().clone();
        let mut r = Cursor::new(bytes.clone());
        let mut out = Vec::new();
        while (r.position() as usize) < bytes.len() {
            out.push(
                discord_activity_studio::discord::ipc::read_frame(&mut r)
                    .unwrap()
                    .1,
            );
        }
        out
    }

    fn set_activity_frames(&self, index: usize) -> usize {
        self.received(index)
            .iter()
            .filter(|f| f["cmd"] == json!("SET_ACTIVITY"))
            .count()
    }
}

fn activity() -> discord_activity_studio::discord::Activity {
    let mut p = Profile::new("P");
    p.details = "Coding".into();
    build_activity(&p, 1)
}

const APP: &str = "123456789012345678";

#[test]
fn sends_to_every_running_discord() {
    let fake = Fake::new(&[(0, 1), (2, 1)]);
    let (mut client, _) = fake.client(true);
    client.connect(APP).unwrap();
    assert_eq!(client.connected_pipes(), vec![0, 2]);
    client.set_activity(Some(&activity())).unwrap();
    assert_eq!(fake.set_activity_frames(0), 1);
    assert_eq!(fake.set_activity_frames(2), 1);
    assert_eq!(client.connected_application_id(), Some(APP));
}

#[test]
fn first_only_mode_uses_one_discord() {
    let fake = Fake::new(&[(0, 1), (2, 1)]);
    let (mut client, _) = fake.client(false);
    client.connect(APP).unwrap();
    assert_eq!(client.connected_pipes(), vec![0]);
    client.set_activity(Some(&activity())).unwrap();
    assert_eq!(fake.set_activity_frames(0), 1);
    assert!(
        fake.written[&2].lock().unwrap().is_empty(),
        "second Discord never contacted"
    );
}

#[test]
fn switching_to_first_only_drops_the_others() {
    let fake = Fake::new(&[(0, 1), (3, 1)]);
    let (mut client, flag) = fake.client(true);
    client.connect(APP).unwrap();
    assert_eq!(client.connected_pipes(), vec![0, 3]);
    flag.store(false, Ordering::Relaxed);
    client.set_activity(Some(&activity())).unwrap();
    assert_eq!(client.connected_pipes(), vec![0]);
    assert_eq!(fake.set_activity_frames(3), 0);
}

#[test]
fn no_discord_running() {
    let fake = Fake::new(&[]);
    let (mut client, _) = fake.client(true);
    assert_eq!(client.connect(APP), Err(IpcError::DiscordNotRunning));
    assert!(!client.is_connected());
    assert_eq!(client.connected_application_id(), None);
    assert_eq!(client.set_activity(None), Err(IpcError::NotConnected));
}

#[test]
fn one_dead_discord_does_not_fail_the_apply() {
    // Pipe 2 answers READY but then goes silent (closed): its SET_ACTIVITY read fails.
    let fake = Fake::new(&[(0, 1), (2, 0)]);
    let (mut client, _) = fake.client(true);
    client.connect(APP).unwrap();
    client.set_activity(Some(&activity())).unwrap();
    assert_eq!(client.connected_pipes(), vec![0], "dead client dropped");
    assert!(client.is_connected());
}

#[test]
fn all_dead_reports_error_and_disconnects() {
    let fake = Fake::new(&[(0, 0), (1, 0)]);
    let (mut client, _) = fake.client(true);
    client.connect(APP).unwrap();
    let err = client.set_activity(Some(&activity())).unwrap_err();
    assert!(matches!(err, IpcError::Io(_)), "{err:?}");
    assert!(!client.is_connected());
}

#[test]
fn discord_started_later_is_picked_up_on_next_apply() {
    let fake = Fake::new(&[(0, 2)]);
    let (mut client, _) = fake.client(true);
    client.connect(APP).unwrap();
    assert_eq!(client.connected_pipes(), vec![0]);
    // A second Discord starts after the first Apply.
    let w: Written = Arc::default();
    fake.pipes.lock().unwrap().insert(
        1,
        Pipe {
            script: Some(script(1)),
            written: w.clone(),
        },
    );
    client.set_activity(Some(&activity())).unwrap();
    assert_eq!(client.connected_pipes(), vec![0, 1]);
    assert!(!w.lock().unwrap().is_empty());
}

#[test]
fn clear_goes_to_every_connected_discord() {
    let fake = Fake::new(&[(0, 2), (1, 2)]);
    let (mut client, _) = fake.client(true);
    client.connect(APP).unwrap();
    client.set_activity(Some(&activity())).unwrap();
    client.set_activity(None).unwrap();
    assert_eq!(fake.set_activity_frames(0), 2);
    assert_eq!(fake.set_activity_frames(1), 2);
    let last = fake
        .received(1)
        .into_iter()
        .rfind(|f| f["cmd"] == json!("SET_ACTIVITY"))
        .unwrap();
    assert!(last["args"].get("activity").is_none());
}

#[test]
fn disconnect_closes_everything() {
    let fake = Fake::new(&[(0, 0), (1, 0)]);
    let (mut client, _) = fake.client(true);
    client.connect(APP).unwrap();
    client.disconnect();
    assert!(!client.is_connected());
    // A CLOSE frame (opcode 2) was sent to each.
    for i in [0, 1] {
        let bytes = fake.written[&i].lock().unwrap().clone();
        assert!(
            bytes.windows(4).any(|w| w == 2u32.to_le_bytes()),
            "pipe {i}"
        );
    }
}
