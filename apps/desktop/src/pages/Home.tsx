import { useEffect, useMemo, useRef, useState } from "react";
import {
  ArrowDownLeft,
  ArrowRight,
  ArrowUpRight,
  Bookmark,
  Check,
  Clock3,
  Copy,
  Eye,
  EyeOff,
  HelpCircle,
  Inbox,
  KeyRound,
  Keyboard,
  Loader2,
  MousePointer2,
  ShieldCheck,
  SlidersHorizontal,
  Star,
  X,
} from "lucide-react";
import { useApp, type ServerStatus } from "../state/AppContext";
import { errorMessage, native, type ConnectionsView, type RemoteSession, type SavedDevice } from "../lib/native";
import { formatDeviceId, formatPartialDeviceId, parseDeviceId } from "../lib/deviceId";
import { describeOutgoing, describeResult, formatDuration, useCountdown } from "../lib/sessions";
import { Badge, Button, EmptyState, Panel, StatusBadge, Toggle, cx, type BadgeTone } from "../components/ui";

export function HomePage({
  prefillId,
  onPrefillConsumed,
  onOpenSettings,
  onOpenSessions,
}: {
  prefillId?: string | null;
  onPrefillConsumed?: () => void;
  onOpenSettings: () => void;
  onOpenSessions: () => void;
}) {
  const { info, deviceId, serverStatus, serverMessage, connections, savedDevices, toggleFavoriteDevice, refreshSavedDevices } = useApp();
  const [copied, setCopied] = useState(false);
  const [quickFillId, setQuickFillId] = useState<string | null>(null);

  const favorites = useMemo(() => savedDevices.filter((d) => d.favorite), [savedDevices]);
  const out = connections.outgoing;
  const canConnect =
    serverStatus === "online" && (out === null || ["failed", "rejected", "expired", "disconnected"].includes(out.state));

  async function copyId() {
    if (!deviceId) return;
    await navigator.clipboard.writeText(deviceId);
    setCopied(true);
    setTimeout(() => setCopied(false), 1800);
  }

  async function quickConnectSaved(device: SavedDevice) {
    if (!canConnect) return;
    try {
      await native.connect(device.deviceId, device.allowMouse, device.allowKeyboard, undefined, device.hasSavedPassword);
      void refreshSavedDevices();
    } catch {
      setQuickFillId(device.deviceId);
    }
  }

  return (
    <div className="grid gap-6 xl:grid-cols-[minmax(0,1fr)_350px]">
      <div className="flex min-w-0 flex-col gap-6">
        <ConnectPanel
          serverStatus={serverStatus}
          serverMessage={serverMessage}
          ownId={deviceId}
          connections={connections}
          prefillId={prefillId ?? quickFillId}
          onPrefillConsumed={() => {
            onPrefillConsumed?.();
            setQuickFillId(null);
          }}
        />

        {favorites.length > 0 && (
          <Panel title="Favorites" icon={Star} aside={<Badge tone="warning">{favorites.length}</Badge>}>
            <div className="grid gap-3 p-4 sm:grid-cols-2">
              {favorites.map((d) => (
                <div
                  key={d.deviceId}
                  className="flex flex-col justify-between gap-3 rounded-xl border border-line bg-surface-2/40 p-3.5 transition-colors hover:border-line-strong"
                >
                  <div className="flex items-start justify-between gap-2">
                    <div className="min-w-0">
                      <div className="truncate text-[13.5px] font-semibold text-fg">{d.label}</div>
                      <div className="mt-0.5 font-mono text-[12px] text-muted">{formatDeviceId(d.deviceId)}</div>
                    </div>
                    <button
                      type="button"
                      title="Remove from favorites"
                      aria-label={`Unstar ${d.label}`}
                      onClick={() => void toggleFavoriteDevice(d.deviceId)}
                      className="flex h-7 w-7 shrink-0 items-center justify-center rounded-md text-warning transition-colors hover:bg-surface-2"
                    >
                      <Star className="h-4 w-4 fill-current" />
                    </button>
                  </div>
                  <div className="flex items-center justify-between gap-2">
                    {d.hasSavedPassword ? (
                      <Badge tone="success">
                        <KeyRound className="h-3 w-3" /> Password saved
                      </Badge>
                    ) : (
                      <Badge tone="neutral">Ask first</Badge>
                    )}
                    <Button
                      variant="primary"
                      className="h-8 px-3 text-[12px]"
                      disabled={!canConnect}
                      onClick={() => void quickConnectSaved(d)}
                    >
                      Connect
                    </Button>
                  </div>
                </div>
              ))}
            </div>
          </Panel>
        )}

        <RecentConnections
          onShowAll={onOpenSessions}
          onFillDevice={(id) => setQuickFillId(id)}
          refreshKey={`${connections.outgoing?.state ?? ""}|${connections.outgoing?.session?.status ?? ""}|${connections.hosting?.sessionId ?? ""}|${connections.incoming.map((r) => r.sessionId).join(",")}`}
        />
      </div>

      <div className="flex flex-col gap-6">
        {/* Sculptural This Device Identity Card */}
        <section className="card-shadow overflow-hidden rounded-xl border border-line bg-surface">
          <div
            className="border-b border-line px-5 py-4"
            style={{
              background:
                "linear-gradient(135deg, color-mix(in srgb, var(--c-accent) 11%, var(--c-surface)), var(--c-surface) 70%)",
            }}
          >
            <div className="flex items-center justify-between gap-2">
              <span className="font-mono text-[11px] font-semibold uppercase tracking-[0.09em] text-muted">This computer</span>
              <StatusBadge status={serverStatus} />
            </div>

            <div className="mt-3.5 text-[12px] text-muted">Share this ID so someone can connect to you</div>
            <div className="mt-1 flex items-center justify-between gap-2">
              {deviceId ? (
                <span className="selectable font-mono text-[26px] font-semibold tracking-[0.12em] text-fg">
                  {formatDeviceId(deviceId)}
                </span>
              ) : (
                <span className="font-mono text-[26px] tracking-[0.12em] text-faint">--- --- ---</span>
              )}
              <Button
                variant={copied ? "primary" : "secondary"}
                className="h-8 px-2.5 text-[12px]"
                onClick={copyId}
                disabled={!deviceId}
                aria-label="Copy my ID"
              >
                {copied ? <Check className="h-3.5 w-3.5" /> : <Copy className="h-3.5 w-3.5" />}
                {copied ? "Copied!" : "Copy ID"}
              </Button>
            </div>
            {!deviceId && (
              <p className="mt-1.5 text-[12px] text-muted">
                {serverStatus === "connecting"
                  ? "Registering with the ChuweyDesk server…"
                  : "Assigned by the server when this device comes online."}
              </p>
            )}
          </div>

          <div className="px-5 py-4">
            <dl className="space-y-2.5 text-[12.5px]">
              <div className="flex items-center justify-between gap-3">
                <dt className="text-muted">Device name</dt>
                <dd className="truncate font-medium text-fg">{info?.deviceName ?? "…"}</dd>
              </div>
              <div className="flex items-center justify-between gap-3">
                <dt className="text-muted">System</dt>
                <dd className="truncate font-mono text-[11.5px] text-muted">
                  {info ? `${info.system.osName} (${info.system.osVersion})` : "…"}
                </dd>
              </div>
            </dl>
            <button
              type="button"
              onClick={onOpenSettings}
              className="mt-4 inline-flex items-center gap-1.5 text-[12.5px] font-semibold text-accent transition-colors hover:text-accent-hover"
            >
              <SlidersHorizontal className="h-3.5 w-3.5" />
              Name, permissions &amp; unattended access
            </button>
          </div>
        </section>

        <Panel title="Quick guide" icon={HelpCircle}>
          <ol className="space-y-2.5 px-4 py-3.5 text-[12.5px] leading-relaxed text-muted">
            <li className="flex gap-2.5">
              <span className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-accent-soft font-mono text-[11px] font-bold text-accent">1</span>
              <span>
                <strong className="font-semibold text-fg">Get help:</strong> Share your 9-digit ID above, then click <strong className="font-semibold text-fg">Accept</strong> when the request pops up.
              </span>
            </li>
            <li className="flex gap-2.5">
              <span className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-accent-soft font-mono text-[11px] font-bold text-accent">2</span>
              <span>
                <strong className="font-semibold text-fg">Help someone:</strong> Enter their 9-digit ID on the left and click <strong className="font-semibold text-fg">Connect</strong>.
              </span>
            </li>
            <li className="flex gap-2.5">
              <span className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-accent-soft font-mono text-[11px] font-bold text-accent">3</span>
              <span>
                <strong className="font-semibold text-fg">Access your own PCs:</strong> Set a password in Settings, then use <strong className="font-semibold text-fg">Use Password</strong> to connect anytime.
              </span>
            </li>
          </ol>
        </Panel>

        <Panel
          title="Incoming requests"
          icon={Inbox}
          aside={connections.incoming.length > 0 && <Badge tone="accent">{connections.incoming.length}</Badge>}
        >
          {connections.incoming.length === 0 ? (
            <EmptyState
              icon={Inbox}
              title="No pending requests"
              body="Incoming requests appear here and pop up automatically for your approval."
            />
          ) : (
            connections.incoming.map((r) => <IncomingRow key={r.sessionId} request={r} />)
          )}
        </Panel>
      </div>
    </div>
  );
}

function ConnectPanel({
  serverStatus,
  serverMessage,
  ownId,
  connections,
  prefillId,
  onPrefillConsumed,
}: {
  serverStatus: ServerStatus;
  serverMessage: string | null;
  ownId: string | null;
  connections: ConnectionsView;
  prefillId?: string | null;
  onPrefillConsumed?: () => void;
}) {
  const { savedDevices, saveDevice, refreshSavedDevices } = useApp();
  const inputRef = useRef<HTMLInputElement>(null);
  const [remote, setRemote] = useState("");
  const [touched, setTouched] = useState(false);
  const [askMouse, setAskMouse] = useState(true);
  const [askKeyboard, setAskKeyboard] = useState(true);
  const [unattended, setUnattended] = useState(false);
  const [password, setPassword] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [remember, setRemember] = useState(false);
  const [label, setLabel] = useState("");
  const [error, setError] = useState<string | null>(null);
  const outgoing = connections.outgoing;
  const busy = outgoing !== null && !["failed", "rejected", "expired", "disconnected"].includes(outgoing.state);

  const parsed = parseDeviceId(remote);
  const matchedSaved = useMemo(
    () => (parsed ? savedDevices.find((d) => d.deviceId === parsed) ?? null : null),
    [parsed, savedDevices],
  );

  // When a saved device with a stored password is entered/prefilled, surface unattended mode cleanly.
  useEffect(() => {
    if (!matchedSaved) return;
    setAskMouse(matchedSaved.allowMouse);
    setAskKeyboard(matchedSaved.allowKeyboard);
    setLabel(matchedSaved.label);
    if (matchedSaved.hasSavedPassword) {
      setUnattended(true);
    }
  }, [matchedSaved?.deviceId]);

  useEffect(() => {
    if (!prefillId) return;
    setRemote(formatDeviceId(prefillId));
    setTouched(false);
    setError(null);
    onPrefillConsumed?.();
    inputRef.current?.focus();
  }, [prefillId, onPrefillConsumed]);

  const isSelf = parsed !== null && parsed === ownId;
  const online = serverStatus === "online";
  const hasStoredPassword = !!matchedSaved?.hasSavedPassword;
  const inputError =
    touched && remote.length > 0 && !parsed
      ? "Enter a 9-digit ChuweyDesk ID"
      : isSelf
        ? "That is this device's own ID"
        : null;

  async function submit() {
    setTouched(true);
    if (!parsed || isSelf || !online || busy) return;
    if (unattended && !password && !hasStoredPassword) {
      setError("Enter the other computer's unattended access password.");
      return;
    }
    setError(null);
    const typedPw = unattended && password ? password : undefined;
    const useSavedPw = unattended && !typedPw && hasStoredPassword;
    setPassword("");
    setShowPassword(false);

    try {
      if (remember || (matchedSaved && typedPw)) {
        await saveDevice({
          deviceId: parsed,
          label: label.trim() || matchedSaved?.label || null,
          favorite: matchedSaved ? matchedSaved.favorite : true,
          allowMouse: askMouse,
          allowKeyboard: askKeyboard,
          password: typedPw ?? null,
        });
      }
      await native.connect(parsed, askMouse, askKeyboard, typedPw, useSavedPw);
      void refreshSavedDevices();
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  return (
    <section className="card-shadow overflow-hidden rounded-xl border border-line bg-surface">
      <form
        className="p-6"
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
      >
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h1 className="font-display text-[22px] font-bold tracking-[-0.03em] text-fg">Connect to a Computer</h1>
            <p className="mt-0.5 text-[12.5px] text-muted">
              {unattended
                ? "Connect immediately with the other computer's password — no one needs to click Accept."
                : "Type the 9-digit ID shown on the other computer, then click Connect."}
            </p>
          </div>

          <div className="inline-flex rounded-lg border border-line bg-surface-2 p-1" role="tablist" aria-label="Connection mode">
            <button
              type="button"
              role="tab"
              aria-selected={!unattended}
              disabled={busy}
              onClick={() => {
                setUnattended(false);
                setPassword("");
                setError(null);
              }}
              className={cx(
                "inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 text-[12px] font-semibold transition-all",
                !unattended ? "bg-surface text-fg shadow-xs" : "text-muted hover:text-fg",
              )}
            >
              <ShieldCheck className="h-3.5 w-3.5 text-accent" />
              Ask to Connect
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={unattended}
              disabled={busy}
              onClick={() => {
                setUnattended(true);
                setError(null);
              }}
              className={cx(
                "inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 text-[12px] font-semibold transition-all",
                unattended ? "bg-surface text-fg shadow-xs" : "text-muted hover:text-fg",
              )}
            >
              <KeyRound className="h-3.5 w-3.5 text-warning" />
              Use Password
            </button>
          </div>
        </div>

        {/* Hero 9-Digit Command Input */}
        <div className="mt-5 flex flex-col gap-2.5 sm:flex-row">
          <div className="relative flex-1">
            <input
              ref={inputRef}
              id="remote-id"
              inputMode="numeric"
              autoComplete="off"
              spellCheck={false}
              placeholder="000 000 000"
              value={remote}
              disabled={busy}
              onChange={(e) => setRemote(formatPartialDeviceId(e.target.value))}
              onBlur={() => setTouched(true)}
              aria-label="Remote ChuweyDesk ID"
              aria-invalid={!!inputError}
              aria-describedby="remote-id-help"
              className={cx(
                "h-13 w-full rounded-xl border bg-surface-2/50 px-4 pr-10 font-mono text-[21px] font-semibold tracking-[0.14em] text-fg placeholder:font-normal placeholder:text-faint/70 transition-colors focus:bg-surface focus:outline-none disabled:opacity-60",
                inputError ? "border-danger focus:border-danger" : "border-line-strong focus:border-accent",
              )}
            />
            {remote && !busy && (
              <button
                type="button"
                aria-label="Clear ID"
                onClick={() => {
                  setRemote("");
                  setTouched(false);
                  setPassword("");
                  setLabel("");
                  inputRef.current?.focus();
                }}
                className="absolute top-1/2 right-3 flex h-6 w-6 -translate-y-1/2 items-center justify-center rounded-md text-faint transition-colors hover:bg-surface-2 hover:text-fg"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            )}
          </div>
          <Button type="submit" variant="primary" className="h-13 rounded-xl px-6 text-[14px]" disabled={!parsed || isSelf || !online || busy}>
            Connect
            <ArrowRight className="h-4 w-4" />
          </Button>
        </div>

        {/* Unattended Password Field */}
        {unattended && (
          <div className="animate-enter mt-3 space-y-2">
            {hasStoredPassword && !password && (
              <div className="flex items-center justify-between gap-2 rounded-lg border border-success/30 bg-success/10 px-3 py-2 text-[12px] text-success">
                <span className="inline-flex items-center gap-1.5 font-medium">
                  <KeyRound className="h-3.5 w-3.5" />
                  Saved password ready for <strong>{matchedSaved?.label}</strong> — click Connect or type below to replace.
                </span>
              </div>
            )}
            <label htmlFor="unattended-password" className="sr-only">
              Unattended access password
            </label>
            <div className="relative">
              <KeyRound className="pointer-events-none absolute top-1/2 left-3.5 h-4 w-4 -translate-y-1/2 text-faint" />
              <input
                id="unattended-password"
                type={showPassword ? "text" : "password"}
                autoComplete="off"
                maxLength={128}
                placeholder={
                  hasStoredPassword
                    ? "Leave blank to use saved password, or enter a new password"
                    : "Unattended access password of the remote computer"
                }
                value={password}
                disabled={busy}
                onChange={(e) => setPassword(e.target.value)}
                className="h-11 w-full rounded-xl border border-line-strong bg-surface-2/40 pr-10 pl-10 text-[13.5px] text-fg placeholder:text-faint focus:border-accent focus:bg-surface focus:outline-none disabled:opacity-60"
              />
              <button
                type="button"
                aria-label={showPassword ? "Hide password" : "Show password"}
                onClick={() => setShowPassword((v) => !v)}
                className="absolute top-1/2 right-3 flex h-7 w-7 -translate-y-1/2 items-center justify-center rounded-md text-faint hover:text-fg"
              >
                {showPassword ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
              </button>
            </div>
          </div>
        )}

        {/* Tactile Permission Pills + Remember Toggle */}
        <div className="mt-4 flex flex-wrap items-center gap-2">
          <span className="mr-1 text-[12px] font-medium text-muted">Control:</span>
          <button
            type="button"
            disabled={busy}
            onClick={() => setAskMouse((v) => !v)}
            className={cx(
              "inline-flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-[12px] font-semibold transition-all",
              askMouse
                ? "border-accent/35 bg-accent-soft text-accent"
                : "border-line bg-surface-2/60 text-muted hover:text-fg",
            )}
          >
            <MousePointer2 className="h-3.5 w-3.5" />
            Mouse
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={() => setAskKeyboard((v) => !v)}
            className={cx(
              "inline-flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-[12px] font-semibold transition-all",
              askKeyboard
                ? "border-accent/35 bg-accent-soft text-accent"
                : "border-line bg-surface-2/60 text-muted hover:text-fg",
            )}
          >
            <Keyboard className="h-3.5 w-3.5" />
            Keyboard
          </button>

          <label className="ml-auto flex items-center gap-2 text-[12px] font-medium text-muted">
            <Toggle
              label="Save to favorites and remember credentials"
              checked={remember}
              onChange={setRemember}
            />
            <span className="inline-flex items-center gap-1 text-fg">
              <Bookmark className="h-3.5 w-3.5 text-accent" />
              {unattended ? "Remember device & password" : "Save to favorites"}
            </span>
          </label>
        </div>

        {remember && (
          <div className="animate-enter mt-3">
            <input
              type="text"
              maxLength={64}
              value={label}
              disabled={busy}
              onChange={(e) => setLabel(e.target.value)}
              placeholder="Nickname for this PC (e.g. Office Desktop, Home Server)"
              className="h-9.5 w-full rounded-lg border border-line-strong bg-surface-2/40 px-3 text-[13px] text-fg placeholder:text-faint focus:border-accent focus:bg-surface focus:outline-none"
            />
          </div>
        )}

        <p id="remote-id-help" className={cx("mt-3 min-h-[18px] text-[12px]", inputError || error ? "font-medium text-danger" : "text-muted")}>
          {inputError ?? error ?? (online ? "" : serverHint(serverStatus, serverMessage))}
        </p>
      </form>

      {outgoing && <OutgoingStatus outgoing={outgoing} />}
    </section>
  );
}

function OutgoingStatus({ outgoing }: { outgoing: NonNullable<ConnectionsView["outgoing"]> }) {
  const secondsLeft = useCountdown(outgoing.state === "awaiting_approval" ? outgoing.session?.expiresAt ?? null : null);
  const described = describeOutgoing(outgoing.state, outgoing.error?.message);
  const { title, tone } =
    outgoing.session?.disconnectReason === "auth_failed"
      ? { title: "The unattended access password was not accepted", tone: "danger" as const }
      : outgoing.state === "awaiting_approval" && outgoing.session?.accessMode === "unattended"
        ? { title: "Authenticating with remote computer…", tone: "progress" as const }
        : described;
  const target = outgoing.session?.remoteDevice;
  const terminal = ["failed", "rejected", "expired", "disconnected"].includes(outgoing.state);
  const [error, setError] = useState<string | null>(null);

  async function run(action: () => Promise<void>) {
    setError(null);
    try {
      await action();
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  return (
    <div
      role="status"
      aria-live="polite"
      className={cx(
        "flex flex-wrap items-center gap-3 border-t px-6 py-4 text-[13px]",
        tone === "danger" && "border-danger/30 bg-danger/8",
        tone === "success" && "border-success/30 bg-success/8",
        (tone === "progress" || tone === "neutral") && "border-line bg-surface-2/60",
      )}
    >
      {tone === "progress" && <Loader2 className="h-4 w-4 shrink-0 animate-spin text-accent" />}
      {tone === "success" && <Check className="h-4 w-4 shrink-0 text-success" />}
      {tone === "danger" && <X className="h-4 w-4 shrink-0 text-danger" />}
      <div className="min-w-0 flex-1">
        <div className="font-semibold text-fg">{title}</div>
        <div className="mt-0.5 font-mono text-[11.5px] text-muted">
          {target ? `${target.deviceName} · ${formatDeviceId(target.deviceId)}` : formatDeviceId(outgoing.targetId)}
          {outgoing.state === "awaiting_approval" && ` · expires in ${secondsLeft}s`}
        </div>
        {error && <div className="mt-1 text-[12px] text-danger">{error}</div>}
      </div>
      {["resolving_device", "requesting", "awaiting_approval"].includes(outgoing.state) && (
        <Button className="h-8" onClick={() => void run(native.cancelConnection)}>
          Cancel
        </Button>
      )}
      {outgoing.state === "approved" && (
        <Button className="h-8" onClick={() => void run(native.disconnect)}>
          Disconnect
        </Button>
      )}
      {terminal && (
        <Button variant="ghost" className="h-8" onClick={() => void run(native.dismissConnection)}>
          Dismiss
        </Button>
      )}
    </div>
  );
}

function IncomingRow({ request }: { request: RemoteSession }) {
  const secondsLeft = useCountdown(request.expiresAt);
  return (
    <div className="flex items-center justify-between gap-3 border-b border-line px-4 py-3 last:border-b-0">
      <div className="min-w-0">
        <div className="truncate text-[13px] font-semibold">{request.remoteDevice?.deviceName ?? "Unknown device"}</div>
        <div className="font-mono text-[11.5px] text-muted">
          {request.remoteDevice ? formatDeviceId(request.remoteDevice.deviceId) : "—"} · {secondsLeft}s
        </div>
      </div>
      <Badge tone="accent">Waiting</Badge>
    </div>
  );
}

export function resultTone(session: RemoteSession): BadgeTone {
  if (session.disconnectReason === "auth_failed" || session.status === "rejected" || session.status === "failed") return "danger";
  if (session.disconnectReason === "network_lost" || session.disconnectReason === "media_timeout" || session.status === "expired") return "warning";
  if (session.status === "connected" || session.disconnectReason === "user_ended") return "success";
  return "neutral";
}

function RecentConnections({
  onShowAll,
  onFillDevice,
  refreshKey,
}: {
  onShowAll: () => void;
  onFillDevice: (id: string) => void;
  refreshKey: string;
}) {
  const { serverStatus, connections, savedDevices, saveDevice, toggleFavoriteDevice } = useApp();
  const out = connections.outgoing;
  const canConnect = serverStatus === "online" && (out === null || ["failed", "rejected", "expired", "disconnected"].includes(out.state));
  const [items, setItems] = useState<RemoteSession[] | null>(null);

  useEffect(() => {
    if (serverStatus !== "online") return;
    native.sessionHistory().then((h) => setItems(h.slice(0, 6)), () => setItems([]));
  }, [serverStatus, refreshKey]);

  async function handleStar(device: { deviceId: string; deviceName: string }) {
    const existing = savedDevices.find((d) => d.deviceId === device.deviceId);
    if (existing) {
      await toggleFavoriteDevice(device.deviceId);
    } else {
      await saveDevice({ deviceId: device.deviceId, label: device.deviceName, favorite: true });
    }
  }

  return (
    <Panel
      title="Recent connections"
      icon={Clock3}
      aside={
        items && items.length > 0 ? (
          <button type="button" onClick={onShowAll} className="text-[12px] font-semibold text-accent hover:text-accent-hover">
            View all
          </button>
        ) : undefined
      }
    >
      {!items || items.length === 0 ? (
        <EmptyState
          icon={Clock3}
          title={items ? "No connections yet" : "Loading recent sessions…"}
          body="Computers you connect to, or that connect to you, appear here for one-click reconnect."
        />
      ) : (
        items.map((s) => {
          const isOutgoing = s.role === "requester";
          const saved = s.remoteDevice ? savedDevices.find((d) => d.deviceId === s.remoteDevice!.deviceId) : undefined;
          const isFav = !!saved?.favorite;
          return (
            <div
              key={s.sessionId}
              className="group flex flex-wrap items-center justify-between gap-3 border-b border-line px-4 py-3 text-[13px] transition-colors last:border-b-0 hover:bg-surface-2/45"
            >
              <div className="flex min-w-0 items-center gap-3">
                <div
                  className={cx(
                    "flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border",
                    isOutgoing ? "border-accent/25 bg-accent-soft text-accent" : "border-line bg-surface-2 text-muted",
                  )}
                >
                  {isOutgoing ? <ArrowUpRight className="h-4 w-4" /> : <ArrowDownLeft className="h-4 w-4" />}
                </div>
                <div className="min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="truncate font-semibold text-fg">{saved?.label ?? s.remoteDevice?.deviceName ?? "Deleted device"}</span>
                    {s.accessMode === "unattended" && <Badge tone="warning">Unattended</Badge>}
                  </div>
                  <div className="mt-0.5 flex flex-wrap items-center gap-2 font-mono text-[11.5px] text-muted">
                    <span>{s.remoteDevice ? formatDeviceId(s.remoteDevice.deviceId) : "—"}</span>
                    <span>·</span>
                    <span>{s.requestedAt ? new Date(s.requestedAt).toLocaleString() : "—"}</span>
                  </div>
                </div>
              </div>

              <div className="flex items-center gap-2">
                <div className="flex flex-col items-end gap-0.5">
                  <Badge tone={resultTone(s)}>{describeResult(s)}</Badge>
                  {s.durationSeconds !== null && (
                    <span className="font-mono text-[11px] text-faint">{formatDuration(s.durationSeconds)}</span>
                  )}
                </div>
                {s.remoteDevice && (
                  <>
                    <button
                      type="button"
                      title={isFav ? "Remove from favorites" : "Add to favorites"}
                      aria-label={isFav ? "Remove from favorites" : "Add to favorites"}
                      onClick={() => void handleStar(s.remoteDevice!)}
                      className={cx(
                        "flex h-8 w-8 items-center justify-center rounded-lg border border-transparent transition-colors hover:bg-surface-2",
                        isFav ? "text-warning" : "text-faint hover:text-fg",
                      )}
                    >
                      <Star className={cx("h-4 w-4", isFav && "fill-current")} />
                    </button>
                    <Button
                      variant="secondary"
                      className="h-8 px-3 text-[12px]"
                      disabled={!canConnect}
                      aria-label={`Connect to ${s.remoteDevice.deviceName}`}
                      onClick={() => onFillDevice(s.remoteDevice!.deviceId)}
                    >
                      Connect
                    </Button>
                  </>
                )}
              </div>
            </div>
          );
        })
      )}
    </Panel>
  );
}

function serverHint(status: ServerStatus, message: string | null): string {
  switch (status) {
    case "connecting":
      return "Connecting to the ChuweyDesk server…";
    case "offline":
      return message
        ? `Can't reach the ChuweyDesk server. ${message}. Retrying automatically.`
        : "Can't reach the ChuweyDesk server. Retrying automatically.";
    case "unconfigured":
      return "No ChuweyDesk server is configured for this build.";
    default:
      return "";
  }
}
