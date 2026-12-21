import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { native, errorMessage, subscribe, type AppInfo, type ConnectionsView, type ServerState, type ServerStatus, type Settings, type SettingsPatch } from "../lib/native";

export type { ServerStatus };

interface AppContextValue {
  info: AppInfo | null;
  settings: Settings | null;
  loadError: string | null;
  serverStatus: ServerStatus;
  /** Why the server is unreachable, when offline. */
  serverMessage: string | null;
  /** Public ChuweyDesk ID, assigned by the server at registration. */
  deviceId: string | null;
  connections: ConnectionsView;
  updateSettings: (patch: SettingsPatch) => Promise<Settings>;
  reload: () => Promise<void>;
}

const AppContext = createContext<AppContextValue | null>(null);

const EMPTY_CONNECTIONS: ConnectionsView = { outgoing: null, incoming: [], hosting: null };

export function AppProvider({ children }: { children: ReactNode }) {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [server, setServer] = useState<ServerState | null>(null);

  const [connections, setConnections] = useState<ConnectionsView>(EMPTY_CONNECTIONS);

  useEffect(() => subscribe(native.onServerState, native.serverState, setServer), []);
  useEffect(() => subscribe(native.onConnections, native.connectionsState, setConnections), []);

  const reload = useCallback(async () => {
    try {
      const [i, s] = await Promise.all([native.appInfo(), native.getSettings()]);
      setInfo(i);
      setSettings(s);
      setLoadError(null);
    } catch (e) {
      setLoadError(errorMessage(e));
    }
  }, []);

  useEffect(() => {
    void reload();
  }, [reload]);

  const updateSettings = useCallback(async (patch: SettingsPatch) => {
    const next = await native.updateSettings(patch);
    setSettings(next);
    // The display name depends on settings, so refresh app info too.
    setInfo(await native.appInfo());
    return next;
  }, []);

  useApplyTheme(settings?.theme ?? "system");

  const value = useMemo<AppContextValue>(
    () => ({
      info,
      settings,
      loadError,
      serverStatus: server?.status ?? "connecting",
      serverMessage: server?.message ?? null,
      deviceId: server?.deviceId ?? null,
      connections,
      updateSettings,
      reload,
    }),
    [info, settings, loadError, server, connections, updateSettings, reload],
  );

  return <AppContext.Provider value={value}>{children}</AppContext.Provider>;
}

export function useApp(): AppContextValue {
  const ctx = useContext(AppContext);
  if (!ctx) throw new Error("useApp must be used inside AppProvider");
  return ctx;
}

function useApplyTheme(theme: Settings["theme"]) {
  useEffect(() => {
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      const dark = theme === "dark" || (theme === "system" && media.matches);
      document.documentElement.classList.toggle("dark", dark);
    };
    apply();
    media.addEventListener("change", apply);
    return () => media.removeEventListener("change", apply);
  }, [theme]);
}
