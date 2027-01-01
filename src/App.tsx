import { useCallback, useEffect, useMemo, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { FolderOpen } from "lucide-react";
import { workspaces as api } from "./app/api";
import { ChatView } from "./app/chat/ChatView";
import { HELP_NORMAL } from "./app/chat/mode";
import { ConfigView } from "./app/settings/ConfigView";
import { ConsumoView } from "./app/usage/ConsumoView";
import { TeamsView } from "./app/teams/TeamsView";
import { useAppUpdate } from "./app/update/useAppUpdate";
import { MarkdownEditor } from "./shared/MarkdownEditor";
import { errorText } from "./shared/format";
import type { Workspace } from "./app/types";

type TabId = "chat" | "teams" | "update" | "usage" | "config";

const TABS: { id: TabId; title: string }[] = [
  { id: "chat", title: "Chat" },
  { id: "teams", title: "Teams" },
  { id: "update", title: "Atualização" },
  { id: "usage", title: "Consumo" },
  { id: "config", title: "Configurações" },
];

const HELP: Record<TabId, string> = {
  chat: HELP_NORMAL,
  teams: "i escrever · Tab trocar aba · Esc ir para Sair",
  update: "Tab trocar aba · Esc ir para Sair",
  usage: "clique num dia: horas · r atualizar · Tab trocar aba · Esc ir para Sair",
  config: "Tab trocar aba · Esc ir para Sair",
};

const HELP_QUIT = "Enter sair · Tab/Esc voltar às abas";
const HELP_CONFIRM = "←/→ escolher · Enter confirmar · Esc cancelar";

export default function App() {
  const [list, setList] = useState<Workspace[]>([]);
  const [activeId, setActiveId] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [tab, setTab] = useState<TabId>("chat");
  const [quitFocus, setQuitFocus] = useState(false);
  const [quitAsk, setQuitAsk] = useState(false);
  const [help, setHelp] = useState(HELP_NORMAL);
  const updater = useAppUpdate();

  useEffect(() => {
    api
      .list()
      .then((ws) => {
        setList(ws);
        setActiveId((cur) => cur ?? ws[0]?.id ?? null);
      })
      .catch((e) => setError(errorText(e)));
  }, []);

  const upsert = (w: Workspace) => setList((cur) => [w, ...cur.filter((x) => x.id !== w.id)]);

  const openFolder = useCallback(async () => {
    setError(null);
    try {
      const path = await open({ directory: true, multiple: false, title: "Abrir pasta como workspace" });
      if (typeof path !== "string") return;
      const w = await api.open(path);
      upsert(w);
      setActiveId(w.id);
    } catch (e) {
      setError(errorText(e));
    }
  }, []);

  const visibleTabs = useMemo(
    () => TABS.filter((t) => t.id !== "update" || !!updater.update),
    [updater.update],
  );

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const area = e.target instanceof HTMLTextAreaElement ? e.target : null;
      const writing =
        (area && !area.readOnly) || e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement;
      if (e.key === "Tab" && !e.shiftKey && !writing) {
        e.preventDefault();
        if (quitAsk) return;
        if (quitFocus) {
          setQuitFocus(false);
          return;
        }
        const ids = visibleTabs.map((t) => t.id);
        const i = ids.indexOf(tab);
        setTab(ids[(i + 1) % ids.length]);
      }
      if (e.key === "Enter" && quitFocus && !quitAsk && !writing) {
        e.preventDefault();
        setQuitAsk(true);
      }
      if (e.key === "Escape") {
        if (quitAsk) {
          setQuitAsk(false);
          setQuitFocus(true);
          return;
        }
        if (quitFocus) {
          setQuitFocus(false);
          return;
        }
        if (!writing) setQuitFocus(true);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [tab, visibleTabs, quitAsk, quitFocus]);

  useEffect(() => {
    const onTab = (e: Event) => {
      const id = (e as CustomEvent<TabId>).detail;
      if (id) {
        setQuitFocus(false);
        setTab(id);
      }
    };
    window.addEventListener("kaizen:tab", onTab);
    return () => window.removeEventListener("kaizen:tab", onTab);
  }, []);

  const active = list.find((w) => w.id === activeId) ?? null;

  return (
    <div className="tf-shell">
      <header className="tf-nav">
        <nav className="tf-tabs" aria-label="Abas">
          {visibleTabs.map((t) => (
            <button
              key={t.id}
              className="tf-tab"
              aria-selected={tab === t.id && !quitFocus && !quitAsk}
              onClick={() => {
                setQuitFocus(false);
                setTab(t.id);
              }}
            >
              {t.title}
            </button>
          ))}
        </nav>
        <div className="tf-nav-end">
          <button
            className="tf-workspace"
            title={active ? `${active.path} · clique troca de workspace` : "Abrir pasta"}
            onClick={() => {
              if (list.length < 2) {
                void openFolder();
                return;
              }
              const i = list.findIndex((w) => w.id === activeId);
              const next = list[(i + 1) % list.length];
              setActiveId(next.id);
              api.touch(next.id).catch(() => {});
            }}
          >
            {active?.name ?? "Abrir pasta"}
          </button>
          <button
            className={`tf-quit${quitFocus || quitAsk ? " is-focused" : ""}`}
            aria-pressed={quitFocus || quitAsk}
            onClick={() => {
              setQuitFocus(true);
              setQuitAsk(true);
            }}
          >
            Sair
          </button>
        </div>
      </header>
      <div className="tf-body">
        <main className="tf-main">
          {error && <p className="inline-error banner">{error}</p>}
          {!active ? (
            <div className="blank">
              <h1>Nenhum workspace aberto</h1>
              <p>Escolha uma pasta. O Kaizen roda os agentes dentro dela.</p>
              <button className="btn-primary" onClick={() => void openFolder()}>
                <FolderOpen size={15} /> Abrir pasta
              </button>
            </div>
          ) : (
            <TabBody tab={tab} workspace={active} updater={updater} onHelp={setHelp} />
          )}
        </main>
      </div>
      <footer className="tf-foot">
        {" "}
        {quitAsk ? HELP_CONFIRM : quitFocus ? HELP_QUIT : tab === "chat" ? help : HELP[tab]}
      </footer>
      {quitAsk && (
        <div className="tf-confirm" role="dialog" aria-label="Sair">
          <div className="tf-confirm-box">
            <p>Deseja sair do Kaizen?</p>
            <div className="tf-confirm-actions">
              <button className="tf-yes" onClick={() => void getCurrentWindow().close()}>
                Sim
              </button>
              <button
                className="tf-no"
                onClick={() => {
                  setQuitAsk(false);
                  setQuitFocus(true);
                }}
              >
                Não
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

function TabBody({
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
  if (tab === "update") {
    return (
      <div className="config-pane">
        <h3>{updater.update ? `Atualização ${updater.update.version}` : "Nenhuma versão nova"}</h3>
        <MarkdownEditor value={updater.update?.body || "Esta versão não tem notas."} readOnly label="Notas da versão" />
        {updater.error && <p className="inline-error">{updater.error}</p>}
        {updater.update && (
          <button className="btn-primary" onClick={() => void updater.install()}>
            Atualizar
          </button>
        )}
      </div>
    );
  }
  if (tab === "usage") return <ConsumoView workspace={workspace} />;
  return <ConfigView workspace={workspace} />;
}
