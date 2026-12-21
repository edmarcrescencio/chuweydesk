//! Connection management (Workflows 2, 3 and 5) on the client.
//!
//! Three things are tracked:
//! - `outgoing`: the request this device (the controller) is making, driven through the
//!   [`SessionMachine`] so out-of-order or replayed events can't skip states.
//! - `incoming`: requests waiting for this device's user to accept or reject.
//! - `hosting`: the approved session in which this device is the controlled computer.
//!
//! The server is the source of truth. Realtime events update the state immediately;
//! after every (re)subscription, and periodically while waiting, the client re-reads the
//! sessions from the API so a missed event can't leave it stuck.
//!
//! Media (Phase 4): when this device accepts, it becomes the host and runs
//! [`media::host`]; the controller's viewer (WebView2 `RTCPeerConnection`) receives
//! signaling through the `media-signal` UI event and drives
//! approved → negotiating → connecting → connected.

use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use chrono::Utc;
use serde::Serialize;
use tokio::sync::{mpsc, watch};

use crate::{
    error::{AppError, AppResult},
    media::{
        host::{self, HostAuth, HostOutcome, HostSignal},
        pipeline::StreamSettings,
    },
    server::{
        api::{ApiError, HttpApi, RemoteSession},
        realtime::RealtimeMsg,
    },
    session::{SessionMachine, SessionState},
    settings::QualityPreset,
    unattended::{Challenge, Decision, UnattendedStore},
};

/// The unattended access password typed by the viewer: kept in memory only for the one
/// challenge it answers, wiped on drop, never printed.
struct PendingPassword(zeroize::Zeroizing<String>);

impl std::fmt::Debug for PendingPassword {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PendingPassword(<redacted>)")
    }
}

/// While waiting for an answer, re-check the session this often in case an event was missed.
const AWAITING_RECHECK: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ErrorView {
    pub code: Option<String>,
    pub message: String,
}

impl From<&ApiError> for ErrorView {
    fn from(e: &ApiError) -> Self {
        Self { code: e.code().map(String::from), message: e.user_message() }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OutgoingView {
    pub state: SessionState,
    pub target_id: String,
    pub session: Option<RemoteSession>,
    pub error: Option<ErrorView>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionsView {
    pub outgoing: Option<OutgoingView>,
    pub incoming: Vec<RemoteSession>,
    pub hosting: Option<RemoteSession>,
}

#[derive(Debug)]
struct Outgoing {
    /// Distinguishes attempts so a slow response for an abandoned attempt is ignored.
    attempt: u64,
    machine: SessionMachine,
    target_id: String,
    session: Option<RemoteSession>,
    error: Option<ErrorView>,
    last_checked: Instant,
    /// Set for unattended requests until the host's challenge has been answered.
    password: Option<PendingPassword>,
}

/// Pure state; all network calls happen outside it so it can be unit-tested.
#[derive(Debug, Default)]
pub struct Inner {
    outgoing: Option<Outgoing>,
    incoming: Vec<RemoteSession>,
    hosting: Option<RemoteSession>,
    next_attempt: u64,
}

/// What a realtime event did, so the caller can react (e.g. flash the window).
#[derive(Debug, PartialEq, Eq)]
pub enum Applied {
    Ignored,
    Changed,
    NewIncoming,
    /// An unattended request: decided by the manager, never shown as a dialog first.
    NewUnattended(Box<RemoteSession>),
}

impl Inner {
    pub fn view(&self) -> ConnectionsView {
        ConnectionsView {
            outgoing: self.outgoing.as_ref().map(|o| OutgoingView {
                state: o.machine.state(),
                target_id: o.target_id.clone(),
                session: o.session.clone(),
                error: o.error.clone(),
            }),
            incoming: self.incoming.clone(),
            hosting: self.hosting.clone(),
        }
    }

    fn outgoing_for(&mut self, session_id: &str) -> Option<&mut Outgoing> {
        self.outgoing
            .as_mut()
            .filter(|o| o.session.as_ref().is_some_and(|s| s.session_id == session_id))
    }

    pub fn apply_event(&mut self, event: &str, session: RemoteSession) -> Applied {
        if session.role == "target" {
            return self.apply_target_event(event, session);
        }
        let out = match self.outgoing_for(&session.session_id) {
            Some(o) => o,
            None => {
                // Unattended auto-accept can arrive over WebSocket before POST /connections
                // finishes returning the session ID to the requester. Match the in-flight
                // Requesting attempt by target device ID so we never drop the acceptance.
                let matches_inflight = self.outgoing.as_ref().is_some_and(|o| {
                    o.machine.state() == SessionState::Requesting
                        && o.session.is_none()
                        && session.remote_device.as_ref().is_some_and(|d| d.device_id == o.target_id)
                });
                if !matches_inflight {
                    return Applied::Ignored;
                }
                self.outgoing.as_mut().expect("checked above")
            }
        };
        let changed = advance_to_server_status(&mut out.machine, &session.status);
        out.session = Some(session);
        if changed { Applied::Changed } else { Applied::Ignored }
    }

    fn apply_target_event(&mut self, event: &str, session: RemoteSession) -> Applied {
        let id = session.session_id.clone();
        match event {
            "connection.requested" if session.status == "awaiting_approval" => {
                if self.incoming.iter().any(|s| s.session_id == id) {
                    return Applied::Ignored;
                }
                if session.access_mode == "unattended" {
                    return Applied::NewUnattended(Box::new(session));
                }
                self.incoming.push(session);
                Applied::NewIncoming
            }
            "connection.cancelled" | "connection.expired" => {
                let before = self.incoming.len();
                self.incoming.retain(|s| s.session_id != id);
                if before != self.incoming.len() { Applied::Changed } else { Applied::Ignored }
            }
            "session.disconnected" if self.hosting.as_ref().is_some_and(|h| h.session_id == id) => {
                self.hosting = None;
                Applied::Changed
            }
            _ => Applied::Ignored,
        }
    }

    /// Drops incoming requests whose deadline has passed (the server expires them too).
    pub fn expire_stale(&mut self) -> bool {
        let now = Utc::now();
        let before = self.incoming.len();
        self.incoming.retain(|s| s.expires_at.is_none_or(|t| t > now));
        before != self.incoming.len()
    }

    /// Rebuilds state from the server's view of recent sessions. Returns pending unattended
    /// requests, which the manager decides on instead of showing them.
    pub fn resync(&mut self, recent: Vec<RemoteSession>) -> Vec<RemoteSession> {
        let now = Utc::now();
        let (unattended, attended): (Vec<_>, Vec<_>) = recent
            .iter()
            .filter(|s| s.role == "target" && s.status == "awaiting_approval" && s.expires_at.is_none_or(|t| t > now))
            .cloned()
            .partition(|s| s.access_mode == "unattended");
        self.incoming = attended;
        self.hosting = recent
            .iter()
            .find(|s| s.role == "target" && matches!(s.status.as_str(), "approved" | "connected"))
            .cloned();
        if let Some(id) = self.outgoing.as_ref().and_then(|o| o.session.as_ref()).map(|s| s.session_id.clone()) {
            if let Some(fresh) = recent.into_iter().find(|s| s.session_id == id) {
                self.apply_event("resync", fresh);
            }
        }
        unattended
    }
}

/// Moves the controller's machine to match a server status, through valid transitions only.
/// Returns whether anything changed. Invalid jumps (e.g. a late `accepted` after expiry)
/// are refused and logged.
fn advance_to_server_status(m: &mut SessionMachine, status: &str) -> bool {
    use SessionState::*;
    let steps: &[SessionState] = match (m.state(), status) {
        (Requesting, "awaiting_approval") => &[AwaitingApproval],
        (Requesting, "approved") => &[AwaitingApproval, Approved],
        (Requesting, "rejected") => &[AwaitingApproval, Rejected],
        (Requesting, "expired") => &[AwaitingApproval, Expired],
        (Requesting, "cancelled") => &[AwaitingApproval, Disconnected],
        (Requesting, "failed") => &[AwaitingApproval, Failed],
        (AwaitingApproval, "approved") => &[Approved],
        (AwaitingApproval, "rejected") => &[Rejected],
        (AwaitingApproval, "expired") => &[Expired],
        (AwaitingApproval, "cancelled") => &[Disconnected],
        (AwaitingApproval, "failed") => &[Failed],
        (Approved | Negotiating | Connecting | Connected | Reconnecting, "disconnected") => &[Disconnecting, Disconnected],
        (Disconnecting, "disconnected") => &[Disconnected],
        (Approved | Negotiating | Connecting | Connected | Reconnecting, "failed") => &[Failed],
        _ => &[],
    };
    for step in steps {
        if let Err(e) = m.transition(*step) {
            tracing::warn!("ignoring session update: {e}");
            return false;
        }
    }
    !steps.is_empty()
}

type Callback = Box<dyn Fn(&ConnectionsView) + Send + Sync>;

/// The running host media session, if this device is being viewed.
struct HostHandle {
    session_id: String,
    tx: mpsc::UnboundedSender<HostSignal>,
}

pub struct ConnectionManager {
    api: HttpApi,
    unattended: Arc<UnattendedStore>,
    tokens: watch::Receiver<Option<String>>,
    inner: Mutex<Inner>,
    host: Mutex<Option<HostHandle>>,
    on_change: Callback,
    on_new_request: Box<dyn Fn() + Send + Sync>,
    /// Forwards offer/candidates for the outgoing session to the viewer UI.
    on_viewer_signal: Box<dyn Fn(serde_json::Value) + Send + Sync>,
    /// Every signal forwarded for the current outgoing session, numbered, so a viewer
    /// that mounts after the offer arrived can replay what it missed.
    viewer_signals: Mutex<(u64, Vec<serde_json::Value>)>,
    /// Signals received while `POST /connections` is still in flight (unattended auto-accept
    /// can emit `session.offer` before the HTTP response returns the session ID).
    early_viewer_signals: Mutex<Vec<(String, serde_json::Value)>>,
}

/// Signaling events relayed by the server (see SignalEvent in the backend).
const SIGNAL_EVENTS: [&str; 3] = ["session.offer", "session.answer", "session.ice_candidate"];

/// Stream settings requested by the viewer in its answer (`quality`, `max_fps`).
fn requested_settings(data: &serde_json::Value) -> StreamSettings {
    let preset = data
        .get("quality")
        .and_then(|q| serde_json::from_value::<QualityPreset>(q.clone()).ok())
        .unwrap_or_default();
    let fps = data.get("max_fps").and_then(serde_json::Value::as_u64).unwrap_or(30) as u32;
    StreamSettings::for_preset(preset, fps)
}

impl ConnectionManager {
    pub fn new(
        api: HttpApi,
        unattended: Arc<UnattendedStore>,
        tokens: watch::Receiver<Option<String>>,
        on_change: impl Fn(&ConnectionsView) + Send + Sync + 'static,
        on_new_request: impl Fn() + Send + Sync + 'static,
        on_viewer_signal: impl Fn(serde_json::Value) + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            api,
            unattended,
            tokens,
            inner: Mutex::new(Inner::default()),
            host: Mutex::new(None),
            on_change: Box::new(on_change),
            on_new_request: Box::new(on_new_request),
            on_viewer_signal: Box::new(on_viewer_signal),
            viewer_signals: Mutex::new((0, Vec::new())),
            early_viewer_signals: Mutex::new(Vec::new()),
        })
    }

    pub fn view(&self) -> ConnectionsView {
        self.inner.lock().expect("connections lock").view()
    }

    fn update<R>(&self, f: impl FnOnce(&mut Inner) -> R) -> R {
        let (result, view) = {
            let mut inner = self.inner.lock().expect("connections lock");
            let r = f(&mut inner);
            (r, inner.view())
        };
        (self.on_change)(&view);
        result
    }

    fn token(&self) -> AppResult<String> {
        self.tokens
            .borrow()
            .clone()
            .ok_or_else(|| AppError::Validation("Not connected to the ChuweyDesk server yet.".into()))
    }

    fn api_error(e: &ApiError) -> AppError {
        AppError::Validation(e.user_message())
    }

    // --- Controller side -------------------------------------------------------------

    /// Workflow 2: resolve the device, send the request, wait for approval.
    /// With `password`, asks for unattended access: the host accepts on its own and the
    /// password answers its challenge later (see [`Self::viewer_unattended_proof`]).
    pub async fn connect(&self, target_id: String, mouse: bool, keyboard: bool, password: Option<String>) -> AppResult<()> {
        let unattended = password.is_some();
        let mut password = password.map(|p| PendingPassword(zeroize::Zeroizing::new(p)));
        let attempt = self.update(|inner| -> AppResult<u64> {
            if inner.outgoing.as_ref().is_some_and(|o| !o.machine.state().is_terminal()) {
                return Err(AppError::Validation("A connection is already in progress.".into()));
            }
            inner.next_attempt += 1;
            let mut machine = SessionMachine::default();
            machine.transition(SessionState::ResolvingDevice)?;
            inner.outgoing = Some(Outgoing {
                attempt: inner.next_attempt,
                machine,
                target_id: target_id.clone(),
                session: None,
                error: None,
                last_checked: Instant::now(),
                password: password.take(),
            });
            Ok(inner.next_attempt)
        })?;

        let token = match self.token() {
            Ok(t) => t,
            Err(e) => {
                self.fail(attempt, ErrorView { code: Some("not_connected".into()), message: e.to_string() });
                return Ok(());
            }
        };

        match self.api.device_status(&token, &target_id).await {
            Ok(s) if s.online => {}
            Ok(_) => {
                self.fail(attempt, ErrorView {
                    code: Some("device_offline".into()),
                    message: "The device is offline. Ask its user to open ChuweyDesk.".into(),
                });
                return Ok(());
            }
            Err(e) if e.code() == Some("not_found") => {
                self.fail(attempt, ErrorView { code: Some("device_not_found".into()), message: "No device has this ChuweyDesk ID.".into() });
                return Ok(());
            }
            Err(e) => {
                self.fail(attempt, ErrorView::from(&e));
                return Ok(());
            }
        }

        if !self.step(attempt, SessionState::Requesting) {
            return Ok(()); // cancelled meanwhile
        }
        self.early_viewer_signals.lock().expect("early signals lock").clear();

        match self.api.create_connection(&token, &target_id, mouse, keyboard, unattended).await {
            Ok(session) => {
                let session_id = session.session_id.clone();
                let still_wanted = self.update(|inner| match inner.outgoing.as_mut() {
                    Some(o) if o.attempt == attempt && o.machine.state() == SessionState::Requesting => {
                        let _ = o.machine.transition(SessionState::AwaitingApproval);
                        o.session = Some(session);
                        o.last_checked = Instant::now();
                        true
                    }
                    // An early realtime event (e.g. unattended auto-accept) already attached
                    // and advanced this session before the HTTP response finished.
                    Some(o) if o.attempt == attempt && o.session.as_ref().is_some_and(|s| s.session_id == session_id) => true,
                    _ => false,
                });
                if !still_wanted {
                    self.early_viewer_signals.lock().expect("early signals lock").clear();
                    // The user cancelled while the request was in flight: withdraw it.
                    let _ = self.api.session_action(&token, &session_id, "cancel", serde_json::json!({})).await;
                } else {
                    let buffered: Vec<_> = self.early_viewer_signals.lock().expect("early signals lock").drain(..).collect();
                    for (ev, payload) in buffered {
                        self.handle_signal(&ev, payload);
                    }
                }
            }
            Err(e) => {
                self.early_viewer_signals.lock().expect("early signals lock").clear();
                self.fail(attempt, ErrorView::from(&e));
            }
        }
        Ok(())
    }

    fn step(&self, attempt: u64, next: SessionState) -> bool {
        self.update(|inner| match inner.outgoing.as_mut() {
            Some(o) if o.attempt == attempt => o.machine.transition(next).is_ok(),
            _ => false,
        })
    }

    fn fail(&self, attempt: u64, error: ErrorView) {
        self.update(|inner| {
            if let Some(o) = inner.outgoing.as_mut().filter(|o| o.attempt == attempt) {
                if o.machine.transition(SessionState::Failed).is_ok() {
                    o.error = Some(error);
                }
            }
        });
    }

    /// Cancels a pending request (Workflow 2, "cancel pending requests").
    pub async fn cancel(&self) -> AppResult<()> {
        let pending = self.update(|inner| {
            let o = inner.outgoing.as_mut()?;
            match o.machine.state() {
                SessionState::ResolvingDevice | SessionState::Requesting => {
                    let _ = o.machine.transition(SessionState::Disconnected);
                    None
                }
                SessionState::AwaitingApproval => o.session.as_ref().map(|s| s.session_id.clone()),
                _ => None,
            }
        });
        let Some(session_id) = pending else { return Ok(()) };
        let token = self.token()?;
        match self.api.session_action(&token, &session_id, "cancel", serde_json::json!({})).await {
            Ok(s) => {
                self.update(|inner| inner.apply_event("cancel", s));
                Ok(())
            }
            Err(e) => {
                // Probably answered or expired meanwhile: take the server's word for it.
                self.refresh_outgoing(&token, &session_id).await;
                Err(Self::api_error(&e))
            }
        }
    }

    /// Ends the controller's approved session (Workflow 5).
    pub async fn disconnect(&self) -> AppResult<()> {
        let session_id = self.update(|inner| {
            let o = inner.outgoing.as_mut()?;
            if !matches!(
                o.machine.state(),
                SessionState::Approved | SessionState::Negotiating | SessionState::Connecting | SessionState::Connected | SessionState::Reconnecting
            ) {
                return None;
            }
            o.machine.transition(SessionState::Disconnecting).ok()?;
            o.session.as_ref().map(|s| s.session_id.clone())
        });
        let Some(session_id) = session_id else { return Ok(()) };
        let token = self.token()?;
        let result = self
            .api
            .session_action(&token, &session_id, "disconnect", serde_json::json!({ "reason": "user_ended" }))
            .await;
        // Locally the session ends either way; the server will also time it out.
        self.update(|inner| {
            if let Some(o) = inner.outgoing.as_mut() {
                let _ = o.machine.transition(SessionState::Disconnected);
                if let Ok(s) = &result {
                    o.session = Some(s.clone());
                }
            }
        });
        result.map(|_| ()).map_err(|e| Self::api_error(&e))
    }

    /// Clears a finished outgoing attempt so the dashboard returns to idle.
    pub fn dismiss(&self) {
        self.update(|inner| {
            if inner.outgoing.as_ref().is_some_and(|o| o.machine.state().is_terminal()) {
                inner.outgoing = None;
            }
        });
    }

    async fn refresh_outgoing(&self, token: &str, session_id: &str) {
        if let Ok(s) = self.api.get_connection(token, session_id).await {
            self.update(|inner| {
                if let Some(o) = inner.outgoing.as_mut() {
                    o.last_checked = Instant::now();
                }
                inner.apply_event("refresh", s);
            });
        }
    }

    // --- Controlled side -------------------------------------------------------------

    /// Workflow 3: the person at this computer approves, choosing what to allow.
    pub async fn accept(self: &Arc<Self>, session_id: String, mouse: bool, keyboard: bool) -> AppResult<()> {
        self.accept_with(session_id, mouse, keyboard, None).await
    }

    async fn accept_with(self: &Arc<Self>, session_id: String, mouse: bool, keyboard: bool, auth: Option<HostAuth>) -> AppResult<()> {
        if self.inner.lock().expect("connections lock").hosting.is_some() {
            return Err(AppError::Validation("End the current session before accepting another.".into()));
        }
        let token = self.token()?;
        match self.api.accept_connection(&token, &session_id, mouse, keyboard).await {
            Ok(s) => {
                let permissions = s.permissions;
                self.update(|inner| {
                    inner.incoming.retain(|r| r.session_id != session_id);
                    inner.hosting = Some(s);
                });
                self.start_host(token, session_id, permissions, auth);
                Ok(())
            }
            Err(e) => {
                self.update(|inner| inner.incoming.retain(|r| r.session_id != session_id));
                Err(Self::api_error(&e))
            }
        }
    }

    pub async fn reject(&self, session_id: String) -> AppResult<()> {
        let token = self.token()?;
        let result = self.api.session_action(&token, &session_id, "reject", serde_json::json!({})).await;
        self.update(|inner| inner.incoming.retain(|r| r.session_id != session_id));
        result.map(|_| ()).map_err(|e| Self::api_error(&e))
    }

    /// The controlled computer ends the session it is hosting ("always allow the remote
    /// user to terminate access").
    pub async fn end_hosting(&self) -> AppResult<()> {
        let Some(session_id) = self.inner.lock().expect("connections lock").hosting.as_ref().map(|h| h.session_id.clone()) else {
            return Ok(());
        };
        self.end_hosting_with(&session_id, "user_ended").await
    }

    async fn end_hosting_with(&self, session_id: &str, reason: &str) -> AppResult<()> {
        self.stop_host(session_id);
        let token = self.token()?;
        let result = self
            .api
            .session_action(&token, session_id, "disconnect", serde_json::json!({ "reason": reason }))
            .await;
        self.update(|inner| {
            if inner.hosting.as_ref().is_some_and(|h| h.session_id == session_id) {
                inner.hosting = None;
            }
        });
        result.map(|_| ()).map_err(|e| Self::api_error(&e))
    }

    /// Decides on an unattended request without asking anyone (see unattended.rs). If
    /// unattended access is off here, the request is shown like any other.
    async fn handle_unattended(self: &Arc<Self>, session: RemoteSession) {
        let requester = session.remote_device.as_ref().map(|d| d.device_id.clone()).unwrap_or_default();
        let id = session.session_id.clone();
        let decision = match self.unattended.decide(&requester, session.permissions.mouse, session.permissions.keyboard) {
            Ok(d) => d,
            Err(e) => {
                tracing::warn!("unattended access check failed: {e}");
                Decision::AskUser
            }
        };
        let stale_or_retry = {
            let host_running = self.host.lock().expect("host lock").is_some();
            let mut inner = self.inner.lock().expect("connections lock");
            if !host_running && inner.hosting.is_some() {
                // No host task is actually running; drop the stale hosting record.
                inner.hosting = None;
                None
            } else {
                // If the same requester retries while a previous unattended attempt never
                // reached `connected`, replace that stalled attempt instead of rejecting.
                inner
                    .hosting
                    .as_ref()
                    .filter(|h| {
                        h.access_mode == "unattended"
                            && h.status == "approved"
                            && h.remote_device.as_ref().is_some_and(|d| d.device_id == requester)
                    })
                    .map(|h| h.session_id.clone())
            }
        };
        if let Some(old_id) = stale_or_retry {
            tracing::info!(old_session = %old_id, requester = %requester, "replacing stalled unattended attempt from same requester");
            let _ = self.end_hosting_with(&old_id, "network_lost").await;
        }
        let busy = self.inner.lock().expect("connections lock").hosting.is_some();
        match decision {
            Decision::Accept { .. } if busy => {
                tracing::info!(requester = %requester, "unattended request refused: already in a session");
                let _ = self.reject(id).await;
            }
            Decision::Accept { mouse, keyboard } => {
                let verifier = match self.unattended.verifier() {
                    Ok(Some(v)) => v,
                    _ => {
                        let _ = self.reject(id).await;
                        return;
                    }
                };
                tracing::info!(requester = %requester, mouse, keyboard, "accepting unattended request; password proof required");
                let auth = HostAuth { verifier, authenticated: Arc::new(std::sync::atomic::AtomicBool::new(false)) };
                if let Err(e) = self.accept_with(id, mouse, keyboard, Some(auth)).await {
                    tracing::warn!("accepting unattended request failed: {e}");
                }
            }
            Decision::Refuse(reason) => {
                tracing::warn!(requester = %requester, reason, "unattended request refused");
                let _ = self.reject(id).await;
            }
            Decision::AskUser => {
                if self.update(|inner| {
                    let new = !inner.incoming.iter().any(|s| s.session_id == id);
                    if new {
                        inner.incoming.push(session);
                    }
                    new
                }) {
                    (self.on_new_request)();
                }
            }
        }
    }

    /// Keeps the server's `unattended_enabled` flag in step with this computer.
    pub async fn sync_unattended_flag(&self) {
        let Ok(token) = self.token() else { return };
        if let Err(e) = self.api.set_unattended_enabled(&token, self.unattended.is_enabled()).await {
            tracing::warn!("could not update the unattended access flag on the server: {e}");
        }
    }

    // --- Host media ------------------------------------------------------------------

    /// `permissions` are what the server recorded as granted for this session.
    fn start_host(self: &Arc<Self>, token: String, session_id: String, permissions: crate::server::api::Permissions, auth: Option<HostAuth>) {
        let (tx, rx) = mpsc::unbounded_channel();
        *self.host.lock().expect("host lock") = Some(HostHandle { session_id: session_id.clone(), tx });
        let this = Arc::clone(self);
        let api = self.api.clone();
        let weak = Arc::downgrade(self);
        let on_connected: host::OnConnected = Box::new(move |session| {
            if let Some(m) = weak.upgrade() {
                m.update(|inner| {
                    if inner.hosting.as_ref().is_some_and(|h| h.session_id == session.session_id) {
                        inner.hosting = Some(session);
                    }
                });
            }
        });
        let authenticated = auth.as_ref().map(|a| Arc::clone(&a.authenticated));
        tokio::spawn(async move {
            let outcome = host::run(api, token, session_id.clone(), None, rx, permissions, on_connected, auth).await;
            if let Some(flag) = &authenticated {
                let result = if outcome == HostOutcome::AuthFailed {
                    this.unattended.record_failure()
                } else if flag.load(std::sync::atomic::Ordering::SeqCst) {
                    this.unattended.record_success()
                } else {
                    Ok(())
                };
                if let Err(e) = result {
                    tracing::warn!("could not update the unattended failure count: {e}");
                }
            }
            let still_ours = this.host.lock().expect("host lock").as_ref().is_some_and(|h| h.session_id == session_id);
            if !still_ours {
                return;
            }
            *this.host.lock().expect("host lock") = None;
            match outcome {
                HostOutcome::Failed(reason) => {
                    tracing::warn!(%reason, "screen sharing failed; ending session");
                    let _ = this.end_hosting_with(&session_id, "network_lost").await;
                }
                HostOutcome::AuthFailed => {
                    tracing::warn!("unattended session refused: password proof failed");
                    let _ = this.end_hosting_with(&session_id, "auth_failed").await;
                }
                HostOutcome::Stopped => {}
            }
        });
    }

    fn stop_host(&self, session_id: &str) {
        let mut host = self.host.lock().expect("host lock");
        if host.as_ref().is_some_and(|h| h.session_id == session_id) {
            if let Some(h) = host.take() {
                let _ = h.tx.send(HostSignal::Stop);
            }
        }
    }

    fn send_to_host(&self, session_id: &str, signal: HostSignal) -> bool {
        let host = self.host.lock().expect("host lock");
        match host.as_ref() {
            Some(h) if h.session_id == session_id => h.tx.send(signal).is_ok(),
            _ => false,
        }
    }

    // --- Viewer (controller) media ---------------------------------------------------

    /// Answers the host's unattended challenge with the password given to `connect`. The
    /// password is used once and wiped; the proof is bound to both DTLS fingerprints.
    pub async fn viewer_unattended_proof(&self, session_id: &str, challenge: Challenge, host_fp: String, viewer_fp: String) -> AppResult<String> {
        let password = self.update(|inner| match inner.outgoing.as_mut() {
            Some(o) if o.session.as_ref().is_some_and(|s| s.session_id == session_id) => o.password.take(),
            _ => None,
        });
        let Some(password) = password else {
            return Err(AppError::Validation("No unattended access password was given for this connection.".into()));
        };
        let id = session_id.to_string();
        tokio::task::spawn_blocking(move || crate::unattended::viewer_proof(&password.0, &challenge, &id, &host_fp, &viewer_fp))
            .await
            .map_err(|e| AppError::Platform(format!("password check: {e}")))?
    }

    fn outgoing_session_id(&self) -> Option<String> {
        self.inner.lock().expect("connections lock").outgoing.as_ref().and_then(|o| o.session.as_ref()).map(|s| s.session_id.clone())
    }

    pub async fn viewer_ice_servers(&self, session_id: &str) -> AppResult<crate::server::api::IceServers> {
        if self.outgoing_session_id().as_deref() != Some(session_id) {
            return Err(AppError::Validation("No such active session.".into()));
        }
        let token = self.token()?;
        let mut servers = self.api.ice_servers(&token, session_id).await.map_err(|e| Self::api_error(&e))?;
        servers.force_relay = host::force_relay();
        Ok(servers)
    }

    /// Sends the viewer's answer or a candidate. The answer carries the viewer's quality
    /// preference so the host can pick frame rate, bitrate and resolution.
    pub async fn viewer_signal(&self, session_id: &str, mut body: serde_json::Value, quality: QualityPreset, max_fps: u32) -> AppResult<()> {
        if self.outgoing_session_id().as_deref() != Some(session_id) {
            return Err(AppError::Validation("No such active session.".into()));
        }
        let kind = body.get("type").and_then(serde_json::Value::as_str).unwrap_or_default().to_string();
        if !matches!(kind.as_str(), "answer" | "candidate") {
            return Err(AppError::Validation("The viewer may only send answers and candidates.".into()));
        }
        if kind == "answer" {
            body["quality"] = serde_json::to_value(quality)?;
            body["max_fps"] = max_fps.into();
        }
        let token = self.token()?;
        self.api.signal(&token, session_id, body).await.map_err(|e| Self::api_error(&e))?;
        if kind == "answer" {
            self.update(|inner| {
                if let Some(o) = inner.outgoing.as_mut().filter(|o| o.machine.state() == SessionState::Negotiating) {
                    let _ = o.machine.transition(SessionState::Connecting);
                }
            });
        }
        Ok(())
    }

    /// The viewer reports its peer connection state: `connected`, `reconnecting` or `failed`.
    pub async fn viewer_media_state(&self, session_id: &str, state: &str) -> AppResult<()> {
        if self.outgoing_session_id().as_deref() != Some(session_id) {
            return Ok(());
        }
        let failed = self.update(|inner| {
            let Some(o) = inner.outgoing.as_mut() else { return false };
            let next = match (o.machine.state(), state) {
                (SessionState::Connecting | SessionState::Reconnecting, "connected") => SessionState::Connected,
                (SessionState::Connected, "reconnecting") => SessionState::Reconnecting,
                (s, "failed") if !s.is_terminal() => SessionState::Failed,
                _ => return false,
            };
            let ok = o.machine.transition(next).is_ok();
            if ok && next == SessionState::Failed {
                o.error = Some(ErrorView { code: Some("media_failed".into()), message: "The screen-sharing connection failed.".into() });
            }
            ok && next == SessionState::Failed
        });
        if failed {
            if let Ok(token) = self.token() {
                if let Ok(ended) = self.api.session_action(&token, session_id, "disconnect", serde_json::json!({ "reason": "network_lost" })).await {
                    // Keep the stored session in step with the server (history refreshes on it).
                    self.update(|inner| {
                        if let Some(o) = inner.outgoing.as_mut().filter(|o| o.session.as_ref().is_some_and(|s| s.session_id == ended.session_id)) {
                            o.session = Some(ended);
                        }
                    });
                }
            }
        }
        Ok(())
    }

    pub async fn history(&self, per_page: u32) -> AppResult<Vec<RemoteSession>> {
        let token = self.token()?;
        self.api.history(&token, per_page).await.map_err(|e| Self::api_error(&e))
    }

    // --- Background ----------------------------------------------------------------

    pub async fn handle_realtime(self: &Arc<Self>, msg: RealtimeMsg) {
        match msg {
            RealtimeMsg::Subscribed => self.resync().await,
            RealtimeMsg::Lost => {}
            RealtimeMsg::Event { event, data } if SIGNAL_EVENTS.contains(&event.as_str()) => self.handle_signal(&event, data),
            RealtimeMsg::Event { event, data } => match serde_json::from_value::<RemoteSession>(data) {
                Ok(session) => {
                    if event == "session.disconnected" {
                        self.stop_host(&session.session_id);
                    }
                    match self.update(|inner| inner.apply_event(&event, session)) {
                        Applied::NewIncoming => (self.on_new_request)(),
                        Applied::NewUnattended(s) => self.handle_unattended(*s).await,
                        _ => {}
                    }
                }
                Err(e) => tracing::warn!(%event, "unreadable realtime payload: {e}"),
            },
        }
    }

    fn handle_signal(&self, event: &str, data: serde_json::Value) {
        let Some(session_id) = data.get("session_id").and_then(serde_json::Value::as_str).map(String::from) else { return };
        let kind = data.get("type").and_then(serde_json::Value::as_str).unwrap_or_default();

        // Host side: the viewer's answer and candidates.
        match (event, kind) {
            ("session.answer", "answer") => {
                if let Some(sdp) = data.get("sdp").and_then(serde_json::Value::as_str) {
                    let settings = requested_settings(&data);
                    if self.send_to_host(&session_id, HostSignal::Answer { sdp: sdp.to_string(), settings }) {
                        return;
                    }
                }
            }
            ("session.ice_candidate", "candidate") => {
                if let Some(c) = data.get("candidate").and_then(|c| serde_json::from_value(c.clone()).ok()) {
                    if self.send_to_host(&session_id, HostSignal::Candidate(c)) {
                        return;
                    }
                }
            }
            _ => {}
        }

        // Viewer side: the host's offer and candidates go to the UI.
        if self.outgoing_session_id().as_deref() != Some(session_id.as_str()) {
            let requesting = self
                .inner
                .lock()
                .expect("connections lock")
                .outgoing
                .as_ref()
                .is_some_and(|o| o.machine.state() == SessionState::Requesting && o.session.is_none());
            if requesting {
                let mut early = self.early_viewer_signals.lock().expect("early signals lock");
                if early.len() < 64 {
                    early.push((event.to_string(), data));
                    tracing::debug!(%event, "buffered early viewer signal while request is in flight");
                }
                return;
            }
            tracing::debug!(%event, "signal for an unknown session ignored");
            return;
        }
        if event == "session.offer" {
            let ok = self.update(|inner| {
                let Some(o) = inner.outgoing.as_mut() else { return false };
                // In unattended mode, `session.offer` can arrive over WebSocket slightly
                // before `connection.accepted`. Receiving a valid offer proves approval.
                if o.machine.state() == SessionState::AwaitingApproval {
                    let _ = o.machine.transition(SessionState::Approved);
                }
                o.machine.transition(SessionState::Negotiating).is_ok()
            });
            if !ok {
                tracing::warn!("ignoring an offer outside the approved state");
                return;
            }
        }
        let mut data = data;
        {
            let mut buf = self.viewer_signals.lock().expect("signals lock");
            if buf.1.first().and_then(|d| d.get("session_id")).and_then(serde_json::Value::as_str) != Some(session_id.as_str()) {
                buf.1.clear(); // a new session: drop the previous one's signals
            }
            buf.0 += 1;
            data["seq"] = buf.0.into();
            if buf.1.len() < 256 {
                buf.1.push(data.clone());
            }
        }
        (self.on_viewer_signal)(data);
    }

    /// Signals already received for `session_id` (offer and candidates), in order.
    pub fn viewer_pending(&self, session_id: &str) -> Vec<serde_json::Value> {
        let buf = self.viewer_signals.lock().expect("signals lock");
        buf.1
            .iter()
            .filter(|d| d.get("session_id").and_then(serde_json::Value::as_str) == Some(session_id))
            .cloned()
            .collect()
    }

    async fn resync(self: &Arc<Self>) {
        self.sync_unattended_flag().await;
        let Ok(token) = self.token() else { return };
        match self.api.history(&token, 20).await {
            Ok(recent) => {
                let had = self.inner.lock().expect("connections lock").incoming.len();
                let (now, unattended) = self.update(|inner| {
                    let unattended = inner.resync(recent);
                    (inner.incoming.len(), unattended)
                });
                if now > had {
                    (self.on_new_request)();
                }
                for s in unattended {
                    self.handle_unattended(s).await;
                }
                // A hosted session found on the server without a running host (e.g. the
                // app restarted mid-session) can't be resumed: end it so no stale
                // approval stays open.
                let orphan = self.inner.lock().expect("connections lock").hosting.as_ref().map(|h| h.session_id.clone());
                if let Some(id) = orphan {
                    if self.host.lock().expect("host lock").is_none() {
                        tracing::info!("ending a hosted session left over from a previous run");
                        let _ = self.end_hosting_with(&id, "app_closed").await;
                    }
                }
            }
            Err(e) => tracing::warn!("could not resync sessions: {e}"),
        }
    }

    /// Called every second: expires stale incoming requests and re-checks a long wait.
    pub async fn tick(&self) {
        let recheck = {
            let mut inner = self.inner.lock().expect("connections lock");
            let changed = inner.expire_stale();
            let recheck = inner.outgoing.as_ref().and_then(|o| {
                let due = o.machine.state() == SessionState::AwaitingApproval
                    && (o.last_checked.elapsed() > AWAITING_RECHECK
                        || o.session.as_ref().and_then(|s| s.expires_at).is_some_and(|t| t < Utc::now()));
                due.then(|| o.session.as_ref().map(|s| s.session_id.clone())).flatten()
            });
            if let Some(o) = inner.outgoing.as_mut().filter(|_| recheck.is_some()) {
                o.last_checked = Instant::now();
            }
            if changed {
                let view = inner.view();
                drop(inner);
                (self.on_change)(&view);
            }
            recheck
        };
        if let (Some(id), Ok(token)) = (recheck, self.token()) {
            self.refresh_outgoing(&token, &id).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::api::{Permissions, RemoteSessionDevice};

    fn session(id: &str, role: &str, status: &str) -> RemoteSession {
        RemoteSession {
            session_id: id.into(),
            status: status.into(),
            role: role.into(),
            access_mode: "attended".into(),
            remote_device: Some(RemoteSessionDevice { device_id: "482913075".into(), device_name: "PC".into() }),
            permissions: Permissions { view_screen: true, mouse: true, keyboard: true },
            requested_at: None,
            expires_at: Some(Utc::now() + chrono::Duration::seconds(60)),
            approved_at: None,
            started_at: None,
            ended_at: None,
            duration_seconds: None,
            disconnect_reason: None,
        }
    }

    fn awaiting(id: &str) -> Inner {
        let mut machine = SessionMachine::default();
        for s in [SessionState::ResolvingDevice, SessionState::Requesting, SessionState::AwaitingApproval] {
            machine.transition(s).unwrap();
        }
        Inner {
            outgoing: Some(Outgoing {
                attempt: 1,
                machine,
                target_id: "482913075".into(),
                session: Some(session(id, "requester", "awaiting_approval")),
                error: None,
                last_checked: Instant::now(),
                password: None,
            }),
            ..Default::default()
        }
    }

    fn outgoing_state(i: &Inner) -> SessionState {
        i.view().outgoing.unwrap().state
    }

    #[test]
    fn accepted_event_approves_the_matching_request() {
        let mut i = awaiting("s1");
        assert_eq!(i.apply_event("connection.accepted", session("s1", "requester", "approved")), Applied::Changed);
        assert_eq!(outgoing_state(&i), SessionState::Approved);
    }

    #[test]
    fn events_for_other_sessions_are_ignored() {
        let mut i = awaiting("s1");
        assert_eq!(i.apply_event("connection.accepted", session("other", "requester", "approved")), Applied::Ignored);
        assert_eq!(outgoing_state(&i), SessionState::AwaitingApproval);
    }

    #[test]
    fn late_accept_after_expiry_is_ignored() {
        let mut i = awaiting("s1");
        i.apply_event("connection.expired", session("s1", "requester", "expired"));
        assert_eq!(outgoing_state(&i), SessionState::Expired);
        assert_eq!(i.apply_event("connection.accepted", session("s1", "requester", "approved")), Applied::Ignored);
        assert_eq!(outgoing_state(&i), SessionState::Expired);
    }

    #[test]
    fn rejected_and_remote_disconnect_end_the_attempt() {
        let mut i = awaiting("s1");
        i.apply_event("connection.rejected", session("s1", "requester", "rejected"));
        assert_eq!(outgoing_state(&i), SessionState::Rejected);

        let mut j = awaiting("s2");
        j.apply_event("connection.accepted", session("s2", "requester", "approved"));
        j.apply_event("session.disconnected", session("s2", "requester", "disconnected"));
        assert_eq!(outgoing_state(&j), SessionState::Disconnected);
    }

    #[test]
    fn unattended_requests_never_enter_the_dialog_list() {
        let mut i = Inner::default();
        let mut s = session("u1", "target", "awaiting_approval");
        s.access_mode = "unattended".into();
        assert_eq!(i.apply_event("connection.requested", s.clone()), Applied::NewUnattended(Box::new(s.clone())));
        assert!(i.view().incoming.is_empty(), "decided by the manager, not shown");

        // After a reconnect, pending unattended requests come back for a decision too.
        let attended = session("a1", "target", "awaiting_approval");
        let pending = i.resync(vec![s.clone(), attended]);
        assert_eq!(pending, vec![s]);
        assert_eq!(i.view().incoming.len(), 1);
        assert_eq!(i.view().incoming[0].session_id, "a1");
    }

    #[test]
    fn the_pending_password_is_never_printed() {
        let p = PendingPassword(zeroize::Zeroizing::new("Correct-Horse-42".into()));
        assert!(!format!("{p:?}").contains("Horse"));
    }

    #[test]
    fn incoming_requests_are_added_once_and_removed_on_cancel() {
        let mut i = Inner::default();
        assert_eq!(i.apply_event("connection.requested", session("r1", "target", "awaiting_approval")), Applied::NewIncoming);
        assert_eq!(i.apply_event("connection.requested", session("r1", "target", "awaiting_approval")), Applied::Ignored);
        assert_eq!(i.view().incoming.len(), 1);
        i.apply_event("connection.cancelled", session("r1", "target", "cancelled"));
        assert!(i.view().incoming.is_empty());
    }

    #[test]
    fn remote_disconnect_clears_hosting() {
        let mut i = Inner { hosting: Some(session("h1", "target", "approved")), ..Default::default() };
        i.apply_event("session.disconnected", session("h1", "target", "disconnected"));
        assert!(i.view().hosting.is_none());
    }

    #[test]
    fn stale_incoming_requests_expire_locally() {
        let mut old = session("r1", "target", "awaiting_approval");
        old.expires_at = Some(Utc::now() - chrono::Duration::seconds(1));
        let mut i = Inner { incoming: vec![old, session("r2", "target", "awaiting_approval")], ..Default::default() };
        assert!(i.expire_stale());
        assert_eq!(i.view().incoming.iter().map(|s| s.session_id.as_str()).collect::<Vec<_>>(), vec!["r2"]);
    }

    #[test]
    fn resync_restores_missed_requests_and_outcomes() {
        let mut i = awaiting("s1");
        i.resync(vec![
            session("s1", "requester", "rejected"),
            session("r1", "target", "awaiting_approval"),
            session("h1", "target", "approved"),
            session("old", "target", "expired"),
        ]);
        assert_eq!(outgoing_state(&i), SessionState::Rejected);
        assert_eq!(i.view().incoming.len(), 1);
        assert_eq!(i.view().hosting.unwrap().session_id, "h1");
    }

    #[test]
    fn early_unattended_accept_while_requesting_is_applied() {
        let mut machine = SessionMachine::default();
        machine.transition(SessionState::ResolvingDevice).unwrap();
        machine.transition(SessionState::Requesting).unwrap();
        let mut i = Inner {
            outgoing: Some(Outgoing {
                attempt: 1,
                machine,
                target_id: "482913075".into(),
                session: None,
                error: None,
                last_checked: Instant::now(),
                password: None,
            }),
            ..Default::default()
        };

        let mut accepted = session("u99", "requester", "approved");
        accepted.access_mode = "unattended".into();
        assert_eq!(i.apply_event("connection.accepted", accepted), Applied::Changed);
        assert_eq!(outgoing_state(&i), SessionState::Approved);
        assert_eq!(i.view().outgoing.unwrap().session.unwrap().session_id, "u99");
    }
}
