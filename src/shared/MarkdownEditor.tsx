import { Fragment, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { ClipboardEvent, KeyboardEvent, MouseEvent, ReactNode } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { classify, continuation, isEmptyItem, parseInline } from "./markdown";
import type { Inline, Line } from "./markdown";

interface Props {
  value: string;
  onChange?: (value: string) => void;
  readOnly?: boolean;
  placeholder?: string;
  label?: string;
}

interface Active {
  line: number;
  /** Muda a cada movimento, para reposicionar o cursor mesmo quando a linha é a mesma. */
  seq: number;
}

/**
 * Editor de markdown que mostra o texto já formatado; a linha clicada vira texto cru até sair dela.
 * Enter quebra a linha, Backspace no início junta com a anterior, setas passam de linha, Esc sai.
 */
export function MarkdownEditor({ value, onChange, readOnly, placeholder = "Clique para escrever", label }: Props) {
  const lines = useMemo(() => value.split(/\r?\n/), [value]);
  const kinds = useMemo(() => classify(lines), [lines]);
  const [active, setActive] = useState<Active | null>(null);
  const caretRef = useRef<number | null>(null);
  const inputRef = useRef<HTMLTextAreaElement>(null);
  const rootRef = useRef<HTMLDivElement>(null);
  const editing = active && active.line < lines.length ? active : null;

  const go = (line: number, caret: number) => {
    caretRef.current = caret;
    setActive((a) => ({ line, seq: (a?.seq ?? 0) + 1 }));
  };

  const commit = (next: string[], line: number, caret: number) => {
    onChange?.(next.join("\n"));
    go(line, caret);
  };

  // Foco e cursor na linha que acabou de virar texto cru.
  useLayoutEffect(() => {
    const el = inputRef.current;
    if (!el || !editing) return;
    if (document.activeElement !== el) el.focus();
    if (caretRef.current !== null) {
      const c = Math.min(caretRef.current, el.value.length);
      el.setSelectionRange(c, c);
      caretRef.current = null;
    }
  }, [editing?.line, editing?.seq]);

  // A caixa cresce com o texto, para a linha longa quebrar como na leitura.
  useLayoutEffect(() => {
    const el = inputRef.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${el.scrollHeight}px`;
  });

  const startEdit = (i: number, caret = lines[i]?.length ?? 0) => (e: MouseEvent) => {
    if (readOnly || e.button !== 0) return;
    e.preventDefault();
    go(i, caret);
  };

  const onBlur = () => {
    setTimeout(() => {
      if (!rootRef.current?.contains(document.activeElement)) setActive(null);
    }, 0);
  };

  const onKey = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (!editing || e.nativeEvent.isComposing) return;
    const el = e.currentTarget;
    const i = editing.line;
    const text = lines[i];
    const start = el.selectionStart;
    const end = el.selectionEnd;
    const collapsed = start === end;
    const next = [...lines];

    switch (e.key) {
      case "Escape":
        e.preventDefault();
        e.stopPropagation();
        setActive(null);
        el.blur();
        return;
      case "Enter": {
        if (e.ctrlKey || e.metaKey || e.altKey) return;
        e.preventDefault();
        const before = text.slice(0, start);
        const after = text.slice(end);
        const kind = kinds[i];
        if (kind.t === "list" && !after && isEmptyItem(text)) {
          // Enter num item vazio encerra a lista.
          next[i] = "";
          return commit(next, i, 0);
        }
        let prefix = "";
        if (kind.t === "list" && start >= text.length - after.length) prefix = continuation(text) ?? "";
        else if (kind.t === "code") prefix = before.match(/^\s*/)![0];
        next.splice(i, 1, before, prefix + after);
        return commit(next, i + 1, prefix.length);
      }
      case "Backspace":
        if (collapsed && start === 0 && i > 0) {
          e.preventDefault();
          const prev = next[i - 1];
          next.splice(i - 1, 2, prev + text);
          return commit(next, i - 1, prev.length);
        }
        return;
      case "Delete":
        if (collapsed && start === text.length && i < lines.length - 1) {
          e.preventDefault();
          next.splice(i, 2, text + next[i + 1]);
          return commit(next, i, text.length);
        }
        return;
      case "ArrowLeft":
        if (collapsed && start === 0 && i > 0 && !e.shiftKey) {
          e.preventDefault();
          go(i - 1, lines[i - 1].length);
        }
        return;
      case "ArrowRight":
        if (collapsed && start === text.length && i < lines.length - 1 && !e.shiftKey) {
          e.preventDefault();
          go(i + 1, 0);
        }
        return;
      case "ArrowUp":
      case "ArrowDown": {
        if (e.shiftKey || e.altKey) return;
        const up = e.key === "ArrowUp";
        const target = up ? i - 1 : i + 1;
        if (target < 0 || target >= lines.length) return;
        // Linha que quebrou em várias: as setas andam dentro dela antes de passar para a vizinha.
        const lh = parseFloat(getComputedStyle(el).lineHeight) || 20;
        if (el.clientHeight < lh * 1.5 || (up ? start === 0 : start === text.length)) {
          e.preventDefault();
          go(target, start);
          return;
        }
        setTimeout(() => {
          if (inputRef.current !== el) return;
          const now = el.selectionStart;
          if (up ? now === 0 && start !== 0 : now === el.value.length && start !== now) go(target, start);
        }, 0);
        return;
      }
      case "Tab": {
        if (kinds[i].t !== "list" && kinds[i].t !== "code") return;
        e.preventDefault();
        if (e.shiftKey) {
          const cut = text.match(/^ {1,2}|^\t/)?.[0].length ?? 0;
          next[i] = text.slice(cut);
          return commit(next, i, Math.max(0, start - cut));
        }
        next[i] = "  " + text;
        return commit(next, i, start + 2);
      }
    }
  };

  const onPaste = (e: ClipboardEvent<HTMLTextAreaElement>) => {
    if (!editing) return;
    const pasted = e.clipboardData.getData("text/plain");
    if (!pasted.includes("\n")) return;
    e.preventDefault();
    const el = e.currentTarget;
    const i = editing.line;
    const text = lines[i];
    const parts = pasted.split(/\r?\n/);
    const tail = text.slice(el.selectionEnd);
    parts[0] = text.slice(0, el.selectionStart) + parts[0];
    const last = parts.length - 1;
    const caret = parts[last].length;
    parts[last] += tail;
    const next = [...lines];
    next.splice(i, 1, ...parts);
    commit(next, i + last, caret);
  };

  const toggleCheck = (i: number) => (e: MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    if (readOnly) return;
    const next = [...lines];
    next[i] = next[i].replace(/\[([ xX])\]/, (_, c: string) => (c === " " ? "[x]" : "[ ]"));
    onChange?.(next.join("\n"));
  };

  const empty = lines.length === 1 && !lines[0] && !editing;

  return (
    <div
      ref={rootRef}
      className={`md-editor${readOnly ? " is-readonly" : ""}`}
      role="textbox"
      aria-multiline="true"
      aria-label={label}
      aria-readonly={readOnly}
    >
      {empty ? (
        <div className="md-line md-placeholder" onMouseDown={startEdit(0, 0)}>
          {placeholder}
        </div>
      ) : (
        lines.map((raw, i) => {
          const kind = kinds[i];
          const cls = `md-line ${lineClass(kind, kinds[i - 1], kinds[i + 1])}`;
          if (editing?.line === i)
            return (
              <div key={i} className={`${cls} is-raw`}>
                <textarea
                  ref={inputRef}
                  rows={1}
                  spellCheck={kind.t !== "code" && kind.t !== "fence"}
                  value={raw}
                  onChange={(e) => {
                    const next = [...lines];
                    next[i] = e.target.value.replace(/\r?\n/g, " ");
                    onChange?.(next.join("\n"));
                  }}
                  onKeyDown={onKey}
                  onPaste={onPaste}
                  onBlur={onBlur}
                />
              </div>
            );
          return (
            <div key={i} className={cls} onMouseDown={startEdit(i)}>
              {renderLine(kind, toggleCheck(i), readOnly)}
            </div>
          );
        })
      )}
      {!readOnly && !empty && <div className="md-tail" onMouseDown={startEdit(lines.length - 1)} />}
    </div>
  );
}

function lineClass(k: Line, prev?: Line, next?: Line): string {
  switch (k.t) {
    case "heading":
      return `md-h md-h${k.level}`;
    case "list":
      return "md-list";
    case "quote":
      return "md-quote";
    case "hr":
      return "md-hr";
    case "fence":
      return `md-code md-fence${k.open ? " is-open" : " is-close"}`;
    case "code":
      return `md-code${next?.t === "code" || next?.t === "fence" ? "" : " is-last"}`;
    case "table":
      return `md-table${k.header ? " is-header" : ""}${k.sep ? " is-sep" : ""}${prev?.t === "table" ? "" : " is-first"}${next?.t === "table" ? "" : " is-last"}`;
    case "blank":
      return "md-blank";
    default:
      return "md-p";
  }
}

function renderLine(k: Line, onCheck: (e: MouseEvent) => void, readOnly?: boolean): ReactNode {
  switch (k.t) {
    case "blank":
    case "hr":
      return "\u200b";
    case "heading":
    case "quote":
    case "para":
      return renderInline(parseInline(k.text), readOnly);
    case "fence":
      return k.open && k.lang ? <span className="md-lang">{k.lang}</span> : "\u200b";
    case "code":
      return k.text || "\u200b";
    case "list":
      return (
        <>
          <span className="md-indent" style={{ width: `${k.indent * 1.25}em` }} />
          {k.check !== null ? (
            <input type="checkbox" className="md-check" checked={k.check} onMouseDown={onCheck} readOnly />
          ) : (
            <span className="md-marker">{k.ordered ? k.marker : k.indent % 2 ? "◦" : "•"}</span>
          )}
          <span className={k.check ? "md-done" : undefined}>{renderInline(parseInline(k.text), readOnly)}</span>
        </>
      );
    case "table":
      if (k.sep) return "\u200b";
      return (
        <span className="md-row" style={{ gridTemplateColumns: `repeat(${k.cols}, minmax(0, 1fr))` }}>
          {Array.from({ length: k.cols }, (_, c) => (
            <span key={c} className="md-cell">
              {renderInline(parseInline(k.cells[c] ?? ""), readOnly)}
            </span>
          ))}
        </span>
      );
  }
}

function renderInline(nodes: Inline[], readOnly?: boolean): ReactNode {
  return nodes.map((n, i) => {
    switch (n.t) {
      case "text":
        return <Fragment key={i}>{n.text}</Fragment>;
      case "code":
        return (
          <code key={i} className="md-inline-code">
            {n.text}
          </code>
        );
      case "strong":
        return <strong key={i}>{renderInline(n.children, readOnly)}</strong>;
      case "em":
        return <em key={i}>{renderInline(n.children, readOnly)}</em>;
      case "del":
        return <del key={i}>{renderInline(n.children, readOnly)}</del>;
      case "link":
        return (
          <a
            key={i}
            href={n.href}
            className="md-link"
            title={readOnly ? n.href : `${n.href} — Ctrl+clique para abrir`}
            onMouseDown={(e) => {
              if (!readOnly && !e.ctrlKey && !e.metaKey) return;
              e.preventDefault();
              e.stopPropagation();
              if (/^https?:/i.test(n.href)) openUrl(n.href).catch(() => {});
            }}
            onClick={(e) => e.preventDefault()}
          >
            {renderInline(n.children, readOnly)}
          </a>
        );
    }
  });
}
