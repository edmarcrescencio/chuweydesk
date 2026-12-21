# WebRTC implementation

## Library evaluation (Phase 4 spike)

| Option | Verdict |
|---|---|
| **webrtc-rs `webrtc` 0.21 + `rtc` 0.21** | **Chosen for the host (sender).** Pure Rust, builds with the normal MSVC toolchain, async (tokio), H.264 sample track, trickle ICE, TURN, DTLS-SRTP. The 0.21 line is a rewrite on a sans-I/O core (`rtc`) and is actively released. A throwaway spike built it, produced an H.264 offer and gathered candidates on this PC. |
| libdatachannel via `datachannel` 0.16 | Rejected for now: needs CMake + OpenSSL C++ builds on Windows; no advantage for one video track. |
| Google libwebrtc | Rejected: very heavy build (depot_tools/GN), large binary, features we don't need. |
| WebView2's own `RTCPeerConnection` | **Chosen for the viewer (receiver).** Chromium's stack: hardware H.264 decode, jitter buffer, congestion control, `getStats()`. Not used for the host because capturing via `getDisplayMedia` needs a picker every session and gives no control over encoding. |
| Encoder: Windows Media Foundation H.264 | Hardware MFT where the GPU provides one, else Microsoft's software MFT; Baseline profile for the `42e01f` WebRTC profile. Replaced OpenH264 (licensing and speed); selection and measurements in WINDOWS_NATIVE_INTEGRATION.md and TESTING.md. |

## Roles and flow

```
Controlled computer (target, Rust)              Server                Controller (requester, WebView2)
accept ──────────────────────────────────────► approved
GET ice-servers (STUN + TURN creds)
create PC + H.264 track, createOffer
POST signal {type: offer, sdp} ───────────────► session.offer ──────► setRemoteDescription, createAnswer
                                                                       POST signal {type: answer, sdp,
answer applied ◄──────────────── session.answer ◄─────────────────────   quality, max_fps}
candidates  ◄───────────── session.ice_candidate ─────────────►  candidates   (trickle, both ways)
ICE + DTLS-SRTP handshake ◄══════════════ media (direct or via TURN) ══════════════►
state connected → start capture/encode
POST connected ───────────────────────────────► connected ─ session.connected ►
```

- The controlled computer always offers (it owns the track). The viewer adds a
  `recvonly` video transceiver.
- Signaling goes through authenticated REST calls (`POST /connections/{id}/signal`),
  checked against the session's participants and status, and is relayed on the other
  device's private Reverb channel. Nothing is stored; only `session.offer`/`answer` are
  audited (without SDP).
- A viewer that mounts after the offer arrived replays buffered signals
  (`viewer_pending_signals`), de-duplicated by sequence number.
- Client state machine on the controller: approved → negotiating (offer received) →
  connecting (answer sent) → connected (`connectionState == connected`) ↔ reconnecting.

## Input data channel (Phase 5)

- The host creates an `input` data channel (ordered, reliable) before the offer, so it is
  negotiated with the video in one SDP. The viewer receives it via `ondatachannel` and
  attaches its message handler synchronously (the host sends the monitor list the moment
  the channel opens).
- Viewer → host: input messages (see WINDOWS_NATIVE_INTEGRATION.md) and `disp`
  (monitor switch). Host → viewer: `displays`, `active`.
- Pointer moves are coalesced to one per animation frame; the viewer stops sending if
  the channel's buffer exceeds 256 KB.
- The data channel is DTLS-encrypted like the media.

## Unattended access handshake

For `access_mode = unattended` the host sends **nothing** but a challenge when the
`input` channel opens, and ignores every message except the answer:

1. Host → viewer: `{t:"auth_challenge", salt, m, t_cost, p, nonce}` (Argon2id parameters of
   its stored verifier, 32-byte random nonce).
2. Viewer → host: `{t:"auth", proof}` where
   `proof = HMAC-SHA256(Argon2id(password, salt), "chuweydesk-unattended-v1" ‖ session_id ‖ nonce ‖ host_fp ‖ viewer_fp)`
   (length-prefixed fields). `host_fp`/`viewer_fp` are the DTLS fingerprints from the
   offer and answer SDPs as each side sees them, so a proof made through a
   man-in-the-middle (different certificates) does not verify.
3. Host → viewer: `auth_ok`, then the usual `displays` list; capture starts and the
   session is reported `connected`. Or `auth_failed`, and the host ends the session with
   reason `auth_failed`. One attempt per session; 30 s to answer.

## ICE / NAT traversal

- `GET /connections/{id}/ice-servers` returns STUN and TURN URLs and **per-session
  TURN credentials** (coturn REST API: `username = "<expiry>:<session>"`,
  `credential = base64(HMAC-SHA1(secret, username))`, 1 h by default). The shared
  secret never leaves the server.
- Local coturn: `infra/docker-compose.yml` (UDP/TCP 3478, relay ports 49160–49200). Its
  `--external-ip=127.0.0.1 --allow-loopback-peers` flags exist only so two clients on one
  PC can be forced through the relay; production uses the public IP and drops them.
- Direct paths (host/srflx candidates) are preferred; TURN is the fallback. The viewer's
  toolbar shows which one is in use (`direct` / `relay`).

## Security

- DTLS-SRTP is mandatory in WebRTC: media is encrypted end-to-end between the two
  peers. TURN relays forward ciphertext only.
- The DTLS fingerprints travel in the SDP through the authenticated signaling channel,
  so a third party can't insert itself without a participant's device token.
- Signaling is accepted only for `approved`/`connected` sessions, only from the two
  participants, with fixed direction (offer from the target, answer from the requester),
  size limits (SDP ≤ 20 KB, candidate ≤ 1 KB) and a 300/min rate limit.

## Quality and monitoring

- The viewer polls `getStats()` every second: fps, received bitrate, RTT of the
  selected candidate pair, packet loss since the last sample, path type, resolution.
  Quality is graded good/fair/poor from RTT (120/300 ms) and loss (1/5 %).
- The host logs frames, kilobytes, encode time and resolution every 10 s.
- Recovery: keyframe every 2 s. Picture-loss feedback (PLI/FIR) is not yet wired to the
  encoder — webrtc-rs 0.21 exposes RTCP through custom interceptors; planned with
  adaptive bitrate in Phase 6.
- Adaptive bitrate: the encoder uses a fixed per-preset target. Bandwidth estimation
  (TWCC/REMB) is Phase 6.

## Failure handling

| Situation | Behaviour |
|---|---|
| No connection within 30 s | host ends the session (`network_lost`) |
| `disconnected` > 15 s on the host | host ends the session |
| `failed` | host ends; viewer reports `failed` and ends it too |
| Viewer briefly `disconnected` | toolbar shows "Reconnecting"; ICE may recover on its own |
| Either side disconnects | capture thread stops, peer connection closes, viewer closes |
