//! UI-independent application state: configuration, autosave, and the
//! Apply/Clear state machine on top of a [`PresenceSink`].

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::autorules::{AutoAction, AutoState};
use crate::config_store::{ConfigStore, LoadNotice};
use crate::discord::{
    AccountOverride, ClientInfo, IpcCommand, IpcError, IpcEvent, IpcEventKind, IpcOp, PresenceSink,
    build_activity_media,
};
use crate::lookup::{LookupRequest, LookupResult};
use crate::media::{LyricLine, MediaView, NowPlaying, current_line, now_unix_ms};
use crate::model::{AccountMode, AccountRule, Config, Profile};
use crate::validation::{self, FieldIssue, Issue};

/// Changes are written this long after the last edit.
pub const SAVE_DEBOUNCE: Duration = Duration::from_millis(600);

#[derive(Debug, Clone, PartialEq)]
pub enum SaveState {
    Saved(SystemTime),
    Unsaved,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Connection {
    /// No attempt made yet.
    Idle,
    /// A command is in flight.
    Busy(IpcOp),
    Connected,
    Disconnected(Option<IpcError>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ApplyBlocked {
    NoProfileSelected,
    ProfileDisabled,
    ApplicationId(Issue),
    InvalidProfile(Vec<FieldIssue>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum AppError {
    Ipc { op: IpcOp, error: IpcError },
    Save(String),
    Blocked(ApplyBlocked),
    Autostart(String),
}

/// The activity Discord currently shows (as far as we know).
#[derive(Debug, Clone, PartialEq)]
pub struct LiveActivity {
    pub profile_id: String,
    pub started_at_ms: i64,
    /// Profile as it was when applied; used to detect later edits.
    pub snapshot: Profile,
}

#[derive(Debug, Clone, PartialEq)]
enum Pending {
    Apply(Box<LiveActivity>),
    Clear,
    Connect,
}

pub struct AppCore {
    pub config: Config,
    store: ConfigStore,
    sink: Box<dyn PresenceSink>,
    pub connection: Connection,
    pub live: Option<LiveActivity>,
    pending: Option<Pending>,
    pub save_state: SaveState,
    dirty_since: Option<Instant>,
    pub last_error: Option<AppError>,
    pub last_update: Option<SystemTime>,
    pub load_notices: Vec<LoadNotice>,
    /// Auto-switch bookkeeping (see [`crate::autorules`]).
    pub auto: AutoState,
    /// Profile the user applied by hand; restored when no auto rule matches.
    pub manual_profile: Option<String>,
    /// Process names from the latest scan. Kept in memory only.
    pub running: Vec<String>,
    /// Discord clients currently connected (from the latest IPC event).
    pub clients: Vec<ClientInfo>,
    /// Song playing now and its optional online extras (see [`crate::media`]).
    pub media: MediaState,
    /// Focused editor window (VS Code) as last read.
    pub editor: Option<crate::editor::EditorInfo>,
}

/// Now-playing state kept by the core.
#[derive(Debug, Default)]
pub struct MediaState {
    pub now: Option<NowPlaying>,
    /// Track key the extras below belong to.
    pub extras_key: Option<String>,
    pub cover_url: Option<String>,
    pub lyrics: Vec<LyricLine>,
    pub lyrics_plain_only: bool,
    /// Lookups requested for the current track and still pending.
    pub lookup_pending: bool,
    /// Index of the lyric line last sent to Discord.
    last_sent_line: Option<usize>,
    last_sent_at: Option<Instant>,
    /// A song change is waiting for the update gap / a free connection.
    dirty: bool,
    /// Lookup requests waiting for the app to pass them to the lookup thread.
    pub outbox: Vec<LookupRequest>,
}

/// Minimum time between presence updates caused by the song (Discord limits updates).
pub const MEDIA_UPDATE_GAP: Duration = Duration::from_secs(6);

pub fn unix_ms(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

impl AppCore {
    /// Load configuration from `store` and set up the core.
    pub fn load(store: ConfigStore, sink: Box<dyn PresenceSink>) -> Self {
        let outcome = store.load();
        for n in &outcome.notices {
            log::info!("config: {n:?}");
        }
        let needs_save = !outcome.notices.is_empty();
        let mut core = Self::with_config(outcome.config, store, sink);
        core.load_notices = outcome.notices;
        if needs_save {
            // Persist presets / migrated / repaired configuration right away.
            core.save_now();
        }
        core
    }

    pub fn with_config(config: Config, store: ConfigStore, sink: Box<dyn PresenceSink>) -> Self {
        Self {
            config,
            store,
            sink,
            connection: Connection::Idle,
            live: None,
            pending: None,
            save_state: SaveState::Saved(SystemTime::now()),
            dirty_since: None,
            last_error: None,
            last_update: None,
            load_notices: Vec::new(),
            auto: AutoState::default(),
            manual_profile: None,
            running: Vec::new(),
            clients: Vec::new(),
            media: MediaState::default(),
            editor: None,
        }
    }

    pub fn store(&self) -> &ConfigStore {
        &self.store
    }

    /// Record that `config` changed; it is saved after [`SAVE_DEBOUNCE`].
    pub fn mark_changed(&mut self) {
        self.dirty_since = Some(Instant::now());
        self.save_state = SaveState::Unsaved;
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty_since.is_some()
    }

    /// Save if the debounce period has passed. Returns true when a save was attempted.
    pub fn tick(&mut self, now: Instant) -> bool {
        match self.dirty_since {
            Some(t) if now.duration_since(t) >= SAVE_DEBOUNCE => {
                self.save_now();
                true
            }
            _ => false,
        }
    }

    pub fn save_now(&mut self) {
        match self.store.save(&self.config) {
            Ok(()) => {
                self.dirty_since = None;
                self.save_state = SaveState::Saved(SystemTime::now());
            }
            Err(e) => {
                log::error!("saving config failed: {e}");
                let msg = e.to_string();
                self.save_state = SaveState::Failed(msg.clone());
                self.last_error = Some(AppError::Save(msg));
                // Retry on the next debounce instead of spinning.
                self.dirty_since = Some(Instant::now());
            }
        }
    }

    pub fn is_busy(&self) -> bool {
        self.pending.is_some()
    }

    /// Why the selected profile cannot be applied right now, if anything.
    pub fn apply_blocker(&self) -> Option<ApplyBlocked> {
        let Some(profile) = self.config.selected_profile() else {
            return Some(ApplyBlocked::NoProfileSelected);
        };
        Self::blocker_for(&self.config, profile)
    }

    fn blocker_for(config: &Config, profile: &Profile) -> Option<ApplyBlocked> {
        if !profile.enabled {
            return Some(ApplyBlocked::ProfileDisabled);
        }
        if let Err(issue) = validation::validate_application_id(&config.settings.application_id) {
            return Some(ApplyBlocked::ApplicationId(issue));
        }
        let issues = validation::blocking_issues(profile);
        (!issues.is_empty()).then_some(ApplyBlocked::InvalidProfile(issues))
    }

    /// Send the selected profile to Discord.
    pub fn apply_selected(&mut self) -> Result<(), ApplyBlocked> {
        let id = self
            .config
            .selected_profile_id
            .clone()
            .ok_or(ApplyBlocked::NoProfileSelected)?;
        self.apply_profile(&id)
    }

    /// Select a profile and send it to Discord (a manual action).
    pub fn apply_profile(&mut self, id: &str) -> Result<(), ApplyBlocked> {
        if !self.config.select_profile(id) {
            return Err(self.block(ApplyBlocked::NoProfileSelected));
        }
        self.send_apply(id)?;
        self.manual_profile = Some(id.to_string());
        Ok(())
    }

    /// Send a profile without changing the selection.
    fn send_apply(&mut self, id: &str) -> Result<(), ApplyBlocked> {
        let Some(profile) = self.config.profile(id).cloned() else {
            return Err(self.block(ApplyBlocked::NoProfileSelected));
        };
        if let Some(b) = Self::blocker_for(&self.config, &profile) {
            return Err(self.block(b));
        }
        // Re-applying the live profile keeps its elapsed timer running.
        let started_at_ms = match &self.live {
            Some(live) if live.profile_id == id => live.started_at_ms,
            _ => unix_ms(SystemTime::now()),
        };
        let view = self.media_view();
        let activity = build_activity_media(
            &profile,
            started_at_ms,
            Some(&view),
            unix_ms(SystemTime::now()),
        );
        self.pending = Some(Pending::Apply(Box::new(LiveActivity {
            profile_id: id.to_string(),
            started_at_ms,
            snapshot: profile,
        })));
        self.connection = Connection::Busy(IpcOp::Apply);
        self.sink.send(IpcCommand::Apply {
            application_id: self.config.settings.application_id.clone(),
            profile_id: id.to_string(),
            activity: Box::new(activity),
            overrides: self.account_overrides(started_at_ms),
        });
        Ok(())
    }

    /// The current song with whatever extras were found.
    pub fn media_view(&self) -> MediaView {
        let now_ms = now_unix_ms();
        let lyric = self
            .media
            .now
            .as_ref()
            .and_then(|n| current_line(&self.media.lyrics, n.position_at(now_ms)))
            .map(|i| self.media.lyrics[i].text.clone())
            .filter(|l| !l.is_empty());
        MediaView {
            now: self.media.now.clone(),
            cover_url: self.media.cover_url.clone(),
            lyric,
            editor: self.editor.clone(),
        }
    }

    /// Does the profile on Discord (or the selected one) need the song?
    pub fn live_uses_media(&self) -> bool {
        self.live
            .as_ref()
            .and_then(|l| self.config.profile(&l.profile_id))
            .is_some_and(|p| p.use_now_playing || p.use_editor)
    }

    /// The focused editor window changed (file or folder).
    pub fn handle_editor(&mut self, info: crate::editor::EditorInfo) {
        if self.editor.as_ref() != Some(&info) {
            self.editor = Some(info);
            self.refresh_media(true);
        }
    }

    /// A new song snapshot arrived from the media reader.
    pub fn handle_now_playing(&mut self, np: Option<NowPlaying>) {
        let new_key = np.as_ref().map(NowPlaying::track_key);
        if new_key != self.media.extras_key {
            self.media.extras_key = new_key;
            self.media.cover_url = None;
            self.media.lyrics.clear();
            self.media.lyrics_plain_only = false;
            self.media.last_sent_line = None;
            self.media.lookup_pending = false;
            if let Some(n) = &np {
                let s = &self.config.settings;
                if s.lookup_cover || s.lookup_lyrics {
                    self.media.lookup_pending = true;
                    self.media.outbox.push(LookupRequest {
                        key: n.track_key(),
                        title: n.title.clone(),
                        artist: n.artist.clone(),
                        album: n.album.clone(),
                        duration_ms: n.duration_ms,
                        want_cover: s.lookup_cover,
                        want_lyrics: s.lookup_lyrics,
                    });
                }
            }
        }
        self.media.now = np;
        self.refresh_media(true);
    }

    pub fn handle_lookup(&mut self, result: LookupResult) {
        match result {
            LookupResult::Cover { key, url } if Some(&key) == self.media.extras_key.as_ref() => {
                self.media.cover_url = url;
                self.refresh_media(true);
            }
            LookupResult::Lyrics {
                key,
                lines,
                plain_only,
            } if Some(&key) == self.media.extras_key.as_ref() => {
                self.media.lyrics = lines;
                self.media.lyrics_plain_only = plain_only;
                self.media.lookup_pending = false;
            }
            _ => {}
        }
    }

    /// Re-send the live profile when the song (or lyric line) changed.
    /// `force` skips the lyric check but still respects the update gap.
    pub fn refresh_media(&mut self, force: bool) {
        if !self.live_uses_media() {
            return;
        }
        if self.pending.is_some() {
            self.media.dirty |= force;
            return;
        }
        let Some(live) = self.live.clone() else {
            return;
        };
        let uses_lyric = self.config.profile(&live.profile_id).is_some_and(|p| {
            [&p.details, &p.state, &p.large_image_text, &p.activity_name]
                .iter()
                .any(|f| f.contains("{lyric}"))
        });
        let line = self
            .media
            .now
            .as_ref()
            .and_then(|n| current_line(&self.media.lyrics, n.position_at(now_unix_ms())));
        let line_changed = uses_lyric && line != self.media.last_sent_line;
        let wanted = force || self.media.dirty || line_changed;
        if !wanted {
            return;
        }
        if let Some(at) = self.media.last_sent_at
            && at.elapsed() < MEDIA_UPDATE_GAP
        {
            self.media.dirty = true;
            return;
        }
        self.media.dirty = false;
        self.media.last_sent_line = line;
        self.media.last_sent_at = Some(Instant::now());
        let _ = self.send_apply(&live.profile_id);
    }

    /// Lookup settings changed: look the current song up again.
    pub fn media_settings_changed(&mut self) {
        let now = self.media.now.clone();
        self.media.extras_key = None;
        self.handle_now_playing(now);
    }

    /// Call regularly: sends deferred song updates and lyric line changes.
    pub fn tick_media(&mut self) {
        if self.live_uses_media() {
            self.refresh_media(false);
        }
    }

    /// Accounts that should show something other than the applied profile.
    fn account_overrides(&self, started_at_ms: i64) -> Vec<AccountOverride> {
        self.config
            .settings
            .accounts
            .iter()
            .filter_map(|rule| match rule.mode {
                AccountMode::Follow => None,
                AccountMode::Off => Some(AccountOverride {
                    account_key: rule.account_id.clone(),
                    activity: None,
                }),
                AccountMode::Profile => {
                    let profile = rule
                        .profile_id
                        .as_deref()
                        .and_then(|id| self.config.profile(id))?;
                    // An unusable pinned profile falls back to following the applied one.
                    Self::blocker_for(&self.config, profile)
                        .is_none()
                        .then(|| AccountOverride {
                            account_key: rule.account_id.clone(),
                            activity: Some(Box::new(build_activity_media(
                                profile,
                                started_at_ms,
                                Some(&self.media_view()),
                                unix_ms(SystemTime::now()),
                            ))),
                        })
                }
            })
            .collect()
    }

    /// Remember newly seen accounts (default: follow the applied profile) and keep names fresh.
    fn remember_accounts(&mut self, clients: &[ClientInfo]) {
        let mut changed = false;
        for c in clients {
            let key = c.account_key();
            let label = c.label();
            match self
                .config
                .settings
                .accounts
                .iter_mut()
                .find(|r| r.account_id == key)
            {
                Some(rule) if rule.name != label => {
                    rule.name = label;
                    changed = true;
                }
                Some(_) => {}
                None => {
                    self.config.settings.accounts.push(AccountRule {
                        account_id: key,
                        name: label,
                        ..AccountRule::default()
                    });
                    changed = true;
                }
            }
        }
        if changed {
            self.mark_changed();
        }
    }

    /// Feed a fresh list of running process names. When auto-switch is on and
    /// the winning rule changed, show its profile (or go back to what the
    /// user applied by hand). Returns the action taken.
    pub fn handle_scan(&mut self, running: Vec<String>) -> AutoAction {
        self.running = running;
        if !self.config.settings.auto_switch {
            self.auto.reset();
            return AutoAction::Nothing;
        }
        let action = self.auto.evaluate(&self.config, &self.running);
        match &action {
            AutoAction::Nothing => {}
            AutoAction::Apply { profile_id, .. } => {
                log::info!("auto-switch: applying a profile for a matching app");
                if let Err(b) = self.send_apply(&profile_id.clone()) {
                    log::warn!("auto-switch blocked: {b:?}");
                }
            }
            AutoAction::Restore => match self.manual_profile.clone() {
                Some(id) if self.config.profile(&id).is_some() => {
                    let _ = self.send_apply(&id);
                }
                _ => self.send_clear(),
            },
        }
        action
    }

    /// Does this rule match a running process right now?
    pub fn rule_is_active(&self, rule: &crate::model::AutoRule) -> bool {
        self.config.settings.auto_switch && crate::autorules::rule_matches(rule, &self.running)
    }

    fn block(&mut self, b: ApplyBlocked) -> ApplyBlocked {
        self.last_error = Some(AppError::Blocked(b.clone()));
        b
    }

    /// Clear the activity (a manual action).
    pub fn clear(&mut self) {
        self.manual_profile = None;
        self.send_clear();
    }

    fn send_clear(&mut self) {
        self.pending = Some(Pending::Clear);
        self.connection = Connection::Busy(IpcOp::Clear);
        self.sink.send(IpcCommand::Clear);
    }

    pub fn connect(&mut self) -> Result<(), ApplyBlocked> {
        if let Err(issue) =
            validation::validate_application_id(&self.config.settings.application_id)
        {
            return Err(self.block(ApplyBlocked::ApplicationId(issue)));
        }
        self.pending = Some(Pending::Connect);
        self.connection = Connection::Busy(IpcOp::Connect);
        self.sink.send(IpcCommand::Connect {
            application_id: self.config.settings.application_id.clone(),
        });
        Ok(())
    }

    /// Disconnect from Discord (also removes the activity).
    pub fn disconnect(&mut self) {
        self.sink.send(IpcCommand::Disconnect);
    }

    /// Clear the activity and stop the IPC worker (on exit).
    pub fn shutdown_ipc(&mut self) {
        self.sink.send(IpcCommand::Clear);
        self.sink.send(IpcCommand::Shutdown);
    }

    /// Apply the last selected profile if the user enabled that setting.
    pub fn startup_apply(&mut self) -> Option<Result<(), ApplyBlocked>> {
        if !self.config.settings.start_with_last_profile || self.config.selected_profile().is_none()
        {
            return None;
        }
        Some(self.apply_selected())
    }

    pub fn handle_event(&mut self, ev: IpcEvent) {
        self.last_update = Some(ev.at);
        if ev.connected {
            self.remember_accounts(&ev.clients);
        }
        self.clients = ev.clients.clone();
        match ev.kind {
            IpcEventKind::Connected => {
                self.pending = None;
                self.last_error = None;
            }
            IpcEventKind::Applied { profile_id } => {
                if let Some(Pending::Apply(live)) = self.pending.take()
                    && live.profile_id == profile_id
                {
                    self.live = Some(*live);
                }
                self.last_error = None;
            }
            IpcEventKind::Cleared => {
                self.pending = None;
                self.live = None;
            }
            IpcEventKind::Disconnected | IpcEventKind::ShutdownComplete => {
                self.pending = None;
                self.live = None;
            }
            IpcEventKind::Failed { op, error } => {
                log::warn!("Discord {op:?} failed: {error}");
                self.pending = None;
                if !ev.connected {
                    // No connection means Discord shows nothing from us.
                    self.live = None;
                }
                self.last_error = Some(AppError::Ipc { op, error });
            }
        }
        self.connection = if let Some(p) = &self.pending {
            Connection::Busy(match p {
                Pending::Apply(_) => IpcOp::Apply,
                Pending::Clear => IpcOp::Clear,
                Pending::Connect => IpcOp::Connect,
            })
        } else if ev.connected {
            Connection::Connected
        } else {
            match &self.last_error {
                Some(AppError::Ipc { error, .. }) => Connection::Disconnected(Some(error.clone())),
                _ => Connection::Disconnected(None),
            }
        };
    }

    /// The live activity's profile was edited after it was applied.
    pub fn live_is_outdated(&self) -> bool {
        match &self.live {
            Some(live) => self.config.profile(&live.profile_id) != Some(&live.snapshot),
            None => false,
        }
    }

    pub fn dismiss_error(&mut self) {
        self.last_error = None;
    }
}
