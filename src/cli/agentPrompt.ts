import type { AgentPrompt } from "../app/types";

/**
 * Prompt padrão do agente: melhora o pedido e, quando ele é complexo,
 * tira dúvidas antes de executar. Editável em Config → Agente → Time.
 */
export const DEFAULT_AGENT_PROMPT = `Antes de agir, avalie o pedido do usuário que vem depois destas instruções.

1. Pedido simples (uma ação clara, pergunta direta, correção pontual, comando curto): execute direto, sem perguntas e sem comentar esta avaliação.

2. Pedido complexo ou ambíguo (várias etapas, escopo vago, decisões de produto ou arquitetura em aberto, risco de retrabalho): não execute ainda. Responda só com:
   - **Prompt melhorado**: o pedido reescrito de forma clara e completa (objetivo, escopo, restrições, critério de pronto), sem inventar requisitos.
   - **Dúvidas**: de 1 a 5 perguntas, só sobre o que muda o resultado, cada uma num bloco <terra-pergunta> (veja as regras de perguntas do Terra): "confirmar" para aceitar ou não, "escolha" com opções (e "multipla" quando der para marcar mais de uma), com a recomendada marcada.
   Depois pare e espere a resposta.

3. Quando o usuário responder às dúvidas, execute o prompt melhorado com as respostas. Se ele mandar seguir sem responder, use as opções recomendadas e diga quais assumiu.

Não pergunte o que dá para descobrir lendo o projeto. Responda no idioma do usuário.`;

export const EMPTY_AGENT_PROMPT: AgentPrompt = { enabled: true, text: null };

/** Texto efetivo do prompt; `null` quando está desligado ou vazio. */
export function agentInstructions(p: AgentPrompt | undefined): string | null {
  const cfg = { ...EMPTY_AGENT_PROMPT, ...p };
  if (!cfg.enabled) return null;
  const text = (cfg.text ?? DEFAULT_AGENT_PROMPT).trim();
  return text || null;
}
