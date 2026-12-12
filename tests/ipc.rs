//! Discord IPC protocol tests against scripted fakes. No real Discord is used.

use std::io::{self, Cursor, Read, Write};
use std::sync::{Arc, Mutex};

use discord_activity_studio::discord::ipc::{
    Connector, IpcClient, IpcError, IpcStream, OP_CLOSE, OP_FRAME, OP_HANDSHAKE, OP_PING, OP_PONG,
    PresenceClient, encode_frame, read_frame,
};
use discord_activity_studio::discord::{SystemConnector, build_activity};
use discord_activity_studio::model::Profile;
use serde_json::{Value, json};

/// Reads scripted frames, records everything written.
struct ScriptedStream {
    input: Cursor<Vec<u8>>,
    written: Arc<Mutex<Vec<u8>>>,
}

impl Read for ScriptedStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.input.read(buf)
    }
}
impl Write for ScriptedStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.written.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct ScriptedConnector {
    script: Option<Vec<u8>>,
    written: Arc<Mutex<Vec<u8>>>,
}

impl ScriptedConnector {
    fn new(frames: &[(u32, Value)]) -> (Self, Arc<Mutex<Vec<u8>>>) {
        let written = Arc::new(Mutex::new(Vec::new()));
        let script = frames
            .iter()
            .flat_map(|(op, v)| encode_frame(*op, v))
            .collect();
        (
            Self {
                script: Some(script),
                written: written.clone(),
            },
            written,
        )
    }
}

impl Connector for ScriptedConnector {
    fn connect(&mut self) -> Result<Box<dyn IpcStream>, IpcError> {
        let script = self.script.take().ok_or(IpcError::DiscordNotRunning)?;
        Ok(Box::new(ScriptedStream {
            input: Cursor::new(script),
            written: self.written.clone(),
        }))
    }
}

struct Unavailable;
impl Connector for Unavailable {
    fn connect(&mut self) -> Result<Box<dyn IpcStream>, IpcError> {
        Err(IpcError::DiscordNotRunning)
    }
}

fn ready() -> (u32, Value) {
    (
        OP_FRAME,
        json!({ "cmd": "DISPATCH", "evt": "READY", "data": { "v": 1 } }),
    )
}

fn nonce(n: u64) -> String {
    format!("das-{}-{n}", std::process::id())
}

fn decode_all(bytes: &[u8]) -> Vec<(u32, Value)> {
    let mut r = Cursor::new(bytes.to_vec());
    let mut out = Vec::new();
    while (r.position() as usize) < bytes.len() {
        out.push(read_frame(&mut r).unwrap());
    }
    out
}

#[test]
fn frame_round_trip_and_limits() {
    let bytes = encode_frame(OP_FRAME, &json!({"a": "ไทย"}));
    assert_eq!(&bytes[0..4], &1u32.to_le_bytes());
    let (op, v) = read_frame(&mut Cursor::new(bytes)).unwrap();
    assert_eq!((op, v), (OP_FRAME, json!({"a": "ไทย"})));

    let mut huge = 1u32.to_le_bytes().to_vec();
    huge.extend_from_slice(&(64u32 * 1024 * 1024).to_le_bytes());
    assert!(matches!(
        read_frame(&mut Cursor::new(huge)),
        Err(IpcError::Protocol(_))
    ));
    assert!(matches!(
        read_frame(&mut Cursor::new(vec![1, 0])),
        Err(IpcError::Io(_))
    ));
}

#[test]
fn handshake_sends_only_version_and_application_id() {
    let (conn, written) = ScriptedConnector::new(&[ready()]);
    let mut client = IpcClient::new(conn);
    client.connect("123456789012345678").unwrap();
    assert!(client.is_connected());
    assert_eq!(
        client.connected_application_id(),
        Some("123456789012345678")
    );
    let frames = decode_all(&written.lock().unwrap());
    assert_eq!(
        frames[0],
        (
            OP_HANDSHAKE,
            json!({ "v": 1, "client_id": "123456789012345678" })
        )
    );
}

#[test]
fn discord_not_running() {
    let mut client = IpcClient::new(Unavailable);
    assert_eq!(
        client.connect("123456789012345678"),
        Err(IpcError::DiscordNotRunning)
    );
    assert!(!client.is_connected());
    let a = build_activity(&Profile::new("P"), 0);
    assert_eq!(client.set_activity(Some(&a)), Err(IpcError::NotConnected));
}

#[test]
fn invalid_client_id_is_reported() {
    let (conn, _) = ScriptedConnector::new(&[(
        OP_CLOSE,
        json!({ "code": 4000, "message": "Invalid Client ID" }),
    )]);
    let mut client = IpcClient::new(conn);
    let err = client.connect("123456789012345678").unwrap_err();
    assert_eq!(
        err,
        IpcError::Closed {
            code: 4000,
            message: "Invalid Client ID".into()
        }
    );
    assert!(!client.is_connected());
}

#[test]
fn set_and_clear_activity_with_nonce_and_ping() {
    let (conn, written) = ScriptedConnector::new(&[
        ready(),
        (OP_PING, json!({ "p": 1 })),
        (
            OP_FRAME,
            json!({ "cmd": "SET_ACTIVITY", "evt": null, "nonce": "someone-else" }),
        ),
        (
            OP_FRAME,
            json!({ "cmd": "SET_ACTIVITY", "evt": null, "nonce": nonce(1), "data": {} }),
        ),
        (
            OP_FRAME,
            json!({ "cmd": "SET_ACTIVITY", "evt": null, "nonce": nonce(2), "data": null }),
        ),
    ]);
    let mut client = IpcClient::new(conn);
    client.connect("123456789012345678").unwrap();
    let mut p = Profile::new("P");
    p.details = "Coding".into();
    let activity = build_activity(&p, 42);
    client.set_activity(Some(&activity)).unwrap();
    client.set_activity(None).unwrap();

    let frames = decode_all(&written.lock().unwrap());
    // handshake, SET (with activity), PONG, SET (clear)
    assert_eq!(frames[1].0, OP_FRAME);
    assert_eq!(frames[1].1["cmd"], json!("SET_ACTIVITY"));
    assert_eq!(frames[1].1["nonce"], json!(nonce(1)));
    assert_eq!(frames[1].1["args"]["pid"], json!(std::process::id()));
    assert_eq!(frames[1].1["args"]["activity"]["details"], json!("Coding"));
    assert_eq!(frames[2], (OP_PONG, json!({ "p": 1 })));
    assert!(
        frames[3].1["args"].get("activity").is_none(),
        "clear sends no activity"
    );
    // No token-like data anywhere in what we sent.
    let all = String::from_utf8_lossy(&written.lock().unwrap()).to_lowercase();
    assert!(!all.contains("token") && !all.contains("authorization"));
}

#[test]
fn rejected_activity_keeps_connection() {
    let (conn, _) = ScriptedConnector::new(&[
        ready(),
        (
            OP_FRAME,
            json!({ "cmd": "SET_ACTIVITY", "evt": "ERROR", "nonce": nonce(1),
                           "data": { "code": 4000, "message": "child \"activity\" fails" } }),
        ),
    ]);
    let mut client = IpcClient::new(conn);
    client.connect("123456789012345678").unwrap();
    let err = client
        .set_activity(Some(&build_activity(&Profile::new("P"), 0)))
        .unwrap_err();
    assert!(matches!(err, IpcError::Rejected { code: 4000, .. }));
    assert!(client.is_connected());
}

#[test]
fn lost_connection_disconnects() {
    // READY, then the stream ends (Discord quit).
    let (conn, _) = ScriptedConnector::new(&[ready()]);
    let mut client = IpcClient::new(conn);
    client.connect("123456789012345678").unwrap();
    let err = client.set_activity(None).unwrap_err();
    assert!(matches!(err, IpcError::Io(_)), "{err:?}");
    assert!(!client.is_connected());
}

#[test]
fn disconnect_sends_close_frame() {
    let (conn, written) = ScriptedConnector::new(&[ready()]);
    let mut client = IpcClient::new(conn);
    client.connect("123456789012345678").unwrap();
    client.disconnect();
    assert!(!client.is_connected());
    let frames = decode_all(&written.lock().unwrap());
    assert_eq!(frames.last().unwrap().0, OP_CLOSE);
}

#[test]
fn system_connector_reports_unavailable_without_discord() {
    // In CI/containers there is no Discord. If one is running, the result is Ok,
    // which is also fine: the point is that it never panics or hangs.
    match SystemConnector.connect() {
        Ok(_) | Err(IpcError::DiscordNotRunning) => {}
        Err(e) => panic!("unexpected {e:?}"),
    }
}

/// Real socket end-to-end: a fake Discord on the other end of a Unix socket pair.
#[cfg(unix)]
#[test]
fn end_to_end_over_unix_socket() {
    use std::os::unix::net::UnixStream;

    let (client_end, mut server) = UnixStream::pair().unwrap();
    let server = std::thread::spawn(move || {
        let (op, hello) = read_frame(&mut server).unwrap();
        assert_eq!(op, OP_HANDSHAKE);
        assert_eq!(hello["client_id"], json!("123456789012345678"));
        server
            .write_all(&encode_frame(OP_FRAME, &ready().1))
            .unwrap();
        let (_, set) = read_frame(&mut server).unwrap();
        let reply = json!({ "cmd": "SET_ACTIVITY", "evt": null, "nonce": set["nonce"] });
        server.write_all(&encode_frame(OP_FRAME, &reply)).unwrap();
        set["args"]["activity"].clone()
    });

    struct Pair(Option<UnixStream>);
    impl Connector for Pair {
        fn connect(&mut self) -> Result<Box<dyn IpcStream>, IpcError> {
            Ok(Box::new(self.0.take().ok_or(IpcError::DiscordNotRunning)?))
        }
    }
    let mut client = IpcClient::new(Pair(Some(client_end)));
    client.connect("123456789012345678").unwrap();
    let mut p = Profile::new("P");
    p.state = "สถานะ".into();
    client.set_activity(Some(&build_activity(&p, 7))).unwrap();
    let sent = server.join().unwrap();
    assert_eq!(sent["state"], json!("สถานะ"));
    assert_eq!(sent["timestamps"]["start"], json!(7));
}
