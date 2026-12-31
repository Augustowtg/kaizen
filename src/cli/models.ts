import type { Model } from "./types";

/**
 * Nome de exibição dos modelos: começa com maiúscula, termina com a versão
 * e, quando se sabe, traz o custo (ex.: "Opus 5.5 · 2x", "DeepSeek Flash 4.1 · Free").
 * O valor guardado e mandado para a CLI continua sendo o id original.
 */

export interface ModelInfo {
  id: string;
  /** Provedor dentro da CLI (OpenCode: `lmstudio/...` → "LM Studio") ou família (Claude: "Opus"). */
  group: string | null;
  /** Nome com a versão no fim. */
  name: string;
  /** Tamanho, variante e custo, mostrados depois do nome. */
  meta: string[];
  /** Texto completo para o select: nome · meta. */
  label: string;
  /** Apelido que acompanha a versão Default da família na CLI. */
  alias: boolean;
  /** Esforços do modelo; `null` = os do provedor. */
  efforts: string[] | null;
}

export interface ModelGroup {
  /** `null` = modelos sem provedor (fora de grupo). */
  label: string | null;
  models: ModelInfo[];
}

/** Custo por versão, relativo ao Sonnet 5.5 (preço por token da API). Versão fora daqui aparece sem custo. */
const COST: Record<string, string> = {
  "claude-fable-5-2": "4x",
  "claude-opus-5-5": "2x",
  "claude-sonnet-5-5": "1x",
  "claude-haiku-5-5": "0,05x",
};

/** Provedores conhecidos dentro do OpenCode. Os demais só ganham a inicial maiúscula. */
const GROUP_LABEL: Record<string, string> = {
  lmstudio: "LM Studio",
  opencode: "OpenCode",
  ollama: "Ollama",
  anthropic: "Anthropic",
  openai: "OpenAI",
  google: "Google",
  "google-vertex": "Google Vertex",
  openrouter: "OpenRouter",
  "github-copilot": "GitHub Copilot",
  groq: "Groq",
  mistral: "Mistral",
  deepseek: "DeepSeek",
  xai: "xAI",
  azure: "Azure",
  "amazon-bedrock": "Amazon Bedrock",
};

/** Palavras com grafia própria. */
const WORDS: Record<string, string> = {
  gpt: "GPT",
  oss: "OSS",
  vl: "VL",
  ai: "AI",
  llm: "LLM",
  glm: "GLM",
  deepseek: "DeepSeek",
  openai: "OpenAI",
  mimo: "MiMo",
  xai: "xAI",
  o: "O",
};

const capital = (w: string) => WORDS[w.toLowerCase()] ?? w.charAt(0).toUpperCase() + w.slice(1);

/** Separa o provedor do OpenCode (`lmstudio/qwen/qwen3-4b` → `lmstudio`). */
function splitGroup(provider: string, id: string): { group: string | null; rest: string } {
  const at = id.indexOf("/");
  if (provider !== "opencode" || at < 0) return { group: null, rest: id };
  const key = id.slice(0, at);
  return { group: GROUP_LABEL[key.toLowerCase()] ?? capital(key), rest: id.slice(at + 1) };
}

/** Modelo que só se conhece pelo id (digitado à mão ou salvo antes de a lista carregar). */
export const bareModel = (id: string): Model => ({ id, name: null, resolved: null, efforts: null });

export function modelInfo(provider: string, model: Model): ModelInfo {
  const { id } = model;
  const { group, rest } = splitGroup(provider, id);
  const [base, variant] = rest.split("#");
  // O nome vem do último pedaço do caminho (`qwen/qwen3-4b` → `qwen3-4b`).
  const path = base.split("/").pop() ?? base;
  // No Claude Code todo modelo é Claude: o prefixo só repete.
  const last = provider === "claude" ? path.replace(/^claude-(?=.)/i, "") : path;
  const known = COST[model.resolved ?? path];

  const build = (name: string, meta: (string | null | undefined)[]): ModelInfo => {
    const shown = meta.filter(Boolean) as string[];
    return {
      id,
      // No Claude Code as versões ficam embaixo da família ("Opus 5.6" → "Opus").
      group: provider === "claude" ? name.replace(/[\s(]*[\d(].*$/, "") || name : group,
      name,
      meta: shown,
      label: [name, ...shown].join(" · "),
      alias: !!model.resolved,
      efforts: model.efforts,
    };
  };

  if (model.name) return build(model.name, [variant, known]);

  const words: string[] = [];
  const versions: string[] = [];
  const sizes: string[] = [];
  let cost: string | null = null;
  // `claude-sonnet-4-5`: números curtos em sequência são uma versão só ("4.5").
  let prevShort = false;

  for (const t of last.split(/[-_:\s]+/).filter(Boolean)) {
    const low = t.toLowerCase();
    const short = /^\d{1,2}$/.test(low);
    let m: RegExpMatchArray | null;
    // Data de lançamento no fim do id (`claude-haiku-4-5-20251001`) não faz parte da versão.
    if (/^20\d{6}$/.test(low)) continue;
    if (short && prevShort) versions[versions.length - 1] += `.${low}`;
    else if (low === "free") cost = "Free";
    else if (/^v?\d+(\.\d+)*$/.test(low)) versions.push(low.replace(/^v/, ""));
    else if (/^a?\d+(\.\d+)?[bmk]$/.test(low)) sizes.push(t.toUpperCase());
    else if ((m = low.match(/^([a-z]{2,})(\d+(?:\.\d+)*)$/))) {
      // `qwen3` → "Qwen" + versão 3
      words.push(capital(m[1]));
      versions.push(m[2]);
    } else words.push(capital(t));
    prevShort = short;
  }

  const name = [...words, ...versions].join(" ") || last;
  return build(name, [sizes.join(" "), variant, cost ?? known]);
}

/** Nome de exibição de um modelo conhecido só pelo id; vazio quando não há modelo. */
export function modelLabel(provider: string, id: string | null | undefined): string {
  return id ? modelInfo(provider, bareModel(id)).label : "";
}

/** Compara versões da mais nova para a mais antiga ("5.10" antes de "5.6"). */
function newestFirst(a: ModelInfo, b: ModelInfo): number {
  const parts = (m: ModelInfo) => (m.name.match(/\d+(\.\d+)*/)?.[0] ?? "").split(".").map(Number);
  const [x, y] = [parts(a), parts(b)];
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    const d = (y[i] ?? 0) - (x[i] ?? 0);
    if (d) return d;
  }
  return 0;
}

/**
 * Agrupa por provedor (OpenCode) ou por família (Claude Code), na ordem em que a CLI listou.
 * Dentro de uma família, a versão mais nova vem primeiro.
 */
export function groupModels(provider: string, models: Model[]): ModelGroup[] {
  const groups: ModelGroup[] = [];
  for (const m of models) {
    const info = modelInfo(provider, m);
    let g = groups.find((x) => x.label === info.group);
    if (!g) groups.push((g = { label: info.group, models: [] }));
    g.models.push(info);
  }
  if (provider === "claude") groups.forEach((g) => g.models.sort(newestFirst));
  return groups;
}
