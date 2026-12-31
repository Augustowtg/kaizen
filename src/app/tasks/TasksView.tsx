import { useMemo, useState } from "react";
import { Bot, Play, Square, X } from "lucide-react";
import { AgentFeed } from "../../cli/AgentFeed";
import { Composer } from "../../cli/Composer";
import type { AgentMessage } from "../../cli/types";
import { useAgent } from "../../cli/useAgent";
import { useFeedActions } from "../../cli/useFeedActions";
import { useTodos } from "../todo/useTodos";
import type { Todo } from "../types";

interface Props {
  workspaceId: number;
  /** Tarefas com histórico, na ordem em que começaram. */
  keys: string[];
  /** Tarefas rodando agora. */
  running: string[];
  /** Fecha o histórico de uma tarefa (ela não pode estar rodando). */
  onClose: (key: string) => void;
}

/** Aba Tarefas: uma aba por tarefa do executor, com o histórico de cada agente que trabalhou nela. */
export function TasksView({ workspaceId, keys, running, onClose }: Props) {
  const { items } = useTodos(workspaceId);
  const [picked, setPicked] = useState<string | null>(null);
  // Sem escolha do usuário, mostra a primeira que está rodando (ou a última que rodou).
  const active = picked && keys.includes(picked) ? picked : (running.find((k) => keys.includes(k)) ?? keys[keys.length - 1]);
  const todo = (key: string) => items.find((t) => t.key === key);

  return (
    <div className="tasks">
      <div className="subnav tasks-nav" role="tablist" aria-label="Tarefas">
        {keys.map((key) => {
          const t = todo(key);
          const name = t?.name ?? key;
          const busy = running.includes(key);
          const state = taskState(t, busy);
          return (
            <div key={key} className="subnav-tab">
              <button
                role="tab"
                aria-selected={key === active}
                title={`${name} (${state.label})`}
                onClick={() => setPicked(key)}
                onAuxClick={(e) => e.button === 1 && !busy && onClose(key)}
              >
                <span className={`task-dot is-${state.id}`} role="img" aria-label={state.label} />
                <span className="tasks-nav-name">{name}</span>
              </button>
              {!busy && (
                <button
                  className="subnav-close"
                  title="Fechar o histórico desta tarefa"
                  aria-label={`Fechar o histórico de ${name}`}
                  onClick={() => onClose(key)}
                >
                  <X size={12} />
                </button>
              )}
            </div>
          );
        })}
      </div>
      {active && (
        <TaskHistory
          key={active}
          workspaceId={workspaceId}
          taskKey={active}
          state={taskState(todo(active), running.includes(active))}
        />
      )}
    </div>
  );
}

interface TaskState {
  id: "running" | "done" | "stopped";
  label: string;
}

function taskState(todo: Todo | undefined, running: boolean): TaskState {
  if (running) return { id: "running", label: "executando" };
  if (todo?.status === "done") return { id: "done", label: "concluída" };
  return { id: "stopped", label: "parada sem concluir" };
}

/** Mandado pelo botão Continuar. */
const CONTINUE =
  "Continue esta tarefa de onde parou. Confira o que já está nos arquivos, termine só ela e registre a conclusão.";

/** Subagente spawnado durante a task. */
interface Subagent {
  /** Id do tool_use que spawnou o agente: as mensagens dele trazem esse id em `parentId`. */
  id: string;
  type: string;
  description: string;
  prompt: string;
  working: boolean;
  messages: AgentMessage[];
}

/** Ferramentas que spawnam agentes: Claude Code (Agent, antes Task) e OpenCode (task). */
const SPAWN_TOOLS = new Set(["Agent", "Task", "task"]);

/** Separa as mensagens da task entre o agente principal e cada subagente. */
function splitAgents(messages: AgentMessage[], running: boolean): { main: AgentMessage[]; subagents: Subagent[] } {
  const main: AgentMessage[] = [];
  const subagents = new Map<string, Subagent>();
  const ended = new Set<string>();
  const lastRun = messages[messages.length - 1]?.runId;
  const runOf = new Map<string, string>();

  for (const m of messages) {
    const e = m.event;
    if (e.kind === "tool_use" && SPAWN_TOOLS.has(e.name)) {
      const input = (e.input ?? {}) as Record<string, unknown>;
      const text = (k: string) => (typeof input[k] === "string" ? (input[k] as string) : "");
      subagents.set(e.id, {
        id: e.id,
        type: text("subagent_type") || "Subagente",
        description: text("description"),
        prompt: text("prompt"),
        working: false,
        messages: [],
      });
      runOf.set(e.id, m.runId);
    }
    // Em segundo plano, a ferramenta responde logo que inicia o agente: ele ainda está trabalhando.
    if (e.kind === "tool_result" && !e.content.startsWith("Async agent launched")) ended.add(e.toolUseId);
    if (m.parentId === null) main.push(m);
    else subagents.get(m.parentId)?.messages.push(m);
  }
  for (const s of subagents.values()) s.working = running && runOf.get(s.id) === lastRun && !ended.has(s.id);
  return { main, subagents: [...subagents.values()] };
}

function TaskHistory({ workspaceId, taskKey, state }: { workspaceId: number; taskKey: string; state: TaskState }) {
  const agent = useAgent(workspaceId, taskKey);
  const actions = useFeedActions(agent.send, true);
  const [picked, setPicked] = useState<string | null>(null);
  const { main, subagents } = useMemo(() => splitAgents(agent.messages, agent.running), [agent.messages, agent.running]);
  const sub = subagents.find((s) => s.id === picked);

  return (
    <div className="task-history">
      <nav className="task-agents" aria-label="Agentes da tarefa">
        <span className="config-nav-title">Agentes · {subagents.length + 1}</span>
        <AgentButton
          name="Agente principal"
          detail={taskKey}
          working={agent.running}
          active={!sub}
          onClick={() => setPicked(null)}
        />
        {subagents.map((s) => (
          <AgentButton
            key={s.id}
            name={s.type}
            detail={s.description}
            working={s.working}
            active={s.id === sub?.id}
            onClick={() => setPicked(s.id)}
          />
        ))}
      </nav>
      <section className="task-feed">
        <header className="task-feed-head">
          <span className={`task-dot is-${state.id}`} aria-hidden />
          <span>{state.label}</span>
          <span className="grow" />
          {agent.running && (
            <button className="btn-ghost" title="Parar esta tarefa e todos os agentes dela" onClick={agent.cancel}>
              <Square size={11} fill="currentColor" /> Parar
            </button>
          )}
          {!agent.running && !agent.loading && state.id === "stopped" && actions.onAnswer && (
            <button
              className="btn-ghost"
              title="Retoma a conversa desta tarefa de onde parou"
              onClick={() => actions.onAnswer?.(CONTINUE).catch(() => {})}
            >
              <Play size={11} fill="currentColor" /> Continuar
            </button>
          )}
        </header>
        {sub ? (
          <AgentFeed
            key={sub.id}
            messages={sub.messages}
            running={sub.working}
            loading={agent.loading}
            intro={sub.prompt}
            empty="Este agente ainda não registrou nada."
          />
        ) : (
          <AgentFeed
            key="main"
            messages={main}
            running={agent.running}
            loading={agent.loading}
            empty="O histórico desta tarefa foi apagado."
            {...actions}
          />
        )}
        {agent.error && <p className="inline-error composer-error">{agent.error}</p>}
        {/* O subagente não recebe mensagem: a conversa é com o agente principal da tarefa. */}
        {!sub && (
          <Composer
            running={agent.running}
            // Como as respostas dos cartões: na sessão da tarefa, sem melhorar o pedido nem o Divisor.
            onSend={async (_, text) => actions.onAnswer?.(text)}
            onCancel={agent.cancel}
            placeholder="Continue a conversa desta tarefa"
            draftKey={`${workspaceId}:${taskKey}`}
          />
        )}
      </section>
    </div>
  );
}

function AgentButton({
  name,
  detail,
  working,
  active,
  onClick,
}: {
  name: string;
  detail: string;
  working: boolean;
  active: boolean;
  onClick: () => void;
}) {
  return (
    <button className="config-nav-item task-agent" aria-current={active ? "page" : undefined} title={detail || name} onClick={onClick}>
      <Bot size={14} aria-hidden />
      <span className="task-agent-text">
        <span>{name}</span>
        {detail && <span className="task-agent-detail">{detail}</span>}
      </span>
      {working && <span className="tab-dot" role="img" aria-label="trabalhando" />}
    </button>
  );
}
