import { Check, Pencil, Play, RotateCcw, Trash2 } from "lucide-react";
import type { Todo, TodoStatus } from "../types";
import { shortDate } from "../../shared/format";

export const STATUS_LABEL: Record<TodoStatus, string> = {
  backlog: "Backlog",
  in_progress: "In progress",
  done: "Done",
};

interface Props {
  todo: Todo;
  showStatus?: boolean;
  onMove: (status: TodoStatus) => void;
  onEdit: () => void;
  onRemove: () => void;
}

/** Próximo passo natural de cada status. */
const NEXT: Record<TodoStatus, { to: TodoStatus; label: string; Icon: typeof Play }> = {
  backlog: { to: "in_progress", label: "Começar", Icon: Play },
  in_progress: { to: "done", label: "Concluir", Icon: Check },
  done: { to: "in_progress", label: "Reabrir", Icon: RotateCcw },
};

export function TodoCard({ todo, showStatus, onMove, onEdit, onRemove }: Props) {
  const next = NEXT[todo.status];
  return (
    <article className={`todo-card status-${todo.status}`}>
      <div className="todo-card-head">
        <h4 onDoubleClick={onEdit}>{todo.name}</h4>
        <div className="todo-card-actions">
          <button className="icon-btn" title={next.label} onClick={() => onMove(next.to)}>
            <next.Icon size={14} />
          </button>
          <button className="icon-btn" title="Editar" onClick={onEdit}>
            <Pencil size={14} />
          </button>
          <button className="icon-btn danger" title="Excluir" onClick={onRemove}>
            <Trash2 size={14} />
          </button>
        </div>
      </div>
      {todo.description && <p className="todo-card-desc">{todo.description}</p>}
      <div className="todo-card-foot">
        {showStatus && <span className={`status-dot status-${todo.status}`}>{STATUS_LABEL[todo.status]}</span>}
        {todo.tag && <span className="tag">{todo.tag}</span>}
        <time dateTime={todo.date}>{shortDate(todo.date)}</time>
      </div>
    </article>
  );
}
