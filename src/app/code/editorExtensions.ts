import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useRefresh } from "./useRefresh";
import { errorText } from "../../shared/format";

export interface EditorCommand {
  label: string;
  command: string;
}

/** Uma pasta de `terraforme\extensions`. */
export interface EditorExtension {
  id: string;
  name: string;
  dir: string;
  files: string[];
  language: string | null;
  commands: EditorCommand[];
  enabled: boolean;
  /** Por que o manifesto não vale. */
  error: string | null;
}

/** O que as extensões oferecem a um arquivo. */
export interface FileSupport {
  language: string | null;
  commands: EditorCommand[];
  /** Por que o arquivo abre como texto puro, quando há uma extensão para o tipo dele. */
  reason: string | null;
}

const PLAIN: FileSupport = { language: null, commands: [], reason: null };

/** Vale a primeira extensão ativa e válida que atende o tipo do arquivo. */
export function supportFor(list: EditorExtension[], path: string): FileSupport {
  const name = path.slice(path.lastIndexOf("/") + 1);
  const dot = name.lastIndexOf(".");
  if (dot < 0) return PLAIN;
  const type = name.slice(dot + 1).toLowerCase();
  const claims = list.filter((e) => e.files.includes(type));
  const active = claims.find((e) => e.enabled && !e.error);
  if (active) return { language: active.language, commands: active.commands, reason: null };
  const off = claims.find((e) => e.enabled) ?? claims[0];
  if (!off) return PLAIN;
  const why = off.enabled ? `com manifesto inválido (${off.error})` : "desativada";
  return { ...PLAIN, reason: `Extensão ${off.name} ${why}: o arquivo abre como texto puro.` };
}

/** Quem está na tela fica sabendo na hora do que mudou em Config. */
const listeners = new Set<(list: EditorExtension[]) => void>();
const publish = (list: EditorExtension[]) => listeners.forEach((f) => f(list));

/** As extensões do editor, relidas do disco de tempos em tempos. */
export function useEditorExtensions() {
  const [list, setList] = useState<EditorExtension[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(
    () =>
      invoke<EditorExtension[]>("editor_extensions_list").then(
        (next) => {
          setError(null);
          publish(next);
        },
        (e) => setError(errorText(e)),
      ),
    [],
  );

  useEffect(() => {
    const listen = (next: EditorExtension[]) =>
      setList((cur) => (JSON.stringify(cur) === JSON.stringify(next) ? cur : next));
    listeners.add(listen);
    void load();
    return () => {
      listeners.delete(listen);
    };
  }, [load]);
  useRefresh(() => void load());

  const setEnabled = (id: string, enabled: boolean) =>
    invoke<EditorExtension[]>("editor_extensions_set", { id, enabled }).then(publish, (e) => setError(errorText(e)));

  return { list, error, setEnabled };
}
