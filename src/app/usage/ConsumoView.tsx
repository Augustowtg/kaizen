import { useCallback, useEffect, useMemo, useState } from "react";
import { useSettings } from "../settings/SettingsContext";
import { usage, type DailyReport } from "./api";
import { tokenCount } from "./format";
import { useQuota } from "./useUsage";
import { quotaLevel, resetText, updatedText } from "./format";
import type { Workspace } from "../types";

const HELP_DAYS = 14;

/** Aba Consumo no desenho do terraforme, com a cota e os tokens que o Kaizen já guarda. */
export function ConsumoView({ workspace }: { workspace: Workspace }) {
  const { settings, agents } = useSettings();
  const provider = settings.defaultProvider ?? agents.find((a) => a.installed)?.id ?? agents[0]?.id;
  const agent = agents.find((a) => a.id === provider);
  const quota = useQuota(provider);
  const [report, setReport] = useState<DailyReport | null>(null);
  const [day, setDay] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(() => {
    usage
      .daily(workspace.id, HELP_DAYS, day)
      .then((r) => {
        setReport(r);
        setError(null);
      })
      .catch((e) => setError(String(e)));
    quota.reload();
  }, [workspace.id, day, quota.reload]);

  useEffect(() => {
    load();
  }, [load]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "r" || e.key === "R") load();
      if (e.key === "Escape" && day) setDay(null);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [load, day]);

  const bars = day ? report?.hours ?? [] : report?.days ?? [];
  const max = Math.max(1, ...bars.map((b) => b.tokens));
  const total = bars.reduce((n, b) => n + b.tokens, 0);
  const today = report?.days[report.days.length - 1]?.tokens ?? 0;
  const route = agent ? `${agent.label}` : "Nenhum";

  const byProvider = useMemo(() => group(report?.models ?? []), [report]);
  const byWorkspace = useMemo(() => group(report?.workspace ?? []), [report]);

  return (
    <div className="tf-consumo">
      <section className="tf-consumo-bars">
        <h2 className="tf-section">Consumo</h2>
        <p>
          <span className="tf-label">Route</span> <span className="tf-ok">{route}</span>
        </p>
        {quota.error && <p className="inline-error">{quota.error}</p>}
        {!quota.windows && !quota.error && <p className="provider-note">Carregando o consumo...</p>}
        {quota.windows?.length === 0 && <p className="provider-note">Este provedor não informa consumo.</p>}
        {quota.windows?.map((w) => (
          <div key={w.label} className="tf-window">
            <p>{w.label}</p>
            <div className="tf-window-bar" role="progressbar" aria-valuenow={Math.round(w.remaining)}>
              <span className={`is-${quotaLevel(w.remaining)}`} style={{ width: `${w.remaining}%` }} />
              <em>{Math.floor(w.remaining)}% restantes</em>
            </div>
            <p className="provider-note">{resetText(w.resetsAt) || "Sem horário para zerar"}</p>
          </div>
        ))}
        {quota.updatedAt && <p className="provider-note">Atualizado {updatedText(quota.updatedAt)}</p>}
        <TokenBlock title="Tokens por modelo" rows={byProvider} />
        <TokenBlock title="Tokens na workspace" rows={byWorkspace} />
      </section>
      <section className="tf-consumo-chart">
        <h2 className="tf-section">{day ? `Consumo de ${day} por hora` : "Consumo por dia"}</h2>
        <div className="tf-chart-actions">
          {day && (
            <button className="tf-chip" onClick={() => setDay(null)}>
              ‹ Dias
            </button>
          )}
          <button className="tf-chip is-on">Sem cache</button>
          <button className="icon-btn" onClick={load} title="Atualizar (r)">
            r
          </button>
        </div>
        {error && <p className="inline-error">{error}</p>}
        {!report && !error && <p className="provider-note">Somando os tokens por dia...</p>}
        {report && (
          <>
            <p className="provider-note">máx. {tokenCount(max)} · {day ? "24 horas" : `últimos ${bars.length} dias · clique num dia`}</p>
            <div className="tf-chart">
              {bars.map((b) => (
                <button
                  key={b.label}
                  className={`tf-bar${!day && b.label === report.days[report.days.length - 1]?.label ? " is-today" : ""}`}
                  style={{ height: `${Math.max(4, (b.tokens / max) * 100)}%` }}
                  title={`${b.label}: ${b.tokens} tokens`}
                  onClick={() => {
                    if (!day) setDay(b.label);
                  }}
                >
                  <span>{day ? b.label : b.label.slice(8)}</span>
                </button>
              ))}
            </div>
            <p>
              {day
                ? `${day} · total ${tokenCount(total)}`
                : `Hoje ${tokenCount(today)} · média ${tokenCount(Math.round(total / Math.max(1, bars.length)))}/dia · total ${tokenCount(total)}`}
            </p>
          </>
        )}
      </section>
    </div>
  );
}

function group(rows: { provider: string; tokens: number }[]) {
  const map = new Map<string, number>();
  for (const r of rows) map.set(r.provider, (map.get(r.provider) ?? 0) + r.tokens);
  return [...map].sort((a, b) => b[1] - a[1]);
}

function TokenBlock({ title, rows }: { title: string; rows: [string, number][] }) {
  const total = rows.reduce((n, [, t]) => n + t, 0);
  return (
    <div className="tf-token-block">
      <h3 className="tf-section">{title}</h3>
      {total === 0 ? (
        <p className="provider-note">Nenhum token gasto ainda.</p>
      ) : (
        rows.map(([name, tokens]) => (
          <p key={name}>
            <span className="tf-label">{name}</span> {tokenCount(tokens)}
          </p>
        ))
      )}
    </div>
  );
}
