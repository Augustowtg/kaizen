/** Rótulos do terraforme para o modo de permissão. */
const TERRA: Record<string, string> = {
  auto: "Agente",
  agente: "Agente",
  yolo: "Yolo",
  bypassPermissions: "Yolo",
  manual: "Manual",
  default: "Manual",
  acceptEdits: "Accept Edits",
  "accept-edits": "Accept Edits",
  accept_edits: "Accept Edits",
  plan: "Plan Mode",
};

export function terraMode(mode: string | null | undefined): string {
  if (!mode) return "Agente";
  return TERRA[mode] ?? mode;
}

export const HELP_NORMAL = "i escrever · Shift+Tab modo · PgUp/PgDn rolar · Tab trocar aba · Esc ir para Sair";
export const HELP_INSERT = "Enter enviar · Shift+Enter nova linha · Esc parar · @ arquivo · / comando";
export const HELP_RUNNING = "Esc interromper · i escrever · Shift+Tab modo · PgUp/PgDn rolar";
