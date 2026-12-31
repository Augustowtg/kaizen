import { useEffect, useRef } from "react";
import { TriangleAlert } from "lucide-react";
import { useQuota, useWindowTokens } from "./useUsage";
import { quotaLevel, resetText, tokenCount, updatedText } from "./format";
import { QuotaBar } from "./QuotaBar";
import type { AgentInfo } from "../../cli/types";

/**
 * Uso do provedor do input, acima de Config: os tokens gastos na janela de menor prazo
 * e quanto falta dela. Clicar abre Config → Geral → Uso.
 */
export function SidebarUsage({
  agent,
  workspaceId,
  collapsed,
  onOpen,
}: {
  agent: AgentInfo;
  workspaceId: number | null;
  collapsed: boolean;
  onOpen: () => void;
}) {
  const { windows, updatedAt, error, reload } = useQuota(agent.installed ? agent.id : undefined);
  // Trocar de workspace também consulta de novo (a primeira consulta é a do `useQuota`).
  const seen = useRef(workspaceId);
  useEffect(() => {
    if (seen.current === workspaceId) return;
    seen.current = workspaceId;
    reload();
  }, [workspaceId, reload]);
  const open = () => {
    reload();
    onOpen();
  };
  // Com a consulta falhando, o que aparece é o último valor salvo.
  const stale = error && windows ? `Não foi possível atualizar. Valor salvo ${updatedText(updatedAt)}.` : "";
  const short = windows?.[0];
  const tokens = useWindowTokens(agent.id, short);
  const left = short ? `${Math.floor(short.remaining)}% restante` : windows ? "sem cota" : error ? "cota indisponível" : "…";
  const spent = tokens == null ? "" : `${tokenCount(tokens)} tokens`;
  const title = [
    `${agent.label}${short ? ` · cota de ${short.label}` : ""}`,
    short ? `${left}, ${resetText(short.resetsAt)}` : (error ?? left),
    spent && `${spent} pelo Terra nesse período, sem contar cache`,
    stale,
  ]
    .filter(Boolean)
    .join("\n");

  if (collapsed) {
    return (
      <button className="side-usage is-collapsed" title={title} aria-label={`Uso: ${left}. ${stale}`} onClick={open}>
        {short ? <QuotaBar remaining={short.remaining} label="Cota restante" /> : <span className="quota-bar" />}
      </button>
    );
  }

  return (
    <button className="side-usage" title={title} onClick={open}>
      <span className="side-usage-row">
        <span>{spent || "Uso"}</span>
        <span className={short ? `quota-text is-${quotaLevel(short.remaining)}` : undefined}>
          {stale && <TriangleAlert size={11} className="side-usage-stale" aria-label={stale} />}
          {left}
        </span>
      </span>
      {short && <QuotaBar remaining={short.remaining} label={`Cota de ${short.label} restante`} />}
    </button>
  );
}
