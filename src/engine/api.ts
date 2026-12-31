import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { RunOptions } from "../cli/types";

/** Estado do task-executor de um workspace (engine do backend). */
export interface TaskExecutorState {
  workspaceId: number;
  enabled: boolean;
  /** Chaves das tarefas que estão rodando agora (vale também com ele desligado). */
  running: string[];
  /** Por que ele parou de começar tarefas. */
  stoppedReason: string | null;
}

export const taskExecutor = {
  get: (workspaceId: number) => invoke<TaskExecutorState>("task_executor_get", { workspaceId }),
  /** O usuário abriu o workspace: começa ou retoma as tarefas dele. */
  open: (workspaceId: number) => invoke<TaskExecutorState>("task_executor_open", { workspaceId }),
  set: (workspaceId: number, enabled: boolean) =>
    invoke<TaskExecutorState>("task_executor_set", { workspaceId, enabled }),
  /** Começar, no to-do: a tarefa vai para o chat do Sandbox. */
  startInSandbox: (workspaceId: number, todoId: number, agent: string, options: RunOptions) =>
    invoke<string>("task_start_in_sandbox", { workspaceId, todoId, agent, options }),
  /** Assumir, no to-do: encerra o agente da tarefa e continua ela no chat do Sandbox. */
  takeOver: (workspaceId: number, todoId: number, agent: string, options: RunOptions) =>
    invoke<string>("task_take_over", { workspaceId, todoId, agent, options }),
};

export const onTaskExecutor = (cb: (s: TaskExecutorState) => void): Promise<UnlistenFn> =>
  listen<TaskExecutorState>("engine://task-executor", (e) => cb(e.payload));
