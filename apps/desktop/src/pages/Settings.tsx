import { useEffect, useState } from "react";
import { useApp } from "../state/AppContext";
import { errorMessage, native, type QualityPreset, type SettingsPatch, type Theme, type UnattendedView } from "../lib/native";
import { parseAllowedIds, passwordProblem } from "../lib/unattended";
import { formatDeviceId } from "../lib/deviceId";
import { Button, PageHeader, Panel, Row, Select, Toggle } from "../components/ui";

const QUALITY: Array<{ value: QualityPreset; label: string }> = [
  { value: "low_bandwidth", label: "Low bandwidth" },
  { value: "balanced", label: "Balanced" },
  { value: "high_quality", label: "High quality" },
  { value: "custom", label: "Custom" },
];

const THEMES: Array<{ value: Theme; label: string }> = [
  { value: "system", label: "Match Windows" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

export function SettingsPage() {
  const { settings, info, updateSettings } = useApp();
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    setName(settings?.deviceName ?? "");
  }, [settings?.deviceName]);

  if (!settings) return <p className="text-muted">Loading settings…</p>;

  async function save(patch: SettingsPatch) {
    try {
      await updateSettings(patch);
      setError(null);
      setSaved(true);
      setTimeout(() => setSaved(false), 1500);
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  const nameChanged = name.trim() !== (settings.deviceName ?? "");

  return (
    <>
      <PageHeader
        title="Settings"
        description="Preferences are saved on this computer."
        actions={saved ? <span className="text-[12.5px] text-success">Saved</span> : undefined}
      />
      {error && <div className="mb-4 rounded-md border border-danger/40 bg-danger/10 px-3 py-2 text-[12.5px] text-danger">{error}</div>}

      <div className="flex max-w-3xl flex-col gap-5">
        <Panel title="Device">
          <form
            className="flex items-end gap-2 border-b border-line px-4 py-3"
            onSubmit={(e) => {
              e.preventDefault();
              void save({ deviceName: name.trim() === "" ? null : name });
            }}
          >
            <label className="flex-1">
              <span className="text-[13px]">Device name</span>
              <span className="mt-0.5 block text-[12px] text-muted">Shown to people who connect. Leave empty to use “{info?.system.hostname}”.</span>
              <input
                value={name}
                maxLength={64}
                onChange={(e) => setName(e.target.value)}
                placeholder={info?.system.hostname}
                className="mt-2 h-9 w-full rounded-md border border-line-strong bg-surface px-3 text-[13px] text-fg focus:border-accent focus:outline-none"
              />
            </label>
            <Button type="submit" disabled={!nameChanged}>
              Save
            </Button>
          </form>
        </Panel>

        <Panel title="Appearance">
          <Row label="Theme">
            <Select label="Theme" value={settings.theme} options={THEMES} onChange={(theme) => save({ theme })} />
          </Row>
        </Panel>

        <Panel title="Display quality">
          <Row label="Quality preset" hint="Applies to screens you view. Lower quality uses less bandwidth.">
            <Select label="Quality preset" value={settings.quality} options={QUALITY} onChange={(quality) => save({ quality })} />
          </Row>
          {settings.quality === "custom" && (
            <Row label="Maximum frame rate" hint="5 to 60 frames per second.">
              <Select
                label="Maximum frame rate"
                value={String(settings.maxFps)}
                options={["15", "24", "30", "45", "60"].map((v) => ({ value: v, label: `${v} fps` }))}
                onChange={(v) => save({ maxFps: Number(v) })}
              />
            </Row>
          )}
        </Panel>

        <Panel title="Incoming connections">
          <Row label="Offer mouse control by default" hint="You approve every request, and can untick this per request.">
            <Toggle label="Offer mouse control by default" checked={settings.defaultAllowMouse} onChange={(v) => save({ defaultAllowMouse: v })} />
          </Row>
          <Row label="Offer keyboard control by default">
            <Toggle label="Offer keyboard control by default" checked={settings.defaultAllowKeyboard} onChange={(v) => save({ defaultAllowKeyboard: v })} />
          </Row>
        </Panel>

        <UnattendedPanel />

        <Panel title="Startup">
          <Row
            label="Start ChuweyDesk when Windows starts"
            hint="Starts minimized, so this computer can receive requests. Sessions need your approval unless unattended access is on."
          >
            <Toggle label="Start ChuweyDesk when Windows starts" checked={settings.startAtLogin} onChange={(v) => save({ startAtLogin: v })} />
          </Row>
        </Panel>

        <UpdatesPanel />

        <Panel title="Notifications">
          <Row label="Show notifications" hint="For incoming requests and when sessions end.">
            <Toggle label="Show notifications" checked={settings.notifications} onChange={(v) => save({ notifications: v })} />
          </Row>
        </Panel>
      </div>
    </>
  );
}

/**
 * Unattended access: lets someone who knows this computer's password connect without
 * anyone here accepting. The password is turned into a verifier on this computer and
 * never sent anywhere (see src-tauri/src/unattended.rs).
 */
function UnattendedPanel() {
  const { reload } = useApp();
  const [view, setView] = useState<UnattendedView | null>(null);
  const [editing, setEditing] = useState(false);
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [allowMouse, setAllowMouse] = useState(true);
  const [allowKeyboard, setAllowKeyboard] = useState(true);
  const [idsText, setIdsText] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    void native.unattendedState().then(load).catch((e) => setError(errorMessage(e)));
  }, []);

  function load(v: UnattendedView) {
    setView(v);
    setAllowMouse(v.enabled ? v.allowMouse : true);
    setAllowKeyboard(v.enabled ? v.allowKeyboard : true);
    setIdsText(v.allowedIds.map(formatDeviceId).join("\n"));
    setPassword("");
    setConfirm("");
  }

  const { ids, invalid } = parseAllowedIds(idsText);
  const changingPassword = !view?.enabled || password.length > 0 || confirm.length > 0;
  const problem = changingPassword ? passwordProblem(password, confirm) : null;

  async function save() {
    if (invalid.length) return setError(`Not a ChuweyDesk ID: ${invalid.join(", ")}`);
    if (problem) return setError(problem);
    setBusy(true);
    setError(null);
    try {
      const v = await native.unattendedConfigure({ password: changingPassword ? password : null, allowMouse, allowKeyboard, allowedIds: ids });
      load(v);
      setEditing(false);
      void reload();
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }

  async function turnOff() {
    setBusy(true);
    setError(null);
    try {
      load(await native.unattendedDisable());
      setEditing(false);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }

  const locked = view?.lockedUntil ? new Date(view.lockedUntil) : null;
  const inputClass =
    "h-9 w-full rounded-md border border-line-strong bg-surface px-3 text-[13px] text-fg placeholder:text-faint focus:border-accent focus:outline-none";

  return (
    <Panel title="Unattended access" aside={view && <span className={view.enabled ? "text-[12px] font-medium text-warning" : "text-[12px] text-faint"}>{view.enabled ? "On" : "Off"}</span>}>
      <div className="px-4 py-3 text-[12.5px] text-muted">
        Lets someone who knows this computer's unattended password connect <strong className="text-fg">without anyone here accepting</strong>, for example
        to support your own computers remotely. The password is checked on this computer and never sent to the server. While enabled, closing the window
        keeps ChuweyDesk running in the system tray (right-click the tray icon to quit) and starts it at Windows sign-in. A banner and a
        notification still show every session, and you can end it at any time. After 3 wrong passwords, unattended access is blocked for 30 minutes.
      </div>
      {locked && (
        <div className="mx-4 mb-3 rounded-md border border-danger/40 bg-danger/10 px-3 py-2 text-[12.5px] text-danger">
          Blocked after repeated wrong passwords until {locked.toLocaleTimeString()}.
        </div>
      )}
      {view && !editing && (
        <div className="flex flex-wrap items-center gap-2 border-t border-line px-4 py-3">
          {view.enabled ? (
            <>
              <span className="mr-auto text-[12.5px] text-muted">
                Allows: view{view.allowMouse ? ", mouse" : ""}{view.allowKeyboard ? ", keyboard" : ""}
                {view.allowedIds.length > 0 ? ` · only from ${view.allowedIds.map(formatDeviceId).join(", ")}` : " · from any device with the password"}
              </span>
              <Button onClick={() => setEditing(true)}>Change…</Button>
              <Button variant="danger" onClick={() => void turnOff()} disabled={busy}>
                Turn off
              </Button>
            </>
          ) : (
            <Button variant="primary" onClick={() => setEditing(true)}>
              Set up unattended access…
            </Button>
          )}
        </div>
      )}
      {editing && (
        <form
          className="space-y-3 border-t border-line px-4 py-3"
          onSubmit={(e) => {
            e.preventDefault();
            void save();
          }}
        >
          <div className="grid gap-2 sm:grid-cols-2">
            <input
              type="password"
              autoComplete="new-password"
              maxLength={128}
              aria-label="New unattended access password"
              placeholder={view?.enabled ? "New password (leave empty to keep)" : "Password (12+ characters)"}
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              className={inputClass}
            />
            <input
              type="password"
              autoComplete="new-password"
              maxLength={128}
              aria-label="Repeat the password"
              placeholder="Repeat the password"
              value={confirm}
              onChange={(e) => setConfirm(e.target.value)}
              className={inputClass}
            />
          </div>
          {changingPassword && password.length > 0 && problem && <p className="text-[12px] text-muted">{problem}</p>}
          <div className="flex flex-wrap gap-5 text-[12.5px]">
            <label className="flex items-center gap-2">
              <Toggle label="Allow mouse control in unattended sessions" checked={allowMouse} onChange={setAllowMouse} /> Allow mouse control
            </label>
            <label className="flex items-center gap-2">
              <Toggle label="Allow keyboard control in unattended sessions" checked={allowKeyboard} onChange={setAllowKeyboard} /> Allow keyboard control
            </label>
          </div>
          <label className="block text-[12.5px]">
            <span className="text-muted">Only allow these ChuweyDesk IDs (optional, one per line — recommended)</span>
            <textarea
              rows={3}
              spellCheck={false}
              value={idsText}
              onChange={(e) => setIdsText(e.target.value)}
              placeholder={"733 308 937"}
              className="mt-1 w-full rounded-md border border-line-strong bg-surface px-3 py-2 font-mono text-[13px] text-fg placeholder:text-faint focus:border-accent focus:outline-none"
            />
          </label>
          <div className="flex justify-end gap-2">
            <Button type="button" variant="ghost" onClick={() => (view ? (load(view), setEditing(false), setError(null)) : undefined)}>
              Cancel
            </Button>
            <Button type="submit" variant="primary" disabled={busy}>
              {busy ? "Saving…" : view?.enabled ? "Save changes" : "Turn on unattended access"}
            </Button>
          </div>
        </form>
      )}
      {error && <p className="border-t border-line px-4 py-2 text-[12px] text-danger">{error}</p>}
    </Panel>
  );
}

function UpdatesPanel() {
  const { info } = useApp();
  const [state, setState] = useState<"idle" | "checking" | "none" | "available" | "installing" | "error">("idle");
  const [update, setUpdate] = useState<{ version: string; notes: string | null } | null>(null);
  const [message, setMessage] = useState<string | null>(null);

  async function check() {
    setState("checking");
    setMessage(null);
    try {
      const u = await native.checkForUpdate();
      setUpdate(u);
      setState(u ? "available" : "none");
    } catch (e) {
      setMessage(errorMessage(e));
      setState("error");
    }
  }

  async function install() {
    setState("installing");
    try {
      await native.installUpdate(); // restarts the app on success
    } catch (e) {
      setMessage(errorMessage(e));
      setState("error");
    }
  }

  return (
    <Panel title="Updates">
      <Row
        label={`ChuweyDesk ${info?.version ?? ""}`}
        hint={
          state === "none"
            ? "You have the latest version."
            : state === "available" && update
              ? `Version ${update.version} is available.${update.notes ? ` ${update.notes}` : ""}`
              : state === "installing"
                ? "Downloading and verifying the update. ChuweyDesk will restart."
                : state === "error"
                  ? message ?? "Could not check for updates."
                  : "Updates are signed; ChuweyDesk only installs builds signed by its publisher."
        }
      >
        {state === "available" ? (
          <Button variant="primary" onClick={() => void install()}>
            Install and restart
          </Button>
        ) : (
          <Button onClick={() => void check()} disabled={state === "checking" || state === "installing"}>
            {state === "checking" ? "Checking…" : "Check for updates"}
          </Button>
        )}
      </Row>
    </Panel>
  );
}
