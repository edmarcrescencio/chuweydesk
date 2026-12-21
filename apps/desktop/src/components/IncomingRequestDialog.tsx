import { useEffect, useState } from "react";
import { Eye, Keyboard, MousePointer2, ShieldAlert, type LucideIcon } from "lucide-react";
import { errorMessage, native, type RemoteSession } from "../lib/native";
import { formatDeviceId } from "../lib/deviceId";
import { useCountdown } from "../lib/sessions";
import { useApp } from "../state/AppContext";
import { Badge, Button, Toggle, cx } from "./ui";

/**
 * Workflow 3: shown over every page while a request waits. Nothing happens until the
 * person here explicitly accepts; control permissions start from the Settings defaults
 * and can only include what the requester asked for.
 */
export function IncomingRequestDialog() {
  const { connections } = useApp();
  const request = connections.incoming[0];
  if (!request) return null;
  return <Dialog key={request.sessionId} request={request} queued={connections.incoming.length - 1} />;
}

function Dialog({ request, queued }: { request: RemoteSession; queued: number }) {
  const { settings } = useApp();
  const secondsLeft = useCountdown(request.expiresAt);
  const askedMouse = request.permissions.mouse;
  const askedKeyboard = request.permissions.keyboard;
  const [mouse, setMouse] = useState(askedMouse && (settings?.defaultAllowMouse ?? false));
  const [keyboard, setKeyboard] = useState(askedKeyboard && (settings?.defaultAllowKeyboard ?? false));
  const [busy, setBusy] = useState<"accept" | "reject" | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && !busy && void answer("reject");
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  async function answer(kind: "accept" | "reject") {
    setBusy(kind);
    setError(null);
    try {
      if (kind === "accept") await native.acceptRequest(request.sessionId, mouse, keyboard);
      else await native.rejectRequest(request.sessionId);
    } catch (e) {
      setError(errorMessage(e));
      setBusy(null);
    }
  }

  const device = request.remoteDevice;
  const pct = Math.max(0, Math.min(100, (secondsLeft / 60) * 100));

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-6 backdrop-blur-xs" role="presentation">
      <div
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="incoming-title"
        aria-describedby="incoming-desc"
        className="animate-enter popover-shadow w-full max-w-md overflow-hidden rounded-2xl border border-line-strong bg-surface"
      >
        {/* Live countdown bar */}
        <div className="h-1 w-full bg-surface-2">
          <div
            className={cx("h-full transition-all duration-1000 ease-linear", secondsLeft <= 10 ? "bg-danger" : "bg-accent")}
            style={{ width: `${pct}%` }}
          />
        </div>

        <div className="flex items-start gap-3.5 border-b border-line p-5">
          <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl border border-accent/25 bg-accent-soft text-accent">
            <ShieldAlert className="h-5 w-5" strokeWidth={1.9} />
          </div>
          <div className="min-w-0 flex-1">
            <div className="flex items-center justify-between gap-2">
              <h2 id="incoming-title" className="font-display text-[17px] font-bold tracking-[-0.02em] text-fg">
                Incoming request
              </h2>
              <Badge tone={secondsLeft <= 10 ? "danger" : "neutral"}>{secondsLeft}s</Badge>
            </div>
            <p id="incoming-desc" className="mt-1 text-[12.5px] leading-relaxed text-muted">
              Someone wants to see{askedMouse || askedKeyboard ? " and control" : ""} this computer. Only accept if you trust them.
            </p>
          </div>
        </div>

        {/* Caller Identity Card */}
        <div className="px-5 pt-4">
          <div className="flex items-center justify-between gap-3 rounded-xl border border-line bg-surface-2/60 px-4 py-3">
            <div className="min-w-0">
              <div className="text-[11px] font-medium uppercase tracking-wider text-faint">Caller</div>
              <div className="truncate text-[14px] font-semibold text-fg">{device?.deviceName ?? "Unknown device"}</div>
            </div>
            <div className="selectable font-mono text-[14px] font-semibold tracking-wider text-accent">
              {device ? formatDeviceId(device.deviceId) : "—"}
            </div>
          </div>
        </div>

        <div className="px-5 py-4">
          <p className="mb-2 font-mono text-[11px] font-semibold uppercase tracking-[0.09em] text-muted">Permissions to allow</p>
          <div className="divide-y divide-line rounded-xl border border-line bg-surface px-3.5">
            <PermissionRow icon={Eye} label="View this screen" checked disabled hint="Always included" />
            <PermissionRow
              icon={MousePointer2}
              label="Control mouse"
              checked={mouse}
              onChange={setMouse}
              disabled={!askedMouse}
              hint={askedMouse ? undefined : "Not requested"}
            />
            <PermissionRow
              icon={Keyboard}
              label="Control keyboard"
              checked={keyboard}
              onChange={setKeyboard}
              disabled={!askedKeyboard}
              hint={askedKeyboard ? undefined : "Not requested"}
            />
          </div>
        </div>

        {error && <p className="px-5 pb-3 text-[12.5px] font-medium text-danger">{error}</p>}

        <div className="flex items-center justify-between gap-2 border-t border-line bg-surface-2/40 px-5 py-3.5">
          <span className="font-mono text-[11px] text-faint">{queued > 0 ? `+${queued} queued` : "Esc to decline"}</span>
          <div className="flex gap-2">
            <Button onClick={() => void answer("reject")} disabled={busy !== null}>
              {busy === "reject" ? "Declining…" : "Decline"}
            </Button>
            <Button variant="primary" onClick={() => void answer("accept")} disabled={busy !== null || secondsLeft === 0}>
              {busy === "accept" ? "Connecting…" : "Accept & Share Screen"}
            </Button>
          </div>
        </div>
      </div>
    </div>
  );
}

function PermissionRow({
  icon: Icon,
  label,
  checked,
  onChange,
  disabled,
  hint,
}: {
  icon: LucideIcon;
  label: string;
  checked: boolean;
  onChange?: (v: boolean) => void;
  disabled?: boolean;
  hint?: string;
}) {
  return (
    <div className="flex items-center justify-between gap-3 py-2.5">
      <div className="flex items-center gap-2.5">
        <Icon className={cx("h-4 w-4 shrink-0", disabled && !checked ? "text-faint" : "text-muted")} />
        <div>
          <div className={cx("text-[13px] font-medium", disabled && !checked ? "text-faint" : "text-fg")}>{label}</div>
          {hint && <div className="text-[11px] text-faint">{hint}</div>}
        </div>
      </div>
      {onChange && !disabled ? (
        <Toggle label={label} checked={checked} onChange={onChange} />
      ) : (
        <Badge tone={checked ? "accent" : "neutral"}>{checked ? "On" : "Off"}</Badge>
      )}
    </div>
  );
}
