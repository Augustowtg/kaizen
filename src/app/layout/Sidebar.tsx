import { useState } from "react";
import { FolderOpen, FolderPlus, Settings2, X } from "lucide-react";
import { ConfigMenu } from "../settings/ConfigMenu";
import { useSettings } from "../settings/SettingsContext";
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
  const [configOpen, setConfigOpen] = useState(false);
  const { settings, agents } = useSettings();
  const def = agents.find((a) => a.id === (settings.defaultProvider ?? agents[0]?.id));

  return (
    <nav className="sidebar">
      <div className="side-section side-scroll">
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

      <div className="side-foot">
        <button
          className="side-config"
          data-config-trigger
          aria-expanded={configOpen}
          onClick={() => setConfigOpen((v) => !v)}
        >
          <Settings2 size={15} />
          <span>Config</span>
          {def && (
            <span className="side-config-default" title="Provedor e modelo padrão">
              {def.label}
              {settings.defaultModel ? ` · ${settings.defaultModel}` : ""}
            </span>
          )}
        </button>
        {configOpen && <ConfigMenu onClose={() => setConfigOpen(false)} />}
      </div>
    </nav>
  );
}
