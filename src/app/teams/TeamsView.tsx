import { useEffect, useState } from "react";
import { AgentFeed } from "../../cli/AgentFeed";
import { useAgent } from "../../cli/useAgent";
import { errorText } from "../../shared/format";
import { onTeamsChanged, teams, type TeamBot, type TeamsState } from "./api";

const GERAL = "geral";

/** Aba Teams: à esquerda o Geral e os bots; à direita a conversa e o input. */
export function TeamsView({ workspaceId }: { workspaceId: number }) {
  const [bots, setBots] = useState<TeamBot[]>([]);
  const [chat, setChat] = useState(GERAL);
  const [text, setText] = useState("");
  const [state, setState] = useState<TeamsState | null>(null);
  const [error, setError] = useState<string | null>(null);
  const key = `teams:${chat}`;
  const agent = useAgent(workspaceId, key);
  const current = chat === GERAL ? null : bots.find((b) => b.id === chat) ?? null;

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

  const send = async () => {
    const prompt = text.trim();
    if (!prompt || state?.running) return;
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
          Geral
        </button>
        {bots.map((bot) => (
          <button key={bot.id} className={`teams-chat${bot.off ? " is-off" : ""}`} aria-current={chat === bot.id} onClick={() => setChat(bot.id)}>
            {bot.name}
            {bot.off ? " · off" : ""}
          </button>
        ))}
      </aside>
      <div className="teams-main">
        <p className="provider-note">
          {chat === GERAL
            ? "A mensagem do Geral vai para o Diretor. Com #Nome, ela vai só a esse bot."
            : `${current?.name ?? chat} · ${current?.role ?? ""}`}
        </p>
        {state?.running && <p className="provider-note">{state.note ?? "O time está trabalhando."}</p>}
        {(error || agent.error) && <p className="inline-error">{error ?? agent.error}</p>}
        <AgentFeed messages={agent.messages} running={!!state?.running || agent.running} loading={agent.loading} empty="Escreva para o time." />
        <div className="composer">
          <textarea
            rows={2}
            value={text}
            placeholder="Mensagem para o time"
            disabled={!!state?.running}
            onChange={(e) => setText(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.shiftKey) {
                e.preventDefault();
                void send();
              }
            }}
          />
          <div className="composer-bar">
            <div className="composer-actions">
              {state?.running ? (
                <button className="send-btn is-stop" onClick={() => teams.cancel(workspaceId).catch((e) => setError(errorText(e)))}>
                  Parar
                </button>
              ) : (
                <button className="send-btn" disabled={!text.trim()} onClick={() => void send()}>
                  Enviar
                </button>
              )}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
