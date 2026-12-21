import { useApp } from "../state/AppContext";
import { Logo } from "../components/Sidebar";
import { PageHeader, Panel, Row } from "../components/ui";

export function AboutPage() {
  const { info } = useApp();
  return (
    <>
      <PageHeader title="About" />
      <div className="flex max-w-3xl flex-col gap-5">
        <Panel>
          <div className="flex items-center gap-4 p-5">
            <Logo size={40} />
            <div>
              <div className="text-[17px] font-semibold">ChuweyDesk</div>
              <div className="text-[12.5px] text-muted">Version {info?.version ?? "…"} · Remote desktop for Windows</div>
            </div>
          </div>
        </Panel>
        <Panel title="Diagnostics">
          <Row label="Operating system">{info ? `${info.system.osName} ${info.system.osVersion} (${info.system.arch})` : "…"}</Row>
          <Row label="Log folder" hint="Logs never contain screen content or keystrokes.">
            <span className="selectable block max-w-[360px] truncate font-mono text-[12px] text-muted" title={info?.logDir}>
              {info?.logDir ?? "…"}
            </span>
          </Row>
        </Panel>
        <Panel title="Privacy">
          <p className="px-4 py-3 text-[12.5px] leading-relaxed text-muted">
            Nobody can view or control this computer without your approval for each session. An indicator stays visible
            while a session is active, and you can end it at any time.
          </p>
        </Panel>
      </div>
    </>
  );
}
