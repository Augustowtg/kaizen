import { useEffect, useRef } from "react";

const EVERY_MS = 3000;

/** Chama `refresh` de tempos em tempos e ao voltar para a janela: os agentes e o terminal mexem nos arquivos. */
export function useRefresh(refresh: () => void) {
  const latest = useRef(refresh);
  latest.current = refresh;

  useEffect(() => {
    const run = () => document.visibilityState === "visible" && latest.current();
    const timer = window.setInterval(run, EVERY_MS);
    window.addEventListener("focus", run);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("focus", run);
    };
  }, []);
}
