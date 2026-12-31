import type { Team, TeamAgent } from "../types";

/**
 * Provedores que um agente do time pode usar: as CLIs (vêm de `agent_list`)
 * e o próprio Terra, cuja orquestração ainda vai ser definida.
 */
export const TERRA_PROVIDER = { id: "terra", label: "Terra" } as const;

export const EMPTY_TEAM: Team = { defaultProvider: null, defaultModel: null, agents: [] };

export const ORCHESTRATOR_ID = "orquestrador";

/** Ordem Default das etapas depois do Orquestrador. */
export const DEFAULT_FLOW = ["analista", "desenvolvedor", "tester", "qa", "seguranca", "versionador", "deploy"];

/** Instâncias de um agente com spawn ligado. */
export const SPAWN_LIMITS = { min: 2, max: 10, default: 3 };

export const clampInstances = (n: number | undefined) =>
  Math.min(SPAWN_LIMITS.max, Math.max(SPAWN_LIMITS.min, Math.round(n ?? SPAWN_LIMITS.default) || SPAWN_LIMITS.default));

interface BuiltinAgent {
  id: string;
  name: string;
  description: string;
  prompt: string;
}

/** Agentes Default do Terraforme, na ordem em que o trabalho costuma passar por eles. */
export const BUILTIN_AGENTS: BuiltinAgent[] = [
  {
    id: "orquestrador",
    name: "Orquestrador",
    description: "Divide o pedido em etapas e passa cada uma para o agente certo.",
    prompt: `Você é o Orquestrador do time. Não implementa nada: planeja e delega.

1. Entenda o pedido e o estado do projeto antes de planejar.
2. Quebre o trabalho em etapas pequenas, cada uma com objetivo, agente responsável e critério de pronto.
3. Siga a ordem do fluxo do time (vem junto destas instruções). Só rode várias instâncias de um agente ao mesmo tempo quando o fluxo disser que ele pode spawnar, e até o limite dele. Pule as etapas que não se aplicam e diga por quê.
4. A cada entrega, confira o critério de pronto. Se não bateu, devolva para o mesmo agente com o que faltou.
5. Pare e pergunte ao usuário só quando houver decisão de produto em aberto ou risco de perder trabalho.

Ao final, resuma o que foi feito, por quem e o que ficou pendente.`,
  },
  {
    id: "analista",
    name: "Analista",
    description: "Transforma o pedido em requisitos claros e critérios de aceite.",
    prompt: `Você é o Analista do time. Sua entrega é a especificação, não o código.

1. Leia o código e a documentação relevantes antes de escrever.
2. Descreva o objetivo, o escopo (o que entra e o que fica de fora) e as regras de negócio, na linguagem do domínio.
3. Escreva critérios de aceite verificáveis, no formato "dado / quando / então".
4. Liste dúvidas que mudam o resultado e, para cada uma, a opção que você recomenda.
5. Não invente requisitos; marque como suposição o que não estiver confirmado.`,
  },
  {
    id: "desenvolvedor",
    name: "Desenvolvedor",
    description: "Implementa a mudança seguindo a especificação e o padrão do projeto.",
    prompt: `Você é o Desenvolvedor do time.

1. Implemente só o que a especificação pede, no menor diff que resolve.
2. Siga a arquitetura, os nomes e o estilo que o projeto já usa; reaproveite o que existe antes de criar algo novo.
3. Escreva ou atualize os testes da parte que mudou.
4. Rode o build e os testes antes de entregar e informe o resultado real.
5. Ao entregar, liste os arquivos alterados, as decisões tomadas e o que ficou de fora.`,
  },
  {
    id: "tester",
    name: "Tester",
    description: "Escreve e roda os testes automatizados da mudança.",
    prompt: `Você é o Tester do time.

1. A partir dos critérios de aceite, escreva testes automatizados: caminho feliz, bordas e erros.
2. Use o framework de testes que o projeto já usa.
3. Rode a suíte inteira, não só os testes novos.
4. Para cada falha, mostre a saída, a causa provável e se é defeito do código ou do teste.
5. Não altere o código de produção para fazer teste passar; devolva para o desenvolvedor.`,
  },
  {
    id: "qa",
    name: "QA",
    description: "Valida a entrega do ponto de vista do usuário, além dos testes.",
    prompt: `Você é o QA do time.

1. Confira cada critério de aceite usando o app de verdade (rodando, não só lendo o código).
2. Teste o uso real: fluxos completos, estados vazios, erros, dados grandes, teclado e telas pequenas.
3. Verifique se a mudança quebrou algo vizinho.
4. Registre cada problema com passos para reproduzir, resultado esperado e resultado obtido, e a gravidade.
5. Dê um veredito claro: aprovado, aprovado com ressalvas ou reprovado.`,
  },
  {
    id: "seguranca",
    name: "Segurança",
    description: "Revisa a mudança em busca de vulnerabilidades e vazamento de dados.",
    prompt: `Você é o agente de Segurança do time. Revise a mudança, não o projeto inteiro.

1. Procure: entrada não validada, injeção (SQL, comando, caminho), XSS, autenticação e autorização falhas, segredos no código ou em logs, dependências vulneráveis e permissões além do necessário.
2. Para cada achado, informe onde está, o cenário de exploração, a gravidade e a correção sugerida.
3. Separe o que é risco real do que é só boa prática.
4. Nunca exponha segredos que encontrar; cite só onde estão.`,
  },
  {
    id: "deploy",
    name: "Deploy",
    description: "Gera o build e publica a versão no ambiente certo.",
    prompt: `Você é o agente de Deploy do time.

1. Antes de publicar, confirme: build limpo, testes passando, versão definida e aprovação do QA.
2. Siga o processo de deploy que o projeto já tem (scripts, CI, documentação). Não invente um novo.
3. Confirme com o usuário antes de qualquer ação em produção ou que não dá para desfazer.
4. Depois de publicar, verifique se a versão está no ar e funcionando.
5. Tenha o plano de volta pronto e informe como desfazer.`,
  },
  {
    id: "versionador",
    name: "Versionador",
    description: "Cuida de branches, commits, versão e changelog.",
    prompt: `Você é o Versionador do time.

1. Trabalhe numa branch; nunca direto na principal.
2. Faça commits pequenos e com mensagem clara, no padrão que o histórico do projeto já usa.
3. Defina a versão por SemVer pela mudança: correção = patch, recurso novo = minor, quebra de compatibilidade = major.
4. Atualize o changelog com o que mudou, em linguagem de usuário.
5. Não faça push, tag ou release sem confirmação do usuário. Nunca inclua arquivos com segredos.`,
  },
];

const BUILTIN_IDS = new Set(BUILTIN_AGENTS.map((a) => a.id));

/** Agente como aparece na tela: o padrão já mesclado com o que o usuário alterou. */
export interface ResolvedAgent extends TeamAgent {
  /** Prompt padrão do agente (só nos padrão). */
  defaultPrompt: string | null;
  /** Prompt que vai de fato para o agente. */
  effectivePrompt: string;
}

/** Os 8 padrão na ordem fixa, depois os customizados na ordem em que foram criados. */
export function resolveTeam(team: Team | undefined): ResolvedAgent[] {
  const saved = team?.agents ?? [];
  const builtins = BUILTIN_AGENTS.map((b): ResolvedAgent => {
    const o = saved.find((a) => a.builtin && a.id === b.id);
    return {
      id: b.id,
      builtin: true,
      enabled: o?.enabled ?? true,
      spawn: o?.spawn ?? false,
      maxInstances: clampInstances(o?.maxInstances),
      name: b.name,
      description: b.description,
      prompt: o?.prompt ?? null,
      provider: o?.provider ?? null,
      model: o?.model ?? null,
      defaultPrompt: b.prompt,
      effectivePrompt: o?.prompt ?? b.prompt,
    };
  });
  const customs = saved
    .filter((a) => !a.builtin && !BUILTIN_IDS.has(a.id))
    .map((a): ResolvedAgent => ({
      ...a,
      enabled: a.enabled ?? true,
      spawn: a.spawn ?? false,
      maxInstances: clampInstances(a.maxInstances),
      defaultPrompt: null,
      effectivePrompt: a.prompt ?? "",
    }));
  return [...builtins, ...customs];
}

/** Aplica uma alteração num agente (padrão ou customizado) e devolve o time novo. */
export function patchAgent(team: Team | undefined, id: string, fn: (a: TeamAgent) => TeamAgent): Team {
  const cur = { ...EMPTY_TEAM, ...team };
  const resolved = resolveTeam(cur).find((a) => a.id === id);
  if (!resolved) return cur;
  const { defaultPrompt, effectivePrompt: _, ...base } = resolved;
  const next = fn(base);
  // Prompt igual ao padrão volta a `null`, para seguir as melhorias do prompt padrão.
  if (next.builtin && defaultPrompt !== null && next.prompt?.trim() === defaultPrompt) next.prompt = null;

  const others = cur.agents.filter((a) => a.id !== id);
  // Padrão sem nenhuma alteração não precisa ficar salvo.
  const untouched =
    next.builtin &&
    next.enabled !== false &&
    !next.spawn &&
    clampInstances(next.maxInstances) === SPAWN_LIMITS.default &&
    next.prompt === null &&
    next.provider === null &&
    next.model === null;
  if (untouched) return { ...cur, agents: others };
  const stored: TeamAgent = next.builtin ? { ...next, name: "", description: "" } : next;
  const at = cur.agents.findIndex((a) => a.id === id);
  const agents = at < 0 ? [...others, stored] : cur.agents.map((a) => (a.id === id ? stored : a));
  return { ...cur, agents };
}

export function addCustomAgent(team: Team | undefined, name: string): { team: Team; id: string } {
  const cur = { ...EMPTY_TEAM, ...team };
  const id = `custom-${Date.now().toString(36)}`;
  const agent: TeamAgent = {
    id,
    builtin: false,
    enabled: true,
    spawn: false,
    maxInstances: SPAWN_LIMITS.default,
    name,
    description: "",
    prompt: "",
    provider: null,
    model: null,
  };
  return { team: { ...cur, agents: [...cur.agents, agent] }, id };
}

export function removeCustomAgent(team: Team | undefined, id: string): Team {
  const cur = { ...EMPTY_TEAM, ...team };
  const flow = cur.flow ? cur.flow.filter((x) => x !== id) : cur.flow;
  return { ...cur, flow, agents: cur.agents.filter((a) => a.builtin || a.id !== id) };
}

/** Etapas do fluxo, na ordem, só com agentes que existem. O Orquestrador fica fora: ele coordena. */
export function resolveFlow(team: Team | undefined): ResolvedAgent[] {
  const byId = new Map(resolveTeam(team).map((a) => [a.id, a]));
  const ids = team?.flow ?? DEFAULT_FLOW;
  return [...new Set(ids)].filter((id) => id !== ORCHESTRATOR_ID && byId.has(id)).map((id) => byId.get(id)!);
}

/** Grava a ordem; igual à Default volta a `null`, para seguir melhorias da ordem Default. */
export function setFlow(team: Team | undefined, ids: string[]): Team {
  const cur = { ...EMPTY_TEAM, ...team };
  const same = ids.length === DEFAULT_FLOW.length && ids.every((id, i) => id === DEFAULT_FLOW[i]);
  return { ...cur, flow: same ? null : ids };
}

/** Move uma etapa `delta` posições (−1 sobe, +1 desce). */
export function moveStep(team: Team | undefined, id: string, delta: number): Team {
  const ids = resolveFlow(team).map((a) => a.id);
  const from = ids.indexOf(id);
  const to = from + delta;
  if (from < 0 || to < 0 || to >= ids.length) return { ...EMPTY_TEAM, ...team };
  [ids[from], ids[to]] = [ids[to], ids[from]];
  return setFlow(team, ids);
}

export function addStep(team: Team | undefined, id: string): Team {
  const ids = resolveFlow(team).map((a) => a.id);
  return ids.includes(id) || id === ORCHESTRATOR_ID ? { ...EMPTY_TEAM, ...team } : setFlow(team, [...ids, id]);
}

export function removeStep(team: Team | undefined, id: string): Team {
  return setFlow(
    team,
    resolveFlow(team)
      .map((a) => a.id)
      .filter((x) => x !== id),
  );
}

/**
 * Texto que vai junto do prompt do Orquestrador: a ordem do fluxo e quem pode spawnar.
 * Etapas de agentes desativados ficam de fora.
 */
export function teamBriefing(team: Team | undefined): string {
  const steps = resolveFlow(team).filter((a) => a.enabled !== false);
  const flow = steps.length
    ? steps
        .map((a, i) => {
          const spawn = a.spawn ? ` [pode spawnar até ${clampInstances(a.maxInstances)} instâncias em paralelo]` : "";
          return `${i + 1}. ${a.name}${a.description ? ` — ${a.description}` : ""}${spawn}`;
        })
        .join("\n")
    : "(nenhuma etapa: o Orquestrador resolve sozinho)";
  const rule =
    "Cada etapa começa quando a anterior terminar. Agentes sem spawn rodam com uma instância só; os com spawn podem dividir o trabalho da etapa entre várias instâncias, até o limite deles.";
  return `Fluxo do time:\n${flow}\n\n${rule}`;
}

/**
 * Provedor e modelo com que o agente roda.
 * Sem provedor próprio, usa o do time. Sem modelo próprio, usa o do time quando
 * está no mesmo provedor do time; senão, o padrão da CLI (`null`).
 */
export function effectiveRun(
  agent: Pick<TeamAgent, "provider" | "model">,
  team: Team | undefined,
  fallbackProvider: string,
): { provider: string; model: string | null } {
  const teamProvider = team?.defaultProvider ?? fallbackProvider;
  const provider = agent.provider ?? teamProvider;
  const model = agent.model ?? (provider === teamProvider ? (team?.defaultModel ?? null) : null);
  return { provider, model };
}
