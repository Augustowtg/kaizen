import { useEffect, useMemo, useRef, useState } from "react";
import { slash, slashName, type SlashCommand } from "../../cli/slash";
import { listWorkspaceFiles, mentionQuery } from "./files";

/** Caixa de input do terraforme: título com provedor e modelo, status à direita. */
export function TfInput({
  provider,
  model,
  status,
  statusKind,
  value,
  insert,
  placeholder,
  disabled,
  workspaceId,
  context,
  usage,
  onChange,
  onSubmit,
  onSlash,
}: {
  provider: string;
  model: string;
  status: string;
  statusKind: "idle" | "busy" | "off" | "err";
  value: string;
  insert: boolean;
  placeholder: string;
  disabled?: boolean;
  workspaceId?: number;
  context?: { label: string; ratio: number } | null;
  usage?: { label: string; left: number } | null;
  onChange: (value: string) => void;
  onSubmit: () => void;
  onSlash?: (name: string) => boolean;
}) {
  const area = useRef<HTMLTextAreaElement>(null);
  const [commands, setCommands] = useState<SlashCommand[]>([]);
  const [cmdAt, setCmdAt] = useState(0);
  const [files, setFiles] = useState<string[]>([]);
  const [fileAt, setFileAt] = useState(0);
  const [cursor, setCursor] = useState(0);
  const slashOpen = insert && value.trimStart().startsWith("/") && !value.trim().includes(" ");
  const mention = insert ? mentionQuery(value, cursor || value.length) : null;
  const mentionHits = useMemo(() => {
    if (!mention) return [];
    const q = mention.query.toLowerCase();
    return files.filter((f) => f.toLowerCase().includes(q)).slice(0, 12);
  }, [files, mention]);

  useEffect(() => {
    if (!slashOpen) {
      setCommands([]);
      return;
    }
    slash.list(value.trim()).then(setCommands).catch(() => setCommands([]));
    setCmdAt(0);
  }, [slashOpen, value]);

  useEffect(() => {
    if (!mention || workspaceId == null || files.length) return;
    listWorkspaceFiles(workspaceId).then(setFiles).catch(() => setFiles([]));
  }, [mention, workspaceId, files.length]);

  useEffect(() => {
    if (insert) area.current?.focus();
  }, [insert]);

  const pickSlash = (name: string) => {
    onSlash?.(name);
  };

  const pickFile = (path: string) => {
    if (!mention) return;
    const next = `${value.slice(0, mention.start)}@${path} ${value.slice(cursor || value.length)}`;
    onChange(next);
  };

  return (
    <div className={`tf-input${insert ? " is-insert" : ""}`}>
      <div className="tf-input-title">
        <span className="tf-pill">{provider}</span>
        <span>{model}</span>
        <span className={`tf-status is-${statusKind}`}>{status}</span>
      </div>
      <textarea
        ref={area}
        rows={3}
        value={value}
        placeholder={placeholder}
        readOnly={!insert || disabled}
        onChange={(e) => {
          setCursor(e.target.selectionStart);
          onChange(e.target.value);
        }}
        onSelect={(e) => setCursor((e.target as HTMLTextAreaElement).selectionStart)}
        onKeyDown={(e) => {
          if (!insert) return;
          if (slashOpen && commands.length) {
            if (e.key === "ArrowDown") {
              e.preventDefault();
              setCmdAt((i) => (i + 1) % commands.length);
              return;
            }
            if (e.key === "ArrowUp") {
              e.preventDefault();
              setCmdAt((i) => (i + commands.length - 1) % commands.length);
              return;
            }
            if (e.key === "Tab" || (e.key === "Enter" && !e.shiftKey)) {
              e.preventDefault();
              const chosen = commands[cmdAt] ?? commands[0];
              if (chosen && onSlash?.(chosen.name)) return;
            }
          }
          if (mention && mentionHits.length) {
            if (e.key === "ArrowDown") {
              e.preventDefault();
              setFileAt((i) => (i + 1) % mentionHits.length);
              return;
            }
            if (e.key === "ArrowUp") {
              e.preventDefault();
              setFileAt((i) => (i + mentionHits.length - 1) % mentionHits.length);
              return;
            }
            if (e.key === "Tab" || (e.key === "Enter" && !e.shiftKey)) {
              e.preventDefault();
              pickFile(mentionHits[fileAt] ?? mentionHits[0]);
              return;
            }
          }
          if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
            e.preventDefault();
            const name = slashName(value);
            if (name && onSlash?.(name)) return;
            onSubmit();
          }
        }}
      />
      {slashOpen && commands.length > 0 && (
        <div className="slash-list" role="listbox" aria-label="Comandos">
          {commands.map((c, i) => (
            <button key={c.name} className={`slash-item${i === cmdAt ? " is-on" : ""}`} onClick={() => pickSlash(c.name)}>
              <strong>/{c.name}</strong>
              <span>{c.description}</span>
            </button>
          ))}
        </div>
      )}
      {mention && mentionHits.length > 0 && (
        <div className="slash-list" role="listbox" aria-label="Arquivos">
          {mentionHits.map((path, i) => (
            <button key={path} className={`slash-item${i === fileAt ? " is-on" : ""}`} onClick={() => pickFile(path)}>
              <strong>@{path}</strong>
            </button>
          ))}
        </div>
      )}
      {(context || usage) && (
        <div className="tf-meters">
          {usage && (
            <span className="tf-meter" title="Consumo da sessão">
              <span className="tf-meter-fill is-usage" style={{ width: `${usage.left}%` }} />
              <em>{usage.label}</em>
            </span>
          )}
          {context && (
            <span className="tf-meter" title="Contexto">
              <span className="tf-meter-fill is-context" style={{ width: `${Math.min(100, context.ratio * 100)}%` }} />
              <em>{context.label}</em>
            </span>
          )}
        </div>
      )}
    </div>
  );
}
