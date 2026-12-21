import { Clock3, Home, Info, Monitor, Settings as SettingsIcon, type LucideIcon } from "lucide-react";
import { useApp } from "../state/AppContext";
import { StatusBadge, cx } from "./ui";

export type PageId = "home" | "sessions" | "devices" | "settings" | "about";

const NAV: Array<{ id: PageId; label: string; icon: LucideIcon }> = [
  { id: "home", label: "Home", icon: Home },
  { id: "sessions", label: "Recent Sessions", icon: Clock3 },
  { id: "devices", label: "Devices", icon: Monitor },
  { id: "settings", label: "Settings", icon: SettingsIcon },
  { id: "about", label: "About", icon: Info },
];

export function Logo({ size = 22 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 32 32" fill="none" aria-hidden>
      <rect x="3" y="5" width="18" height="14" rx="2.5" stroke="var(--c-accent)" strokeWidth="2.4" />
      <rect x="11" y="13" width="18" height="14" rx="2.5" fill="var(--c-accent)" />
    </svg>
  );
}

export function Sidebar({ page, onNavigate }: { page: PageId; onNavigate: (p: PageId) => void }) {
  const { info, serverStatus } = useApp();
  return (
    <aside className="flex w-56 shrink-0 flex-col border-r border-line bg-surface">
      <div className="flex items-center gap-2.5 px-4 pb-4 pt-5">
        <Logo />
        <span className="text-[15px] font-semibold tracking-tight">ChuweyDesk</span>
      </div>
      <nav className="flex flex-1 flex-col gap-0.5 px-2" aria-label="Main">
        {NAV.map(({ id, label, icon: Icon }) => (
          <button
            key={id}
            onClick={() => onNavigate(id)}
            aria-current={page === id ? "page" : undefined}
            className={cx(
              "flex h-9 items-center gap-3 rounded-md px-3 text-left text-[13px] transition-colors",
              page === id ? "bg-accent-soft font-medium text-accent" : "text-muted hover:bg-surface-2 hover:text-fg",
            )}
          >
            <Icon className="h-4 w-4" strokeWidth={1.8} />
            {label}
          </button>
        ))}
      </nav>
      <div className="border-t border-line px-4 py-3">
        <StatusBadge status={serverStatus} />
        <div className="mt-1 text-[11.5px] text-faint">v{info?.version ?? "…"}</div>
      </div>
    </aside>
  );
}
