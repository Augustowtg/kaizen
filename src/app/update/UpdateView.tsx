import { MarkdownEditor } from "../../shared/MarkdownEditor";
import type { useAppUpdate } from "./useAppUpdate";

/** Aba Atualização: notas da versão nova e o botão para instalar. */
export function UpdateView({ updater }: { updater: ReturnType<typeof useAppUpdate> }) {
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
