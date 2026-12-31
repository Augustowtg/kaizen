import { useEffect, useState } from "react";
import { ChevronLeft, ChevronRight, Layers, Plus, RotateCcw, Trash2, X } from "lucide-react";
import { useSettings } from "./SettingsContext";
import { ModelSelect, ProviderSelect, type ProviderOption } from "./RunSelects";
import { NumberInput } from "../../shared/NumberInput";
import {
  EMPTY_TEAM,
  ORCHESTRATOR_ID,
  SPAWN_LIMITS,
  clampInstances,
  TERRA_PROVIDER,
  addCustomAgent,
  addStep,
  moveStep,
  removeStep,
  resolveFlow,
  effectiveRun,
  patchAgent,
  removeCustomAgent,
  resolveTeam,
  type ResolvedAgent,
} from "../team/agents";
import { IMPROVER, SPLITTER, useAgentDoc } from "../team/useAgentDoc";
import { EMPTY_AGENT_PROMPT } from "../../cli/agentPrompt";
import { EMPTY_SPLITTER } from "../../cli/splitterPrompt";
import type { Team, TeamAgent } from "../types";

interface PaneProps {
  /** Abre o agente (provedor, modelo e prompt) numa aba do workspace. Ausente = nenhum workspace aberto. */
  onOpen?: (id: string) => void;
}

/** Time de agentes: os que preparam cada mensagem, o padrão do time, o fluxo e os agentes. */
export function TeamPane({ onOpen }: PaneProps) {
  const { settings, agents, update } = useSettings();
  const [open, setOpen] = useState<string | null>(null);
  const [newName, setNewName] = useState("");

  const team: Team = { ...EMPTY_TEAM, ...settings.team };
  const fallbackProvider = settings.defaultProvider ?? agents[0]?.id ?? TERRA_PROVIDER.id;
  const teamProvider = team.defaultProvider ?? fallbackProvider;
  const providers: ProviderOption[] = [
    ...agents.map((a) => ({ id: a.id, label: a.label, installed: a.installed })),
    { ...TERRA_PROVIDER, installed: true },
  ];
  const list = resolveTeam(team);
  const active = list.filter((a) => a.enabled !== false);
  const disabled = list.filter((a) => a.enabled === false);

  const setTeam = (fn: (t: Team) => Team) => update((s) => ({ ...s, team: fn({ ...EMPTY_TEAM, ...s.team }) }));

  const create = (e: React.FormEvent) => {
    e.preventDefault();
    const name = newName.trim();
    if (!name) return;
    let created = "";
    setTeam((t) => {
      const r = addCustomAgent(t, name);
      created = r.id;
      return r.team;
    });
    setNewName("");
    setOpen(created);
  };

  const row = (a: ResolvedAgent) => (
    <AgentRow
      key={a.id}
      agent={a}
      team={team}
      providers={providers}
      fallbackProvider={fallbackProvider}
      expanded={open === a.id}
      onOpen={onOpen && (() => onOpen(a.id))}
      onToggle={() => setOpen((cur) => (cur === a.id ? null : a.id))}
      onChange={(fn) => setTeam((t) => patchAgent(t, a.id, fn))}
      onRemove={() => {
        setTeam((t) => removeCustomAgent(t, a.id));
        setOpen(null);
      }}
    />
  );

  const on = team.enabled !== false;
  const power = (
    <section className="config-section">
      <div className="setting-row">
        <div>
          <span className="provider-name">Usar o time</span>
          <p className="ext-desc">
            {on
              ? "Cada mensagem passa pelos agentes de preparo abaixo antes de ser executada."
              : "Desativado: cada mensagem vai direto para o agente geral, sem melhorar o pedido nem dividir antes. A configuração do time é mantida."}
          </p>
        </div>
        <button
          className="switch"
          role="switch"
          aria-checked={on}
          aria-label="Usar o time"
          title={on ? "Desativar o time" : "Ativar o time"}
          onClick={() => setTeam((t) => ({ ...t, enabled: !on }))}
        >
          <span className="switch-knob" />
        </button>
      </div>
    </section>
  );
  if (!on) return power;

  return (
    <>
      {power}
      <PrepareSection onOpen={onOpen} />

      <section className="config-section">
        <h3>Padrão do time</h3>
        <p className="provider-note team-lead">Usado pelos agentes que não escolheram provedor ou modelo próprios.</p>
        <div className="config-default">
          <label>
            <span>Provedor</span>
            <ProviderSelect
              providers={providers}
              value={teamProvider}
              onChange={(p) => setTeam((t) => ({ ...t, defaultProvider: p, defaultModel: null }))}
            />
          </label>
          <label>
            <span>Modelo</span>
            <ModelSelect
              provider={teamProvider}
              value={team.defaultModel}
              inheritLabel="Padrão da CLI"
              onChange={(m) => setTeam((t) => ({ ...t, defaultProvider: teamProvider, defaultModel: m }))}
            />
          </label>
        </div>
        {teamProvider === TERRA_PROVIDER.id && <TerraNote />}
      </section>

      <FlowSection team={team} agents={list} setTeam={setTeam} />

      <section className="config-section config-providers">
        <h3>Agentes · {active.length}</h3>
        {active.length === 0 ? (
          <p className="provider-note">Todos os agentes estão desativados. Ative um na seção abaixo.</p>
        ) : (
          <ul>{active.map(row)}</ul>
        )}
        <form className="model-add team-add" onSubmit={create}>
          <input
            placeholder="Nome do novo agente (ex.: Revisor de código)"
            aria-label="Nome do novo agente"
            value={newName}
            onChange={(e) => setNewName(e.target.value)}
          />
          <button className="btn-ghost" type="submit" disabled={!newName.trim()}>
            <Plus size={14} />
            Criar agente
          </button>
        </form>
      </section>

      {disabled.length > 0 && (
        <section className="config-section config-providers team-disabled">
          <h3>Desativados · {disabled.length}</h3>
          <p className="provider-note team-lead">
            Ficam fora do time até serem ativados de novo. A configuração é mantida.
          </p>
          <ul>{disabled.map(row)}</ul>
        </section>
      )}
    </>
  );
}

/** Os agentes por onde cada mensagem passa antes de ser executada. */
function PrepareSection({ onOpen }: PaneProps) {
  const { settings, update } = useSettings();
  const improve = { ...EMPTY_AGENT_PROMPT, ...settings.agentPrompt };
  const split = { ...EMPTY_SPLITTER, ...settings.splitter };

  return (
    <section className="config-section config-providers">
      <h3>Antes de executar</h3>
      <p className="provider-note team-lead">
        {onOpen
          ? "Clique no nome de um agente para ver e editar o prompt, o provedor e o modelo."
          : "Abra um workspace para ver e editar o prompt, o provedor e o modelo dos agentes."}
      </p>
      <ul>
        <PrepareRow
          id={IMPROVER.id}
          on={improve.enabled}
          onToggle={() =>
            update((s) => ({ ...s, agentPrompt: { ...EMPTY_AGENT_PROMPT, ...s.agentPrompt, enabled: !improve.enabled } }))
          }
          onOpen={onOpen}
        />
        <PrepareRow
          id={SPLITTER.id}
          on={split.enabled !== false}
          onToggle={() =>
            update((s) => ({
              ...s,
              splitter: { ...EMPTY_SPLITTER, ...s.splitter, enabled: split.enabled === false },
            }))
          }
          onOpen={onOpen}
        />
      </ul>
    </section>
  );
}

function PrepareRow({ id, on, onToggle, onOpen }: PaneProps & { id: string; on: boolean; onToggle: () => void }) {
  const { modelLabel } = useSettings();
  const doc = useAgentDoc(id);
  if (!doc) return null;
  const provider = doc.providerFor(doc.provider);
  const label = doc.providers.find((p) => p.id === provider)?.label ?? provider;
  return (
    <li className={`provider team-agent${on ? "" : " is-off"}`}>
      <div className="team-row">
        <button
          className="provider-row"
          disabled={!onOpen}
          title={onOpen ? `Abrir ${doc.name}` : undefined}
          onClick={() => onOpen?.(id)}
        >
          <span className="provider-name">{doc.name}</span>
          {doc.prompt !== doc.defaultPrompt && <span className="team-dot" title="Prompt alterado" aria-label="Prompt alterado" />}
          <span className="provider-state team-run">
            {label} · {doc.model ? modelLabel(provider, doc.model) : doc.inheritModel(doc.provider)}
          </span>
        </button>
        <button
          className="switch"
          role="switch"
          aria-checked={on}
          aria-label={`${on ? "Desativar" : "Ativar"} ${doc.name}`}
          title={on ? "Desativar" : "Ativar"}
          onClick={onToggle}
        >
          <span className="switch-knob" />
        </button>
      </div>
    </li>
  );
}

/** Ordem de funcionamento do time, na horizontal: Orquestrador → etapa 1 → etapa 2 … */
function FlowSection({
  team,
  agents,
  setTeam,
}: {
  team: Team;
  agents: ResolvedAgent[];
  setTeam: (fn: (t: Team) => Team) => void;
}) {
  const steps = resolveFlow(team);
  const orchestrator = agents.find((a) => a.id === ORCHESTRATOR_ID);
  const coordOn = orchestrator?.enabled !== false;
  const inFlow = new Set(steps.map((a) => a.id));
  const available = agents.filter((a) => a.id !== ORCHESTRATOR_ID && !inFlow.has(a.id));

  return (
    <section className="config-section team-flow">
      <h3>Fluxo</h3>
      <p className="provider-note team-lead">
        {coordOn
          ? "O Orquestrador recebe o pedido e passa pelas etapas nesta ordem."
          : "Orquestrador desativado: as etapas rodam em sequência, sem coordenação."}
      </p>

      <ol className="flow" aria-label="Ordem de funcionamento">
        <li className={`flow-step is-start${coordOn ? "" : " is-off"}`}>
          <span className="flow-num" aria-hidden="true" />
          <span className="flow-name">{orchestrator?.name ?? "Orquestrador"}</span>
        </li>
        {steps.map((a, i) => {
          const off = a.enabled === false;
          const name = a.name || "Sem nome";
          return (
            <li
              key={a.id}
              className={`flow-step${off ? " is-off" : ""}`}
              title={off ? `${name}: desativado, a etapa é pulada` : a.description || name}
            >
              <span className="flow-num">{i + 1}</span>
              <span className="flow-name">{name}</span>
              {a.spawn && !off && (
                <span className="flow-spawn" title={`Pode rodar até ${a.maxInstances} instâncias`}>
                  ×{a.maxInstances}
                </span>
              )}
              <span className="flow-actions">
                <button
                  className="icon-btn"
                  title="Mover para a esquerda"
                  aria-label={`Mover ${name} para antes`}
                  disabled={i === 0}
                  onClick={() => setTeam((t) => moveStep(t, a.id, -1))}
                >
                  <ChevronLeft size={12} />
                </button>
                <button
                  className="icon-btn"
                  title="Mover para a direita"
                  aria-label={`Mover ${name} para depois`}
                  disabled={i === steps.length - 1}
                  onClick={() => setTeam((t) => moveStep(t, a.id, 1))}
                >
                  <ChevronRight size={12} />
                </button>
                <button
                  className="icon-btn danger"
                  title="Tirar do fluxo"
                  aria-label={`Tirar ${name} do fluxo`}
                  onClick={() => setTeam((t) => removeStep(t, a.id))}
                >
                  <X size={12} />
                </button>
              </span>
            </li>
          );
        })}
      </ol>
      {steps.length === 0 && <p className="provider-note">Sem etapas: o Orquestrador resolve sozinho.</p>}

      <div className="flow-foot">
        <select
          aria-label="Adicionar etapa ao fluxo"
          value=""
          disabled={available.length === 0}
          onChange={(e) => e.target.value && setTeam((t) => addStep(t, e.target.value))}
        >
          <option value="">{available.length ? "Adicionar etapa…" : "Todos os agentes já estão no fluxo"}</option>
          {available.map((a) => (
            <option key={a.id} value={a.id}>
              {a.name || "Sem nome"}
              {a.enabled === false ? " (desativado)" : ""}
            </option>
          ))}
        </select>
        <button
          className="btn-ghost"
          disabled={!team.flow}
          title="Volta para a ordem padrão"
          onClick={() => setTeam((t) => ({ ...t, flow: null }))}
        >
          <RotateCcw size={13} />
          Restaurar padrão
        </button>
      </div>
    </section>
  );
}

function AgentRow({
  agent,
  team,
  providers,
  fallbackProvider,
  expanded,
  onToggle,
  onOpen,
  onChange,
  onRemove,
}: {
  agent: ResolvedAgent;
  team: Team;
  providers: ProviderOption[];
  fallbackProvider: string;
  expanded: boolean;
  onToggle: () => void;
  /** Abre o prompt, o provedor e o modelo numa aba. */
  onOpen?: () => void;
  onChange: (fn: (a: TeamAgent) => TeamAgent) => void;
  onRemove: () => void;
}) {
  const { modelLabel } = useSettings();
  const run = effectiveRun(agent, team, fallbackProvider);
  const providerLabel = providers.find((p) => p.id === run.provider)?.label ?? run.provider;
  const inherited = agent.provider === null && agent.model === null;
  const changed = agent.builtin && (agent.prompt !== null || !inherited);
  const on = agent.enabled !== false;
  const name = agent.name || "Sem nome";

  return (
    <li className={`provider team-agent${expanded ? " is-open" : ""}${on ? "" : " is-off"}`}>
      <div className="team-row">
        <button
          className="icon-btn"
          aria-expanded={expanded}
          aria-label={`Opções de ${name}`}
          title="Opções"
          onClick={onToggle}
        >
          <ChevronRight size={14} className="chev" />
        </button>
        <button className="provider-row" disabled={!onOpen} title={onOpen ? `Abrir ${name}` : undefined} onClick={onOpen}>
          <span className="provider-name">{name}</span>
          {!agent.builtin && <span className="tag">criado por você</span>}
          {changed && <span className="team-dot" title="Alterado" aria-label="Alterado" />}
          <span className="provider-state team-run" title={inherited ? "Usa o padrão do time" : undefined}>
            {providerLabel}
            {run.model ? ` · ${modelLabel(run.provider, run.model)}` : ""}
            {inherited ? " · padrão" : ""}
          </span>
        </button>
        <button
          className="team-spawn"
          aria-pressed={!!agent.spawn}
          aria-label={
            agent.spawn ? `Instâncias em paralelo de ${name} ligadas: até ${agent.maxInstances} instâncias` : `Ligar instâncias em paralelo de ${name}`
          }
          title={
            agent.spawn
              ? `Em paralelo: o Orquestrador pode rodar até ${agent.maxInstances} instâncias de ${name} ao mesmo tempo`
              : `${name} roda com uma instância só`
          }
          onClick={() => onChange((a) => ({ ...a, spawn: !a.spawn }))}
        >
          <Layers size={12} />
          {agent.spawn ? `×${agent.maxInstances}` : "×1"}
        </button>
        <button
          className="switch"
          role="switch"
          aria-checked={on}
          aria-label={on ? `Desativar ${name}` : `Ativar ${name}`}
          title={on ? "Desativar" : "Ativar"}
          onClick={() => onChange((a) => ({ ...a, enabled: !on }))}
        >
          <span className="switch-knob" />
        </button>
      </div>

      {expanded && (
        <div className="provider-body team-body">
          {agent.builtin ? (
            <p className="ext-desc team-desc">{agent.description}</p>
          ) : (
            <div className="config-default">
              <label>
                <span>Nome</span>
                <DraftInput
                  value={agent.name}
                  onCommit={(name) => onChange((a) => ({ ...a, name: name.trim() || a.name }))}
                />
              </label>
              <label>
                <span>Função</span>
                <DraftInput
                  value={agent.description}
                  placeholder="O que esse agente faz, em uma linha"
                  onCommit={(description) => onChange((a) => ({ ...a, description: description.trim() }))}
                />
              </label>
            </div>
          )}

          <div className="agent-prompt-head team-spawn-row">
            <div>
              <span className="provider-name">Instâncias em paralelo</span>
              <p className="ext-desc">
                {agent.spawn
                  ? `O Orquestrador pode rodar até ${agent.maxInstances} instâncias deste agente ao mesmo tempo.`
                  : "Desligado: este agente roda com uma instância só."}
              </p>
            </div>
            {agent.spawn && (
              <label className="flow-max">
                <span>Máximo</span>
                <NumberInput
                  value={agent.maxInstances ?? SPAWN_LIMITS.default}
                  min={SPAWN_LIMITS.min}
                  max={SPAWN_LIMITS.max}
                  label={`Máximo de instâncias de ${name}`}
                  onCommit={(n) => onChange((a) => ({ ...a, maxInstances: clampInstances(n) }))}
                />
              </label>
            )}
            <button
              className="switch"
              role="switch"
              aria-checked={!!agent.spawn}
              aria-label={agent.spawn ? `Desligar instâncias em paralelo de ${name}` : `Ligar instâncias em paralelo de ${name}`}
              onClick={() => onChange((a) => ({ ...a, spawn: !a.spawn }))}
            >
              <span className="switch-knob" />
            </button>
          </div>

          <div className="agent-prompt-foot">
            <span className="provider-note">
              {agent.builtin ? "Agente padrão do Terraforme." : "Agente criado por você."}
            </span>
            {agent.builtin ? (
              <button
                className="btn-ghost"
                disabled={!changed}
                onClick={() => onChange((a) => ({ ...a, prompt: null, provider: null, model: null }))}
              >
                <RotateCcw size={13} />
                Restaurar padrão
              </button>
            ) : (
              <button className="btn-ghost team-remove" onClick={onRemove}>
                <Trash2 size={13} />
                Excluir agente
              </button>
            )}
          </div>
        </div>
      )}
    </li>
  );
}

function TerraNote() {
  return (
    <p className="provider-note">
      Terra: a orquestração ainda vai ser definida. Por enquanto ele só fica escolhido aqui.
    </p>
  );
}

/** Campo que só grava ao sair dele ou com Enter. */
function DraftInput({
  value,
  placeholder,
  onCommit,
}: {
  value: string;
  placeholder?: string;
  onCommit: (v: string) => void;
}) {
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);
  const commit = () => draft !== value && onCommit(draft);
  return (
    <input
      value={draft}
      placeholder={placeholder}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => e.key === "Enter" && commit()}
    />
  );
}
