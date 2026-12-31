import { useSettings } from "./SettingsContext";
import { useTaskExecutor } from "../../engine/useTaskExecutor";
import { NumberInput } from "../../shared/NumberInput";
import type { Workspace } from "../types";

/** Mesmo limite do backend (`MAX_TASKS_LIMIT` em `settings.rs`). */
const MAX_TASKS = { min: 1, max: 10 };

/** Tarefas: executar sozinho (no workspace aberto) e quantas rodam ao mesmo tempo. */
export function TasksPane({ workspace }: { workspace: Workspace | null }) {
  const { settings, update } = useSettings();
  const max = settings.maxTasks ?? MAX_TASKS.min;

  return (
    <section className="config-section">
      <h3>Tarefas</h3>
      {workspace ? (
        <AutoRun workspace={workspace} />
      ) : (
        <p className="provider-note">Abra um workspace para poder ligar o Executar sozinho.</p>
      )}
      <div className="setting-row">
        <div>
          <span className="provider-name">Tarefas simultâneas</span>
          <p className="ext-desc">
            Quantas tarefas rodam ao mesmo tempo, de {MAX_TASKS.min} a {MAX_TASKS.max}, com o Executar sozinho ligado.
            Cada uma tem o próprio agente e todos trabalham na mesma pasta, dividindo o limite de memória.
          </p>
        </div>
        <NumberInput
          value={max}
          min={MAX_TASKS.min}
          max={MAX_TASKS.max}
          label="Número de tarefas simultâneas"
          onCommit={(n) => update((s) => ({ ...s, maxTasks: n }))}
        />
      </div>
    </section>
  );
}

function AutoRun({ workspace }: { workspace: Workspace }) {
  const { state, error, toggle } = useTaskExecutor(workspace.id);
  const on = !!state?.enabled;
  return (
    <>
      <div className="setting-row">
        <div>
          <span className="provider-name">Executar sozinho</span>
          <p className="ext-desc">
            Executa as tarefas da sessão de <strong>{workspace.name}</strong>, de cima para baixo: primeiro as Em
            andamento, depois as A fazer. Ligado, começa ou retoma ao abrir o workspace. Desligado, o que você pedir é
            feito no chat do Sandbox. A escolha vale só para este workspace e fica salva.
          </p>
        </div>
        <button
          className="switch"
          role="switch"
          aria-checked={on}
          aria-label="Executar sozinho"
          disabled={!state}
          onClick={toggle}
        >
          <span className="switch-knob" />
        </button>
      </div>
      {!on && !!state?.running.length && (
        <p className="provider-note">As tarefas que já estão rodando vão até o fim. Para parar uma, use a aba Tarefas.</p>
      )}
      {state?.stoppedReason && <p className="inline-error">{state.stoppedReason}</p>}
      {error && <p className="inline-error">{error}</p>}
    </>
  );
}
