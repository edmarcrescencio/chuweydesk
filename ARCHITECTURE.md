# ChuweyDesk Architecture

ChuweyDesk is a remote desktop application. Computer A (the **controller**) enters the
ChuweyDesk ID of Computer B (the **host**), B's user approves, and A sees B's live screen
and controls it with mouse and keyboard over an encrypted peer-to-peer connection.

## Components

```
┌───────────────────────── Desktop client (Tauri 2) ─────────────────────────┐
│  React + TypeScript UI (WebView2)                                          │
│    dashboard · settings · incoming-request dialog · session viewer         │
│        │ Tauri commands / events (typed in src/lib/native.ts)             │
│  Rust core (src-tauri/src)                                                 │
│    identity · settings · session state machine · signaling client          │
│    platform/  (traits)  ──►  windows.rs: displays, system info,            │
│                              capture (WGC/DXGI), input (SendInput)         │
│    media/     encoder (Media Foundation H.264) + WebRTC sender             │
└───────┬──────────────────────────────────────────────────┬─────────────────┘
        │ HTTPS REST + WSS signaling                        │ WebRTC (DTLS-SRTP)
┌───────▼───────────────────────────────┐          ┌────────▼──────────┐
│ Backend: Laravel 13 + Reverb           │          │ Coturn STUN/TURN  │
│ devices · tokens · sessions · history  │          │ relay fallback    │
│ MySQL (persistent) · Redis (presence)  │          └───────────────────┘
└────────────────────────────────────────┘
```

| Component | Responsibility | Never does |
|---|---|---|
| **Desktop UI** | Shows state, collects user decisions (connect, accept/reject, permissions), renders the remote video, captures local mouse/keyboard while the viewer is focused. | Talk to the OS directly; make security decisions. |
| **Rust core** | Owns identity, settings, the session state machine, signaling client, native capture/encode and input injection. Enforces permissions on the host side. | Trust permissions sent by the remote peer. |
| **Laravel backend** | Registers devices and issues their public IDs and credentials; tracks presence; authorizes sessions and their permissions; relays signaling between the two authorized participants; records history and audit events. | Carry screen video or input events. |
| **Reverb** | Authenticated WebSocket channels per device; carries connection and SDP/ICE events. | Accept events from devices that are not participants of the session. |
| **Coturn** | STUN for public address discovery; TURN relay when direct paths fail. Uses short-lived credentials issued by the backend per session. | Store long-lived shared secrets on clients. |

## Repository layout

```
chuweydesk/
├── apps/desktop/            Tauri 2 desktop client
│   ├── src/                 React UI (pages/, components/, state/, lib/)
│   └── src-tauri/src/       Rust core
│       ├── platform/        OS abstraction (mod.rs traits, windows.rs, unsupported.rs)
│       ├── session/         state machine
│       ├── commands/        Tauri command surface
│       ├── identity.rs  settings.rs  logging.rs  error.rs
├── backend/                 Laravel 13 API + Reverb        (Phase 2)
├── infra/                   coturn and deployment config   (Phase 4)
└── *.md                     project documentation
```

## Key decisions

### Device identity (Phase 1)
The client generates a random UUIDv4 on first start (`identity.json` in the app data
folder). It is **not** derived from hardware or network identifiers. At registration the
backend maps it to a public 9-digit ChuweyDesk ID and issues a device token; restarting
re-uses the same UUID, so the ID is stable and independent of IP address.

### Session state machine (Phase 1)
`session/state.rs` defines the 14 states from the spec and an explicit transition table.
Anything not in the table is rejected (e.g. `expired → approved`, `awaiting_approval →
connected`), which protects against late or replayed events. Only `connected` is "live":
capture and input injection are allowed only in that state. The backend keeps its own
authoritative session status; the client machine mirrors it.

### Media and transport (implemented in Phase 4)
- **Host (screen sender): native Rust.** Capture with Windows Graphics Capture (falls back
  to DXGI Desktop Duplication), encode H.264 with the Media Foundation hardware encoder
  (Microsoft's software encoder as fallback), and send over a WebRTC peer connection implemented in
  Rust. Candidate libraries: `webrtc-rs` (pure Rust, no C++ toolchain) or
  `libdatachannel` via `datachannel-rs` (small C++ library with media-track support).
  Full `libwebrtc` is rejected for now: a very heavy build for features we don't need.
- **Controller (viewer): WebView2's built-in WebRTC.** Chromium's `RTCPeerConnection`
  decodes H.264/VP8 with hardware acceleration and renders into a `<video>` element; it
  provides ICE, DTLS-SRTP, congestion control and `getStats()` (fps, RTT, packet loss,
  bitrate, candidate type) for the quality indicator.
- **Input:** controller → host over a WebRTC DataChannel (ordered, reliable), as compact
  messages with coordinates normalized to the chosen display. The host's Rust core checks
  the session's granted permissions before every `SendInput` call.
- Using `getDisplayMedia` on the host was rejected: it needs a picker on every session and
  gives less control over capture and encoding.

Confirmed by a spike: webrtc-rs 0.21 (host) + WebView2 (viewer), capture via DXGI
Desktop Duplication, OpenH264 behind a `VideoEncoder` trait (since 0.8.0: Media
Foundation H.264). Details and the measured
encode cost are in WEBRTC_IMPLEMENTATION.md, WINDOWS_NATIVE_INTEGRATION.md and
TESTING.md.

### Platform abstraction
All OS calls sit behind traits in `platform/mod.rs`. Windows is the only implementation;
`unsupported.rs` lets the crate build elsewhere and reports features as unavailable.
Capture and input traits are added in Phases 4–5 together with their implementations.

## Security model (summary)
- Every interactive session needs explicit approval on the host, unless the host's owner
  turned on **unattended access** (password set on that computer, checked there; see
  SECURITY.md).
- Permissions (view / mouse / keyboard) are chosen by the host user, stored server-side,
  and enforced again by the host's Rust core.
- Device tokens are stored hashed on the server and in Windows Credential Manager on the
  client (Phase 2).
- WebRTC media is encrypted with DTLS-SRTP; API and signaling use HTTPS/WSS.
- A visible indicator is shown on the host for the whole session, with a one-click end.
- Logs never contain screen content, keystrokes or tokens.

See SECURITY.md (Phase 2+) for the full threat model.
