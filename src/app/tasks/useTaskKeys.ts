import { useEffect, useState } from "react";
import { onTodosChanged } from "../api";
import { agents, onAgentMessage } from "../../cli/api";

/** Tarefas que o executor rodou na conversa atual, na ordem em que começaram. */
export function useTaskKeys(workspaceId: number): string[] {
  const [keys, setKeys] = useState<string[]>([]);

  useEffect(() => {
    let alive = true;
    let last = 0;
    let known = new Set<string>();
    const offs: Array<() => void> = [];
    setKeys([]);

    const load = async () => {
      const seq = ++last;
      const list = await agents.taskKeys(workspaceId).catch(() => null);
      if (!alive || !list || seq !== last) return;
      known = new Set(list);
      setKeys(list);
    };
    const keep = (p: Promise<() => void>) => p.then((f) => (alive ? offs.push(f) : f()));

    // Uma task nova começou, ou "Nova conversa" apagou o histórico.
    const listening = [
      keep(
        onAgentMessage((m) => {
          if (m.workspaceId === workspaceId && m.taskKey && !known.has(m.taskKey)) load();
        }),
      ),
      keep(onTodosChanged((id) => id === workspaceId && load())),
    ];
    Promise.all(listening).then(load);

    return () => {
      alive = false;
      offs.forEach((f) => f());
    };
  }, [workspaceId]);

  return keys;
}
