import { useCallback, useEffect, useRef, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { Code, History, X } from "lucide-react";
import { Sandbox } from "./Sandbox";
import { TasksView } from "../tasks/TasksView";
import { useClosedTasks } from "../tasks/useClosedTasks";
import { useTaskKeys } from "../tasks/useTaskKeys";
import { useTaskExecutor } from "../../engine/useTaskExecutor";
import { SkillTab } from "../skills/SkillTab";
import { AgentTab } from "../team/AgentTab";
import { CodeView } from "../code/CodeView";
import type { useCodeMode } from "../code/useCodeMode";
import { onOpenTab, type DocTabState } from "./openTab";
import type { Workspace } from "../types";

/** "sandbox", "tasks", `skill:<pasta>` ou `agent:<id>`. */
type TabId = string;

/** Sem tarefas rodando; fixo, para não mudar a cada render. */
const NONE: string[] = [];

/** `chatting`: o agente do Sandbox está trabalhando agora (bola verde ao lado de Sandbox). */
export function WorkspaceView({
  workspace,
  chatting,
  code,
}: {
  workspace: Workspace;
  chatting: boolean;
  code: ReturnType<typeof useCodeMode>;
}) {
  const [picked, setPicked] = useState<TabId>("sandbox");
  const taskKeys = useTaskKeys(workspace.id);
  const executor = useTaskExecutor(workspace.id, true);
  const running = executor.state?.running ?? NONE;
  const history = useClosedTasks(workspace.id, taskKeys, running);
  /** Skills e agentes abertos em abas, na ordem em que foram abertos. */
  const [docs, setDocs] = useState<TabId[]>([]);
  const [docState, setDocState] = useState<Record<TabId, DocTabState>>({});

  /** Vai para uma aba, saindo do modo código. */
  const show = async (id: TabId) => {
    if (code.on && !(await code.setMode(false))) return;
    setPicked(id);
  };
  const latestShow = useRef(show);
  latestShow.current = show;

  useEffect(
    () =>
      onOpenTab((id) => {
        setDocs((cur) => (cur.includes(id) ? cur : [...cur, id]));
        void latestShow.current(id);
      }),
    [],
  );

  const onDocState = useCallback((id: TabId, s: DocTabState) => setDocState((cur) => ({ ...cur, [id]: s })), []);

  const closeDoc = async (id: TabId) => {
    const s = docState[id];
    if (s?.dirty) {
      const ok = await ask(`"${s.title}" tem mudanças não salvas. Fechar mesmo assim e perder as mudanças?`, {
        title: "Terra",
        kind: "warning",
      });
      if (!ok) return;
    }
    setDocs((cur) => cur.filter((d) => d !== id));
    setDocState(({ [id]: _, ...rest }) => rest);
    if (picked === id) setPicked("sandbox");
  };

  // Tarefas aparece quando a primeira começa e fica, com o histórico, até ser fechada ou "Nova conversa".
  const working = running.length > 0;
  const tabs: { id: TabId; label: string; working: boolean; onClose?: () => void }[] = [
    { id: "sandbox", label: "Sandbox", working: chatting },
    ...(history.open.length > 0
      ? [{ id: "tasks", label: "Tarefas", working, onClose: working ? undefined : () => history.close(history.open) }]
      : []),
  ];
  const ids = [...tabs.map((t) => t.id), ...docs];
  const tab = ids.includes(picked) ? picked : "sandbox";
  /** Aba visível: no modo código, nenhuma (todas continuam como estavam). */
  const visible = code.on ? null : tab;

  return (
    <div className="workspace">
      <div className="subnav" role="tablist">
        {tabs.map((t) => (
          <div key={t.id} className={t.onClose ? "subnav-tab" : "subnav-tab is-fixed"}>
            <button
              role="tab"
              aria-selected={visible === t.id}
              onClick={() => void show(t.id)}
              onAuxClick={(e) => e.button === 1 && t.onClose?.()}
            >
              {t.label}
              {t.working && (
                <span className="tab-dot" role="img" aria-label="agente trabalhando" title="O agente está trabalhando" />
              )}
            </button>
            {t.onClose && (
              <button
                className="subnav-close"
                title="Fechar o histórico de tarefas"
                aria-label="Fechar o histórico de tarefas"
                onClick={t.onClose}
              >
                <X size={12} />
              </button>
            )}
          </div>
        ))}
        {docs.map((id) => {
          const s = docState[id];
          const name = id.slice(id.indexOf(":") + 1);
          return (
            <div key={id} className="subnav-tab">
              <button
                role="tab"
                aria-selected={visible === id}
                title={`${id.startsWith("agent:") ? "Agente" : "Skill"} ${s?.title ?? name}`}
                onClick={() => void show(id)}
                onAuxClick={(e) => e.button === 1 && closeDoc(id)}
              >
                {s?.title ?? name}
                {s?.dirty && (
                  <span className="tab-unsaved" role="img" aria-label="mudanças não salvas" title="Mudanças não salvas">
                    •
                  </span>
                )}
              </button>
              <button className="subnav-close" title="Fechar" aria-label={`Fechar ${s?.title ?? name}`} onClick={() => closeDoc(id)}>
                <X size={12} />
              </button>
            </div>
          );
        })}
        <div className="subnav-end">
          {history.closedCount > 0 && (
            <button
              className="subnav-action"
              title="Mostra de novo os históricos de tarefa fechados"
              onClick={() => {
                history.reopen();
                void show("tasks");
              }}
            >
              <History size={13} aria-hidden /> Reabrir tarefas ({history.closedCount})
            </button>
          )}
          <button
            className="subnav-action"
            aria-pressed={code.on}
            title={code.on ? "Voltar do modo código" : "Arquivos, editor e terminal do workspace"}
            onClick={() => void code.setMode(!code.on)}
          >
            <Code size={13} aria-hidden /> Código
          </button>
        </div>
      </div>
      {executor.state?.stoppedReason && <p className="executor-note">{executor.state.stoppedReason}</p>}
      {executor.error && <p className="inline-error">{executor.error}</p>}
      <div className="workspace-body">
        {/* Continua montado nas outras abas: não perde o texto do input nem a posição do histórico. */}
        <div className={`workspace-pane${visible === "sandbox" ? "" : " is-hidden"}`}>
          <Sandbox key={workspace.id} workspace={workspace} hasTasks={taskKeys.length > 0} />
        </div>
        {tab === "tasks" && (
          <div className={`workspace-pane${visible === "tasks" ? "" : " is-hidden"}`}>
            <TasksView
              key={workspace.id}
              workspaceId={workspace.id}
              keys={history.open}
              running={running}
              onClose={(key) => history.close([key])}
            />
          </div>
        )}
        {/* As abas de skill e de agente também ficam montadas: o que foi editado e não salvo continua lá. */}
        {docs.map((id) => {
          const Doc = id.startsWith("agent:") ? AgentDocPane : SkillDocPane;
          return (
            <div key={id} className={`workspace-pane${visible === id ? "" : " is-hidden"}`}>
              <Doc tab={id} active={visible === id} onState={onDocState} />
            </div>
          );
        })}
        {code.on && (
          <div className="workspace-pane">
            <CodeView key={workspace.id} workspaceId={workspace.id} file={code.file} onDirty={code.setDirty} />
          </div>
        )}
      </div>
    </div>
  );
}

interface DocPaneProps {
  tab: TabId;
  active: boolean;
  onState: (tab: TabId, s: DocTabState) => void;
}
const SkillDocPane = ({ tab, ...rest }: DocPaneProps) => <SkillTab dir={tab.slice("skill:".length)} {...rest} />;
const AgentDocPane = ({ tab, ...rest }: DocPaneProps) => <AgentTab id={tab.slice("agent:".length)} {...rest} />;
