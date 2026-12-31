import { useState } from "react";
import { FolderOpen, FolderPlus, PanelLeftClose, PanelLeftOpen, Settings2, X } from "lucide-react";
import { ConfigMenu, type Section } from "../settings/ConfigMenu";
import { SidebarUsage } from "../usage/SidebarUsage";
import { UpdateNotice } from "../update/UpdateNotice";
import { useSettings } from "../settings/SettingsContext";
import { FileTree } from "../code/FileTree";
import type { Workspace } from "../types";

interface Props {
  workspaces: Workspace[];
  activeId: number | null;
  runningIds: Set<number>;
  onSelect: (id: number) => void;
  onOpenFolder: () => void;
  onRemove: (w: Workspace) => void;
  collapsed: boolean;
  onToggleCollapsed: () => void;
  /** Modo código: a árvore de arquivos fica no lugar da lista de workspaces. */
  code: { workspace: Workspace; file: string | null; onOpen: (path: string) => void } | null;
}

export function Sidebar({
  workspaces,
  activeId,
  runningIds,
  onSelect,
  onOpenFolder,
  onRemove,
  collapsed,
  onToggleCollapsed,
  code,
}: Props) {
  /** Seção em que a Config está aberta; `null` = fechada. */
  const [section, setSection] = useState<Section | null>(null);
  const configOpen = section !== null;
  const toggleConfig = () => setSection((v) => (v ? null : "tasks"));
  const { settings, agents, modelLabel } = useSettings();
  const def = agents.find((a) => a.id === (settings.defaultProvider ?? agents[0]?.id));
  const current = workspaces.find((w) => w.id === activeId) ?? null;
  const config = section && <ConfigMenu initial={section} workspace={current} onClose={() => setSection(null)} />;
  const usage = def && <SidebarUsage agent={def} workspaceId={activeId} collapsed={collapsed} onOpen={() => setSection("usage")} />;

  const update = <UpdateNotice key="update" collapsed={collapsed} />;

  if (collapsed) {
    return (
      <nav className="sidebar is-collapsed">
        <div className="side-rail side-scroll">
          <button className="icon-btn" title="Mostrar sidebar" aria-expanded={false} onClick={onToggleCollapsed}>
            <PanelLeftOpen size={15} />
          </button>
          {!code && (
            <>
              <button className="icon-btn" title="Abrir pasta" onClick={onOpenFolder}>
                <FolderPlus size={15} />
              </button>
              <span className="side-rail-sep" aria-hidden />
            </>
          )}
          {!code && workspaces.map((w) => (
            <button
              key={w.id}
              className="ws-chip"
              aria-current={w.id === activeId ? "page" : undefined}
              title={`${w.name}
${w.path}`}
              onClick={() => onSelect(w.id)}
            >
              {w.name.slice(0, 1).toUpperCase()}
              {runningIds.has(w.id) && <span className="ws-dot is-running" aria-hidden />}
            </button>
          ))}
        </div>
        <div className="side-foot side-rail-foot">
          {update}
          {usage}
          <button className="icon-btn" title="Config" aria-expanded={configOpen} onClick={toggleConfig}>
            <Settings2 size={15} />
          </button>
          {config}
        </div>
      </nav>
    );
  }

  return (
    <nav className="sidebar">
      {code ? (
      <div className="side-section side-scroll">
        <div className="side-head">
          <span className="ws-name" title={code.workspace.path}>
            {code.workspace.name}
          </span>
          <button className="icon-btn" title="Esconder sidebar" aria-expanded onClick={onToggleCollapsed}>
            <PanelLeftClose size={15} />
          </button>
        </div>
        <FileTree key={code.workspace.id} workspaceId={code.workspace.id} selected={code.file} onOpen={code.onOpen} />
      </div>
      ) : (
      <div className="side-section side-scroll">
        <div className="side-head">
          <span>Workspaces</span>
          <span className="side-head-actions">
            <button className="icon-btn" title="Abrir pasta" onClick={onOpenFolder}>
              <FolderPlus size={15} />
            </button>
            <button className="icon-btn" title="Esconder sidebar" aria-expanded onClick={onToggleCollapsed}>
              <PanelLeftClose size={15} />
            </button>
          </span>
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
      )}

      <div className="side-foot">
        {update}
        {usage}
        <button
          className="side-config"
          aria-expanded={configOpen}
          onClick={toggleConfig}
        >
          <Settings2 size={15} />
          <span>Config</span>
          {def && (
            <span className="side-config-default" title="Provedor e modelo padrão">
              {def.label}
              {settings.defaultModel ? ` · ${modelLabel(def.id, settings.defaultModel)}` : ""}
            </span>
          )}
        </button>
        {config}
      </div>
    </nav>
  );
}
