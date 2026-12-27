import { useEffect, useRef, useState } from "react";
import { ArrowUp, RotateCcw, Square } from "lucide-react";
import type { AgentInfo } from "./types";

interface Props {
  agents: AgentInfo[];
  running: boolean;
  onSend: (agent: string, prompt: string, permissionMode: string) => Promise<void>;
  onCancel: () => void;
  onReset: () => void;
  canReset: boolean;
}

const MODE_LABEL: Record<string, string> = {
  default: "pedir permissão",
  acceptEdits: "aceitar edições",
  plan: "só planejar",
  bypassPermissions: "sem restrições",
};

/** Input do Sandbox: escreve, escolhe o agente e o modo, envia. */
export function Composer({ agents, running, onSend, onCancel, onReset, canReset }: Props) {
  const [text, setText] = useState("");
  const [agentId, setAgentId] = useState("claude");
  const [mode, setMode] = useState("acceptEdits");
  const [sending, setSending] = useState(false);
  const area = useRef<HTMLTextAreaElement>(null);

  const agent = agents.find((a) => a.id === agentId) ?? agents[0];
  const modes = agent?.permissionModes ?? [];
  const blocked = !agent || !agent.installed;

  useEffect(() => {
    const el = area.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${Math.min(el.scrollHeight, 220)}px`;
  }, [text]);

  const submit = async () => {
    const prompt = text.trim();
    if (!prompt || running || sending || blocked) return;
    setSending(true);
    try {
      await onSend(agent.id, prompt, modes.includes(mode) ? mode : "");
      setText("");
    } catch {
      // o erro já aparece acima do input
    } finally {
      setSending(false);
      area.current?.focus();
    }
  };

  return (
    <div className="composer">
      <textarea
        ref={area}
        rows={1}
        value={text}
        placeholder={blocked ? `${agent?.label ?? "Agente"} não encontrado no PATH` : "O que o agente deve fazer?"}
        disabled={blocked}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
            e.preventDefault();
            submit();
          }
        }}
      />
      <div className="composer-bar">
        <select aria-label="Agente" value={agent?.id ?? ""} onChange={(e) => setAgentId(e.target.value)}>
          {agents.map((a) => (
            <option key={a.id} value={a.id}>
              {a.label}
              {a.installed ? "" : " (não instalado)"}
            </option>
          ))}
        </select>
        {modes.length > 0 && (
          <select aria-label="Modo de permissão" value={mode} onChange={(e) => setMode(e.target.value)}>
            {modes.map((m) => (
              <option key={m} value={m}>
                {MODE_LABEL[m] ?? m}
              </option>
            ))}
          </select>
        )}
        <span className="grow" />
        <button
          className="icon-btn"
          title="Nova conversa (limpa o histórico)"
          disabled={running || !canReset}
          onClick={onReset}
        >
          <RotateCcw size={15} />
        </button>
        {running ? (
          <button className="send-btn is-stop" title="Parar" onClick={onCancel}>
            <Square size={13} fill="currentColor" />
          </button>
        ) : (
          <button
            className="send-btn"
            title="Enviar (Enter)"
            disabled={!text.trim() || sending || blocked}
            onClick={submit}
          >
            <ArrowUp size={16} />
          </button>
        )}
      </div>
    </div>
  );
}
