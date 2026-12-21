# Changelog

## 0.8.0 — unattended access, hardware encoding, production server

### Added
- **Unattended access** (opt-in per computer): connect with the other computer's
  password, without anyone there accepting. The password is checked on that computer
  with an Argon2id verifier and a challenge–response bound to the DTLS connection; it is
  never sent to the server. Local and server-side lockouts, optional allow-list of viewer
  IDs, mouse/keyboard scope, *Unattended* banner and an always-on notification.
- Server: `mode` on connection requests, `unattended_enabled` on devices, `access_mode`
  on sessions, `auth_failed` disconnect reason, `unattended_unavailable` /
  `unattended_locked` / `invalid_reason` errors.
- Production deployment: Docker image (FrankenPHP with automatic HTTPS), Compose stack
  with Reverb, scheduler, MySQL, Redis and coturn, secret generator, DEPLOYMENT.md.
- `scripts/build-installer.ps1`: builds the signed installer for a given server address.


### Changed
- Screen video is encoded with Windows Media Foundation: the GPU's hardware H.264 encoder
  when present (Intel Quick Sync on the test PC), otherwise Microsoft's software encoder.
  Isolated benchmark at 1080p: ~9–16 ms per frame vs ~24–50 ms for OpenH264. In a same-PC
  live session the host sent ≈18 fps with Quick Sync (previously OpenH264 was limited to
  ≈18–20 fps by encode cost alone); 30 fps is not yet reached.
- Low-delay VBR rate control capped at the preset bitrate, so an idle screen costs tens of
  kbit/s instead of the full preset.
- OpenH264 is no longer compiled into the app (patent licensing); it remains an opt-in
  `openh264` feature for comparison tests.

## 0.7.0 — Phase 7: product completion (MVP)

### Added
- Branding: app icon (two screens + pointer) for the window, taskbar, installer and favicon.
- Single-instance app (focuses the existing window); test profiles exempt.
- "Start ChuweyDesk when Windows starts" (starts minimized); kept in sync with Windows.
- Windows notifications for incoming requests and ended sessions (setting respected).
- Signed in-app updates: backend update endpoint + `releases:publish`; Settings → Updates
  checks, verifies the signature (anti-downgrade on) and installs passively.
- Per-user NSIS installer with WebView2 bootstrapper; version 0.7.0.

### Changed
- `CHUWEYDESK_FORCE_RELAY` only works in debug builds.
- Updater and autostart are controlled from Rust commands only (no webview permissions).

## 0.6.0 — Phase 6: security and reliability (unreleased)

### Added
- Reverb over TLS (`wss`); verified TLS for Laravel → Reverb (`REVERB_CA_BUNDLE`).
- `connections:sweep` (every minute): ends approved sessions that never connect, active
  sessions with an offline/deleted participant, and sessions past the time limit;
  audit event `session.ended_by_server`; new disconnect reasons `media_timeout`,
  `time_limit`.
- Daily registration cap per IP; monitor-switch rate limit; coturn quotas.
- Host CPU/memory/encode stats sent to the viewer every 2 s and logged.
- Security review (SECURITY.md) and resource measurements (TESTING.md).

### Fixed
- Viewer quality preference was not relayed to the host.
- History could keep showing "Active" after a failed session.

## 0.5.0 — Phase 5: remote control (unreleased)

### Added
- `input` WebRTC data channel from viewer to host; compact message protocol (move,
  button, wheel, key, release-all, monitor switch).
- Host `InputGate`: server-granted permission enforcement, bounds, wheel clamp, 600/s
  rate limit, held-key/button tracking and release; counts only, no keystroke logging.
- `SendInput` injector: absolute virtual-desktop mouse, scan-code keyboard with extended
  keys; full physical key map.
- Viewer input capture over the remote screen (pointer with capture and rAF coalescing,
  wheel, all keys incl. shortcuts, focus-loss release), letterbox-aware coordinate mapping.
- Monitor selection: host announces displays; viewer picker switches the shared monitor.
- Toolbar shows Control / Mouse only / Keyboard only / View only; host banner says
  "can see and control this computer".

### Fixed
- Display list could be missed if it arrived before the viewer's listener was attached.
- Flaky desktop-capture tests (parallel duplication) are now serialised.
- Disabled incremental compilation for dev builds after repeated corrupted artefacts.

## 0.4.0 — Phase 4: real-time screen sharing (unreleased)

### Added
- Backend: WebRTC signaling relay (`POST /connections/{id}/signal`) with fixed
  direction, size limits and its own rate limit; per-session TURN credentials
  (`GET /connections/{id}/ice-servers`, coturn REST scheme); `POST /connections/{id}/connected`
  (sets `started_at`, emits `session.connected`); `SignalEvent`
  (`session.offer/answer/ice_candidate`). 83 feature tests.
- coturn service in `infra/docker-compose.yml`; larger Reverb message limits.
- Desktop host: DXGI Desktop Duplication capture with cursor overlay, BGRA→I420,
  OpenH264 encoder (screen-content mode, keyframe every 2 s, frame skipping for rate
  control), capture thread with back-pressure, native webrtc-rs sender with trickle ICE,
  TURN, DTLS-SRTP, 30 s connect timeout, 15 s disconnect grace, full cleanup.
- Desktop viewer: WebView2 `RTCPeerConnection` answering the host, live `<video>`, fit /
  original size, full screen, session timer, quality indicator (fps, bitrate, RTT, loss,
  direct/relay, resolution); signal replay so a late-mounting viewer never misses the offer.
- Quality presets applied by the host from the viewer's answer.
- "Connect again" on recent connections; per-profile WebView2 data folders;
  `CHUWEYDESK_FORCE_RELAY` debug switch; leftover hosted sessions are ended on startup.

### Fixed
- SDP was trimmed by Laravel's TrimStrings middleware (now excluded).

## 0.3.0 — Phase 3: device communication (unreleased)

### Added
- Backend: device lookup and status, realtime config, connection requests with
  accept/reject/cancel/disconnect, request expiry (scheduled + on access), session
  history, `ConnectionEvent` broadcasts on private device channels, audit events,
  abuse limits, generic API 404s. 73 feature tests.
- Desktop: Reverb (Pusher protocol 7) WebSocket client with auth, keep-alive,
  reconnect/backoff and resync; connection manager driving the session state machine;
  commands for connect/cancel/disconnect/accept/reject/end.
- UI: live connect flow with countdown and cancel, incoming-request dialog over every
  page (permission toggles, Esc declines, window flashes), active-session banners with
  End session / Disconnect, recent connections and full session history.
- `CHUWEYDESK_PROFILE` to run several clients on one PC.

### Changed
- Reverb client events disabled (`REVERB_APP_ACCEPT_CLIENT_EVENTS_FROM=none`).

## 0.2.0 — Phase 2: backend foundation (unreleased)

### Added
- Laravel 13 backend (`backend/`) on MySQL 8.4 and Redis 7.4 (`infra/docker-compose.yml`),
  served by Herd over HTTPS; Laravel Reverb installed for WebSocket signaling.
- Schema for devices, device tokens, presence, connection sessions, permissions and audit
  logs, with indexes, foreign keys and pruning.
- `POST /api/v1/devices/register` with random 9-digit IDs, hashed 180-day device tokens
  and takeover protection; `GET/PATCH/DELETE /devices/me`, heartbeat and token rotation.
- `device` auth guard, rate limiting, audit logging, private `device.{id}` channel
  authorization at `/api/v1/broadcasting/auth`.
- Scheduled `presence:sweep` and `model:prune`.
- Desktop client registers on startup, stores its token in Windows Credential Manager,
  sends heartbeats, retries with backoff, recovers from lost or revoked credentials,
  rotates tokens and pushes device-name changes. Home and sidebar show the real
  ChuweyDesk ID and live online/offline status.
- 44 backend feature tests; client registration logic tested against a fake server.

## 0.1.0 — Phase 1: project foundation (unreleased)

### Added
- Tauri 2 + React 19 + TypeScript + Tailwind v4 desktop client in `apps/desktop`.
- Rust core modules: `platform` (traits + Windows implementation), `identity`,
  `settings`, `session` (state machine), `commands`, `logging`, `error`.
- Windows system information via `RtlGetVersion` and `GetComputerNameExW`; monitor
  enumeration via `EnumDisplayMonitors` / `GetMonitorInfoW`.
- Persistent random device identity (UUIDv4, not hardware-derived).
- Validated, persisted settings: device name, theme, quality preset, frame-rate cap,
  default permissions, notifications.
- Session state machine with the 14 specified states and an explicit transition table.
- Console + daily rotating file logging.
- Desktop shell with Home, Recent Sessions, Devices, Settings and About pages; light and
  dark themes; empty, loading and error states.
- Content Security Policy for the webview; NSIS installer target.
