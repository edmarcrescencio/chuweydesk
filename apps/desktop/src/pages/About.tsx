import { useState } from "react";
import { Check, Copy, FileText, Lock, ShieldCheck } from "lucide-react";
import { useApp } from "../state/AppContext";
import { Logo } from "../components/Sidebar";
import { Badge, Button, PageHeader, Panel, Row } from "../components/ui";

export function AboutPage() {
  const { info } = useApp();
  const [copiedLog, setCopiedLog] = useState(false);

  async function copyLogDir() {
    if (!info?.logDir) return;
    await navigator.clipboard.writeText(info.logDir);
    setCopiedLog(true);
    setTimeout(() => setCopiedLog(false), 1800);
  }

  return (
    <>
      <PageHeader title="About" description="Version, local diagnostics, and security guarantees." />
      <div className="flex max-w-3xl flex-col gap-5">
        <section
          className="card-shadow flex flex-wrap items-center justify-between gap-4 rounded-xl border border-line p-6"
          style={{
            background:
              "linear-gradient(135deg, color-mix(in srgb, var(--c-accent) 10%, var(--c-surface)), var(--c-surface) 68%)",
          }}
        >
          <div className="flex items-center gap-4">
            <div className="flex h-13 w-13 items-center justify-center rounded-xl border border-line bg-surface shadow-xs">
              <Logo size={32} />
            </div>
            <div>
              <div className="font-display text-[20px] font-bold tracking-[-0.02em] text-fg">ChuweyDesk</div>
              <div className="mt-0.5 text-[12.5px] text-muted">Self-hosted remote desktop for Windows</div>
            </div>
          </div>
          <Badge tone="accent">v{info?.version ?? "…"}</Badge>
        </section>

        <Panel title="Diagnostics" icon={FileText}>
          <Row label="Operating system">
            <span className="font-mono text-[12px] text-muted">
              {info ? `${info.system.osName} ${info.system.osVersion} (${info.system.arch})` : "…"}
            </span>
          </Row>
          <Row label="Log folder" hint="Logs never contain screen content or keystrokes.">
            <div className="flex items-center gap-2">
              <span
                className="selectable block max-w-[260px] truncate font-mono text-[11.5px] text-muted sm:max-w-[340px]"
                title={info?.logDir}
              >
                {info?.logDir ?? "…"}
              </span>
              <Button variant="ghost" className="h-8 px-2" onClick={copyLogDir} disabled={!info?.logDir} aria-label="Copy log path">
                {copiedLog ? <Check className="h-3.5 w-3.5 text-success" /> : <Copy className="h-3.5 w-3.5" />}
              </Button>
            </div>
          </Row>
        </Panel>

        <Panel title="Security & privacy" icon={ShieldCheck}>
          <div className="divide-y divide-line">
            <div className="flex items-start gap-3 px-4 py-3.5">
              <Lock className="mt-0.5 h-4 w-4 shrink-0 text-accent" />
              <div className="text-[12.5px] leading-relaxed text-muted">
                <strong className="font-semibold text-fg">End-to-end encrypted WebRTC:</strong> Screen frames and remote
                input travel over DTLS-SRTP directly between peers or encrypted through your TURN relay.
              </div>
            </div>
            <div className="flex items-start gap-3 px-4 py-3.5">
              <ShieldCheck className="mt-0.5 h-4 w-4 shrink-0 text-success" />
              <div className="text-[12.5px] leading-relaxed text-muted">
                <strong className="font-semibold text-fg">Always visible &amp; stoppable:</strong> Every active session
                shows a prominent host banner with one-click termination, and unattended passwords are verified locally
                with Argon2id.
              </div>
            </div>
          </div>
        </Panel>
      </div>
    </>
  );
}
