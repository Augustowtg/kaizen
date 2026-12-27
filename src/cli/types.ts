export interface AgentInfo {
  id: string;
  label: string;
  installed: boolean;
  binaryPath: string | null;
  permissionModes: string[];
  defaultPermissionMode: string | null;
  efforts: string[];
}

export type AgentEvent =
  | { kind: "user"; text: string }
  | { kind: "session"; sessionId: string; model: string | null }
  | { kind: "text"; text: string }
  | { kind: "thinking"; text: string }
  | { kind: "tool_use"; id: string; name: string; input: unknown }
  | { kind: "tool_result"; toolUseId: string; content: string; isError: boolean }
  | { kind: "result"; isError: boolean; durationMs: number | null; costUsd: number | null }
  | { kind: "error"; message: string }
  | { kind: "exit"; code: number | null };

export interface AgentMessage {
  id: number;
  workspaceId: number;
  agent: string;
  runId: string;
  event: AgentEvent;
  createdAt: string;
}

export interface RunOptions {
  permissionMode?: string;
  model?: string;
  effort?: string;
}
