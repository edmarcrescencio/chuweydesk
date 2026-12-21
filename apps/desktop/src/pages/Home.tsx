import { useEffect, useState } from "react";
import { ArrowRight, Check, Clock3, Copy, Inbox, Loader2, X } from "lucide-react";
import { useApp, type ServerStatus } from "../state/AppContext";
import { errorMessage, native, type ConnectionsView, type RemoteSession } from "../lib/native";
import { formatDeviceId, formatPartialDeviceId, parseDeviceId } from "../lib/deviceId";
import { describeOutgoing, describeResult, formatDuration, useCountdown } from "../lib/sessions";
import { Button, EmptyState, Panel, StatusBadge, Toggle, cx } from "../components/ui";

export function HomePage({ onOpenSettings, onOpenSessions }: { onOpenSettings: () => void; onOpenSessions: () => void }) {
  const { info, deviceId, serverStatus, serverMessage, connections } = useApp();
  const [copied, setCopied] = useState(false);

  async function copyId() {
    if (!deviceId) return;
    await navigator.clipboard.writeText(deviceId);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  }

  return (
    <div className="grid gap-5 xl:grid-cols-[minmax(0,1fr)_340px]">
      <div className="flex flex-col gap-5">
        <ConnectPanel serverStatus={serverStatus} serverMessage={serverMessage} ownId={deviceId} connections={connections} />
        {/* Refetch whenever any session changes: outgoing state, hosting, or the incoming queue. */}
        <RecentConnections
          onShowAll={onOpenSessions}
          refreshKey={`${connections.outgoing?.state ?? ""}|${connections.outgoing?.session?.status ?? ""}|${connections.hosting?.sessionId ?? ""}|${connections.incoming.map((r) => r.sessionId).join(",")}`}
        />
      </div>

      <div className="flex flex-col gap-5">
        <Panel title="This device" aside={<StatusBadge status={serverStatus} />}>
          <div className="p-4">
            <div className="text-[12px] text-muted">Your ChuweyDesk ID</div>
            <div className="mt-1 flex items-center justify-between gap-2">
              {deviceId ? (
                <span className="selectable font-mono text-[24px] font-semibold tracking-wider">{formatDeviceId(deviceId)}</span>
              ) : (
                <span className="font-mono text-[24px] tracking-wider text-faint">--- --- ---</span>
              )}
              <Button variant="ghost" className="h-8 px-2" onClick={copyId} disabled={!deviceId} aria-label="Copy ID">
                {copied ? <Check className="h-4 w-4 text-success" /> : <Copy className="h-4 w-4" />}
              </Button>
            </div>
            {!deviceId && (
              <p className="mt-1 text-[12px] text-muted">
                {serverStatus === "connecting" ? "Registering with the ChuweyDesk server…" : "Assigned by the server when this device registers."}
              </p>
            )}
            <dl className="mt-4 space-y-2 border-t border-line pt-3 text-[12.5px]">
              <div className="flex justify-between gap-3">
                <dt className="text-muted">Device name</dt>
                <dd className="truncate">{info?.deviceName ?? "…"}</dd>
              </div>
              <div className="flex justify-between gap-3">
                <dt className="text-muted">System</dt>
                <dd>{info ? `${info.system.osName} (${info.system.osVersion})` : "…"}</dd>
              </div>
            </dl>
            <button onClick={onOpenSettings} className="mt-3 text-[12.5px] text-accent hover:underline">
              Change name and permissions
            </button>
          </div>
        </Panel>

        <Panel title="Incoming requests" aside={connections.incoming.length > 0 && <span className="text-[12px] text-faint">{connections.incoming.length}</span>}>
          {connections.incoming.length === 0 ? (
            <EmptyState icon={Inbox} title="No pending requests" body="When someone asks to connect, you can review and accept or decline it." />
          ) : (
            connections.incoming.map((r) => <IncomingRow key={r.sessionId} request={r} />)
          )}
        </Panel>
      </div>
    </div>
  );
}

function ConnectPanel({ serverStatus, serverMessage, ownId, connections }: { serverStatus: ServerStatus; serverMessage: string | null; ownId: string | null; connections: ConnectionsView }) {
  const [remote, setRemote] = useState("");
  const [touched, setTouched] = useState(false);
  const [askMouse, setAskMouse] = useState(true);
  const [askKeyboard, setAskKeyboard] = useState(true);
  const [unattended, setUnattended] = useState(false);
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | null>(null);
  const outgoing = connections.outgoing;
  const busy = outgoing !== null && !["failed", "rejected", "expired", "disconnected"].includes(outgoing.state);

  const parsed = parseDeviceId(remote);
  const isSelf = parsed !== null && parsed === ownId;
  const online = serverStatus === "online";
  const inputError = touched && remote.length > 0 && !parsed ? "Enter a 9-digit ChuweyDesk ID" : isSelf ? "That is this device's own ID" : null;

  async function submit() {
    setTouched(true);
    if (!parsed || isSelf || !online || busy) return;
    if (unattended && !password) {
      setError("Enter the other computer's unattended access password.");
      return;
    }
    setError(null);
    // Hand the password to the app once and forget it here.
    const pw = unattended ? password : undefined;
    setPassword("");
    try {
      await native.connect(parsed, askMouse, askKeyboard, pw);
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  return (
    <Panel>
      <form
        className="p-6"
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
      >
        <label htmlFor="remote-id" className="text-[13px] font-medium">
          Connect to a remote device
        </label>
        <p className="mt-1 text-[12.5px] text-muted">
          {unattended
            ? "Nobody needs to be at the other computer. It checks the password itself; the password is never sent to the server."
            : "Enter the ChuweyDesk ID shown on the other computer. Its user must approve the request."}
        </p>
        <div className="mt-4 flex gap-2">
          <input
            id="remote-id"
            inputMode="numeric"
            autoComplete="off"
            spellCheck={false}
            placeholder="000 000 000"
            value={remote}
            disabled={busy}
            onChange={(e) => setRemote(formatPartialDeviceId(e.target.value))}
            onBlur={() => setTouched(true)}
            aria-invalid={!!inputError}
            aria-describedby="remote-id-help"
            className="h-11 min-w-0 flex-1 rounded-md border border-line-strong bg-surface px-3.5 font-mono text-[17px] tracking-wider text-fg placeholder:text-faint focus:border-accent focus:outline-none disabled:opacity-60"
          />
          <Button type="submit" variant="primary" className="h-11 px-5" disabled={!parsed || isSelf || !online || busy}>
            Connect <ArrowRight className="h-4 w-4" />
          </Button>
        </div>
        <div className="mt-3 flex flex-wrap items-center gap-x-5 gap-y-2 text-[12.5px] text-muted">
          <span>Ask to control:</span>
          <label className="flex items-center gap-2">
            <Toggle label="Ask to control the mouse" checked={askMouse} onChange={setAskMouse} /> Mouse
          </label>
          <label className="flex items-center gap-2">
            <Toggle label="Ask to control the keyboard" checked={askKeyboard} onChange={setAskKeyboard} /> Keyboard
          </label>
          <label className="ml-auto flex items-center gap-2">
            <Toggle label="Use unattended access" checked={unattended} onChange={(v) => { setUnattended(v); setPassword(""); }} /> Unattended access
          </label>
        </div>
        {unattended && (
          <div className="mt-3">
            <label htmlFor="unattended-password" className="sr-only">
              Unattended access password
            </label>
            <input
              id="unattended-password"
              type="password"
              autoComplete="off"
              maxLength={128}
              placeholder="Unattended access password of the other computer"
              value={password}
              disabled={busy}
              onChange={(e) => setPassword(e.target.value)}
              className="h-10 w-full rounded-md border border-line-strong bg-surface px-3.5 text-[14px] text-fg placeholder:text-faint focus:border-accent focus:outline-none disabled:opacity-60"
            />
          </div>
        )}
        <p id="remote-id-help" className={inputError || error ? "mt-2 text-[12px] text-danger" : "mt-2 text-[12px] text-muted"}>
          {inputError ?? error ?? (online ? "\u00a0" : serverHint(serverStatus, serverMessage))}
        </p>
      </form>
      {outgoing && <OutgoingStatus outgoing={outgoing} />}
    </Panel>
  );
}

function OutgoingStatus({ outgoing }: { outgoing: NonNullable<ConnectionsView["outgoing"]> }) {
  const secondsLeft = useCountdown(outgoing.state === "awaiting_approval" ? outgoing.session?.expiresAt ?? null : null);
  const described = describeOutgoing(outgoing.state, outgoing.error?.message);
  const { title, tone } =
    outgoing.session?.disconnectReason === "auth_failed"
      ? { title: "The unattended access password was not accepted", tone: "danger" as const }
      : outgoing.state === "awaiting_approval" && outgoing.session?.accessMode === "unattended"
        ? { title: "Waiting for the other computer…", tone: "progress" as const }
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
        "flex items-center gap-3 border-t px-6 py-3.5 text-[13px]",
        tone === "danger" && "border-danger/30 bg-danger/8",
        tone === "success" && "border-success/30 bg-success/8",
        (tone === "progress" || tone === "neutral") && "border-line bg-surface-2",
      )}
    >
      {tone === "progress" && <Loader2 className="h-4 w-4 shrink-0 animate-spin text-accent" />}
      {tone === "success" && <Check className="h-4 w-4 shrink-0 text-success" />}
      {tone === "danger" && <X className="h-4 w-4 shrink-0 text-danger" />}
      <div className="min-w-0 flex-1">
        <div className="font-medium">{title}</div>
        <div className="text-[12px] text-muted">
          {target ? `${target.deviceName} · ${formatDeviceId(target.deviceId)}` : formatDeviceId(outgoing.targetId)}
          {outgoing.state === "awaiting_approval" && ` · expires in ${secondsLeft}s`}
          {outgoing.state === "approved" && " · screen viewing starts in a later release"}
        </div>
        {error && <div className="text-[12px] text-danger">{error}</div>}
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
        <div className="truncate text-[13px] font-medium">{request.remoteDevice?.deviceName ?? "Unknown device"}</div>
        <div className="text-[12px] text-muted">
          {request.remoteDevice ? formatDeviceId(request.remoteDevice.deviceId) : "—"} · {secondsLeft}s left
        </div>
      </div>
      <span className="text-[12px] text-accent">Review above</span>
    </div>
  );
}

function RecentConnections({ onShowAll, refreshKey }: { onShowAll: () => void; refreshKey: string }) {
  const { serverStatus, connections } = useApp();
  const out = connections.outgoing;
  const canConnect = serverStatus === "online" && (out === null || ["failed", "rejected", "expired", "disconnected"].includes(out.state));
  const [items, setItems] = useState<RemoteSession[] | null>(null);

  useEffect(() => {
    if (serverStatus !== "online") return;
    native.sessionHistory().then((h) => setItems(h.slice(0, 5)), () => setItems([]));
  }, [serverStatus, refreshKey]);

  return (
    <Panel
      title="Recent connections"
      aside={
        items && items.length > 0 ? (
          <button onClick={onShowAll} className="text-[12px] text-accent hover:underline">
            View all
          </button>
        ) : undefined
      }
    >
      {!items || items.length === 0 ? (
        <EmptyState icon={Clock3} title={items ? "No connections yet" : "Loading…"} body="Computers you connect to, or that connect to you, appear here." />
      ) : (
        items.map((s) => (
          <div key={s.sessionId} className="flex items-center justify-between gap-3 border-b border-line px-4 py-2.5 text-[13px] last:border-b-0">
            <div className="min-w-0">
              <div className="truncate font-medium">{s.remoteDevice?.deviceName ?? "Deleted device"}</div>
              <div className="text-[12px] text-muted">
                {s.role === "requester" ? "Outgoing" : "Incoming"} · {s.requestedAt ? new Date(s.requestedAt).toLocaleString() : "—"}
              </div>
            </div>
            <div className="flex items-center gap-3">
              <div className="text-right text-[12px] text-muted">
                <div>{describeResult(s)}</div>
                {s.durationSeconds !== null && <div>{formatDuration(s.durationSeconds)}</div>}
              </div>
              {s.role === "requester" && s.remoteDevice && (
                <Button
                  className="h-8"
                  disabled={!canConnect}
                  aria-label={`Connect again to ${s.remoteDevice.deviceName}`}
                  onClick={() => void native.connect(s.remoteDevice!.deviceId, true, true).catch(() => undefined)}
                >
                  Connect
                </Button>
              )}
            </div>
          </div>
        ))
      )}
    </Panel>
  );
}

function serverHint(status: ServerStatus, message: string | null): string {
  switch (status) {
    case "connecting":
      return "Connecting to the ChuweyDesk server…";
    case "offline":
      return message ? `Can't reach the ChuweyDesk server. ${message}. Retrying automatically.` : "Can't reach the ChuweyDesk server. Retrying automatically.";
    case "unconfigured":
      return "No ChuweyDesk server is configured for this build.";
    default:
      return "";
  }
}
