import { useCallback, useEffect, useState } from "react";

const KEY = "terra:closed-tasks";
type Closed = Record<string, string[]>;

function read(): Closed {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "{}") as Closed;
  } catch {
    return {};
  }
}

/**
 * Históricos de tarefa que o usuário fechou. Fechar só esconde: o histórico continua guardado,
 * dá para reabrir, e a tarefa volta sozinha se rodar de novo.
 */
export function useClosedTasks(workspaceId: number, keys: string[], running: string[]) {
  const [all, setAll] = useState<Closed>(read);
  const closed = all[workspaceId] ?? [];

  const change = useCallback(
    (fn: (cur: string[]) => string[]) =>
      setAll((cur) => {
        const next = { ...cur, [workspaceId]: fn(cur[workspaceId] ?? []) };
        localStorage.setItem(KEY, JSON.stringify(next));
        return next;
      }),
    [workspaceId],
  );

  const again = closed.some((k) => running.includes(k));
  useEffect(() => {
    if (again) change((cur) => cur.filter((k) => !running.includes(k)));
  }, [again, running, change]);

  const isClosed = (k: string) => closed.includes(k) && !running.includes(k);
  return {
    open: keys.filter((k) => !isClosed(k)),
    closedCount: keys.filter(isClosed).length,
    close: (list: string[]) => change((cur) => [...new Set([...cur, ...list])]),
    reopen: () => change(() => []),
  };
}
