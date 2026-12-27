import { ask } from "@tauri-apps/plugin-dialog";
import { AgentFeed } from "../../cli/AgentFeed";
import { Composer } from "../../cli/Composer";
import { useAgent, useAgentList } from "../../cli/useAgent";
import { TodoPanel } from "../todo/TodoPanel";
import type { Workspace } from "../types";

/** Esquerda: o que os agentes estão fazendo + input. Direita: to-do. */
export function Sandbox({ workspace }: { workspace: Workspace }) {
  const agent = useAgent(workspace.id);
  const agents = useAgentList();

  const reset = async () => {
    const ok = await ask("Apagar o histórico e começar uma conversa nova?", { title: "Terra", kind: "warning" });
    if (ok) await agent.reset();
  };

  return (
    <div className="sandbox">
      <section className="agent-pane">
        <AgentFeed messages={agent.messages} running={agent.running} loading={agent.loading} />
        {agent.error && <p className="inline-error composer-error">{agent.error}</p>}
        <Composer
          agents={agents}
          running={agent.running}
          canReset={agent.messages.length > 0}
          onSend={(id, prompt, permissionMode) => agent.send(id, prompt, { permissionMode })}
          onCancel={agent.cancel}
          onReset={reset}
        />
      </section>
      <TodoPanel workspaceId={workspace.id} />
    </div>
  );
}
