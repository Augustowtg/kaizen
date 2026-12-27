import { useMemo, useState } from "react";
import { Plus } from "lucide-react";
import { ask } from "@tauri-apps/plugin-dialog";
import { TodoCard } from "./TodoCard";
import { TodoForm, type TodoDraft } from "./TodoForm";
import { useTodos } from "./useTodos";
import type { Todo, TodoStatus } from "../types";

type View = "active" | "backlog";

/** To-do do workspace: Active (In progress + Done) e Backlog (todos os itens). */
export function TodoPanel({ workspaceId }: { workspaceId: number }) {
  const { items, error, create, update, remove } = useTodos(workspaceId);
  const [view, setView] = useState<View>("active");
  const [editing, setEditing] = useState<Todo | "new" | null>(null);

  const inProgress = items.filter((t) => t.status === "in_progress");
  const done = items.filter((t) => t.status === "done");
  const tags = useMemo(() => [...new Set(items.map((t) => t.tag).filter(Boolean))].sort(), [items]);

  const save = async (d: TodoDraft) => {
    if (editing === "new") await create(d);
    else if (editing) await update(editing.id, d);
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
        onMove={(status: TodoStatus) => update(t.id, { status })}
        onEdit={() => setEditing(t)}
        onRemove={() => confirmRemove(t)}
      />
    );

  return (
    <aside className="todo">
      <header className="todo-head">
        <div className="seg" role="tablist">
          <button role="tab" aria-selected={view === "active"} onClick={() => setView("active")}>
            Active <span className="count">{inProgress.length + done.length}</span>
          </button>
          <button role="tab" aria-selected={view === "backlog"} onClick={() => setView("backlog")}>
            Backlog <span className="count">{items.length}</span>
          </button>
        </div>
        <button className="icon-btn" title="Novo item" onClick={() => setEditing("new")}>
          <Plus size={16} />
        </button>
      </header>

      {error && <p className="inline-error">{error}</p>}

      <div className="todo-body">
        {editing === "new" && (
          <TodoForm
            tags={tags}
            defaultStatus={view === "active" ? "in_progress" : "backlog"}
            onSubmit={save}
            onCancel={() => setEditing(null)}
          />
        )}

        {view === "active" ? (
          <>
            <Section title="In progress" count={inProgress.length} empty="Nada em andamento.">
              {inProgress.map((t) => card(t))}
            </Section>
            <Section title="Done" count={done.length} empty="Nada concluído ainda.">
              {done.map((t) => card(t))}
            </Section>
          </>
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
