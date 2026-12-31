/** 950, 12,3k, 100k, 1,2kk. */
export function tokenCount(n: number): string {
  const short = (v: number) => v.toLocaleString("pt-BR", { maximumFractionDigits: v < 100 ? 1 : 0 });
  if (n < 1000) return String(n);
  // 999.500 já arredondaria para "1000k".
  return n < 999_500 ? `${short(n / 1000)}k` : `${short(n / 1_000_000)}kk`;
}

/** Verde; amarelo abaixo de 50% restante; vermelho abaixo de 20%. */
export function quotaLevel(remaining: number): "ok" | "warn" | "err" {
  return remaining < 20 ? "err" : remaining < 50 ? "warn" : "ok";
}

/** "às 01:50" hoje, "29 dez, 18:00" em outro dia. */
export function updatedText(iso: string | null): string {
  const d = iso ? new Date(iso) : null;
  if (!d || Number.isNaN(d.getTime())) return "";
  const time = d.toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });
  if (d.toDateString() === new Date().toDateString()) return `às ${time}`;
  return `em ${d.toLocaleDateString("pt-BR", { day: "numeric", month: "short" })}, ${time}`;
}

/** "renova às 01:50" ou "renova 5 jan, 12:00". */
export function resetText(iso: string | null): string {
  const d = iso ? new Date(iso) : null;
  if (!d || Number.isNaN(d.getTime())) return "";
  const time = d.toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });
  if (d.getTime() - Date.now() < 24 * 3600_000) return `renova às ${time}`;
  return `renova ${d.toLocaleDateString("pt-BR", { day: "numeric", month: "short" })}, ${time}`;
}
