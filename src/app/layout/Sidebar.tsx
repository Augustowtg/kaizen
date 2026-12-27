import { FolderOpen, FolderPlus, X } from "lucide-react";
import type { Workspace } from "../types";

interface Props {
  workspaces: Workspace[];
  activeId: number | null;
  runningIds: Set<number>;
  onSelect: (id: number) => void;
  onOpenFolder: () => void;
  onRemove: (w: Workspace) => void;
}

export function Sidebar({ workspaces, activeId, runningIds, onSelect, onOpenFolder, onRemove }: Props) {
  return (
    <nav className="sidebar">
      <div className="side-section">
        <div className="side-head">
          <span>Workspaces</span>
          <button className="icon-btn" title="Abrir pasta" onClick={onOpenFolder}>
            <FolderPlus size={15} />
          </button>
        </div>
        {workspaces.length === 0 ? (
          <button className="side-empty" onClick={onOpenFolder}>
            <FolderOpen size={14} /> Abrir uma pasta
          </button>
        ) : (
          <ul className="ws-list">
            {workspaces.map((w) => (
              <li key={w.id}>
                <button
                  className="ws-item"
                  aria-current={w.id === activeId ? "page" : undefined}
                  title={w.path}
                  onClick={() => onSelect(w.id)}
                >
                  <span className={`ws-dot${runningIds.has(w.id) ? " is-running" : ""}`} aria-hidden />
                  <span className="ws-name">{w.name}</span>
                </button>
                <button className="icon-btn ws-remove" title="Remover da lista" onClick={() => onRemove(w)}>
                  <X size={13} />
                </button>
              </li>
            ))}
          </ul>
        )}
      </div>
    </nav>
  );
}
