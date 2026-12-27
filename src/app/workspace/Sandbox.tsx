import { useRef } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { AgentFeed } from "../../cli/AgentFeed";
import { Composer } from "../../cli/Composer";
import { useAgent } from "../../cli/useAgent";
import { TodoPanel } from "../todo/TodoPanel";
import { usePanelWidth } from "../settings/usePanelWidth";
import { Resizer } from "../../shared/Resizer";
import type { Workspace } from "../types";

const TODO = { initial: 420, min: 300 };
/** Largura mínima do painel do agente. */
const AGENT_MIN = 380;

/** Esquerda: o que os agentes estão fazendo + input. Direita: to-do. */
export function Sandbox({ workspace }: { workspace: Workspace }) {
  const agent = useAgent(workspace.id);
  const todo = usePanelWidth("todoWidth", TODO.initial);
  const box = useRef<HTMLDivElement>(null);

  const reset = async () => {
    const ok = await ask("Apagar o histórico e começar uma conversa nova?", { title: "Terra", kind: "warning" });
    if (ok) await agent.reset();
  };

  return (
    <div className="sandbox" ref={box} style={{ "--todo-w": `${todo.width}px` } as React.CSSProperties}>
      <section className="agent-pane">
        <AgentFeed messages={agent.messages} running={agent.running} loading={agent.loading} />
        {agent.error && <p className="inline-error composer-error">{agent.error}</p>}
        <Composer
          running={agent.running}
          canReset={agent.messages.length > 0}
          onSend={agent.send}
          onCancel={agent.cancel}
          onReset={reset}
        />
      </section>
      <Resizer
        className="resizer-todo"
        label="Largura do to-do"
        value={todo.width}
        min={TODO.min}
        max={() => (box.current?.clientWidth ?? window.innerWidth) - AGENT_MIN}
        direction={-1}
        onChange={todo.setLive}
        onCommit={todo.commit}
        onReset={todo.reset}
      />
      <TodoPanel workspaceId={workspace.id} />
    </div>
  );
}
