import { useEffect, useMemo, useState } from "react";
import { AgentFeed } from "../../cli/AgentFeed";
import { useAgent } from "../../cli/useAgent";
import { useRunOptions } from "../../cli/useRunOptions";
import { errorText } from "../../shared/format";
import { TfInput } from "../chat/TfInput";
import { contextMeter, usageMeter } from "../chat/meters";
import { terraMode } from "../chat/mode";
import { useSettings } from "../settings/SettingsContext";
import { useQuota, useSummary } from "../usage/useUsage";
import { onTeamsChanged, teams, type TeamBot, type TeamsState } from "./api";

const GERAL = "geral";

/** Aba Teams no desenho do terraforme: lista à esquerda, conversa e input à direita. */
export function TeamsView({ workspaceId }: { workspaceId: number }) {
  const [bots, setBots] = useState<TeamBot[]>([]);
  const [chat, setChat] = useState(GERAL);
  const [text, setText] = useState("");
  const [insert, setInsert] = useState(false);
  const [state, setState] = useState<TeamsState | null>(null);
  const [error, setError] = useState<string | null>(null);
  const key = `teams:${chat}`;
  const agent = useAgent(workspaceId, key);
  const run = useRunOptions();
  const { settings } = useSettings();
  const current = chat === GERAL ? null : bots.find((b) => b.id === chat) ?? null;
  const provider = current?.provider || run.agent?.label || "Claude";
  const model = current?.model || run.modelName || "Modelo padrão";
  const busy = !!state?.running;
  const quota = useQuota(run.agent?.id);
  const summary = useSummary(workspaceId);
  const sessionTokens = useMemo(() => summary?.session.reduce((n, s) => n + s.tokens, 0) ?? 0, [summary]);

  const load = () => {
    teams.bots().then(setBots).catch((e) => setError(errorText(e)));
    teams.state(workspaceId).then(setState).catch(() => {});
  };

  useEffect(() => {
    load();
    const off = onTeamsChanged((id) => {
      if (id === workspaceId) load();
    });
    return () => {
      off.then((f) => f());
    };
  }, [workspaceId]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.key === "i" || e.key === "I") && !insert && !(e.target instanceof HTMLTextAreaElement && !e.target.readOnly)) {
        e.preventDefault();
        setInsert(true);
      }
      if (e.key === "Escape" && insert) {
        e.preventDefault();
        e.stopPropagation();
        if (busy) void teams.cancel(workspaceId);
        setInsert(false);
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [insert, busy, workspaceId]);

  const send = async () => {
    const prompt = text.trim();
    if (!prompt || busy) return;
    setError(null);
    try {
      await teams.send(workspaceId, chat, prompt);
      setText("");
    } catch (e) {
      setError(errorText(e));
    }
  };

  return (
    <div className="teams">
      <aside className="teams-side" aria-label="Chats do time">
        <button className="teams-chat" aria-current={chat === GERAL} onClick={() => setChat(GERAL)}>
          <span className="teams-dot">●</span> Geral
        </button>
        {bots
          .filter((bot) => !bot.off)
          .map((bot) => (
            <button key={bot.id} className="teams-chat" aria-current={chat === bot.id} onClick={() => setChat(bot.id)}>
              <span className="teams-dot">●</span> {bot.name}
            </button>
          ))}
        <p className="teams-tokens">{sessionTokens} Tokens</p>
      </aside>
      <div className="teams-main">
        <p className="tf-section">
          {chat === GERAL ? "Geral" : current?.name ?? chat}
          <span className="provider-note">
            {chat === GERAL ? " · a mensagem vai para todos os bots" : ` · ${provider} · ${model}`}
          </span>
        </p>
        {agent.messages.length === 0 && !agent.loading ? (
          <div className="tf-chat-empty">
            <p className="tf-section">Chat</p>
            <p>Converse com o {chat === GERAL ? "Diretor" : current?.name ?? chat}: i para escrever, Enter para enviar.</p>
          </div>
        ) : (
          <AgentFeed messages={agent.messages} running={busy || agent.running} loading={agent.loading} empty=" " terra />
        )}
        {busy && <p className="tf-activity">{state?.note ?? "O time está trabalhando."}</p>}
        {(error || agent.error) && <p className="inline-error">{error ?? agent.error}</p>}
        <TfInput
          provider={chat === GERAL ? "Diretor" : provider}
          model={model}
          status={busy ? "Pensando" : "Ocioso"}
          statusKind={busy ? "busy" : "idle"}
          value={text}
          insert={insert}
          placeholder={insert ? "" : "Pressione i para escrever"}
          disabled={busy}
          workspaceId={workspaceId}
          context={contextMeter(sessionTokens, settings.context)}
          usage={usageMeter(quota.windows, settings.usage)}
          onChange={setText}
          onSubmit={() => void send()}
        />
        <div className="tf-badges">
          <span className="tf-badge">Modo: {terraMode(run.mode)}</span>
        </div>
      </div>
    </div>
  );
}
