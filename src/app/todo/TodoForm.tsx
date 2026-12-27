import { useState } from "react";
import type { Todo, TodoStatus } from "../types";
import { STATUS_LABEL } from "./TodoCard";
import { today } from "../../shared/format";

export interface TodoDraft {
  name: string;
  description: string;
  tag: string;
  status: TodoStatus;
  date: string;
}

interface Props {
  initial?: Todo;
  defaultStatus?: TodoStatus;
  tags: string[];
  onSubmit: (d: TodoDraft) => Promise<void>;
  onCancel: () => void;
}

export function TodoForm({ initial, defaultStatus = "backlog", tags, onSubmit, onCancel }: Props) {
  const [d, setD] = useState<TodoDraft>({
    name: initial?.name ?? "",
    description: initial?.description ?? "",
    tag: initial?.tag ?? "",
    status: initial?.status ?? defaultStatus,
    date: initial?.date ?? today(),
  });
  const [busy, setBusy] = useState(false);
  const set = <K extends keyof TodoDraft>(k: K, v: TodoDraft[K]) => setD((cur) => ({ ...cur, [k]: v }));

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!d.name.trim() || busy) return;
    setBusy(true);
    try {
      await onSubmit(d);
    } catch {
      setBusy(false);
    }
  };

  return (
    <form
      className="todo-form"
      onSubmit={submit}
      onKeyDown={(e) => e.key === "Escape" && onCancel()}
    >
      <input
        autoFocus
        className="todo-form-name"
        placeholder="Nome"
        value={d.name}
        onChange={(e) => set("name", e.target.value)}
      />
      <textarea
        placeholder="Descrição"
        rows={3}
        value={d.description}
        onChange={(e) => set("description", e.target.value)}
      />
      <div className="todo-form-row">
        <label>
          <span>Tag</span>
          <input list="todo-tags" placeholder="ex.: bug" value={d.tag} onChange={(e) => set("tag", e.target.value)} />
          <datalist id="todo-tags">
            {tags.map((t) => (
              <option key={t} value={t} />
            ))}
          </datalist>
        </label>
        <label>
          <span>Data</span>
          <input type="date" required value={d.date} onChange={(e) => set("date", e.target.value)} />
        </label>
        <label>
          <span>Status</span>
          <select value={d.status} onChange={(e) => set("status", e.target.value as TodoStatus)}>
            {(Object.keys(STATUS_LABEL) as TodoStatus[]).map((s) => (
              <option key={s} value={s}>
                {STATUS_LABEL[s]}
              </option>
            ))}
          </select>
        </label>
      </div>
      <div className="todo-form-actions">
        <button type="button" className="btn-ghost" onClick={onCancel}>
          Cancelar
        </button>
        <button type="submit" className="btn-primary" disabled={!d.name.trim() || busy}>
          {initial ? "Salvar" : "Adicionar"}
        </button>
      </div>
    </form>
  );
}
