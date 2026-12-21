# Security

This document tracks what is implemented. Items for later phases are marked.

## Principles
- No silent or hidden access: every session needs explicit approval on the controlled
  computer, and a visible banner with a one-click **End session** is shown there for the
  whole session (implemented; screen sharing itself arrives in Phase 4).
- The server and the controlled computer both enforce permissions; neither trusts the
  controlling peer.
- Never log screen content, keystrokes, tokens or credentials.

## Device identity and credentials (Phase 1–2, implemented)
| Concern | Implementation |
|---|---|
| Install identity | Random UUIDv4 in `identity.json`; not derived from hardware, MAC or IP |
| Public ID | 9 random digits from `random_int`; unrelated to the UUID; unique index |
| Token format | `cdt_` + 48 random characters (≈ 285 bits) |
| Token storage, server | SHA-256 hash only (`device_tokens.token_hash`); plaintext shown once |
| Token storage, client | Windows Credential Manager (per user, DPAPI), keyed by the install UUID |
| Token lifetime | 180 days; client rotates with < 14 days left; old token revoked on rotation |
| Takeover protection | Re-registering a known UUID requires that device's own token (409 otherwise) |
| Revocation | Delete device → all tokens revoked; revoked/expired tokens give 401 |
| Transport | Client refuses plain `http` except for loopback; no redirects followed with tokens |
| Logging | `StoredCredential` debug output is redacted; reqwest errors are logged without URLs |

## API hardening (implemented)
- Rate limits: registration 10/min per IP; authenticated calls 120/min per device.
- Validation: device names reject control/format characters (including bidi overrides);
  version strings are restricted to `[0-9A-Za-z.+-]`.
- Mass assignment restricted with `#[Fillable]`; `device_uuid` and `token_hash` hidden
  from serialization.
- API auth failures return JSON 401 (no redirects).
- Audit log (`connection_logs`) for registration, conflicts, updates, deletion and token
  rotation, with IP address.

## WebSocket (implemented: authorization)
- Private channel per device; authorization uses the device token and matches the
  channel to the token's device with `hash_equals`.

## Connection requests (Phase 3, implemented)
- Approval is required for every session; nothing reaches `approved` without the target
  device's own token calling `accept`.
- Requests expire after 60 s (scheduler every 5 s, plus on-access expiry). A late
  `accept` gets `request_expired`.
- State changes run in transactions with the session row locked; the server-side state
  machine (`SessionStatus::canTransitionTo`) refuses invalid or replayed transitions.
  The client's state machine also ignores events that would skip states.
- Only participants can read or act on a session (404 for others — session IDs can't be
  probed); each action is restricted to the right side (403 otherwise).
- The target grants permissions; grants can only narrow what was requested; omitted
  permissions are not granted.
- Abuse limits: 10 requests/min per device, 1 pending request per requester, 3 pending
  per target, 30 lookups/min per device; lookups return only ID, name, platform, online.
- The incoming-request dialog shows the requester's name and ID, defaults to the
  Settings permissions, flashes/raises the window, and Esc declines.
- Reverb client events are disabled; devices can only receive on their own channel.
- Generic 404 bodies (no model class names).

Known limits: the "one pending request per requester" check can race under concurrent
requests from the same device (MySQL gap locks make it unlikely, not impossible); the
3-per-target cap is likewise approximate. Both are abuse limits, not security boundaries.

## Media (Phase 4, implemented)
- WebRTC media is DTLS-SRTP encrypted end to end; DTLS fingerprints travel in SDP over
  the authenticated signaling channel. TURN relays only see ciphertext.
- TURN credentials: per session, HMAC-SHA1 of `expiry:session` with a server-only
  secret, 1 h lifetime; issued only to the two participants of an approved session.
- Signaling: participants only, approved/connected sessions only, offer from the
  controlled computer and answer from the controller, SDP ≤ 20 KB, 300/min.
  Nothing is stored; offer/answer are audited without SDP.
- Capture starts only after the media connection is up and stops on disconnect,
  failure, 30 s without connecting, or 15 s disconnected. The controlled computer shows
  "… is viewing this screen" with End session throughout.
- Capture respects the Windows secure desktop (UAC/lock screen are not captured);
  ChuweyDesk runs as the normal user, never as SYSTEM.
- Dev-only coturn flags (`--allow-loopback-peers`, `--external-ip=127.0.0.1`) are
  documented and must not be used in production. `CHUWEYDESK_FORCE_RELAY` is a debug
  switch only.

## Remote control (Phase 5, implemented)
- Every input event is checked on the controlled computer by `InputGate` against the
  permissions recorded by the server for this session (granted by the person at that
  computer). The viewer cannot change them; without mouse/keyboard permission the
  events are dropped and counted (`denied`).
- Only a closed set of message types is accepted (`mv`, `mb`, `wh`, `k`, `rel`, `disp`);
  anything else — including messages > 512 bytes — is rejected unparsed. There is no
  message that runs commands, opens files or reads the clipboard.
- Coordinates are bounded to the shared monitor; wheel deltas are clamped; at most 600
  events/s are injected; unknown keys are refused.
- Held keys and buttons are released on focus loss, channel close and session end.
- No silent control: the banner on the controlled computer says "… can see and control
  this computer" with End session; the request dialog states which control was asked for
  and lets the person grant less.
- Keystrokes and pointer data are never logged — only counts
  (`injected/denied/rate_limited/invalid`) at session end.
- UIPI/secure desktop boundaries are respected; nothing runs elevated.


## Phase 6 security review (2026-12-20)

Scope: every trust boundary — desktop ↔ backend (REST), backend ↔ Reverb (WebSocket),
peer ↔ peer (WebRTC media + input channel), peer ↔ coturn, webview ↔ Rust (Tauri IPC),
and local storage.

### Fixed in this phase
| # | Finding | Severity | Fix |
|---|---|---|---|
| R1 | Signaling WebSocket ran over plain `ws://` | High (in any non-local deployment) | Reverb serves TLS (`wss://chuweydesk-api.test:8080`, Herd certificate in dev); Laravel → Reverb publishing verifies TLS (`REVERB_CA_BUNDLE` for a private CA, never `verify=false`); the client already refused `ws://` off localhost |
| R2 | An approved session whose media never connected kept its approval indefinitely | Medium | `connections:sweep` ends it after `CHUWEYDESK_CONNECT_TIMEOUT` (120 s) as `media_timeout` |
| R3 | A session whose other device crashed/went offline or was deleted stayed `connected` | Medium | sweep ends it as `network_lost` and notifies the remaining device (which stops capture/input) |
| R4 | No upper bound on session length | Low | `CHUWEYDESK_MAX_SESSION_MINUTES` (default 720), reason `time_limit` |
| R5 | One IP could mint unlimited device IDs (10/min forever) | Medium | additional daily cap per IP (`CHUWEYDESK_RATE_REGISTER_DAILY`, 50) |
| R6 | A viewer could make the host restart capture continuously via monitor switches | Low (DoS on host CPU) | at most one switch per 2 s |
| R7 | The viewer's quality preference was silently dropped by the relay, and an unvalidated field would have been relayed if added | Low (correctness) | `quality`/`max_fps` validated (enum, 5–60) and relayed only with answers |
| R8 | TURN credentials could be used as a generic relay for their 1 h lifetime | Low | coturn `--user-quota=6 --total-quota=200 --max-bps=2500000 --no-multicast-peers` |

### Reviewed, no change needed
- **Authentication:** 285-bit random device tokens, SHA-256 at rest, 180-day expiry with
  rotation; Credential Manager on the client; constant-time not required (lookup by hash).
- **Authorization:** every session action and signal is checked against the
  authenticated device's role; non-participants get 404; IDs are UUIDv4.
- **Replay/out-of-order events:** server and client state machines refuse invalid
  transitions; signals for other sessions are ignored; host only accepts input on the
  DTLS-protected channel of its current session.
- **Input:** closed message set, 512-byte cap, bounded coordinates, 600/s, server-granted
  permissions only, release on end, no keystroke logging.
- **Webview:** strict CSP (no remote scripts), no tokens in the webview, IPC limited to the
  listed commands; capabilities are `core:default` + fullscreen.
- **Privacy:** device lookup reveals only ID, name, platform, online; session history is
  per participant.

### Residual risks / production checklist
- `APP_DEBUG=false`, real TLS certificates, `REVERB_ALLOWED_ORIGINS` as appropriate, and
  drop the dev coturn flags (`--allow-loopback-peers`, `--external-ip=127.0.0.1`).
- Restrict coturn peers to public ranges (`--denied-peer-ip` for RFC 1918 ranges) when it
  runs on a host with private networks attached.
- TURN credentials are not revoked when a session ends early (HMAC scheme has no
  revocation); exposure is bounded by quotas and the 1 h TTL.
- The device name (default: computer name) is visible to anyone who knows the ID; users
  can rename the device in Settings.
- No independent penetration test has been done.

## Unattended access (0.8.0)

Off by default; the owner of a computer turns it on in Settings by setting a password.

| Control | How |
|---|---|
| Password never leaves the computers | The host stores an Argon2id verifier (64 MiB, t=3, 16-byte salt) in Windows Credential Manager, never the password. The viewer's password stays in Rust memory, is used once, then wiped (`Zeroizing`). Requests to the server carry only `mode: unattended`. |
| Challenge–response bound to the encrypted link | See WEBRTC_IMPLEMENTATION.md. The proof covers both DTLS fingerprints, the session ID and a fresh nonce: it can't be replayed, and a server or relay that substitutes certificates can't make one verify. Constant-time comparison. |
| Nothing shared before the proof | No capture, no display list, no input, no `connected` report until it verifies. One try per session; 30 s limit. |
| Brute-force limits | Host: 3 failures in 15 min → unattended refused for 30 min (persisted, survives restarts). Server: refuses unattended requests after 3 failures per viewer–host pair, 10 per host or 10 per viewer in 15 min (`unattended_locked`). Only the host can report `auth_failed`, so a viewer can't lock others out on purpose. |
| Strong passwords | ≥ 12 characters with 3 of 4 character classes, or a 20+ character passphrase; not one repeated character; not containing the device ID. Checked in Rust. |
| Scope | The owner chooses whether unattended sessions may use the mouse and keyboard, and can restrict unattended access to a list of viewer IDs (recommended). |
| Visibility | The host banner (marked *Unattended*, with **End session**) shows for every session, and a Windows notification is shown when an unattended session starts **even if notifications are turned off**. |
| Audit | Server logs `connection.requested` (with mode), `unattended.auth_failed`, `unattended.locked_out`, and `device.updated` when the flag changes. |
| Turning off | Deletes the verifier from Credential Manager and clears the server flag. |

Residual risk: the stored verifier is password-equivalent for this protocol (as with any
challenge–response scheme without a PAKE). It is protected by the user's Windows login;
anyone who can read that user's Credential Manager can already control the session.

## Planned
| Phase | Item |
|---|---|
| 7 | Signed installer and updates, release configuration review |

## Reporting
Report vulnerabilities privately to the maintainers; do not open public issues.
