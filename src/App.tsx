import { useCallback, useEffect, useMemo, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { FolderOpen } from "lucide-react";
import { workspaces as api } from "./app/api";
import { ChatView } from "./app/chat/ChatView";
import { HELP_NORMAL } from "./app/chat/mode";
import { DocsView } from "./app/docs/DocsView";
import { ConfigMenu } from "./app/settings/ConfigMenu";
import { TokensPane } from "./app/settings/TokensPane";
import { UsagePane } from "./app/settings/UsagePane";
import { PluginsPane, SkillsPane } from "./app/settings/ExtensionsPane";
import { EditorExtensionsPane } from "./app/settings/EditorExtensionsPane";
import { TeamsView } from "./app/teams/TeamsView";
import { TodoPanel } from "./app/todo/TodoPanel";
import { CodeView } from "./app/code/CodeView";
import { FileTree } from "./app/code/FileTree";
import { TasksView } from "./app/tasks/TasksView";
import { useTaskKeys } from "./app/tasks/useTaskKeys";
import { useTaskExecutor } from "./engine/useTaskExecutor";
import type { Workspace } from "./app/types";
import { useCodeMode } from "./app/code/useCodeMode";
import { useAgent } from "./cli/useAgent";
import { useRunOptions } from "./cli/useRunOptions";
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
  chat: HELP_NORMAL,
  teams: "i escrever · Tab trocar aba · Esc ir para Sair",
  terminal: "Tab trocar aba · Esc ir para Sair",
  docs: "Tab trocar aba · Esc ir para Sair",
  update: "Tab trocar aba · Esc ir para Sair",
  usage: "Tab trocar aba · Esc ir para Sair",
  extensions: "Tab trocar aba · Esc ir para Sair",
  orchestrator: "Tab trocar aba · Esc ir para Sair",
  config: "Tab trocar aba · Esc ir para Sair",
};

export default function App() {
  const [list, setList] = useState<Workspace[]>([]);
  const [activeId, setActiveId] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [tab, setTab] = useState<TabId>("chat");
  const [quitAsk, setQuitAsk] = useState(false);
  const [help, setHelp] = useState(HELP_NORMAL);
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

  const visibleTabs = useMemo(
    () => TABS.filter((t) => t.id !== "update" || !!updater.update),
    [updater.update],
  );

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const area = e.target instanceof HTMLTextAreaElement ? e.target : null;
      const writing =
        (area && !area.readOnly) || e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement;
      if (e.key === "Tab" && !e.shiftKey && !writing) {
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
        if (!writing) setQuitAsk(true);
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
        <button
          className="tf-workspace"
          title={active ? `${active.path} · clique troca de workspace` : "Abrir pasta"}
          onClick={() => {
            if (list.length < 2) {
              void openFolder();
              return;
            }
            const i = list.findIndex((w) => w.id === activeId);
            const next = list[(i + 1) % list.length];
            setActiveId(next.id);
            api.touch(next.id).catch(() => {});
          }}
        >
          {active?.name ?? "Abrir pasta"}
        </button>
        <button className="tf-quit" onClick={() => setQuitAsk(true)}>
          Sair
        </button>
      </header>
      <div className="tf-body">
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
            <TabBody tab={tab} workspace={active} code={code} updater={updater} onTab={setTab} onHelp={setHelp} />
          )}
        </main>
      </div>
      <footer className="tf-foot"> {tab === "chat" ? help : HELP[tab]}</footer>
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
  code,
  updater,
  onTab,
  onHelp,
}: {
  tab: TabId;
  workspace: Workspace;
  code: ReturnType<typeof useCodeMode>;
  updater: ReturnType<typeof useAppUpdate>;
  onTab: (tab: TabId) => void;
  onHelp: (help: string) => void;
}) {
  const taskKeys = useTaskKeys(workspace.id);
  const executor = useTaskExecutor(workspace.id, tab === "orchestrator" || tab === "chat");

  if (tab === "chat") return <ChatView workspace={workspace} onHelp={onHelp} />;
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
    return (
      <div className="tf-orch">
        <OrchTodos workspace={workspace} />
        {keys.length === 0 ? (
          <p className="code-empty">{executor.state?.running.length ? "Há tarefas rodando." : "Nenhuma tarefa em execução."}</p>
        ) : (
          <TasksView workspaceId={workspace.id} keys={keys} running={executor.state?.running ?? []} onClose={() => {}} />
        )}
      </div>
    );
  }
  return <ConfigMenu inline initial="provider" workspace={workspace} onClose={() => onTab("chat")} onUsage={() => onTab("usage")} />;
}

function OrchTodos({ workspace }: { workspace: Workspace }) {
  const agent = useAgent(workspace.id);
  const run = useRunOptions();
  const missing = run.agent?.installed ? null : `${run.agent?.label ?? "Agente"} não encontrado no PATH`;
  const blocked = agent.running ? "O chat está trabalhando." : missing;
  return (
    <TodoPanel
      workspaceId={workspace.id}
      startBlocked={blocked}
      takeOverBlocked={blocked}
      onStart={async (id) => {
        if (run.agent) await agent.startTask(id, run.agent.id, { ...run.options(), instructions: undefined, splitter: undefined });
      }}
      onTakeOver={async (id) => {
        if (run.agent) await agent.takeOver(id, run.agent.id, { ...run.options(), instructions: undefined, splitter: undefined });
      }}
    />
  );
}
