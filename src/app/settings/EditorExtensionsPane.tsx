import { useEditorExtensions } from "../code/editorExtensions";

/** Editor → Extensões do editor: o que cada pasta de `terraforme\extensions` atende, e o liga/desliga. */
export function EditorExtensionsPane() {
  const { list, error, setEnabled } = useEditorExtensions();

  return (
    <section className="config-section">
      <h3>Extensões do editor</h3>
      <p className="provider-note">
        Cores e comandos do modo código. Cada uma é uma pasta com um <code>extension.json</code>; a que você alterar não é
        sobrescrita.
      </p>
      {error && <p className="provider-note is-error">{error}</p>}
      {list === null && !error && <p className="provider-note">Lendo…</p>}
      <ul className="ext-list">
        {list?.map((e) => (
          <li key={e.id} className={`ext${e.enabled ? " is-on" : ""}`}>
            <div className="ext-main">
              <div className="ext-title">
                <span className="provider-name">{e.name}</span>
                <span className="ext-parts">{e.files.map((f) => `.${f}`).join(" ")}</span>
              </div>
              <p className="ext-desc" title={e.commands.map((c) => `${c.label}: ${c.command}`).join("\n")}>
                {e.commands.length > 0 ? e.commands.map((c) => c.label).join(" · ") : "Só cores"}
              </p>
              <p className="ext-desc" title={e.dir}>
                {e.dir}
              </p>
              {e.error && <p className="provider-note is-error">Manifesto inválido: {e.error}</p>}
            </div>
            <button
              className="switch"
              role="switch"
              aria-checked={e.enabled}
              aria-label={`${e.enabled ? "Desativar" : "Ativar"} ${e.name}`}
              title={e.enabled ? "Desativar" : "Ativar"}
              onClick={() => void setEnabled(e.id, !e.enabled)}
            >
              <span className="switch-knob" />
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
