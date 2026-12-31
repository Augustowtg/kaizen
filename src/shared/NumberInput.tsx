import { useEffect, useState } from "react";

interface Props {
  value: number;
  min: number;
  max: number;
  label: string;
  onCommit: (n: number) => void;
}

/** Número que só grava ao sair do campo ou com Enter, dentro do limite; valor inválido volta ao anterior. */
export function NumberInput({ value, min, max, label, onCommit }: Props) {
  const [draft, setDraft] = useState(String(value));
  useEffect(() => setDraft(String(value)), [value]);
  const commit = () => {
    const typed = Number.parseInt(draft, 10);
    const n = Number.isNaN(typed) ? value : Math.min(max, Math.max(min, typed));
    setDraft(String(n));
    if (n !== value) onCommit(n);
  };
  return (
    <input
      type="number"
      aria-label={label}
      min={min}
      max={max}
      value={draft}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => e.key === "Enter" && commit()}
    />
  );
}
