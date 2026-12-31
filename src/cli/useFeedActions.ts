import type { RunOptions } from "./types";
import { useRunOptions } from "./useRunOptions";

type Send = (agent: string, prompt: string, options: RunOptions) => Promise<void>;

/**
 * Ações do histórico que mandam uma nova mensagem: liberar o que foi bloqueado e responder perguntas.
 * `plain`: sem o prompt de melhorar o pedido nem o Divisor, como o executor manda as tarefas.
 */
export function useFeedActions(send: Send, plain = false) {
  const run = useRunOptions();
  const { agent } = run;
  const options = (mode?: string): RunOptions => {
    const o = run.options(mode);
    return plain ? { ...o, instructions: undefined, splitter: undefined } : o;
  };

  /** Liga o YoLo e pede ao agente para repetir o que o modo anterior bloqueou. */
  const unblock = async () => {
    if (!agent) return;
    run.setMode("yolo");
    await send(
      agent.id,
      "Liberei as permissões (modo YoLo). Tente de novo o que foi bloqueado.",
      // É a repetição do que já foi dividido: vai direto para o agente.
      { ...options("yolo"), splitter: undefined },
    ).catch(() => {});
  };

  /** Manda as respostas dos cartões de pergunta como a próxima mensagem. */
  const answer = async (text: string) => {
    if (agent?.installed) await send(agent.id, text, options());
  };

  return {
    onUnblock: agent?.permissionModes.includes("yolo") ? unblock : undefined,
    onAnswer: agent?.installed ? answer : undefined,
  };
}
