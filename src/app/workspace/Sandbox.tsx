import { useLayoutEffect, useRef, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { AgentFeed } from "../../cli/AgentFeed";
import { Composer } from "../../cli/Composer";
import { useAgent } from "../../cli/useAgent";
import { useFeedActions } from "../../cli/useFeedActions";
import { useRunOptions } from "../../cli/useRunOptions";
import { TodoPanel } from "../todo/TodoPanel";
import { usePanelWidth } from "../settings/usePanelWidth";
import { Resizer } from "../../shared/Resizer";
import type { Workspace } from "../types";

/** Sem largura escolhida, a lista ocupa parte da tela: cresce com a janela, dentro dos limites. */
const TODO = { share: 0.46, min: 300, max: 720 };
/** Largura mínima do painel do agente. */
const AGENT_MIN = 380;

/** Esquerda: o que os agentes estão fazendo + input. Direita: tarefas. `hasTasks`: há histórico na aba Tarefas. */
export function Sandbox({ workspace, hasTasks }: { workspace: Workspace; hasTasks: boolean }) {
  const agent = useAgent(workspace.id);
  const box = useRef<HTMLDivElement>(null);
  const [boxWidth, setBoxWidth] = useState(0);
  const initial = Math.round(Math.min(Math.max(boxWidth * TODO.share, TODO.min), TODO.max));
  const todo = usePanelWidth("todoWidth", initial);

  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    setBoxWidth(el.clientWidth);
    const watch = new ResizeObserver(() => setBoxWidth(el.clientWidth));
    watch.observe(el);
    return () => watch.disconnect();
  }, []);

  const actions = useFeedActions(agent.send);
  const run = useRunOptions();

  // Como o executor manda: sem melhorar o pedido (a tarefa já está documentada) e sem o Divisor.
  const taskOptions = () => ({ ...run.options(), instructions: undefined, splitter: undefined });
  const startTask = async (id: number) => {
    if (run.agent) await agent.startTask(id, run.agent.id, taskOptions());
  };
  const takeOver = async (id: number) => {
    if (run.agent) await agent.takeOver(id, run.agent.id, taskOptions());
  };
  const missing = run.agent?.installed ? null : `${run.agent?.label ?? "Agente"} não encontrado no PATH`;
  const startBlocked = agent.running ? "O Sandbox está trabalhando. Espere terminar para começar outra tarefa." : missing;
  const takeOverBlocked = agent.running ? "O Sandbox está trabalhando. Espere terminar para assumir a tarefa." : missing;

  const reset = async () => {
    const ok = await ask(
      "Apagar o histórico (também o da aba Tarefas) e começar uma conversa nova?\n\nA sessão de tarefas fecha: o que não foi finalizado passa para a próxima sessão.",
      { title: "Terra", kind: "warning" },
    );
    if (ok) await agent.reset();
  };

  return (
    <div className="sandbox" ref={box} style={{ "--todo-w": `${todo.width}px` } as React.CSSProperties}>
      <section className="agent-pane">
        <AgentFeed
          messages={agent.messages}
          running={agent.running}
          loading={agent.loading}
          {...actions}
        />
        {agent.error && <p className="inline-error composer-error">{agent.error}</p>}
        <Composer
          running={agent.running}
          canReset={agent.messages.length > 0 || hasTasks}
          onSend={agent.send}
          onCancel={agent.cancel}
          onReset={reset}
        />
      </section>
      <Resizer
        className="resizer-todo"
        label="Largura das tarefas"
        value={todo.width}
        min={TODO.min}
        max={() => (box.current?.clientWidth ?? window.innerWidth) - AGENT_MIN}
        direction={-1}
        onChange={todo.setLive}
        onCommit={todo.commit}
        onReset={todo.reset}
      />
      <TodoPanel
        workspaceId={workspace.id}
        onStart={startTask}
        startBlocked={startBlocked}
        onTakeOver={takeOver}
        takeOverBlocked={takeOverBlocked}
      />
    </div>
  );
}
