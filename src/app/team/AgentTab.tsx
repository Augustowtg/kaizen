import { useEffect, useState } from "react";
import { RotateCcw, Save } from "lucide-react";
import { ModelSelect, ProviderSelect } from "../settings/RunSelects";
import { MarkdownEditor } from "../../shared/MarkdownEditor";
import { useSaveShortcut } from "../../shared/useSaveShortcut";
import { agentTab, type DocTabState } from "../workspace/openTab";
import { useAgentDoc, type AgentRun } from "./useAgentDoc";

interface Props {
  id: string;
  /** Aba visível: só ela responde ao Ctrl+S. */
  active: boolean;
  onState: (tab: string, state: DocTabState) => void;
}

/** Editor de um agente do time: provedor, modelo e o prompt em markdown. O nome é só para ver. */
export function AgentTab({ id, active, onState }: Props) {
  const doc = useAgentDoc(id);
  // Só o que mudou aqui: o resto acompanha o que for alterado em Config.
  const [draft, setDraft] = useState<Partial<AgentRun>>({});

  const run: AgentRun = {
    provider: draft.provider !== undefined ? draft.provider : (doc?.provider ?? null),
    model: draft.model !== undefined ? draft.model : (doc?.model ?? null),
    prompt: draft.prompt ?? doc?.prompt ?? "",
  };
  const dirty = !!doc && (run.provider !== doc.provider || run.model !== doc.model || run.prompt !== doc.prompt);
  const title = doc?.name ?? "Agente excluído";
  useEffect(() => onState(agentTab(id), { title, dirty }), [id, title, dirty, onState]);

  const save = () => {
    if (!doc || !dirty) return;
    doc.save(run);
    setDraft({});
  };
  useSaveShortcut(active, save);

  if (!doc) {
    return (
      <div className="skill-tab">
        <p className="provider-note">Este agente foi excluído do time.</p>
      </div>
    );
  }

  const { defaultPrompt } = doc;
  return (
    <div className="skill-tab">
      <div className="skill-doc">
        <header className="skill-head">
          <p className="provider-note skill-head-main">{doc.about}</p>
          {defaultPrompt !== null && (
            <button
              className="btn-ghost"
              disabled={run.prompt.trim() === defaultPrompt}
              title="Volta o prompt para o texto padrão. Vale depois de salvar."
              onClick={() => setDraft((d) => ({ ...d, prompt: defaultPrompt }))}
            >
              <RotateCcw size={13} /> Restaurar prompt padrão
            </button>
          )}
          <button className="btn-primary" disabled={!dirty} onClick={save} title="Salvar (Ctrl+S)">
            <Save size={14} /> Salvar
          </button>
        </header>

        <div className="skill-fields agent-fields">
          <label className="skill-field">
            <span>Nome do agente</span>
            <input value={doc.name} readOnly title="O nome não muda" />
          </label>
          <label className="skill-field">
            <span>Provedor</span>
            <ProviderSelect
              providers={doc.providers}
              value={run.provider ?? ""}
              inheritLabel={doc.inheritProvider}
              onChange={(provider) => setDraft((d) => ({ ...d, provider, model: null }))}
            />
          </label>
          <label className="skill-field">
            <span>Modelo</span>
            <ModelSelect
              provider={doc.providerFor(run.provider)}
              value={run.model}
              inheritLabel={doc.inheritModel(run.provider)}
              onChange={(model) => setDraft((d) => ({ ...d, model }))}
            />
          </label>
        </div>

        <section className="skill-file">
          <h3 className="skill-file-name">Prompt</h3>
          <MarkdownEditor
            label={`Prompt de ${doc.name}`}
            value={run.prompt}
            onChange={(prompt) => setDraft((d) => ({ ...d, prompt }))}
          />
        </section>
      </div>
    </div>
  );
}
