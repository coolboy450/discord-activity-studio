//! Discord Rich Presence over the documented local IPC protocol.

pub mod ipc;
pub mod payload;
pub mod worker;

pub use ipc::{Connector, IpcClient, IpcError, PresenceClient, SystemConnector};
pub use payload::{Activity, build_activity};
pub use worker::{IpcCommand, IpcEvent, IpcEventKind, IpcOp, IpcWorker, PresenceSink};
