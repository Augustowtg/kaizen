import { useEffect, useMemo, useRef } from "react";
import { AlertTriangle, ChevronRight, CircleStop, FileText, Pencil, Search, SquareTerminal, Wrench } from "lucide-react";
import type { AgentEvent, AgentMessage } from "./types";

type ToolResult = Extract<AgentEvent, { kind: "tool_result" }>;

interface Props {
  messages: AgentMessage[];
  running: boolean;
  loading: boolean;
}

/** O que o agente está fazendo: histórico de mensagens, ferramentas e resultados. */
export function AgentFeed({ messages, running, loading }: Props) {
  const scroller = useRef<HTMLDivElement>(null);
  const stick = useRef(true);

  const results = useMemo(() => {
    const map = new Map<string, ToolResult>();
    for (const m of messages) if (m.event.kind === "tool_result") map.set(m.event.toolUseId, m.event);
    return map;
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
    <div className="feed" ref={scroller} onScroll={onScroll}>
      {!loading && messages.length === 0 && (
        <div className="feed-empty">
          <p className="feed-empty-title">Nenhuma conversa ainda</p>
          <p>O agente roda dentro da pasta deste workspace. Escreva abaixo o que ele deve fazer.</p>
        </div>
      )}
      {messages.map((m) => (
        <Entry key={m.id} event={m.event} results={results} />
      ))}
      {running && (
        <div className="feed-working" role="status">
          <span className="pulse" aria-hidden /> trabalhando…
        </div>
      )}
    </div>
  );
}

function Entry({ event: e, results }: { event: AgentEvent; results: Map<string, ToolResult> }) {
  switch (e.kind) {
    case "user":
      return (
        <div className="entry entry-user">
          <span className="entry-who">você</span>
          <div className="entry-body">{e.text}</div>
        </div>
      );
    case "text":
      return (
        <div className="entry entry-agent">
          <div className="entry-body">{e.text}</div>
        </div>
      );
    case "thinking":
      return (
        <details className="entry entry-thinking">
          <summary>
            <ChevronRight size={14} className="chev" /> raciocínio
          </summary>
          <div className="entry-body">{e.text}</div>
        </details>
      );
    case "tool_use":
      return <Tool name={e.name} input={e.input} result={results.get(e.id)} />;
    case "session":
      return (
        <div className="entry-meta">
          sessão {e.sessionId.slice(0, 8)}
          {e.model ? ` · ${e.model}` : ""}
        </div>
      );
    case "result":
      return (
        <div className={`entry-meta entry-turn${e.isError ? " is-error" : ""}`}>
          {e.isError ? "turno terminou com erro" : "turno concluído"}
          {e.durationMs != null && ` · ${(e.durationMs / 1000).toFixed(1)}s`}
          {e.costUsd != null && ` · US$ ${e.costUsd.toFixed(4)}`}
        </div>
      );
    case "error":
      return (
        <div className="entry entry-error">
          <AlertTriangle size={14} />
          <div className="entry-body">{e.message}</div>
        </div>
      );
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
