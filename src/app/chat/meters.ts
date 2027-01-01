import type { ContextSettings, UsageDisplay } from "../types";
import type { QuotaWindow } from "../usage/api";
import { tokenCount } from "../usage/format";

export const DEFAULT_CONTEXT: ContextSettings = { visible: true, autoCompact: false, limit: 200_000, compactAt: 75 };
export const DEFAULT_USAGE: UsageDisplay = { visible: true, totalVisible: true };

export function contextMeter(tokens: number, settings: ContextSettings | undefined) {
  const cfg = { ...DEFAULT_CONTEXT, ...settings };
  if (!cfg.visible || tokens <= 0) return null;
  const limit = cfg.limit && cfg.limit > 0 ? cfg.limit : 200_000;
  const compact = (limit * cfg.compactAt) / 100;
  const ratio = tokens / compact;
  const label = ratio >= 1 ? "Compacte a conversa" : `${tokenCount(tokens)} / ${tokenCount(compact)} (${Math.floor(ratio * 100)}%)`;
  return { label, ratio: Math.min(1, ratio) };
}

export function usageMeter(windows: QuotaWindow[] | null, settings: UsageDisplay | undefined) {
  const cfg = { ...DEFAULT_USAGE, ...settings };
  if (!cfg.visible || !windows?.length) return null;
  const session = [...windows].sort((a, b) => a.minutes - b.minutes)[0];
  const left = Math.max(0, Math.min(100, session.remaining));
  return { label: `${Math.floor(left)}% · ${session.label}`, left };
}
