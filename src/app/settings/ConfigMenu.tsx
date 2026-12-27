import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { ChevronRight, Plus, RefreshCw, X } from "lucide-react";
import { patchProvider, useSettings } from "./SettingsContext";
import type { AgentInfo } from "../../cli/types";

/** Configurações em modal no centro da tela: provedor/modelo padrão e esforço por modelo. */
export function ConfigMenu({ onClose }: { onClose: () => void }) {
  const { settings, agents, update, models, loadModels } = useSettings();
  const [open, setOpen] = useState<string | null>(null);
  const panel = useRef<HTMLDivElement>(null);

  const defaultProvider = settings.defaultProvider ?? agents[0]?.id ?? "";
  const defaultList = models(defaultProvider);

  useEffect(() => {
    if (defaultProvider) loadModels(defaultProvider);
  }, [defaultProvider, loadModels]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    panel.current?.focus();
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const toggle = (id: string) => {
    setOpen((cur) => (cur === id ? null : id));
    loadModels(id);
  };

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

        <section className="config-section">
          <h3>Padrão</h3>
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
                <option value="">padrão da CLI</option>
                {settings.defaultModel && !defaultList.models.includes(settings.defaultModel) && (
                  <option value={settings.defaultModel}>{settings.defaultModel}</option>
                )}
                {defaultList.models.map((m) => (
                  <option key={m} value={m}>
                    {m}
                  </option>
                ))}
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
      </div>
    </div>,
    document.body,
  );
}

function ProviderRow({ agent, expanded, onToggle }: { agent: AgentInfo; expanded: boolean; onToggle: () => void }) {
  const { settings, update, provider, models, loadModels } = useSettings();
  const [filter, setFilter] = useState("");
  const [custom, setCustom] = useState("");
  const list = models(agent.id);
  const cfg = provider(agent.id);
  const isDefault = (settings.defaultProvider ?? "") === agent.id;
  const shown = list.models.filter((m) => m.toLowerCase().includes(filter.trim().toLowerCase()));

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
            {shown.map((m) => (
              <li key={m}>
                <span className="model-name" title={m}>
                  {m}
                </span>
                {agent.efforts.length > 0 ? (
                  <select
                    aria-label={`Esforço de ${m}`}
                    value={cfg.effort[m] ?? ""}
                    onChange={(e) => setEffort(m, e.target.value)}
                  >
                    <option value="">padrão</option>
                    {agent.efforts.map((lvl) => (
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
            ))}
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
