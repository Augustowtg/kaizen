import { Bot, Check, GitCommitHorizontal, Hand, Pencil, Play, RotateCcw, Trash2 } from "lucide-react";
import type { Todo, TodoStatus } from "../types";
import { shortDate } from "../../shared/format";

/** Nome do filtro, que reúne várias tarefas. */
export const STATUS_LABEL: Record<TodoStatus, string> = {
  backlog: "A fazer",
  in_progress: "Em andamento",
  done: "Concluídas",
};

/** Status de uma tarefa só, no cartão. */
const CARD_STATUS: Record<TodoStatus, string> = { ...STATUS_LABEL, done: "Concluída" };

interface Props {
  todo: Todo;
  showStatus?: boolean;
  /** Mostra de qual sessão a tarefa é (no Backlog, para as de outras sessões). */
  showSession?: boolean;
  onMove: (status: TodoStatus) => void;
  /** Começar (tarefa A fazer): vai para o chat do Sandbox. */
  onStart: () => void;
  startBlocked: string | null;
  starting: boolean;
  /** Assumir: só em tarefa em andamento com um agente rodando. */
  onTakeOver?: () => void;
  takeOverBlocked: string | null;
  onEdit: () => void;
  onRemove: () => void;
}

/** Próximo passo natural de cada status. */
const NEXT: Record<TodoStatus, { to: TodoStatus; label: string; Icon: typeof Play }> = {
  backlog: { to: "in_progress", label: "Começar", Icon: Play },
  in_progress: { to: "done", label: "Concluir", Icon: Check },
  done: { to: "in_progress", label: "Reabrir", Icon: RotateCcw },
};

export function TodoCard(props: Props) {
  const { todo, showStatus, showSession, onMove, onStart, startBlocked, starting, onTakeOver, takeOverBlocked, onEdit, onRemove } = props;
  const next = NEXT[todo.status];
  return (
    <article className={`todo-card status-${todo.status}`}>
      <div className="todo-card-head">
        <h4 onDoubleClick={onEdit}>{todo.name}</h4>
        <div className="todo-card-actions">
          {onTakeOver && (
            <button
              className="icon-btn"
              title={takeOverBlocked ?? "Assumir no Sandbox"}
              aria-label="Assumir no Sandbox"
              disabled={takeOverBlocked !== null || starting}
              onClick={onTakeOver}
            >
              <Hand size={14} />
            </button>
          )}
          {todo.status === "backlog" ? (
            <button
              className="icon-btn"
              title={startBlocked ?? "Começar no Sandbox"}
              disabled={startBlocked !== null || starting}
              onClick={onStart}
            >
              <next.Icon size={14} />
            </button>
          ) : (
            <button className="icon-btn" title={next.label} onClick={() => onMove(next.to)}>
              <next.Icon size={14} />
            </button>
          )}
          <button className="icon-btn" title="Editar" onClick={onEdit}>
            <Pencil size={14} />
          </button>
          <button className="icon-btn danger" title="Excluir" onClick={onRemove}>
            <Trash2 size={14} />
          </button>
        </div>
      </div>
      {todo.description && <p className="todo-card-desc">{todo.description}</p>}
      {todo.summary.length > 0 && (
        <ul className="todo-card-summary" aria-label="O que foi feito">
          {todo.summary.map((s, i) => (
            <li key={i}>{s}</li>
          ))}
        </ul>
      )}
      <div className="todo-card-foot">
        {showStatus && <span className={`status-dot status-${todo.status}`}>{CARD_STATUS[todo.status]}</span>}
        {todo.tag && <span className="tag">{todo.tag}</span>}
        {todo.origin === "agent" && (
          <span className="todo-origin" title="Registrada pelo agente">
            <Bot size={12} aria-label="Registrada pelo agente" />
          </span>
        )}
        <span className="todo-key" title="Chave da tarefa (usada pelo agente e no commit)">
          {todo.key}
        </span>
        {todo.commitHash && (
          <span className="todo-commit" title={`Commit ${todo.commitHash}`}>
            <GitCommitHorizontal size={12} aria-hidden />
            {todo.commitHash.slice(0, 7)}
          </span>
        )}
        {showSession && todo.sessionNumber != null && <span className="todo-key">sessão {todo.sessionNumber}</span>}
        <time dateTime={todo.date}>{shortDate(todo.date)}</time>
      </div>
    </article>
  );
}
