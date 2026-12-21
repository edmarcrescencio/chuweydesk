// Typed wrappers around the Rust commands in src-tauri/src/commands. The UI never calls
// `invoke` directly, so a renamed command or changed payload fails type-checking here.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type Theme = "system" | "light" | "dark";
export type QualityPreset = "low_bandwidth" | "balanced" | "high_quality" | "custom";

export interface SystemInfo {
  platform: string;
  osVersion: string;
  osName: string;
  hostname: string;
  arch: string;
}

export interface AppInfo {
  name: string;
  version: string;
  system: SystemInfo;
  deviceName: string;
  logDir: string;
}

export type ServerStatus = "unconfigured" | "connecting" | "online" | "offline";

export interface ServerState {
  status: ServerStatus;
  /** Public ChuweyDesk ID, assigned by the server at registration. */
  deviceId: string | null;
  serverUrl: string | null;
  /** Why the server can't be reached, when offline. */
  message: string | null;
}

/** Tauri event carrying ServerState updates (SERVER_STATE_EVENT in lib.rs). */
export const SERVER_STATE_EVENT = "server-state";

/** Client-side session states (src-tauri/src/session/state.rs). */
export type SessionState =
  | "idle"
  | "resolving_device"
  | "requesting"
  | "awaiting_approval"
  | "approved"
  | "negotiating"
  | "connecting"
  | "connected"
  | "reconnecting"
  | "disconnecting"
  | "disconnected"
  | "failed"
  | "rejected"
  | "expired";

export interface Permissions {
  viewScreen: boolean;
  mouse: boolean;
  keyboard: boolean;
}

/** A session as the server reports it to this device. */
export interface RemoteSession {
  sessionId: string;
  status: "awaiting_approval" | "approved" | "connected" | "disconnected" | "failed" | "rejected" | "cancelled" | "expired";
  role: "requester" | "target";
  /** `unattended`: accepted by the other computer itself after a password proof. */
  accessMode: "attended" | "unattended";
  remoteDevice: { deviceId: string; deviceName: string } | null;
  permissions: Permissions;
  requestedAt: string | null;
  expiresAt: string | null;
  approvedAt: string | null;
  startedAt: string | null;
  endedAt: string | null;
  durationSeconds: number | null;
  disconnectReason: string | null;
}

export interface ConnectionsView {
  outgoing: {
    state: SessionState;
    targetId: string;
    session: RemoteSession | null;
    error: { code: string | null; message: string } | null;
  } | null;
  incoming: RemoteSession[];
  hosting: RemoteSession | null;
}

/** Unattended access as configured on this computer (no secrets). */
export interface UnattendedView {
  enabled: boolean;
  allowMouse: boolean;
  allowKeyboard: boolean;
  allowedIds: string[];
  lockedUntil: string | null;
  recentFailures: number;
}

/** Sent by the host before it shares anything in an unattended session. */
export interface UnattendedChallenge {
  salt: string;
  m: number;
  t: number;
  p: number;
  nonce: string;
}

export const CONNECTIONS_EVENT = "connections-state";
export const MEDIA_SIGNAL_EVENT = "media-signal";

/** Offer or ICE candidate from the host, relayed by the server. */
export interface MediaSignal {
  session_id: string;
  seq: number;
  type: "offer" | "candidate";
  sdp?: string;
  candidate?: RTCIceCandidateInit;
}

export interface IceServers {
  ice_servers: RTCIceServer[];
  expires_at: string;
  /** Debug: CHUWEYDESK_FORCE_RELAY=1 on this computer. */
  force_relay: boolean;
}

export interface DisplayInfo {
  id: string;
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  isPrimary: boolean;
}

export interface SavedDevice {
  deviceId: string;
  label: string;
  favorite: boolean;
  allowMouse: boolean;
  allowKeyboard: boolean;
  hasSavedPassword: boolean;
  createdAt: string;
  lastConnectedAt: string | null;
}

export interface UpsertSavedDevice {
  deviceId: string;
  label?: string | null;
  favorite?: boolean | null;
  allowMouse?: boolean | null;
  allowKeyboard?: boolean | null;
  password?: string | null;
  clearPassword?: boolean;
}

export interface Settings {
  deviceName: string | null;
  theme: Theme;
  quality: QualityPreset;
  maxFps: number;
  notifications: boolean;
  defaultAllowMouse: boolean;
  defaultAllowKeyboard: boolean;
  startAtLogin: boolean;
}

export type SettingsPatch = Partial<Settings>;

/** Error shape produced by AppError's Serialize impl in Rust. */
export interface NativeError {
  code: string;
  message: string;
}

export function errorMessage(err: unknown): string {
  if (err && typeof err === "object" && "message" in err) {
    return String((err as NativeError).message);
  }
  return String(err);
}

export const native = {
  appInfo: () => invoke<AppInfo>("app_info"),
  listDisplays: () => invoke<DisplayInfo[]>("list_displays"),
  getSettings: () => invoke<Settings>("get_settings"),
  updateSettings: (patch: SettingsPatch) => invoke<Settings>("update_settings", { patch }),
  serverState: () => invoke<ServerState>("server_state"),
  onServerState: (cb: (s: ServerState) => void): Promise<UnlistenFn> =>
    listen<ServerState>(SERVER_STATE_EVENT, (e) => cb(e.payload)),

  connectionsState: () => invoke<ConnectionsView>("connections_state"),
  onConnections: (cb: (v: ConnectionsView) => void): Promise<UnlistenFn> =>
    listen<ConnectionsView>(CONNECTIONS_EVENT, (e) => cb(e.payload)),
  /** With `password` or `useSavedPassword`, asks for unattended access (the password stays on this computer). */
  connect: (deviceId: string, mouse: boolean, keyboard: boolean, password?: string, useSavedPassword?: boolean) =>
    invoke<void>("connect_to_device", {
      deviceId,
      mouse,
      keyboard,
      password: password || null,
      useSavedPassword: useSavedPassword ?? false,
    }),
  unattendedState: () => invoke<UnattendedView>("unattended_state"),
  unattendedConfigure: (opts: { password: string | null; allowMouse: boolean; allowKeyboard: boolean; allowedIds: string[] }) =>
    invoke<UnattendedView>("unattended_configure", opts),
  unattendedDisable: () => invoke<UnattendedView>("unattended_disable"),
  viewerUnattendedProof: (sessionId: string, challenge: UnattendedChallenge, hostFingerprint: string, viewerFingerprint: string) =>
    invoke<string>("viewer_unattended_proof", { sessionId, challenge, hostFingerprint, viewerFingerprint }),
  cancelConnection: () => invoke<void>("cancel_connection"),
  dismissConnection: () => invoke<void>("dismiss_connection"),
  disconnect: () => invoke<void>("disconnect_session"),
  acceptRequest: (sessionId: string, mouse: boolean, keyboard: boolean) =>
    invoke<void>("accept_request", { sessionId, mouse, keyboard }),
  rejectRequest: (sessionId: string) => invoke<void>("reject_request", { sessionId }),
  endHostedSession: () => invoke<void>("end_hosted_session"),
  sessionHistory: () => invoke<RemoteSession[]>("session_history"),

  onMediaSignal: (cb: (s: MediaSignal) => void): Promise<UnlistenFn> =>
    listen<MediaSignal>(MEDIA_SIGNAL_EVENT, (e) => cb(e.payload)),
  viewerPendingSignals: (sessionId: string) => invoke<MediaSignal[]>("viewer_pending_signals", { sessionId }),
  viewerIceServers: (sessionId: string) => invoke<IceServers>("viewer_ice_servers", { sessionId }),
  viewerSignal: (sessionId: string, signal: Record<string, unknown>) => invoke<void>("viewer_signal", { sessionId, signal }),
  checkForUpdate: () => invoke<{ version: string; notes: string | null } | null>("check_for_update"),
  installUpdate: () => invoke<void>("install_update"),
  listSavedDevices: () => invoke<SavedDevice[]>("list_saved_devices"),
  saveDevice: (input: UpsertSavedDevice) => invoke<SavedDevice>("save_device", { input }),
  toggleFavoriteDevice: (deviceId: string) => invoke<SavedDevice>("toggle_favorite_device", { deviceId }),
  removeSavedDevice: (deviceId: string) => invoke<void>("remove_saved_device", { deviceId }),
  viewerMediaState: (sessionId: string, mediaState: "connected" | "reconnecting" | "failed") =>
    invoke<void>("viewer_media_state", { sessionId, mediaState }),
};

/** Subscribes to a Tauri event, then reads the current value, so no update is missed. */
export function subscribe<T>(listenFn: (cb: (v: T) => void) => Promise<UnlistenFn>, read: () => Promise<T>, cb: (v: T) => void): () => void {
  let unlisten: UnlistenFn | undefined;
  let cancelled = false;
  void listenFn(cb).then((fn) => {
    if (cancelled) {
      fn();
      return;
    }
    unlisten = fn;
    void read().then((v) => !cancelled && cb(v));
  });
  return () => {
    cancelled = true;
    unlisten?.();
  };
}
