# Development

## Prerequisites

| Tool | Tested version | Notes |
|---|---|---|
| Node.js | 24 | |
| pnpm | 12 | package manager for the desktop UI |
| Rust | 1.97 stable, `x86_64-pc-windows-msvc` | |
| Visual Studio Build Tools | 2026, "Desktop development with C++" | MSVC linker and Windows SDK |
| WebView2 Runtime | evergreen | built into Windows 11 |
| PHP 8.4 + Composer | 8.4 / 2.10 | backend |
| Laravel Herd | free tier | serves the backend at `https://chuweydesk-api.test` |
| Docker Desktop | 29 | MySQL 8.4 and Redis 7.4 (`infra/docker-compose.yml`) |

## First-time backend setup

```powershell
# 1. Local service passwords (any random values)
Copy-Item infra/.env.example infra/.env   # then fill in the three passwords
docker compose -f infra/docker-compose.yml up -d

# 2. Laravel
cd backend
composer install
Copy-Item .env.example .env
php artisan key:generate
#    In backend/.env set DB_PORT=3316, DB_DATABASE/DB_USERNAME=chuweydesk,
#    DB_PASSWORD=<MYSQL_PASSWORD>, REDIS_CLIENT=predis, REDIS_PORT=6389,
#    REDIS_PASSWORD=<REDIS_PASSWORD>, CACHE_STORE/SESSION_DRIVER/QUEUE_CONNECTION=redis
php artisan migrate

# 3. Serve with Herd over HTTPS
herd link chuweydesk-api
herd secure chuweydesk-api
```

Host ports 3316 (MySQL) and 6389 (Redis) are offset to avoid clashing with other local
projects; both bind to 127.0.0.1 only.

## Backend commands (run in `backend`)

| Command | What it does |
|---|---|
| `php artisan test` | Feature tests (in-memory SQLite, array cache) |
| `vendor/bin/pint` | Format PHP |
| `php artisan reverb:start --hostname=chuweydesk-api.test` | WebSocket server over TLS (`wss://chuweydesk-api.test:8080`, Herd certificate) — required for connection requests |
| `php artisan schedule:work` | Scheduled jobs: request expiry (5 s), session sweep and presence sweep (1 min), pruning |
| `php artisan route:list --path=api` | List API routes |

## Desktop ↔ server

The client connects to `CHUWEYDESK_SERVER_URL` (runtime env var, or baked in at build
time). Debug builds default to `https://chuweydesk-api.test`; release builds without a
URL run offline. Plain `http` is accepted only for `localhost`.

The device token is stored in Windows Credential Manager as
`<install-uuid>.com.chuweydesk.app`. To make this PC register as a brand-new device,
delete that credential *and* `identity.json`.

## Two clients on one PC

`CHUWEYDESK_PROFILE` (1–16 lowercase letters/digits) gives a process its own identity,
settings, logs and credential, so it registers as a separate device. With `pnpm tauri dev`
running (it serves the UI), start a second client:

```powershell
cd apps/desktop
$env:CHUWEYDESK_PROFILE = 'b'; & '.\src-tauri\target\debug\chuweydesk.exe'
```

Its window title shows `ChuweyDesk — b`.

### Testing remote control on one PC

Both clients share one cursor and keyboard focus, so injected input can feed back into
the viewer. Use two monitors: move client B's window to the second monitor, connect from
A, and pick that monitor in A's viewer. Mouse movement can be checked this way; for
clicks and typing use two computers. Never forward keyboard input while the viewer is
showing its own window.

## Desktop commands (run in `apps/desktop`)

| Command | What it does |
|---|---|
| `pnpm tauri dev` | Run the app with hot reload |
| `pnpm tauri build` | Release build and NSIS installer (`src-tauri/target/release/bundle/nsis`) |
| `pnpm build` | Type-check and build the UI only |
| `pnpm test` | Frontend unit tests (Vitest) |
| `pnpm test:rust` | Rust unit tests, including tests that call real Windows APIs |
| `pnpm test:all` | Both |

## Conventions

- **Rust:** edition 2024, `cargo fmt`, `cargo clippy`. Errors use `AppError` (`error.rs`)
  and reach the UI as `{ code, message }`. Every `unsafe` block has a `SAFETY:` comment.
  OS code goes in `platform/` behind a trait.
- **Tauri commands** stay thin: validate, then delegate. The UI calls them only through
  `src/lib/native.ts`.
- **TypeScript:** strict mode. Pages in `src/pages`, shared primitives in
  `src/components/ui.tsx`, app-wide state in `src/state`.
- **Styling:** Tailwind v4 with semantic tokens (`bg-surface`, `text-muted`,
  `border-line`, `text-accent`) defined in `src/index.css` for light and dark themes.
  Don't use raw palette colours in components.
- **Secrets** come from environment variables or the OS credential store, never source.

## Logging

Logs go to the console and to a daily file in
`%LOCALAPPDATA%\com.chuweydesk.app\logs\chuweydesk.log.YYYY-MM-DD`. The path is shown on
the About page. Set the level with `CHUWEYDESK_LOG`, e.g.

```powershell
$env:CHUWEYDESK_LOG = "chuweydesk_lib=trace"; pnpm tauri dev
```

Never log screen content, keystrokes, tokens or credentials.

## Local data

| File | Folder | Contents |
|---|---|---|
| `identity.json` | `%APPDATA%\com.chuweydesk.app` | Random installation UUID. Deleting it gives this PC a new ChuweyDesk ID. |
| `settings.json` | `%APPDATA%\com.chuweydesk.app` | Preferences |

## TLS for signaling

`backend/.env`: `REVERB_HOST=chuweydesk-api.test`, `REVERB_SCHEME=https`, and
`REVERB_CA_BUNDLE=<path to ~/.config/herd/config/valet/CA/LaravelValetCASelfSigned.crt>`
so PHP (Laragon or Herd builds) verifies Reverb's Herd certificate. Never disable
verification. The desktop client trusts Herd's CA through the Windows certificate store.

## Media development

- coturn runs with the other services (`infra/docker-compose.yml`); the backend's
  `CHUWEYDESK_STUN_URLS`, `CHUWEYDESK_TURN_URLS` and `CHUWEYDESK_TURN_SECRET`
  (= `TURN_SECRET` in `infra/.env`) point at it.
- `CHUWEYDESK_FORCE_RELAY=1` (set in the shell of **both** clients) forces TURN-only ICE
  to test the relay path.
- Dev builds compile dependencies with `opt-level = 3` (and the app with 1), because
  capture, colour conversion and encoding are unusable unoptimized. The first build is
  slow (many minutes); later builds are incremental.
- Video is encoded with Windows Media Foundation. `CHUWEYDESK_ENCODER=hardware|software`
  forces an encoder for testing (the log line `video encoder selected` shows which ran).
- OpenH264 is an opt-in comparison encoder: `cargo test --features openh264`. Do not
  enable that feature for builds you distribute.
- Encoder comparison: `cargo test --release --features openh264 compare_encoders -- --ignored --nocapture`.

## Releasing

### One-time setup
1. **Updater signing key.** `pnpm tauri signer generate -w %USERPROFILE%\.tauri\chuweydesk-updater.key`
   (use a password for real releases). The public key goes in `tauri.conf.json` →
   `plugins.updater.pubkey`; the private key never enters the repository. Losing it means
   existing installs can no longer be updated, so back it up securely. The dev key created
   in Phase 7 has **no password** — replace it before a public release.
2. **Code-signing certificate** (Authenticode) for the installer and exe, so SmartScreen
   doesn't warn. Not configured yet (`bundle.windows.certificateThumbprint`).
3. **H.264 licensing:** handled — release builds encode with Media Foundation only. Build
   without `--features openh264` (the default).

### Build
For your server, use `.\scripts\build-installer.ps1 -ServerUrl https://chuweydesk.chuweydev.io`
(see DEPLOYMENT.md). The manual equivalent:
```powershell
cd apps/desktop
$env:CHUWEYDESK_SERVER_URL = 'https://your-server.example'          # baked into the app
$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content -Raw "$env:USERPROFILE\.tauri\chuweydesk-updater.key"
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = '<password>'
pnpm tauri build
```
Output: `src-tauri/target/release/bundle/nsis/ChuweyDesk_<version>_x64-setup.exe` and its
`.sig`. The installer is per-user (no admin rights), installs to
`%LOCALAPPDATA%\ChuweyDesk` (verified in the Phase 7 install test), and
bootstraps WebView2 if it is missing.

Bump the version in `tauri.conf.json`, `src-tauri/Cargo.toml` and `package.json` together.

### Publish an update
```powershell
cd backend
php artisan releases:publish 0.7.1 "C:\path\ChuweyDesk_0.7.1_x64-setup.exe" --notes "What changed"
```
Clients check `GET /api/v1/updates/windows/x86_64/<current>` from Settings → Updates; the
app verifies the signature (and, with `requireSignedVersion`, that it was signed for the
announced version) before installing, then restarts.

### Release checklist
- [ ] All suites green (backend, Rust incl. Windows integration tests, frontend), clippy, Pint
- [ ] Version bumped in all three places; CHANGELOG updated
- [ ] Backend: `APP_DEBUG=false`, real TLS, Reverb `wss`, scheduler running, coturn with
      public `--external-ip` and without the dev flags, `REVERB_CA_BUNDLE` unset (public CA)
- [ ] Built with the production `CHUWEYDESK_SERVER_URL` and the password-protected signing key
- [ ] Installer code-signed
- [ ] Fresh install on a clean Windows 10 and 11 machine; two-computer acceptance tests
- [ ] `releases:publish`, then update an older install from Settings

## Troubleshooting

- **Windows Defender Firewall prompt for ChuweyDesk:** appears the first time WebRTC opens
  UDP sockets. Not needed for same-PC tests; allow *private* networks for LAN peers.
- **Editing Rust files while two clients run:** `tauri dev` rebuilds and restarts client
  A, and a running client B locks `chuweydesk.exe` so the rebuild fails. Stop client B
  before editing Rust code.

- **Requests never arrive / "Waiting…" forever:** Reverb isn't running. Start
  `php artisan reverb:start`. Without the scheduler, unanswered requests still expire
  when either side next reads them, and the client re-checks every 10 s.
- **Logs written by Claude's desktop app sandbox:** processes started from some
  sandboxed tools see a private copy of `%LOCALAPPDATA%`; open the log folder from the
  About page of the running app instead.

- **`Permission … not found` during build:** a capability in
  `src-tauri/capabilities/default.json` refers to a plugin that isn't installed.
- **`link.exe` errors:** Git for Windows ships its own `link.exe`; Rust finds the MSVC one
  through Visual Studio, so make sure the C++ build tools are installed.
- **Port 1420 in use:** another `tauri dev` is running; stop it first.
