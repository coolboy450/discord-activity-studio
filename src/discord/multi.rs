//! Talks to every running Discord client at once.
//!
//! Each Discord client (Stable, PTB, Canary, a second instance…) owns its own endpoint
//! `discord-ipc-N`. Rich Presence set through one client is only shown by that client,
//! so this wrapper keeps one [`IpcClient`] per endpoint and sends the same activity to
//! all of them. In "first only" mode it stops at the first endpoint that answers.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::ipc::{
    AccountOverride, ClientInfo, Connector, IpcClient, IpcError, MAX_PIPES, PipeConnector,
    PresenceClient,
};
use super::payload::Activity;

/// Creates a connector for `discord-ipc-{index}`. Replaced by fakes in tests.
pub type ConnectorFactory = Box<dyn FnMut(usize) -> Box<dyn Connector> + Send>;

pub struct MultiClient {
    factory: ConnectorFactory,
    /// `true` = every Discord found, `false` = only the first one. Shared with the UI.
    send_to_all: Arc<AtomicBool>,
    clients: Vec<(usize, IpcClient<Box<dyn Connector>>)>,
    application_id: Option<String>,
    overrides: Vec<AccountOverride>,
}

impl MultiClient {
    pub fn new(factory: ConnectorFactory, send_to_all: Arc<AtomicBool>) -> Self {
        Self {
            factory,
            send_to_all,
            clients: Vec::new(),
            application_id: None,
            overrides: Vec::new(),
        }
    }

    /// Uses the real Discord endpoints of this machine.
    pub fn system(send_to_all: Arc<AtomicBool>) -> Self {
        Self::new(
            Box::new(|i| Box::new(PipeConnector::new(i)) as Box<dyn Connector>),
            send_to_all,
        )
    }

    /// Endpoint numbers currently connected, ascending.
    pub fn connected_pipes(&self) -> Vec<usize> {
        self.clients.iter().map(|(i, _)| *i).collect()
    }

    fn all(&self) -> bool {
        self.send_to_all.load(Ordering::Relaxed)
    }

    /// Connect to endpoints that are not connected yet. Returns the first error that was
    /// not simply "nothing listening there" (for example Discord refusing the Application ID).
    fn discover(&mut self, application_id: &str) -> Option<IpcError> {
        let mut first_error = None;
        for index in 0..MAX_PIPES {
            if self.clients.iter().any(|(i, _)| *i == index) {
                continue;
            }
            if !self.all() && !self.clients.is_empty() {
                break;
            }
            let mut client = IpcClient::new((self.factory)(index));
            match client.connect(application_id) {
                Ok(()) => {
                    log::info!("connected to Discord on discord-ipc-{index}");
                    self.clients.push((index, client));
                }
                Err(IpcError::DiscordNotRunning) => {}
                Err(e) => {
                    log::warn!("discord-ipc-{index}: {e}");
                    first_error.get_or_insert(e);
                }
            }
        }
        self.clients.sort_by_key(|(i, _)| *i);
        first_error
    }
}

impl PresenceClient for MultiClient {
    fn clients(&self) -> Vec<ClientInfo> {
        self.clients
            .iter()
            .map(|(pipe, c)| ClientInfo {
                pipe: *pipe,
                account: c.clients().into_iter().next().and_then(|i| i.account),
            })
            .collect()
    }

    fn set_overrides(&mut self, overrides: Vec<AccountOverride>) {
        self.overrides = overrides;
    }

    fn connect(&mut self, application_id: &str) -> Result<(), IpcError> {
        self.disconnect();
        self.application_id = Some(application_id.to_string());
        let error = self.discover(application_id);
        if self.clients.is_empty() {
            self.application_id = None;
            return Err(error.unwrap_or(IpcError::DiscordNotRunning));
        }
        log::info!("Discord clients connected: {:?}", self.connected_pipes());
        Ok(())
    }

    fn set_activity(&mut self, activity: Option<&Activity>) -> Result<(), IpcError> {
        if self.clients.is_empty() {
            return Err(IpcError::NotConnected);
        }
        if !self.all() {
            // Dropping a client closes its connection, which removes the activity there.
            self.clients.truncate(1);
        } else if activity.is_some()
            && let Some(app) = self.application_id.clone()
        {
            // Pick up a Discord that was started after the first Apply.
            self.discover(&app);
        }

        let mut succeeded = 0;
        let mut rejected = None;
        let mut last_error = None;
        let mut dead = Vec::new();
        let overrides = &self.overrides;
        for (index, client) in &mut self.clients {
            // Clearing always clears everything; otherwise a per-account override wins.
            let target: Option<&Activity> = match activity {
                None => None,
                Some(default) => {
                    let key = ClientInfo {
                        pipe: *index,
                        account: client.clients().into_iter().next().and_then(|i| i.account),
                    }
                    .account_key();
                    match overrides.iter().find(|o| o.account_key == key) {
                        Some(o) => o.activity.as_deref(),
                        None => Some(default),
                    }
                }
            };
            match client.set_activity(target) {
                Ok(()) => succeeded += 1,
                Err(e @ IpcError::Rejected { .. }) => rejected = Some(e),
                Err(e) => {
                    log::warn!("discord-ipc-{index} lost: {e}");
                    dead.push(*index);
                    last_error = Some(e);
                }
            }
        }
        self.clients.retain(|(i, _)| !dead.contains(i));
        if succeeded > 0 {
            Ok(())
        } else {
            Err(rejected.or(last_error).unwrap_or(IpcError::NotConnected))
        }
    }

    fn disconnect(&mut self) {
        self.clients.clear();
        self.application_id = None;
    }

    fn is_connected(&self) -> bool {
        !self.clients.is_empty()
    }

    fn connected_application_id(&self) -> Option<&str> {
        if self.clients.is_empty() {
            None
        } else {
            self.application_id.as_deref()
        }
    }
}
