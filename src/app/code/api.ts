import { invoke } from "@tauri-apps/api/core";

export interface Entry {
  name: string;
  /** Relativo ao workspace, com `/`. */
  path: string;
  dir: boolean;
}

export type FileContent =
  | { kind: "text"; content: string; version: string }
  | { kind: "binary" }
  | { kind: "tooLarge"; size: number };

/** `conflict`: o disco mudou depois da leitura e nada foi gravado. */
export type Written = { status: "saved"; version: string } | { status: "conflict" };

/** Arquivos do workspace; o backend não deixa sair da pasta dele. */
export const code = {
  list: (workspaceId: number, path: string) => invoke<Entry[]>("code_list", { workspaceId, path }),
  read: (workspaceId: number, path: string) => invoke<FileContent>("code_read", { workspaceId, path }),
  write: (workspaceId: number, path: string, content: string, expected: string, force: boolean) =>
    invoke<Written>("code_write", { workspaceId, path, content, expected, force }),
};
