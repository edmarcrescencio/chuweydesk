# Two-computer test sheet

Runs ChuweyDesk between two real Windows PCs on the same network. It covers what a
single PC cannot: remote clicks and typing, real network paths, the firewall, a fresh
install on another machine, and host-side encoding without a viewer decoding on the same
GPU.

- **PC1** — the development PC. Runs the backend (Herd, Reverb, MySQL, Redis, coturn) and
  the installed app.
- **PC2** — a second Windows 10/11 PC. Runs only the installed app.

Time needed: about 1 hour, plus about 15 minutes to build the installer.

> **Before you start — privacy.** During a session the viewer sees the host's entire
> screen. On both PCs, close or hide anything you would not show the other person:
> passwords, sticky notes, email, chat windows. Check the second monitor too.

> **Network.** Use a network you control, such as a home router or a phone hotspot.
> Company networks often isolate devices from each other, and their policies may not
> allow the port forwarding and firewall rules below. Both PCs must be on the same network.

Write your values here; the commands below use them:

| Placeholder | Value |
|---|---|
| `<PC1_IP>` — PC1's address on the test network (`ipconfig`, IPv4 of the active adapter) | |
| `<PC2_IP>` — PC2's address | |
| PC1 device ID (shown in the app) | |
| PC2 device ID | |

---

## Part A — Set up PC1

### A1. Backend running
Docker Desktop is started (MySQL, Redis, coturn), Herd is running, and in `backend/`:
```powershell
php artisan reverb:start --hostname=chuweydesk-api.test
```
```powershell
php artisan schedule:work
```

### A2. coturn on the LAN
In `infra/` (PowerShell):
```powershell
$env:LAN_IP = '<PC1_IP>'; docker compose -f docker-compose.yml -f docker-compose.lan.yml up -d coturn
```

### A3. Point the backend's STUN/TURN URLs at PC1
In `backend/.env`, note the current values of these two lines (you restore them in
Part E), then set:
```
CHUWEYDESK_STUN_URLS=stun:<PC1_IP>:3478
CHUWEYDESK_TURN_URLS=turn:<PC1_IP>:3478?transport=udp,turn:<PC1_IP>:3478?transport=tcp
```
Then, in `backend/`:
```powershell
php artisan config:clear
```

### A4. Let PC2 reach PC1 (administrator PowerShell)
Herd only listens on 127.0.0.1, so forward PC1's LAN port 443 to it:
```powershell
netsh interface portproxy add v4tov4 listenaddress=<PC1_IP> listenport=443 connectaddress=127.0.0.1 connectport=443
```
Open the test ports **for PC2 only**:
```powershell
New-NetFirewallRule -DisplayName 'ChuweyDesk LAN test TCP' -Direction Inbound -Protocol TCP -LocalPort 443,8080,3478 -RemoteAddress <PC2_IP> -Action Allow
```
```powershell
New-NetFirewallRule -DisplayName 'ChuweyDesk LAN test UDP' -Direction Inbound -Protocol UDP -LocalPort 3478,49160-49200 -RemoteAddress <PC2_IP> -Action Allow
```
If `netsh` reports nothing but forwarding doesn't work, check that the **IP Helper**
service (`iphlpsvc`) is running.

### A5. Build the installer (includes the new Media Foundation encoder)
In `apps/desktop/`:
```powershell
$env:CHUWEYDESK_SERVER_URL = 'https://chuweydesk-api.test'; $env:TAURI_SIGNING_PRIVATE_KEY = Get-Content -Raw "$env:USERPROFILE\.tauri\chuweydesk-updater.key"; $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ''; pnpm tauri build
```
Output: `apps/desktop/src-tauri/target/release/bundle/nsis/ChuweyDesk_0.8.0_x64-setup.exe`.
Copy **only the `.exe`** to PC2, by USB stick or a network share.

### A6. Install on PC1
Stop any development clients (`pnpm tauri dev` or the `CHUWEYDESK_PROFILE=b` client) and
run the installer. The installed app reuses PC1's existing device ID. Never run it at the
same time as `pnpm tauri dev`: both use the same identity.

---

## Part B — Set up PC2

### B1. Name resolution (administrator PowerShell)
```powershell
Add-Content -Path "$env:windir\System32\drivers\etc\hosts" -Value '<PC1_IP> chuweydesk-api.test'
```

### B2. Trust the test certificate
PC1's HTTPS certificates come from Herd's local certificate authority. Copy **only** the
public certificate file
`%USERPROFILE%\.config\herd\config\valet\CA\LaravelValetCASelfSigned.crt` from PC1 to PC2.
**Never copy the `.key` file** next to it. Then, on PC2, in a normal PowerShell:
```powershell
Import-Certificate -FilePath .\LaravelValetCASelfSigned.crt -CertStoreLocation Cert:\CurrentUser\Root
```
Windows asks for confirmation. While this certificate is trusted, PC1 could impersonate
any HTTPS website to PC2. Remove it after the test (Part E).

### B3. Check that PC2 can reach PC1
```powershell
Test-NetConnection chuweydesk-api.test -Port 443
```
```powershell
Test-NetConnection chuweydesk-api.test -Port 8080
```
```powershell
Invoke-WebRequest https://chuweydesk-api.test/up -UseBasicParsing | Select-Object StatusCode
```
Expected: `TcpTestSucceeded : True` twice, then `200`. Fix this before going on.
A certificate error means B2 didn't work. A timeout means the firewall rules (A4) or
network isolation are blocking the connection.

### B4. Install
Run `ChuweyDesk_0.8.0_x64-setup.exe`. It installs for the current user only, to
`%LOCALAPPDATA%\ChuweyDesk`, and needs no administrator rights. The installer isn't code-signed yet, so SmartScreen
warns ("More info → Run anyway"); whether to proceed is your call. WebView2 is downloaded
if missing, which needs internet access.

---

## Part C — Tests

Fill in **Result** (Pass / Fail / Notes) as you go. If a step fails, note the time;
the logs (Part D) can then be matched to it.

### C1. First start and registration (PC2)
| # | Step | Expected | Result |
|---|---|---|---|
| 1 | Start ChuweyDesk on PC2 | Home shows a 9-digit ID and **Online** within a few seconds | |
| 2 | Windows Firewall prompt for ChuweyDesk | Allow on **private** networks. Write down if you allowed it | |
| 3 | Close the ChuweyDesk window (this quits the app) and start it again | Same ID, Online | |

### C2. Connection requests
| # | Step | Expected | Result |
|---|---|---|---|
| 1 | PC1: enter PC2's ID → Connect | PC2 shows the request dialog with PC1's name and ID | |
| 2 | PC2: Decline | PC1 shows the request was declined | |
| 3 | PC1: connect again; PC2: let the 60 s run out | Both sides show the request expired; PC2's dialog closes by itself | |
| 4 | PC1: enter a wrong ID (e.g. 111 111 111) | Clear "not found / offline" message, no hang | |

### C3. Screen sharing, PC2 hosts (fresh install as host)
| # | Step | Expected | Result |
|---|---|---|---|
| 1 | PC1 connects; PC2 accepts with mouse and keyboard **off** | PC1 shows PC2's desktop live; PC2 shows the "can see this computer" banner | |
| 2 | Read PC1's toolbar | Record: fps ___, kbit/s ___, RTT ___ ms, loss ___ %, **direct/relay** ___, resolution ___, host encode ___ ms | |
| 3 | Move a window around on PC2 | Movement visible on PC1 within a fraction of a second | |
| 4 | Toolbar: Original size, Fit, Full screen (Esc to leave) | Each works | |
| 5 | If PC2 has two monitors: monitor picker → other display | Picture switches to that display | |
| 6 | PC2: End session | Both sides return to Home; both histories show the session | |

### C4. Encoder measurement, PC1 hosts (the main open question)
PC2 connects to PC1; PC1 accepts **view-only**. Run each scenario for about 60 s and read
PC2's toolbar near the end.

| Scenario on PC1 | fps | kbit/s | host encode ms | host CPU % | Picture quality (sharp / blurry / blocky) |
|---|---|---|---|---|---|
| Idle desktop | | | | | |
| Scrolling a long web page continuously | | | | | |
| Playing a video full screen | | | | | |
| Dragging a window around quickly | | | | | |

Then repeat the **scrolling** row with the Windows software encoder. On PC1, quit
ChuweyDesk and start it like this:
```powershell
$env:CHUWEYDESK_ENCODER = 'software'; & "$env:LOCALAPPDATA\ChuweyDesk\chuweydesk.exe"
```
| Scrolling, software encoder | fps | kbit/s | host encode ms | host CPU % | quality |
|---|---|---|---|---|---|
| | | | | | |

Quit and start PC1's app normally again afterwards. The variable only applies to that
PowerShell window.

### C5. Remote control (PC1 controls PC2)
PC1 connects; PC2 accepts with **mouse and keyboard on**. On PC2, open Notepad.

| # | Step on PC1 (in the session view) | Expected on PC2 | Result |
|---|---|---|---|
| 1 | Move the mouse | PC2's cursor follows, at the matching spot | |
| 2 | Left click the Start button, then click empty desktop | Start menu opens, then closes | |
| 3 | Right click the desktop | Context menu opens | |
| 4 | Double click a desktop icon or folder | It opens | |
| 5 | Drag a window by its title bar | Window moves | |
| 6 | Mouse wheel in a long page | Page scrolls | |
| 7 | Click into Notepad, type `Hello World 123 !@#` | Exactly that text appears | |
| 8 | Caps Lock, type `abc`, Caps Lock off | `ABC` | |
| 9 | Enter, Backspace, arrow keys, Home/End, Delete | Behave as on a local keyboard | |
| 10 | Ctrl+A, Ctrl+C, then End, Ctrl+V | Text is selected, copied and pasted (on PC2) | |
| 11 | F-keys (e.g. F5 in a browser), Esc | Work on PC2 | |
| 12 | Win key, Alt+Tab, Ctrl+Alt+Del | **Record what happens.** Your own PC may grab these first; Ctrl+Alt+Del cannot be sent by design (Windows reserves it) | |
| 13 | Release all keys, then disconnect while holding Shift | No key stays "stuck" on PC2 afterwards (type in Notepad to check) | |

### C6. Permissions
| # | Step | Expected | Result |
|---|---|---|---|
| 1 | New session, PC2 accepts **view-only** | PC1 sees the screen; mouse and keys do nothing on PC2 | |
| 2 | New session, PC2 allows **mouse only** | Mouse works; typing does nothing on PC2 | |
| 3 | During a controlled session, PC2 opens an admin prompt (e.g. Start → right-click PowerShell → Run as administrator) | PC1 cannot click the UAC prompt (by design). PC1's picture may freeze or go stale until PC2 answers it | |
| 4 | PC2 locks the screen (Win+L) and unlocks | Record what PC1 sees; the session continues or ends cleanly, with no crash | |

### C7. Ending and interruptions
| # | Step | Expected | Result |
|---|---|---|---|
| 1 | PC1: Disconnect | PC2's banner disappears; capture stops | |
| 2 | PC2: quit ChuweyDesk during a session | PC1 is told the session ended | |
| 3 | During a session, turn off Wi-Fi (or unplug) on **PC1** for 30 s | PC2 ends the session after ~15 s ("network lost"); after reconnecting, PC1 shows Online again by itself | |
| 4 | Same with PC2's network off for 30 s | PC1 shows the connection failed; PC2 comes back Online by itself | |

### C8. Relay path (optional, needs administrator on PC2)
Forces PC2's host side through the TURN relay over TCP by blocking ChuweyDesk's UDP on PC2:
```powershell
New-NetFirewallRule -DisplayName 'ChuweyDesk LAN test block UDP' -Direction Outbound -Program "$env:LOCALAPPDATA\ChuweyDesk\chuweydesk.exe" -Protocol UDP -Action Block
```
| # | Step | Expected | Result |
|---|---|---|---|
| 1 | Restart ChuweyDesk on PC2; PC1 connects, PC2 accepts | Toolbar shows **relay**; picture works. **If the session fails, record it:** it would mean TURN over TCP doesn't work on the host side, which has not been tested before | |

Remove the block afterwards:
```powershell
Remove-NetFirewallRule -DisplayName 'ChuweyDesk LAN test block UDP'
```

---

## Part D — Collect the logs
On **each** PC, after the tests:
```powershell
Select-String -Path "$env:LOCALAPPDATA\com.chuweydesk.app\logs\chuweydesk.log.*" -Pattern 'video encoder selected','host: streaming','host session ended','input summary','ERROR' | Select-Object -Last 60 | Out-File "$env:USERPROFILE\Desktop\chuweydesk-test-log.txt"
```
The logs contain device IDs, timings and counts. They never contain keystrokes or screen
content. Bring both files and the filled-in tables back for review.

---

## Part E — Undo everything

**PC2**
- Uninstall ChuweyDesk (Settings → Apps), unless you want to keep it.
- Remove the hosts entry (administrator): open `C:\Windows\System32\drivers\etc\hosts` in
  Notepad as administrator and delete the `chuweydesk-api.test` line.
- Remove the test certificate:
  ```powershell
  Get-ChildItem Cert:\CurrentUser\Root | Where-Object Subject -like '*Laravel Valet*' | Remove-Item
  ```
- If you ran C8: make sure the block rule is gone (`Remove-NetFirewallRule` above).

**PC1** (administrator PowerShell for the first two)
```powershell
netsh interface portproxy delete v4tov4 listenaddress=<PC1_IP> listenport=443
```
```powershell
Remove-NetFirewallRule -DisplayName 'ChuweyDesk LAN test TCP','ChuweyDesk LAN test UDP'
```
Then restore the two `CHUWEYDESK_STUN_URLS` / `CHUWEYDESK_TURN_URLS` lines in
`backend/.env` to the values you noted in A3, run `php artisan config:clear` in
`backend/`, and put coturn back to loopback-only in `infra/`:
```powershell
docker compose -f docker-compose.yml up -d --force-recreate coturn
```
