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
}

export interface Settings {
  defaultProvider: string | null;
  defaultModel: string | null;
  providers: Record<string, ProviderSettings>;
  layout: Layout;
}

/** Larguras dos painéis arrastáveis, em px. `null` = padrão. */
export interface Layout {
  sidebarWidth: number | null;
  todoWidth: number | null;
}
