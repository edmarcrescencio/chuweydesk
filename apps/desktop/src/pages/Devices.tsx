import { useEffect, useState } from "react";
import { BookmarkPlus, MonitorSmartphone } from "lucide-react";
import { native, errorMessage, type DisplayInfo } from "../lib/native";
import { useApp } from "../state/AppContext";
import { EmptyState, PageHeader, Panel, Row } from "../components/ui";

export function DevicesPage() {
  const { info } = useApp();
  const [displays, setDisplays] = useState<DisplayInfo[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    native.listDisplays().then(setDisplays, (e) => setError(errorMessage(e)));
  }, []);

  return (
    <>
      <PageHeader title="Devices" description="This computer and the devices you have saved." />
      <div className="grid gap-5 lg:grid-cols-2">
        <Panel title="This computer">
          <Row label="Device name">{info?.deviceName ?? "…"}</Row>
          <Row label="Host name">{info?.system.hostname ?? "…"}</Row>
          <Row label="Operating system">{info ? `${info.system.osName} ${info.system.osVersion}` : "…"}</Row>
          <Row label="Architecture">{info?.system.arch ?? "…"}</Row>
        </Panel>

        <Panel title="Displays" aside={displays && <span className="text-[12px] text-faint">{displays.length}</span>}>
          {error && <p className="px-4 py-3 text-[12.5px] text-danger">Could not read displays: {error}</p>}
          {!displays && !error && <p className="px-4 py-3 text-[12.5px] text-muted">Reading displays…</p>}
          {displays?.map((d) => (
            <Row key={d.id} label={d.name + (d.isPrimary ? " (primary)" : "")} hint={`Position ${d.x}, ${d.y}`}>
              <span className="font-mono text-[12.5px]">
                {d.width} × {d.height}
              </span>
            </Row>
          ))}
        </Panel>

        <Panel title="Saved devices" className="lg:col-span-2">
          <EmptyState icon={BookmarkPlus} title="No saved devices" body="Devices you connect to can be saved here for quick access." />
        </Panel>
      </div>
      <p className="mt-4 flex items-center gap-2 text-[12px] text-faint">
        <MonitorSmartphone className="h-3.5 w-3.5" /> Display sizes are in physical pixels.
      </p>
    </>
  );
}
