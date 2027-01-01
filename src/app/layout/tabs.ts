import { HELP_NORMAL } from "../chat/mode";

export type TabId = "chat" | "teams" | "update" | "usage" | "config";

export const TABS: { id: TabId; title: string }[] = [
  { id: "chat", title: "Chat" },
  { id: "teams", title: "Teams" },
  { id: "update", title: "Atualização" },
  { id: "usage", title: "Consumo" },
  { id: "config", title: "Configurações" },
];

export const HELP: Record<TabId, string> = {
  chat: HELP_NORMAL,
  teams: "i escrever · Tab trocar aba · Esc ir para Sair",
  update: "Tab trocar aba · Esc ir para Sair",
  usage: "clique num dia: horas · r atualizar · Tab trocar aba · Esc ir para Sair",
  config: "Tab trocar aba · Esc ir para Sair",
};

export const HELP_QUIT = "Enter sair · Tab/Esc voltar às abas";
export const HELP_CONFIRM = "←/→ escolher · Enter confirmar · Esc cancelar";
