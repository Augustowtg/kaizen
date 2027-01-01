import { useEffect, useMemo, useRef } from "react";
import { modelLabel } from "./models";
import {
  AlertTriangle,
  CheckCircle2,
  ChevronRight,
  CircleStop,
  FileText,
  GitCommitHorizontal,
  ListPlus,
  Pencil,
  Search,
  ShieldAlert,
  Split,
  SquareTerminal,
  Wrench,
} from "lucide-react";
import type { AgentEvent, AgentMessage } from "./types";
import { QuestionCard, type QuestionEvent } from "./QuestionCard";
import { MarkdownBody } from "../app/chat/MarkdownBody";

type ToolResult = Extract<AgentEvent, { kind: "tool_result" }>;

interface Props {
  messages: AgentMessage[];
  running: boolean;
  loading: boolean;
  /** Libera as permissões e repete o que foi bloqueado no último turno. */
  onUnblock?: () => void;
  /** Manda ao agente as respostas das perguntas dele. */
  onAnswer?: (text: string) => Promise<void>;
  /** Pedido que o agente recebeu, mostrado antes do histórico (subagentes). */
  intro?: string;
  /** Texto do histórico vazio. Ausente = o convite para escrever no input. */
  empty?: string;
  /** Desenho do terraforme: caixas, markdown e linhas de ferramenta. */
  terra?: boolean;
}

interface QuestionGroup {
  questions: QuestionEvent[];
  /** Id da última pergunta do grupo. */
  lastId: number;
}

/** O que o agente está fazendo: histórico de mensagens, ferramentas e resultados. */
export function AgentFeed({ messages, running, loading, onUnblock, onAnswer, intro, empty, terra }: Props) {
  const scroller = useRef<HTMLDivElement>(null);
  const stick = useRef(true);

  const results = useMemo(() => {
    const map = new Map<string, ToolResult>();
    for (const m of messages) if (m.event.kind === "tool_result") map.set(m.event.toolUseId, m.event);
    return map;
  }, [messages]);

  // Só o último turno oferece liberar e repetir.
  const lastResultId = useMemo(() => {
    for (let i = messages.length - 1; i >= 0; i--) if (messages[i].event.kind === "result") return messages[i].id;
    return null;
  }, [messages]);

  // As perguntas de um mesmo turno viram um cartão só, na posição da primeira.
  const questionGroups = useMemo(() => {
    const byRun = new Map<string, QuestionGroup>();
    const firstOf = new Map<number, QuestionGroup>();
    for (const m of messages) {
      if (m.event.kind !== "question") continue;
      const g = byRun.get(m.runId);
      if (g) {
        g.questions.push(m.event);
        g.lastId = m.id;
      } else {
        const ng = { questions: [m.event], lastId: m.id };
        byRun.set(m.runId, ng);
        firstOf.set(m.id, ng);
      }
    }
    return firstOf;
  }, [messages]);

  // Respondida = o usuário mandou mensagem depois da pergunta.
  const lastUserId = useMemo(() => {
    for (let i = messages.length - 1; i >= 0; i--) if (messages[i].event.kind === "user") return messages[i].id;
    return -1;
  }, [messages]);

  // O Divisor é a execução mais nova: o agente ainda não começou.
  const splitting = useMemo(() => {
    const last = messages[messages.length - 1]?.runId;
    return messages.some((m) => m.runId === last && m.event.kind === "splitter");
  }, [messages]);

  useEffect(() => {
    const el = scroller.current;
    if (el && stick.current) el.scrollTop = el.scrollHeight;
  }, [messages, running]);

  const onScroll = () => {
    const el = scroller.current;
    if (el) stick.current = el.scrollHeight - el.scrollTop - el.clientHeight < 48;
  };

  return (
    <div className={`feed${terra ? " is-terra" : ""}`} ref={scroller} onScroll={onScroll}>
      {!loading && messages.length === 0 && (
        <div className="feed-empty">
          {empty ? (
            <p>{empty}</p>
          ) : (
            <>
              <p className="feed-empty-title">Nenhuma conversa ainda</p>
              <p>O agente roda dentro da pasta deste workspace. Escreva abaixo o que ele deve fazer.</p>
            </>
          )}
        </div>
      )}
      {intro && <Request who="agente principal" text={intro} />}
      {messages.map((m) => {
        if (m.event.kind === "question") {
          const g = questionGroups.get(m.id);
          if (!g) return null;
          return (
            <QuestionCard
              key={m.id}
              questions={g.questions}
              answered={lastUserId > g.lastId}
              canSend={!running}
              onSubmit={onAnswer}
            />
          );
        }
        return (
        <Entry
          key={m.id}
          agent={m.agent}
          event={m.event}
          results={results}
          onUnblock={!running && m.id === lastResultId ? onUnblock : undefined}
          terra={terra}
        />
        );
      })}
      {running && (
        <div className="feed-working" role="status">
          <span className="pulse" aria-hidden /> {splitting ? "dividindo o pedido em tarefas…" : "trabalhando…"}
        </div>
      )}
    </div>
  );
}

/** Início dos pedidos que o executor manda (`prompt` em `task_executor.rs`); o segundo é o antigo, de históricos salvos. */
const EXECUTOR_PREFIXES = ["[Executor do Terra]", "[Task-executor do Terra]"];

function Request({ who, text, terra }: { who: string; text: string; terra?: boolean }) {
  if (terra) {
    return (
      <div className="tf-msg tf-msg-user">
        <span className="tf-msg-mark">›</span>
        <div className="tf-msg-body">{text}</div>
      </div>
    );
  }
  return (
    <div className="entry entry-user">
      <span className="entry-who">{who}</span>
      <div className="entry-body">{text}</div>
    </div>
  );
}

function Entry({
  agent,
  event: e,
  results,
  onUnblock,
  terra,
}: {
  /** CLI que gerou o evento. */
  agent: string;
  event: AgentEvent;
  results: Map<string, ToolResult>;
  onUnblock?: () => void;
  terra?: boolean;
}) {
  switch (e.kind) {
    case "user":
      return (
        <Request
          who={EXECUTOR_PREFIXES.some((p) => e.text.startsWith(p)) ? "terra" : "você"}
          text={e.text}
          terra={terra}
        />
      );
    case "text":
      return terra ? (
        <div className="tf-msg tf-msg-agent">
          <span className="tf-msg-mark">⏺</span>
          <MarkdownBody text={e.text} />
        </div>
      ) : (
        <div className="entry entry-agent">
          <div className="entry-body">{e.text}</div>
        </div>
      );
    case "thinking":
      return terra ? (
        <div className="tf-step">Pensando...</div>
      ) : (
        <details className="entry entry-thinking">
          <summary>
            <ChevronRight size={14} className="chev" /> raciocínio
          </summary>
          <div className="entry-body">{e.text}</div>
        </details>
      );
    case "tool_use":
      return terra ? <TerraTool name={e.name} input={e.input} result={results.get(e.id)} /> : <Tool name={e.name} input={e.input} result={results.get(e.id)} />;
    case "splitter":
      return (
        <div className="entry-meta entry-splitter">
          <Split size={13} aria-hidden /> <strong>Divisor</strong> analisando o pedido
          {e.model ? ` · ${modelLabel(agent, e.model)}` : ""}
        </div>
      );
    case "session":
      return (
        <div className="entry-meta">
          sessão {e.sessionId.slice(0, 8)}
          {e.model ? ` · ${modelLabel("", e.model)}` : ""}
        </div>
      );
    case "task":
      return <TaskEntry event={e} />;
    case "result":
      return (
        <>
          {e.denied && e.denied.length > 0 && <Denied denied={e.denied} onUnblock={onUnblock} />}
          <div className={`entry-meta entry-turn${e.isError ? " is-error" : ""}`}>
            {e.isError ? "turno terminou com erro" : "turno concluído"}
            {e.durationMs != null && ` · ${(e.durationMs / 1000).toFixed(1)}s`}
            {e.costUsd != null && ` · US$ ${e.costUsd.toFixed(4)}`}
          </div>
        </>
      );
    case "error":
      return (
        <div className="entry entry-error">
          <AlertTriangle size={14} />
          <div className="entry-body">{e.message}</div>
        </div>
      );
    case "taken":
      return <div className="entry-meta">tarefa assumida no Sandbox</div>;
    case "exit":
      if (e.code === 0) return null;
      return (
        <div className="entry-meta is-error">
          <CircleStop size={12} /> {e.code == null ? "interrompido" : `processo saiu com código ${e.code}`}
        </div>
      );
    default:
      return null;
  }
}

const TOOL_ICONS: Record<string, typeof Wrench> = {
  Bash: SquareTerminal,
  PowerShell: SquareTerminal,
  Read: FileText,
  Write: Pencil,
  Edit: Pencil,
  Grep: Search,
  Glob: Search,
};

function summary(input: unknown): string {
  if (!input || typeof input !== "object") return "";
  const i = input as Record<string, unknown>;
  const pick = i.description ?? i.command ?? i.file_path ?? i.pattern ?? i.path ?? i.url ?? i.prompt;
  return typeof pick === "string" ? pick.split("\n")[0] : "";
}

function toolIcon(name: string): string {
  const n = name.toLowerCase();
  if (n.startsWith("mcp__")) return "🔌";
  if (["bash", "shell", "command", "terminal"].some((w) => n.includes(w))) return "💻";
  if (["agent", "task"].some((w) => n.includes(w))) return "🤖";
  if (["web", "fetch", "url"].some((w) => n.includes(w))) return "🌐";
  if (["edit", "write", "patch", "replace"].some((w) => n.includes(w))) return "📝";
  if (["grep", "glob", "search", "find", "list"].some((w) => n.includes(w))) return "🔍";
  if (["read", "view"].some((w) => n.includes(w))) return "📄";
  if (n.includes("todo")) return "📋";
  return "🔧";
}

function TerraTool({ name, input, result }: { name: string; input: unknown; result?: ToolResult }) {
  const detail = summary(input);
  return (
    <div className={`tf-step${result?.isError ? " is-error" : ""}`}>
      ├─ {toolIcon(name)} <strong>{name}</strong>
      {detail ? `(${detail})` : ""}
      {result && <span className="tf-step-out"> {result.isError ? "erro" : "ok"}</span>}
    </div>
  );
}

function Tool({ name, input, result }: { name: string; input: unknown; result?: ToolResult }) {
  const Icon = TOOL_ICONS[name] ?? Wrench;
  const state = !result ? "pending" : result.isError ? "error" : "ok";
  return (
    <details className={`entry entry-tool tool-${state}`}>
      <summary>
        <ChevronRight size={14} className="chev" />
        <Icon size={14} />
        <span className="tool-name">{name}</span>
        <span className="tool-summary">{summary(input)}</span>
      </summary>
      <pre className="tool-io">{JSON.stringify(input, null, 2)}</pre>
      {result && <pre className="tool-io tool-out">{result.content || "(sem saída)"}</pre>}
    </details>
  );
}

type TaskEvent = Extract<AgentEvent, { kind: "task" }>;

/** O agente registrou, retomou ou concluiu uma tarefa do to-do. */
function TaskEntry({ event: e }: { event: TaskEvent }) {
  if (e.action === "error") {
    return (
      <div className="entry-meta entry-task is-error">
        <AlertTriangle size={13} aria-hidden /> tarefa não registrada{e.key ? ` (${e.key})` : ""}: {e.message}
      </div>
    );
  }
  const label = { created: "tarefa registrada", resumed: "tarefa retomada", completed: "tarefa concluída" }[e.action];
  const Icon = e.action === "completed" ? CheckCircle2 : ListPlus;
  return (
    <div className={`entry-meta entry-task is-${e.action}`}>
      <Icon size={13} aria-hidden /> {label}: <strong>{e.name}</strong> <span className="entry-task-key">{e.key}</span>
      {e.commit && (
        <span className="entry-task-commit" title={e.commit}>
          <GitCommitHorizontal size={12} aria-hidden />
          {e.commit.slice(0, 7)}
        </span>
      )}
      {e.message && <span className="entry-task-note">· {e.message}</span>}
    </div>
  );
}

/** O modo de permissão bloqueou ações neste turno: mostra quais e oferece liberar e repetir. */
function Denied({ denied, onUnblock }: { denied: { tool: string; detail: string }[]; onUnblock?: () => void }) {
  return (
    <div className="entry entry-denied" role="alert">
      <div className="entry-denied-head">
        <ShieldAlert size={15} aria-hidden />
        <span>
          {denied.length === 1 ? "1 ação foi bloqueada" : `${denied.length} ações foram bloqueadas`} pelo modo de permissão.
          Não tem ninguém para aprovar no meio da execução, então o agente seguiu sem elas.
        </span>
      </div>
      <ul>
        {denied.map((d, i) => (
          <li key={i}>
            <span className="entry-denied-tool">{d.tool}</span>
            <code title={d.detail}>{d.detail}</code>
          </li>
        ))}
      </ul>
      {onUnblock && (
        <div className="entry-denied-foot">
          <button className="btn-primary" onClick={onUnblock}>
            Liberar com YoLo e tentar de novo
          </button>
          <span>ou troque o modo de permissão no input.</span>
        </div>
      )}
    </div>
  );
}
