import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { AgentInfo, AgentMessage, RunOptions } from "./types";

export const agents = {
  list: () => invoke<AgentInfo[]>("agent_list"),
  send: (workspaceId: number, agent: string, prompt: string, options: RunOptions) =>
    invoke<string>("agent_send", { workspaceId, agent, prompt, options }),
  cancel: (workspaceId: number) => invoke<void>("agent_cancel", { workspaceId }),
  running: (workspaceId: number) => invoke<boolean>("agent_running", { workspaceId }),
  history: (workspaceId: number) => invoke<AgentMessage[]>("agent_history", { workspaceId }),
  reset: (workspaceId: number) => invoke<void>("agent_reset", { workspaceId }),
  models: (agent: string) => invoke<string[]>("agent_models", { agent }),
};

export const onAgentMessage = (cb: (m: AgentMessage) => void): Promise<UnlistenFn> =>
  listen<AgentMessage>("agent://message", (e) => cb(e.payload));

export const onAgentStatus = (
  cb: (s: { workspaceId: number; running: boolean }) => void,
): Promise<UnlistenFn> =>
  listen<{ workspaceId: number; running: boolean }>("agent://status", (e) => cb(e.payload));
