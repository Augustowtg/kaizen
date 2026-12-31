import { useEffect, useRef, useState } from "react";
import { ArrowUp, RotateCcw, Square } from "lucide-react";
import type { RunOptions } from "./types";
import { modeLabel } from "./permissions";
import { useRunOptions } from "./useRunOptions";

interface Props {
  running: boolean;
  onSend: (agent: string, prompt: string, options: RunOptions) => Promise<void>;
  onCancel: () => void;
  /** Ausente = sem o botão Nova conversa. */
  onReset?: () => void;
  canReset?: boolean;
  placeholder?: string;
  /** Guarda o texto não enviado enquanto o input está fora da tela. */
  draftKey?: string;
}

/** Textos não enviados, por `draftKey`. */
const drafts = new Map<string, string>();

/** Input do Sandbox e das tarefas: escreve e envia. Provedor, modelo e permissões vêm de Config. */
export function Composer({
  running,
  onSend,
  onCancel,
  onReset,
  canReset,
  placeholder = "O que o agente deve fazer?",
  draftKey,
}: Props) {
  const { agent, modelName, effort, mode, chosen, options, setMode } = useRunOptions();
  const [text, setDraft] = useState(() => (draftKey && drafts.get(draftKey)) || "");
  const setText = (value: string) => {
    if (draftKey) drafts.set(draftKey, value);
    setDraft(value);
  };
  const [sending, setSending] = useState(false);
  const area = useRef<HTMLTextAreaElement>(null);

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
      await onSend(agent.id, prompt, options());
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
        placeholder={blocked ? `${agent?.label ?? "Agente"} não encontrado no PATH` : placeholder}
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
        {agent && (
          <span className="composer-effort" title="Provedor, modelo e esforço (muda em Config)">
            {agent.label}
            {modelName ? ` · ${modelName}` : ""}
            {effort ? ` · ${effort}` : ""}
          </span>
        )}
        {agent && agent.permissionModes.length > 0 && (
          <select
            className="composer-mode"
            aria-label="Modo de permissão"
            title="Modo de permissão: o que o agente pode fazer sem perguntar"
            value={chosen && agent.permissionModes.includes(chosen) ? chosen : ""}
            onChange={(e) => setMode(e.target.value)}
          >
            <option value="">Padrão ({modeLabel(agent.defaultPermissionMode)})</option>
            {agent.permissionModes.map((m) => (
              <option key={m} value={m}>
                {modeLabel(m)}
              </option>
            ))}
          </select>
        )}
        {mode === "yolo" && (
          <span className="composer-yolo" title="YoLo: executa sem pedir permissão e segue a opção recomendada">
            YoLo
          </span>
        )}
        <div className="composer-actions">
          {onReset && (
            <button
              className="icon-btn"
              title="Nova conversa (limpa o histórico)"
              disabled={running || !canReset}
              onClick={onReset}
            >
              <RotateCcw size={15} />
            </button>
          )}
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
    </div>
  );
}
