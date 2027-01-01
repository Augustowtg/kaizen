export interface Workspace {
  id: number;
  name: string;
  path: string;
  createdAt: string;
  lastOpenedAt: string | null;
}

export type TodoStatus = "backlog" | "in_progress" | "done";

export interface Todo {
  id: number;
  workspaceId: number;
  name: string;
  description: string;
  tag: string;
  status: TodoStatus;
  /** YYYY-MM-DD */
  date: string;
  createdAt: string;
  updatedAt: string;
  sessionId: number | null;
  /** Sessão (1, 2, 3…) a que a tarefa pertence agora. */
  sessionNumber: number | null;
  /** Chave curta usada pelo agente e no commit (`Terra-Tarefa: <chave>`). */
  key: string;
  /** O que foi feito, em bullets (registrado ao concluir). */
  summary: string[];
  /** Commit local ligado à tarefa concluída. */
  commitHash: string | null;
  /** "user" (criada no to-do) ou "agent" (registrada pelo agente). */
  origin: "user" | "agent";
}

/** Sessão de tarefas: dura uma conversa com o agente. */
export interface Session {
  id: number;
  workspaceId: number;
  number: number;
  startedAt: string;
}

export interface NewTodo {
  workspaceId: number;
  name: string;
  description: string;
  tag: string;
  status: TodoStatus;
  date: string;
}

export type TodoPatch = Partial<Pick<Todo, "name" | "description" | "tag" | "status" | "date">>;

export interface ProviderSettings {
  /** modelo -> nível de esforço */
  effort: Record<string, string>;
  customModels: string[];
  /** Modo de permissão ao rodar o agente. `null` = o Default do provedor. */
  permissionMode?: string | null;
}

export interface Settings {
  defaultProvider: string | null;
  defaultModel: string | null;
  providers: Record<string, ProviderSettings>;
  layout: Layout;
  /** Instruções enviadas junto de cada mensagem do input. */
  agentPrompt?: AgentPrompt;
  /** Divisor: separa cada pedido em tarefas antes do agente (Config → Agente → Time). */
  splitter?: SplitterSettings;
  /** Time de agentes (Config → Agente → Time). */
  team?: Team;
  /** Teto de memória do agente e dos programas que ele abre, em MB. `null` = metade da RAM, `0` = sem limite. */
  memoryLimitMb?: number | null;
  /** Quantas tasks o Executar sozinho roda ao mesmo tempo. `null` = uma. */
  maxTasks?: number | null;
  /** Bots da aba Teams. */
  teams?: Record<string, { provider: string | null; model: string | null; disabled: boolean | null }>;
  /** Barra de contexto do chat. Ausente = o padrão do terraforme (oculta). */
  context?: ContextSettings;
  /** Barra de consumo da sessão e o total. */
  usage?: UsageDisplay;
}

export interface ContextSettings {
  visible: boolean;
  autoCompact: boolean;
  limit: number | null;
  compactAt: number;
}

export interface UsageDisplay {
  visible: boolean;
  totalVisible: boolean;
}

/** Time de agentes: os Default do Terra e os criados pelo usuário. */
export interface Team {
  /** `false` = desativado: a mensagem vai direto para o agente geral. Ausente = ativo. */
  enabled?: boolean;
  /** Provedor dos agentes que não escolheram um. `null` = o provedor Default do input. */
  defaultProvider: string | null;
  /** Modelo dos agentes que não escolheram um. `null` = o Default da CLI. */
  defaultModel: string | null;
  /** Customizados e alterações nos Default. Default sem alteração não fica aqui. */
  agents: TeamAgent[];
  /** Ordem das etapas depois do Orquestrador (ids). `null`/ausente = a ordem Default. */
  flow?: string[] | null;
}

export interface TeamAgent {
  id: string;
  /** Agente Default do Terra: não pode ser excluído; nome e função são fixos. */
  builtin: boolean;
  /** `false` = desativado: fica fora do time, na seção Desativados. Ausente = ativo. */
  enabled?: boolean;
  name: string;
  /** Função do agente, em uma linha. */
  description: string;
  /** `null` = o prompt padrão do agente. */
  prompt: string | null;
  /** `null` = o provedor Default do time. */
  provider: string | null;
  /** `null` = o modelo Default do time. */
  model: string | null;
  /** O Orquestrador pode spawnar várias instâncias deste agente em paralelo. Ausente = não (uma só). */
  spawn?: boolean;
  /** Máximo de instâncias ao mesmo tempo quando `spawn`. Ausente = 3. */
  maxInstances?: number;
}

export interface SplitterSettings {
  /** `false` = o agente geral divide o pedido ele mesmo. Ausente = ativo. */
  enabled?: boolean;
  /** `null` = o provedor e o modelo padrão do input. */
  provider: string | null;
  /** `null` = o modelo padrão (o do input, ou o da CLI quando o provedor é outro). */
  model: string | null;
  /** `null` = o prompt padrão do Divisor. */
  prompt: string | null;
}

export interface AgentPrompt {
  enabled: boolean;
  /** `null` = usa o prompt padrão do Terra. */
  text: string | null;
}

/** Larguras dos painéis arrastáveis, em px. `null` = padrão. */
export interface Layout {
  sidebarWidth: number | null;
  todoWidth: number | null;
  /** Altura do terminal do modo código. */
  terminalHeight?: number | null;
  /** Sidebar da esquerda recolhida. */
  sidebarCollapsed?: boolean;
}

/** Extensão do Claude Code (hooks, MCP, plugins e skills na configuração do usuário). */
export interface Extension {
  id: string;
  label: string;
  description: string;
  url: string | null;
  origin: "default" | "user";
  kind: "skill" | "plugin" | "mcp" | "hook" | null;
  installed: boolean;
  enabled: boolean;
  canToggle: boolean;
  parts: string[];
  note: string | null;
  /** Pastas das skills dela (ativas e as guardadas pelo Terra). */
  skills: string[];
}

/** Um `.md` da pasta da skill, fora o SKILL.md. */
export interface SkillFile {
  /** Caminho relativo à pasta da skill, com `/`. */
  path: string;
  content: string;
}

/** Skill aberta no editor: frontmatter (name, description, version) e corpo do SKILL.md. */
export interface SkillDoc {
  dir: string;
  name: string;
  description: string;
  /** Vazio quando a skill não tem versão; salvar vazio tira o campo. */
  version: string;
  body: string;
  files: SkillFile[];
  /** Pasta da skill no disco. */
  location: string;
}
