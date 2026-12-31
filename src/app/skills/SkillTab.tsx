import { useEffect, useState } from "react";
import { Save } from "lucide-react";
import { skills as api } from "../api";
import type { SkillDoc } from "../types";
import { MarkdownEditor } from "../../shared/MarkdownEditor";
import { errorText } from "../../shared/format";
import { useSaveShortcut } from "../../shared/useSaveShortcut";
import { skillTab, type DocTabState } from "../workspace/openTab";

interface Props {
  dir: string;
  /** Aba visível: só ela responde ao Ctrl+S. */
  active: boolean;
  onState: (tab: string, state: DocTabState) => void;
}

const same = (a: SkillDoc, b: SkillDoc) => JSON.stringify(a) === JSON.stringify(b);

/** Editor de uma skill: Versão, Título e Resumo (frontmatter), o corpo do SKILL.md e os outros .md da pasta. */
export function SkillTab({ dir, active, onState }: Props) {
  const [saved, setSaved] = useState<SkillDoc | null>(null);
  const [draft, setDraft] = useState<SkillDoc | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    api
      .read(dir)
      .then((d) => {
        setSaved(d);
        setDraft(d);
      })
      .catch((e) => setError(errorText(e)));
  }, [dir]);

  const dirty = !!saved && !!draft && !same(saved, draft);
  const title = saved?.name || dir;
  useEffect(() => onState(skillTab(dir), { title, dirty }), [dir, title, dirty, onState]);

  const save = async () => {
    if (!draft || !dirty || busy) return;
    setBusy(true);
    setError(null);
    try {
      const next = await api.save(draft);
      setSaved(next);
      setDraft(next);
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };
  useSaveShortcut(active, save);

  if (!draft) {
    return <div className="skill-tab">{error ? <p className="inline-error">{error}</p> : <p className="provider-note">Abrindo…</p>}</div>;
  }

  const set = <K extends keyof SkillDoc>(k: K, v: SkillDoc[K]) => setDraft((d) => (d ? { ...d, [k]: v } : d));
  const setFile = (path: string, content: string) =>
    setDraft((d) => (d ? { ...d, files: d.files.map((f) => (f.path === path ? { ...f, content } : f)) } : d));

  return (
    <div className="skill-tab">
      <div className="skill-doc">
        <header className="skill-head">
          <div className="skill-head-main">
            <span className="skill-location" title={draft.location}>
              {draft.location}
            </span>
            {error && <p className="inline-error">{error}</p>}
          </div>
          <button className="btn-primary" disabled={!dirty || busy} onClick={save} title="Salvar (Ctrl+S)">
            <Save size={14} /> {busy ? "Salvando…" : "Salvar"}
          </button>
        </header>

        <div className="skill-fields">
          <label className="skill-field skill-field-version">
            <span>Versão</span>
            <input value={draft.version} placeholder="sem versão" onChange={(e) => set("version", e.target.value)} />
          </label>
          <label className="skill-field">
            <span>Título</span>
            <input value={draft.name} onChange={(e) => set("name", e.target.value)} />
          </label>
          <label className="skill-field skill-field-wide">
            <span>Resumo</span>
            <textarea rows={3} value={draft.description} onChange={(e) => set("description", e.target.value)} />
          </label>
        </div>

        <section className="skill-file">
          <h3 className="skill-file-name">SKILL.md</h3>
          <MarkdownEditor label="Corpo do SKILL.md" value={draft.body} onChange={(v) => set("body", v)} />
        </section>

        {draft.files.map((f) => (
          <section key={f.path} className="skill-file">
            <h3 className="skill-file-name">{f.path}</h3>
            <MarkdownEditor label={f.path} value={f.content} onChange={(v) => setFile(f.path, v)} />
          </section>
        ))}
      </div>
    </div>
  );
}
