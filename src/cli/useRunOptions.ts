import { patchProvider, useSettings } from "../app/settings/SettingsContext";
import { agentInstructions } from "./agentPrompt";
import { DEFAULT_SPLITTER_PROMPT, EMPTY_SPLITTER } from "./splitterPrompt";
import type { RunOptions } from "./types";

/** Provedor, modelo, esforço e permissão que o input usa (vêm de Config). */
export function useRunOptions() {
  const { settings, agents, effortFor, provider, update, modelLabel } = useSettings();
  const agent = agents.find((a) => a.id === settings.defaultProvider) ?? agents[0];
  const model = agent && agent.id === settings.defaultProvider ? (settings.defaultModel ?? "") : "";
  const effort = agent ? effortFor(agent.id, model) : undefined;
  const chosen = agent ? provider(agent.id).permissionMode : null;
  // Modo salvo que a CLI não aceita mais (ex.: "default") volta para o Default do provedor.
  const mode =
    agent && chosen && agent.permissionModes.includes(chosen) ? chosen : (agent?.defaultPermissionMode ?? undefined);

  // Sem provedor próprio, o Divisor usa o do input; com um, o modelo do input não serve para ele.
  // Com o time desativado, a mensagem vai direto: sem melhorar o pedido e sem dividir.
  const teamOn = settings.team?.enabled !== false;
  const cfg = { ...EMPTY_SPLITTER, ...settings.splitter };
  const splitAgent = cfg.provider ?? agent?.id;
  const splitModel = cfg.model ?? (cfg.provider ? "" : model);
  const splitter: RunOptions["splitter"] = teamOn && cfg.enabled && splitAgent
    ? {
        agent: splitAgent,
        model: splitModel || undefined,
        effort: effortFor(splitAgent, splitModel),
        prompt: cfg.prompt ?? DEFAULT_SPLITTER_PROMPT,
      }
    : undefined;

  const options = (modeOverride?: string): RunOptions => ({
    permissionMode: modeOverride ?? mode,
    model: model || undefined,
    effort,
    instructions: (teamOn && agentInstructions(settings.agentPrompt)) || undefined,
    splitter,
  });

  /** Troca o modo de permissão do provedor atual (vazio = Default do provedor). */
  const setMode = (m: string) => {
    if (!agent) return;
    update((s) =>
      patchProvider({ ...s, defaultProvider: agent.id }, agent.id, (p) => ({ ...p, permissionMode: m || null })),
    );
  };

  const modelName = agent ? modelLabel(agent.id, model) : "";

  return { agent, model, modelName, effort, mode, chosen, options, setMode };
}
