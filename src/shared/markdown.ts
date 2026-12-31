/** Leitura de markdown linha a linha, para o editor que mostra cada linha já formatada. */

export type Line =
  | { t: "blank" }
  | { t: "heading"; level: number; text: string }
  | { t: "list"; indent: number; marker: string; ordered: boolean; check: boolean | null; text: string }
  | { t: "quote"; text: string }
  | { t: "hr" }
  | { t: "fence"; lang: string; open: boolean }
  | { t: "code"; text: string }
  | { t: "table"; cells: string[]; cols: number; header: boolean; sep: boolean }
  | { t: "para"; text: string };

const FENCE = /^\s*(```+|~~~+)\s*([\w+#.-]*)/;
const TABLE_SEP = /^\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$/;
const LIST = /^(\s*)([-*+]|\d+[.)])\s+(?:\[([ xX])\]\s+)?(.*)$/;

export function splitCells(line: string): string[] {
  let s = line.trim();
  if (s.startsWith("|")) s = s.slice(1);
  if (s.endsWith("|") && !s.endsWith("\\|")) s = s.slice(0, -1);
  return s.split(/(?<!\\)\|/).map((c) => c.trim().replace(/\\\|/g, "|"));
}

const isRow = (s: string) => s.trim().startsWith("|");

/** Classifica cada linha olhando o contexto (bloco de código, tabela). */
export function classify(lines: string[]): Line[] {
  const out: Line[] = [];
  let fence: string | null = null;
  let table: { cols: number; start: number; until: number } | null = null;
  for (let i = 0; i < lines.length; i++) {
    const raw = lines[i];
    if (fence) {
      const m = raw.match(FENCE);
      if (m && m[1][0] === fence[0] && m[1].length >= fence.length && !m[2]) {
        fence = null;
        out.push({ t: "fence", lang: "", open: false });
      } else out.push({ t: "code", text: raw });
      continue;
    }
    const f = raw.match(FENCE);
    if (f) {
      fence = f[1];
      out.push({ t: "fence", lang: f[2], open: true });
      continue;
    }
    if (table && i <= table.until) {
      out.push({ t: "table", cells: splitCells(raw), cols: table.cols, header: false, sep: i === table.start + 1 });
      continue;
    }
    table = null;
    if (isRow(raw) && i + 1 < lines.length && TABLE_SEP.test(lines[i + 1]) && lines[i + 1].includes("-")) {
      let until = i + 1;
      while (until + 1 < lines.length && isRow(lines[until + 1])) until++;
      const cells = splitCells(raw);
      table = { cols: cells.length, start: i, until };
      out.push({ t: "table", cells, cols: cells.length, header: true, sep: false });
      continue;
    }
    if (!raw.trim()) {
      out.push({ t: "blank" });
      continue;
    }
    const h = raw.match(/^(#{1,6})\s+(.*?)\s*#*\s*$/);
    if (h) {
      out.push({ t: "heading", level: h[1].length, text: h[2] });
      continue;
    }
    if (/^\s{0,3}([-*_])(\s*\1){2,}\s*$/.test(raw)) {
      out.push({ t: "hr" });
      continue;
    }
    const l = raw.match(LIST);
    if (l) {
      out.push({
        t: "list",
        indent: Math.floor(l[1].replace(/\t/g, "  ").length / 2),
        marker: l[2],
        ordered: /\d/.test(l[2]),
        check: l[3] === undefined ? null : l[3] !== " ",
        text: l[4],
      });
      continue;
    }
    const q = raw.match(/^\s*>\s?(.*)$/);
    if (q) {
      out.push({ t: "quote", text: q[1] });
      continue;
    }
    out.push({ t: "para", text: raw });
  }
  return out;
}

export type Inline =
  | { t: "text"; text: string }
  | { t: "code"; text: string }
  | { t: "strong" | "em" | "del"; children: Inline[] }
  | { t: "link"; href: string; children: Inline[] };

const INLINE =
  /(`+)(.+?)\1(?!`)|\*\*(.+?)\*\*|__(.+?)__|~~(.+?)~~|\*(?!\s)(.+?)\*|(?<!\w)_(?!\s)(.+?)_(?!\w)|\[([^\]]+)\]\(([^)\s]+)(?:\s+"[^"]*")?\)|<?(https?:\/\/[^\s<>]+[^\s<>.,;:!?)\]'"])>?/;

/** Formatação dentro da linha: código, negrito, itálico, riscado e links. */
export function parseInline(src: string): Inline[] {
  const out: Inline[] = [];
  let rest = src;
  while (rest) {
    const m = rest.match(INLINE);
    if (!m || m.index === undefined) {
      out.push({ t: "text", text: unescape(rest) });
      break;
    }
    if (m.index > 0) out.push({ t: "text", text: unescape(rest.slice(0, m.index)) });
    if (m[2] !== undefined) out.push({ t: "code", text: m[2].trim() || m[2] });
    else if (m[3] !== undefined || m[4] !== undefined) out.push({ t: "strong", children: parseInline(m[3] ?? m[4]) });
    else if (m[5] !== undefined) out.push({ t: "del", children: parseInline(m[5]) });
    else if (m[6] !== undefined || m[7] !== undefined) out.push({ t: "em", children: parseInline(m[6] ?? m[7]) });
    else if (m[8] !== undefined) out.push({ t: "link", href: m[9], children: parseInline(m[8]) });
    else out.push({ t: "link", href: m[10], children: [{ t: "text", text: m[10] }] });
    rest = rest.slice(m.index + m[0].length);
  }
  return out;
}

const unescape = (s: string) => s.replace(/\\([\\`*_{}[\]()#+\-.!|~>])/g, "$1");

/** O que a próxima linha herda ao apertar Enter no fim de um item de lista. */
export function continuation(raw: string): string | null {
  const l = raw.match(LIST);
  if (!l) return null;
  const n = l[2].match(/^(\d+)([.)])$/);
  const marker = n ? `${Number(n[1]) + 1}${n[2]}` : l[2];
  return `${l[1]}${marker} ${l[3] === undefined ? "" : "[ ] "}`;
}

/** Item de lista sem texto (só o marcador). */
export const isEmptyItem = (raw: string) => {
  const l = raw.match(LIST);
  return !!l && !l[4].trim();
};

export const isListItem = (raw: string) => LIST.test(raw);
