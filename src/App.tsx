import { useEffect, useState } from "react";
import { workspaces as api } from "./app/api";
import { TabPanel } from "./app/layout/TabPanel";
import { TabShell } from "./app/layout/TabShell";
import { useAppUpdate } from "./app/update/useAppUpdate";
import { errorText } from "./shared/format";
import type { Workspace } from "./app/types";

/** Sem Tauri o preview ainda precisa de uma pasta para as abas abrirem o conteúdo. */
const PREVIEW: Workspace = {
  id: 0,
  name: "preview",
  path: ".",
  createdAt: "",
  lastOpenedAt: null,
};

function inTauri() {
  return "__TAURI_INTERNALS__" in window || "__TAURI__" in window;
}

export default function App() {
  const [workspace, setWorkspace] = useState<Workspace | null>(null);
  const [error, setError] = useState<string | null>(null);
  const updater = useAppUpdate();

  useEffect(() => {
    let alive = true;
    (async () => {
      try {
        const list = await api.list();
        const current = list[0] ?? (await api.open(await api.cwd()));
        if (!alive) return;
        setWorkspace(current);
      } catch (e) {
        if (!alive) return;
        if (!inTauri()) {
          setWorkspace(PREVIEW);
          return;
        }
        setError(errorText(e));
      }
    })();
    return () => {
      alive = false;
    };
  }, []);

  return (
    <TabShell updateAvailable={!!updater.update}>
      {(tab, onHelp) => (
        <>
          {error && <p className="inline-error banner">{error}</p>}
          {workspace ? (
            <TabPanel tab={tab} workspace={workspace} updater={updater} onHelp={onHelp} />
          ) : (
            !error && <p className="provider-note">Abrindo a pasta do workspace…</p>
          )}
        </>
      )}
    </TabShell>
  );
}
