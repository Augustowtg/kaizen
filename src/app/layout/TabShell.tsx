import { useEffect, useState, type ReactNode } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { HELP, HELP_CONFIRM, HELP_QUIT, TABS, type TabId } from "./tabs";

/** Barra de abas em cima; a aba escolhida abre o conteúdo embaixo. Sair fica no canto direito. */
export function TabShell({
  updateAvailable,
  children,
}: {
  updateAvailable: boolean;
  children: (tab: TabId, onHelp: (help: string) => void) => ReactNode;
}) {
  const [tab, setTab] = useState<TabId>("chat");
  const [chatHelp, setChatHelp] = useState(HELP.chat);
  const [quitFocus, setQuitFocus] = useState(false);
  const [quitAsk, setQuitAsk] = useState(false);
  const visibleTabs = TABS.filter((t) => t.id !== "update" || updateAvailable);

  const select = (id: TabId) => {
    setQuitFocus(false);
    setTab(id);
  };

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
      if (id) select(id);
    };
    window.addEventListener("kaizen:tab", onTab);
    return () => window.removeEventListener("kaizen:tab", onTab);
  }, []);

  const foot = quitAsk ? HELP_CONFIRM : quitFocus ? HELP_QUIT : tab === "chat" ? chatHelp : HELP[tab];

  return (
    <div className="tf-shell">
      <header className="tf-nav">
        <nav className="tf-tabs" aria-label="Abas">
          {visibleTabs.map((t) => (
            <button
              key={t.id}
              className="tf-tab"
              aria-selected={tab === t.id && !quitFocus && !quitAsk}
              onClick={() => select(t.id)}
            >
              {t.title}
            </button>
          ))}
        </nav>
        <div className="tf-nav-end">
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
        <main className="tf-main">{children(tab, setChatHelp)}</main>
      </div>
      <footer className="tf-foot"> {foot}</footer>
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
