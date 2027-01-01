import { createContext, useCallback, useContext, useEffect, useRef, useState } from "react";
import { settings as api } from "../api";
import { agents as agentApi } from "../../cli/api";
import { bareModel, modelInfo } from "../../cli/models";
import type { AgentInfo, Model } from "../../cli/types";
import type { ProviderSettings, Settings } from "../types";
import { errorText } from "../../shared/format";

export interface ModelList {
  status: "loading" | "ready" | "error";
  models: Model[];
  error?: string;
}

interface Ctx {
  settings: Settings;
  loaded: boolean;
  agents: AgentInfo[];
  /** Aplica uma mudança e grava. */
  update: (fn: (s: Settings) => Settings) => void;
  provider: (id: string) => ProviderSettings;
  /** Modelos da CLI + os adicionados à mão. */
  models: (id: string) => ModelList;
  loadModels: (id: string, force?: boolean) => void;
  /** Esforço salvo, se o modelo ainda aceitar. */
  effortFor: (provider: string, model: string) => string | undefined;
  /** Nome de exibição, com a versão que a CLI informou. Vazio quando não há modelo. */
  modelLabel: (provider: string, model: string | null | undefined) => string;
}

const EMPTY: Settings = {
  defaultProvider: null,
  defaultModel: null,
  providers: {},
  layout: { sidebarWidth: null, todoWidth: null },
  context: { visible: true, autoCompact: false, limit: 200_000, compactAt: 75 },
  usage: { visible: true, totalVisible: true },
};
const EMPTY_PROVIDER: ProviderSettings = { effort: {}, customModels: [] };

const SettingsCtx = createContext<Ctx | null>(null);

export function SettingsProvider({ children }: { children: React.ReactNode }) {
  const [settings, setSettings] = useState<Settings>(EMPTY);
  const [loaded, setLoaded] = useState(false);
  const [agents, setAgents] = useState<AgentInfo[]>([]);
  const [fetched, setFetched] = useState<Record<string, ModelList>>({});
  const requested = useRef(new Set<string>());
  const current = useRef<Settings>(EMPTY);

  useEffect(() => {
    api
      .get()
      .then((s) => {
        current.current = s;
        setSettings(s);
      })
      .catch(() => {})
      .finally(() => setLoaded(true));
    agentApi.list().then(setAgents).catch(() => setAgents([]));
  }, []);

  const update = useCallback((fn: (s: Settings) => Settings) => {
    const next = fn(current.current);
    current.current = next;
    setSettings(next);
    api.save(next).catch((e) => console.error("terra: falha ao salvar configurações", errorText(e)));
  }, []);

  const provider = useCallback(
    (id: string): ProviderSettings => ({ ...EMPTY_PROVIDER, ...settings.providers[id] }),
    [settings],
  );

  const loadModels = useCallback((id: string, force = false) => {
    if (requested.current.has(id) && !force) return;
    requested.current.add(id);
    setFetched((cur) => ({ ...cur, [id]: { status: "loading", models: cur[id]?.models ?? [] } }));
    agentApi
      .models(id)
      .then((models) => setFetched((cur) => ({ ...cur, [id]: { status: "ready", models } })))
      .catch((e) => {
        // Falhou: a próxima abertura do provedor ou do select tenta de novo.
        requested.current.delete(id);
        // A lista que já tinha carregado continua valendo.
        setFetched((cur) => ({ ...cur, [id]: { status: "error", models: cur[id]?.models ?? [], error: errorText(e) } }));
      });
  }, []);

  const models = useCallback(
    (id: string): ModelList => {
      const base = fetched[id] ?? { status: "loading" as const, models: [] };
      const custom = settings.providers[id]?.customModels ?? [];
      const listed = new Set(base.models.map((m) => m.id));
      return { ...base, models: [...base.models, ...custom.filter((m) => !listed.has(m)).map(bareModel)] };
    },
    [fetched, settings],
  );

  const effortFor = useCallback(
    (p: string, model: string) => {
      const effort = (model && settings.providers[p]?.effort[model]) || undefined;
      const accepted = fetched[p]?.models.find((m) => m.id === model)?.efforts;
      return effort && accepted && !accepted.includes(effort) ? undefined : effort;
    },
    [fetched, settings],
  );

  const modelLabel = useCallback(
    (p: string, model: string | null | undefined) =>
      model ? modelInfo(p, fetched[p]?.models.find((m) => m.id === model) ?? bareModel(model)).label : "",
    [fetched],
  );

  // O input e a sidebar mostram a versão do modelo padrão: ela vem da lista da CLI.
  const { defaultProvider, defaultModel } = settings;
  useEffect(() => {
    if (defaultProvider && defaultModel) loadModels(defaultProvider);
  }, [defaultProvider, defaultModel, loadModels]);

  return (
    <SettingsCtx.Provider value={{ settings, loaded, agents, update, provider, models, loadModels, effortFor, modelLabel }}>
      {children}
    </SettingsCtx.Provider>
  );
}

export function useSettings(): Ctx {
  const ctx = useContext(SettingsCtx);
  if (!ctx) throw new Error("useSettings fora do SettingsProvider");
  return ctx;
}

/** Atualiza só um provedor. */
export function patchProvider(s: Settings, id: string, fn: (p: ProviderSettings) => ProviderSettings): Settings {
  const cur = { ...EMPTY_PROVIDER, ...s.providers[id] };
  return { ...s, providers: { ...s.providers, [id]: fn(cur) } };
}
