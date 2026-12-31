import { useState } from "react";
import type { Todo, TodoStatus } from "../types";
import { today } from "../../shared/format";

/** Tipos de tarefa oferecidos sempre, além dos que o workspace já usa. */
const DEFAULT_TAGS = ["feature", "bug", "refactor", "docs", "chore"];

export interface TodoDraft {
  name: string;
  description: string;
  tag: string;
  status: TodoStatus;
  date: string;
}

interface Props {
  initial?: Todo;
  /** Tags já usadas no workspace: uma tag nova entra aqui ao salvar a tarefa. */
  tags: string[];
  onSubmit: (d: TodoDraft) => Promise<void>;
  onCancel: () => void;
}

export function TodoForm({ initial, tags, onSubmit, onCancel }: Props) {
  const [d, setD] = useState<TodoDraft>({
    name: initial?.name ?? "",
    description: initial?.description ?? "",
    tag: initial?.tag ?? "",
    // Tarefa nova entra sempre em A fazer; ao editar, o status fica como está (muda pelos botões do cartão).
    status: initial?.status ?? "backlog",
    date: initial?.date ?? today(),
  });
  const [busy, setBusy] = useState(false);
  const set = <K extends keyof TodoDraft>(k: K, v: TodoDraft[K]) => setD((cur) => ({ ...cur, [k]: v }));

  const options = [...DEFAULT_TAGS, ...tags.filter((t) => !DEFAULT_TAGS.includes(t))];
  const typed = d.tag.trim().toLowerCase();
  // "Bug" e "bug" são a mesma tag: reaproveita a que já existe.
  const tag = options.find((t) => t.toLowerCase() === typed) ?? typed;

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!d.name.trim() || busy) return;
    setBusy(true);
    try {
      await onSubmit({ ...d, tag });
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
          <TagField value={d.tag} match={tag} options={options} onChange={(t) => set("tag", t)} />
        </label>
        <label>
          <span>Data</span>
          <input type="date" required value={d.date} onChange={(e) => set("date", e.target.value)} />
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

/** Valor do item do select que abre o input. */
const NEW_TAG = ":nova";

/** Select com as tags que existem. Começar a digitar (ou "Nova tag…") troca por um input. */
function TagField({
  value,
  match,
  options,
  onChange,
}: {
  value: string;
  /** A tag que será salva: a existente que combina com o texto, ou o próprio texto. */
  match: string;
  options: string[];
  onChange: (tag: string) => void;
}) {
  const [typing, setTyping] = useState(false);

  const type = (text: string) => {
    onChange(text);
    setTyping(true);
  };

  if (typing) {
    return (
      <input
        autoFocus
        aria-label="Tag"
        placeholder="ex.: bug"
        value={value}
        onFocus={(e) => e.target.setSelectionRange(e.target.value.length, e.target.value.length)}
        onChange={(e) => onChange(e.target.value)}
        onBlur={() => {
          // Vazio ou tag que já existe: volta a ser select.
          if (match && !options.includes(match)) return;
          onChange(match);
          setTyping(false);
        }}
        onKeyDown={(e) => {
          if (e.key !== "Escape") return;
          // Esc aqui só desfaz a digitação; não fecha o formulário.
          e.stopPropagation();
          onChange("");
          setTyping(false);
        }}
      />
    );
  }

  return (
    <select
      aria-label="Tag"
      className={value ? undefined : "is-placeholder"}
      value={value}
      onChange={(e) => (e.target.value === NEW_TAG ? type("") : onChange(e.target.value))}
      onKeyDown={(e) => {
        if (e.key.length !== 1 || e.key === " " || e.ctrlKey || e.altKey || e.metaKey) return;
        e.preventDefault();
        type(e.key);
      }}
    >
      <option value="">ex.: bug</option>
      {options.map((t) => (
        <option key={t} value={t}>
          {t}
        </option>
      ))}
      <option value={NEW_TAG}>Nova tag…</option>
    </select>
  );
}
