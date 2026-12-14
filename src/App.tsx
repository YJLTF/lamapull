import { useEffect } from "react";
import { HashRouter, Routes, Route } from "react-router";
import { Toaster } from "@/components/ui/sonner";
import { AppSidebar } from "@/components/app-sidebar";
import { SearchPage } from "@/pages/search";
import { ModelDetailPage } from "@/pages/model-detail";
import { DownloadsPage } from "@/pages/downloads";
import { LibraryPage } from "@/pages/library";
import { SettingsPage } from "@/pages/settings";
import { bindDownloadEvents } from "@/stores/downloads";

function App() {
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    void bindDownloadEvents().then((fn) => {
      unlisten = fn;
    });
    return () => unlisten?.();
  }, []);

  return (
    <HashRouter>
      <div className="flex h-screen overflow-hidden bg-background">
        <AppSidebar />
        <main className="flex-1 overflow-y-auto">
          <Routes>
            <Route path="/" element={<SearchPage />} />
            <Route path="/model/:namespace/:name" element={<ModelDetailPage />} />
            <Route path="/downloads" element={<DownloadsPage />} />
            <Route path="/library" element={<LibraryPage />} />
            <Route path="/settings" element={<SettingsPage />} />
          </Routes>
        </main>
      </div>
      <Toaster position="bottom-right" />
    </HashRouter>
  );
}

export default App;
