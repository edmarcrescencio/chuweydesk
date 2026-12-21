import { useEffect, useState } from "react";
import {
  BookmarkPlus,
  Cpu,
  Eye,
  EyeOff,
  KeyRound,
  Monitor,
  MonitorSmartphone,
  Pencil,
  Plus,
  Star,
  Trash2,
} from "lucide-react";
import { native, errorMessage, type DisplayInfo, type SavedDevice } from "../lib/native";
import { formatDeviceId, formatPartialDeviceId, parseDeviceId } from "../lib/deviceId";
import { useApp } from "../state/AppContext";
import { Badge, Button, EmptyState, PageHeader, Panel, Row, Toggle, cx } from "../components/ui";

export function DevicesPage() {
  const { info, serverStatus, connections, savedDevices, saveDevice, toggleFavoriteDevice, removeSavedDevice, refreshSavedDevices } = useApp();
  const [displays, setDisplays] = useState<DisplayInfo[] | null>(null);
  const [displayError, setDisplayError] = useState<string | null>(null);

  const [editing, setEditing] = useState<SavedDevice | "new" | null>(null);
  const [deviceIdInput, setDeviceIdInput] = useState("");
  const [label, setLabel] = useState("");
  const [favorite, setFavorite] = useState(true);
  const [allowMouse, setAllowMouse] = useState(true);
  const [allowKeyboard, setAllowKeyboard] = useState(true);
  const [password, setPassword] = useState("");
  const [showPw, setShowPw] = useState(false);
  const [clearPassword, setClearPassword] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const out = connections.outgoing;
  const canConnect =
    serverStatus === "online" && (out === null || ["failed", "rejected", "expired", "disconnected"].includes(out.state));

  useEffect(() => {
    native.listDisplays().then(setDisplays, (e) => setDisplayError(errorMessage(e)));
  }, []);

  function openNew() {
    setEditing("new");
    setDeviceIdInput("");
    setLabel("");
    setFavorite(true);
    setAllowMouse(true);
    setAllowKeyboard(true);
    setPassword("");
    setShowPw(false);
    setClearPassword(false);
    setFormError(null);
  }

  function openEdit(d: SavedDevice) {
    setEditing(d);
    setDeviceIdInput(formatDeviceId(d.deviceId));
    setLabel(d.label);
    setFavorite(d.favorite);
    setAllowMouse(d.allowMouse);
    setAllowKeyboard(d.allowKeyboard);
    setPassword("");
    setShowPw(false);
    setClearPassword(false);
    setFormError(null);
  }

  async function submitForm() {
    const parsed = parseDeviceId(deviceIdInput);
    if (!parsed) {
      setFormError("Enter a valid 9-digit ChuweyDesk ID.");
      return;
    }
    setBusy(true);
    setFormError(null);
    try {
      await saveDevice({
        deviceId: parsed,
        label: label.trim() || null,
        favorite,
        allowMouse,
        allowKeyboard,
        password: password || null,
        clearPassword,
      });
      setEditing(null);
    } catch (e) {
      setFormError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }

  async function connectSaved(d: SavedDevice) {
    if (!canConnect) return;
    setFormError(null);
    try {
      await native.connect(d.deviceId, d.allowMouse, d.allowKeyboard, undefined, d.hasSavedPassword);
      void refreshSavedDevices();
    } catch (e) {
      setFormError(errorMessage(e));
    }
  }

  return (
    <>
      <PageHeader
        title="Devices"
        description="Saved favorites with remembered unattended credentials, plus this computer's hardware profile."
        actions={
          <Button variant="primary" onClick={openNew}>
            <Plus className="h-4 w-4" />
            Add device
          </Button>
        }
      />

      <div className="grid gap-5 lg:grid-cols-2">
        <Panel
          title="Saved devices & favorites"
          icon={Star}
          className="lg:col-span-2"
          aside={savedDevices.length > 0 && <Badge tone="accent">{savedDevices.length} saved</Badge>}
        >
          {editing !== null && (
            <form
              className="animate-enter space-y-3.5 border-b border-line bg-surface-2/40 p-4"
              onSubmit={(e) => {
                e.preventDefault();
                void submitForm();
              }}
            >
              <div className="flex items-center justify-between">
                <span className="text-[13.5px] font-semibold text-fg">
                  {editing === "new" ? "Add remote device" : `Edit ${editing.label}`}
                </span>
                <button type="button" onClick={() => setEditing(null)} className="text-[12px] text-muted hover:text-fg">
                  Cancel
                </button>
              </div>

              <div className="grid gap-3 sm:grid-cols-2">
                <label className="block">
                  <span className="text-[12px] font-medium text-muted">9-digit ChuweyDesk ID</span>
                  <input
                    type="text"
                    inputMode="numeric"
                    disabled={editing !== "new"}
                    placeholder="000 000 000"
                    value={deviceIdInput}
                    onChange={(e) => setDeviceIdInput(formatPartialDeviceId(e.target.value))}
                    className="mt-1 h-9.5 w-full rounded-lg border border-line-strong bg-surface px-3 font-mono text-[14px] tracking-wider text-fg placeholder:text-faint focus:border-accent focus:outline-none disabled:opacity-60"
                  />
                </label>
                <label className="block">
                  <span className="text-[12px] font-medium text-muted">Nickname</span>
                  <input
                    type="text"
                    maxLength={64}
                    placeholder="e.g. Office Desktop, Lab PC"
                    value={label}
                    onChange={(e) => setLabel(e.target.value)}
                    className="mt-1 h-9.5 w-full rounded-lg border border-line-strong bg-surface px-3 text-[13px] text-fg placeholder:text-faint focus:border-accent focus:outline-none"
                  />
                </label>
              </div>

              <label className="block">
                <span className="text-[12px] font-medium text-muted">
                  Remembered unattended password (optional — stored securely in Windows Credential Manager)
                </span>
                <div className="relative mt-1">
                  <KeyRound className="pointer-events-none absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-faint" />
                  <input
                    type={showPw ? "text" : "password"}
                    autoComplete="off"
                    maxLength={128}
                    value={password}
                    onChange={(e) => {
                      setPassword(e.target.value);
                      if (e.target.value) setClearPassword(false);
                    }}
                    placeholder={
                      editing !== "new" && editing.hasSavedPassword && !clearPassword
                        ? "Leave blank to keep existing saved password"
                        : "Enter unattended password to remember"
                    }
                    className="h-9.5 w-full rounded-lg border border-line-strong bg-surface pr-9 pl-9 text-[13px] text-fg placeholder:text-faint focus:border-accent focus:outline-none"
                  />
                  <button
                    type="button"
                    aria-label={showPw ? "Hide password" : "Show password"}
                    onClick={() => setShowPw((v) => !v)}
                    className="absolute top-1/2 right-2.5 -translate-y-1/2 text-faint hover:text-fg"
                  >
                    {showPw ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
                  </button>
                </div>
              </label>

              <div className="flex flex-wrap items-center gap-5 text-[12.5px]">
                <label className="flex items-center gap-2 font-medium text-fg">
                  <Toggle label="Pin to favorites on Home" checked={favorite} onChange={setFavorite} />
                  Pin to Favorites
                </label>
                <label className="flex items-center gap-2 font-medium text-fg">
                  <Toggle label="Request mouse control" checked={allowMouse} onChange={setAllowMouse} />
                  Mouse
                </label>
                <label className="flex items-center gap-2 font-medium text-fg">
                  <Toggle label="Request keyboard control" checked={allowKeyboard} onChange={setAllowKeyboard} />
                  Keyboard
                </label>
                {editing !== "new" && editing.hasSavedPassword && (
                  <label className="ml-auto flex items-center gap-2 text-[12px] text-danger">
                    <input
                      type="checkbox"
                      checked={clearPassword}
                      onChange={(e) => {
                        setClearPassword(e.target.checked);
                        if (e.target.checked) setPassword("");
                      }}
                    />
                    Forget saved password
                  </label>
                )}
              </div>

              {formError && <p className="text-[12px] font-medium text-danger">{formError}</p>}

              <div className="flex justify-end gap-2">
                <Button type="button" variant="ghost" onClick={() => setEditing(null)}>
                  Cancel
                </Button>
                <Button type="submit" variant="primary" disabled={busy}>
                  {busy ? "Saving…" : editing === "new" ? "Save device" : "Save changes"}
                </Button>
              </div>
            </form>
          )}

          {savedDevices.length === 0 ? (
            <EmptyState
              icon={BookmarkPlus}
              title="No saved devices yet"
              body="Click Add device above, or toggle 'Remember device & password' on Home to save favorites and credentials securely."
            />
          ) : (
            savedDevices.map((d) => (
              <div
                key={d.deviceId}
                className="flex flex-wrap items-center justify-between gap-3 border-b border-line px-4 py-3 text-[13px] transition-colors last:border-b-0 hover:bg-surface-2/40"
              >
                <div className="flex min-w-0 items-center gap-3">
                  <button
                    type="button"
                    title={d.favorite ? "Unpin from favorites" : "Pin to favorites"}
                    aria-label={d.favorite ? `Unstar ${d.label}` : `Star ${d.label}`}
                    onClick={() => void toggleFavoriteDevice(d.deviceId)}
                    className={cx(
                      "flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border transition-colors",
                      d.favorite
                        ? "border-warning/35 bg-warning/12 text-warning"
                        : "border-line bg-surface-2 text-faint hover:text-fg",
                    )}
                  >
                    <Star className={cx("h-4 w-4", d.favorite && "fill-current")} />
                  </button>
                  <div className="min-w-0">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="truncate font-semibold text-fg">{d.label}</span>
                      {d.hasSavedPassword ? (
                        <Badge tone="success">
                          <KeyRound className="h-3 w-3" /> Password saved
                        </Badge>
                      ) : (
                        <Badge tone="neutral">Attended</Badge>
                      )}
                    </div>
                    <div className="mt-0.5 font-mono text-[11.5px] text-muted">
                      {formatDeviceId(d.deviceId)}
                      {d.lastConnectedAt && ` · last connected ${new Date(d.lastConnectedAt).toLocaleDateString()}`}
                    </div>
                  </div>
                </div>

                <div className="flex items-center gap-1.5">
                  <Button
                    variant="primary"
                    className="h-8 px-3 text-[12px]"
                    disabled={!canConnect}
                    onClick={() => void connectSaved(d)}
                  >
                    Connect
                  </Button>
                  <Button variant="ghost" className="h-8 px-2" aria-label={`Edit ${d.label}`} onClick={() => openEdit(d)}>
                    <Pencil className="h-3.5 w-3.5" />
                  </Button>
                  <Button
                    variant="ghost"
                    className="h-8 px-2 text-danger hover:bg-danger/10 hover:text-danger"
                    aria-label={`Remove ${d.label}`}
                    onClick={() => void removeSavedDevice(d.deviceId)}
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </Button>
                </div>
              </div>
            ))
          )}
        </Panel>

        <Panel title="This computer" icon={Cpu}>
          <Row label="Device name">
            <span className="font-medium text-fg">{info?.deviceName ?? "…"}</span>
          </Row>
          <Row label="Host name">
            <span className="font-mono text-[12.5px] text-muted">{info?.system.hostname ?? "…"}</span>
          </Row>
          <Row label="Operating system">
            <span className="text-[13px] text-muted">{info ? `${info.system.osName} ${info.system.osVersion}` : "…"}</span>
          </Row>
          <Row label="Architecture">
            <Badge tone="neutral">{info?.system.arch ?? "…"}</Badge>
          </Row>
        </Panel>

        <Panel
          title="Displays"
          icon={Monitor}
          aside={displays && <Badge tone="accent">{displays.length} {displays.length === 1 ? "monitor" : "monitors"}</Badge>}
        >
          {displayError && <p className="px-4 py-3 text-[12.5px] text-danger">Could not read displays: {displayError}</p>}
          {!displays && !displayError && <p className="px-4 py-6 text-center text-[12.5px] text-muted">Reading displays…</p>}
          {displays && displays.length > 0 && <MonitorMap displays={displays} />}
          {displays?.map((d) => (
            <Row key={d.id} label={d.name} hint={`Origin (${d.x}, ${d.y})`}>
              <div className="flex items-center gap-2">
                {d.isPrimary && <Badge tone="accent">Primary</Badge>}
                <span className="font-mono text-[12.5px] font-medium text-fg">
                  {d.width} × {d.height}
                </span>
              </div>
            </Row>
          ))}
        </Panel>
      </div>
      <p className="mt-4 flex items-center gap-2 font-mono text-[11.5px] text-faint">
        <MonitorSmartphone className="h-3.5 w-3.5" /> Saved passwords are stored in Windows Credential Manager, never in plain text.
      </p>
    </>
  );
}

/** Proportional arrangement preview of the PC's physical monitors. */
function MonitorMap({ displays }: { displays: DisplayInfo[] }) {
  const minX = Math.min(...displays.map((d) => d.x));
  const minY = Math.min(...displays.map((d) => d.y));
  const maxX = Math.max(...displays.map((d) => d.x + d.width));
  const maxY = Math.max(...displays.map((d) => d.y + d.height));
  const spanW = Math.max(1, maxX - minX);
  const spanH = Math.max(1, maxY - minY);

  const boxW = 360;
  const boxH = 128;
  const scale = Math.min((boxW - 24) / spanW, (boxH - 24) / spanH);
  const offsetX = (boxW - spanW * scale) / 2;
  const offsetY = (boxH - spanH * scale) / 2;

  return (
    <div className="border-b border-line bg-surface-2/50 px-4 py-4">
      <div className="relative mx-auto overflow-hidden rounded-lg border border-line bg-bg/80" style={{ width: "100%", maxWidth: boxW, height: boxH }}>
        {displays.map((d, idx) => {
          const left = offsetX + (d.x - minX) * scale;
          const top = offsetY + (d.y - minY) * scale;
          const width = Math.max(24, d.width * scale);
          const height = Math.max(18, d.height * scale);
          return (
            <div
              key={d.id}
              title={`${d.name} (${d.width}×${d.height})`}
              style={{ left, top, width, height }}
              className={cx(
                "absolute flex flex-col items-center justify-center rounded-md border text-center transition-colors",
                d.isPrimary
                  ? "border-accent bg-accent-soft text-accent"
                  : "border-line-strong bg-surface text-muted",
              )}
            >
              <span className="font-mono text-[11px] font-bold">{idx + 1}</span>
              {width > 64 && height > 38 && (
                <span className="font-mono text-[9.5px] opacity-80">
                  {d.width}×{d.height}
                </span>
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
}
