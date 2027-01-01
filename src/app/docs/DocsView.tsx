import { useEffect, useState } from "react";
import { code, type Entry } from "../code/api";
import { MarkdownEditor } from "../../shared/MarkdownEditor";
import { errorText } from "../../shared/format";

/** Aba Docs: à esquerda `docs/`, à direita o `.md` aberto. */
export function DocsView({ workspaceId }: { workspaceId: number }) {
  const [dir, setDir] = useState("docs");
  const [list, setList] = useState<Entry[]>([]);
  const [file, setFile] = useState<string | null>(null);
  const [body, setBody] = useState("");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setError(null);
    code
      .list(workspaceId, dir)
      .then(setList)
      .catch((e) => {
        setList([]);
        setError(dir === "docs" ? "Não há pasta docs/ neste workspace." : errorText(e));
      });
  }, [workspaceId, dir]);

  const open = async (entry: Entry) => {
    if (entry.dir) {
      setDir(entry.path);
      setFile(null);
      setBody("");
      return;
    }
    if (!entry.name.endsWith(".md")) return;
    setError(null);
    try {
      const content = await code.read(workspaceId, entry.path);
      if (content.kind !== "text") {
        setError("Este arquivo não abre como texto.");
        return;
      }
      setFile(entry.path);
      setBody(content.content);
    } catch (e) {
      setError(errorText(e));
    }
  };

  const up = () => {
    if (dir === "docs") return;
    const parent = dir.split("/").slice(0, -1).join("/") || "docs";
    setDir(parent);
    setFile(null);
  };

  return (
    <div className="docs-view">
      <aside className="docs-list">
        {dir !== "docs" && (
          <button className="docs-item" onClick={up}>
            ← {dir}
          </button>
        )}
        {list.map((entry) => (
          <button
            key={entry.path}
            className="docs-item"
            aria-current={file === entry.path}
            onClick={() => void open(entry)}
          >
            {entry.dir ? "📁" : "📄"} {entry.name}
          </button>
        ))}
      </aside>
      <div className="tf-main">
        {error && <p className="inline-error">{error}</p>}
        {file ? <MarkdownEditor value={body} readOnly label={file} /> : <p className="code-empty">Escolha um `.md` em docs/.</p>}
      </div>
    </div>
  );
}
