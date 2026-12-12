//! Background thread that owns the Discord connection so a slow or missing
//! Discord never blocks the UI thread.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::SystemTime;

use super::ipc::{AccountOverride, ClientInfo, IpcError, PresenceClient};
use super::payload::Activity;

#[derive(Debug, Clone, PartialEq)]
pub enum IpcCommand {
    /// Connect (if needed) and show `activity`.
    Apply {
        application_id: String,
        profile_id: String,
        activity: Box<Activity>,
        /// Different activities for particular Discord accounts.
        overrides: Vec<AccountOverride>,
    },
    /// Remove the activity. A no-op when not connected (Discord already shows nothing).
    Clear,
    /// Connect without changing the activity (used by the "Connect" button).
    Connect {
        application_id: String,
    },
    Disconnect,
    Shutdown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IpcOp {
    Connect,
    Apply,
    Clear,
}

#[derive(Debug, Clone, PartialEq)]
pub enum IpcEventKind {
    Connected,
    Applied { profile_id: String },
    Cleared,
    Disconnected,
    Failed { op: IpcOp, error: IpcError },
    ShutdownComplete,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IpcEvent {
    pub kind: IpcEventKind,
    /// Connection state after this event.
    pub connected: bool,
    /// Discord clients connected after this event.
    pub clients: Vec<ClientInfo>,
    pub at: SystemTime,
}

/// Where the app sends commands. Implemented by [`IpcWorker`] and by test fakes.
pub trait PresenceSink {
    fn send(&self, command: IpcCommand);
}

pub struct IpcWorker {
    tx: Sender<IpcCommand>,
    handle: Option<JoinHandle<()>>,
}

impl PresenceSink for IpcWorker {
    fn send(&self, command: IpcCommand) {
        if self.tx.send(command).is_err() {
            log::error!("IPC worker is not running");
        }
    }
}

impl IpcWorker {
    /// Start the worker. `notify` is called after every event (e.g. to request a UI repaint).
    pub fn spawn<P>(client: P, notify: Box<dyn Fn() + Send>) -> (Self, Receiver<IpcEvent>)
    where
        P: PresenceClient + 'static,
    {
        let (tx, rx) = mpsc::channel::<IpcCommand>();
        let (ev_tx, ev_rx) = mpsc::channel::<IpcEvent>();
        let handle = thread::Builder::new()
            .name("discord-ipc".into())
            .spawn(move || run(client, rx, ev_tx, notify))
            .expect("spawn IPC thread");
        (
            Self {
                tx,
                handle: Some(handle),
            },
            ev_rx,
        )
    }

    /// Ask the worker to clear the activity and stop. Does not wait.
    pub fn shutdown(&mut self) {
        let _ = self.tx.send(IpcCommand::Clear);
        let _ = self.tx.send(IpcCommand::Shutdown);
    }

    pub fn join(&mut self) {
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn run<P: PresenceClient>(
    mut client: P,
    rx: Receiver<IpcCommand>,
    events: Sender<IpcEvent>,
    notify: Box<dyn Fn() + Send>,
) {
    let emit = |client: &P, kind: IpcEventKind| {
        let _ = events.send(IpcEvent {
            kind,
            connected: client.is_connected(),
            clients: client.clients(),
            at: SystemTime::now(),
        });
        notify();
    };

    while let Ok(cmd) = rx.recv() {
        match cmd {
            IpcCommand::Apply {
                application_id,
                profile_id,
                activity,
                overrides,
            } => match apply(&mut client, &application_id, &activity, overrides) {
                Ok(()) => emit(&client, IpcEventKind::Applied { profile_id }),
                Err(error) => emit(
                    &client,
                    IpcEventKind::Failed {
                        op: IpcOp::Apply,
                        error,
                    },
                ),
            },
            IpcCommand::Clear => {
                if !client.is_connected() {
                    emit(&client, IpcEventKind::Cleared);
                    continue;
                }
                match client.set_activity(None) {
                    Ok(()) => emit(&client, IpcEventKind::Cleared),
                    // Losing the connection also removes the activity.
                    Err(IpcError::Io(_) | IpcError::Closed { .. } | IpcError::NotConnected) => {
                        client.disconnect();
                        emit(&client, IpcEventKind::Cleared);
                    }
                    Err(error) => emit(
                        &client,
                        IpcEventKind::Failed {
                            op: IpcOp::Clear,
                            error,
                        },
                    ),
                }
            }
            IpcCommand::Connect { application_id } => match client.connect(&application_id) {
                Ok(()) => emit(&client, IpcEventKind::Connected),
                Err(error) => emit(
                    &client,
                    IpcEventKind::Failed {
                        op: IpcOp::Connect,
                        error,
                    },
                ),
            },
            IpcCommand::Disconnect => {
                client.disconnect();
                emit(&client, IpcEventKind::Disconnected);
            }
            IpcCommand::Shutdown => {
                client.disconnect();
                emit(&client, IpcEventKind::ShutdownComplete);
                break;
            }
        }
    }
}

/// Connect when needed, then set the activity. A stale connection (Discord
/// restarted) is detected by the failed write and retried once on a fresh one.
fn apply<P: PresenceClient>(
    client: &mut P,
    application_id: &str,
    activity: &Activity,
    overrides: Vec<AccountOverride>,
) -> Result<(), IpcError> {
    client.set_overrides(overrides);
    let reuse = client.is_connected() && client.connected_application_id() == Some(application_id);
    if !reuse {
        client.connect(application_id)?;
        return client.set_activity(Some(activity));
    }
    match client.set_activity(Some(activity)) {
        Err(IpcError::Io(_) | IpcError::Closed { .. } | IpcError::NotConnected) => {
            client.connect(application_id)?;
            client.set_activity(Some(activity))
        }
        other => other,
    }
}
