import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

/** Uma janela de cota que a CLI informa. */
export interface QuotaWindow {
  label: string;
  /** Duração em minutos. */
  minutes: number;
  /** Quanto falta, de 0 a 100. */
  remaining: number;
  resetsAt: string | null;
}

/** Tokens (sem cache) de um provedor num papel: "agente", "divisor" ou "executor". */
export interface Spent {
  provider: string;
  role: string;
  tokens: number;
}

export interface UsageSummary {
  workspace: Spent[];
  session: Spent[];
}

/** A última cota salva no banco. */
export interface SavedQuota {
  windows: QuotaWindow[];
  updatedAt: string;
}

export interface DayTokens {
  label: string;
  tokens: number;
}

export interface DailyReport {
  days: DayTokens[];
  hours: DayTokens[];
  models: Spent[];
  workspace: Spent[];
}

export const usage = {
  quota: (agent: string) => invoke<QuotaWindow[]>("usage_quota", { agent }),
  savedQuota: (agent: string) => invoke<SavedQuota | null>("usage_saved_quota", { agent }),
  summary: (workspaceId: number) => invoke<UsageSummary>("usage_summary", { workspaceId }),
  window: (agent: string, minutes: number, resetsAt: string | null) =>
    invoke<number>("usage_window", { agent, minutes, resetsAt }),
  daily: (workspaceId: number, days = 14, day: string | null = null) =>
    invoke<DailyReport>("usage_daily", { workspaceId, days, day }),
};

export const onUsageChanged = (cb: () => void): Promise<UnlistenFn> => listen("usage://changed", () => cb());
