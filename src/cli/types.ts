export interface AgentInfo {
  id: string;
  label: string;
  installed: boolean;
  binaryPath: string | null;
  permissionModes: string[];
  defaultPermissionMode: string | null;
  efforts: string[];
}

/** Modelo oferecido pela CLI. Uma família pode ter várias versões. */
export interface Model {
  /** Valor mandado para a CLI. */
  id: string;
  /** Nome dado pela CLI; `null` = montado a partir do id. */
  name: string | null;
  /** Versão para a qual um apelido aponta agora (`opus` → `claude-opus-5-5`). */
  resolved: string | null;
  /** Esforços aceitos; `null` = os do provedor, vazio = não tem esse ajuste. */
  efforts: string[] | null;
}

export type AgentEvent =
  | { kind: "user"; text: string }
  /** O Divisor começou a analisar o pedido. */
  | { kind: "splitter"; model: string | null }
  | { kind: "session"; sessionId: string; model: string | null }
  | { kind: "text"; text: string }
  | { kind: "thinking"; text: string }
  | { kind: "tool_use"; id: string; name: string; input: unknown }
  | { kind: "tool_result"; toolUseId: string; content: string; isError: boolean }
  | {
      kind: "result";
      isError: boolean;
      durationMs: number | null;
      costUsd: number | null;
      /** Ações que o modo de permissão bloqueou neste turno. */
      denied?: { tool: string; detail: string }[];
    }
  | { kind: "error"; message: string }
  | {
      kind: "task";
      action: "created" | "resumed" | "completed" | "error";
      key: string;
      name: string;
      commit: string | null;
      message: string | null;
    }
  | {
      kind: "question";
      questionId: string;
      /** "confirm" = aceitar ou não; "choice" = opções. */
      mode: "confirm" | "choice";
      question: string;
      detail: string | null;
      options: QuestionOption[];
      /** Dá para marcar mais de uma opção. */
      multiple: boolean;
      /** Rótulo da opção com campo livre; `null` = sem campo livre. */
      other: string | null;
    }
  /** A tarefa passou desta execução para a conversa do Sandbox. */
  | { kind: "taken" }
  | { kind: "exit"; code: number | null };

export interface QuestionOption {
  label: string;
  description: string | null;
  recommended: boolean;
}

export interface AgentMessage {
  id: number;
  workspaceId: number;
  agent: string;
  runId: string;
  /** Tarefa do executor; `null` = conversa do Sandbox. */
  taskKey: string | null;
  /** Subagente que gerou o evento (id do tool_use que o spawnou); `null` = agente principal. */
  parentId: string | null;
  event: AgentEvent;
  createdAt: string;
}

export interface RunOptions {
  permissionMode?: string;
  model?: string;
  effort?: string;
  /** Instruções do Terra mandadas junto do prompt (não aparecem no histórico). */
  instructions?: string;
  /** Passa o pedido pelo Divisor antes do agente. Ausente = direto para o agente. */
  splitter?: { agent: string; model?: string; effort?: string; prompt: string };
}
