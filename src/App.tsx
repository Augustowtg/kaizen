import { useCallback, useEffect, useState } from "react";
import { ask, open } from "@tauri-apps/plugin-dialog";
import { FolderOpen } from "lucide-react";
import { workspaces as api } from "./app/api";
import { Navbar } from "./app/layout/Navbar";
import { Sidebar } from "./app/layout/Sidebar";
import { WorkspaceView } from "./app/workspace/WorkspaceView";
import type { Workspace } from "./app/types";
import { onAgentStatus } from "./cli/api";
import { errorText } from "./shared/format";

export default function App() {
  const [list, setList] = useState<Workspace[]>([]);
  const [activeId, setActiveId] = useState<number | null>(null);
  const [running, setRunning] = useState<Set<number>>(new Set());
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .list()
      .then((ws) => {
        setList(ws);
        setActiveId((cur) => cur ?? ws[0]?.id ?? null);
      })
      .catch((e) => setError(errorText(e)));
  }, []);

  useEffect(() => {
    const off = onAgentStatus(({ workspaceId, running: on }) =>
      setRunning((cur) => {
        const next = new Set(cur);
        if (on) next.add(workspaceId);
        else next.delete(workspaceId);
        return next;
      }),
    );
    return () => {
      off.then((f) => f());
    };
  }, []);

  const upsert = (w: Workspace) => setList((cur) => [w, ...cur.filter((x) => x.id !== w.id)]);

  const openFolder = useCallback(async () => {
    setError(null);
    try {
      const path = await open({ directory: true, multiple: false, title: "Abrir pasta como workspace" });
      if (typeof path !== "string") return;
      const w = await api.open(path);
      upsert(w);
      setActiveId(w.id);
    } catch (e) {
      setError(errorText(e));
    }
  }, []);

  const select = (id: number) => {
    setActiveId(id);
    api.touch(id).catch(() => {});
  };

  const remove = async (w: Workspace) => {
    const ok = await ask(
      `Remover "${w.name}" do Terra? A pasta não é apagada, só o to-do e o histórico do agente.`,
      { title: "Terra", kind: "warning" },
    );
    if (!ok) return;
    try {
      await api.remove(w.id);
      const rest = list.filter((x) => x.id !== w.id);
      setList(rest);
      if (activeId === w.id) setActiveId(rest[0]?.id ?? null);
    } catch (e) {
      setError(errorText(e));
    }
  };

  const active = list.find((w) => w.id === activeId) ?? null;

  return (
    <div className="shell">
      <Navbar workspace={active} />
      <Sidebar
        workspaces={list}
        activeId={activeId}
        runningIds={running}
        onSelect={select}
        onOpenFolder={openFolder}
        onRemove={remove}
      />
      <main className="main">
        {error && <p className="inline-error banner">{error}</p>}
        {active ? (
          <WorkspaceView workspace={active} />
        ) : (
          <div className="blank">
            <h1>Nenhum workspace aberto</h1>
            <p>Escolha uma pasta. O Terra roda os agentes dentro dela e guarda o to-do e o histórico.</p>
            <button className="btn-primary" onClick={openFolder}>
              <FolderOpen size={15} /> Abrir pasta
            </button>
          </div>
        )}
      </main>
    </div>
  );
}
