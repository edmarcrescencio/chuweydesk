import { useCallback, useEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Activity, Eye, Loader2, Maximize, Minimize, Monitor, MousePointer2, PhoneOff, ScanLine, Square, Volume2, VolumeX } from "lucide-react";
import { RemoteAudioPlayer } from "../lib/audioPlayer";
import { sdpFingerprint } from "../lib/unattended";
import { errorMessage, native, type ConnectionsView, type MediaSignal } from "../lib/native";
import { formatDeviceId } from "../lib/deviceId";
import { formatDuration } from "../lib/sessions";
import { rateQuality, summarize, type MediaStats, type StatsSample } from "../lib/mediaStats";
import { toRemote, toRemoteClamped, wheelUnits } from "../lib/inputMapping";
import { Button, cx } from "./ui";

type Outgoing = NonNullable<ConnectionsView["outgoing"]>;

/** States in which the session view replaces the dashboard. */
export const VIEWER_STATES = ["approved", "negotiating", "connecting", "connected", "reconnecting"] as const;

/**
 * Workflow 4: the remote screen. The host (native Rust) offers an H.264 track; this
 * WebView2 RTCPeerConnection answers, decodes in hardware and renders into <video>.
 */
export function SessionViewer({ outgoing }: { outgoing: Outgoing }) {
  const sessionId = outgoing.session?.sessionId;
  const videoRef = useRef<HTMLVideoElement>(null);
  const surfaceRef = useRef<HTMLDivElement>(null);
  const [stream, setStream] = useState<MediaStream | null>(null);
  const [stats, setStats] = useState<MediaStats | null>(null);
  const [connectedAt, setConnectedAt] = useState<number | null>(null);
  const [fit, setFit] = useState(true);
  const [fullscreen, setFullscreen] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [channel, setChannel] = useState<RTCDataChannel | null>(null);
  const [displays, setDisplays] = useState<RemoteDisplay[]>([]);
  const [activeDisplay, setActiveDisplay] = useState<string | null>(null);
  const [hostStats, setHostStats] = useState<{ cpu: number; memMb: number; encodeMs: number } | null>(null);
  const [audioMuted, setAudioMuted] = useState(false);
  const [audioVolume, setAudioVolume] = useState(1);
  const [showStats, setShowStats] = useState(false);
  const audioPlayerRef = useRef<RemoteAudioPlayer | null>(null);
  const mouseChannelRef = useRef<RTCDataChannel | null>(null);

  useEffect(() => {
    const player = new RemoteAudioPlayer();
    audioPlayerRef.current = player;
    return () => {
      player.close();
      audioPlayerRef.current = null;
    };
  }, [sessionId]);

  useEffect(() => {
    audioPlayerRef.current?.setMuted(audioMuted);
    if (channel?.readyState === "open") {
      channel.send(JSON.stringify({ t: "audio", muted: audioMuted }));
    }
  }, [audioMuted, channel]);

  useEffect(() => {
    audioPlayerRef.current?.setVolume(audioVolume);
  }, [audioVolume]);

  // Host → viewer messages on the input channel: monitor list and active monitor. The
  // handler is attached the moment the channel appears (inside useViewerPeer), because
  // the host sends the list immediately on open.
  const onChannelMessage = useCallback((raw: string) => {
    try {
      const msg = JSON.parse(raw);
      if (msg.t === "displays") {
        setDisplays(msg.displays);
        setActiveDisplay(msg.active);
      } else if (msg.t === "active") {
        setActiveDisplay(msg.id);
      } else if (msg.t === "stats") {
        setHostStats({ cpu: Number(msg.cpu), memMb: Number(msg.mem_mb), encodeMs: Number(msg.encode_ms) });
      }
    } catch {
      /* ignore malformed */
    }
  }, []);

  useViewerPeer(sessionId ?? null, setStream, setStats, setConnectedAt, setError, setChannel, onChannelMessage, audioPlayerRef, mouseChannelRef);

  const permissions = outgoing.session?.permissions;
  const canMouse = !!permissions?.mouse;
  const canKeyboard = !!permissions?.keyboard;
  useRemoteInput(videoRef, surfaceRef, channel, mouseChannelRef, canMouse, canKeyboard);

  useEffect(() => {
    if (videoRef.current && stream) videoRef.current.srcObject = stream;
  }, [stream]);

  // Leave full screen when the session ends.
  useEffect(() => () => void getCurrentWindow().setFullscreen(false), []);

  async function toggleFullscreen() {
    const next = !fullscreen;
    await getCurrentWindow().setFullscreen(next);
    setFullscreen(next);
  }

  async function disconnect() {
    try {
      await native.disconnect();
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  const device = outgoing.session?.remoteDevice;
  const connected = outgoing.state === "connected";
  const quality = stats ? rateQuality(stats) : "unknown";

  return (
    <div className="fixed inset-0 z-40 flex flex-col bg-[#070a10] text-[#eef2f9]">
      <div className="flex h-12 shrink-0 items-center gap-3 border-b border-white/10 bg-[#0d121c]/95 px-3.5 text-[12.5px] backdrop-blur-md">
        <div className="flex min-w-0 items-center gap-2">
          <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg bg-white/8 text-blue-400">
            <Monitor className="h-4 w-4" />
          </span>
          <span className="truncate font-semibold">{device?.deviceName ?? formatDeviceId(outgoing.targetId)}</span>
          <span className="hidden font-mono text-[11.5px] text-white/45 sm:inline">{formatDeviceId(outgoing.targetId)}</span>
        </div>

        <QualityBadge quality={quality} connected={connected} reconnecting={outgoing.state === "reconnecting"} />

        {stats && connected && showStats && (
          <div className="hidden items-center gap-1.5 font-mono text-[11px] text-white/65 md:flex">
            <span className="rounded-md border border-white/10 bg-white/5 px-2 py-0.5">{stats.fps ?? "–"} fps</span>
            <span className="rounded-md border border-white/10 bg-white/5 px-2 py-0.5">{stats.bitrateKbps ?? "–"} kbps</span>
            <span className="rounded-md border border-white/10 bg-white/5 px-2 py-0.5">{stats.rttMs ?? "–"} ms</span>
            {stats.path && (
              <span
                className={cx(
                  "rounded-md border px-2 py-0.5 uppercase",
                  stats.path === "direct"
                    ? "border-emerald-500/30 bg-emerald-500/15 text-emerald-300"
                    : "border-amber-500/30 bg-amber-500/15 text-amber-300",
                )}
              >
                {stats.path}
              </span>
            )}
            {stats.width ? <span className="hidden text-white/45 xl:inline">{stats.width}×{stats.height}</span> : null}
            {hostStats && (
              <span className="hidden text-white/45 2xl:inline">
                · CPU {hostStats.cpu}% · {hostStats.encodeMs.toFixed(1)} ms
              </span>
            )}
          </div>
        )}

        <span
          className="hidden items-center gap-1.5 rounded-md border border-white/10 bg-white/5 px-2 py-0.5 text-[11.5px] text-white/75 lg:inline-flex"
          title={canMouse || canKeyboard ? "Click the screen, then use your mouse and keyboard" : "The other person allowed viewing only"}
        >
          {canMouse || canKeyboard ? <MousePointer2 className="h-3.5 w-3.5 text-blue-400" /> : <Eye className="h-3.5 w-3.5 text-white/60" />}
          {canMouse && canKeyboard ? "Control" : canMouse ? "Mouse only" : canKeyboard ? "Keyboard only" : "View only"}
        </span>

        <span className="ml-auto font-mono text-[12px] text-white/55">{connectedAt ? <Elapsed since={connectedAt} /> : ""}</span>

        {displays.length > 1 && channel && (
          <select
            aria-label="Remote monitor"
            value={activeDisplay ?? ""}
            onChange={(e) => channel.readyState === "open" && channel.send(JSON.stringify({ t: "disp", id: e.target.value }))}
            className="h-8 rounded-lg border border-white/15 bg-white/8 px-2.5 text-[12px] text-white focus:border-blue-400 focus:outline-none"
          >
            {displays.map((d) => (
              <option key={d.id} value={d.id} className="text-black">
                {d.name}
                {d.primary ? " (main)" : ""} · {d.width}×{d.height}
              </option>
            ))}
          </select>
        )}
        <div className="flex items-center gap-1.5 rounded-lg border border-white/10 bg-white/5 px-2 py-1">
          <button
            type="button"
            onClick={() => {
              audioPlayerRef.current?.resume();
              setAudioMuted((m) => !m);
            }}
            title={audioMuted ? "Unmute remote audio" : "Mute remote audio"}
            aria-label={audioMuted ? "Unmute remote audio" : "Mute remote audio"}
            className="flex h-6 w-6 items-center justify-center rounded text-white/80 transition-colors hover:text-white"
          >
            {audioMuted || audioVolume === 0 ? <VolumeX className="h-4 w-4 text-white/50" /> : <Volume2 className="h-4 w-4 text-emerald-400" />}
          </button>
          <input
            type="range"
            min={0}
            max={1}
            step={0.05}
            value={audioMuted ? 0 : audioVolume}
            aria-label="Remote audio volume"
            onChange={(e) => {
              const v = Number(e.target.value);
              audioPlayerRef.current?.resume();
              setAudioVolume(v);
              if (v > 0 && audioMuted) setAudioMuted(false);
            }}
            className="hidden h-1 w-16 accent-blue-500 sm:block"
          />
        </div>
        <Button
          variant="ghost"
          className={cx("hidden h-8 px-2 md:inline-flex", showStats ? "bg-white/12 text-blue-300" : "text-white/70 hover:bg-white/10 hover:text-white")}
          onClick={() => setShowStats((s) => !s)}
          title={showStats ? "Hide technical stats" : "Show technical stats (FPS, speed, latency)"}
          aria-label="Toggle technical stats"
        >
          <Activity className="h-3.5 w-3.5" />
        </Button>
        <Button variant="ghost" className="h-8 px-2.5 text-white/80 hover:bg-white/10 hover:text-white" onClick={() => setFit(!fit)} title={fit ? "Original size" : "Fit to window"}>
          {fit ? <Square className="h-3.5 w-3.5" /> : <ScanLine className="h-3.5 w-3.5" />}
          <span className="hidden lg:inline">{fit ? "1:1" : "Fit"}</span>
        </Button>
        <Button variant="ghost" className="h-8 px-2 text-white/80 hover:bg-white/10 hover:text-white" onClick={() => void toggleFullscreen()} title="Full screen">
          {fullscreen ? <Minimize className="h-4 w-4" /> : <Maximize className="h-4 w-4" />}
        </Button>
        <Button variant="danger" className="h-8 px-3 text-[12px]" onClick={() => void disconnect()}>
          <PhoneOff className="h-3.5 w-3.5" /> Disconnect
        </Button>
      </div>

      <div
        ref={surfaceRef}
        tabIndex={0}
        aria-label="Remote screen"
        onPointerDown={() => audioPlayerRef.current?.resume()}
        onKeyDown={() => audioPlayerRef.current?.resume()}
        className={cx("relative min-h-0 flex-1 outline-none", fit ? "overflow-hidden" : "overflow-auto")}
      >
        <video
          ref={videoRef}
          autoPlay
          playsInline
          muted
          className={cx(
            fit ? "h-full w-full object-contain" : "max-w-none",
            !stream && "invisible",
            canMouse && connected && stream && "cursor-none",
          )}
        />
        {!connected && (
          <div className="absolute inset-0 flex flex-col items-center justify-center gap-3 text-[13px] text-white/70">
            <Loader2 className="h-6 w-6 animate-spin" />
            {outgoing.state === "reconnecting" ? "Connection interrupted — reconnecting…" : "Establishing a secure connection…"}
          </div>
        )}
        {error && <div className="absolute bottom-3 left-3 rounded bg-black/70 px-3 py-1.5 text-[12px] text-red-300">{error}</div>}
      </div>
    </div>
  );
}

interface RemoteDisplay {
  id: string;
  name: string;
  width: number;
  height: number;
  primary: boolean;
}

/**
 * Captures mouse, wheel and keyboard over the remote screen and sends them immediately.
 * Pointer moves use leading-edge + 8 ms trailing coalescing over the unordered `mouse`
 * channel (4-byte binary, zero head-of-line blocking), falling back to `input` JSON.
 * Clicks, keys, and wheel go immediately over the reliable `input` channel.
 */
function useRemoteInput(
  videoRef: React.RefObject<HTMLVideoElement | null>,
  surfaceRef: React.RefObject<HTMLDivElement | null>,
  channel: RTCDataChannel | null,
  mouseChannelRef: React.RefObject<RTCDataChannel | null>,
  canMouse: boolean,
  canKeyboard: boolean,
) {
  useEffect(() => {
    const surface = surfaceRef.current;
    const video = videoRef.current;
    if (!surface || !video || !channel || (!canMouse && !canKeyboard)) return;

    const send = (msg: object) => {
      if (channel.readyState === "open" && channel.bufferedAmount < 256 * 1024) channel.send(JSON.stringify(msg));
    };

    const movePacket = new Uint8Array(4);
    const sendMove = (p: { x: number; y: number }) => {
      const mouseDc = mouseChannelRef.current;
      if (mouseDc && mouseDc.readyState === "open") {
        if (mouseDc.bufferedAmount < 16 * 1024) {
          movePacket[0] = (p.x >> 8) & 0xff;
          movePacket[1] = p.x & 0xff;
          movePacket[2] = (p.y >> 8) & 0xff;
          movePacket[3] = p.y & 0xff;
          mouseDc.send(movePacket);
        }
        return;
      }
      send({ t: "mv", ...p });
    };

    // Cache video bounding rect to avoid synchronous layout reflows on every pointermove.
    let cachedRect = video.getBoundingClientRect();
    const updateRect = () => {
      cachedRect = video.getBoundingClientRect();
    };
    const ro = new ResizeObserver(updateRect);
    ro.observe(video);
    ro.observe(surface);
    window.addEventListener("resize", updateRect);
    surface.addEventListener("scroll", updateRect, { passive: true });

    const at = (e: PointerEvent | MouseEvent, clamp = false) =>
      (clamp ? toRemoteClamped : toRemote)(e.clientX, e.clientY, cachedRect, video.videoWidth, video.videoHeight);

    const MOVE_INTERVAL_MS = 8; // 125 Hz cap, 0 ms leading-edge delay
    let lastMoveSent = 0;
    let pendingMove: { x: number; y: number } | null = null;
    let moveTimer: ReturnType<typeof setTimeout> | null = null;
    let buttons = 0;

    const cancelPendingMove = () => {
      pendingMove = null;
      if (moveTimer !== null) {
        clearTimeout(moveTimer);
        moveTimer = null;
      }
    };

    const onMove = (e: PointerEvent) => {
      const p = at(e, buttons !== 0);
      if (!p) return;
      const now = performance.now();
      const elapsed = now - lastMoveSent;
      if (elapsed >= MOVE_INTERVAL_MS) {
        cancelPendingMove();
        lastMoveSent = now;
        sendMove(p);
      } else {
        pendingMove = p;
        if (moveTimer === null) {
          moveTimer = setTimeout(() => {
            moveTimer = null;
            if (pendingMove) {
              lastMoveSent = performance.now();
              sendMove(pendingMove);
              pendingMove = null;
            }
          }, MOVE_INTERVAL_MS - elapsed);
        }
      }
    };
    const onDown = (e: PointerEvent) => {
      surface.focus();
      updateRect();
      const p = at(e);
      if (!p || e.button > 2) return;
      e.preventDefault();
      surface.setPointerCapture(e.pointerId);
      buttons |= 1 << e.button;
      cancelPendingMove();
      send({ t: "mb", b: e.button, d: true, ...p });
    };
    const onUp = (e: PointerEvent) => {
      if (!(buttons & (1 << e.button))) return;
      buttons &= ~(1 << e.button);
      const p = at(e, true);
      if (!p) return;
      cancelPendingMove();
      send({ t: "mb", b: e.button, d: false, ...p });
    };
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      send({ t: "wh", dx: -wheelUnits(e.deltaX, e.deltaMode), dy: wheelUnits(e.deltaY, e.deltaMode) });
    };
    const onKey = (e: KeyboardEvent) => {
      // Everything goes to the remote computer while the screen has focus, including
      // shortcuts like Ctrl+C or Alt+F4. (Ctrl+Alt+Del and Win+L are handled by this
      // computer's OS and can't be forwarded.)
      e.preventDefault();
      e.stopPropagation();
      if (e.code) send({ t: "k", code: e.code, d: e.type === "keydown" });
    };
    const releaseAll = () => {
      buttons = 0;
      cancelPendingMove();
      send({ t: "rel" });
    };
    const noMenu = (e: Event) => e.preventDefault();

    if (canMouse) {
      surface.addEventListener("pointermove", onMove);
      surface.addEventListener("pointerdown", onDown);
      surface.addEventListener("pointerup", onUp);
      surface.addEventListener("wheel", onWheel, { passive: false });
      surface.addEventListener("contextmenu", noMenu);
    }
    if (canKeyboard) {
      surface.addEventListener("keydown", onKey);
      surface.addEventListener("keyup", onKey);
    }
    surface.addEventListener("blur", releaseAll);
    window.addEventListener("blur", releaseAll);
    surface.focus();

    return () => {
      releaseAll();
      ro.disconnect();
      window.removeEventListener("resize", updateRect);
      surface.removeEventListener("scroll", updateRect);
      surface.removeEventListener("pointermove", onMove);
      surface.removeEventListener("pointerdown", onDown);
      surface.removeEventListener("pointerup", onUp);
      surface.removeEventListener("wheel", onWheel);
      surface.removeEventListener("contextmenu", noMenu);
      surface.removeEventListener("keydown", onKey);
      surface.removeEventListener("keyup", onKey);
      surface.removeEventListener("blur", releaseAll);
      window.removeEventListener("blur", releaseAll);
    };
  }, [videoRef, surfaceRef, channel, mouseChannelRef, canMouse, canKeyboard]);
}

function QualityBadge({ quality, connected, reconnecting }: { quality: string; connected: boolean; reconnecting: boolean }) {
  const color = reconnecting ? "bg-amber-400" : !connected ? "bg-white/30" : quality === "good" ? "bg-green-400" : quality === "fair" ? "bg-amber-400" : quality === "poor" ? "bg-red-400" : "bg-white/30";
  const label = reconnecting ? "Reconnecting" : !connected ? "Connecting" : quality === "unknown" ? "Connected" : `${quality[0].toUpperCase()}${quality.slice(1)} connection`;
  return (
    <span className="flex items-center gap-1.5 text-white/70">
      <span className={cx("h-2 w-2 rounded-full", color)} /> {label}
    </span>
  );
}

function Elapsed({ since }: { since: number }) {
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, []);
  return <>{formatDuration(Math.floor((now - since) / 1000))}</>;
}

/**
 * Owns the RTCPeerConnection for one session: answers the host's offer, trickles ICE
 * both ways through the backend, reports state to Rust, and polls stats.
 */
function useViewerPeer(
  sessionId: string | null,
  setStream: (s: MediaStream) => void,
  setStats: (s: MediaStats) => void,
  setConnectedAt: (t: number) => void,
  setError: (e: string | null) => void,
  setChannel: (c: RTCDataChannel | null) => void,
  onChannelMessage: (raw: string) => void,
  audioPlayerRef: React.RefObject<RemoteAudioPlayer | null>,
  mouseChannelRef: React.RefObject<RTCDataChannel | null>,
) {
  useEffect(() => {
    if (!sessionId) return;
    let pc: RTCPeerConnection | null = null;
    let closed = false;
    let lastSeq = 0;
    let haveRemote = false;
    const pending: RTCIceCandidateInit[] = [];
    const queue: MediaSignal[] = [];
    let working = false;
    let statsTimer: ReturnType<typeof setInterval> | undefined;
    let prevSample: StatsSample | null = null;
    let unlisten: (() => void) | undefined;

    async function handle(sig: MediaSignal) {
      if (!pc) return;
      if (sig.type === "offer" && sig.sdp) {
        await pc.setRemoteDescription({ type: "offer", sdp: sig.sdp });
        haveRemote = true;
        for (const c of pending.splice(0)) await pc.addIceCandidate(c).catch(() => undefined);
        const answer = await pc.createAnswer();
        await pc.setLocalDescription(answer);
        await native.viewerSignal(sessionId!, { type: "answer", sdp: answer.sdp });
      } else if (sig.type === "candidate" && sig.candidate) {
        if (!sig.candidate.candidate) return;
        if (haveRemote) await pc.addIceCandidate(sig.candidate).catch(() => undefined);
        else pending.push(sig.candidate);
      }
    }

    // Signals are processed strictly in order; duplicates (event + replay) are skipped.
    function enqueue(sig: MediaSignal) {
      if (sig.session_id !== sessionId || sig.seq <= lastSeq) return;
      lastSeq = sig.seq;
      queue.push(sig);
      void drain();
    }
    async function drain() {
      if (working) return;
      working = true;
      try {
        while (queue.length && !closed) await handle(queue.shift()!);
      } catch (e) {
        setError(errorMessage(e));
        void native.viewerMediaState(sessionId!, "failed");
      } finally {
        working = false;
      }
    }

    (async () => {
      try {
        const { ice_servers, force_relay } = await native.viewerIceServers(sessionId);
        if (closed) return;
        pc = new RTCPeerConnection({ iceServers: ice_servers, bundlePolicy: "max-bundle", iceTransportPolicy: force_relay ? "relay" : "all" });
        pc.addTransceiver("video", { direction: "recvonly" });
        pc.ontrack = (e) => {
          // Minimize Chromium/WebView2 WebRTC jitter-buffer playout delay for real-time control.
          const receiver = e.receiver as RTCRtpReceiver & {
            playoutDelayHint?: number;
            jitterBufferTarget?: number | null;
          };
          if ("playoutDelayHint" in receiver) receiver.playoutDelayHint = 0;
          if ("jitterBufferTarget" in receiver) receiver.jitterBufferTarget = 0;
          setStream(e.streams[0] ?? new MediaStream([e.track]));
        };
        pc.ondatachannel = (e) => {
          if (e.channel.label === "mouse") {
            const mouseDc = e.channel;
            mouseDc.binaryType = "arraybuffer";
            mouseDc.onopen = () => {
              mouseChannelRef.current = mouseDc;
            };
            mouseDc.onclose = () => {
              if (mouseChannelRef.current === mouseDc) mouseChannelRef.current = null;
            };
            if (mouseDc.readyState === "open") mouseChannelRef.current = mouseDc;
            return;
          }
          if (e.channel.label === "audio") {
            const audioDc = e.channel;
            audioDc.binaryType = "arraybuffer";
            audioDc.onmessage = (m) => {
              if (m.data instanceof ArrayBuffer) {
                audioPlayerRef.current?.pushPacket(m.data);
              }
            };
            return;
          }
          if (e.channel.label !== "input") return;
          const channel = e.channel;
          channel.onmessage = (m) => {
            const raw = String(m.data);
            // Unattended sessions: the host shares nothing until we prove the password.
            let msg: { t?: string; salt?: string; m?: number; t_cost?: number; p?: number; nonce?: string } | null = null;
            try {
              msg = JSON.parse(raw);
            } catch {
              /* not JSON: let the normal handler ignore it */
            }
            if (msg?.t === "auth_challenge") {
              const hostFp = sdpFingerprint(pc?.remoteDescription?.sdp);
              const viewerFp = sdpFingerprint(pc?.localDescription?.sdp);
              if (!hostFp || !viewerFp) {
                setError("Could not verify the secure connection for unattended access.");
                return;
              }
              const challenge = { salt: String(msg.salt), m: Number(msg.m), t: Number(msg.t_cost), p: Number(msg.p), nonce: String(msg.nonce) };
              native
                .viewerUnattendedProof(sessionId, challenge, hostFp, viewerFp)
                .then((proof) => channel.send(JSON.stringify({ t: "auth", proof })))
                .catch((err) => setError(errorMessage(err)));
              return;
            }
            if (msg?.t === "auth_failed") {
              setError("The unattended access password was not accepted.");
              return;
            }
            if (msg?.t === "auth_ok") return;
            onChannelMessage(raw);
          };
          channel.onopen = () => setChannel(channel);
          channel.onclose = () => setChannel(null);
          if (channel.readyState === "open") setChannel(channel);
        };
        pc.onicecandidate = (e) => {
          void native.viewerSignal(sessionId, { type: "candidate", candidate: e.candidate ? e.candidate.toJSON() : { candidate: "" } }).catch(() => undefined);
        };
        pc.onconnectionstatechange = () => {
          const state = pc?.connectionState;
          if (state === "connected") {
            setConnectedAt(Date.now());
            void native.viewerMediaState(sessionId, "connected");
          } else if (state === "disconnected") {
            void native.viewerMediaState(sessionId, "reconnecting");
          } else if (state === "failed") {
            void native.viewerMediaState(sessionId, "failed");
          }
        };
        statsTimer = setInterval(async () => {
          if (!pc) return;
          const report = await pc.getStats();
          const { stats, sample } = summarize([...report.values()], prevSample);
          prevSample = sample;
          setStats(stats);
        }, 1000);

        unlisten = await native.onMediaSignal(enqueue);
        for (const sig of await native.viewerPendingSignals(sessionId)) enqueue(sig);
      } catch (e) {
        setError(errorMessage(e));
      }
    })();

    return () => {
      closed = true;
      unlisten?.();
      clearInterval(statsTimer);
      mouseChannelRef.current = null;
      pc?.close();
      pc = null;
    };
  }, [sessionId, setStream, setStats, setConnectedAt, setError, setChannel, onChannelMessage, mouseChannelRef]);
}
