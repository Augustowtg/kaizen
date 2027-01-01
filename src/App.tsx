import { useCallback, useEffect, useMemo, useState } from "react";
import { ask, open } from "@tauri-apps/plugin-dialog";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { FolderOpen, FolderPlus } from "lucide-react";
import { workspaces as api } from "./app/api";
import { DocsView } from "./app/docs/DocsView";
import { ConfigMenu } from "./app/settings/ConfigMenu";
import { TokensPane } from "./app/settings/TokensPane";
import { UsagePane } from "./app/settings/UsagePane";
import { PluginsPane, SkillsPane } from "./app/settings/ExtensionsPane";
import { EditorExtensionsPane } from "./app/settings/EditorExtensionsPane";
import { TeamsView } from "./app/teams/TeamsView";
import { WorkspaceView } from "./app/workspace/WorkspaceView";
import { CodeView } from "./app/code/CodeView";
import { FileTree } from "./app/code/FileTree";
import { TasksView } from "./app/tasks/TasksView";
import { useTaskKeys } from "./app/tasks/useTaskKeys";
import { useTaskExecutor } from "./engine/useTaskExecutor";
import type { Workspace } from "./app/types";
import { useCodeMode } from "./app/code/useCodeMode";
import { disposeTerminal } from "./app/code/terminals";
import { onAgentStatus } from "./cli/api";
import { useAppUpdate } from "./app/update/useAppUpdate";
import { MarkdownEditor } from "./shared/MarkdownEditor";
import { errorText } from "./shared/format";

type TabId =
  | "chat"
  | "teams"
  | "terminal"
  | "docs"
  | "update"
  | "usage"
  | "extensions"
  | "orchestrator"
  | "config";

const TABS: { id: TabId; title: string }[] = [
  { id: "chat", title: "Chat" },
  { id: "teams", title: "Teams" },
  { id: "terminal", title: "Terminal" },
  { id: "docs", title: "Docs" },
  { id: "update", title: "Atualização" },
  { id: "usage", title: "Consumo" },
  { id: "extensions", title: "Extensões" },
  { id: "orchestrator", title: "Orquestrador" },
  { id: "config", title: "Configurações" },
];

const HELP: Record<TabId, string> = {
  chat: "Enter envia · / comandos · Tab troca de aba",
  teams: "Geral fala com o Diretor · #Nome manda só a esse bot",
  terminal: "Árvore, editor e terminal do workspace",
  docs: "docs/ do workspace, em markdown",
  update: "Versão nova do Kaizen",
  usage: "Cota e tokens do provedor",
  extensions: "Plugins, skills e extensões do editor",
  orchestrator: "Tarefas em execução",
  config: "Provedor, time, Teams e o restante",
};

export default function App() {
  const [list, setList] = useState<Workspace[]>([]);
  const [activeId, setActiveId] = useState<number | null>(null);
  const [running, setRunning] = useState<Set<number>>(new Set());
  const [chatting, setChatting] = useState<Set<number>>(new Set());
  const [error, setError] = useState<string | null>(null);
  const [tab, setTab] = useState<TabId>("chat");
  const [quitAsk, setQuitAsk] = useState(false);
  const code = useCodeMode(activeId);
  const updater = useAppUpdate();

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
    const ok = await ask(`Remover "${w.name}" da lista? A pasta não é apagada, só as tarefas e o histórico do agente.`, {
      title: "Kaizen",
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

  const visibleTabs = useMemo(
    () => TABS.filter((t) => t.id !== "update" || !!updater.update),
    [updater.update],
  );

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const typing = e.target instanceof HTMLTextAreaElement || e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement;
      if (e.key === "Tab" && !e.shiftKey && (e.target as HTMLElement | null)?.closest?.(".tf-tabs")) {
        e.preventDefault();
        const ids = visibleTabs.map((t) => t.id);
        const i = ids.indexOf(tab);
        setTab(ids[(i + 1) % ids.length]);
      }
      if (e.key === "Escape") {
        if (quitAsk) {
          setQuitAsk(false);
          return;
        }
        if (!typing) setQuitAsk(true);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [tab, visibleTabs, quitAsk]);

  useEffect(() => {
    const onTab = (e: Event) => {
      const id = (e as CustomEvent<TabId>).detail;
      if (id) setTab(id);
    };
    window.addEventListener("kaizen:tab", onTab);
    return () => window.removeEventListener("kaizen:tab", onTab);
  }, []);

  const active = list.find((w) => w.id === activeId) ?? null;

  return (
    <div className="tf-shell">
      <header className="tf-nav">
        <nav className="tf-tabs" aria-label="Abas">
          {visibleTabs.map((t) => (
            <button key={t.id} className="tf-tab" aria-selected={tab === t.id} onClick={() => setTab(t.id)}>
              {t.title}
            </button>
          ))}
        </nav>
        <button className="tf-quit" onClick={() => setQuitAsk(true)}>
          Sair
        </button>
      </header>
      <div className="tf-body">
        <aside className="tf-side">
          <div className="side-head">
            <span>Workspaces</span>
            <button className="icon-btn" title="Abrir pasta" onClick={() => void openFolder()}>
              <FolderPlus size={15} />
            </button>
          </div>
          {list.length === 0 ? (
            <button className="side-empty" onClick={() => void openFolder()}>
              <FolderOpen size={14} /> Abrir uma pasta
            </button>
          ) : (
            <ul className="ws-list">
              {list.map((w) => (
                <li key={w.id}>
                  <button className="ws-item" aria-current={w.id === activeId ? "page" : undefined} title={w.path} onClick={() => void select(w.id)}>
                    <span className={`ws-dot${running.has(w.id) ? " is-running" : ""}`} aria-hidden />
                    <span className="ws-name">{w.name}</span>
                  </button>
                  <button className="icon-btn ws-remove" title="Remover da lista" onClick={() => void remove(w)}>
                    ×
                  </button>
                </li>
              ))}
            </ul>
          )}
        </aside>
        <main className="tf-main">
          {error && <p className="inline-error banner">{error}</p>}
          {!active ? (
            <div className="blank">
              <h1>Nenhum workspace aberto</h1>
              <p>Escolha uma pasta. O Kaizen roda os agentes dentro dela.</p>
              <button className="btn-primary" onClick={() => void openFolder()}>
                <FolderOpen size={15} /> Abrir pasta
              </button>
            </div>
          ) : (
            <TabBody tab={tab} workspace={active} chatting={chatting.has(active.id)} code={code} updater={updater} onTab={setTab} />
          )}
        </main>
      </div>
      <footer className="tf-foot">{HELP[tab]} · Esc vai para Sair</footer>
      {quitAsk && (
        <div className="tf-confirm" role="dialog" aria-label="Sair">
          <div className="tf-confirm-box">
            <p>Deseja sair do Kaizen?</p>
            <div className="tf-confirm-actions">
              <button className="tf-yes" onClick={() => void getCurrentWindow().close()}>
                Sim
              </button>
              <button className="tf-no" onClick={() => setQuitAsk(false)}>
                Não
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

function TabBody({
  tab,
  workspace,
  chatting,
  code,
  updater,
  onTab,
}: {
  tab: TabId;
  workspace: Workspace;
  chatting: boolean;
  code: ReturnType<typeof useCodeMode>;
  updater: ReturnType<typeof useAppUpdate>;
  onTab: (tab: TabId) => void;
}) {
  const taskKeys = useTaskKeys(workspace.id);
  const executor = useTaskExecutor(workspace.id, tab === "orchestrator" || tab === "chat");

  if (tab === "chat") return <WorkspaceView workspace={workspace} chatting={chatting} code={code} />;
  if (tab === "teams") return <TeamsView workspaceId={workspace.id} />;
  if (tab === "terminal") {
    return (
      <div className="docs-view">
        <aside className="docs-list">
          <FileTree key={workspace.id} workspaceId={workspace.id} selected={code.file} onOpen={code.openFile} />
        </aside>
        <CodeView key={workspace.id} workspaceId={workspace.id} file={code.file} onDirty={code.setDirty} />
      </div>
    );
  }
  if (tab === "docs") return <DocsView workspaceId={workspace.id} />;
  if (tab === "update") {
    return (
      <div className="config-pane">
        <h3>{updater.update ? `Atualização ${updater.update.version}` : "Nenhuma versão nova"}</h3>
        <MarkdownEditor value={updater.update?.body || "Esta versão não tem notas."} readOnly label="Notas da versão" />
        {updater.error && <p className="inline-error">{updater.error}</p>}
        {updater.update && (
          <button className="btn-primary" onClick={() => void updater.install()}>
            Atualizar
          </button>
        )}
      </div>
    );
  }
  if (tab === "usage") {
    return (
      <div className="config-pane">
        <UsagePane />
        <TokensPane workspace={workspace} />
      </div>
    );
  }
  if (tab === "extensions") {
    return (
      <div className="config-pane">
        <PluginsPane />
        <SkillsPane />
        <EditorExtensionsPane />
      </div>
    );
  }
  if (tab === "orchestrator") {
    const keys = taskKeys;
    if (keys.length === 0) {
      return <p className="code-empty">{executor.state?.running.length ? "Há tarefas rodando." : "Nenhuma tarefa em execução."}</p>;
    }
    return <TasksView workspaceId={workspace.id} keys={keys} running={executor.state?.running ?? []} onClose={() => {}} />;
  }
  return <ConfigMenu inline initial="provider" workspace={workspace} onClose={() => onTab("chat")} onUsage={() => onTab("usage")} />;
}
