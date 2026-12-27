import { useEffect, useRef, useState } from "react";
import { ArrowUp, RotateCcw, Square } from "lucide-react";
import { useSettings } from "../app/settings/SettingsContext";
import type { RunOptions } from "./types";

interface Props {
  running: boolean;
  onSend: (agent: string, prompt: string, options: RunOptions) => Promise<void>;
  onCancel: () => void;
  onReset: () => void;
  canReset: boolean;
}

const MODE_LABEL: Record<string, string> = {
  default: "pedir permissão",
  acceptEdits: "aceitar edições",
  "accept-edits": "aceitar edições",
  plan: "só planejar",
  auto: "automático",
  bypassPermissions: "sem restrições",
};

/** Input do Sandbox: escreve, escolhe agente, modelo e modo, envia. */
export function Composer({ running, onSend, onCancel, onReset, canReset }: Props) {
  const { settings, loaded, agents, models, loadModels, effortFor } = useSettings();
  const [text, setText] = useState("");
  const [agentId, setAgentId] = useState<string | null>(null);
  const [model, setModel] = useState("");
  const [mode, setMode] = useState("");
  const [sending, setSending] = useState(false);
  /** Escolha manual no input: a partir daí ele não segue mais o padrão. */
  const [touched, setTouched] = useState(false);
  const area = useRef<HTMLTextAreaElement>(null);

  const agent = agents.find((a) => a.id === agentId) ?? agents[0];
  const modelList = agent ? models(agent.id).models : [];
  const effort = agent ? effortFor(agent.id, model) : undefined;
  const blocked = !agent || !agent.installed;

  const pick = (id: string) => {
    const a = agents.find((x) => x.id === id);
    setAgentId(id);
    setModel(id === settings.defaultProvider ? (settings.defaultModel ?? "") : "");
    setMode(a?.defaultPermissionMode ?? a?.permissionModes[0] ?? "");
  };

  // Segue o provedor/modelo padrão até o usuário escolher outro aqui.
  useEffect(() => {
    if (touched || !loaded || agents.length === 0) return;
    const id = agents.some((a) => a.id === settings.defaultProvider) ? settings.defaultProvider! : agents[0].id;
    pick(id);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [loaded, agents, touched, settings.defaultProvider, settings.defaultModel]);

  useEffect(() => {
    if (agent) loadModels(agent.id);
  }, [agent, loadModels]);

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
      await onSend(agent.id, prompt, {
        permissionMode: agent.permissionModes.includes(mode) ? mode : undefined,
        model: model || undefined,
        effort,
      });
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
        <select
          aria-label="Agente"
          value={agent?.id ?? ""}
          onChange={(e) => {
            setTouched(true);
            pick(e.target.value);
          }}
        >
          {agents.map((a) => (
            <option key={a.id} value={a.id}>
              {a.label}
              {a.installed ? "" : " (não instalado)"}
            </option>
          ))}
        </select>
        <select
          aria-label="Modelo"
          className="composer-model"
          value={model}
          onChange={(e) => {
            setTouched(true);
            setModel(e.target.value);
          }}
        >
          <option value="">modelo padrão da CLI</option>
          {model && !modelList.includes(model) && <option value={model}>{model}</option>}
          {modelList.map((m) => (
            <option key={m} value={m}>
              {m}
            </option>
          ))}
        </select>
        {effort && (
          <span className="composer-effort" title="Esforço (muda em Config)">
            {effort}
          </span>
        )}
        {agent && agent.permissionModes.length > 0 && (
          <select aria-label="Modo de permissão" value={mode} onChange={(e) => setMode(e.target.value)}>
            {agent.permissionModes.map((m) => (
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
