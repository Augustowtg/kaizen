import { useCallback, useEffect, useState } from "react";
import { ask, open } from "@tauri-apps/plugin-dialog";
import { FolderOpen } from "lucide-react";
import { workspaces as api } from "./app/api";
import { Navbar } from "./app/layout/Navbar";
import { Sidebar } from "./app/layout/Sidebar";
import { WorkspaceView } from "./app/workspace/WorkspaceView";
import type { Workspace } from "./app/types";
import { usePanelWidth } from "./app/settings/usePanelWidth";
import { useSettings } from "./app/settings/SettingsContext";
import { useCodeMode } from "./app/code/useCodeMode";
import { disposeTerminal } from "./app/code/terminals";
import { onAgentStatus } from "./cli/api";
import { Resizer } from "./shared/Resizer";
import { errorText } from "./shared/format";

const SIDEBAR = { initial: 232, min: 180, max: 480 };
/** Espaço mínimo que sobra para o workspace ao alargar a sidebar. */
const MAIN_MIN = 640;

export default function App() {
  const [list, setList] = useState<Workspace[]>([]);
  const [activeId, setActiveId] = useState<number | null>(null);
  /** Workspaces com algum agente trabalhando (conversa ou task). */
  const [running, setRunning] = useState<Set<number>>(new Set());
  /** Workspaces com a conversa do Sandbox em andamento. */
  const [chatting, setChatting] = useState<Set<number>>(new Set());
  const [error, setError] = useState<string | null>(null);
  const code = useCodeMode(activeId);
  const sidebar = usePanelWidth("sidebarWidth", SIDEBAR.initial);
  const { settings, update } = useSettings();
  const collapsed = settings.layout?.sidebarCollapsed ?? false;
  const toggleSidebar = () =>
    update((s) => ({ ...s, layout: { ...s.layout, sidebarCollapsed: !(s.layout?.sidebarCollapsed ?? false) } }));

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
    const mark = (id: number, on: boolean) => (cur: Set<number>) => {
      const next = new Set(cur);
      if (on) next.add(id);
      else next.delete(id);
      return next;
    };
    const off = onAgentStatus((s) => {
      setRunning(mark(s.workspaceId, s.workspaceRunning));
      if (s.taskKey === null) setChatting(mark(s.workspaceId, s.running));
    });
    return () => {
      off.then((f) => f());
    };
  }, []);

  const upsert = (w: Workspace) => setList((cur) => [w, ...cur.filter((x) => x.id !== w.id)]);

  const openFolder = useCallback(async () => {
    setError(null);
    try {
      const path = await open({ directory: true, multiple: false, title: "Abrir pasta como workspace" });
      if (typeof path !== "string" || !(await code.leave())) return;
      const w = await api.open(path);
      upsert(w);
      setActiveId(w.id);
    } catch (e) {
      setError(errorText(e));
    }
  }, [code.leave]);

  const select = async (id: number) => {
    if (id !== activeId && !(await code.leave())) return;
    setActiveId(id);
    api.touch(id).catch(() => {});
  };

  const remove = async (w: Workspace) => {
    const ok = await ask(`Remover "${w.name}" do Terra? A pasta não é apagada, só as tarefas e o histórico do agente.`, {
      title: "Terra",
      kind: "warning",
    });
    if (!ok || (w.id === activeId && !(await code.leave()))) return;
    try {
      await api.remove(w.id);
      disposeTerminal(w.id);
      const rest = list.filter((x) => x.id !== w.id);
      setList(rest);
      if (activeId === w.id) setActiveId(rest[0]?.id ?? null);
    } catch (e) {
      setError(errorText(e));
    }
  };

  const active = list.find((w) => w.id === activeId) ?? null;

  return (
    <div
      className={`shell${collapsed ? " is-side-collapsed" : ""}`}
      style={{ "--sidebar-w": `${sidebar.width}px` } as React.CSSProperties}
    >
      <Navbar workspace={active} />
      <Sidebar
        workspaces={list}
        activeId={activeId}
        runningIds={running}
        onSelect={select}
        onOpenFolder={openFolder}
        onRemove={remove}
        collapsed={collapsed}
        onToggleCollapsed={toggleSidebar}
        code={code.on && active ? { workspace: active, file: code.file, onOpen: code.openFile } : null}
      />
      {!collapsed && (
      <Resizer
        className="resizer-sidebar"
        label="Largura da sidebar"
        value={sidebar.width}
        min={SIDEBAR.min}
        max={() => Math.min(SIDEBAR.max, window.innerWidth - MAIN_MIN)}
        direction={1}
        onChange={sidebar.setLive}
        onCommit={sidebar.commit}
        onReset={sidebar.reset}
      />
      )}
      <main className="main">
        {error && <p className="inline-error banner">{error}</p>}
        {active ? (
          <WorkspaceView workspace={active} chatting={chatting.has(active.id)} code={code} />
        ) : (
          <div className="blank">
            <h1>Nenhum workspace aberto</h1>
            <p>Escolha uma pasta. O Terra roda os agentes dentro dela e guarda as tarefas e o histórico.</p>
            <button className="btn-primary" onClick={openFolder}>
              <FolderOpen size={15} /> Abrir pasta
            </button>
          </div>
        )}
      </main>
    </div>
  );
}
