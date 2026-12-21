import { useState } from "react";
import { AlertTriangle } from "lucide-react";
import { AppProvider, useApp } from "./state/AppContext";
import { Sidebar, type PageId } from "./components/Sidebar";
import { Button } from "./components/ui";
import { IncomingRequestDialog } from "./components/IncomingRequestDialog";
import { SessionBanners } from "./components/SessionBanners";
import { SessionViewer, VIEWER_STATES } from "./components/SessionViewer";
import { HomePage } from "./pages/Home";
import { SessionsPage } from "./pages/Sessions";
import { DevicesPage } from "./pages/Devices";
import { SettingsPage } from "./pages/Settings";
import { AboutPage } from "./pages/About";

function Shell() {
  const [page, setPage] = useState<PageId>("home");
  const [prefillId, setPrefillId] = useState<string | null>(null);
  const { loadError, reload, connections } = useApp();
  const outgoing = connections.outgoing;
  const viewing = outgoing !== null && (VIEWER_STATES as readonly string[]).includes(outgoing.state);

  function jumpToConnect(deviceId: string) {
    setPrefillId(deviceId);
    setPage("home");
  }

  return (
    <div className="flex h-full bg-bg">
      <Sidebar page={page} onNavigate={setPage} />
      <main className="flex min-w-0 flex-1 flex-col">
        <SessionBanners />
        <div className="min-h-0 flex-1 overflow-y-auto">
          <div className="mx-auto max-w-6xl px-5 py-6 sm:px-8 sm:py-7">
            {loadError ? (
              <div className="animate-enter flex items-start gap-3 rounded-xl border border-danger/35 bg-danger/10 p-5 text-[13px]">
                <AlertTriangle className="mt-0.5 h-5 w-5 shrink-0 text-danger" />
                <div>
                  <p className="font-semibold text-danger">ChuweyDesk could not start its native services.</p>
                  <p className="mt-1 text-muted">{loadError}</p>
                  <Button className="mt-3" onClick={() => void reload()}>
                    Try again
                  </Button>
                </div>
              </div>
            ) : (
              <div key={page} className="animate-enter">
                {page === "home" && (
                  <HomePage
                    prefillId={prefillId}
                    onPrefillConsumed={() => setPrefillId(null)}
                    onOpenSettings={() => setPage("settings")}
                    onOpenSessions={() => setPage("sessions")}
                  />
                )}
                {page === "sessions" && <SessionsPage onConnectDevice={jumpToConnect} />}
                {page === "devices" && <DevicesPage />}
                {page === "settings" && <SettingsPage />}
                {page === "about" && <AboutPage />}
              </div>
            )}
          </div>
        </div>
      </main>
      {viewing && outgoing && <SessionViewer outgoing={outgoing} />}
      <IncomingRequestDialog />
    </div>
  );
}

export default function App() {
  return (
    <AppProvider>
      <Shell />
    </AppProvider>
  );
}
