import { useState } from "react";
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
  const { loadError, reload, connections } = useApp();
  const outgoing = connections.outgoing;
  const viewing = outgoing !== null && (VIEWER_STATES as readonly string[]).includes(outgoing.state);

  return (
    <div className="flex h-full">
      <Sidebar page={page} onNavigate={setPage} />
      <main className="flex min-w-0 flex-1 flex-col">
        <SessionBanners />
        <div className="min-h-0 flex-1 overflow-y-auto">
        <div className="mx-auto max-w-6xl px-8 py-7">
          {loadError ? (
            <div className="rounded-lg border border-danger/40 bg-danger/10 p-4 text-[13px]">
              <p className="font-medium text-danger">ChuweyDesk could not start its native services.</p>
              <p className="mt-1 text-muted">{loadError}</p>
              <Button className="mt-3" onClick={() => void reload()}>
                Try again
              </Button>
            </div>
          ) : (
            <>
              {page === "home" && <HomePage onOpenSettings={() => setPage("settings")} onOpenSessions={() => setPage("sessions")} />}
              {page === "sessions" && <SessionsPage />}
              {page === "devices" && <DevicesPage />}
              {page === "settings" && <SettingsPage />}
              {page === "about" && <AboutPage />}
            </>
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
