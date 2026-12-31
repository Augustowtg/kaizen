import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { AgentInfo, AgentMessage, Model, RunOptions } from "./types";

export const agents = {
  list: () => invoke<AgentInfo[]>("agent_list"),
  // `task`: chave da tarefa do executor; `null` = a conversa do Sandbox.
  send: (workspaceId: number, task: string | null, agent: string, prompt: string, options: RunOptions) =>
    invoke<string>("agent_send", { workspaceId, task, agent, prompt, options }),
  cancel: (workspaceId: number, task: string | null) => invoke<void>("agent_cancel", { workspaceId, task }),
  running: (workspaceId: number, task: string | null) => invoke<boolean>("agent_running", { workspaceId, task }),
  history: (workspaceId: number, task: string | null) =>
    invoke<AgentMessage[]>("agent_history", { workspaceId, task }),
  /** Tarefas que o executor rodou na conversa atual, na ordem em que começaram. */
  taskKeys: (workspaceId: number) => invoke<string[]>("agent_task_keys", { workspaceId }),
  reset: (workspaceId: number) => invoke<void>("agent_reset", { workspaceId }),
  models: (agent: string) => invoke<Model[]>("agent_models", { agent }),
};

export const onAgentMessage = (cb: (m: AgentMessage) => void): Promise<UnlistenFn> =>
  listen<AgentMessage>("agent://message", (e) => cb(e.payload));

export interface AgentStatus {
  workspaceId: number;
  /** Tarefa do executor que começou ou terminou; `null` = a conversa do Sandbox. */
  taskKey: string | null;
  running: boolean;
  /** Ainda há algum agente rodando no workspace (conversa ou tarefa). */
  workspaceRunning: boolean;
}

export const onAgentStatus = (cb: (s: AgentStatus) => void): Promise<UnlistenFn> =>
  listen<AgentStatus>("agent://status", (e) => cb(e.payload));
