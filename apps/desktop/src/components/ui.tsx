// Shared Tactile Precision Studio UI primitives.
import type { ButtonHTMLAttributes, ReactNode } from "react";
import type { LucideIcon } from "lucide-react";
import type { ServerStatus } from "../state/AppContext";

export function cx(...parts: Array<string | false | null | undefined>) {
  return parts.filter(Boolean).join(" ");
}

export function PageHeader({ title, description, actions }: { title: string; description?: string; actions?: ReactNode }) {
  return (
    <header className="mb-6 flex flex-wrap items-end justify-between gap-4">
      <div className="min-w-0">
        <h1 className="font-display text-[25px] font-bold tracking-[-0.03em] text-fg leading-tight">{title}</h1>
        {description && <p className="mt-1 text-[13px] text-muted">{description}</p>}
      </div>
      {actions && <div className="flex shrink-0 items-center gap-2">{actions}</div>}
    </header>
  );
}

export function Panel({
  title,
  icon: Icon,
  children,
  className,
  aside,
}: {
  title?: string;
  icon?: LucideIcon;
  children: ReactNode;
  className?: string;
  aside?: ReactNode;
}) {
  return (
    <section className={cx("card-shadow overflow-hidden rounded-xl border border-line bg-surface", className)}>
      {title && (
        <div className="flex items-center justify-between gap-3 border-b border-line bg-surface-2/40 px-4 py-3">
          <h2 className="flex items-center gap-2 font-mono text-[11px] font-semibold uppercase tracking-[0.09em] text-muted">
            {Icon && <Icon className="h-3.5 w-3.5 text-accent" strokeWidth={2} />}
            {title}
          </h2>
          {aside}
        </div>
      )}
      {children}
    </section>
  );
}

type Variant = "primary" | "secondary" | "ghost" | "danger";

export function Button({ variant = "secondary", className, ...rest }: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: Variant }) {
  const styles: Record<Variant, string> = {
    primary:
      "bg-accent text-white border-transparent shadow-[0_6px_18px_-6px_rgba(37,99,235,0.65)] hover:bg-accent-hover",
    secondary:
      "bg-surface text-fg border-line-strong hover:bg-surface-2 hover:border-faint/60",
    ghost:
      "bg-transparent text-muted border-transparent hover:bg-surface-2 hover:text-fg",
    danger:
      "bg-danger text-white border-transparent shadow-[0_6px_16px_-6px_rgba(220,38,38,0.55)] hover:opacity-92",
  };
  return (
    <button
      {...rest}
      className={cx(
        "inline-flex h-9 items-center justify-center gap-2 rounded-lg border px-3.5 text-[13px] font-semibold tracking-[-0.01em] transition-all duration-150",
        "active:scale-[0.98] disabled:cursor-not-allowed disabled:opacity-50 disabled:active:scale-100",
        styles[variant],
        className,
      )}
    />
  );
}

export type BadgeTone = "neutral" | "accent" | "success" | "warning" | "danger";

export function Badge({ tone = "neutral", children, className }: { tone?: BadgeTone; children: ReactNode; className?: string }) {
  const tones: Record<BadgeTone, string> = {
    neutral: "border-line bg-surface-2 text-muted",
    accent: "border-accent/25 bg-accent-soft text-accent",
    success: "border-success/30 bg-success/12 text-success",
    warning: "border-warning/30 bg-warning/14 text-warning",
    danger: "border-danger/30 bg-danger/12 text-danger",
  };
  return (
    <span
      className={cx(
        "inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 font-mono text-[11px] font-medium",
        tones[tone],
        className,
      )}
    >
      {children}
    </span>
  );
}

export function EmptyState({ icon: Icon, title, body }: { icon: LucideIcon; title: string; body: string }) {
  return (
    <div className="flex flex-col items-center justify-center px-6 py-11 text-center">
      <div className="mb-3 flex h-11 w-11 items-center justify-center rounded-xl border border-line bg-surface-2 text-faint">
        <Icon className="h-5 w-5" strokeWidth={1.7} />
      </div>
      <p className="text-[13.5px] font-semibold text-fg">{title}</p>
      <p className="mt-1 max-w-sm text-[12.5px] leading-relaxed text-muted">{body}</p>
    </div>
  );
}

const statusStyle: Record<ServerStatus, { dot: string; label: string; tone: BadgeTone }> = {
  online: { dot: "bg-success live-dot shadow-[0_0_8px_var(--c-success)]", label: "Online", tone: "success" },
  connecting: { dot: "bg-warning animate-pulse", label: "Connecting", tone: "warning" },
  offline: { dot: "bg-danger", label: "Offline", tone: "danger" },
  unconfigured: { dot: "bg-faint", label: "Not connected", tone: "neutral" },
};

export function StatusBadge({ status, compact = false }: { status: ServerStatus; compact?: boolean }) {
  const s = statusStyle[status];
  if (compact) {
    return (
      <span className="inline-flex items-center justify-center" title={s.label}>
        <span className={cx("h-2.5 w-2.5 rounded-full", s.dot)} />
      </span>
    );
  }
  return (
    <Badge tone={s.tone}>
      <span className={cx("h-1.5 w-1.5 rounded-full", s.dot)} />
      {s.label}
    </Badge>
  );
}

export function Row({ label, children, hint }: { label: string; children: ReactNode; hint?: string }) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-4 border-b border-line px-4 py-3.5 last:border-b-0">
      <div className="min-w-0 flex-1">
        <div className="text-[13.5px] font-medium text-fg">{label}</div>
        {hint && <div className="mt-0.5 text-[12px] leading-relaxed text-muted">{hint}</div>}
      </div>
      <div className="shrink-0">{children}</div>
    </div>
  );
}

export function Toggle({ checked, onChange, label }: { checked: boolean; onChange: (v: boolean) => void; label: string }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      onClick={() => onChange(!checked)}
      className={cx(
        "relative h-5.5 w-10 rounded-full border transition-colors duration-200",
        checked ? "border-accent bg-accent" : "border-line-strong bg-surface-2",
      )}
    >
      <span
        className={cx(
          "absolute top-1/2 h-4 w-4 -translate-y-1/2 rounded-full bg-white shadow-sm transition-all duration-200",
          checked ? "left-[20px]" : "left-[2px]",
        )}
      />
    </button>
  );
}

export function Select<T extends string>({ value, onChange, options, label }: { value: T; onChange: (v: T) => void; options: Array<{ value: T; label: string }>; label: string }) {
  return (
    <select
      aria-label={label}
      value={value}
      onChange={(e) => onChange(e.target.value as T)}
      className="h-9 rounded-lg border border-line-strong bg-surface px-3 text-[13px] font-medium text-fg transition-colors hover:border-faint/60 focus:border-accent focus:outline-none"
    >
      {options.map((o) => (
        <option key={o.value} value={o.value}>
          {o.label}
        </option>
      ))}
    </select>
  );
}
