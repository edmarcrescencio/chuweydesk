# Windows native integration

All OS calls live in `apps/desktop/src-tauri/src/platform/` and use the `windows`
crate (0.101). Every `unsafe` block carries a `SAFETY:` comment.

## System information and displays (`platform/windows.rs`)

| Need | API | Notes |
|---|---|---|
| OS version | `RtlGetVersion` (ntdll) | `GetVersionEx` lies without a manifest; build ≥ 22000 ⇒ Windows 11 |
| Host name | `GetComputerNameExW(ComputerNameDnsHostname)` | default device name |
| Monitors | `EnumDisplayMonitors` + `GetMonitorInfoW(MONITORINFOEXW)` | Tauri makes the process per-monitor-DPI-aware v2, so rectangles are physical pixels; coordinates can be negative (monitors left of/above the primary) |

## Screen capture (`platform/capture_windows.rs`) — DXGI Desktop Duplication

Chosen over Windows Graphics Capture because it needs no WinRT activation, delivers
frames only when the desktop changes, and gives the whole output directly.

```
CreateDXGIFactory1 → EnumAdapters1 → EnumOutputs  (match \\.\DISPLAYn, or the primary at 0,0)
D3D11CreateDevice(adapter, BGRA support)
IDXGIOutput1::DuplicateOutput(device)          → IDXGIOutputDuplication
loop:
  AcquireNextFrame(timeout = 1/fps)             → IDXGIResource (GPU texture)
    WAIT_TIMEOUT  → nothing changed
    ACCESS_LOST   → recreate duplication (mode change, full-screen app, desktop switch)
  CopyResource → staging texture (USAGE_STAGING, CPU_ACCESS_READ)
  ReleaseFrame                                    (as early as possible)
  Map(staging) → copy RowPitch-strided rows → tightly packed BGRA → Unmap
```

- **Cursor:** Desktop Duplication does not draw the pointer. The pipeline reads
  `GetCursorInfo` each frame and draws a standard arrow at the real position
  (`media/frame.rs`). Custom cursor shapes (I-beam, resize) are not reproduced yet.
- **Secure desktop:** UAC prompts, the lock screen and Ctrl+Alt+Del run on a desktop a
  normal user process cannot duplicate. Capture pauses (the viewer keeps the last image)
  and resumes afterwards. ChuweyDesk deliberately does **not** run as SYSTEM or try to
  bypass this boundary.
- **Rotation/HDR:** rotated outputs and HDR (non-BGRA8 formats) are not handled yet.
- **Threading:** D3D objects are created and used only on the `chuweydesk-capture`
  thread.

## Encoding (`media/encoder.rs`, `platform/encoder_mf.rs`, `media/pipeline.rs`)

| Step | Implementation |
|---|---|
| Scale | 2×2 box downscale until the width fits the preset (`max_width`) |
| Even size | crop to even width/height (4:2:0) |
| Colour | BGRA → NV12 (BT.601 limited range), `frame::bgra_to_nv12` |
| Codec | Windows Media Foundation H.264 encoder MFT, Baseline profile, low-latency mode |
| Rate control | low-delay VBR with peak = preset bitrate (falls back to peak-constrained VBR, then CBR) |
| Keyframes | IDR at start and every 2 s; idle screens re-encode the last frame for it |
| Pacing | frames only on change, capped at the preset fps; bounded channel (2) gives back-pressure |

Presets (`StreamSettings::for_preset`): low bandwidth 15 fps / 1 Mbps / ≤1280 px wide;
balanced 30 fps / 2.5 Mbps / ≤1920 px; high quality 30 fps / 6 Mbps / ≤2560 px; custom
= chosen fps / 3 Mbps / ≤1920 px. The **viewer's** preset is sent with its answer and
applied by the host.

### Encoder selection (`encoder::create`)
1. **Hardware MFT** (`MFT_ENUM_FLAG_HARDWARE`): Intel Quick Sync, NVIDIA NVENC, AMD AMF —
   whatever the GPU driver registers. These are *asynchronous* MFTs: unlocked with
   `MF_TRANSFORM_ASYNC_UNLOCK` and driven by `METransformNeedInput` /
   `METransformHaveOutput` events.
2. **Microsoft "H264 Encoder MFT"** (software, synchronous), part of Windows. Missing on
   Windows "N" editions unless the Media Feature Pack is installed.
3. **OpenH264**, only in builds with the opt-in `openh264` Cargo feature (comparison
   tests). Never enabled for distributed builds.

`CHUWEYDESK_ENCODER=hardware|software|openh264` forces one for testing. The chosen encoder
is logged (`video encoder selected`). If none is available, screen sharing fails with
an error and the session ends instead of streaming nothing.

Details: SPS/PPS are cached and re-inserted before any IDR that lacks them, so a viewer
can always start at a keyframe. A resolution change (display switch) rebuilds the MFT,
because media types are fixed once streaming starts. Media Foundation objects are created,
used and released on the capture thread (COM MTA).

**Licensing:** H.264 encoding uses the codecs Windows and the GPU driver provide, which are
licensed through them. The self-compiled OpenH264 is no longer part of the app (Cisco's
patent coverage applies only to binaries Cisco distributes).

## Input injection (`platform/input_windows.rs`, `media/input.rs`)

```
viewer pointer/key event ─► {"t":"mv"|"mb"|"wh"|"k"|"rel", …} on the "input" data channel
  ─► InputGate (permissions, bounds, rate, held-key tracking)
  ─► WindowsInjector ─► SendInput
```

| Event | Wire message | Injection |
|---|---|---|
| Move | `{"t":"mv","x":0..65535,"y":0..65535}` (normalised to the shared monitor) | monitor pixel → `MOUSEEVENTF_MOVE \| ABSOLUTE \| VIRTUALDESK`, 0..65535 over the virtual desktop (`GetSystemMetrics(SM_*VIRTUALSCREEN)`, re-read each move) |
| Button | `{"t":"mb","b":0\|1\|2,"d":bool,"x","y"}` | move, then `LEFT/MIDDLE/RIGHT DOWN/UP` |
| Wheel | `{"t":"wh","dx","dy"}` (120 = one notch, clamped ±1200) | `MOUSEEVENTF_WHEEL` / `HWHEEL` |
| Key | `{"t":"k","code":"KeyA","d":bool}` (`KeyboardEvent.code`) | set-1 scan code + `KEYEVENTF_SCANCODE` (+ `EXTENDEDKEY` for E0 keys) |
| Release | `{"t":"rel"}` | key-up / button-up for everything held |

- **Layout:** physical scan codes are sent, so the controlled computer's keyboard layout
  produces the characters (as with a local keyboard). IME composition and dead keys
  follow the remote layout.
- **Multi-monitor:** positions are relative to the monitor being shared and mapped onto
  its rectangle in virtual-desktop coordinates (negative origins included), so a viewer
  can never address another monitor.
- **Held keys:** the gate remembers pressed keys/buttons; `rel` (viewer lost focus), the
  channel closing, and session end release them, so nothing stays stuck.
- **Limits:** UIPI blocks injection into elevated windows (admin apps, UAC) — by design;
  Ctrl+Alt+Del (secure attention sequence) cannot be injected by applications; shortcuts
  the viewer's own OS intercepts (Win+L, Ctrl+Alt+Del, Alt+Tab on some setups) never
  reach the viewer and so aren't forwarded.

## Monitor selection

The host enumerates displays (`EnumDisplayMonitors`) and sends
`{"t":"displays","displays":[{id,name,width,height,primary}],"active":id}` when the input
channel opens. The viewer's picker sends `{"t":"disp","id":"\\.\DISPLAY2"}`; the host
validates the id, restarts capture on that output, re-targets input mapping, and confirms
with `{"t":"active","id":…}`.
