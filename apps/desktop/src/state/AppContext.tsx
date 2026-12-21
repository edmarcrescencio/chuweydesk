import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import {
  native,
  errorMessage,
  subscribe,
  type AppInfo,
  type ConnectionsView,
  type SavedDevice,
  type ServerState,
  type ServerStatus,
  type Settings,
  type SettingsPatch,
  type UpsertSavedDevice,
} from "../lib/native";

export type { ServerStatus };

interface AppContextValue {
  info: AppInfo | null;
  settings: Settings | null;
  savedDevices: SavedDevice[];
  loadError: string | null;
  serverStatus: ServerStatus;
  /** Why the server is unreachable, when offline. */
  serverMessage: string | null;
  /** Public ChuweyDesk ID, assigned by the server at registration. */
  deviceId: string | null;
  connections: ConnectionsView;
  updateSettings: (patch: SettingsPatch) => Promise<Settings>;
  saveDevice: (input: UpsertSavedDevice) => Promise<SavedDevice>;
  toggleFavoriteDevice: (deviceId: string) => Promise<SavedDevice>;
  removeSavedDevice: (deviceId: string) => Promise<void>;
  refreshSavedDevices: () => Promise<void>;
  reload: () => Promise<void>;
}

const AppContext = createContext<AppContextValue | null>(null);

const EMPTY_CONNECTIONS: ConnectionsView = { outgoing: null, incoming: [], hosting: null };

export function AppProvider({ children }: { children: ReactNode }) {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [savedDevices, setSavedDevices] = useState<SavedDevice[]>([]);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [server, setServer] = useState<ServerState | null>(null);

  const [connections, setConnections] = useState<ConnectionsView>(EMPTY_CONNECTIONS);

  useEffect(() => subscribe(native.onServerState, native.serverState, setServer), []);
  useEffect(() => subscribe(native.onConnections, native.connectionsState, setConnections), []);

  const refreshSavedDevices = useCallback(async () => {
    const list = await native.listSavedDevices();
    setSavedDevices(list);
  }, []);

  const reload = useCallback(async () => {
    try {
      const [i, s, saved] = await Promise.all([native.appInfo(), native.getSettings(), native.listSavedDevices()]);
      setInfo(i);
      setSettings(s);
      setSavedDevices(saved);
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
    setInfo(await native.appInfo());
    return next;
  }, []);

  const saveDevice = useCallback(
    async (input: UpsertSavedDevice) => {
      const saved = await native.saveDevice(input);
      await refreshSavedDevices();
      return saved;
    },
    [refreshSavedDevices],
  );

  const toggleFavoriteDevice = useCallback(
    async (deviceId: string) => {
      const updated = await native.toggleFavoriteDevice(deviceId);
      await refreshSavedDevices();
      return updated;
    },
    [refreshSavedDevices],
  );

  const removeSavedDevice = useCallback(
    async (deviceId: string) => {
      await native.removeSavedDevice(deviceId);
      await refreshSavedDevices();
    },
    [refreshSavedDevices],
  );

  useApplyTheme(settings?.theme ?? "system");

  const value = useMemo<AppContextValue>(
    () => ({
      info,
      settings,
      savedDevices,
      loadError,
      serverStatus: server?.status ?? "connecting",
      serverMessage: server?.message ?? null,
      deviceId: server?.deviceId ?? null,
      connections,
      updateSettings,
      saveDevice,
      toggleFavoriteDevice,
      removeSavedDevice,
      refreshSavedDevices,
      reload,
    }),
    [
      info,
      settings,
      savedDevices,
      loadError,
      server,
      connections,
      updateSettings,
      saveDevice,
      toggleFavoriteDevice,
      removeSavedDevice,
      refreshSavedDevices,
      reload,
    ],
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
