import { useMemo, useState } from "react";
import { Plus } from "lucide-react";
import { ask } from "@tauri-apps/plugin-dialog";
import { STATUS_LABEL, TodoCard } from "./TodoCard";
import { TodoForm, type TodoDraft } from "./TodoForm";
import { useTodos } from "./useTodos";
import { useTaskExecutor } from "../../engine/useTaskExecutor";
import type { Todo, TodoStatus } from "../types";
import { shortDate } from "../../shared/format";

type View = "active" | "backlog";

/** Botões de filtro da aba Sessão, na ordem em que a tarefa anda. */
const FILTERS: { status: TodoStatus; empty: string }[] = [
  { status: "backlog", empty: "Nada a fazer nesta sessão. Use + para criar um item." },
  { status: "in_progress", empty: "Nada em andamento." },
  { status: "done", empty: "Nada concluído nesta sessão." },
];

interface Props {
  workspaceId: number;
  /** Começar: manda a tarefa para o chat do Sandbox. */
  onStart: (todoId: number) => Promise<void>;
  /** Por que não dá para começar agora; `null` = dá. */
  startBlocked: string | null;
  /** Assumir: encerra o agente da tarefa e continua ela no chat do Sandbox. */
  onTakeOver: (todoId: number) => Promise<void>;
  /** Por que não dá para assumir agora; `null` = dá. */
  takeOverBlocked: string | null;
}

/**
 * Tarefas do workspace. Sessão: as da sessão atual, filtradas por A fazer, Em andamento ou Concluídas.
 * Backlog: todos os itens, de todas as sessões.
 */
export function TodoPanel({ workspaceId, onStart, startBlocked, onTakeOver, takeOverBlocked }: Props) {
  const { items, session, error, create, update, remove } = useTodos(workspaceId);
  const [view, setView] = useState<View>("active");
  const [filter, setFilter] = useState<TodoStatus>("in_progress");
  const [editing, setEditing] = useState<Todo | "new" | null>(null);
  const exec = useTaskExecutor(workspaceId);
  const running = exec.state?.running ?? [];
  /** Começar em andamento: um segundo clique não manda outra. */
  const [starting, setStarting] = useState(false);

  const start = async (t: Todo) => {
    setStarting(true);
    await onStart(t.id);
    setStarting(false);
    // Acompanha a tarefa no filtro para onde ela foi.
    setFilter("in_progress");
  };

  const takeOver = async (t: Todo) => {
    setStarting(true);
    await onTakeOver(t.id);
    setStarting(false);
  };

  const inSession = items.filter((t) => session && t.sessionId === session.id);
  const filtered = inSession.filter((t) => t.status === filter);
  const tags = useMemo(() => [...new Set(items.map((t) => t.tag).filter(Boolean))].sort(), [items]);

  const save = async (d: TodoDraft) => {
    if (editing === "new") {
      await create(d);
      // Tarefa nova entra em A fazer: mostra esse filtro para ela aparecer.
      setFilter("backlog");
    } else if (editing) await update(editing.id, d);
    setEditing(null);
  };

  const confirmRemove = async (t: Todo) => {
    if (await ask(`Excluir "${t.name}"?`, { title: "Terra", kind: "warning" })) await remove(t.id);
  };

  const card = (t: Todo, showStatus = false) =>
    editing !== "new" && editing?.id === t.id ? (
      <TodoForm key={t.id} initial={t} tags={tags} onSubmit={save} onCancel={() => setEditing(null)} />
    ) : (
      <TodoCard
        key={t.id}
        todo={t}
        showStatus={showStatus}
        showSession={showStatus && t.sessionNumber !== session?.number}
        onMove={(status: TodoStatus) => update(t.id, { status })}
        onStart={() => start(t)}
        startBlocked={running.includes(t.key) ? "Um agente já está fazendo esta tarefa." : startBlocked}
        starting={starting}
        onTakeOver={t.status === "in_progress" && running.includes(t.key) ? () => takeOver(t) : undefined}
        takeOverBlocked={takeOverBlocked}
        onEdit={() => setEditing(t)}
        onRemove={() => confirmRemove(t)}
      />
    );

  return (
    <aside className="todo">
      <header className="todo-head">
        <div className="seg" role="tablist">
          <button role="tab" aria-selected={view === "active"} onClick={() => setView("active")}>
            Sessão <span className="count">{inSession.length}</span>
          </button>
          <button role="tab" aria-selected={view === "backlog"} onClick={() => setView("backlog")}>
            Backlog <span className="count">{items.length}</span>
          </button>
        </div>
        <div className="todo-head-actions">
          <button className="icon-btn" title="Novo item" onClick={() => setEditing("new")}>
            <Plus size={16} />
          </button>
        </div>
      </header>

      {session && (
        <p
          className="todo-session"
          title="A sessão dura uma conversa. Em Nova conversa, o que não foi finalizado passa para a próxima."
        >
          Sessão {session.number}
          <span>· desde {shortDate(session.startedAt.slice(0, 10))}</span>
          {(exec.state?.enabled || running.length > 0) && (
            <span className="todo-exec-state">
              · {running.length ? `executando ${running.join(", ")}` : "executor aguardando tarefas"}
            </span>
          )}
        </p>
      )}

      {exec.state?.stoppedReason && <p className="inline-error">
          {exec.state.enabled ? "Executor parado." : "Executor desligado."} {exec.state.stoppedReason}
        </p>}
      {exec.error && <p className="inline-error">{exec.error}</p>}

      {error && <p className="inline-error">{error}</p>}

      {view === "active" && (
        <div className="todo-filter" role="group" aria-label="Filtrar por status">
          {FILTERS.map(({ status }) => (
            <button key={status} aria-pressed={filter === status} onClick={() => setFilter(status)}>
              <span className={`status-dot status-${status}`}>{STATUS_LABEL[status]}</span>
              <span className="count">{inSession.filter((t) => t.status === status).length}</span>
            </button>
          ))}
        </div>
      )}

      <div className="todo-body">
        {editing === "new" && (
          <TodoForm
            tags={tags}
            onSubmit={save}
            onCancel={() => setEditing(null)}
          />
        )}

        {view === "active" ? (
          <div className="todo-section">
            {filtered.length === 0 && editing !== "new" ? (
              <p className="todo-empty">{FILTERS.find((f) => f.status === filter)?.empty}</p>
            ) : (
              filtered.map((t) => card(t))
            )}
          </div>
        ) : (
          <Section title="Todos os itens" count={items.length} empty="O backlog está vazio. Use + para criar um item.">
            {items.map((t) => card(t, true))}
          </Section>
        )}
      </div>
    </aside>
  );
}

function Section({
  title,
  count,
  empty,
  children,
}: {
  title: string;
  count: number;
  empty: string;
  children: React.ReactNode;
}) {
  return (
    <section className="todo-section">
      <h3>
        {title} <span className="count">{count}</span>
      </h3>
      {count === 0 ? <p className="todo-empty">{empty}</p> : children}
    </section>
  );
}
