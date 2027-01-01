import { ChatView } from "../chat/ChatView";
import { ConfigView } from "../settings/ConfigView";
import { TeamsView } from "../teams/TeamsView";
import { ConsumoView } from "../usage/ConsumoView";
import { UpdateView } from "../update/UpdateView";
import type { useAppUpdate } from "../update/useAppUpdate";
import type { Workspace } from "../types";
import type { TabId } from "./tabs";

/** Conteúdo da aba escolhida, sempre abaixo da barra. */
export function TabPanel({
  tab,
  workspace,
  updater,
  onHelp,
}: {
  tab: TabId;
  workspace: Workspace;
  updater: ReturnType<typeof useAppUpdate>;
  onHelp: (help: string) => void;
}) {
  if (tab === "chat") return <ChatView workspace={workspace} onHelp={onHelp} />;
  if (tab === "teams") return <TeamsView workspaceId={workspace.id} />;
  if (tab === "update") return <UpdateView updater={updater} />;
  if (tab === "usage") return <ConsumoView workspace={workspace} />;
  return <ConfigView workspace={workspace} />;
}
