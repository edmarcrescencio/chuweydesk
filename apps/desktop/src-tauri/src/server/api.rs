//! HTTP client for the ChuweyDesk backend REST API (`/api/v1`).
//!
//! The [`ServerApi`] trait lets the registration logic be tested against a fake.

use std::{future::Future, time::Duration};

use chrono::{DateTime, Utc};
use reqwest::{RequestBuilder, Response, StatusCode};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use url::Url;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct RegisterRequest {
    pub device_uuid: String,
    pub device_name: String,
    pub platform: String,
    pub platform_version: String,
    pub application_version: String,
}

/// This device as the server sees it.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct RemoteDevice {
    pub device_id: String,
    pub device_name: String,
    pub online: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct IssuedToken {
    pub value: String,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegisterOutcome {
    /// New device: the token must be stored now; it is never shown again.
    Created { device: RemoteDevice, token: IssuedToken },
    /// Existing device re-registered with its own token.
    Updated { device: RemoteDevice },
    /// The UUID belongs to a device this client can't prove it owns.
    Conflict,
}

#[derive(Debug, Clone, thiserror::Error, PartialEq, Eq)]
pub enum ApiError {
    #[error("Cannot reach the ChuweyDesk server: {0}")]
    Network(String),
    #[error("The server rejected this device's credentials")]
    Unauthorized,
    #[error("Too many requests; retry in {retry_after_secs}s")]
    RateLimited { retry_after_secs: u64 },
    /// `code` is the server's machine-readable error (e.g. `device_offline`), if any.
    #[error("Server error {status}: {message}")]
    Server { status: u16, code: Option<String>, message: String },
    #[error("Unexpected server response: {0}")]
    InvalidResponse(String),
}

impl ApiError {
    /// Text suitable for showing to the user.
    pub fn user_message(&self) -> String {
        match self {
            ApiError::Server { message, .. } => message.clone(),
            other => other.to_string(),
        }
    }

    pub fn code(&self) -> Option<&str> {
        match self {
            ApiError::Server { code, .. } => code.as_deref(),
            ApiError::Unauthorized => Some("unauthorized"),
            ApiError::Network(_) => Some("network"),
            ApiError::RateLimited { .. } => Some("rate_limited"),
            ApiError::InvalidResponse(_) => Some("invalid_response"),
        }
    }

    /// Transient errors are retried with backoff; the others need a different action.
    pub fn is_transient(&self) -> bool {
        match self {
            ApiError::Network(_) | ApiError::RateLimited { .. } => true,
            ApiError::Server { status, .. } => *status >= 500,
            _ => false,
        }
    }
}

pub trait ServerApi: Send + Sync + 'static {
    fn register(
        &self,
        req: &RegisterRequest,
        token: Option<&str>,
    ) -> impl Future<Output = Result<RegisterOutcome, ApiError>> + Send;

    fn update_name(
        &self,
        token: &str,
        name: &str,
    ) -> impl Future<Output = Result<RemoteDevice, ApiError>> + Send;

    /// Returns the server's requested interval until the next heartbeat.
    fn heartbeat(&self, token: &str) -> impl Future<Output = Result<Duration, ApiError>> + Send;

    fn rotate_token(&self, token: &str) -> impl Future<Output = Result<IssuedToken, ApiError>> + Send;
}

#[derive(Deserialize)]
struct Data<T> {
    data: T,
}

#[derive(Deserialize)]
struct CreatedBody {
    data: RemoteDevice,
    token: IssuedToken,
}

#[derive(Deserialize)]
struct TokenBody {
    token: IssuedToken,
}

#[derive(Deserialize)]
struct HeartbeatBody {
    next_heartbeat_in: u64,
}

#[derive(Deserialize)]
struct ErrorBody {
    message: Option<String>,
    code: Option<String>,
}

#[derive(Clone)]
pub struct HttpApi {
    base: Url,
    http: reqwest::Client,
}

impl HttpApi {
    pub fn new(base: Url) -> Result<Self, ApiError> {
        let http = reqwest::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .user_agent(concat!("ChuweyDesk/", env!("CARGO_PKG_VERSION")))
            // Tokens are sent as bearer headers; never follow redirects that could leak them.
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| ApiError::Network(e.to_string()))?;
        Ok(Self { base, http })
    }

    fn url(&self, path: &str) -> Url {
        // `base` always ends with a slash (see config::server_url), so join keeps its path.
        self.base.join(path).expect("static API path is a valid URL")
    }

    async fn send(&self, req: RequestBuilder) -> Result<Response, ApiError> {
        req.header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| ApiError::Network(without_url(e)))
    }
}

/// reqwest errors include the URL; strip it so logs stay short and free of query data.
fn without_url(e: reqwest::Error) -> String {
    e.without_url().to_string()
}

async fn json<T: DeserializeOwned>(res: Response) -> Result<T, ApiError> {
    res.json::<T>()
        .await
        .map_err(|e| ApiError::InvalidResponse(without_url(e)))
}

async fn error_for(res: Response) -> ApiError {
    let status = res.status();
    if status == StatusCode::UNAUTHORIZED {
        return ApiError::Unauthorized;
    }
    let retry_after_secs = res
        .headers()
        .get("Retry-After")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(30);
    let body = res.json::<ErrorBody>().await.ok();
    let code = body.as_ref().and_then(|b| b.code.clone());
    // A 429 with an application code (e.g. target_busy) is a business rule, not throttling.
    if status == StatusCode::TOO_MANY_REQUESTS && code.is_none() {
        return ApiError::RateLimited { retry_after_secs };
    }
    let message = body
        .and_then(|b| b.message)
        .unwrap_or_else(|| status.canonical_reason().unwrap_or("error").to_string());
    ApiError::Server { status: status.as_u16(), code, message }
}

impl ServerApi for HttpApi {
    async fn register(
        &self,
        req: &RegisterRequest,
        token: Option<&str>,
    ) -> Result<RegisterOutcome, ApiError> {
        let mut builder = self.http.post(self.url("devices/register")).json(req);
        if let Some(t) = token {
            builder = builder.bearer_auth(t);
        }
        let res = self.send(builder).await?;
        match res.status() {
            StatusCode::CREATED => {
                let body: CreatedBody = json(res).await?;
                Ok(RegisterOutcome::Created { device: body.data, token: body.token })
            }
            StatusCode::OK => Ok(RegisterOutcome::Updated { device: json::<Data<RemoteDevice>>(res).await?.data }),
            StatusCode::CONFLICT => Ok(RegisterOutcome::Conflict),
            _ => Err(error_for(res).await),
        }
    }

    async fn update_name(&self, token: &str, name: &str) -> Result<RemoteDevice, ApiError> {
        let res = self
            .send(
                self.http
                    .patch(self.url("devices/me"))
                    .bearer_auth(token)
                    .json(&serde_json::json!({ "device_name": name })),
            )
            .await?;
        if !res.status().is_success() {
            return Err(error_for(res).await);
        }
        Ok(json::<Data<RemoteDevice>>(res).await?.data)
    }

    async fn heartbeat(&self, token: &str) -> Result<Duration, ApiError> {
        let res = self
            .send(self.http.post(self.url("devices/me/heartbeat")).bearer_auth(token))
            .await?;
        if !res.status().is_success() {
            return Err(error_for(res).await);
        }
        let body: HeartbeatBody = json(res).await?;
        Ok(Duration::from_secs(body.next_heartbeat_in.clamp(5, 300)))
    }

    async fn rotate_token(&self, token: &str) -> Result<IssuedToken, ApiError> {
        let res = self
            .send(self.http.post(self.url("devices/me/token/rotate")).bearer_auth(token))
            .await?;
        if !res.status().is_success() {
            return Err(error_for(res).await);
        }
        Ok(json::<TokenBody>(res).await?.token)
    }
}

// ---------------------------------------------------------------------------------------
// Phase 3: lookup, connection requests, history and realtime configuration.
// ---------------------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct RemoteSessionDevice {
    pub device_id: String,
    pub device_name: String,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Permissions {
    #[serde(default)]
    pub view_screen: bool,
    #[serde(default)]
    pub mouse: bool,
    #[serde(default)]
    pub keyboard: bool,
}

fn attended() -> String {
    "attended".into()
}

/// A connection session as the server reports it to this device.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct RemoteSession {
    pub session_id: String,
    /// Server status: awaiting_approval, approved, connected, disconnected, failed,
    /// rejected, cancelled, expired.
    pub status: String,
    /// `requester` or `target` from this device's point of view.
    pub role: String,
    /// `attended` (a person approves) or `unattended` (password proof, see unattended.rs).
    #[serde(default = "attended")]
    pub access_mode: String,
    pub remote_device: Option<RemoteSessionDevice>,
    pub permissions: Permissions,
    pub requested_at: Option<DateTime<Utc>>,
    pub expires_at: Option<DateTime<Utc>>,
    pub approved_at: Option<DateTime<Utc>>,
    pub started_at: Option<DateTime<Utc>>,
    pub ended_at: Option<DateTime<Utc>>,
    pub duration_seconds: Option<u64>,
    pub disconnect_reason: Option<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct DeviceStatus {
    pub device_id: String,
    pub online: bool,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct RealtimeConfig {
    pub key: String,
    pub host: String,
    pub port: u16,
    pub scheme: String,
    pub channel: String,
}

#[derive(Deserialize)]
struct AuthBody {
    auth: String,
}

impl HttpApi {
    async fn get_json<T: DeserializeOwned>(&self, token: &str, path: &str) -> Result<T, ApiError> {
        let res = self.send(self.http.get(self.url(path)).bearer_auth(token)).await?;
        if !res.status().is_success() {
            return Err(error_for(res).await);
        }
        json(res).await
    }

    async fn post_json<T: DeserializeOwned>(&self, token: &str, path: &str, body: serde_json::Value) -> Result<T, ApiError> {
        let res = self.send(self.http.post(self.url(path)).bearer_auth(token).json(&body)).await?;
        if !res.status().is_success() {
            return Err(error_for(res).await);
        }
        json(res).await
    }

    pub async fn device_status(&self, token: &str, device_id: &str) -> Result<DeviceStatus, ApiError> {
        Ok(self.get_json::<Data<DeviceStatus>>(token, &format!("devices/{device_id}/status")).await?.data)
    }

    /// Tells the server whether this device accepts unattended requests (only the flag).
    pub async fn set_unattended_enabled(&self, token: &str, enabled: bool) -> Result<(), ApiError> {
        let res = self
            .send(self.http.patch(self.url("devices/me")).bearer_auth(token).json(&serde_json::json!({ "unattended_enabled": enabled })))
            .await?;
        if !res.status().is_success() {
            return Err(error_for(res).await);
        }
        Ok(())
    }

    /// `unattended` asks for unattended access; the password is never part of the request.
    pub async fn create_connection(&self, token: &str, target: &str, mouse: bool, keyboard: bool, unattended: bool) -> Result<RemoteSession, ApiError> {
        let body = serde_json::json!({
            "target_device_id": target,
            "permissions": { "mouse": mouse, "keyboard": keyboard },
            "mode": if unattended { "unattended" } else { "attended" },
        });
        Ok(self.post_json::<Data<RemoteSession>>(token, "connections", body).await?.data)
    }

    pub async fn get_connection(&self, token: &str, session_id: &str) -> Result<RemoteSession, ApiError> {
        Ok(self.get_json::<Data<RemoteSession>>(token, &format!("connections/{session_id}")).await?.data)
    }

    pub async fn accept_connection(&self, token: &str, session_id: &str, mouse: bool, keyboard: bool) -> Result<RemoteSession, ApiError> {
        let body = serde_json::json!({ "permissions": { "mouse": mouse, "keyboard": keyboard } });
        Ok(self.post_json::<Data<RemoteSession>>(token, &format!("connections/{session_id}/accept"), body).await?.data)
    }

    /// `action` is one of `reject`, `cancel`, `disconnect`.
    pub async fn session_action(&self, token: &str, session_id: &str, action: &str, body: serde_json::Value) -> Result<RemoteSession, ApiError> {
        debug_assert!(matches!(action, "reject" | "cancel" | "disconnect"));
        Ok(self.post_json::<Data<RemoteSession>>(token, &format!("connections/{session_id}/{action}"), body).await?.data)
    }

    pub async fn history(&self, token: &str, per_page: u32) -> Result<Vec<RemoteSession>, ApiError> {
        Ok(self.get_json::<Data<Vec<RemoteSession>>>(token, &format!("history?per_page={per_page}")).await?.data)
    }

    pub async fn realtime_config(&self, token: &str) -> Result<RealtimeConfig, ApiError> {
        Ok(self.get_json::<Data<RealtimeConfig>>(token, "realtime").await?.data)
    }

    /// Pusher private-channel authorization (`POST /broadcasting/auth`).
    pub async fn channel_auth(&self, token: &str, socket_id: &str, channel: &str) -> Result<String, ApiError> {
        let body = serde_json::json!({ "socket_id": socket_id, "channel_name": channel });
        Ok(self.post_json::<AuthBody>(token, "broadcasting/auth", body).await?.auth)
    }
}

// ---------------------------------------------------------------------------------------
// Phase 4: WebRTC signaling.
// ---------------------------------------------------------------------------------------

/// One STUN/TURN server, in the browser's `RTCIceServer` JSON shape.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct IceServer {
    pub urls: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credential: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct IceServers {
    pub ice_servers: Vec<IceServer>,
    pub expires_at: DateTime<Utc>,
    /// Client-side debug flag (never sent by the server): relay-only ICE.
    #[serde(default)]
    pub force_relay: bool,
}

impl HttpApi {
    pub async fn ice_servers(&self, token: &str, session_id: &str) -> Result<IceServers, ApiError> {
        Ok(self.get_json::<Data<IceServers>>(token, &format!("connections/{session_id}/ice-servers")).await?.data)
    }

    /// Relays an offer/answer (`{"type","sdp"}`) or candidate (`{"type":"candidate","candidate":{…}}`).
    pub async fn signal(&self, token: &str, session_id: &str, body: serde_json::Value) -> Result<(), ApiError> {
        let res = self
            .send(self.http.post(self.url(&format!("connections/{session_id}/signal"))).bearer_auth(token).json(&body))
            .await?;
        if !res.status().is_success() {
            return Err(error_for(res).await);
        }
        Ok(())
    }

    pub async fn mark_connected(&self, token: &str, session_id: &str) -> Result<RemoteSession, ApiError> {
        Ok(self.post_json::<Data<RemoteSession>>(token, &format!("connections/{session_id}/connected"), serde_json::json!({})).await?.data)
    }
}
