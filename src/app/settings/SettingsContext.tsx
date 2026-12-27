import { createContext, useCallback, useContext, useEffect, useRef, useState } from "react";
import { settings as api } from "../api";
import { agents as agentApi } from "../../cli/api";
import type { AgentInfo } from "../../cli/types";
import type { ProviderSettings, Settings } from "../types";
import { errorText } from "../../shared/format";

export interface ModelList {
  status: "loading" | "ready" | "error";
  models: string[];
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
  effortFor: (provider: string, model: string) => string | undefined;
}

const EMPTY: Settings = {
  defaultProvider: null,
  defaultModel: null,
  providers: {},
  layout: { sidebarWidth: null, todoWidth: null },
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
      .catch((e) => setFetched((cur) => ({ ...cur, [id]: { status: "error", models: [], error: errorText(e) } })));
  }, []);

  const models = useCallback(
    (id: string): ModelList => {
      const base = fetched[id] ?? { status: "loading" as const, models: [] };
      const custom = settings.providers[id]?.customModels ?? [];
      return { ...base, models: [...new Set([...base.models, ...custom])] };
    },
    [fetched, settings],
  );

  const effortFor = useCallback(
    (p: string, model: string) => (model ? settings.providers[p]?.effort[model] : undefined) || undefined,
    [settings],
  );

  return (
    <SettingsCtx.Provider value={{ settings, loaded, agents, update, provider, models, loadModels, effortFor }}>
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
