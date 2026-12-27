import { useCallback, useEffect, useState } from "react";
import { todos as api } from "../api";
import type { NewTodo, Todo, TodoPatch } from "../types";
import { errorText } from "../../shared/format";

export function useTodos(workspaceId: number) {
  const [items, setItems] = useState<Todo[]>([]);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    setItems([]);
    api
      .list(workspaceId)
      .then((list) => alive && setItems(list))
      .catch((e) => alive && setError(errorText(e)));
    return () => {
      alive = false;
    };
  }, [workspaceId]);

  const run = useCallback(async <T,>(p: Promise<T>) => {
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

  return { items, error, create, update, remove };
}
