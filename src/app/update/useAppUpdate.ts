import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ask } from "@tauri-apps/plugin-dialog";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { errorText } from "../../shared/format";

const CHECK_EVERY_MS = 60 * 60 * 1000;
const CHECK_TIMEOUT_MS = 30_000;
/** O download herdaria o limite da consulta, curto demais para o instalador. */
const DOWNLOAD_TIMEOUT_MS = 15 * 60 * 1000;

export type UpdatePhase =
  | { step: "idle" }
  | { step: "downloading"; percent: number | null }
  | { step: "installing" };

/** O que o instalador interromperia ou faria perder. */
async function interrupted(): Promise<string[]> {
  const { agents, terminals } = await invoke<{ agents: number; terminals: number }>("update_blockers");
  const list: string[] = [];
  if (agents) list.push(agents === 1 ? "um agente em execução" : `${agents} agentes em execução`);
  if (terminals) list.push("um programa rodando no terminal");
  // Arquivo, skill ou agente com mudanças não salvas (o • das abas e do editor).
  if (document.querySelector(".tab-unsaved")) list.push("mudanças não salvas");
  return list;
}

/** Procura versão nova ao abrir e a cada hora; `install` baixa e instala a que foi encontrada. */
export function useAppUpdate() {
  const [update, setUpdate] = useState<Update | null>(null);
  const [phase, setPhase] = useState<UpdatePhase>({ step: "idle" });
  const [error, setError] = useState<string | null>(null);
  const installing = useRef(false);
  /** Versão já baixada: cancelar a confirmação não baixa de novo. */
  const downloaded = useRef<Update | null>(null);

  /** A última encontrada, para não trocar de objeto a cada consulta da mesma versão. */
  const latest = useRef<Update | null>(null);

  useEffect(() => {
    let alive = true;
    const look = () => {
      check({ timeout: CHECK_TIMEOUT_MS })
        .then((found) => {
          if (!alive || installing.current) return;
          // A mesma versão fica com o objeto anterior, que pode já estar baixado.
          if (found && latest.current?.version === found.version) return void found.close();
          latest.current = found;
          setUpdate(found);
        })
        // Sem internet, GitHub fora ou nenhuma release: fica como está, sem erro na tela.
        .catch((e) => console.warn("terra: não foi possível procurar atualização:", e));
    };
    look();
    const timer = setInterval(look, CHECK_EVERY_MS);
    return () => {
      alive = false;
      clearInterval(timer);
    };
  }, []);

  const install = useCallback(async () => {
    if (!update || installing.current) return;
    installing.current = true;
    setError(null);
    try {
      if (downloaded.current !== update) {
        let total = 0;
        let received = 0;
        setPhase({ step: "downloading", percent: null });
        await update.download((e) => {
          if (e.event === "Started") total = e.data.contentLength ?? 0;
          if (e.event !== "Progress") return;
          received += e.data.chunkLength;
          const percent = total ? Math.min(100, Math.floor((received / total) * 100)) : null;
          setPhase({ step: "downloading", percent });
        }, { timeout: DOWNLOAD_TIMEOUT_MS });
        downloaded.current = update;
      }
      // Conferido depois do download: um agente pode ter começado enquanto baixava.
      const busy = await interrupted();
      if (
        busy.length &&
        !(await ask(`Há ${busy.join(", ")}. O Terra vai fechar para atualizar e isso será interrompido. Atualizar mesmo assim?`, {
          title: "Terra",
          kind: "warning",
        }))
      ) {
        return;
      }
      setPhase({ step: "installing" });
      // No Windows o app fecha aqui, e o instalador o abre de novo.
      await update.install();
    } catch (e) {
      setError(`A atualização falhou e a versão atual continua instalada. Motivo: ${errorText(e)}`);
    } finally {
      installing.current = false;
      setPhase({ step: "idle" });
    }
  }, [update]);

  return { update, phase, error, install };
}
