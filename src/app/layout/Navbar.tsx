import type { Workspace } from "../types";

export function Navbar({ workspace }: { workspace: Workspace | null }) {
  return (
    <header className="navbar">
      <div className="brand">
        <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden>
          <circle cx="8" cy="8" r="6.5" fill="none" stroke="currentColor" strokeWidth="1.5" />
          <path d="M2 9.5c2-1.6 4-1.6 6 0s4 1.6 6 0" fill="none" stroke="currentColor" strokeWidth="1.5" />
        </svg>
        terra
      </div>
      {workspace && (
        <div className="crumb">
          <span className="crumb-sep">/</span>
          <span className="crumb-name">{workspace.name}</span>
          <span className="crumb-path" title={workspace.path}>
            {workspace.path}
          </span>
        </div>
      )}
    </header>
  );
}
