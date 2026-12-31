import { useCallback, useEffect, useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { ExternalLink, RefreshCw } from "lucide-react";
import { extensions as api } from "../api";
import type { Extension } from "../types";
import { errorText } from "../../shared/format";

const KIND_LABEL: Record<string, string> = { skill: "skill", plugin: "plugin", mcp: "MCP", hook: "hooks" };

/** Lista das extensões do Claude Code e o liga/desliga delas. */
function useExtensions() {
  const [list, setList] = useState<Extension[] | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(() => {
    setLoading(true);
    setError(null);
    api
      .list()
      .then(setList)
      .catch((e) => setError(errorText(e)))
      .finally(() => setLoading(false));
  }, []);

  useEffect(load, [load]);

  const toggle = async (ext: Extension) => {
    setBusy(ext.id);
    setError(null);
    try {
      setList(await api.set(ext.id, !ext.enabled));
    } catch (e) {
      setError(`${ext.label}: ${errorText(e)}`);
    } finally {
      setBusy(null);
    }
  };

  return { list, busy, loading, error, load, toggle };
}
type Extensions = ReturnType<typeof useExtensions>;

/** Extensões → Plugins: as padrão do Terra (RTK, Graphify, ai-memory…) e os plugins, MCPs e hooks do usuário. */
export function PluginsPane() {
  const ext = useExtensions();
  const user = ext.list?.filter((e) => e.origin === "user" && e.kind !== "skill") ?? [];

  return (
    <>
      <section className="config-section">
        <PaneHead title="Padrão do Terra" ext={ext} />
        <ExtensionList ext={ext} items={ext.list?.filter((e) => e.origin === "default") ?? []} />
      </section>

      <section className="config-section">
        <h3>Seus plugins</h3>
        {ext.list !== null && user.length === 0 && (
          <p className="provider-note">Nenhum plugin, MCP ou hook seu no Claude Code.</p>
        )}
        <ExtensionList ext={ext} items={user} />
      </section>
    </>
  );
}

/**
 * Extensões → Skills: as skills do usuário e as que vêm com um plugin (essas ligam e desligam junto com ele).
 * `onOpen`: clicar numa skill abre ela numa aba do workspace. Sem workspace aberto, a lista só mostra.
 */
export function SkillsPane({ onOpen }: { onOpen?: (dir: string) => void }) {
  const ext = useExtensions();
  const skills = ext.list?.filter((e) => e.kind === "skill") ?? [];
  const fromPlugins = ext.list?.filter((e) => e.kind !== "skill" && e.skills.length > 0) ?? [];

  return (
    <>
      <section className="config-section">
        <PaneHead title="Suas skills" ext={ext} />
        {onOpen ? (
          <p className="provider-note">Clique numa skill para editar numa aba ao lado do Sandbox.</p>
        ) : (
          <p className="provider-note">Abra um workspace para editar as skills.</p>
        )}
        {ext.list !== null && skills.length === 0 && (
          <p className="provider-note">Nenhuma skill sua no Claude Code.</p>
        )}
        <ExtensionList ext={ext} items={skills} onOpen={onOpen} />
      </section>

      {fromPlugins.length > 0 && (
        <section className="config-section">
          <h3>Skills de plugins</h3>
          <p className="provider-note">Ligam e desligam junto com o plugin, em Plugins.</p>
          <ul className="ext-list">
            {fromPlugins.flatMap((p) =>
              p.skills.map((dir) => (
                <li key={`${p.id}/${dir}`} className={`ext${p.enabled ? " is-on" : ""}`}>
                  <SkillOpener dir={dir} onOpen={onOpen}>
                    <div className="ext-title">
                      <span className="provider-name">{dir}</span>
                      <span className="tag">{p.label}</span>
                    </div>
                  </SkillOpener>
                </li>
              )),
            )}
          </ul>
        </section>
      )}
    </>
  );
}

/** Área clicável que abre a skill no editor; sem `onOpen`, só mostra. */
function SkillOpener({ dir, onOpen, children }: { dir: string; onOpen?: (dir: string) => void; children: React.ReactNode }) {
  if (!onOpen) return <div className="ext-main">{children}</div>;
  return (
    <button className="ext-main ext-open" title={`Editar ${dir}`} onClick={() => onOpen(dir)}>
      {children}
    </button>
  );
}

function PaneHead({ title, ext }: { title: string; ext: Extensions }) {
  return (
    <>
      <div className="ext-head">
        <h3>{title}</h3>
        <button className="icon-btn" title="Verificar de novo" disabled={ext.loading} onClick={ext.load}>
          <RefreshCw size={12} className={ext.loading ? "spin" : undefined} />
        </button>
      </div>
      <p className="provider-note">
        Mudanças vão para a configuração do Claude Code (<code>~/.claude</code>) e valem nas próximas sessões.
      </p>
      {ext.error && <p className="provider-note is-error">{ext.error}</p>}
      {ext.list === null && !ext.error && <p className="provider-note">Verificando…</p>}
    </>
  );
}

function ExtensionList({ ext, items, onOpen }: { ext: Extensions; items: Extension[]; onOpen?: (dir: string) => void }) {
  return (
    <ul className="ext-list">
      {items.map((e) => (
        <ExtensionRow
          key={e.id}
          ext={e}
          busy={ext.busy === e.id}
          onToggle={() => ext.toggle(e)}
          onOpen={e.kind === "skill" && e.skills[0] && onOpen ? () => onOpen(e.skills[0]) : undefined}
        />
      ))}
    </ul>
  );
}

function ExtensionRow({
  ext,
  busy,
  onToggle,
  onOpen,
}: {
  ext: Extension;
  busy: boolean;
  onToggle: () => void;
  onOpen?: () => void;
}) {
  const state = !ext.installed ? "não instalada" : ext.enabled ? "ativa" : "inativa";
  return (
    <li className={`ext${ext.enabled ? " is-on" : ""}`}>
      <SkillOpener dir={ext.label} onOpen={onOpen && (() => onOpen())}>
        <div className="ext-title">
          <span className="provider-name">{ext.label}</span>
          {ext.kind && <span className="tag">{KIND_LABEL[ext.kind] ?? ext.kind}</span>}
          {ext.parts.length > 0 && <span className="ext-parts">{ext.parts.join(" · ")}</span>}
          {ext.url && !onOpen && (
            <button className="icon-btn ext-link" title={ext.url} onClick={() => openUrl(ext.url!).catch(() => {})}>
              <ExternalLink size={12} />
            </button>
          )}
        </div>
        <p className="ext-desc" title={ext.description}>
          {ext.description}
        </p>
        {ext.note && <p className="provider-note">{ext.note}</p>}
      </SkillOpener>
      <button
        className="switch"
        role="switch"
        aria-checked={ext.enabled}
        aria-label={`${ext.enabled ? "Desativar" : "Ativar"} ${ext.label}`}
        title={ext.canToggle ? (ext.enabled ? "Desativar" : "Ativar") : state}
        disabled={!ext.canToggle || busy}
        onClick={onToggle}
      >
        <span className="switch-knob" />
      </button>
    </li>
  );
}
