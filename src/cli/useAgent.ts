import { useCallback, useEffect, useState } from "react";
import { agents, onAgentMessage, onAgentStatus } from "./api";
import type { AgentMessage, RunOptions } from "./types";
import { taskExecutor } from "../engine/api";
import { errorText } from "../shared/format";

/**
 * Histórico + estado do agente de um workspace, sincronizado com os eventos do backend.
 * `task`: chave da tarefa do executor; `null` = a conversa do Sandbox.
 */
export function useAgent(workspaceId: number, task: string | null = null) {
  const [messages, setMessages] = useState<AgentMessage[]>([]);
  const [running, setRunning] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    const unlisten: Array<() => void> = [];
    setMessages([]);
    setLoading(true);
    setError(null);

    const merge = (incoming: AgentMessage[]) =>
      setMessages((cur) => {
        const byId = new Map(cur.map((m) => [m.id, m]));
        incoming.forEach((m) => byId.set(m.id, m));
        return [...byId.values()].sort((a, b) => a.id - b.id);
      });

    (async () => {
      // Escuta antes de carregar, para não perder eventos no meio do caminho.
      const offMsg = await onAgentMessage((m) => {
        if (m.workspaceId === workspaceId && m.taskKey === task) merge([m]);
      });
      const offStatus = await onAgentStatus((s) => {
        if (s.workspaceId === workspaceId && s.taskKey === task) setRunning(s.running);
      });
      if (!alive) {
        offMsg();
        offStatus();
        return;
      }
      unlisten.push(offMsg, offStatus);
      try {
        const [history, isRunning] = await Promise.all([
          agents.history(workspaceId, task),
          agents.running(workspaceId, task),
        ]);
        if (!alive) return;
        merge(history);
        setRunning(isRunning);
      } catch (e) {
        if (alive) setError(errorText(e));
      } finally {
        if (alive) setLoading(false);
      }
    })();

    return () => {
      alive = false;
      unlisten.forEach((f) => f());
    };
  }, [workspaceId, task]);

  const send = useCallback(
    async (agent: string, prompt: string, options: RunOptions) => {
      setError(null);
      try {
        await agents.send(workspaceId, task, agent, prompt, options);
      } catch (e) {
        setError(errorText(e));
        throw e;
      }
    },
    [workspaceId, task],
  );

  /** Começa uma tarefa do to-do na conversa do Sandbox. */
  const startTask = useCallback(
    async (todoId: number, agent: string, options: RunOptions) => {
      setError(null);
      try {
        await taskExecutor.startInSandbox(workspaceId, todoId, agent, options);
      } catch (e) {
        setError(errorText(e));
      }
    },
    [workspaceId],
  );

  /** Continua na conversa do Sandbox uma tarefa que outro agente está fazendo. */
  const takeOver = useCallback(
    async (todoId: number, agent: string, options: RunOptions) => {
      setError(null);
      try {
        await taskExecutor.takeOver(workspaceId, todoId, agent, options);
      } catch (e) {
        setError(errorText(e));
      }
    },
    [workspaceId],
  );

  const cancel = useCallback(
    () => agents.cancel(workspaceId, task).catch((e) => setError(errorText(e))),
    [workspaceId, task],
  );

  const reset = useCallback(async () => {
    try {
      await agents.reset(workspaceId);
      setMessages([]);
    } catch (e) {
      setError(errorText(e));
    }
  }, [workspaceId]);

  return { messages, running, loading, error, send, startTask, takeOver, cancel, reset };
}
