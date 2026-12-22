//! WebRTC sender on the controlled computer (the "host").
//!
//! Sequence (Workflow 2, steps 10–14):
//! 1. Fetch STUN/TURN servers with short-lived TURN credentials for this session.
//! 2. Create a peer connection with one H.264 video track, create the offer and send it
//!    through the backend (`POST /connections/{id}/signal`).
//! 3. Apply the viewer's answer and trickled ICE candidates as they arrive.
//! 4. When the connection is `connected`: start capture → encode → send, and tell the
//!    backend (`POST /connections/{id}/connected`).
//! 5. On stop, failure, or 15 s of `disconnected`: stop capture, close the connection.
//!
//! Remote control (Phase 5): an ordered `input` data channel is created before the
//! offer. Its messages go through [`InputGate`], which enforces the permissions the
//! person at this computer granted, then to `SendInput`. The viewer can also pick which
//! monitor to share (`disp`); the host sends the list when the channel opens.
//!
//! Media is end-to-end encrypted with DTLS-SRTP (mandatory in WebRTC). When a relay is
//! used, coturn only forwards encrypted packets.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use bytes::Bytes;
use rtc::{
    interceptor::Registry,
    media::Sample,
    media_stream::MediaStreamTrack,
    rtp_transceiver::rtp_sender::{RTCRtpCodec, RTCRtpCodecParameters, RTCRtpCodingParameters, RTCRtpEncodingParameters, RtpCodecKind},
};
use tokio::sync::mpsc;
use webrtc::{
    media_stream::track_local::{TrackLocal, static_sample::TrackLocalStaticSample},
    peer_connection::{
        MediaEngine, PeerConnection, PeerConnectionBuilder, PeerConnectionEventHandler, RTCConfigurationBuilder,
        RTCIceCandidateInit, RTCIceServer, RTCIceTransportPolicy, RTCPeerConnectionIceEvent, RTCPeerConnectionState, RTCSessionDescription,
        register_default_interceptors,
    },
};

use super::{
    input::{InputGate, InputMessage},
    pipeline::{InputWakeup, Pipeline, StreamSettings},
};
use crate::{
    platform::{DisplayInfo, DisplayProvider, NativePlatform},
    server::api::{HttpApi, Permissions, RemoteSession},
};

/// Called once the media connection is up, with the session as the server now reports it.
pub type OnConnected = Box<dyn Fn(RemoteSession) + Send + Sync>;

const H264_FMTP: &str = "level-asymmetry-allowed=1;packetization-mode=1;profile-level-id=42e01f";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
const DISCONNECT_GRACE: Duration = Duration::from_secs(15);
const DISPLAY_SWITCH_INTERVAL: Duration = Duration::from_secs(2);

/// This process's CPU (percent of the whole machine) and memory, sampled over time.
#[derive(Default)]
struct UsageMeter {
    prev: Option<(Instant, u64)>,
    last_cpu: f64,
    last_mem_mb: u64,
}

impl UsageMeter {
    fn sample(&mut self) -> Option<(f64, u64)> {
        #[cfg(windows)]
        {
            let (cpu_100ns, mem) = crate::platform::process_usage()?;
            let now = Instant::now();
            let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
            if let Some((t, prev)) = self.prev {
                let wall_100ns = now.duration_since(t).as_nanos() as f64 / 100.0;
                if wall_100ns > 0.0 {
                    self.last_cpu = ((cpu_100ns.saturating_sub(prev)) as f64 / wall_100ns / cores * 100.0).min(100.0);
                }
            }
            self.prev = Some((now, cpu_100ns));
            self.last_mem_mb = mem / (1024 * 1024);
            Some((self.last_cpu, self.last_mem_mb))
        }
        #[cfg(not(windows))]
        None
    }
}

/// Debug switch: `CHUWEYDESK_FORCE_RELAY=1` makes both peers use only TURN relay
/// candidates, to test the relay path when a direct one exists.
/// Ignored in release builds, so it can't be used to degrade a production install.
pub fn force_relay() -> bool {
    cfg!(debug_assertions) && std::env::var("CHUWEYDESK_FORCE_RELAY").is_ok_and(|v| v == "1")
}

/// Messages from the viewer (via signaling) or the app to a running host session.
#[derive(Debug)]
pub enum HostSignal {
    Answer { sdp: String, settings: StreamSettings },
    Candidate(RTCIceCandidateInit),
    Stop,
}

#[derive(Debug, PartialEq, Eq)]
pub enum HostOutcome {
    /// Ended on request (either side disconnected).
    Stopped,
    /// The media connection could not be established or was lost.
    Failed(String),
    /// Unattended session: the viewer's password proof was wrong or never came.
    AuthFailed,
}

/// Unattended sessions: the viewer must prove the password before anything is shared.
pub struct HostAuth {
    pub verifier: crate::unattended::Verifier,
    /// Set once the proof checked out (the caller clears the failure counter then).
    pub authenticated: Arc<std::sync::atomic::AtomicBool>,
}

enum LocalEvent {
    Candidate(RTCIceCandidateInit),
    State(RTCPeerConnectionState),
    /// The viewer asked to share another monitor.
    SelectDisplay(String),
    /// The viewer muted or unmuted remote system audio.
    AudioMute(bool),
    /// The input channel opened while the viewer still has to authenticate.
    ChannelOpen,
    /// The viewer's answer to the unattended challenge.
    AuthProof(String),
}

struct Handler {
    tx: mpsc::UnboundedSender<LocalEvent>,
}

#[async_trait::async_trait]
impl PeerConnectionEventHandler for Handler {
    async fn on_ice_candidate(&self, event: RTCPeerConnectionIceEvent) {
        match event.candidate.to_json() {
            Ok(init) => {
                let _ = self.tx.send(LocalEvent::Candidate(init));
            }
            Err(e) => tracing::warn!("could not serialise ICE candidate: {e}"),
        }
    }

    async fn on_connection_state_change(&self, state: RTCPeerConnectionState) {
        let _ = self.tx.send(LocalEvent::State(state));
    }
}

fn video_codec() -> RTCRtpCodecParameters {
    RTCRtpCodecParameters {
        rtp_codec: RTCRtpCodec {
            mime_type: rtc::peer_connection::configuration::media_engine::MIME_TYPE_H264.to_owned(),
            clock_rate: 90_000,
            channels: 0,
            sdp_fmtp_line: H264_FMTP.to_owned(),
            rtcp_feedback: vec![],
        },
        payload_type: 102,
    }
}

/// Runs one host session to completion.
#[allow(clippy::too_many_arguments, reason = "one call site; each argument is a distinct piece of session state")]
pub async fn run(
    api: HttpApi,
    token: String,
    session_id: String,
    display_id: Option<String>,
    mut signals: mpsc::UnboundedReceiver<HostSignal>,
    permissions: Permissions,
    on_connected: OnConnected,
    auth: Option<HostAuth>,
) -> HostOutcome {
    match run_inner(&api, &token, &session_id, display_id, &mut signals, permissions, &on_connected, auth).await {
        Ok(outcome) => outcome,
        Err(e) => HostOutcome::Failed(e),
    }
}

#[allow(clippy::too_many_arguments, reason = "mirrors run()")]
async fn run_inner(
    api: &HttpApi,
    token: &str,
    session_id: &str,
    display_id: Option<String>,
    signals: &mut mpsc::UnboundedReceiver<HostSignal>,
    permissions: Permissions,
    on_connected: &OnConnected,
    auth: Option<HostAuth>,
) -> Result<HostOutcome, String> {
    let displays = NativePlatform.displays().map_err(|e| e.to_string())?;
    let mut display = match &display_id {
        Some(id) => displays.iter().find(|d| &d.id == id).cloned(),
        None => displays.iter().find(|d| d.is_primary).cloned(),
    }
    .or_else(|| displays.first().cloned())
    .ok_or("no display to share")?;
    let ice = api.ice_servers(token, session_id).await.map_err(|e| e.to_string())?;
    let ice_servers = ice
        .ice_servers
        .into_iter()
        .map(|s| RTCIceServer {
            urls: s.urls,
            username: s.username.unwrap_or_default(),
            credential: s.credential.unwrap_or_default(),
        })
        .collect();

    let codec = video_codec();
    let mut media_engine = MediaEngine::default();
    media_engine.register_codec(codec.clone(), RtpCodecKind::Video).map_err(|e| e.to_string())?;
    let registry = register_default_interceptors(Registry::new(), &mut media_engine).map_err(|e| e.to_string())?;

    let (local_tx, mut local_rx) = mpsc::unbounded_channel();
    let mut config = RTCConfigurationBuilder::new().with_ice_servers(ice_servers);
    if force_relay() {
        tracing::warn!("CHUWEYDESK_FORCE_RELAY=1: using TURN relay candidates only");
        config = config.with_ice_transport_policy(RTCIceTransportPolicy::Relay);
    }
    // Include loopback in debug builds so a local 127.0.0.1 dev TURN server is reachable;
    // release builds bind only 0.0.0.0:0 to avoid noisy os error 10051 logs against public IPs.
    let udp_addrs = if cfg!(debug_assertions) {
        vec!["0.0.0.0:0", "127.0.0.1:0"]
    } else {
        vec!["0.0.0.0:0"]
    };
    let pc = PeerConnectionBuilder::new()
        .with_configuration(config.build())
        .with_media_engine(media_engine)
        .with_interceptor_registry(registry)
        .with_handler(Arc::new(Handler { tx: local_tx.clone() }))
        .with_udp_addrs(udp_addrs)
        .build()
        .await
        .map_err(|e| format!("peer connection: {e}"))?;

    let ssrc: u32 = u32::from_le_bytes(uuid::Uuid::new_v4().as_bytes()[..4].try_into().expect("4 bytes"));
    let track = Arc::new(
        TrackLocalStaticSample::new(
            Instant::now(),
            MediaStreamTrack::new(
                "chuweydesk-screen".into(),
                "chuweydesk-screen-video".into(),
                "screen".into(),
                RtpCodecKind::Video,
                vec![RTCRtpEncodingParameters {
                    rtp_coding_parameters: RTCRtpCodingParameters { ssrc: Some(ssrc), ..Default::default() },
                    codec: codec.rtp_codec.clone(),
                    ..Default::default()
                }],
            ),
        )
        .map_err(|e| e.to_string())?,
    );
    let sender = pc.add_track(Arc::clone(&track) as Arc<dyn TrackLocal>).await.map_err(|e| e.to_string())?;

    // Remote control channel (reliable, ordered) for discrete events: clicks, keys, wheel, auth.
    let input_channel = pc.create_data_channel("input", None).await.map_err(|e| format!("input channel: {e}"))?;
    // Dedicated unordered/unreliable channel for pointer moves so packet loss never
    // head-of-line blocks clicks, keystrokes, or subsequent cursor updates.
    let mouse_init = rtc::data_channel::RTCDataChannelInit {
        ordered: false,
        max_retransmits: Some(0),
        ..Default::default()
    };
    let mouse_channel = pc.create_data_channel("mouse", Some(mouse_init)).await.map_err(|e| format!("mouse channel: {e}"))?;
    // Unordered/unreliable audio channel for low-latency system audio (music, videos).
    let audio_init = rtc::data_channel::RTCDataChannelInit {
        ordered: false,
        max_retransmits: Some(0),
        ..Default::default()
    };
    let audio_channel = pc.create_data_channel("audio", Some(audio_init)).await.map_err(|e| format!("audio channel: {e}"))?;
    let gate = Arc::new(std::sync::Mutex::new(InputGate::new(permissions, display.clone())));
    let input_wakeup = Arc::new(InputWakeup::default());
    // Unattended sessions start locked: no display list, no input, no capture until the
    // viewer has proved the password.
    let authorized = Arc::new(std::sync::atomic::AtomicBool::new(auth.is_none()));
    let input_task = tokio::spawn(run_input_channel(
        Arc::clone(&input_channel),
        Arc::clone(&gate),
        displays.clone(),
        display.id.clone(),
        local_tx,
        Arc::clone(&authorized),
        Arc::clone(&input_wakeup),
    ));
    let mouse_task = tokio::spawn(run_mouse_channel(
        Arc::clone(&mouse_channel),
        Arc::clone(&gate),
        Arc::clone(&authorized),
    ));
    tracing::info!(mouse = permissions.mouse, keyboard = permissions.keyboard, unattended = auth.is_some(), "host: remote control permissions");

    let offer = pc.create_offer(None).await.map_err(|e| e.to_string())?;
    let offer_sdp = offer.sdp.clone();
    let mut answer_sdp = String::new();
    let mut challenge: Option<crate::unattended::Challenge> = None;
    let mut auth_deadline: Option<Instant> = None;
    let mut peer_connected = false;
    pc.set_local_description(offer.clone()).await.map_err(|e| e.to_string())?;
    api.signal(token, session_id, serde_json::json!({ "type": "offer", "sdp": offer.sdp }))
        .await
        .map_err(|e| format!("sending offer: {e}"))?;
    tracing::info!("host: offer sent");

    let started = Instant::now();
    let mut stream_settings = StreamSettings::for_preset(crate::settings::QualityPreset::Balanced, 30);
    let mut has_remote = false;
    let mut pending: Vec<RTCIceCandidateInit> = Vec::new();
    let mut media: Option<(Pipeline, tokio::task::JoinHandle<()>)> = None;
    #[cfg(windows)]
    let mut audio_session: Option<(crate::platform::audio_windows::AudioCapture, tokio::task::JoinHandle<()>)> = None;
    let mut audio_muted = false;
    let mut disconnected_since: Option<Instant> = None;
    let mut ticker = tokio::time::interval(Duration::from_secs(1));
    let mut last_stats = Instant::now();
    let mut last_switch: Option<Instant> = None;
    let mut usage = UsageMeter::default();
    let mut last_usage_sent = Instant::now();

    let outcome = loop {
        tokio::select! {
            sig = signals.recv() => match sig {
                None | Some(HostSignal::Stop) => break HostOutcome::Stopped,
                Some(HostSignal::Answer { sdp, settings }) => {
                    stream_settings = settings;
                    answer_sdp = sdp.clone();
                    let answer = RTCSessionDescription::answer(sdp).map_err(|e| format!("invalid answer: {e}"))?;
                    pc.set_remote_description(answer).await.map_err(|e| format!("applying answer: {e}"))?;
                    has_remote = true;
                    for c in pending.drain(..) {
                        if let Err(e) = pc.add_ice_candidate(c).await {
                            tracing::debug!("ignoring remote candidate: {e}");
                        }
                    }
                    tracing::info!("host: answer applied");
                }
                Some(HostSignal::Candidate(c)) => {
                    if c.candidate.is_empty() {
                        continue; // end-of-candidates
                    }
                    if has_remote {
                        if let Err(e) = pc.add_ice_candidate(c).await {
                            tracing::debug!("ignoring remote candidate: {e}");
                        }
                    } else if pending.len() < 64 {
                        pending.push(c);
                    }
                }
            },
            ev = local_rx.recv() => match ev {
                Some(LocalEvent::Candidate(init)) => {
                    let (api, token, id) = (api.clone(), token.to_string(), session_id.to_string());
                    tokio::spawn(async move {
                        if let Err(e) = api.signal(&token, &id, serde_json::json!({ "type": "candidate", "candidate": init })).await {
                            tracing::warn!("sending ICE candidate failed: {e}");
                        }
                    });
                }
                Some(LocalEvent::State(state)) => {
                    tracing::info!(%state, "host: peer connection state");
                    match state {
                        RTCPeerConnectionState::Connected => {
                            disconnected_since = None;
                            peer_connected = true;
                            if media.is_none() && authorized.load(std::sync::atomic::Ordering::SeqCst) {
                                media = Some(start_media(&track, &sender, ssrc, Some(display.id.clone()), stream_settings, Arc::clone(&input_wakeup)).await?);
                                #[cfg(windows)]
                                if audio_session.is_none() {
                                    audio_session = Some(start_audio(&audio_channel, audio_muted));
                                }
                                match api.mark_connected(token, session_id).await {
                                    Ok(session) => on_connected(session),
                                    Err(e) => tracing::warn!("could not report connected state: {e}"),
                                }
                            }
                        }
                        RTCPeerConnectionState::Disconnected => disconnected_since = Some(Instant::now()),
                        RTCPeerConnectionState::Failed => break HostOutcome::Failed("media connection failed".into()),
                        RTCPeerConnectionState::Closed => break HostOutcome::Stopped,
                        _ => {}
                    }
                }
                Some(LocalEvent::SelectDisplay(id)) => {
                    // Each switch restarts capture; don't let a viewer thrash it.
                    if last_switch.is_some_and(|t: Instant| t.elapsed() < DISPLAY_SWITCH_INTERVAL) {
                        tracing::debug!("ignoring display switch: too soon after the last one");
                        continue;
                    }
                    last_switch = Some(Instant::now());
                    let Some(next) = displays.iter().find(|d| d.id == id).cloned() else {
                        tracing::warn!("viewer asked for an unknown display");
                        continue;
                    };
                    if next.id != display.id {
                        tracing::info!(display = %next.name, "host: switching shared display");
                        if let Some((mut pipeline, writer)) = media.take() {
                            writer.abort();
                            let _ = tokio::task::spawn_blocking(move || pipeline.stop()).await;
                            media = Some(start_media(&track, &sender, ssrc, Some(next.id.clone()), stream_settings, Arc::clone(&input_wakeup)).await?);
                        }
                        gate.lock().expect("input gate").set_display(next.clone());
                        display = next;
                    }
                    let _ = input_channel.send_text(&serde_json::json!({ "t": "active", "id": display.id }).to_string()).await;
                }
                Some(LocalEvent::AudioMute(muted)) => {
                    audio_muted = muted;
                    #[cfg(windows)]
                    if let Some((cap, _)) = &audio_session {
                        cap.set_muted(muted);
                    }
                }
                Some(LocalEvent::ChannelOpen) => {
                    let Some(a) = auth.as_ref() else { continue };
                    if challenge.is_some() {
                        continue; // one challenge per session
                    }
                    let ch = crate::unattended::Challenge::new(&a.verifier).map_err(|e| e.to_string())?;
                    let msg = serde_json::json!({ "t": "auth_challenge", "salt": ch.salt, "m": ch.m, "t_cost": ch.t, "p": ch.p, "nonce": ch.nonce });
                    input_channel.send_text(&msg.to_string()).await.map_err(|e| format!("sending challenge: {e}"))?;
                    challenge = Some(ch);
                    auth_deadline = Some(Instant::now() + crate::unattended::AUTH_TIMEOUT);
                    tracing::info!("host: unattended challenge sent");
                }
                Some(LocalEvent::AuthProof(proof)) => {
                    let (Some(a), Some(ch)) = (auth.as_ref(), challenge.take()) else {
                        break HostOutcome::AuthFailed; // proof without a challenge, or a second try
                    };
                    let host_fp = crate::unattended::sdp_fingerprint(&offer_sdp).unwrap_or_default();
                    let viewer_fp = crate::unattended::sdp_fingerprint(&answer_sdp).unwrap_or_default();
                    let ok = !host_fp.is_empty()
                        && !viewer_fp.is_empty()
                        && crate::unattended::verify_proof(&a.verifier, &ch, session_id, &host_fp, &viewer_fp, &proof);
                    if !ok {
                        let _ = input_channel.send_text(r#"{"t":"auth_failed"}"#).await;
                        tracing::warn!("host: unattended password proof rejected");
                        break HostOutcome::AuthFailed;
                    }
                    tracing::info!("host: unattended viewer authenticated");
                    a.authenticated.store(true, std::sync::atomic::Ordering::SeqCst);
                    authorized.store(true, std::sync::atomic::Ordering::SeqCst);
                    auth_deadline = None;
                    let _ = input_channel.send_text(r#"{"t":"auth_ok"}"#).await;
                    let _ = input_channel.send_text(&displays_hello(&displays, &display.id)).await;
                    if peer_connected && media.is_none() {
                        media = Some(start_media(&track, &sender, ssrc, Some(display.id.clone()), stream_settings, Arc::clone(&input_wakeup)).await?);
                        #[cfg(windows)]
                        if audio_session.is_none() {
                            audio_session = Some(start_audio(&audio_channel, audio_muted));
                        }
                        match api.mark_connected(token, session_id).await {
                            Ok(session) => on_connected(session),
                            Err(e) => tracing::warn!("could not report connected state: {e}"),
                        }
                    }
                }
                None => break HostOutcome::Failed("peer connection driver stopped".into()),
            },
            _ = ticker.tick() => {
                if auth_deadline.is_some_and(|d| Instant::now() > d) {
                    tracing::warn!("host: no unattended password proof in time");
                    break HostOutcome::AuthFailed;
                }
                if media.is_none() && !peer_connected && started.elapsed() > CONNECT_TIMEOUT {
                    break HostOutcome::Failed("timed out establishing the media connection".into());
                }
                if disconnected_since.is_some_and(|t| t.elapsed() > DISCONNECT_GRACE) {
                    break HostOutcome::Failed("media connection lost".into());
                }
                if let Some((p, _)) = &media {
                    // Resource use, shown in the viewer's toolbar (Workflow 4 quality info).
                    if last_usage_sent.elapsed() >= Duration::from_secs(2) {
                        last_usage_sent = Instant::now();
                        use std::sync::atomic::Ordering::Relaxed;
                        if let Some((cpu, mem_mb)) = usage.sample() {
                            let msg = serde_json::json!({
                                "t": "stats",
                                "cpu": (cpu * 10.0).round() / 10.0,
                                "mem_mb": mem_mb,
                                "encode_ms": f64::from(p.stats.encode_us.load(Relaxed)) / 1000.0,
                            });
                            let _ = input_channel.send_text(&msg.to_string()).await;
                        }
                    }
                    if last_stats.elapsed() > Duration::from_secs(10) {
                        last_stats = Instant::now();
                        use std::sync::atomic::Ordering::Relaxed;
                        tracing::info!(
                            frames = p.stats.frames.load(Relaxed),
                            kbytes = p.stats.bytes.load(Relaxed) / 1024,
                            encode_ms = f64::from(p.stats.encode_us.load(Relaxed)) / 1000.0,
                            width = p.stats.width.load(Relaxed),
                            height = p.stats.height.load(Relaxed),
                            cpu_percent = usage.last_cpu,
                            mem_mb = usage.last_mem_mb,
                            "host: streaming"
                        );
                    }
                }
            }
        }
    };

    // Workflow 5: stop input first (release anything held), then capture, then close.
    input_task.abort();
    mouse_task.abort();
    release_held_input(&gate);
    let stats = gate.lock().expect("input gate").stats;
    tracing::info!(injected = stats.injected, denied = stats.denied, rate_limited = stats.rate_limited, invalid = stats.invalid, "host: input summary");
    if let Some((mut pipeline, writer)) = media {
        writer.abort(); // drops the frame receiver, unblocking the capture thread
        let _ = tokio::task::spawn_blocking(move || pipeline.stop()).await;
    }
    #[cfg(windows)]
    if let Some((mut cap, writer)) = audio_session {
        writer.abort();
        let _ = tokio::task::spawn_blocking(move || cap.stop()).await;
    }
    let _ = pc.close().await;
    tracing::info!(?outcome, "host session ended");
    Ok(outcome)
}

/// Starts the capture thread and the task that writes its frames into the track.
async fn start_media(
    track: &Arc<TrackLocalStaticSample>,
    sender: &Arc<dyn webrtc::rtp_transceiver::RtpSender>,
    ssrc: u32,
    display_id: Option<String>,
    settings: StreamSettings,
    wakeup: Arc<InputWakeup>,
) -> Result<(Pipeline, tokio::task::JoinHandle<()>), String> {
    let payload_type = sender
        .get_parameters()
        .await
        .map_err(|e| e.to_string())?
        .rtp_parameters
        .codecs
        .first()
        .map(|c| c.payload_type)
        .ok_or("no negotiated video codec")?;

    // Single-slot channel keeps at most 1 encoded frame in flight for minimum latency.
    let (tx, mut rx) = mpsc::channel(1);
    let pipeline = Pipeline::start_with_wakeup(display_id, settings, tx, wakeup);
    let track = Arc::clone(track);
    let writer = tokio::spawn(async move {
        while let Some(frame) = rx.recv().await {
            let sample = Sample { data: Bytes::from(frame.data), duration: frame.duration, ..Sample::new(Instant::now()) };
            if let Err(e) = track.sample_writer(ssrc, payload_type).write_sample(&sample).await {
                tracing::warn!("writing video sample failed: {e}");
            }
        }
    });
    tracing::info!(fps = settings.fps, "host: media started");
    Ok((pipeline, writer))
}

#[cfg(windows)]
fn start_audio(
    channel: &Arc<dyn webrtc::data_channel::DataChannel>,
    initial_muted: bool,
) -> (crate::platform::audio_windows::AudioCapture, tokio::task::JoinHandle<()>) {
    let (tx, mut rx) = mpsc::channel::<Vec<u8>>(8);
    let capture = crate::platform::audio_windows::AudioCapture::start(tx);
    capture.set_muted(initial_muted);
    let dc = Arc::clone(channel);
    let writer = tokio::spawn(async move {
        while let Some(pkt) = rx.recv().await {
            if let Err(e) = dc.send(bytes::BytesMut::from(pkt.as_slice())).await {
                tracing::debug!("sending audio packet failed: {e}");
            }
        }
    });
    (capture, writer)
}

fn release_held_input(gate: &std::sync::Mutex<InputGate>) {
    #[cfg(windows)]
    {
        let mut injector = crate::platform::input_windows::WindowsInjector::default();
        gate.lock().expect("input gate").release_all(&mut injector);
    }
}

/// The monitor list sent to the viewer once it may see the screen.
fn displays_hello(displays: &[DisplayInfo], active: &str) -> String {
    let list: Vec<_> = displays
        .iter()
        .map(|d| serde_json::json!({ "id": d.id, "name": d.name, "width": d.width, "height": d.height, "primary": d.is_primary }))
        .collect();
    serde_json::json!({ "t": "displays", "displays": list, "active": active }).to_string()
}

/// Reads the `input` data channel: announces displays, applies input through the gate.
/// While `authorized` is false (unattended, before the password proof) it forwards only
/// the proof and drops everything else.
async fn run_input_channel(
    channel: Arc<dyn webrtc::data_channel::DataChannel>,
    gate: Arc<std::sync::Mutex<InputGate>>,
    displays: Vec<DisplayInfo>,
    active: String,
    local_tx: mpsc::UnboundedSender<LocalEvent>,
    authorized: Arc<std::sync::atomic::AtomicBool>,
    input_wakeup: Arc<InputWakeup>,
) {
    use webrtc::data_channel::DataChannelEvent;
    #[cfg(windows)]
    let mut injector = crate::platform::input_windows::WindowsInjector::default();

    while let Some(event) = channel.poll().await {
        match event {
            DataChannelEvent::OnOpen => {
                tracing::info!("host: input channel open");
                if !authorized.load(std::sync::atomic::Ordering::SeqCst) {
                    let _ = local_tx.send(LocalEvent::ChannelOpen);
                    continue;
                }
                if let Err(e) = channel.send_text(&displays_hello(&displays, &active)).await {
                    tracing::warn!("could not send display list: {e}");
                }
            }
            DataChannelEvent::OnMessage(msg) => {
                // Small, bounded messages only; anything else is ignored unread.
                if msg.data.len() > 512 {
                    continue;
                }
                if !authorized.load(std::sync::atomic::Ordering::SeqCst) {
                    #[derive(serde::Deserialize)]
                    struct Auth {
                        t: String,
                        proof: String,
                    }
                    if let Ok(a) = serde_json::from_slice::<Auth>(&msg.data) {
                        if a.t == "auth" {
                            let _ = local_tx.send(LocalEvent::AuthProof(a.proof));
                        }
                    }
                    continue; // nothing else is accepted before the proof
                }
                let Ok(parsed) = serde_json::from_slice::<InputMessage>(&msg.data) else {
                    gate.lock().expect("input gate").stats.invalid += 1;
                    continue;
                };
                if let InputMessage::SelectDisplay { id } = parsed {
                    let _ = local_tx.send(LocalEvent::SelectDisplay(id));
                    continue;
                }
                if let InputMessage::AudioMute { muted } = parsed {
                    let _ = local_tx.send(LocalEvent::AudioMute(muted));
                    continue;
                }
                let wake = matches!(parsed, InputMessage::Button { .. } | InputMessage::Key { .. } | InputMessage::Wheel { .. });
                #[cfg(windows)]
                gate.lock().expect("input gate").apply(&parsed, &mut injector);
                if wake {
                    input_wakeup.notify();
                }
            }
            DataChannelEvent::OnClose => {
                #[cfg(windows)]
                gate.lock().expect("input gate").release_all(&mut injector);
                tracing::info!("host: input channel closed");
                break;
            }
            _ => {}
        }
    }
}

/// Reads the unordered/unreliable `mouse` data channel for zero-stall pointer moves.
/// Accepts compact 4-byte big-endian `[x_hi, x_lo, y_hi, y_lo]` packets (no JSON overhead).
async fn run_mouse_channel(
    channel: Arc<dyn webrtc::data_channel::DataChannel>,
    gate: Arc<std::sync::Mutex<InputGate>>,
    authorized: Arc<std::sync::atomic::AtomicBool>,
) {
    use webrtc::data_channel::DataChannelEvent;
    #[cfg(windows)]
    let mut injector = crate::platform::input_windows::WindowsInjector::default();

    while let Some(event) = channel.poll().await {
        match event {
            DataChannelEvent::OnMessage(msg) => {
                if !authorized.load(std::sync::atomic::Ordering::SeqCst) {
                    continue;
                }
                if msg.data.len() == 4 {
                    let x = u16::from_be_bytes([msg.data[0], msg.data[1]]);
                    let y = u16::from_be_bytes([msg.data[2], msg.data[3]]);
                    #[cfg(windows)]
                    gate.lock().expect("input gate").apply(&InputMessage::Move { x, y }, &mut injector);
                }
            }
            DataChannelEvent::OnClose => break,
            _ => {}
        }
    }
}
