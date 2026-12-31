import { groupModels } from "./models";
import type { Model } from "./types";

/**
 * Opções de modelo para um `<select>`. Os modelos ficam embaixo do provedor (OpenCode)
 * ou da família (Claude Code) num `<optgroup>`: o nome aparece, mas não é selecionável.
 */
export function ModelOptions({ provider, models, error }: { provider: string; models: Model[]; error?: string }) {
  return (
    <>
      {error && (
        <option disabled value="__erro" title={error}>
          Falha ao listar: {error}
        </option>
      )}
      {groupModels(provider, models).map((g) => {
        const options = g.models.map((m) => (
          <option key={m.id} value={m.id} title={m.id}>
            {m.label}
            {m.alias ? " · padrão" : ""}
          </option>
        ));
        return g.label ? (
          <optgroup key={g.label} label={g.label}>
            {options}
          </optgroup>
        ) : (
          options
        );
      })}
    </>
  );
}
