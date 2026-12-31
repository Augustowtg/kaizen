import { useSettings } from "./SettingsContext";
import { useSummary } from "../usage/useUsage";
import { tokenCount } from "../usage/format";
import type { Spent } from "../usage/api";
import type { Workspace } from "../types";

const ROLE_LABEL: Record<string, string> = { agente: "Agente do input", divisor: "Divisor", executor: "Executor de tarefas" };

/** Geral → Tokens: quanto foi gasto no workspace e na sessão atual, por provedor e por agente. */
export function TokensPane({ workspace }: { workspace: Workspace | null }) {
  if (!workspace) {
    return (
      <section className="config-section">
        <h3>Tokens</h3>
        <p className="provider-note">Abra um workspace para ver os tokens gastos nele.</p>
      </section>
    );
  }
  return <Tokens workspace={workspace} />;
}

function Tokens({ workspace }: { workspace: Workspace }) {
  const summary = useSummary(workspace.id);
  if (!summary) return null;
  return (
    <>
      <Scope title={`Workspace · ${workspace.name}`} rows={summary.workspace} />
      <Scope title="Sessão atual" rows={summary.session} />
      <p className="provider-note section-foot">
        Tokens de entrada e saída, sem os de cache, contados a partir de quando o Terra passou a registrá-los.
      </p>
    </>
  );
}

function Scope({ title, rows }: { title: string; rows: Spent[] }) {
  const { agents } = useSettings();
  const total = rows.reduce((sum, r) => sum + r.tokens, 0);

  /** Soma por `key`, do maior para o menor. */
  const by = (key: (r: Spent) => string) => {
    const sums = new Map<string, number>();
    for (const r of rows) sums.set(key(r), (sums.get(key(r)) ?? 0) + r.tokens);
    return [...sums].sort((a, b) => b[1] - a[1]);
  };

  return (
    <section className="config-section">
      <div className="quota-head">
        <h3>{title}</h3>
        <span className="token-total">{tokenCount(total)} tokens</span>
      </div>
      {total === 0 ? (
        <p className="provider-note">Nenhum token gasto ainda.</p>
      ) : (
        <>
          <Bars title="Por provedor" total={total} items={by((r) => agents.find((a) => a.id === r.provider)?.label ?? r.provider)} />
          <Bars title="Por agente" total={total} items={by((r) => ROLE_LABEL[r.role] ?? r.role)} />
        </>
      )}
    </section>
  );
}

function Bars({ title, total, items }: { title: string; total: number; items: [string, number][] }) {
  return (
    <div className="token-group">
      <h4>{title}</h4>
      {items.map(([name, tokens]) => {
        const share = (tokens / total) * 100;
        const percent = share < 1 ? "<1%" : `${Math.round(share)}%`;
        return (
          <div key={name} className="token-row">
            <span className="token-name" title={name}>
              {name}
            </span>
            <span
              className="token-bar"
              role="progressbar"
              aria-label={`${name}: parte do total`}
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={Math.round(share)}
            >
              <span style={{ width: `${share}%` }} />
              <em>{percent}</em>
            </span>
            <span className="token-count" title={`${tokens.toLocaleString("pt-BR")} tokens`}>
              {tokenCount(tokens)}
            </span>
          </div>
        );
      })}
    </div>
  );
}
