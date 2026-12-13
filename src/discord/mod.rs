//! Discord Rich Presence over the documented local IPC protocol.

pub mod ipc;
pub mod multi;
pub mod payload;
pub mod worker;

pub use ipc::{
    AccountInfo, AccountOverride, ClientInfo, Connector, IpcClient, IpcError, PipeConnector,
    PresenceClient, SystemConnector,
};
pub use multi::{ConnectorFactory, MultiClient};
pub use payload::{Activity, build_activity, build_activity_media};
pub use worker::{IpcCommand, IpcEvent, IpcEventKind, IpcOp, IpcWorker, PresenceSink};
