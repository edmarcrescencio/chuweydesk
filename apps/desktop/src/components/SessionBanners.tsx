import { useState } from "react";
import { MonitorUp, PhoneOff } from "lucide-react";
import { errorMessage, native } from "../lib/native";
import { formatDeviceId } from "../lib/deviceId";
import { permissionSummary } from "../lib/sessions";
import { useApp } from "../state/AppContext";
import { Badge, Button } from "./ui";

/**
 * The visible active-session indicator on the controlled computer, above every page,
 * with a one-click End session.
 */
export function SessionBanners() {
  const { connections } = useApp();
  const hosting = connections.hosting;
  const [error, setError] = useState<string | null>(null);

  if (!hosting) return null;

  async function end() {
    setError(null);
    try {
      await native.endHostedSession();
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  return (
    <div className="border-b border-warning/30 bg-warning/12">
      <div role="status" className="flex flex-wrap items-center gap-3 px-6 py-2.5 text-[13px]">
        <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg bg-warning/20 text-warning">
          <MonitorUp className="h-4 w-4" />
        </span>
        <span className="live-dot h-2 w-2 shrink-0 rounded-full bg-warning" />
        <div className="min-w-0 flex-1 truncate">
          {hosting.accessMode === "unattended" && (
            <Badge tone="warning" className="mr-2">
              Unattended
            </Badge>
          )}
          <strong className="font-semibold text-fg">{hosting.remoteDevice?.deviceName ?? "A device"}</strong>
          {hosting.remoteDevice && (
            <span className="font-mono text-[12px] text-muted"> ({formatDeviceId(hosting.remoteDevice.deviceId)})</span>
          )}{" "}
          <span className="text-muted">
            {hosting.permissions.mouse || hosting.permissions.keyboard ? "can see and control this computer" : "is viewing this screen"}
            {hosting.status === "connected" ? "" : " (connecting…)"}
          </span>
        </div>
        <Badge tone="neutral" className="hidden sm:inline-flex">
          {permissionSummary(hosting.permissions)}
        </Badge>
        <Button variant="danger" className="h-8 px-3 text-[12px]" onClick={() => void end()}>
          <PhoneOff className="h-3.5 w-3.5" />
          End session
        </Button>
      </div>
      {error && <p className="px-6 pb-2 text-[12px] font-medium text-danger">{error}</p>}
    </div>
  );
}
