import { useEffect, useRef, useState } from "react";
import { Compartment, EditorState, type Text } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { Play, Save } from "lucide-react";
import { code as api, type FileContent } from "./api";
import { editorSetup } from "./editorSetup";
import { supportFor, useEditorExtensions, type FileSupport } from "./editorExtensions";
import { grammarFor } from "./languages";
import { runInTerminal } from "./terminals";
import { useRefresh } from "./useRefresh";
import { MarkdownEditor } from "../../shared/MarkdownEditor";
import { useSaveShortcut } from "../../shared/useSaveShortcut";
import { errorText } from "../../shared/format";

interface Props {
  workspaceId: number;
  path: string;
  onDirty: (dirty: boolean) => void;
}

/** Um arquivo aberto. Use com `key` por workspace e caminho. */
export function CodeEditor({ workspaceId, path, onDirty }: Props) {
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  /** O que está no disco, segundo a última leitura ou gravação. */
  const disk = useRef<{ doc: Text; version: string; eol: string } | null>(null);
  const saving = useRef(false);
  const [kind, setKind] = useState<FileContent["kind"] | "loading">("loading");
  const [dirty, setDirty] = useState(false);
  /** O disco mudou e há mudança não salva aqui. */
  const [outdated, setOutdated] = useState(false);
  /** O usuário tentou salvar por cima: precisa escolher. */
  const [conflict, setConflict] = useState(false);
  const [error, setError] = useState<string | null>(null);

  /** Muda a cada edição, para o editor formatado acompanhar o documento. */
  const [, setRevision] = useState(0);

  const extensions = useEditorExtensions();
  /** `null` enquanto as extensões não chegaram. */
  const support: FileSupport | null = extensions.list
    ? supportFor(extensions.list, path)
    : extensions.error
      ? { language: null, commands: [], reason: `Extensões do editor: ${extensions.error}` }
      : null;
  const language = support?.language ?? null;
  const languageNow = useRef(language);
  languageNow.current = language;
  const grammar = useRef(new Compartment());
  /** Markdown usa o editor formatado; o documento continua o mesmo, só escondido. */
  const formatted = language === "markdown";

  // Ativar, desativar ou mudar a extensão troca as cores sem perder o que foi editado.
  useEffect(() => {
    view.current?.dispatch({ effects: grammar.current.reconfigure(grammarFor(language, path)) });
  }, [language, path]);

  useEffect(() => onDirty(dirty), [dirty, onDirty]);
  useEffect(() => () => onDirty(false), [onDirty]);

  const isDirty = () => !!view.current && !!disk.current && !view.current.state.doc.eq(disk.current.doc);

  /** Põe na tela o que veio do disco, descartando o que houver no editor. */
  const show = (file: FileContent) => {
    setKind(file.kind);
    setOutdated(false);
    setConflict(false);
    setDirty(false);
    if (file.kind !== "text") {
      view.current?.destroy();
      view.current = null;
      disk.current = null;
      return;
    }
    const eol = file.content.includes("\r\n") ? "\r\n" : "\n";
    if (view.current) {
      const { state } = view.current;
      const doc = state.toText(file.content);
      disk.current = { doc, version: file.version, eol };
      view.current.dispatch({
        changes: { from: 0, to: state.doc.length, insert: doc },
        selection: { anchor: Math.min(state.selection.main.head, doc.length) },
      });
      return;
    }
    const state = EditorState.create({
      doc: file.content,
      extensions: [
        editorSetup,
        grammar.current.of(grammarFor(languageNow.current, path)),
        EditorView.contentAttributes.of({ "aria-label": path }),
        EditorView.updateListener.of((u) => {
          if (!u.docChanged) return;
          setDirty(isDirty());
          if (languageNow.current === "markdown") setRevision((r) => r + 1);
        }),
      ],
    });
    disk.current = { doc: state.doc, version: file.version, eol };
    view.current = new EditorView({ state, parent: host.current! });
  };

  /** Relê o arquivo: sem mudança não salva, atualiza a tela; com, só avisa. */
  const sync = async () => {
    const before = disk.current?.version;
    try {
      const file = await api.read(workspaceId, path);
      // Uma gravação ou outra leitura passou na frente: esta já está velha.
      if (saving.current || disk.current?.version !== before) return;
      setError(null);
      if (file.kind === "text" && file.version === before) setOutdated(false);
      else if (isDirty()) setOutdated(true);
      else show(file);
    } catch (e) {
      setError(errorText(e));
    }
  };

  useEffect(() => {
    let alive = true;
    api
      .read(workspaceId, path)
      .then((file) => alive && show(file))
      .catch((e) => alive && setError(errorText(e)));
    return () => {
      alive = false;
      view.current?.destroy();
      view.current = null;
      disk.current = null;
    };
  }, [workspaceId, path]);

  useRefresh(() => void sync());

  const save = async (force = false) => {
    const current = disk.current;
    if (!view.current || !current || saving.current || (!force && !isDirty())) return;
    const { doc } = view.current.state;
    saving.current = true;
    setError(null);
    try {
      const content = doc.sliceString(0, doc.length, current.eol);
      const result = await api.write(workspaceId, path, content, current.version, force);
      if (result.status === "conflict") {
        setConflict(true);
        return;
      }
      disk.current = { doc, version: result.version, eol: current.eol };
      setConflict(false);
      setOutdated(false);
      setDirty(isDirty());
    } catch (e) {
      setError(errorText(e));
    } finally {
      saving.current = false;
    }
  };
  useSaveShortcut(true, () => void save());

  /** Leva ao documento só o trecho que mudou no editor formatado. */
  const edit = (next: string) => {
    if (!view.current) return;
    const old = view.current.state.doc.toString();
    let from = 0;
    while (from < old.length && old[from] === next[from]) from++;
    let same = 0;
    const max = Math.min(old.length, next.length) - from;
    while (same < max && old[old.length - 1 - same] === next[next.length - 1 - same]) same++;
    view.current.dispatch({ changes: { from, to: old.length - same, insert: next.slice(from, next.length - same) } });
  };

  /** Salva antes: o comando lê o arquivo do disco. Sem conseguir salvar, não roda. */
  const run = async (command: string) => {
    if (isDirty()) {
      await save();
      if (isDirty()) return;
    }
    try {
      await runInTerminal(workspaceId, command);
    } catch (e) {
      setError(errorText(e));
    }
  };

  const reload = () => api.read(workspaceId, path).then(show, (e) => setError(errorText(e)));

  return (
    <div className="code-file">
      <header className="code-head">
        <span className="code-path" title={path}>
          {path}
        </span>
        {dirty && (
          <span className="tab-unsaved" role="img" aria-label="mudanças não salvas" title="Mudanças não salvas">
            •
          </span>
        )}
        <span className="grow" />
        {kind === "text" &&
          support?.commands.map((c) => (
            <button
              key={`${c.label} ${c.command}`}
              className="btn-ghost"
              title={dirty ? `Salvar e executar: ${c.command}` : c.command}
              onClick={() => void run(c.command)}
            >
              <Play size={13} /> {c.label}
            </button>
          ))}
        <button className="btn-primary" disabled={!dirty} onClick={() => void save()} title="Salvar (Ctrl+S)">
          <Save size={14} /> Salvar
        </button>
      </header>
      {error && <p className="inline-error">{error}</p>}
      {kind === "text" && support?.reason && (
        <div className="code-notice" role="status">
          <span>{support.reason}</span>
        </div>
      )}
      {conflict ? (
        <div className="code-notice" role="alert">
          <span>O arquivo mudou no disco depois que você o abriu. Nada foi salvo.</span>
          <button className="btn-ghost" onClick={() => void save(true)}>
            Sobrescrever com o meu
          </button>
          <button className="btn-ghost" onClick={reload}>
            Descartar o meu e recarregar
          </button>
          <button className="btn-ghost" onClick={() => setConflict(false)}>
            Cancelar
          </button>
        </div>
      ) : (
        outdated && (
          <div className="code-notice" role="status">
            <span>O arquivo mudou no disco. Ao salvar, você escolhe o que manter.</span>
          </div>
        )
      )}
      {(kind === "binary" || kind === "tooLarge") && (
        <p className="code-empty">
          {kind === "binary"
            ? "Arquivo binário ou fora de UTF-8: não dá para abrir no editor."
            : "Arquivo grande demais para o editor (mais de 2 MB)."}
        </p>
      )}
      <div className="code-editor" ref={host} hidden={kind !== "text" || !support || formatted} />
      {kind === "text" && formatted && view.current && (
        <div className="code-markdown">
          <MarkdownEditor value={view.current.state.doc.toString()} onChange={edit} label={path} />
        </div>
      )}
    </div>
  );
}
