# ChuweyDesk

Remote desktop for Windows: enter another computer's ChuweyDesk ID, get approval from the
person at that computer, then see and control its screen over an encrypted connection.

> **Status: 0.8.0.** Connect by ChuweyDesk ID, the other person approves (choosing
> view-only, mouse and/or keyboard), then view their live screen over an encrypted WebRTC
> connection (direct or via TURN) and control it, on any of their monitors. Optional
> password-protected **unattended access** for your own computers. Hardware H.264
> encoding. Per-user Windows installer with signed in-app updates.
> Verified with two clients on one PC; **not yet verified across two computers or
> separate networks** — see TESTING.md before relying on it.

## Install (Windows 10/11)

Installed copies need a ChuweyDesk server on the internet. Deploy one and build an
installer for it with [DEPLOYMENT.md](DEPLOYMENT.md), then run
`ChuweyDesk_<version>_x64-setup.exe` on each computer (no admin rights needed).

## Quick start (development)

See [DEVELOPMENT.md](DEVELOPMENT.md) for prerequisites and first-time setup. Day to day:

```powershell
docker compose -f infra/docker-compose.yml up -d   # MySQL, Redis, coturn
cd backend; php artisan reverb:start --hostname=chuweydesk-api.test   # WSS signaling (own terminal)
cd backend; php artisan schedule:work             # request expiry (own terminal)
cd apps/desktop; pnpm tauri dev                    # desktop client
```

The backend is served by Laravel Herd at `https://chuweydesk-api.test`.

Tests:

```powershell
cd backend; php artisan test
cd apps/desktop; pnpm test:all
```

## Documentation

| Document | Contents |
|---|---|
| [ARCHITECTURE.md](ARCHITECTURE.md) | Components, responsibilities, key decisions |
| [DEPLOYMENT.md](DEPLOYMENT.md) | Putting the server on the internet; building the installer for it |
| [DEVELOPMENT.md](DEVELOPMENT.md) | Setup, commands, conventions, logging, troubleshooting |
| [API_DOCUMENTATION.md](API_DOCUMENTATION.md) | REST API v1 |
| [WEBSOCKET_EVENTS.md](WEBSOCKET_EVENTS.md) | Reverb channels and events |
| [DATABASE.md](DATABASE.md) | Schema, indexes, cleanup jobs |
| [SECURITY.md](SECURITY.md) | Implemented and planned security controls |
| [WINDOWS_NATIVE_INTEGRATION.md](WINDOWS_NATIVE_INTEGRATION.md) | Capture, encoding, OS APIs |
| [WEBRTC_IMPLEMENTATION.md](WEBRTC_IMPLEMENTATION.md) | Library choice, signaling flow, ICE/TURN, security |
| [TESTING.md](TESTING.md) | Automated suites and acceptance-test status |
| [CHANGELOG.md](CHANGELOG.md) | Changes by phase |


## Layout

```
apps/desktop/   Tauri 2 + React client (Rust core in src-tauri/)
backend/        Laravel 13 API + Reverb
infra/          docker-compose for MySQL, Redis and coturn
```
