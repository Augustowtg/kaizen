import { useEffect, useRef } from "react";

/** Ctrl+S (ou Cmd+S) chama `save` enquanto `active`. */
export function useSaveShortcut(active: boolean, save: () => void) {
  const latest = useRef(save);
  latest.current = save;

  useEffect(() => {
    if (!active) return;
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === "s") {
        e.preventDefault();
        latest.current();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [active]);
}
