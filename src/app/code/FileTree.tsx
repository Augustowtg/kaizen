import { useCallback, useEffect, useState } from "react";
import { ChevronRight, File } from "lucide-react";
import { code as api, type Entry } from "./api";
import { useRefresh } from "./useRefresh";
import { errorText } from "../../shared/format";

/** Pastas abertas de cada workspace: continuam abertas ao sair do modo código. */
const opened = new Map<number, Set<string>>();

interface Props {
  workspaceId: number;
  /** Arquivo aberto no editor. */
  selected: string | null;
  onOpen: (path: string) => void;
}

/** Árvore do workspace, lida um nível por vez. Use com `key={workspaceId}`. */
export function FileTree({ workspaceId, selected, onOpen }: Props) {
  const [dirs, setDirs] = useState<Record<string, Entry[]>>({});
  const [expanded, setExpanded] = useState<Set<string>>(() => opened.get(workspaceId) ?? new Set());
  const [error, setError] = useState<string | null>(null);

  const toggle = useCallback(
    (path: string, open: boolean) =>
      setExpanded((cur) => {
        const next = new Set(cur);
        if (open) next.add(path);
        else next.delete(path);
        opened.set(workspaceId, next);
        return next;
      }),
    [workspaceId],
  );

  const load = useCallback(
    (path: string) =>
      api
        .list(workspaceId, path)
        .then((entries) => {
          setDirs((cur) => (JSON.stringify(cur[path]) === JSON.stringify(entries) ? cur : { ...cur, [path]: entries }));
          if (!path) setError(null);
        })
        .catch((e) => {
          // Pasta aberta que sumiu só fecha; o erro da raiz aparece.
          if (path) toggle(path, false);
          else setError(errorText(e));
        }),
    [workspaceId, toggle],
  );

  const refresh = () => ["", ...expanded].forEach(load);
  useEffect(refresh, [expanded, load]);
  useRefresh(refresh);

  const level = (path: string, depth: number) =>
    dirs[path]?.map((e) => {
      const open = e.dir && expanded.has(e.path);
      return (
        <li key={e.path} role="treeitem" aria-expanded={e.dir ? open : undefined}>
          <button
            className="tree-item"
            style={{ paddingLeft: 6 + depth * 12 }}
            aria-current={e.path === selected ? "page" : undefined}
            title={e.path}
            onClick={() => (e.dir ? toggle(e.path, !open) : onOpen(e.path))}
          >
            {e.dir ? <ChevronRight size={13} className={open ? "is-open" : ""} /> : <File size={13} />}
            <span>{e.name}</span>
          </button>
          {open && <ul role="group">{level(e.path, depth + 1)}</ul>}
        </li>
      );
    });

  return (
    <>
      {error && <p className="inline-error">{error}</p>}
      <ul className="tree" role="tree">
        {level("", 0)}
      </ul>
    </>
  );
}
