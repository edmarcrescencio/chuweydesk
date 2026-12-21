//! Realtime connection to Laravel Reverb (Pusher protocol 7).
//!
//! 1. `GET /api/v1/realtime` gives the WebSocket host, app key and this device's channel.
//! 2. Connect to `ws(s)://host:port/app/{key}?protocol=7…`; the server answers with
//!    `pusher:connection_established` carrying a `socket_id`.
//! 3. `POST /api/v1/broadcasting/auth` signs (socket_id, channel) with the device token.
//! 4. Send `pusher:subscribe` with that signature; `pusher_internal:subscription_succeeded`
//!    confirms it.
//! 5. Events on the channel are forwarded; `pusher:ping` is answered, and the client
//!    pings when the line is quiet. Any failure reconnects with backoff, and a new token
//!    (rotation, re-registration) forces a fresh connection.
//!
//! The socket only receives: clients never send events to each other (Reverb is
//! configured with `accept_client_events_from=none`).

use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::{mpsc, watch};
use tokio_tungstenite::tungstenite::Message;
use url::Url;

use super::{
    api::{HttpApi, RealtimeConfig},
    backoff,
};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const PONG_TIMEOUT: Duration = Duration::from_secs(30);
const TICK: Duration = Duration::from_secs(5);

/// What the realtime client reports to the rest of the app.
#[derive(Debug, Clone, PartialEq)]
pub enum RealtimeMsg {
    /// Subscribed to this device's channel: events from now on will arrive. Anything
    /// that happened while disconnected must be re-read from the API.
    Subscribed,
    /// The socket dropped; reconnecting.
    Lost,
    Event { event: String, data: Value },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Frame {
    Established { socket_id: String, activity_timeout: u64 },
    SubscriptionSucceeded { channel: String },
    Ping,
    Pong,
    Error { code: Option<i64>, message: String },
    ChannelEvent { channel: String, event: String, data: Value },
    Other,
}

#[derive(Deserialize)]
struct RawFrame {
    event: String,
    #[serde(default)]
    channel: Option<String>,
    #[serde(default)]
    data: Value,
}

/// Pusher sends `data` as a JSON-encoded string; decode it when it is one.
fn decode_data(data: Value) -> Value {
    match data {
        Value::String(s) => serde_json::from_str(&s).unwrap_or(Value::String(s)),
        other => other,
    }
}

pub fn parse_frame(text: &str) -> Option<Frame> {
    let raw: RawFrame = serde_json::from_str(text).ok()?;
    let data = decode_data(raw.data);
    Some(match raw.event.as_str() {
        "pusher:connection_established" => Frame::Established {
            socket_id: data.get("socket_id")?.as_str()?.to_string(),
            activity_timeout: data.get("activity_timeout").and_then(Value::as_u64).unwrap_or(30),
        },
        "pusher_internal:subscription_succeeded" => Frame::SubscriptionSucceeded { channel: raw.channel? },
        "pusher:ping" => Frame::Ping,
        "pusher:pong" => Frame::Pong,
        "pusher:error" => Frame::Error {
            code: data.get("code").and_then(Value::as_i64),
            message: data.get("message").and_then(Value::as_str).unwrap_or("unknown").to_string(),
        },
        e if e.starts_with("pusher") => Frame::Other,
        _ => Frame::ChannelEvent { channel: raw.channel?, event: raw.event, data },
    })
}

/// Builds the socket URL. Unencrypted `ws` is accepted only for loopback hosts.
pub fn socket_url(cfg: &RealtimeConfig) -> Result<Url, String> {
    let loopback = matches!(cfg.host.as_str(), "localhost" | "127.0.0.1" | "::1" | "[::1]");
    match cfg.scheme.as_str() {
        "wss" => {}
        "ws" if loopback => {}
        "ws" => return Err("refusing unencrypted WebSocket to a non-local host".into()),
        other => return Err(format!("unsupported WebSocket scheme {other}")),
    }
    if cfg.key.is_empty() || !cfg.key.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err("invalid realtime app key".into());
    }
    let mut url = Url::parse(&format!("{}://{}:{}/app/{}", cfg.scheme, cfg.host, cfg.port, cfg.key))
        .map_err(|e| e.to_string())?;
    url.query_pairs_mut()
        .append_pair("protocol", "7")
        .append_pair("client", "chuweydesk")
        .append_pair("version", env!("CARGO_PKG_VERSION"));
    Ok(url)
}

/// Runs forever, keeping one subscription to this device's channel alive.
pub async fn run(api: HttpApi, mut tokens: watch::Receiver<Option<String>>, out: mpsc::UnboundedSender<RealtimeMsg>) {
    let mut attempt: u32 = 0;
    loop {
        let token = match tokens.wait_for(Option::is_some).await {
            Ok(t) => t.clone().expect("checked by wait_for"),
            Err(_) => return, // registrar gone: app shutting down
        };
        tokens.mark_unchanged();

        match connect_once(&api, &token, &mut tokens, &out, &mut attempt).await {
            Ok(()) => tracing::info!("realtime: token changed, reconnecting"),
            Err(e) => {
                tracing::warn!("realtime connection problem: {e}");
                let _ = out.send(RealtimeMsg::Lost);
                tokio::time::sleep(backoff(attempt, uuid::Uuid::new_v4().as_bytes()[0])).await;
                attempt = attempt.saturating_add(1);
            }
        }
    }
}

/// One socket lifetime. Returns Ok(()) when the token changed, Err on any failure.
async fn connect_once(
    api: &HttpApi,
    token: &str,
    tokens: &mut watch::Receiver<Option<String>>,
    out: &mpsc::UnboundedSender<RealtimeMsg>,
    attempt: &mut u32,
) -> Result<(), String> {
    let cfg = api.realtime_config(token).await.map_err(|e| e.to_string())?;
    let url = socket_url(&cfg)?;
    let (ws, _) = tokio::time::timeout(CONNECT_TIMEOUT, tokio_tungstenite::connect_async(url.as_str()))
        .await
        .map_err(|_| "timed out connecting to realtime server".to_string())?
        .map_err(|e| format!("realtime connect failed: {e}"))?;
    let (mut tx, mut rx) = ws.split();

    let mut activity_timeout = Duration::from_secs(30);
    let mut last_rx = Instant::now();
    let mut ping_sent: Option<Instant> = None;
    let mut ticker = tokio::time::interval(TICK);

    loop {
        tokio::select! {
            changed = tokens.changed() => {
                let _ = tx.send(Message::Close(None)).await;
                return if changed.is_ok() { Ok(()) } else { Err("token channel closed".into()) };
            }
            _ = ticker.tick() => {
                if let Some(sent) = ping_sent {
                    if sent.elapsed() > PONG_TIMEOUT {
                        return Err("realtime server stopped responding".into());
                    }
                } else if last_rx.elapsed() > activity_timeout {
                    send(&mut tx, json!({ "event": "pusher:ping", "data": {} })).await?;
                    ping_sent = Some(Instant::now());
                }
            }
            msg = rx.next() => {
                let msg = match msg {
                    Some(Ok(m)) => m,
                    Some(Err(e)) => return Err(format!("realtime socket error: {e}")),
                    None => return Err("realtime socket closed".into()),
                };
                last_rx = Instant::now();
                ping_sent = None;
                let text = match msg {
                    Message::Text(t) => t.to_string(),
                    Message::Ping(p) => { tx.send(Message::Pong(p)).await.map_err(|e| e.to_string())?; continue; }
                    Message::Close(_) => return Err("realtime server closed the connection".into()),
                    _ => continue,
                };
                match parse_frame(&text) {
                    Some(Frame::Established { socket_id, activity_timeout: t }) => {
                        activity_timeout = Duration::from_secs(t.clamp(10, 120));
                        let auth = api.channel_auth(token, &socket_id, &cfg.channel).await.map_err(|e| e.to_string())?;
                        send(&mut tx, json!({ "event": "pusher:subscribe", "data": { "auth": auth, "channel": cfg.channel } })).await?;
                    }
                    Some(Frame::SubscriptionSucceeded { channel }) if channel == cfg.channel => {
                        tracing::info!("realtime: subscribed to device channel");
                        *attempt = 0;
                        let _ = out.send(RealtimeMsg::Subscribed);
                    }
                    Some(Frame::Ping) => send(&mut tx, json!({ "event": "pusher:pong", "data": {} })).await?,
                    Some(Frame::Error { code, message }) => return Err(format!("realtime error {code:?}: {message}")),
                    Some(Frame::ChannelEvent { channel, event, data }) if channel == cfg.channel => {
                        tracing::debug!(%event, "realtime event");
                        let _ = out.send(RealtimeMsg::Event { event, data });
                    }
                    _ => {}
                }
            }
        }
    }
}

async fn send<S>(tx: &mut S, value: Value) -> Result<(), String>
where
    S: futures_util::Sink<Message> + Unpin,
    S::Error: std::fmt::Display,
{
    tx.send(Message::Text(value.to_string().into())).await.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(scheme: &str, host: &str) -> RealtimeConfig {
        RealtimeConfig { key: "abc123".into(), host: host.into(), port: 8080, scheme: scheme.into(), channel: "private-device.1".into() }
    }

    #[test]
    fn parses_connection_established_with_string_data() {
        let f = parse_frame(r#"{"event":"pusher:connection_established","data":"{\"socket_id\":\"123.456\",\"activity_timeout\":30}"}"#);
        assert_eq!(f, Some(Frame::Established { socket_id: "123.456".into(), activity_timeout: 30 }));
    }

    #[test]
    fn parses_channel_event_payload() {
        let f = parse_frame(r#"{"event":"connection.requested","channel":"private-device.1","data":"{\"session_id\":\"s1\"}"}"#).unwrap();
        match f {
            Frame::ChannelEvent { channel, event, data } => {
                assert_eq!(channel, "private-device.1");
                assert_eq!(event, "connection.requested");
                assert_eq!(data["session_id"], "s1");
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn parses_protocol_frames() {
        assert_eq!(parse_frame(r#"{"event":"pusher:ping","data":{}}"#), Some(Frame::Ping));
        assert_eq!(
            parse_frame(r#"{"event":"pusher_internal:subscription_succeeded","channel":"private-device.1"}"#),
            Some(Frame::SubscriptionSucceeded { channel: "private-device.1".into() })
        );
        assert_eq!(
            parse_frame(r#"{"event":"pusher:error","data":{"code":4009,"message":"Unauthorized"}}"#),
            Some(Frame::Error { code: Some(4009), message: "Unauthorized".into() })
        );
        assert_eq!(parse_frame("not json"), None);
    }

    #[test]
    fn socket_url_requires_tls_off_localhost() {
        assert!(socket_url(&cfg("ws", "localhost")).unwrap().as_str().starts_with("ws://localhost:8080/app/abc123?protocol=7"));
        assert!(socket_url(&cfg("wss", "rt.example.com")).is_ok());
        assert!(socket_url(&cfg("ws", "rt.example.com")).is_err());
        assert!(socket_url(&cfg("http", "localhost")).is_err());
        let mut bad = cfg("wss", "rt.example.com");
        bad.key = "a/b".into();
        assert!(socket_url(&bad).is_err());
    }
}
