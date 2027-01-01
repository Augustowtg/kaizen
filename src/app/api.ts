import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { Extension, NewTodo, Session, Settings, SkillDoc, Todo, TodoPatch, Workspace } from "./types";

export const workspaces = {
  list: () => invoke<Workspace[]>("workspace_list"),
  open: (path: string) => invoke<Workspace>("workspace_open", { path }),
  cwd: () => invoke<string>("workspace_cwd"),
  touch: (id: number) => invoke<Workspace>("workspace_touch", { id }),
  rename: (id: number, name: string) => invoke<Workspace>("workspace_rename", { id, name }),
  remove: (id: number) => invoke<void>("workspace_remove", { id }),
};

export const todos = {
  list: (workspaceId: number) => invoke<Todo[]>("todo_list", { workspaceId }),
  create: (todo: NewTodo) => invoke<Todo>("todo_create", { todo }),
  update: (id: number, patch: TodoPatch) => invoke<Todo>("todo_update", { id, patch }),
  remove: (id: number) => invoke<void>("todo_remove", { id }),
};

export const sessions = {
  current: (workspaceId: number) => invoke<Session>("session_current", { workspaceId }),
};

/** O agente registrou/concluiu tarefas ou a sessão mudou. */
export const onTodosChanged = (cb: (workspaceId: number) => void): Promise<UnlistenFn> =>
  listen<{ workspaceId: number }>("todo://changed", (e) => cb(e.payload.workspaceId));

export const dbPath = () => invoke<string>("db_path");

export const settings = {
  get: () => invoke<Settings>("settings_get"),
  save: (value: Settings) => invoke<Settings>("settings_save", { settings: value }),
};

export const extensions = {
  list: () => invoke<Extension[]>("extensions_list"),
  set: (id: string, enabled: boolean) => invoke<Extension[]>("extensions_set", { id, enabled }),
};

/** Editor de skill: lê e regrava o SKILL.md e os outros .md da pasta. `dir` é o nome da pasta da skill. */
export const skills = {
  read: (dir: string) => invoke<SkillDoc>("skill_read", { dir }),
  save: (doc: SkillDoc) => invoke<SkillDoc>("skill_save", { doc }),
};
