import { useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { patchProvider, useSettings } from "./SettingsContext";
import { PluginsPane, SkillsPane } from "./ExtensionsPane";
import { EditorExtensionsPane } from "./EditorExtensionsPane";
import { TasksPane } from "./TasksPane";
import { TeamPane } from "./TeamPane";
import { ModelOptions } from "../../cli/ModelOptions";
import { MODE_LABEL } from "../../cli/permissions";
import { teams, type TeamBot } from "../teams/api";
import { DEFAULT_CONTEXT, DEFAULT_USAGE } from "../chat/meters";
import type { Workspace } from "../types";

const LIMITS = [50_000, 100_000, 150_000, 200_000, 250_000, 300_000, 400_000, 500_000, 750_000, 1_000_000];
const COMPACT = [50, 55, 60, 65, 70, 75, 80, 85, 90, 95];
const MEMORY = [2, 4, 8, 16, 32];

/** Configurações no desenho do terraforme, com os campos que o Kaizen ainda usa. */
export function ConfigView({ workspace }: { workspace: Workspace }) {
  const { settings, agents, update, models, loadModels, provider, modelLabel } = useSettings();
  const context = { ...DEFAULT_CONTEXT, ...settings.context };
  const usage = { ...DEFAULT_USAGE, ...settings.usage };
  const defaultProvider = settings.defaultProvider ?? agents[0]?.id ?? "";
  const defaultAgent = agents.find((a) => a.id === defaultProvider);
  const defaultList = models(defaultProvider);
  const chosenMode = provider(defaultProvider).permissionMode ?? "";
  const [login, setLogin] = useState("");
  const [bots, setBots] = useState<TeamBot[]>([]);
  const [botId, setBotId] = useState("diretor");
  const bot = bots.find((b) => b.id === botId) ?? bots[0];

  useEffect(() => {
    if (defaultProvider) loadModels(defaultProvider);
  }, [defaultProvider, loadModels]);

  useEffect(() => {
    invoke<{ provider: string; loggedIn: boolean | null; detail: string }[]>("login_status")
      .then((rows) => {
        const row = rows.find((r) => r.provider === defaultProvider);
        setLogin(row ? `${row.detail}${row.loggedIn === false ? " · use /login" : ""}` : "sem informação");
      })
      .catch(() => setLogin("fora do app"));
  }, [defaultProvider]);

  useEffect(() => {
    teams.bots().then((list) => {
      setBots(list);
      if (list[0] && !list.some((b) => b.id === botId)) setBotId(list[0].id);
      list.forEach((b) => b.provider && loadModels(b.provider));
    }).catch(() => setBots([]));
  }, [loadModels, botId]);

  const saveBot = (patch: Partial<TeamBot> & { disabled?: boolean }) => {
    if (!bot) return;
    teams
      .save(bot.id, {
        provider: patch.provider !== undefined ? patch.provider : bot.provider,
        model: patch.model !== undefined ? patch.model : bot.model,
        disabled: patch.disabled !== undefined ? patch.disabled : bot.off,
      })
      .then(setBots)
      .catch(() => {});
  };

  const setMode = (m: string) =>
    update((s) => patchProvider({ ...s, defaultProvider }, defaultProvider, (p) => ({ ...p, permissionMode: m || null })));

  return (
    <div className="tf-config">
      <div className="tf-config-agent">
        <h2 className="tf-section">Agente</h2>
        <Row label="Provedor">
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
        </Row>
        <Row label="Conta">{login || "…"}</Row>
        <Row label="Nova conta">
          <button
            className="tf-chip"
            onClick={() => {
              invoke<string[]>("login_command", { agent: defaultProvider })
                .then((cmd) => setLogin(`Rode no terminal: ${cmd.join(" ")}`))
                .catch((e) => setLogin(String(e)));
            }}
          >
            Entrar
          </button>
        </Row>
        <Row label="Modo inicial">
          <select value={chosenMode} onChange={(e) => setMode(e.target.value)}>
            <option value="">
              Do provedor
              {defaultAgent?.defaultPermissionMode
                ? ` (${MODE_LABEL[defaultAgent.defaultPermissionMode] ?? defaultAgent.defaultPermissionMode})`
                : ""}
            </option>
            {(defaultAgent?.permissionModes ?? []).map((m) => (
              <option key={m} value={m}>
                {MODE_LABEL[m] ?? m}
              </option>
            ))}
          </select>
        </Row>
        <Row label="Modelo">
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
        </Row>
        <Row label="Interface">Agente Kaizen</Row>
        <Row label="Memória">
          <select
            value={settings.memoryLimitMb == null ? "" : String(settings.memoryLimitMb)}
            onChange={(e) => update((s) => ({ ...s, memoryLimitMb: e.target.value === "" ? null : Number(e.target.value) }))}
          >
            <option value="">Automático (metade da RAM)</option>
            {MEMORY.map((gb) => (
              <option key={gb} value={gb * 1024}>
                Até {gb} GB
              </option>
            ))}
            <option value="0">Sem limite</option>
          </select>
        </Row>

        <h2 className="tf-section">Contexto</h2>
        <Row label="Display">
          <select
            value={context.visible ? "visible" : "hidden"}
            onChange={(e) => update((s) => ({ ...s, context: { ...context, visible: e.target.value === "visible" } }))}
          >
            <option value="visible">Visível</option>
            <option value="hidden">Oculto</option>
          </select>
        </Row>
        <Row label="Auto compactação">
          <select
            value={context.autoCompact ? "sim" : "nao"}
            onChange={(e) => update((s) => ({ ...s, context: { ...context, autoCompact: e.target.value === "sim" } }))}
          >
            <option value="nao">Não</option>
            <option value="sim">Sim</option>
          </select>
        </Row>
        <Row label="Limite de tokens">
          <select
            value={context.limit ?? ""}
            onChange={(e) =>
              update((s) => ({ ...s, context: { ...context, limit: e.target.value ? Number(e.target.value) : null } }))
            }
          >
            <option value="">Do modelo</option>
            {LIMITS.map((n) => (
              <option key={n} value={n}>
                {n / 1000}K
              </option>
            ))}
          </select>
        </Row>
        <Row label="Compactar em">
          <select
            value={context.compactAt}
            onChange={(e) => update((s) => ({ ...s, context: { ...context, compactAt: Number(e.target.value) } }))}
          >
            {COMPACT.map((n) => (
              <option key={n} value={n}>
                {n}%
              </option>
            ))}
          </select>
        </Row>

        <h2 className="tf-section">Consumo</h2>
        <Row label="Display">
          <select
            value={usage.visible ? "visible" : "hidden"}
            onChange={(e) => update((s) => ({ ...s, usage: { ...usage, visible: e.target.value === "visible" } }))}
          >
            <option value="visible">Visível</option>
            <option value="hidden">Oculto</option>
          </select>
        </Row>
        <Row label="Consumo geral">
          <select
            value={usage.totalVisible ? "visible" : "hidden"}
            onChange={(e) => update((s) => ({ ...s, usage: { ...usage, totalVisible: e.target.value === "visible" } }))}
          >
            <option value="visible">Visível</option>
            <option value="hidden">Oculto</option>
          </select>
        </Row>

        <h2 className="tf-section">Sub agentes</h2>
        <Row label="Provedor">
          <select
            value={settings.splitter?.provider ?? ""}
            onChange={(e) =>
              update((s) => ({
                ...s,
                splitter: { enabled: s.splitter?.enabled !== false, model: null, prompt: s.splitter?.prompt ?? null, provider: e.target.value || null },
              }))
            }
          >
            <option value="">Do input</option>
            {agents.map((a) => (
              <option key={a.id} value={a.id}>
                {a.label}
              </option>
            ))}
          </select>
        </Row>
        <Row label="Modelo">
          <select
            value={settings.splitter?.model ?? ""}
            onChange={(e) =>
              update((s) => ({
                ...s,
                splitter: {
                  enabled: s.splitter?.enabled !== false,
                  provider: s.splitter?.provider ?? null,
                  prompt: s.splitter?.prompt ?? null,
                  model: e.target.value || null,
                },
              }))
            }
          >
            <option value="">Padrão</option>
            {(settings.splitter?.provider ? models(settings.splitter.provider).models : defaultList.models).map((m) => (
              <option key={m.id} value={m.id}>
                {m.name ?? m.id}
              </option>
            ))}
          </select>
        </Row>

        <h2 className="tf-section">Teams</h2>
        <Row label="Bot">
          <select value={bot?.id ?? ""} onChange={(e) => setBotId(e.target.value)}>
            {bots.map((b) => (
              <option key={b.id} value={b.id}>
                {b.name}
              </option>
            ))}
          </select>
        </Row>
        <Row label="Ativo">
          <select value={bot?.off ? "nao" : "sim"} onChange={(e) => saveBot({ disabled: e.target.value === "nao" })}>
            <option value="sim">Sim</option>
            <option value="nao">Não</option>
          </select>
        </Row>
        <Row label="Provedor">
          <select
            value={bot?.provider ?? ""}
            onChange={(e) => {
              const provider = e.target.value || null;
              if (provider) loadModels(provider);
              saveBot({ provider, model: null });
            }}
          >
            <option value="">Do chat</option>
            {agents.map((a) => (
              <option key={a.id} value={a.id}>
                {a.label}
              </option>
            ))}
          </select>
        </Row>
        <Row label="Modelo">
          <select value={bot?.model ?? ""} onChange={(e) => saveBot({ model: e.target.value || null })}>
            <option value="">Do input</option>
            {bot?.provider && (
              <ModelOptions provider={bot.provider} models={models(bot.provider).models} error={models(bot.provider).error} />
            )}
          </select>
        </Row>

        <TasksPane workspace={workspace} />
        <TeamPane />
      </div>
      <div className="tf-config-ext">
        <h2 className="tf-section">Extensões</h2>
        <PluginsPane />
        <SkillsPane />
        <EditorExtensionsPane />
      </div>
    </div>
  );
}

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="tf-config-row">
      <span className="tf-label">{label}</span>
      <div>{children}</div>
    </div>
  );
}
