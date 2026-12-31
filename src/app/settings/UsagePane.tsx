import { RefreshCw } from "lucide-react";
import { useSettings } from "./SettingsContext";
import { useQuota } from "../usage/useUsage";
import { quotaLevel, resetText, updatedText } from "../usage/format";
import { QuotaBar } from "../usage/QuotaBar";
import type { AgentInfo } from "../../cli/types";

/** Geral → Uso: a cota de menor prazo e a de maior de cada CLI instalada. Consulta de novo ao abrir. */
export function UsagePane() {
  const { settings, agents } = useSettings();
  const current = settings.defaultProvider ?? agents[0]?.id;
  // O provedor do input primeiro.
  const installed = agents.filter((a) => a.installed).sort((a, b) => Number(b.id === current) - Number(a.id === current));

  if (installed.length === 0) {
    return (
      <section className="config-section">
        <h3>Uso</h3>
        <p className="provider-note">Nenhuma CLI de agente instalada.</p>
      </section>
    );
  }
  return (
    <>
      {installed.map((a) => (
        <ProviderQuota key={a.id} agent={a} />
      ))}
    </>
  );
}

function ProviderQuota({ agent }: { agent: AgentInfo }) {
  const { windows, updatedAt, loading, error, reload } = useQuota(agent.id);
  // A menor e a maior janela. Com uma só, aparece uma vez.
  const shown = windows?.length ? [...new Set([windows[0], windows[windows.length - 1]])] : [];

  return (
    <section className="config-section">
      <div className="ext-head">
        <h3>{agent.label}</h3>
        <button className="icon-btn" title="Verificar de novo" disabled={loading} onClick={reload}>
          <RefreshCw size={12} className={loading ? "spin" : undefined} />
        </button>
      </div>
      {error && (
        <p className="provider-note is-error">
          Não foi possível atualizar: {error}
          {windows && (
            <>
              <br />
              Mostrando o valor salvo {updatedText(updatedAt)}.
            </>
          )}
        </p>
      )}
      {!windows && !error && <p className="provider-note">Verificando…</p>}
      {windows?.length === 0 && <p className="provider-note">Esta CLI não informa a cota.</p>}
      {shown.map((w) => (
        <div key={w.label} className="quota">
          <div className="quota-head">
            <span className="provider-name">{w.label}</span>
            <span className={`quota-text is-${quotaLevel(w.remaining)}`}>{Math.floor(w.remaining)}% restante</span>
          </div>
          <QuotaBar remaining={w.remaining} label={`Cota de ${w.label} restante`} />
          <p className="provider-note">{resetText(w.resetsAt)}</p>
        </div>
      ))}
    </section>
  );
}
