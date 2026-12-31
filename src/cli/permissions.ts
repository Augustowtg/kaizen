/** Nome de cada modo de permissão na interface. */
export const MODE_LABEL: Record<string, string> = {
  acceptEdits: "aceitar edições",
  "accept-edits": "aceitar edições",
  plan: "só planejar",
  auto: "automático (aprova o que é seguro)",
  bypassPermissions: "sem restrições",
  yolo: "YoLo (executa sem perguntar)",
  default: "pedir permissão",
  ask: "só perguntar",
  force: "forçar (aplica sem perguntar)",
};

export const modeLabel = (m: string | null | undefined) => (m ? (MODE_LABEL[m] ?? m) : "");
