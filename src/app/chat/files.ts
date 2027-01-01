import { code, type Entry } from "../code/api";

const SKIP = new Set([".git", "node_modules", "target", "dist"]);

/** Arquivos do workspace para a lista do `@`, até um teto. */
export async function listWorkspaceFiles(workspaceId: number, limit = 400): Promise<string[]> {
  const out: string[] = [];
  const walk = async (path: string) => {
    if (out.length >= limit) return;
    let entries: Entry[] = [];
    try {
      entries = await code.list(workspaceId, path);
    } catch {
      return;
    }
    for (const entry of entries) {
      if (out.length >= limit) return;
      if (SKIP.has(entry.name)) continue;
      if (entry.dir) await walk(entry.path);
      else out.push(entry.path);
    }
  };
  await walk("");
  return out;
}

/** O `@` no cursor abre a lista, menos no meio de uma palavra. */
export function mentionQuery(text: string, cursor: number): { start: number; query: string } | null {
  const before = text.slice(0, cursor);
  const at = before.lastIndexOf("@");
  if (at < 0) return null;
  if (at > 0 && /[A-Za-z0-9]/.test(before[at - 1] ?? "")) return null;
  const query = before.slice(at + 1);
  if (/\s/.test(query)) return null;
  return { start: at, query };
}
