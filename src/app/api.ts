import { invoke } from "@tauri-apps/api/core";
import type { NewTodo, Settings, Todo, TodoPatch, Workspace } from "./types";

export const workspaces = {
  list: () => invoke<Workspace[]>("workspace_list"),
  open: (path: string) => invoke<Workspace>("workspace_open", { path }),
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

export const dbPath = () => invoke<string>("db_path");

export const settings = {
  get: () => invoke<Settings>("settings_get"),
  save: (value: Settings) => invoke<Settings>("settings_save", { settings: value }),
};
