import { useEffect, useState } from "react";
import {
  Clock3,
  Home,
  Info,
  Laptop,
  Monitor,
  Moon,
  PanelLeftClose,
  PanelLeftOpen,
  Settings as SettingsIcon,
  Sun,
  type LucideIcon,
} from "lucide-react";
import { useApp } from "../state/AppContext";
import type { Theme } from "../lib/native";
import { StatusBadge, cx } from "./ui";

export type PageId = "home" | "sessions" | "devices" | "settings" | "about";

const NAV: Array<{ id: PageId; label: string; icon: LucideIcon }> = [
  { id: "home", label: "Home", icon: Home },
  { id: "sessions", label: "Recent Sessions", icon: Clock3 },
  { id: "devices", label: "Devices", icon: Monitor },
  { id: "settings", label: "Settings", icon: SettingsIcon },
  { id: "about", label: "About", icon: Info },
];

export function Logo({ size = 24 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 32 32" fill="none" aria-hidden>
      <rect x="3" y="5" width="18" height="14" rx="2.5" stroke="var(--c-accent)" strokeWidth="2.5" />
      <rect x="11" y="13" width="18" height="14" rx="2.5" fill="var(--c-accent)" />
    </svg>
  );
}

const NEXT_THEME: Record<Theme, Theme> = {
  system: "light",
  light: "dark",
  dark: "system",
};

const THEME_LABEL: Record<Theme, string> = {
  system: "Theme: Match Windows",
  light: "Theme: Light",
  dark: "Theme: Dark",
};

export function Sidebar({ page, onNavigate }: { page: PageId; onNavigate: (p: PageId) => void }) {
  const { info, serverStatus, connections, settings, updateSettings } = useApp();
  const [collapsed, setCollapsed] = useState(false);
  const [narrow, setNarrow] = useState(() => window.innerWidth < 920);

  useEffect(() => {
    const onResize = () => setNarrow(window.innerWidth < 920);
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);

  const compact = collapsed || narrow;
  const incomingCount = connections.incoming.length;
  const theme = settings?.theme ?? "system";
  const ThemeIcon = theme === "dark" ? Moon : theme === "light" ? Sun : Laptop;

  function cycleTheme() {
    void updateSettings({ theme: NEXT_THEME[theme] }).catch(() => undefined);
  }

  return (
    <aside
      className={cx(
        "flex shrink-0 flex-col border-r border-line bg-surface transition-[width] duration-200",
        compact ? "w-[68px]" : "w-[236px]",
      )}
    >
      <div className={cx("flex h-16 items-center border-b border-line/70", compact ? "justify-center px-2" : "justify-between px-4")}>
        <div className="flex items-center gap-2.5 overflow-hidden">
          <Logo size={24} />
          {!compact && <span className="font-display truncate text-[16px] font-bold tracking-[-0.02em] text-fg">ChuweyDesk</span>}
        </div>
        {!narrow && (
          <button
            type="button"
            onClick={() => setCollapsed((c) => !c)}
            title={collapsed ? "Expand sidebar" : "Collapse sidebar"}
            aria-label={collapsed ? "Expand sidebar" : "Collapse sidebar"}
            className="flex h-7 w-7 items-center justify-center rounded-md text-faint transition-colors hover:bg-surface-2 hover:text-fg"
          >
            {collapsed ? <PanelLeftOpen className="h-4 w-4" /> : <PanelLeftClose className="h-4 w-4" />}
          </button>
        )}
      </div>

      <nav className="flex flex-1 flex-col gap-1 px-2.5 py-3" aria-label="Main">
        {NAV.map(({ id, label, icon: Icon }) => {
          const active = page === id;
          return (
            <button
              key={id}
              onClick={() => onNavigate(id)}
              title={compact ? label : undefined}
              aria-current={active ? "page" : undefined}
              className={cx(
                "group relative flex h-10 items-center rounded-lg text-left text-[13.5px] transition-all duration-150",
                compact ? "justify-center px-0" : "gap-3 px-3",
                active
                  ? "bg-accent-soft font-semibold text-accent"
                  : "font-medium text-muted hover:bg-surface-2 hover:text-fg",
              )}
            >
              {active && <span className="absolute top-2 bottom-2 left-0 w-[3px] rounded-r-full bg-accent" />}
              <Icon className={cx("h-[17px] w-[17px] shrink-0", active ? "text-accent" : "text-faint group-hover:text-fg")} strokeWidth={active ? 2.1 : 1.8} />
              {!compact && <span className="truncate">{label}</span>}
              {id === "home" && incomingCount > 0 && (
                <span
                  className={cx(
                    "flex h-5 min-w-5 items-center justify-center rounded-full bg-accent px-1.5 font-mono text-[10.5px] font-semibold text-white",
                    compact ? "absolute top-1 right-1 h-4 min-w-4 px-1 text-[9.5px]" : "ml-auto",
                  )}
                >
                  {incomingCount}
                </span>
              )}
            </button>
          );
        })}
      </nav>

      <div className={cx("border-t border-line/80 p-3", compact ? "flex flex-col items-center gap-2.5" : "space-y-2.5")}>
        <div className={cx("flex items-center", compact ? "justify-center" : "justify-between gap-2")}>
          <StatusBadge status={serverStatus} compact={compact} />
          <button
            type="button"
            onClick={cycleTheme}
            title={THEME_LABEL[theme]}
            aria-label={THEME_LABEL[theme]}
            className="flex h-7 w-7 items-center justify-center rounded-md border border-line bg-surface-2/60 text-muted transition-colors hover:border-line-strong hover:text-fg"
          >
            <ThemeIcon className="h-3.5 w-3.5" />
          </button>
        </div>
        {!compact && (
          <div className="flex items-center justify-between font-mono text-[11px] text-faint">
            <span>Windows x64</span>
            <span>v{info?.version ?? "…"}</span>
          </div>
        )}
      </div>
    </aside>
  );
}
