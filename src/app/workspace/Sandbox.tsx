import { ask } from "@tauri-apps/plugin-dialog";
import { AgentFeed } from "../../cli/AgentFeed";
import { Composer } from "../../cli/Composer";
import { useAgent } from "../../cli/useAgent";
import { TodoPanel } from "../todo/TodoPanel";
import type { Workspace } from "../types";

/** Esquerda: o que os agentes estão fazendo + input. Direita: to-do. */
export function Sandbox({ workspace }: { workspace: Workspace }) {
  const agent = useAgent(workspace.id);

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
          running={agent.running}
          canReset={agent.messages.length > 0}
          onSend={agent.send}
          onCancel={agent.cancel}
          onReset={reset}
        />
      </section>
      <TodoPanel workspaceId={workspace.id} />
    </div>
  );
}
