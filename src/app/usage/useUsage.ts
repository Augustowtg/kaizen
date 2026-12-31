import { useCallback, useEffect, useState, useSyncExternalStore } from "react";
import { onUsageChanged, usage, type QuotaWindow, type UsageSummary } from "./api";
import { quotaOf, refreshQuota, subscribeQuota } from "./quotaStore";
import { errorText } from "../../shared/format";

/** Cota do provedor: a salva na hora, e uma consulta nova sempre que a tela aparece. */
export function useQuota(provider: string | undefined) {
  const quota = useSyncExternalStore(subscribeQuota, () => quotaOf(provider));
  const reload = useCallback(() => {
    if (provider) refreshQuota(provider);
  }, [provider]);
  useEffect(reload, [reload]);
  return { ...quota, reload };
}

/** Recarrega `load` ao montar e sempre que forem gastos mais tokens. */
function useSpent<T>(load: (() => Promise<T>) | null): T | null {
  const [value, setValue] = useState<T | null>(null);
  useEffect(() => {
    setValue(null);
    if (!load) return;
    let alive = true;
    const run = () =>
      load()
        .then((v) => alive && setValue(v))
        .catch((e) => console.error("terra: falha ao ler o uso", errorText(e)));
    run();
    const off = onUsageChanged(run);
    return () => {
      alive = false;
      off.then((f) => f());
    };
  }, [load]);
  return value;
}

/** Tokens do provedor na janela de cota (sem janela, nas últimas 5 horas). */
export function useWindowTokens(provider: string | undefined, window: QuotaWindow | undefined) {
  const minutes = window?.minutes ?? 300;
  const resetsAt = window?.resetsAt ?? null;
  const load = useCallback(() => usage.window(provider!, minutes, resetsAt), [provider, minutes, resetsAt]);
  return useSpent(provider ? load : null);
}

export function useSummary(workspaceId: number): UsageSummary | null {
  const load = useCallback(() => usage.summary(workspaceId), [workspaceId]);
  return useSpent(load);
}
