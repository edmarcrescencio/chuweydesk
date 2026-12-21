import { useEffect, useState } from "react";
import {
  Bell,
  Check,
  Download,
  Eye,
  EyeOff,
  Gauge,
  KeyRound,
  Laptop,
  Moon,
  Palette,
  Power,
  ShieldCheck,
  Sun,
  UserRound,
} from "lucide-react";
import { useApp } from "../state/AppContext";
import { errorMessage, native, type QualityPreset, type SettingsPatch, type Theme, type UnattendedView } from "../lib/native";
import { parseAllowedIds, passwordProblem } from "../lib/unattended";
import { formatDeviceId } from "../lib/deviceId";
import { Badge, Button, PageHeader, Panel, Row, Select, Toggle, cx } from "../components/ui";

const QUALITY: Array<{ value: QualityPreset; label: string; hint: string }> = [
  { value: "low_bandwidth", label: "Data saver", hint: "Best for slow Wi-Fi (720p)" },
  { value: "balanced", label: "Balanced", hint: "Smooth & clear (1080p)" },
  { value: "high_quality", label: "Ultra sharp", hint: "Up to 4K · 60 fps" },
  { value: "custom", label: "Custom", hint: "Pick your own FPS" },
];

const THEMES: Array<{ value: Theme; label: string; icon: typeof Sun }> = [
  { value: "system", label: "Match Windows", icon: Laptop },
  { value: "light", label: "Light", icon: Sun },
  { value: "dark", label: "Dark", icon: Moon },
];

export function SettingsPage() {
  const { settings, info, updateSettings } = useApp();
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    setName(settings?.deviceName ?? "");
  }, [settings?.deviceName]);

  if (!settings) return <p className="text-[13px] text-muted">Loading settings…</p>;

  async function save(patch: SettingsPatch) {
    try {
      await updateSettings(patch);
      setError(null);
      setSaved(true);
      setTimeout(() => setSaved(false), 1600);
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  const nameChanged = name.trim() !== (settings.deviceName ?? "");

  return (
    <>
      <PageHeader
        title="Settings"
        description="Preferences are stored locally on this computer."
        actions={
          saved ? (
            <Badge tone="success">
              <Check className="h-3 w-3" /> Saved
            </Badge>
          ) : undefined
        }
      />
      {error && (
        <div className="mb-4 rounded-xl border border-danger/35 bg-danger/10 px-4 py-3 text-[12.5px] font-medium text-danger">
          {error}
        </div>
      )}

      <div className="flex max-w-3xl flex-col gap-5">
        <Panel title="Device identity" icon={UserRound}>
          <form
            className="flex flex-wrap items-end gap-3 px-4 py-4"
            onSubmit={(e) => {
              e.preventDefault();
              void save({ deviceName: name.trim() === "" ? null : name });
            }}
          >
            <label className="min-w-[220px] flex-1">
              <span className="text-[13.5px] font-medium text-fg">Device name</span>
              <span className="mt-0.5 block text-[12px] text-muted">
                Shown to people who connect. Leave empty to use “{info?.system.hostname}”.
              </span>
              <input
                value={name}
                maxLength={64}
                onChange={(e) => setName(e.target.value)}
                placeholder={info?.system.hostname}
                className="mt-2 h-9.5 w-full rounded-lg border border-line-strong bg-surface-2/40 px-3 text-[13px] text-fg focus:border-accent focus:bg-surface focus:outline-none"
              />
            </label>
            <Button type="submit" variant="primary" disabled={!nameChanged}>
              Save name
            </Button>
          </form>
        </Panel>

        <Panel title="Appearance" icon={Palette}>
          <div className="p-4">
            <div className="mb-2.5 text-[13px] font-medium text-fg">Interface theme</div>
            <div className="grid grid-cols-3 gap-2.5">
              {THEMES.map(({ value, label, icon: Icon }) => {
                const active = settings.theme === value;
                return (
                  <button
                    key={value}
                    type="button"
                    onClick={() => void save({ theme: value })}
                    className={cx(
                      "flex items-center justify-center gap-2 rounded-xl border px-3 py-2.5 text-[13px] font-semibold transition-all",
                      active
                        ? "border-accent bg-accent-soft text-accent"
                        : "border-line bg-surface-2/40 text-muted hover:border-line-strong hover:text-fg",
                    )}
                  >
                    <Icon className="h-4 w-4" />
                    <span>{label}</span>
                  </button>
                );
              })}
            </div>
          </div>
        </Panel>

        <Panel title="Display quality" icon={Gauge}>
          <div className="border-b border-line p-4">
            <div className="mb-2.5 flex items-center justify-between">
              <span className="text-[13px] font-medium text-fg">Quality preset</span>
              <span className="text-[12px] text-muted">Applies to screens you view</span>
            </div>
            <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
              {QUALITY.map((q) => {
                const active = settings.quality === q.value;
                return (
                  <button
                    key={q.value}
                    type="button"
                    onClick={() => void save({ quality: q.value })}
                    className={cx(
                      "rounded-xl border px-3 py-2.5 text-left transition-all",
                      active
                        ? "border-accent bg-accent-soft text-accent"
                        : "border-line bg-surface-2/40 text-fg hover:border-line-strong",
                    )}
                  >
                    <div className="text-[12.5px] font-semibold">{q.label}</div>
                    <div className={cx("mt-0.5 text-[11px]", active ? "text-accent/80" : "text-muted")}>{q.hint}</div>
                  </button>
                );
              })}
            </div>
          </div>
          {settings.quality === "custom" && (
            <Row label="Maximum frame rate" hint="5 to 60 frames per second.">
              <Select
                label="Maximum frame rate"
                value={String(settings.maxFps)}
                options={["15", "24", "30", "45", "60"].map((v) => ({ value: v, label: `${v} fps` }))}
                onChange={(v) => void save({ maxFps: Number(v) })}
              />
            </Row>
          )}
        </Panel>

        <Panel title="Incoming connections" icon={ShieldCheck}>
          <Row label="Offer mouse control by default" hint="You approve every request and can toggle this per session.">
            <Toggle label="Offer mouse control by default" checked={settings.defaultAllowMouse} onChange={(v) => void save({ defaultAllowMouse: v })} />
          </Row>
          <Row label="Offer keyboard control by default">
            <Toggle label="Offer keyboard control by default" checked={settings.defaultAllowKeyboard} onChange={(v) => void save({ defaultAllowKeyboard: v })} />
          </Row>
        </Panel>

        <UnattendedPanel />

        <Panel title="Startup & notifications" icon={Power}>
          <Row
            label="Start ChuweyDesk when Windows starts"
            hint="Starts in the background tray when unattended access is on, or minimized otherwise."
          >
            <Toggle label="Start ChuweyDesk when Windows starts" checked={settings.startAtLogin} onChange={(v) => void save({ startAtLogin: v })} />
          </Row>
          <Row label="Show Windows notifications" hint="For incoming requests and when sessions end.">
            <div className="flex items-center gap-2">
              <Bell className="h-3.5 w-3.5 text-faint" />
              <Toggle label="Show notifications" checked={settings.notifications} onChange={(v) => void save({ notifications: v })} />
            </div>
          </Row>
        </Panel>

        <UpdatesPanel />
      </div>
    </>
  );
}

function UnattendedPanel() {
  const { reload } = useApp();
  const [view, setView] = useState<UnattendedView | null>(null);
  const [editing, setEditing] = useState(false);
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [showPw, setShowPw] = useState(false);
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
    setShowPw(false);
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
      const v = await native.unattendedConfigure({
        password: changingPassword ? password : null,
        allowMouse,
        allowKeyboard,
        allowedIds: ids,
      });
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
    "h-9.5 w-full rounded-lg border border-line-strong bg-surface-2/40 px-3 text-[13px] text-fg placeholder:text-faint focus:border-accent focus:bg-surface focus:outline-none";

  return (
    <Panel
      title="Unattended access (Connect with a password)"
      icon={KeyRound}
      aside={
        view && (
          <Badge tone={view.enabled ? "warning" : "neutral"}>
            {view.enabled ? "On · Runs in background" : "Off"}
          </Badge>
        )
      }
    >
      <div className="px-4 py-3.5 text-[12.5px] leading-relaxed text-muted">
        Connect to this computer anytime using a password —{" "}
        <strong className="font-semibold text-fg">no one needs to click Accept</strong>. Your password is stored safely
        by Windows and never leaves this PC. While turned on, closing the window keeps ChuweyDesk running quietly in the
        taskbar tray (right-click the tray icon to quit) and starts it automatically when Windows signs in.
      </div>
      {locked && (
        <div className="mx-4 mb-3 rounded-lg border border-danger/35 bg-danger/10 px-3.5 py-2.5 text-[12.5px] font-medium text-danger">
          Blocked after repeated wrong passwords until {locked.toLocaleTimeString()}.
        </div>
      )}
      {view && !editing && (
        <div className="flex flex-wrap items-center gap-2 border-t border-line px-4 py-3.5">
          {view.enabled ? (
            <>
              <span className="mr-auto text-[12.5px] text-muted">
                Allows: view{view.allowMouse ? ", mouse" : ""}
                {view.allowKeyboard ? ", keyboard" : ""}
                {view.allowedIds.length > 0
                  ? ` · only from ${view.allowedIds.map(formatDeviceId).join(", ")}`
                  : " · from any device with the password"}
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
          className="space-y-3.5 border-t border-line px-4 py-4"
          onSubmit={(e) => {
            e.preventDefault();
            void save();
          }}
        >
          <div className="grid gap-2.5 sm:grid-cols-2">
            <div className="relative">
              <input
                type={showPw ? "text" : "password"}
                autoComplete="new-password"
                maxLength={128}
                aria-label="New unattended access password"
                placeholder={view?.enabled ? "New password (leave empty to keep)" : "Password (12+ characters)"}
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                className={cx(inputClass, "pr-9")}
              />
              <button
                type="button"
                aria-label={showPw ? "Hide passwords" : "Show passwords"}
                onClick={() => setShowPw((v) => !v)}
                className="absolute top-1/2 right-2.5 -translate-y-1/2 text-faint hover:text-fg"
              >
                {showPw ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
              </button>
            </div>
            <input
              type={showPw ? "text" : "password"}
              autoComplete="new-password"
              maxLength={128}
              aria-label="Repeat the password"
              placeholder="Repeat the password"
              value={confirm}
              onChange={(e) => setConfirm(e.target.value)}
              className={inputClass}
            />
          </div>
          {changingPassword && password.length > 0 && problem && <p className="text-[12px] text-warning">{problem}</p>}
          <div className="flex flex-wrap gap-5 text-[12.5px]">
            <label className="flex items-center gap-2 font-medium text-fg">
              <Toggle label="Allow mouse control in unattended sessions" checked={allowMouse} onChange={setAllowMouse} />
              Allow mouse control
            </label>
            <label className="flex items-center gap-2 font-medium text-fg">
              <Toggle label="Allow keyboard control in unattended sessions" checked={allowKeyboard} onChange={setAllowKeyboard} />
              Allow keyboard control
            </label>
          </div>
          <label className="block text-[12.5px]">
            <span className="text-muted">Only allow these ChuweyDesk IDs (optional, one per line)</span>
            <textarea
              rows={3}
              spellCheck={false}
              value={idsText}
              onChange={(e) => setIdsText(e.target.value)}
              placeholder={"733 308 937"}
              className="mt-1.5 w-full rounded-lg border border-line-strong bg-surface-2/40 px-3 py-2 font-mono text-[13px] text-fg placeholder:text-faint focus:border-accent focus:bg-surface focus:outline-none"
            />
          </label>
          <div className="flex justify-end gap-2">
            <Button
              type="button"
              variant="ghost"
              onClick={() => (view ? (load(view), setEditing(false), setError(null)) : undefined)}
            >
              Cancel
            </Button>
            <Button type="submit" variant="primary" disabled={busy}>
              {busy ? "Saving…" : view?.enabled ? "Save changes" : "Turn on unattended access"}
            </Button>
          </div>
        </form>
      )}
      {error && <p className="border-t border-line px-4 py-2.5 text-[12px] font-medium text-danger">{error}</p>}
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
      await native.installUpdate();
    } catch (e) {
      setMessage(errorMessage(e));
      setState("error");
    }
  }

  return (
    <Panel title="Updates" icon={Download}>
      <Row
        label={`ChuweyDesk v${info?.version ?? ""}`}
        hint={
          state === "none"
            ? "You have the latest version."
            : state === "available" && update
              ? `Version ${update.version} is available.${update.notes ? ` ${update.notes}` : ""}`
              : state === "installing"
                ? "Downloading and verifying the update. ChuweyDesk will restart."
                : state === "error"
                  ? message ?? "Could not check for updates."
                  : "Updates are securely verified before installing."
        }
      >
        {state === "available" ? (
          <Button variant="primary" onClick={() => void install()}>
            Install &amp; restart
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
