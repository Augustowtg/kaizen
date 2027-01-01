import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface TeamBot {
  id: string;
  name: string;
  role: string;
  off: boolean;
  provider: string | null;
  model: string | null;
}

export interface TeamsState {
  workspaceId: number;
  running: boolean;
  note: string | null;
}

export interface TeamsBotPatch {
  provider: string | null;
  model: string | null;
  disabled: boolean | null;
}

export const teams = {
  bots: () => invoke<TeamBot[]>("teams_bots"),
  send: (workspaceId: number, chat: string, text: string) => invoke<void>("teams_send", { workspaceId, chat, text }),
  cancel: (workspaceId: number) => invoke<void>("teams_cancel", { workspaceId }),
  state: (workspaceId: number) => invoke<TeamsState>("teams_state", { workspaceId }),
  save: (id: string, bot: TeamsBotPatch) => invoke<TeamBot[]>("teams_save_bot", { id, bot }),
};

export const onTeamsChanged = (cb: (workspaceId: number) => void): Promise<UnlistenFn> =>
  listen<{ workspaceId: number }>("teams://changed", (e) => cb(e.payload.workspaceId));
