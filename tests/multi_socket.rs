//! End-to-end over real Unix sockets: two fake Discord clients, one MultiClient.
#![cfg(unix)]

use std::io::Write;
use std::os::unix::net::UnixListener;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::thread;

use discord_activity_studio::discord::ipc::{OP_FRAME, encode_frame, read_frame};
use discord_activity_studio::discord::{MultiClient, PresenceClient, build_activity};
use discord_activity_studio::model::Profile;
use serde_json::json;

fn fake_discord(listener: UnixListener) -> thread::JoinHandle<serde_json::Value> {
    thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        read_frame(&mut s).unwrap(); // handshake
        let ready = json!({ "cmd": "DISPATCH", "evt": "READY", "data": {} });
        s.write_all(&encode_frame(OP_FRAME, &ready)).unwrap();
        let (_, set) = read_frame(&mut s).unwrap();
        let reply = json!({ "cmd": "SET_ACTIVITY", "evt": null, "nonce": set["nonce"] });
        s.write_all(&encode_frame(OP_FRAME, &reply)).unwrap();
        set["args"]["activity"].clone()
    })
}

#[test]
fn real_sockets_two_discords() {
    let dir = tempfile::tempdir().unwrap();
    // Only this test in this binary: safe to point the lookup at our temp dir.
    unsafe { std::env::set_var("XDG_RUNTIME_DIR", dir.path()) };
    let a = fake_discord(UnixListener::bind(dir.path().join("discord-ipc-0")).unwrap());
    let b = fake_discord(UnixListener::bind(dir.path().join("discord-ipc-1")).unwrap());

    let mut client = MultiClient::system(Arc::new(AtomicBool::new(true)));
    client.connect("123456789012345678").unwrap();
    assert_eq!(client.connected_pipes(), vec![0, 1]);
    let mut p = Profile::new("P");
    p.details = "Coding".into();
    client.set_activity(Some(&build_activity(&p, 5))).unwrap();

    for handle in [a, b] {
        let got = handle.join().unwrap();
        assert_eq!(got["details"], json!("Coding"));
        assert_eq!(got["timestamps"]["start"], json!(5));
    }
}
