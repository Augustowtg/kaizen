import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Blocks, Bot, ChevronRight, Coins, FileCode, Gauge, ListChecks, Plus, RefreshCw, ScrollText, Users, X } from "lucide-react";
import { PluginsPane, SkillsPane } from "./ExtensionsPane";
import { EditorExtensionsPane } from "./EditorExtensionsPane";
import { TasksPane } from "./TasksPane";
import { TokensPane } from "./TokensPane";
import { UsagePane } from "./UsagePane";
import { TeamPane } from "./TeamPane";
import { patchProvider, useSettings } from "./SettingsContext";
import type { AgentInfo } from "../../cli/types";
import { ModelOptions } from "../../cli/ModelOptions";
import { groupModels } from "../../cli/models";
import { MODE_LABEL } from "../../cli/permissions";
import type { Workspace } from "../types";
import { openAgent, openSkill } from "../workspace/openTab";

/** Tetos de memória oferecidos para o agente, em GB. */
const MEMORY_LIMITS_GB = [2, 4, 8, 16, 32];

/** Seções da sidebar do modal, por grupo. */
const GROUPS = [
  {
    label: "Geral",
    items: [
      { id: "tasks", label: "Tarefas", icon: ListChecks },
      { id: "usage", label: "Uso", icon: Gauge },
      { id: "tokens", label: "Tokens", icon: Coins },
    ],
  },
  {
    label: "Agente",
    items: [
      { id: "provider", label: "Provedor", icon: Bot },
      { id: "team", label: "Time", icon: Users },
    ],
  },
  {
    label: "Editor",
    items: [{ id: "editor", label: "Extensões do editor", icon: FileCode }],
  },
  {
    label: "Extensões",
    items: [
      { id: "plugins", label: "Plugins", icon: Blocks },
      { id: "skills", label: "Skills", icon: ScrollText },
    ],
  },
] as const;
export type Section = (typeof GROUPS)[number]["items"][number]["id"];

/** Configurações em modal no centro da tela, com uma sidebar de seções. Abre em `initial`. */
export function ConfigMenu({
  initial = "tasks",
  workspace,
  onClose,
}: {
  initial?: Section;
  workspace: Workspace | null;
  onClose: () => void;
}) {
  const [section, setSection] = useState<Section>(initial);
  const panel = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    panel.current?.focus();
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  return createPortal(
    <div
      className="modal-backdrop"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="config" ref={panel} role="dialog" aria-modal="true" aria-label="Configurações" tabIndex={-1}>
        <header className="config-head">
          <span>Configurações</span>
          <button className="icon-btn" title="Fechar (Esc)" onClick={onClose}>
            <X size={15} />
          </button>
        </header>

        <div className="config-layout">
          <nav className="config-nav" aria-label="Seções">
            {GROUPS.map((group) => (
              <div key={group.label} className="config-nav-group" role="group" aria-label={group.label}>
                <span className="config-nav-title" aria-hidden="true">
                  {group.label}
                </span>
                {group.items.map(({ id, label, icon: Icon }) => (
                  <button
                    key={id}
                    className="config-nav-item"
                    aria-current={section === id ? "page" : undefined}
                    onClick={() => setSection(id)}
                  >
                    <Icon size={15} />
                    <span>{label}</span>
                  </button>
                ))}
              </div>
            ))}
          </nav>
          <div className="config-pane">
            {section === "tasks" && <TasksPane workspace={workspace} />}
            {section === "usage" && <UsagePane />}
            {section === "tokens" && <TokensPane workspace={workspace} />}
            {section === "provider" && <ProviderPane />}
            {section === "team" && (
              <TeamPane
                onOpen={
                  workspace
                    ? (id) => {
                        openAgent(id);
                        onClose();
                      }
                    : undefined
                }
              />
            )}
            {section === "editor" && <EditorExtensionsPane />}
            {section === "plugins" && <PluginsPane />}
            {section === "skills" && (
              <SkillsPane
                onOpen={
                  workspace
                    ? (dir) => {
                        openSkill(dir);
                        onClose();
                      }
                    : undefined
                }
              />
            )}
          </div>
        </div>
      </div>
    </div>,
    document.body,
  );
}

/** Provedor, modelo e permissões usados pelo input, e os modelos de cada provedor. */
function ProviderPane() {
  const { settings, agents, update, models, loadModels, provider, modelLabel } = useSettings();
  const [open, setOpen] = useState<string | null>(null);

  const defaultProvider = settings.defaultProvider ?? agents[0]?.id ?? "";
  const defaultAgent = agents.find((a) => a.id === defaultProvider);
  const defaultList = models(defaultProvider);
  const chosenMode = provider(defaultProvider).permissionMode ?? "";

  useEffect(() => {
    if (defaultProvider) loadModels(defaultProvider);
  }, [defaultProvider, loadModels]);

  const toggle = (id: string) => {
    setOpen((cur) => (cur === id ? null : id));
    loadModels(id);
  };

  const setMode = (m: string) =>
    update((s) =>
      patchProvider({ ...s, defaultProvider }, defaultProvider, (p) => ({ ...p, permissionMode: m || null })),
    );

  return (
    <>
      <section className="config-section">
        <h3>Padrão do input</h3>
        <div className="config-default">
          <label>
            <span>Provedor</span>
            <select
              value={defaultProvider}
              onChange={(e) => update((s) => ({ ...s, defaultProvider: e.target.value, defaultModel: null }))}
            >
              {agents.map((a) => (
                <option key={a.id} value={a.id}>
                  {a.label}
                  {a.installed ? "" : " (não instalado)"}
                </option>
              ))}
            </select>
          </label>
          <label>
            <span>Modelo</span>
            <select
              value={settings.defaultModel ?? ""}
              onChange={(e) => update((s) => ({ ...s, defaultProvider, defaultModel: e.target.value || null }))}
            >
              <option value="">Padrão da CLI</option>
              {settings.defaultModel && !defaultList.models.some((m) => m.id === settings.defaultModel) && (
                <option value={settings.defaultModel}>{modelLabel(defaultProvider, settings.defaultModel)}</option>
              )}
              <ModelOptions provider={defaultProvider} models={defaultList.models} error={defaultList.error} />
            </select>
          </label>
          {defaultAgent && defaultAgent.permissionModes.length > 0 && (
            <label>
              <span>Permissões</span>
              <select value={chosenMode} onChange={(e) => setMode(e.target.value)}>
                <option value="">
                  Padrão do provedor
                  {defaultAgent.defaultPermissionMode
                    ? ` (${MODE_LABEL[defaultAgent.defaultPermissionMode] ?? defaultAgent.defaultPermissionMode})`
                    : ""}
                </option>
                {defaultAgent.permissionModes.map((m) => (
                  <option key={m} value={m}>
                    {MODE_LABEL[m] ?? m}
                  </option>
                ))}
              </select>
            </label>
          )}
          <label title="Teto somado do agente e dos programas que ele abre. Quem passar disso é encerrado por falta de memória, em vez de travar o computador.">
            <span>Memória</span>
            <select
              aria-label="Limite de memória do agente"
              value={settings.memoryLimitMb == null ? "" : String(settings.memoryLimitMb)}
              onChange={(e) =>
                update((s) => ({ ...s, memoryLimitMb: e.target.value === "" ? null : Number(e.target.value) }))
              }
            >
              <option value="">Automático (metade da RAM)</option>
              {MEMORY_LIMITS_GB.map((gb) => (
                <option key={gb} value={gb * 1024}>
                  Até {gb} GB
                </option>
              ))}
              <option value="0">Sem limite</option>
            </select>
          </label>
        </div>
      </section>

      <section className="config-section config-providers">
        <h3>Provedores</h3>
        <ul>
          {agents.map((a) => (
            <ProviderRow key={a.id} agent={a} expanded={open === a.id} onToggle={() => toggle(a.id)} />
          ))}
        </ul>
      </section>
    </>
  );
}

function ProviderRow({ agent, expanded, onToggle }: { agent: AgentInfo; expanded: boolean; onToggle: () => void }) {
  const { settings, update, provider, models, loadModels } = useSettings();
  const [filter, setFilter] = useState("");
  const [custom, setCustom] = useState("");
  const list = models(agent.id);
  const cfg = provider(agent.id);
  const isDefault = (settings.defaultProvider ?? "") === agent.id;
  const q = filter.trim().toLowerCase();
  // Filtra pelo nome mostrado e pelo id; agrupa por provedor (OpenCode) ou família (Claude Code).
  const groups = groupModels(agent.id, list.models)
    .map((g) => ({ ...g, models: g.models.filter((m) => `${m.label} ${m.id}`.toLowerCase().includes(q)) }))
    .filter((g) => g.models.length > 0);

  const setEffort = (model: string, effort: string) =>
    update((s) =>
      patchProvider(s, agent.id, (p) => {
        const next = { ...p.effort };
        if (effort) next[model] = effort;
        else delete next[model];
        return { ...p, effort: next };
      }),
    );

  const addCustom = (e: React.FormEvent) => {
    e.preventDefault();
    const m = custom.trim();
    if (!m) return;
    update((s) => patchProvider(s, agent.id, (p) => ({ ...p, customModels: [...new Set([...p.customModels, m])] })));
    setCustom("");
  };

  const removeCustom = (m: string) =>
    update((s) =>
      patchProvider(s, agent.id, (p) => {
        const effort = { ...p.effort };
        delete effort[m];
        return { ...p, effort, customModels: p.customModels.filter((x) => x !== m) };
      }),
    );

  return (
    <li className={`provider${expanded ? " is-open" : ""}`}>
      <button className="provider-row" aria-expanded={expanded} onClick={onToggle}>
        <ChevronRight size={14} className="chev" />
        <span className="provider-name">{agent.label}</span>
        {isDefault && <span className="tag">padrão</span>}
        <span className={`provider-state${agent.installed ? "" : " is-missing"}`}>
          {agent.installed ? agent.id : "não instalado"}
        </span>
      </button>

      {expanded && (
        <div className="provider-body">
          {!agent.installed && (
            <p className="provider-note">
              <code>{agent.id}</code> não está no PATH. Dá para configurar mesmo assim.
            </p>
          )}

          {list.models.length > 8 && (
            <input
              className="provider-filter"
              placeholder={`Filtrar ${list.models.length} modelos`}
              value={filter}
              onChange={(e) => setFilter(e.target.value)}
            />
          )}

          <div className="model-list-head">
            <span>Modelo</span>
            <span>Esforço</span>
            <button
              className="icon-btn"
              title="Atualizar lista"
              disabled={list.status === "loading"}
              onClick={() => loadModels(agent.id, true)}
            >
              <RefreshCw size={12} className={list.status === "loading" ? "spin" : undefined} />
            </button>
          </div>

          {list.status === "loading" && list.models.length === 0 && (
            <p className="provider-note">Carregando modelos…</p>
          )}
          {list.status === "error" && <p className="provider-note is-error">{list.error}</p>}
          {list.status === "ready" && list.models.length === 0 && (
            <p className="provider-note">A CLI não listou modelos. Adicione um abaixo.</p>
          )}

          <ul className="model-list">
            {groups.flatMap((g) => [
              ...(g.label
                ? [
                    <li key={`g:${g.label}`} className="model-group">
                      {g.label}
                    </li>,
                  ]
                : []),
              ...g.models.map(({ id: m, label, alias, efforts }) => (
                <li key={m}>
                  <span className="model-name" title={m}>
                    {label}
                    {alias && (
                      <span className="tag" title="Acompanha a versão padrão da família na CLI">
                        padrão
                      </span>
                    )}
                  </span>
                  {(efforts ?? agent.efforts).length > 0 ? (
                    <select
                      aria-label={`Esforço de ${label}`}
                      value={cfg.effort[m] ?? ""}
                      onChange={(e) => setEffort(m, e.target.value)}
                    >
                      <option value="">Padrão</option>
                      {(efforts ?? agent.efforts).map((lvl) => (
                        <option key={lvl} value={lvl}>
                          {lvl}
                        </option>
                      ))}
                    </select>
                  ) : (
                    <span className="provider-note">—</span>
                  )}
                  {cfg.customModels.includes(m) ? (
                    <button className="icon-btn danger" title="Remover modelo" onClick={() => removeCustom(m)}>
                      <X size={12} />
                    </button>
                  ) : (
                    <span />
                  )}
                </li>
              )),
            ])}
          </ul>

          <form className="model-add" onSubmit={addCustom}>
            <input placeholder="Adicionar modelo" value={custom} onChange={(e) => setCustom(e.target.value)} />
            <button className="icon-btn" type="submit" title="Adicionar" disabled={!custom.trim()}>
              <Plus size={14} />
            </button>
          </form>
        </div>
      )}
    </li>
  );
}
