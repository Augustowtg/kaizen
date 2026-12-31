import { useCallback, useEffect, useState } from "react";
import { onTaskExecutor, taskExecutor, type TaskExecutorState } from "./api";
import { errorText } from "../shared/format";

/** Liga/desliga e acompanha o task-executor do workspace. `open`: abre o workspace, o que começa ou retoma as tarefas. */
export function useTaskExecutor(workspaceId: number, open = false) {
  const [state, setState] = useState<TaskExecutorState | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    let off: (() => void) | undefined;
    setState(null);
    setError(null);
    // Escuta antes de pedir o estado, para não perder o que mudar no meio do caminho.
    onTaskExecutor((s) => s.workspaceId === workspaceId && alive && setState(s))
      .then((f) => {
        if (!alive) return f();
        off = f;
        return (open ? taskExecutor.open : taskExecutor.get)(workspaceId).then((s) => {
          if (alive) setState(s);
        });
      })
      .catch((e) => alive && setError(errorText(e)));
    return () => {
      alive = false;
      off?.();
    };
  }, [workspaceId, open]);

  const toggle = useCallback(async () => {
    setError(null);
    try {
      setState(await taskExecutor.set(workspaceId, !state?.enabled));
    } catch (e) {
      setError(errorText(e));
    }
  }, [workspaceId, state?.enabled]);

  return { state, error, toggle };
}
