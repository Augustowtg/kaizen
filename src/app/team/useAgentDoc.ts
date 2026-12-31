import { useSettings } from "../settings/SettingsContext";
import type { ProviderOption } from "../settings/RunSelects";
import type { SplitterSettings } from "../types";
import { DEFAULT_AGENT_PROMPT, EMPTY_AGENT_PROMPT } from "../../cli/agentPrompt";
import { DEFAULT_SPLITTER_PROMPT, EMPTY_SPLITTER } from "../../cli/splitterPrompt";
import { TERRA_PROVIDER, patchAgent, resolveTeam } from "./agents";

/** Os dois agentes que preparam cada mensagem antes de ela ser executada. */
export const IMPROVER = { id: "melhorar", name: "Melhorar o pedido antes de executar" } as const;
export const SPLITTER = { id: "divisor", name: "Divisor" } as const;

export interface AgentRun {
  /** `null` = herda (veja `inheritProvider`). */
  provider: string | null;
  model: string | null;
  prompt: string;
}

/** Um agente como a aba dele edita, seja de onde for a configuração. */
export interface AgentDoc extends AgentRun {
  name: string;
  about: string;
  providers: ProviderOption[];
  /** Rótulo da opção de herdar o provedor. Ausente = precisa escolher um. */
  inheritProvider?: string;
  /** Provedor que vale de fato para a escolha feita. */
  providerFor: (provider: string | null) => string;
  /** Rótulo de "sem modelo próprio" para a escolha de provedor feita. */
  inheritModel: (provider: string | null) => string;
  /** `null` = agente criado pelo usuário, sem prompt padrão. */
  defaultPrompt: string | null;
  save: (run: AgentRun) => void;
}

const CLI_DEFAULT = "Padrão da CLI";

/** Prompt igual ao padrão fica `null`, para seguir as melhorias do padrão. */
const orDefault = (text: string, fallback: string) => (text.trim() === fallback ? null : text);

/** `null` = o agente não existe mais. */
export function useAgentDoc(id: string): AgentDoc | null {
  const { settings, agents, update, modelLabel } = useSettings();
  const main = agents.find((a) => a.id === settings.defaultProvider) ?? agents[0];
  const mainId = main?.id ?? "";

  if (id === IMPROVER.id) {
    return {
      name: IMPROVER.name,
      about:
        "Vai junto de cada mensagem e roda no próprio agente geral: o provedor e o modelo daqui são os padrões do input, os mesmos de Config → Provedor.",
      providers: agents,
      provider: mainId,
      model: settings.defaultModel,
      prompt: settings.agentPrompt?.text ?? DEFAULT_AGENT_PROMPT,
      defaultPrompt: DEFAULT_AGENT_PROMPT,
      providerFor: (p) => p ?? mainId,
      inheritModel: () => CLI_DEFAULT,
      save: (run) =>
        update((s) => ({
          ...s,
          defaultProvider: run.provider,
          defaultModel: run.model,
          agentPrompt: { ...EMPTY_AGENT_PROMPT, ...s.agentPrompt, text: orDefault(run.prompt, DEFAULT_AGENT_PROMPT) },
        })),
    };
  }

  if (id === SPLITTER.id) {
    const cfg: SplitterSettings = { ...EMPTY_SPLITTER, ...settings.splitter };
    const mainModel = main && settings.defaultModel ? modelLabel(main.id, settings.defaultModel) : "";
    return {
      name: SPLITTER.name,
      about:
        "Lê o projeto e separa cada pedido em tarefas, sem alterar arquivos. O formato das tarefas vai sempre junto, então editar o prompt não quebra o registro.",
      providers: agents,
      provider: cfg.provider,
      model: cfg.model,
      prompt: cfg.prompt ?? DEFAULT_SPLITTER_PROMPT,
      defaultPrompt: DEFAULT_SPLITTER_PROMPT,
      inheritProvider: `Padrão do input${main ? ` (${main.label})` : ""}`,
      providerFor: (p) => p ?? mainId,
      inheritModel: (p) => (p || !mainModel ? CLI_DEFAULT : `Padrão do input (${mainModel})`),
      save: (run) =>
        update((s) => ({
          ...s,
          splitter: {
            ...EMPTY_SPLITTER,
            ...s.splitter,
            // O modelo é deste provedor: fixa os dois, para trocar o do input não deixar um par inválido.
            provider: run.model ? (run.provider ?? mainId) : run.provider,
            model: run.model,
            prompt: orDefault(run.prompt, DEFAULT_SPLITTER_PROMPT),
          },
        })),
    };
  }

  const agent = resolveTeam(settings.team).find((a) => a.id === id);
  if (!agent) return null;
  const providers = [...agents, { ...TERRA_PROVIDER, installed: true }];
  const teamProvider = settings.team?.defaultProvider ?? (mainId || TERRA_PROVIDER.id);
  const teamModel = settings.team?.defaultModel;
  return {
    name: agent.name || "Sem nome",
    about: agent.description,
    providers,
    provider: agent.provider,
    model: agent.model,
    prompt: agent.effectivePrompt,
    defaultPrompt: agent.defaultPrompt,
    inheritProvider: `Padrão do time (${providers.find((p) => p.id === teamProvider)?.label ?? teamProvider})`,
    providerFor: (p) => p ?? teamProvider,
    inheritModel: (p) =>
      (p ?? teamProvider) === teamProvider
        ? `Padrão do time (${teamModel ? modelLabel(teamProvider, teamModel) : CLI_DEFAULT})`
        : CLI_DEFAULT,
    save: (run) => update((s) => ({ ...s, team: patchAgent(s.team, id, (a) => ({ ...a, ...run })) })),
  };
}
