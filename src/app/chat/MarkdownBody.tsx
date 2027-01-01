import type { ReactNode } from "react";
import { classify, parseInline, type Inline } from "../../shared/markdown";

/** Texto do agente no histórico: títulos, listas, ênfase e blocos de código. */
export function MarkdownBody({ text }: { text: string }) {
  const lines = classify(text.split("\n"));
  const nodes: ReactNode[] = [];
  let code: string[] = [];
  let lang = "";
  let inCode = false;
  let table: { header: string[]; rows: string[][] } | null = null;

  const flushCode = (key: string) => {
    nodes.push(
      <pre key={key} className="tf-code">
        {lang && <span className="tf-code-lang">{lang}</span>}
        <code>{code.join("\n")}</code>
      </pre>,
    );
    code = [];
    lang = "";
  };

  const flushTable = (key: string) => {
    if (!table) return;
    nodes.push(
      <table key={key} className="tf-table">
        <thead>
          <tr>
            {table.header.map((c, i) => (
              <th key={i}>
                <InlineText text={c} />
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {table.rows.map((row, r) => (
            <tr key={r}>
              {row.map((c, i) => (
                <td key={i}>
                  <InlineText text={c} />
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>,
    );
    table = null;
  };

  lines.forEach((line, i) => {
    if (line.t === "fence" && line.open) {
      flushTable(`t${i}`);
      inCode = true;
      lang = line.lang;
      return;
    }
    if (line.t === "fence") {
      inCode = false;
      flushCode(`c${i}`);
      return;
    }
    if (line.t === "code" || inCode) {
      if (line.t === "code") code.push(line.text);
      return;
    }
    if (line.t === "table") {
      if (line.sep) return;
      if (line.header) table = { header: line.cells, rows: [] };
      else if (table) table.rows.push(line.cells);
      return;
    }
    flushTable(`t${i}`);
    if (line.t === "blank") {
      nodes.push(<div key={i} className="tf-md-blank" />);
      return;
    }
    if (line.t === "heading") {
      const Tag = (`h${Math.min(line.level, 4)}` as "h1" | "h2" | "h3" | "h4");
      nodes.push(
        <Tag key={i} className="tf-md-h">
          <InlineText text={line.text} />
        </Tag>,
      );
      return;
    }
    if (line.t === "hr") {
      nodes.push(<hr key={i} className="tf-md-hr" />);
      return;
    }
    if (line.t === "list") {
      nodes.push(
        <div key={i} className="tf-md-li" style={{ paddingLeft: `${line.indent * 1.2}em` }}>
          <span>{line.check == null ? line.marker : line.check ? "☑" : "☐"}</span>
          <InlineText text={line.text} />
        </div>,
      );
      return;
    }
    if (line.t === "quote") {
      nodes.push(
        <blockquote key={i} className="tf-md-quote">
          <InlineText text={line.text} />
        </blockquote>,
      );
      return;
    }
    nodes.push(
      <p key={i} className="tf-md-p">
        <InlineText text={line.text} />
      </p>,
    );
  });
  if (inCode || code.length) flushCode("cend");
  flushTable("tend");
  return <div className="tf-md">{nodes}</div>;
}

function InlineText({ text }: { text: string }) {
  return <>{parseInline(text).map((n, i) => renderInline(n, i))}</>;
}

function renderInline(node: Inline, key: number): ReactNode {
  if (node.t === "text") return <span key={key}>{node.text}</span>;
  if (node.t === "code") return <code key={key}>{node.text}</code>;
  if (node.t === "link") {
    return (
      <a key={key} href={node.href} target="_blank" rel="noreferrer">
        {node.children.map((c, i) => renderInline(c, i))}
      </a>
    );
  }
  const Tag = node.t === "strong" ? "strong" : node.t === "em" ? "em" : "del";
  return <Tag key={key}>{node.children.map((c, i) => renderInline(c, i))}</Tag>;
}
