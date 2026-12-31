import { useCallback, useEffect, useRef, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { getCurrentWindow } from "@tauri-apps/api/window";

const confirmDiscard = (what: string) =>
  ask(`O arquivo aberto no modo código tem mudanças não salvas. ${what} e perder as mudanças?`, {
    title: "Terra",
    kind: "warning",
  });

/** Modo código do workspace ativo, visto pela sidebar (árvore) e pelo centro (editor e terminal). */
export function useCodeMode(workspaceId: number | null) {
  const [on, setOn] = useState(false);
  /** Último arquivo aberto em cada workspace. */
  const [files, setFiles] = useState<Record<number, string>>({});
  const [dirty, setDirtyState] = useState(false);
  const unsaved = useRef(false);
  const setDirty = useCallback((value: boolean) => {
    unsaved.current = value;
    setDirtyState(value);
  }, []);

  /** `true` = pode sair do arquivo aberto: não há o que perder ou o usuário aceitou perder. */
  const leave = useCallback(async () => {
    if (!unsaved.current) return true;
    const ok = await confirmDiscard("Continuar");
    if (ok) setDirty(false);
    return ok;
  }, [setDirty]);

  const file = workspaceId === null ? null : (files[workspaceId] ?? null);

  const openFile = async (path: string) => {
    if (workspaceId === null || path === file || !(await leave())) return;
    setFiles((cur) => ({ ...cur, [workspaceId]: path }));
  };

  /** Devolve `false` se o usuário preferiu ficar. */
  const setMode = async (value: boolean) => {
    if (!value && !(await leave())) return false;
    setOn(value);
    return true;
  };

  // Fechar o app também não perde o arquivo sem avisar.
  useEffect(() => {
    if (!dirty) return;
    const off = getCurrentWindow().onCloseRequested(async (e) => {
      if (!(await confirmDiscard("Fechar o Terra"))) e.preventDefault();
    });
    return () => {
      off.then((f) => f());
    };
  }, [dirty]);

  return { on: on && workspaceId !== null, file, openFile, setMode, leave, setDirty };
}
