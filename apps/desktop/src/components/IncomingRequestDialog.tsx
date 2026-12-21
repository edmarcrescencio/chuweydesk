import { useEffect, useState } from "react";
import { ShieldQuestion } from "lucide-react";
import { errorMessage, native, type RemoteSession } from "../lib/native";
import { formatDeviceId } from "../lib/deviceId";
import { useCountdown } from "../lib/sessions";
import { useApp } from "../state/AppContext";
import { Button, Toggle } from "./ui";

/**
 * Workflow 3: shown over every page while a request waits. Nothing happens until the
 * person here explicitly accepts; control permissions start from the Settings defaults
 * and can only include what the requester asked for.
 */
export function IncomingRequestDialog() {
  const { connections } = useApp();
  const request = connections.incoming[0];
  if (!request) return null;
  // key: reset the form when the next request in the queue takes its place.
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
    // Escape rejects: the safe choice.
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
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-6" role="presentation">
      <div role="alertdialog" aria-modal="true" aria-labelledby="incoming-title" aria-describedby="incoming-desc" className="w-full max-w-md rounded-lg border border-line bg-surface shadow-xl">
        <div className="flex items-start gap-3 border-b border-line p-5">
          <ShieldQuestion className="mt-0.5 h-5 w-5 shrink-0 text-accent" strokeWidth={1.8} />
          <div className="min-w-0">
            <h2 id="incoming-title" className="text-[15px] font-semibold">
              Incoming connection request
            </h2>
            <p id="incoming-desc" className="mt-1 text-[12.5px] text-muted">
              Someone wants to see{askedMouse || askedKeyboard ? " and control" : ""} this computer. Only accept if you know and trust them.
            </p>
          </div>
        </div>

        <dl className="space-y-2 px-5 py-4 text-[13px]">
          <div className="flex justify-between gap-4">
            <dt className="text-muted">From</dt>
            <dd className="truncate font-medium">{device?.deviceName ?? "Unknown device"}</dd>
          </div>
          <div className="flex justify-between gap-4">
            <dt className="text-muted">ChuweyDesk ID</dt>
            <dd className="selectable font-mono">{device ? formatDeviceId(device.deviceId) : "—"}</dd>
          </div>
          <div className="flex justify-between gap-4">
            <dt className="text-muted">Expires in</dt>
            <dd className={secondsLeft <= 10 ? "font-medium text-danger" : ""}>{secondsLeft}s</dd>
          </div>
        </dl>

        <div className="border-t border-line px-5 py-3">
          <p className="mb-2 text-[12px] font-semibold uppercase tracking-wide text-muted">Allow</p>
          <PermissionRow label="View this screen" checked disabled hint="Always part of a session" />
          <PermissionRow label="Control the mouse" checked={mouse} onChange={setMouse} disabled={!askedMouse} hint={askedMouse ? undefined : "Not requested"} />
          <PermissionRow label="Control the keyboard" checked={keyboard} onChange={setKeyboard} disabled={!askedKeyboard} hint={askedKeyboard ? undefined : "Not requested"} />
        </div>

        {error && <p className="px-5 pb-2 text-[12.5px] text-danger">{error}</p>}

        <div className="flex items-center justify-between gap-2 border-t border-line px-5 py-3">
          <span className="text-[12px] text-faint">{queued > 0 ? `${queued} more waiting` : "Esc to decline"}</span>
          <div className="flex gap-2">
            <Button onClick={() => void answer("reject")} disabled={busy !== null}>
              {busy === "reject" ? "Declining…" : "Decline"}
            </Button>
            <Button variant="primary" onClick={() => void answer("accept")} disabled={busy !== null || secondsLeft === 0}>
              {busy === "accept" ? "Accepting…" : "Accept"}
            </Button>
          </div>
        </div>
      </div>
    </div>
  );
}

function PermissionRow({ label, checked, onChange, disabled, hint }: { label: string; checked: boolean; onChange?: (v: boolean) => void; disabled?: boolean; hint?: string }) {
  return (
    <div className="flex items-center justify-between py-1.5">
      <div>
        <div className={disabled && !checked ? "text-[13px] text-faint" : "text-[13px]"}>{label}</div>
        {hint && <div className="text-[11.5px] text-faint">{hint}</div>}
      </div>
      {onChange && !disabled ? <Toggle label={label} checked={checked} onChange={onChange} /> : <span className="text-[12px] text-faint">{checked ? "Yes" : "No"}</span>}
    </div>
  );
}
