import { useCallback, useEffect, useState } from "react";
import { History, RefreshCw } from "lucide-react";
import { errorMessage, native, type RemoteSession } from "../lib/native";
import { formatDeviceId } from "../lib/deviceId";
import { describeResult, formatDuration } from "../lib/sessions";
import { useApp } from "../state/AppContext";
import { Button, EmptyState, PageHeader, Panel } from "../components/ui";

const COLUMNS = "grid grid-cols-[1.5fr_0.8fr_1.2fr_0.7fr_1fr] gap-3";

export function SessionsPage() {
  const { serverStatus } = useApp();
  const [items, setItems] = useState<RemoteSession[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(() => {
    setError(null);
    native.sessionHistory().then(setItems, (e) => setError(errorMessage(e)));
  }, []);

  useEffect(() => {
    if (serverStatus === "online") load();
  }, [serverStatus, load]);

  return (
    <>
      <PageHeader
        title="Recent Sessions"
        description="Every session this device took part in, with its duration and how it ended."
        actions={
          <Button onClick={load} disabled={serverStatus !== "online"}>
            <RefreshCw className="h-4 w-4" /> Refresh
          </Button>
        }
      />
      <Panel>
        <div className={`${COLUMNS} border-b border-line px-4 py-2 text-[11.5px] font-semibold uppercase tracking-wide text-faint`}>
          <span>Device</span>
          <span>Direction</span>
          <span>Started</span>
          <span>Duration</span>
          <span>Result</span>
        </div>
        {error && <p className="px-4 py-3 text-[12.5px] text-danger">Could not load history: {error}</p>}
        {!error && items === null && (
          <p className="px-4 py-6 text-center text-[12.5px] text-muted">{serverStatus === "online" ? "Loading…" : "History is available when connected to the ChuweyDesk server."}</p>
        )}
        {items?.length === 0 && <EmptyState icon={History} title="No session history" body="Sessions appear here once you connect to another device or accept a request." />}
        {items?.map((s) => (
          <div key={s.sessionId} className={`${COLUMNS} items-center border-b border-line px-4 py-2.5 text-[13px] last:border-b-0`}>
            <div className="min-w-0">
              <div className="truncate font-medium">{s.remoteDevice?.deviceName ?? "Deleted device"}</div>
              <div className="font-mono text-[11.5px] text-muted">{s.remoteDevice ? formatDeviceId(s.remoteDevice.deviceId) : "—"}</div>
            </div>
            <span className="text-muted">{s.role === "requester" ? "Outgoing" : "Incoming"}</span>
            <span className="text-muted">{s.requestedAt ? new Date(s.requestedAt).toLocaleString() : "—"}</span>
            <span className="text-muted">{formatDuration(s.durationSeconds)}</span>
            <span>{describeResult(s)}</span>
          </div>
        ))}
      </Panel>
    </>
  );
}
