import { useCallback, useEffect, useMemo, useState } from "react";
import { ArrowDownLeft, ArrowUpRight, History, RefreshCw, Search, Star } from "lucide-react";
import { errorMessage, native, type RemoteSession } from "../lib/native";
import { formatDeviceId } from "../lib/deviceId";
import { describeResult, formatDuration } from "../lib/sessions";
import { useApp } from "../state/AppContext";
import { Badge, Button, EmptyState, PageHeader, Panel, cx } from "../components/ui";
import { resultTone } from "./Home";

type Filter = "all" | "outgoing" | "incoming";

export function SessionsPage({ onConnectDevice }: { onConnectDevice?: (id: string) => void }) {
  const { serverStatus, savedDevices, saveDevice, toggleFavoriteDevice } = useApp();
  const [items, setItems] = useState<RemoteSession[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState<Filter>("all");
  const [query, setQuery] = useState("");
  const [refreshing, setRefreshing] = useState(false);

  const load = useCallback(() => {
    setError(null);
    setRefreshing(true);
    native
      .sessionHistory()
      .then(setItems, (e) => setError(errorMessage(e)))
      .finally(() => setRefreshing(false));
  }, []);

  useEffect(() => {
    if (serverStatus === "online") load();
  }, [serverStatus, load]);

  const filtered = useMemo(() => {
    if (!items) return null;
    const q = query.trim().toLowerCase().replace(/\s+/g, "");
    return items.filter((s) => {
      if (filter === "outgoing" && s.role !== "requester") return false;
      if (filter === "incoming" && s.role !== "target") return false;
      if (!q) return true;
      const name = (s.remoteDevice?.deviceName ?? "").toLowerCase().replace(/\s+/g, "");
      const id = (s.remoteDevice?.deviceId ?? "").toLowerCase();
      return name.includes(q) || id.includes(q);
    });
  }, [items, filter, query]);

  return (
    <>
      <PageHeader
        title="Recent Sessions"
        description="Complete ledger of outgoing and incoming sessions, with duration and outcome."
        actions={
          <Button onClick={load} disabled={serverStatus !== "online" || refreshing}>
            <RefreshCw className={cx("h-4 w-4", refreshing && "animate-spin")} />
            Refresh
          </Button>
        }
      />

      {/* Filter & Search Bar */}
      <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
        <div className="inline-flex rounded-lg border border-line bg-surface p-1 card-shadow" role="tablist" aria-label="Filter sessions">
          {(
            [
              ["all", "All"],
              ["outgoing", "Outgoing"],
              ["incoming", "Incoming"],
            ] as const
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={filter === id}
              onClick={() => setFilter(id)}
              className={cx(
                "rounded-md px-3 py-1.5 text-[12.5px] font-semibold transition-colors",
                filter === id ? "bg-accent-soft text-accent" : "text-muted hover:text-fg",
              )}
            >
              {label}
            </button>
          ))}
        </div>

        <div className="relative min-w-[220px] flex-1 sm:max-w-xs">
          <Search className="pointer-events-none absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-faint" />
          <input
            type="search"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Filter by device name or ID…"
            aria-label="Filter sessions"
            className="h-9 w-full rounded-lg border border-line-strong bg-surface pr-3 pl-9 text-[13px] text-fg placeholder:text-faint focus:border-accent focus:outline-none"
          />
        </div>
      </div>

      <Panel>
        {error && <p className="px-4 py-3 text-[12.5px] text-danger">Could not load history: {error}</p>}
        {!error && filtered === null && (
          <p className="px-4 py-8 text-center text-[13px] text-muted">
            {serverStatus === "online" ? "Loading session history…" : "History is available when connected to the ChuweyDesk server."}
          </p>
        )}
        {filtered?.length === 0 && (
          <EmptyState
            icon={History}
            title={items && items.length > 0 ? "No matching sessions" : "No session history"}
            body={
              items && items.length > 0
                ? "Try clearing your search or switching the direction filter."
                : "Sessions appear here once you connect to another device or accept a request."
            }
          />
        )}
        {filtered?.map((s) => {
          const isOutgoing = s.role === "requester";
          const saved = s.remoteDevice ? savedDevices.find((d) => d.deviceId === s.remoteDevice!.deviceId) : undefined;
          const isFav = !!saved?.favorite;
          return (
            <div
              key={s.sessionId}
              className="flex flex-wrap items-center justify-between gap-4 border-b border-line px-4 py-3 text-[13px] transition-colors last:border-b-0 hover:bg-surface-2/45"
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
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="truncate font-semibold text-fg">{saved?.label ?? s.remoteDevice?.deviceName ?? "Deleted device"}</span>
                    {s.accessMode === "unattended" && <Badge tone="warning">Unattended</Badge>}
                  </div>
                  <div className="mt-0.5 flex flex-wrap items-center gap-2 font-mono text-[11.5px] text-muted">
                    <span>{s.remoteDevice ? formatDeviceId(s.remoteDevice.deviceId) : "—"}</span>
                    <span>·</span>
                    <span>{isOutgoing ? "Outgoing" : "Incoming"}</span>
                    <span>·</span>
                    <span>{s.requestedAt ? new Date(s.requestedAt).toLocaleString() : "—"}</span>
                  </div>
                </div>
              </div>

              <div className="flex items-center gap-2">
                <div className="flex flex-col items-end gap-0.5">
                  <Badge tone={resultTone(s)}>{describeResult(s)}</Badge>
                  <span className="font-mono text-[11px] text-faint">{formatDuration(s.durationSeconds)}</span>
                </div>
                {s.remoteDevice && (
                  <button
                    type="button"
                    title={isFav ? "Remove from favorites" : "Add to favorites"}
                    aria-label={isFav ? "Remove from favorites" : "Add to favorites"}
                    onClick={() =>
                      void (saved
                        ? toggleFavoriteDevice(s.remoteDevice!.deviceId)
                        : saveDevice({ deviceId: s.remoteDevice!.deviceId, label: s.remoteDevice!.deviceName, favorite: true }))
                    }
                    className={cx(
                      "flex h-8 w-8 items-center justify-center rounded-lg transition-colors hover:bg-surface-2",
                      isFav ? "text-warning" : "text-faint hover:text-fg",
                    )}
                  >
                    <Star className={cx("h-4 w-4", isFav && "fill-current")} />
                  </button>
                )}
                {s.remoteDevice && onConnectDevice && (
                  <Button
                    variant="secondary"
                    className="h-8 px-3 text-[12px]"
                    onClick={() => onConnectDevice(s.remoteDevice!.deviceId)}
                  >
                    Reconnect
                  </Button>
                )}
              </div>
            </div>
          );
        })}
      </Panel>
    </>
  );
}
