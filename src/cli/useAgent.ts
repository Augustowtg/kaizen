import { useCallback, useEffect, useState } from "react";
import { agents, onAgentMessage, onAgentStatus } from "./api";
import type { AgentInfo, AgentMessage, RunOptions } from "./types";
import { errorText } from "../shared/format";

/** Histórico + estado do agente de um workspace, sincronizado com os eventos do backend. */
export function useAgent(workspaceId: number) {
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
        if (m.workspaceId === workspaceId) merge([m]);
      });
      const offStatus = await onAgentStatus((s) => {
        if (s.workspaceId === workspaceId) setRunning(s.running);
      });
      if (!alive) {
        offMsg();
        offStatus();
        return;
      }
      unlisten.push(offMsg, offStatus);
      try {
        const [history, isRunning] = await Promise.all([
          agents.history(workspaceId),
          agents.running(workspaceId),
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
  }, [workspaceId]);

  const send = useCallback(
    async (agent: string, prompt: string, options: RunOptions) => {
      setError(null);
      try {
        await agents.send(workspaceId, agent, prompt, options);
      } catch (e) {
        setError(errorText(e));
        throw e;
      }
    },
    [workspaceId],
  );

  const cancel = useCallback(() => agents.cancel(workspaceId).catch((e) => setError(errorText(e))), [workspaceId]);

  const reset = useCallback(async () => {
    try {
      await agents.reset(workspaceId);
      setMessages([]);
    } catch (e) {
      setError(errorText(e));
    }
  }, [workspaceId]);

  return { messages, running, loading, error, send, cancel, reset };
}

export function useAgentList() {
  const [list, setList] = useState<AgentInfo[]>([]);
  useEffect(() => {
    agents.list().then(setList).catch(() => setList([]));
  }, []);
  return list;
}
