import { useState } from "react";
import { MonitorUp } from "lucide-react";
import { errorMessage, native } from "../lib/native";
import { formatDeviceId } from "../lib/deviceId";
import { permissionSummary } from "../lib/sessions";
import { useApp } from "../state/AppContext";
import { Button } from "./ui";

/**
 * The visible active-session indicator on the controlled computer, above every page,
 * with a one-click End session. (The controller sees the full-window SessionViewer.)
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
    <div className="border-b border-line">
      <div role="status" className="flex items-center gap-3 bg-warning/15 px-6 py-2.5 text-[13px]">
        <MonitorUp className="h-4 w-4 shrink-0 text-warning" />
        <span className="min-w-0 flex-1 truncate">
          {hosting.accessMode === "unattended" && <span className="mr-1 rounded bg-warning/25 px-1.5 py-0.5 text-[11px] font-semibold uppercase tracking-wide">Unattended</span>}
          <strong className="font-semibold">{hosting.remoteDevice?.deviceName ?? "A device"}</strong>
          {hosting.remoteDevice && <span className="text-muted"> ({formatDeviceId(hosting.remoteDevice.deviceId)})</span>}{" "}
          {hosting.permissions.mouse || hosting.permissions.keyboard ? "can see and control this computer" : "can see this screen"}
          {hosting.status === "connected" ? "" : " (connecting…)"} · {permissionSummary(hosting.permissions)}
        </span>
        <Button variant="danger" className="h-8" onClick={() => void end()}>
          End session
        </Button>
      </div>
      {error && <p className="px-6 py-1.5 text-[12px] text-danger">{error}</p>}
    </div>
  );
}
