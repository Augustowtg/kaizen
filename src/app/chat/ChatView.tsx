import { useEffect, useRef, useState } from "react";
import { AgentFeed } from "../../cli/AgentFeed";
import { useAgent } from "../../cli/useAgent";
import { useFeedActions } from "../../cli/useFeedActions";
import { useRunOptions } from "../../cli/useRunOptions";
import type { Workspace } from "../types";
import { HELP_INSERT, HELP_NORMAL, HELP_RUNNING, terraMode } from "./mode";
import { TfInput } from "./TfInput";

/** Aba Chat no desenho do terraforme: histórico, input com status e badge do modo. */
export function ChatView({
  workspace,
  onHelp,
}: {
  workspace: Workspace;
  onHelp: (help: string) => void;
}) {
  const agent = useAgent(workspace.id);
  const run = useRunOptions();
  const actions = useFeedActions(agent.send);
  const [insert, setInsert] = useState(false);
  const [text, setText] = useState("");
  const box = useRef<HTMLDivElement>(null);
  const provider = run.agent?.label ?? "Sem agente";
  const model = run.modelName || "Modelo padrão";
  const modes = run.agent?.permissionModes ?? [];
  const status = !run.agent?.installed ? "Desconectado" : agent.running ? "Pensando" : "Ocioso";
  const statusKind = !run.agent?.installed ? "off" : agent.running ? "busy" : "idle";

  useEffect(() => {
    onHelp(insert ? HELP_INSERT : agent.running ? HELP_RUNNING : HELP_NORMAL);
  }, [insert, agent.running, onHelp]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Shift" || e.ctrlKey || e.metaKey || e.altKey) return;
      if (e.key === "Tab" && e.shiftKey) {
        e.preventDefault();
        if (modes.length === 0) return;
        const i = Math.max(0, modes.indexOf(run.mode ?? ""));
        run.setMode(modes[(i + 1) % modes.length]);
        return;
      }
      if (e.key === "i" && !insert && !(e.target instanceof HTMLTextAreaElement)) {
        e.preventDefault();
        setInsert(true);
        return;
      }
      if (e.key === "Escape" && insert) {
        e.preventDefault();
        e.stopPropagation();
        if (agent.running) agent.cancel();
        setInsert(false);
        return;
      }
      if (e.key === "PageUp" || e.key === "PageDown") {
        const feed = box.current?.querySelector(".feed");
        if (feed) feed.scrollTop += e.key === "PageUp" ? -feed.clientHeight : feed.clientHeight;
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [insert, agent, modes, run]);

  const send = async () => {
    const prompt = text.trim();
    if (!prompt || agent.running || !run.agent?.installed) return;
    setText("");
    await agent.send(run.agent.id, prompt, run.options());
  };

  const onSlash = (name: string) => {
    if (name === "clear") {
      void agent.reset();
      setText("");
      return true;
    }
    if (name === "usage") {
      window.dispatchEvent(new CustomEvent("kaizen:tab", { detail: "usage" }));
      setText("");
      return true;
    }
    if (name === "login" || name === "model") {
      window.dispatchEvent(new CustomEvent("kaizen:tab", { detail: "config" }));
      setText("");
      return true;
    }
    return false;
  };

  return (
    <div className="tf-chat" ref={box}>
      {agent.messages.length === 0 && !agent.loading ? (
        <div className="tf-chat-empty">
          <p className="tf-section">Chat</p>
          <p>Converse com o {provider}: i para escrever, Enter para enviar.</p>
        </div>
      ) : (
        <AgentFeed messages={agent.messages} running={agent.running} loading={agent.loading} {...actions} />
      )}
      {agent.running && <p className="tf-activity">Pensando</p>}
      {agent.error && <p className="inline-error">{agent.error}</p>}
      <TfInput
        provider={provider}
        model={model}
        status={status}
        statusKind={statusKind}
        value={text}
        insert={insert}
        placeholder={insert ? "" : "Pressione i para escrever"}
        disabled={!run.agent?.installed}
        onChange={setText}
        onSubmit={() => void send()}
        onSlash={onSlash}
      />
      <div className="tf-badges">
        <span className="tf-badge">Modo: {terraMode(run.mode)}</span>
      </div>
    </div>
  );
}
