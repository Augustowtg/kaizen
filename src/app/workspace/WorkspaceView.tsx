import { useState } from "react";
import { Sandbox } from "./Sandbox";
import type { Workspace } from "../types";

/** Abas do workspace. Novas abas entram nesta lista. */
const TABS = [{ id: "sandbox", label: "Sandbox" }] as const;
type TabId = (typeof TABS)[number]["id"];

export function WorkspaceView({ workspace }: { workspace: Workspace }) {
  const [tab, setTab] = useState<TabId>("sandbox");
  return (
    <div className="workspace">
      <div className="subnav" role="tablist">
        {TABS.map((t) => (
          <button key={t.id} role="tab" aria-selected={tab === t.id} onClick={() => setTab(t.id)}>
            {t.label}
          </button>
        ))}
      </div>
      <div className="workspace-body">{tab === "sandbox" && <Sandbox key={workspace.id} workspace={workspace} />}</div>
    </div>
  );
}
