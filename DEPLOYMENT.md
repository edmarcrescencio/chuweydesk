# Deploying the ChuweyDesk server

Installed copies of ChuweyDesk come online only when they can reach a ChuweyDesk server
over the internet. This guide puts the server (API, WebSockets, database, Redis, TURN
relay) on one Linux machine with a public IP address, then builds an installer that
points to it.

Time: about 30 minutes once you have a server and a domain.

## What you need

| | |
|---|---|
| A Linux server (VPS) | Ubuntu 24.04 or Debian 12, **2 vCPU, 2 GB RAM, 20 GB disk** is enough to start. It needs a public IPv4 address. Any provider works (Hetzner, DigitalOcean, Vultr, Linode, AWS Lightsail…). |
| A domain name | `chuweydesk.chuweydev.io`. Create a DNS **A record** pointing to the server's public IP. HTTPS certificates are obtained automatically (Let's Encrypt). |
| On the server | Docker Engine with the Compose plugin (`curl -fsSL https://get.docker.com \| sh`), and `git` or another way to copy this repository. |
| On your Windows PC | This repository and the update-signing key at `%USERPROFILE%\.tauri\chuweydesk-updater.key` (see DEVELOPMENT.md, Releasing). |

Bandwidth: a session is about 0.1–2.5 Mbit/s. Direct connections don't touch the server;
only sessions that need the TURN relay (strict NAT or firewalls) pass through it, capped
at 2.5 Mbit/s each.

## 1. Firewall on the server

Open only these ports (provider firewall **and** the server's own, e.g. `ufw`):

| Port | Protocol | Used for |
|---|---|---|
| 22 | TCP | SSH (your administration) |
| 80 | TCP | Certificate issuance and redirect to HTTPS |
| 443 | TCP + UDP | API and WebSockets (HTTPS, HTTP/3) |
| 3478 | TCP + UDP | STUN/TURN |
| 49160–49999 | UDP | TURN relay ports |

```bash
sudo ufw allow 22/tcp && sudo ufw allow 80/tcp && sudo ufw allow 443 && \
sudo ufw allow 3478 && sudo ufw allow 49160:49999/udp && sudo ufw enable
```

MySQL and Redis are not published; they are reachable only inside Docker.

## 2. Configure

```bash
git clone <your repository> chuweydesk && cd chuweydesk/deploy
./init.sh chuweydesk.chuweydev.io <YOUR_SERVER_PUBLIC_IP>
```

`init.sh` writes `deploy/.env` with your domain, public IP, `HTTP_PORT=2021`, and **fresh random secrets**
(app key, database and Redis passwords, Reverb keys, TURN secret). The file is readable
only by you and is git-ignored. Keep it private and back it up: losing `APP_KEY` or the
database password locks you out of the existing data.

## 3. Start

```bash
docker compose up -d --build
docker compose ps
```

The `migrate` service creates the database tables and exits; `web` (listening on
`127.0.0.1:2021`), `reverb` and `scheduler` start after it.

Verify locally on the Ubuntu server first:

```bash
curl http://127.0.0.1:2021/up           # expect HTTP 200
```

Then configure your host reverse proxy (Nginx / Caddy / Cloudflare) to terminate HTTPS
on 443 for `chuweydesk.chuweydev.io` and forward HTTP + WebSockets to `http://127.0.0.1:2021`:

**Nginx example:**
```nginx
server {
    listen 443 ssl http2;
    server_name chuweydesk.chuweydev.io;
    # ssl_certificate / ssl_certificate_key ...

    location / {
        proxy_pass http://127.0.0.1:2021;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection "upgrade";
        proxy_read_timeout 3600s;
    }
}
```

**Caddy example:**
```caddyfile
chuweydesk.chuweydev.io {
    reverse_proxy 127.0.0.1:2021
}
```

Check it from anywhere:

```bash
curl https://chuweydesk.chuweydev.io/up        # expect HTTP 200
docker compose exec web php artisan ice:check  # verifies STUN/TURN bypasses proxies & reaches coturn
```

> **Cloudflare / CDN note:** `CHUWEYDESK_STUN_URLS` and `CHUWEYDESK_TURN_URLS` in `deploy/.env`
> must point directly to your server's `PUBLIC_IP` (not a Cloudflare-proxied domain), because
> HTTP/HTTPS proxies drop STUN/TURN traffic on port `3478`. `./init.sh` configures this automatically.

## 4. Build the installer for your server (Windows PC)

```powershell
.\scripts\build-installer.ps1 -ServerUrl https://chuweydesk.chuweydev.io
```

The script refuses to build if the server doesn't answer, bakes the address into the app,
signs the update package and prints the installer path and its SHA-256:
`apps\desktop\src-tauri\target\release\bundle\nsis\ChuweyDesk_<version>_x64-setup.exe`.

Install that file on each computer. ChuweyDesk registers, gets its 9-digit ID and shows
**Online**. Allow it through Windows Firewall when Windows asks (private networks), so
direct connections work.

## 5. Publish updates (optional)

Copy the installer and its `.sig` to the server (e.g. with `scp`), then into the web
container, and publish. The command checks the signature file is there and stores both
in the server's update storage:

```bash
docker compose cp ChuweyDesk_0.8.0_x64-setup.exe web:/tmp/
docker compose cp ChuweyDesk_0.8.0_x64-setup.exe.sig web:/tmp/
docker compose exec web php artisan releases:publish 0.8.0 /tmp/ChuweyDesk_0.8.0_x64-setup.exe --notes "What changed"
```

Installed copies find it under Settings → Updates and install it only if the signature
matches the key built into them.

## Operating

| Task | Command (in `deploy/`) |
|---|---|
| Logs | `docker compose logs -f web reverb scheduler` |
| Update the server after pulling new code | `docker compose up -d --build` (migrations run automatically) |
| Back up the database | `docker compose exec mysql sh -c 'mysqldump -u root -p"$MYSQL_ROOT_PASSWORD" chuweydesk' > backup.sql` |
| Restart one service | `docker compose restart reverb` |
| Stop everything | `docker compose down` (data stays in Docker volumes) |

## What was verified

The stack was built and run with Docker on the development PC with `SERVER_NAME=localhost`
(Caddy's local certificate instead of Let's Encrypt). An end-to-end script registered
two devices over HTTPS, opened the realtime WebSocket **through the HTTPS proxy**,
authorized the private channel, enabled unattended access on one device, requested an
unattended session from the other and received the `connection.requested` event live,
accepted it and received TURN credentials. The scheduler ran its jobs. Not verified
there: coturn (it uses host networking, which needs a Linux host), Let's Encrypt
issuance (needs a public domain), and sessions between real computers through this
server.

## Security notes

- HTTPS only; HSTS is sent. Plain HTTP on port 80 only redirects.
- Secrets live only in `deploy/.env` on the server.
- TURN credentials are per session and expire; coturn refuses to relay to private or
  loopback addresses, so it can't be used to reach the server's internal network.
- Rate limits (registration, lookups, requests, signaling, updates) use the real client
  IP, because clients connect to the web server directly.
- The database and Redis are not exposed outside Docker; Redis requires a password.
