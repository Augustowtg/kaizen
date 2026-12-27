import { useState } from "react";
import { useSettings } from "./SettingsContext";
import type { Layout } from "../types";

/**
 * Largura de um painel arrastável. Enquanto arrasta, fica só na memória;
 * ao soltar, vai para as configurações (SQLite).
 */
export function usePanelWidth(key: keyof Layout, fallback: number) {
  const { settings, update } = useSettings();
  const [live, setLive] = useState<number | null>(null);
  const width = live ?? settings.layout?.[key] ?? fallback;

  const save = (px: number | null) => {
    setLive(null);
    update((s) => ({ ...s, layout: { ...s.layout, [key]: px } }));
  };

  return {
    width,
    setLive,
    commit: (px: number) => save(Math.round(px)),
    reset: () => save(null),
  };
}
