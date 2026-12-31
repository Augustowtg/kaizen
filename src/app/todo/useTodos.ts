import { useCallback, useEffect, useState } from "react";
import { onTodosChanged, sessions, todos as api } from "../api";
import type { NewTodo, Session, Todo, TodoPatch } from "../types";
import { errorText } from "../../shared/format";

/** Tarefas do workspace e a sessão aberta. Recarrega quando o agente mexe nelas. */
export function useTodos(workspaceId: number) {
  const [items, setItems] = useState<Todo[]>([]);
  const [session, setSession] = useState<Session | null>(null);
  const [error, setError] = useState<string | null>(null);

  const reload = useCallback(async () => {
    const [list, s] = await Promise.all([api.list(workspaceId), sessions.current(workspaceId)]);
    return { list, s };
  }, [workspaceId]);

  useEffect(() => {
    let alive = true;
    let off: (() => void) | undefined;
    setItems([]);
    setSession(null);
    const load = () =>
      reload()
        .then(({ list, s }) => {
          if (!alive) return;
          setItems(list);
          setSession(s);
        })
        .catch((e) => alive && setError(errorText(e)));
    onTodosChanged((id) => id === workspaceId && load()).then((f) => (alive ? (off = f) : f()));
    load();
    return () => {
      alive = false;
      off?.();
    };
  }, [workspaceId, reload]);

  const run = useCallback(async <T>(p: Promise<T>) => {
    setError(null);
    try {
      return await p;
    } catch (e) {
      setError(errorText(e));
      throw e;
    }
  }, []);

  const create = useCallback(
    async (t: Omit<NewTodo, "workspaceId">) => {
      const created = await run(api.create({ ...t, workspaceId }));
      setItems((cur) => [...cur, created]);
    },
    [run, workspaceId],
  );

  const update = useCallback(
    async (id: number, patch: TodoPatch) => {
      const updated = await run(api.update(id, patch));
      setItems((cur) => cur.map((t) => (t.id === id ? updated : t)));
    },
    [run],
  );

  const remove = useCallback(
    async (id: number) => {
      await run(api.remove(id));
      setItems((cur) => cur.filter((t) => t.id !== id));
    },
    [run],
  );

  return { items, session, error, create, update, remove };
}
