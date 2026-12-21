# Testing

## Automated suites

| Suite | Command | Covers |
|---|---|---|
| Backend feature tests | `cd backend; php artisan test` | registration, token auth, presence, channel auth, lookup, the full connection lifecycle, expiry, history, rate limits |
| Rust unit tests | `cd apps/desktop; pnpm test:rust` | state machine, identity, settings, registration flow (fake server), Credential Manager round trip, Pusher frame parsing, URL rules, connection-manager event handling |
| Frontend unit tests | `cd apps/desktop; pnpm test` | ID parsing/formatting, countdown/duration/status wording |

Results for 0.8.0 (unattended access): backend **111 passed** (13 new in
`UnattendedAccessTest`: opt-in, no password on the wire or in logs, host-only accept and
`auth_failed`, pair/target/requester lockouts and expiry); Rust **81 passed** (+1 ignored;
new: password rules, correct/wrong password, man-in-the-middle fingerprints, replay
across sessions and nonces, abusive KDF parameters, lockout, verifier storage, request
routing, redacted password, unattended notice); frontend **25 passed**; typecheck and
clippy clean.

**Production stack (DEPLOYMENT.md), run locally in Docker:** registration over HTTPS,
realtime WebSocket through the HTTPS proxy with private-channel auth, an unattended
request delivered live, accept, TURN credentials issued, scheduler running. coturn and
Let's Encrypt need a real Linux server with a public domain and were not exercised.

**Live unattended sessions (2026-12-20, two clients on one PC, passwords typed by a
person):** B turned unattended on (server flag updated). Correct password: B accepted
without a prompt, sent the challenge, the viewer was authenticated 0.4 s later and only
then did capture start (Quick Sync, 1080p); 144 input events, ended `user_ended` after
12 s. Wrong password: proof rejected 0.45 s after the challenge, no capture, 0 input
events, session ended `auth_failed` and audited as `unattended.auth_failed`. Turning it
off removed the verifier and cleared the server flag.

**Upgrade 0.7.0 → 0.8.0 (installed copy on this PC):** silent installer exit 0; one
uninstall entry, now 0.8.0; exe replaced; Start menu shortcut kept; `settings.json`
untouched; the app started as 0.8.0 and re-registered with its existing ID
(733 308 937), online.

Results after the Media Foundation encoder change: Rust 67 passed (+1 ignored benchmark)
in the default build, 70 passed (+2 ignored) with `--features openh264`; clippy clean.
At the end of Phase 7: backend 98 passed; Rust 65 passed (+1 ignored benchmark);
frontend 20 passed. (Phase 6: backend 92 passed; Rust 63 passed (+1 ignored benchmark,
stable over repeated runs); frontend 20 passed.) The Rust suite includes tests that call real Windows APIs (display
enumeration, system info, Credential Manager, **DXGI capture of the primary display,
capture → H.264 encode pipeline**), so it must run on Windows with an interactive desktop.

Encoder comparison (`cargo test --release --features openh264 compare_encoders -- --ignored
--nocapture`): one real 1920×1080 desktop frame, 90 frames, time per frame **including**
colour conversion, Intel Iris Xe laptop. Two runs; timings vary between runs with CPU load
and boost clocks, so ranges are shown.

| Encoder | static (1 px changes) | scrolling (8 px/frame) | bitrate static / scrolling |
|---|---|---|---|
| Intel Quick Sync (hardware MFT) | 12.4–14.6 ms | 13.3–16.0 ms | 64 / 33 kbit/s |
| Microsoft H264 Encoder MFT (software) | 9.1–19.8 ms | 9.5–18.9 ms | 82 / 61 kbit/s |
| OpenH264, no NASM (previous encoder) | 24.3–48.7 ms | 20.0–50.3 ms | 55 / 20 kbit/s |

With CBR, Quick Sync sent 1,665 kbit/s for the static screen (filler data); switching to
low-delay VBR brought it to 64 kbit/s. The synthetic scroll is easy for motion search, so
real scrolling costs more bits; see the live measurements below.

**Live sessions with Media Foundation (2026-12-20, same PC, TURN relay, view-only, dev build).**
Both clients on one PC, so the viewer window was part of the captured screen and WebView2
was decoding 1080p H.264 on the same Intel GPU that Quick Sync encodes on.

| Host encoder | Frames sent | Encode time (10 s samples) | Viewer |
|---|---|---|---|
| Intel Quick Sync (hardware) | 1,179 in 65 s ≈ 18 fps | 22–47 ms | decoded 1920×1080, 19 fps, 1.4 Mbit/s, 0% loss |
| Microsoft H264 Encoder MFT (forced with `CHUWEYDESK_ENCODER=software`) | 733 in 76 s ≈ 10 fps | 11–36 ms | decoded, frames shown |

- Both encoders refused low-delay VBR and ran in peak-constrained VBR (logged `mode=Some(1)`).
- The live encode time is 2–3× the benchmark's. Likely causes, **not yet separated**: GPU
  sharing with the viewer's decoder, the busy desktop, and the dev build. The host only
  sends frames when the screen changes, so frame counts also depend on what was on screen.
- **30 fps at 1080p was not reached in these live tests.** A two-computer test (no decoder
  on the host) is needed to measure the real host-side rate.

## Acceptance tests (from the project brief)

Status as of Phase 6. "Same PC" means two clients on one machine via
`CHUWEYDESK_PROFILE` (see DEVELOPMENT.md); that exercises the real server, WebSocket and
UI, but not separate networks.

| Test | Status | Evidence |
|---|---|---|
| 1. Device registration — unique IDs, unchanged after restart | **Passed (same PC)** | Two profiles got 733 308 937 and 397 254 995; restart kept the ID (`device.reregistered`, no new token) |
| 2. Connection request — B receives, rejects, A told | **Passed (same PC)** | B's dialog appeared live; Decline → A showed "The request was declined"; audit `connection.requested`, `connection.rejected` |
| 3. Screen sharing | **Passed (same PC)** | B accepted; A showed B's live 1920×1080 desktop updating in real time (B's own window, cursor and banner visible inside it). Toolbar: good connection, 1 ms RTT, 0% loss, `direct` |
| 4. Remote control | **Partially passed (same PC)** | Mouse movement end to end: pointer over A's view of Display 2 → host injected 36 events → OS cursor moved to (−1716, 340) on Display 2 over the mapped point. **Clicks and keystrokes were not verified live**: with both clients on one PC they share one cursor and one keyboard focus (an injected move teleports the cursor before the click lands; injected keys would go to the viewer itself). They are covered by unit tests (`InputGate`, scan codes, coordinate mapping) and need a two-computer test |
| 5. Disconnect — ends on both, history recorded | **Passed for viewing (same PC)** | A's Disconnect → B received `session.disconnected`, capture stopped in 0.22 s, peer connection closed, both back on the dashboard; history "Ended, 23 s" (counted from media start). Viewer vanishing mid-session → host ended it after the 15 s grace as `network_lost`. Input stopping is Phase 5 |
| 6. Internet connectivity / TURN | **Partially passed** | Same PC: direct ✓; forced TURN relay ✓ (repeatedly, incl. after restarting coturn). **Interruptions:** (a) backend stopped (Herd quit) → client retried with backoff and re-subscribed by itself; (b) TURN server stopped mid-session → media failed, viewer showed "The screen-sharing connection failed", session recorded `network_lost` (42 s), host stopped capture; (c) viewer killed mid-session → host ended after 15 s grace. Different networks still not tested |
| 7. Security — unauthorized connection, expired session, unauthorized input | **Passed (automated)** | Third-party access → 404, wrong-side actions → 403, late accept → `request_expired`, permission escalation → 422, mouse/keyboard events without permission dropped (`InputGate` tests), unknown message types rejected, flood rate-limited |

Also verified live: accept with narrowed permissions (mouse only) shown on both sides;
unanswered request expired on both clients after 60 s and B's dialog closed itself.

Also verified live in Phase 5: monitor picker lists both displays and switching to
Display 2 restarts capture there; automatic reconnection after the backend went away and
came back (Herd had stopped; the client retried with backoff and re-subscribed).

Not yet exercised live (Phase 4): the Original size / Fit toggle and Full screen button,
quality presets other than Balanced, a second monitor (only the primary display is
captured; monitor selection is not built yet), and the secure desktop (UAC) pause.

## Two-computer test

Step-by-step sheet with setup, tests, result tables and clean-up:
[TWO_COMPUTER_TEST.md](TWO_COMPUTER_TEST.md). It uses `infra/docker-compose.lan.yml` to
expose coturn on the LAN.

## Manual test procedure (two clients)

1. Start MySQL/Redis, Reverb and the scheduler (README quick start).
2. `pnpm tauri dev` (client A), then client B with `CHUWEYDESK_PROFILE=b`.
3. On A, enter B's ID → Connect. B shows the request dialog with A's name and ID.
4. Decline → A shows declined. Repeat and Accept → both show banners; End session on
   B → A shows Session ended. Repeat and wait 60 s → both show expired.
5. Check Recent Sessions on both.

## Phase 4 live test (two clients on one PC)

1. Start coturn too: `docker compose -f infra/docker-compose.yml up -d`.
2. Run both clients (optionally with `CHUWEYDESK_FORCE_RELAY=1` in both shells).
3. Connect A → B, accept on B. A switches to the session view; B shows "… is viewing
   this screen".
4. Check the toolbar: fps, bitrate, RTT, loss, `direct`/`relay`, resolution; try
   Original size / Fit and Full screen.
5. Disconnect on A (or End session on B): B's log shows `screen capture stopped`.

Windows may show a **Windows Defender Firewall** prompt for ChuweyDesk the first time it
opens UDP sockets. Same-PC tests work without allowing it; connections from other
computers on the LAN need it (allow *private* networks).

## Performance note

Encoding now uses Media Foundation (see the comparison above). In the isolated benchmark
each 1080p frame took ≤16 ms on average; in same-PC live sessions it took 22–47 ms
(hardware) and the host sent ≈18 fps. 30 fps at 1080p is therefore **not** claimed. Only
what is measured in this file is claimed.

## Phase 6 measurements

**Resource use of the controlled computer (client B, debug build) across three
view-only sessions over the TURN relay** — measured 60 s after each session ended:

| | Working set | Private | Threads | Handles |
|---|---|---|---|---|
| Before any session | 39 MB | 11 MB | 22 | 547 |
| After session 1 (ended by TURN loss) | 51 MB | 13 MB | 21 | 577 |
| After session 2 | 53 MB | 15 MB | 24 | 587 |
| After session 3 | 53 MB | 14 MB | 23 | 581 |

While streaming 1080p: ~140–145 MB, 7–8 % CPU of the machine (host stats in the viewer
toolbar). After the first session, memory, threads and handles stay flat — no leak trend
over three sessions. Capture stopped 0.1–2.5 s after `session.disconnected` (the thread
finishes its current encode). webrtc-rs logs TURN refresh errors for up to ~2 min after a
relayed connection closes; this did not show up as growing resource use.

**Also verified live in Phase 6:** signaling over `wss://` (Reverb TLS), view-only
session (toolbar "View only"; server stored mouse/keyboard = false), host CPU/memory
shown in the viewer.

## Phase 7: installer and updater (release build 0.7.0)

Built with `pnpm tauri build` (release, LTO; 29 min on this PC):
`ChuweyDesk_0.7.0_x64-setup.exe` (4.36 MiB) + `.sig`.

| Check | Result |
|---|---|
| Silent per-user install (`/S`) | exit 0; `%LOCALAPPDATA%\ChuweyDesk\chuweydesk.exe` (13.5 MB) + `uninstall.exe`; uninstall entry "ChuweyDesk 0.7.0, ChuweyDesk"; Start menu shortcut |
| First start of the installed app (fresh profile) | registered as new device 622 855 392, app version 0.7.0, online; new icon in title bar; empty history |
| Update check, nothing published | "You have the latest version." (endpoint 204 over HTTPS) |
| **Mislabelled update** (genuine 0.7.0 build announced as 0.7.1) | offered, then **refused at install**: "The update was signed for version 0.7.0 but the update endpoint announced version 0.7.1…". Proves the signature verified against the built-in key and that `requireSignedVersion` blocks downgrade/mix-up attacks |
| Silent uninstall | exit 0; program files, uninstall entry and shortcut removed; user data kept (by design) |

Not tested: a real upgrade from 0.7.0 to a newer signed build (needs a second release
build); install on a clean machine without WebView2 (bootstrapper path); SmartScreen
behaviour (installer is not code-signed); start-with-Windows across an actual sign-in.
