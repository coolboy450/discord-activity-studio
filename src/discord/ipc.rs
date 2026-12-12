//! Discord local RPC over IPC (named pipe on Windows, Unix socket elsewhere).
//!
//! Wire format: every frame is `opcode: u32 LE`, `length: u32 LE`, then `length`
//! bytes of UTF-8 JSON. The client sends a HANDSHAKE (`{"v":1,"client_id":…}`),
//! waits for the `READY` dispatch, then sends `SET_ACTIVITY` commands and waits
//! for the reply carrying the same nonce.
//!
//! Only the Application ID is ever sent. No user token is requested, read or stored.

use std::fmt;
use std::io::{self, Read, Write};

use serde_json::{Value, json};

use super::payload::Activity;

pub const OP_HANDSHAKE: u32 = 0;
pub const OP_FRAME: u32 = 1;
pub const OP_CLOSE: u32 = 2;
pub const OP_PING: u32 = 3;
pub const OP_PONG: u32 = 4;

/// Frames larger than this are treated as a protocol error.
pub const MAX_FRAME_LEN: u32 = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IpcError {
    /// No Discord IPC endpoint was found: Discord Desktop is not running
    /// (or runs sandboxed where this app cannot reach it).
    DiscordNotRunning,
    /// Discord closed the connection, e.g. code 4000 "Invalid Client ID".
    Closed {
        code: i64,
        message: String,
    },
    /// Discord answered a command with an ERROR event.
    Rejected {
        code: i64,
        message: String,
    },
    /// Reading or writing the pipe failed (Discord quit, pipe broken…).
    Io(String),
    /// Discord sent something we did not expect.
    Protocol(String),
    NotConnected,
}

impl fmt::Display for IpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IpcError::DiscordNotRunning => write!(f, "Discord Desktop is not running"),
            IpcError::Closed { code, message } => {
                write!(f, "Discord closed the connection ({code}: {message})")
            }
            IpcError::Rejected { code, message } => {
                write!(f, "Discord rejected the request ({code}: {message})")
            }
            IpcError::Io(e) => write!(f, "IPC I/O error: {e}"),
            IpcError::Protocol(e) => write!(f, "IPC protocol error: {e}"),
            IpcError::NotConnected => write!(f, "not connected to Discord"),
        }
    }
}

impl std::error::Error for IpcError {}

impl From<io::Error> for IpcError {
    fn from(e: io::Error) -> Self {
        IpcError::Io(e.to_string())
    }
}

/// A bidirectional byte stream to Discord.
pub trait IpcStream: Read + Write + Send {}
impl<T: Read + Write + Send> IpcStream for T {}

/// Opens a stream to Discord. Abstracted so tests can use an in-memory fake.
pub trait Connector: Send {
    fn connect(&mut self) -> Result<Box<dyn IpcStream>, IpcError>;
}

/// The Discord account behind one running Discord client, as reported in the
/// `READY` dispatch. Only used locally to let the user choose per-account activities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountInfo {
    pub id: String,
    pub username: String,
    pub global_name: Option<String>,
}

impl AccountInfo {
    /// Name to show in the UI.
    pub fn display_name(&self) -> &str {
        match self.global_name.as_deref() {
            Some(n) if !n.trim().is_empty() => n,
            _ => &self.username,
        }
    }

    fn from_ready(ready: &Value) -> Option<Self> {
        let user = ready.pointer("/data/user")?;
        let id = user.get("id").and_then(Value::as_str)?.to_string();
        Some(Self {
            id,
            username: user
                .get("username")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            global_name: user
                .get("global_name")
                .and_then(Value::as_str)
                .map(str::to_string),
        })
    }
}

/// One connected Discord client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientInfo {
    /// Endpoint number (`discord-ipc-N`).
    pub pipe: usize,
    pub account: Option<AccountInfo>,
}

impl ClientInfo {
    /// Stable key for per-account settings: Discord's user id, or `pipe-N` when unknown.
    pub fn account_key(&self) -> String {
        match &self.account {
            Some(a) => a.id.clone(),
            None => format!("pipe-{}", self.pipe),
        }
    }

    pub fn label(&self) -> String {
        match &self.account {
            // Two accounts can share a display name, so add the unique @username.
            Some(a) => match a.global_name.as_deref() {
                Some(g) if !g.trim().is_empty() && g != a.username && !a.username.is_empty() => {
                    format!("{g} (@{})", a.username)
                }
                _ => a.display_name().to_string(),
            },
            None => format!("Discord #{}", self.pipe),
        }
    }
}

/// Activity override for one account: `Some` = show this instead of the default,
/// `None` = show nothing on that account.
#[derive(Debug, Clone, PartialEq)]
pub struct AccountOverride {
    pub account_key: String,
    pub activity: Option<Box<Activity>>,
}

/// Typed interface the rest of the app uses to talk to Discord.
pub trait PresenceClient: Send {
    /// Connected Discord clients (empty for single-client implementations that don't know).
    fn clients(&self) -> Vec<ClientInfo> {
        Vec::new()
    }
    /// Per-account overrides used by later [`set_activity`](Self::set_activity) calls.
    fn set_overrides(&mut self, _overrides: Vec<AccountOverride>) {}
    fn connect(&mut self, application_id: &str) -> Result<(), IpcError>;
    fn set_activity(&mut self, activity: Option<&Activity>) -> Result<(), IpcError>;
    fn disconnect(&mut self);
    fn is_connected(&self) -> bool;
    fn connected_application_id(&self) -> Option<&str>;
}

pub fn encode_frame(op: u32, payload: &Value) -> Vec<u8> {
    let body = payload.to_string().into_bytes();
    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(&op.to_le_bytes());
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

pub fn read_frame(r: &mut dyn Read) -> Result<(u32, Value), IpcError> {
    let mut header = [0u8; 8];
    r.read_exact(&mut header)?;
    let op = u32::from_le_bytes(header[0..4].try_into().expect("4 bytes"));
    let len = u32::from_le_bytes(header[4..8].try_into().expect("4 bytes"));
    if len > MAX_FRAME_LEN {
        return Err(IpcError::Protocol(format!("frame too large ({len} bytes)")));
    }
    let mut body = vec![0u8; len as usize];
    r.read_exact(&mut body)?;
    let value = if body.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&body).map_err(|e| IpcError::Protocol(e.to_string()))?
    };
    Ok((op, value))
}

fn close_error(v: &Value) -> IpcError {
    IpcError::Closed {
        code: v.get("code").and_then(Value::as_i64).unwrap_or(0),
        message: v
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("connection closed")
            .to_string(),
    }
}

pub struct IpcClient<C: Connector> {
    connector: C,
    stream: Option<Box<dyn IpcStream>>,
    application_id: Option<String>,
    nonce: u64,
    pid: u32,
    account: Option<AccountInfo>,
}

impl<C: Connector> IpcClient<C> {
    pub fn new(connector: C) -> Self {
        Self {
            connector,
            stream: None,
            application_id: None,
            nonce: 0,
            pid: std::process::id(),
            account: None,
        }
    }

    fn next_nonce(&mut self) -> String {
        self.nonce += 1;
        format!("das-{}-{}", self.pid, self.nonce)
    }

    /// Read frames until `done` returns `Some`, answering pings on the way.
    fn read_until<T>(
        &mut self,
        mut done: impl FnMut(&Value) -> Option<Result<T, IpcError>>,
    ) -> Result<T, IpcError> {
        // Guard against a peer that never sends the expected reply.
        for _ in 0..64 {
            let stream = self.stream.as_mut().ok_or(IpcError::NotConnected)?;
            let (op, value) = read_frame(stream)?;
            match op {
                OP_FRAME => {
                    if let Some(result) = done(&value) {
                        return result;
                    }
                }
                OP_PING => stream.write_all(&encode_frame(OP_PONG, &value))?,
                OP_PONG => {}
                OP_CLOSE => return Err(close_error(&value)),
                other => return Err(IpcError::Protocol(format!("unexpected opcode {other}"))),
            }
        }
        Err(IpcError::Protocol("no reply from Discord".into()))
    }

    fn fail<T>(&mut self, err: IpcError) -> Result<T, IpcError> {
        self.disconnect();
        Err(err)
    }
}

impl<C: Connector> PresenceClient for IpcClient<C> {
    fn connect(&mut self, application_id: &str) -> Result<(), IpcError> {
        self.disconnect();
        let mut stream = self.connector.connect()?;
        let hello = json!({ "v": 1, "client_id": application_id });
        stream.write_all(&encode_frame(OP_HANDSHAKE, &hello))?;
        stream.flush()?;
        self.stream = Some(stream);

        let mut account = None;
        let ready = self.read_until(|v| match v.get("evt").and_then(Value::as_str) {
            Some("READY") => {
                account = AccountInfo::from_ready(v);
                Some(Ok(()))
            }
            Some("ERROR") => Some(Err(IpcError::Rejected {
                code: v.pointer("/data/code").and_then(Value::as_i64).unwrap_or(0),
                message: v
                    .pointer("/data/message")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
            })),
            _ => None,
        });
        match ready {
            Ok(()) => {
                self.application_id = Some(application_id.to_string());
                self.account = account;
                Ok(())
            }
            Err(e) => self.fail(e),
        }
    }

    fn set_activity(&mut self, activity: Option<&Activity>) -> Result<(), IpcError> {
        if self.stream.is_none() {
            return Err(IpcError::NotConnected);
        }
        let nonce = self.next_nonce();
        let mut args = json!({ "pid": self.pid });
        if let Some(a) = activity {
            args["activity"] =
                serde_json::to_value(a).map_err(|e| IpcError::Protocol(e.to_string()))?;
        }
        let frame = json!({ "cmd": "SET_ACTIVITY", "args": args, "nonce": nonce });
        let write = self
            .stream
            .as_mut()
            .ok_or(IpcError::NotConnected)
            .and_then(|s| {
                s.write_all(&encode_frame(OP_FRAME, &frame))?;
                s.flush().map_err(IpcError::from)
            });
        if let Err(e) = write {
            return self.fail(e);
        }

        let reply = self.read_until(|v| {
            if v.get("nonce").and_then(Value::as_str) != Some(nonce.as_str()) {
                return None;
            }
            if v.get("evt").and_then(Value::as_str) == Some("ERROR") {
                return Some(Err(IpcError::Rejected {
                    code: v.pointer("/data/code").and_then(Value::as_i64).unwrap_or(0),
                    message: v
                        .pointer("/data/message")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                }));
            }
            Some(Ok(()))
        });
        match reply {
            Ok(()) => Ok(()),
            // A rejected payload leaves the connection usable.
            Err(e @ IpcError::Rejected { .. }) => Err(e),
            Err(e) => self.fail(e),
        }
    }

    fn disconnect(&mut self) {
        if let Some(mut s) = self.stream.take() {
            let _ = s.write_all(&encode_frame(OP_CLOSE, &json!({})));
            let _ = s.flush();
        }
        self.application_id = None;
        self.account = None;
    }

    fn is_connected(&self) -> bool {
        self.stream.is_some()
    }

    fn clients(&self) -> Vec<ClientInfo> {
        if self.stream.is_some() {
            vec![ClientInfo {
                pipe: 0,
                account: self.account.clone(),
            }]
        } else {
            Vec::new()
        }
    }

    fn connected_application_id(&self) -> Option<&str> {
        self.application_id.as_deref()
    }
}

impl<C: Connector> Drop for IpcClient<C> {
    fn drop(&mut self) {
        self.disconnect();
    }
}

/// Number of IPC endpoints Discord may expose (`discord-ipc-0` … `discord-ipc-9`).
/// Every running Discord client (Stable, PTB, Canary, a second instance…) owns one.
pub const MAX_PIPES: usize = 10;

impl Connector for Box<dyn Connector> {
    fn connect(&mut self) -> Result<Box<dyn IpcStream>, IpcError> {
        (**self).connect()
    }
}

/// Connects to exactly one endpoint, `discord-ipc-{index}`.
#[derive(Debug, Clone, Copy)]
pub struct PipeConnector {
    pub index: usize,
}

impl PipeConnector {
    pub fn new(index: usize) -> Self {
        Self { index }
    }
}

#[cfg(windows)]
impl Connector for PipeConnector {
    fn connect(&mut self) -> Result<Box<dyn IpcStream>, IpcError> {
        let path = format!(r"\\?\pipe\discord-ipc-{}", self.index);
        match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
        {
            Ok(f) => Ok(Box::new(f)),
            Err(e) => {
                log::debug!("{path}: {e}");
                Err(IpcError::DiscordNotRunning)
            }
        }
    }
}

#[cfg(unix)]
impl Connector for PipeConnector {
    fn connect(&mut self) -> Result<Box<dyn IpcStream>, IpcError> {
        use std::os::unix::net::UnixStream;
        let mut bases: Vec<std::path::PathBuf> = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
            .iter()
            .filter_map(|k| std::env::var_os(k).map(Into::into))
            .collect();
        bases.push("/tmp".into());
        let subdirs = [
            "",
            "app/com.discordapp.Discord",
            "snap.discord",
            ".flatpak/dev.vencord.Vesktop/xdg-run",
        ];
        for base in &bases {
            for sub in subdirs {
                let path = base.join(sub).join(format!("discord-ipc-{}", self.index));
                if let Ok(s) = UnixStream::connect(&path) {
                    return Ok(Box::new(s));
                }
            }
        }
        Err(IpcError::DiscordNotRunning)
    }
}

#[cfg(not(any(windows, unix)))]
impl Connector for PipeConnector {
    fn connect(&mut self) -> Result<Box<dyn IpcStream>, IpcError> {
        Err(IpcError::DiscordNotRunning)
    }
}

/// Connects to the first endpoint that answers (`discord-ipc-0` … `-9`).
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemConnector;

impl Connector for SystemConnector {
    fn connect(&mut self) -> Result<Box<dyn IpcStream>, IpcError> {
        for i in 0..MAX_PIPES {
            if let Ok(s) = PipeConnector::new(i).connect() {
                return Ok(s);
            }
        }
        Err(IpcError::DiscordNotRunning)
    }
}
