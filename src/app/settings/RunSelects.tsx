import { useEffect } from "react";
import { useSettings } from "./SettingsContext";
import { ModelOptions } from "../../cli/ModelOptions";
import { TERRA_PROVIDER } from "../team/agents";

export interface ProviderOption {
  id: string;
  label: string;
  installed: boolean;
}

/** Provedor de um agente. */
export function ProviderSelect({
  providers,
  value,
  inheritLabel,
  onChange,
}: {
  providers: ProviderOption[];
  value: string;
  /** Com rótulo, mostra a opção "herdar" (valor vazio → `null`). */
  inheritLabel?: string;
  onChange: (p: string | null) => void;
}) {
  return (
    <select value={value} onChange={(e) => onChange(e.target.value || null)}>
      {inheritLabel && <option value="">{inheritLabel}</option>}
      {providers.map((p) => (
        <option key={p.id} value={p.id}>
          {p.label}
          {p.installed ? "" : " (não instalado)"}
        </option>
      ))}
    </select>
  );
}

/** Modelo de um agente, na lista do provedor. */
export function ModelSelect({
  provider,
  value,
  inheritLabel,
  onChange,
}: {
  provider: string;
  value: string | null;
  inheritLabel: string;
  onChange: (m: string | null) => void;
}) {
  const { models, loadModels, modelLabel } = useSettings();
  const isTerra = provider === TERRA_PROVIDER.id;
  const list = isTerra ? { status: "ready" as const, models: [], error: undefined } : models(provider);

  useEffect(() => {
    if (provider && !isTerra) loadModels(provider);
  }, [provider, isTerra, loadModels]);

  return (
    <select value={value ?? ""} disabled={isTerra} onChange={(e) => onChange(e.target.value || null)}>
      <option value="">{isTerra ? "definido pelo Terra" : inheritLabel}</option>
      {value && !list.models.some((m) => m.id === value) && <option value={value}>{modelLabel(provider, value)}</option>}
      <ModelOptions provider={provider} models={list.models} error={list.error} />
    </select>
  );
}
