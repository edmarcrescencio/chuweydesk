//! Connection to the ChuweyDesk backend: registration, credentials and presence.
//!
//! Startup flow (Workflow 1):
//! 1. Load the token for this installation's UUID from the credential store.
//! 2. `POST /devices/register` (with the token if there is one). A new device gets its
//!    public ChuweyDesk ID and a token; a known device keeps its ID.
//! 3. Send a heartbeat every `next_heartbeat_in` seconds so the device shows online.
//!
//! Recovery:
//! - Network or 5xx errors: status `offline`, retry with exponential backoff (max 60s).
//! - 409 on register (this UUID is registered but our token isn't valid for it — e.g.
//!   the credential was lost or revoked): the client can't prove ownership, so it starts
//!   a new local identity and registers again, which gives it a new ChuweyDesk ID.
//! - 401 on heartbeat: the stored token is discarded and registration runs again.
//! - The token is rotated when it has fewer than 14 days left.

pub mod api;
pub mod credentials;
pub mod realtime;

use std::{path::PathBuf, sync::Arc, time::Duration};

use chrono::Utc;
use serde::Serialize;
use tokio::sync::{Notify, watch};
use url::Url;

use self::{
    api::{ApiError, RegisterOutcome, RegisterRequest, ServerApi},
    credentials::{CredentialStore, StoredCredential},
};
use crate::identity::{self, LocalIdentity};

/// Development default: the backend served by Laravel Herd (see DEVELOPMENT.md).
const DEV_SERVER_URL: &str = "https://chuweydesk-api.test";
const ROTATE_WHEN_DAYS_LEFT: i64 = 14;
const MAX_BACKOFF: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ServerStatus {
    Unconfigured,
    Connecting,
    Online,
    Offline,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ServerState {
    pub status: ServerStatus,
    /// Public ChuweyDesk ID, once registered.
    pub device_id: Option<String>,
    pub server_url: Option<String>,
    /// Human-readable reason when offline.
    pub message: Option<String>,
}

impl ServerState {
    pub fn unconfigured() -> Self {
        Self { status: ServerStatus::Unconfigured, device_id: None, server_url: None, message: None }
    }
}

/// What the server should know about this device, read fresh each time.
#[derive(Debug, Clone)]
pub struct DeviceProfile {
    pub device_name: String,
    pub platform: String,
    pub platform_version: String,
}

pub type ProfileFn = Arc<dyn Fn() -> DeviceProfile + Send + Sync>;

/// Resolves the server URL: `CHUWEYDESK_SERVER_URL` at runtime, else the value baked in
/// at build time, else (debug builds only) the local Herd site.
pub fn configured_server_url() -> Option<Url> {
    let raw = std::env::var("CHUWEYDESK_SERVER_URL")
        .ok()
        .or_else(|| option_env!("CHUWEYDESK_SERVER_URL").map(String::from))
        .or_else(|| cfg!(debug_assertions).then(|| DEV_SERVER_URL.to_string()))?;
    match parse_server_url(&raw) {
        Ok(u) => Some(u),
        Err(e) => {
            tracing::error!("invalid server URL: {e}");
            None
        }
    }
}

/// Validates the server origin and returns the API base (`…/api/v1/`). Plain HTTP is
/// allowed only for loopback addresses, so tokens never cross a network unencrypted.
pub fn parse_server_url(raw: &str) -> Result<Url, String> {
    let url = Url::parse(raw.trim()).map_err(|e| e.to_string())?;
    let loopback = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    match url.scheme() {
        "https" => {}
        "http" if loopback => {}
        "http" => return Err("plain http is only allowed for localhost; use https".into()),
        other => return Err(format!("unsupported scheme {other}")),
    }
    if url.query().is_some() || url.fragment().is_some() || !url.username().is_empty() {
        return Err("the server URL must not contain credentials, a query or a fragment".into());
    }
    let mut base = url.clone();
    let path = base.path().trim_end_matches('/').to_string();
    base.set_path(&format!("{path}/api/v1/"));
    Ok(base)
}

/// Exponential backoff with jitter: 2s, 4s, 8s … capped at 60s.
pub fn backoff(attempt: u32, jitter_source: u8) -> Duration {
    let base = Duration::from_secs(2u64.saturating_pow(attempt.min(6) + 1)).min(MAX_BACKOFF);
    let jitter = Duration::from_millis(u64::from(jitter_source) * 1000 / 255); // 0–1s
    base + jitter
}

pub struct Registrar<A: ServerApi, C: CredentialStore> {
    api: A,
    creds: C,
    data_dir: PathBuf,
    identity: LocalIdentity,
    profile: ProfileFn,
    state: watch::Sender<ServerState>,
    credential: Option<StoredCredential>,
    /// Current usable token, shared with the realtime client and connection manager.
    token_tx: watch::Sender<Option<String>>,
}

impl<A: ServerApi, C: CredentialStore> Registrar<A, C> {
    pub fn new(
        api: A,
        creds: C,
        data_dir: PathBuf,
        identity: LocalIdentity,
        profile: ProfileFn,
        state: watch::Sender<ServerState>,
    ) -> Self {
        let (token_tx, _) = watch::channel(None);
        Self { api, creds, data_dir, identity, profile, state, credential: None, token_tx }
    }

    /// Receives the token whenever it is issued, rotated or discarded.
    pub fn tokens(&self) -> watch::Receiver<Option<String>> {
        self.token_tx.subscribe()
    }

    fn set_credential(&mut self, credential: Option<StoredCredential>) {
        self.token_tx.send_replace(credential.as_ref().map(|c| c.token.clone()));
        self.credential = credential;
    }

    fn account(&self) -> String {
        self.identity.device_uuid.to_string()
    }

    fn request(&self) -> RegisterRequest {
        let p = (self.profile)();
        RegisterRequest {
            device_uuid: self.account(),
            device_name: p.device_name,
            platform: p.platform,
            platform_version: p.platform_version,
            application_version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }

    fn set_status(&self, status: ServerStatus, message: Option<String>) {
        self.state.send_modify(|s| {
            s.status = status;
            s.message = message;
        });
    }

    fn set_device_id(&self, id: String) {
        self.state.send_modify(|s| s.device_id = Some(id));
    }

    fn store(&mut self, token: api::IssuedToken) {
        let credential = StoredCredential { token: token.value, expires_at: token.expires_at };
        if let Err(e) = self.creds.save(&self.account(), &credential) {
            // Keep working for this run; the next start will register as a new device.
            tracing::error!("could not save device credential: {e}");
        }
        self.set_credential(Some(credential));
    }

    /// Registers (or re-registers) this device. On success `credential` is set.
    pub async fn ensure_registered(&mut self) -> Result<(), ApiError> {
        let stored = self.creds.load(&self.account()).unwrap_or_else(|e| {
            tracing::error!("could not read device credential: {e}");
            None
        });

        let outcome = self.api.register(&self.request(), stored.as_ref().map(|c| c.token.as_str())).await?;
        match outcome {
            RegisterOutcome::Created { device, token } => {
                tracing::info!("registered as a new device");
                self.store(token);
                self.set_device_id(device.device_id);
            }
            RegisterOutcome::Updated { device } => {
                self.set_credential(stored);
                self.set_device_id(device.device_id);
            }
            RegisterOutcome::Conflict => {
                tracing::warn!("server does not accept this device's credential; starting a new identity");
                let _ = self.creds.clear(&self.account());
                self.set_credential(None);
                self.identity = identity::reset(&self.data_dir)
                    .map_err(|e| ApiError::InvalidResponse(format!("could not reset identity: {e}")))?;
                match self.api.register(&self.request(), None).await? {
                    RegisterOutcome::Created { device, token } => {
                        self.store(token);
                        self.set_device_id(device.device_id);
                    }
                    _ => return Err(ApiError::InvalidResponse("registration conflict for a brand-new identity".into())),
                }
            }
        }
        Ok(())
    }

    /// One heartbeat. Clears the credential on 401 so the next call re-registers.
    pub async fn heartbeat(&mut self) -> Result<Duration, ApiError> {
        let token = self.credential.as_ref().map(|c| c.token.clone()).ok_or(ApiError::Unauthorized)?;
        match self.api.heartbeat(&token).await {
            Err(ApiError::Unauthorized) => {
                tracing::warn!("device token rejected; re-registering");
                let _ = self.creds.clear(&self.account());
                self.set_credential(None);
                Err(ApiError::Unauthorized)
            }
            other => other,
        }
    }

    /// Rotates the token when it is close to expiry. Failures are retried next time.
    pub async fn rotate_if_due(&mut self) {
        let Some(current) = self.credential.clone() else { return };
        if current.expires_at - Utc::now() > chrono::Duration::days(ROTATE_WHEN_DAYS_LEFT) {
            return;
        }
        match self.api.rotate_token(&current.token).await {
            Ok(token) => {
                tracing::info!("device token rotated");
                self.store(token);
            }
            Err(e) => tracing::warn!("token rotation failed: {e}"),
        }
    }

    /// Sends the current device name to the server.
    pub async fn push_name(&mut self) {
        let Some(c) = self.credential.clone() else { return };
        let name = (self.profile)().device_name;
        if let Err(e) = self.api.update_name(&c.token, &name).await {
            tracing::warn!("could not update device name on server: {e}");
        }
    }

    /// Runs until the process exits. `name_changed` wakes it to push a new device name.
    pub async fn run(mut self, name_changed: Arc<Notify>) {
        let mut attempt: u32 = 0;
        self.set_status(ServerStatus::Connecting, None);
        loop {
            if self.credential.is_none() {
                if let Err(e) = self.ensure_registered().await {
                    self.fail(&e, &mut attempt).await;
                    continue;
                }
            }
            match self.heartbeat().await {
                Ok(interval) => {
                    attempt = 0;
                    self.set_status(ServerStatus::Online, None);
                    self.rotate_if_due().await;
                    tokio::select! {
                        _ = tokio::time::sleep(interval) => {}
                        _ = name_changed.notified() => self.push_name().await,
                    }
                }
                Err(ApiError::Unauthorized) => {}
                Err(e) => self.fail(&e, &mut attempt).await,
            }
        }
    }

    async fn fail(&self, e: &ApiError, attempt: &mut u32) {
        tracing::warn!("server connection problem: {e}");
        self.set_status(ServerStatus::Offline, Some(e.to_string()));
        let wait = match e {
            ApiError::RateLimited { retry_after_secs } => Duration::from_secs(*retry_after_secs),
            _ => backoff(*attempt, uuid::Uuid::new_v4().as_bytes()[0]),
        };
        *attempt = attempt.saturating_add(1);
        tokio::time::sleep(wait).await;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::server::{
        api::{IssuedToken, RemoteDevice},
        credentials::MemoryStore,
    };

    /// Scripted fake of the backend that remembers which UUIDs and tokens it issued.
    #[derive(Default)]
    struct FakeApi {
        devices: Mutex<Vec<(String, String, String)>>, // (uuid, device_id, token)
        reject_heartbeat: Mutex<bool>,
        rotations: Mutex<u32>,
        expires_in_days: i64,
    }

    impl FakeApi {
        fn new() -> Self {
            Self { expires_in_days: 180, ..Default::default() }
        }
        fn issue(&self, uuid: &str) -> RegisterOutcome {
            let mut d = self.devices.lock().unwrap();
            let id = format!("{}", 100_000_001 + d.len());
            let token = format!("cdt_{}", uuid::Uuid::new_v4().simple());
            d.push((uuid.to_string(), id.clone(), token.clone()));
            RegisterOutcome::Created {
                device: RemoteDevice { device_id: id, device_name: "PC".into(), online: false },
                token: IssuedToken { value: token, expires_at: Utc::now() + chrono::Duration::days(self.expires_in_days) },
            }
        }
    }

    impl ServerApi for FakeApi {
        async fn register(&self, req: &RegisterRequest, token: Option<&str>) -> Result<RegisterOutcome, ApiError> {
            let found = self.devices.lock().unwrap().iter().find(|(u, ..)| *u == req.device_uuid).cloned();
            match found {
                None => Ok(self.issue(&req.device_uuid)),
                Some((_, id, t)) if token == Some(t.as_str()) => Ok(RegisterOutcome::Updated {
                    device: RemoteDevice { device_id: id, device_name: req.device_name.clone(), online: true },
                }),
                Some(_) => Ok(RegisterOutcome::Conflict),
            }
        }
        async fn update_name(&self, _: &str, name: &str) -> Result<RemoteDevice, ApiError> {
            Ok(RemoteDevice { device_id: "1".into(), device_name: name.into(), online: true })
        }
        async fn heartbeat(&self, token: &str) -> Result<Duration, ApiError> {
            let known = self.devices.lock().unwrap().iter().any(|(.., t)| t == token);
            if *self.reject_heartbeat.lock().unwrap() || !known {
                return Err(ApiError::Unauthorized);
            }
            Ok(Duration::from_secs(30))
        }
        async fn rotate_token(&self, token: &str) -> Result<IssuedToken, ApiError> {
            *self.rotations.lock().unwrap() += 1;
            let mut d = self.devices.lock().unwrap();
            let entry = d.iter_mut().find(|(.., t)| t == token).ok_or(ApiError::Unauthorized)?;
            entry.2 = format!("cdt_{}", uuid::Uuid::new_v4().simple());
            Ok(IssuedToken { value: entry.2.clone(), expires_at: Utc::now() + chrono::Duration::days(180) })
        }
    }

    fn profile() -> ProfileFn {
        Arc::new(|| DeviceProfile {
            device_name: "PC".into(),
            platform: "windows".into(),
            platform_version: "10.0.26100".into(),
        })
    }

    fn registrar(api: FakeApi, creds: MemoryStore, dir: &std::path::Path) -> (Registrar<FakeApi, MemoryStore>, watch::Receiver<ServerState>) {
        let (tx, rx) = watch::channel(ServerState::unconfigured());
        let identity = identity::load_or_create(dir).unwrap();
        (Registrar::new(api, creds, dir.to_path_buf(), identity, profile(), tx), rx)
    }

    #[tokio::test]
    async fn first_start_registers_and_stores_token() {
        let dir = tempfile::tempdir().unwrap();
        let (mut r, rx) = registrar(FakeApi::new(), MemoryStore::default(), dir.path());
        r.ensure_registered().await.unwrap();
        assert_eq!(rx.borrow().device_id.as_deref(), Some("100000001"));
        assert!(r.creds.load(&r.account()).unwrap().is_some());
        assert!(r.heartbeat().await.is_ok());
    }

    #[tokio::test]
    async fn restart_keeps_the_same_id() {
        let dir = tempfile::tempdir().unwrap();
        let (mut first, rx1) = registrar(FakeApi::new(), MemoryStore::default(), dir.path());
        first.ensure_registered().await.unwrap();
        let id = rx1.borrow().device_id.clone();

        // "Restart": same data dir, same credential store, same server.
        let (tx, rx2) = watch::channel(ServerState::unconfigured());
        let mut second = Registrar::new(first.api, first.creds, dir.path().to_path_buf(), identity::load_or_create(dir.path()).unwrap(), profile(), tx);
        second.ensure_registered().await.unwrap();
        assert_eq!(rx2.borrow().device_id, id);
        assert_eq!(second.api.devices.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn lost_credential_starts_a_new_identity() {
        let dir = tempfile::tempdir().unwrap();
        let (mut first, rx) = registrar(FakeApi::new(), MemoryStore::default(), dir.path());
        first.ensure_registered().await.unwrap();
        let old_uuid = first.identity.device_uuid;
        let old_id = rx.borrow().device_id.clone();

        // Credential store wiped (e.g. Windows profile reset), server still knows the UUID.
        let (tx, rx2) = watch::channel(ServerState::unconfigured());
        let mut second = Registrar::new(first.api, MemoryStore::default(), dir.path().to_path_buf(), identity::load_or_create(dir.path()).unwrap(), profile(), tx);
        second.ensure_registered().await.unwrap();

        assert_ne!(second.identity.device_uuid, old_uuid);
        assert_ne!(rx2.borrow().device_id, old_id);
        // The new identity was persisted.
        assert_eq!(identity::load_or_create(dir.path()).unwrap().device_uuid, second.identity.device_uuid);
    }

    #[tokio::test]
    async fn rejected_heartbeat_clears_the_credential() {
        let dir = tempfile::tempdir().unwrap();
        let (mut r, _) = registrar(FakeApi::new(), MemoryStore::default(), dir.path());
        r.ensure_registered().await.unwrap();
        *r.api.reject_heartbeat.lock().unwrap() = true;
        assert_eq!(r.heartbeat().await, Err(ApiError::Unauthorized));
        assert!(r.credential.is_none());
        assert!(r.creds.load(&r.account()).unwrap().is_none());
    }

    #[tokio::test]
    async fn token_is_rotated_only_near_expiry() {
        let dir = tempfile::tempdir().unwrap();
        let (mut r, _) = registrar(FakeApi::new(), MemoryStore::default(), dir.path());
        r.ensure_registered().await.unwrap();
        r.rotate_if_due().await;
        assert_eq!(*r.api.rotations.lock().unwrap(), 0);

        let dir2 = tempfile::tempdir().unwrap();
        let api = FakeApi { expires_in_days: 3, ..FakeApi::new() };
        let (mut r2, _) = registrar(api, MemoryStore::default(), dir2.path());
        r2.ensure_registered().await.unwrap();
        let before = r2.credential.clone().unwrap().token;
        r2.rotate_if_due().await;
        assert_eq!(*r2.api.rotations.lock().unwrap(), 1);
        let after = r2.creds.load(&r2.account()).unwrap().unwrap().token;
        assert_ne!(before, after);
        assert!(r2.heartbeat().await.is_ok(), "new token must work");
    }

    #[test]
    fn server_url_validation() {
        assert_eq!(parse_server_url("https://api.example.com").unwrap().as_str(), "https://api.example.com/api/v1/");
        assert_eq!(parse_server_url("https://example.com/cd/").unwrap().as_str(), "https://example.com/cd/api/v1/");
        assert!(parse_server_url("http://localhost:8000").is_ok());
        assert!(parse_server_url("http://api.example.com").is_err());
        assert!(parse_server_url("ftp://example.com").is_err());
        assert!(parse_server_url("https://user:pw@example.com").is_err());
        assert!(parse_server_url("https://example.com?x=1").is_err());
    }

    #[test]
    fn backoff_grows_and_caps() {
        assert_eq!(backoff(0, 0), Duration::from_secs(2));
        assert_eq!(backoff(1, 0), Duration::from_secs(4));
        assert_eq!(backoff(20, 0), MAX_BACKOFF);
        assert_eq!(backoff(0, 255), Duration::from_secs(3));
    }
}
