import { useEffect, useRef } from "react";
import { slash, slashName, type SlashCommand } from "../../cli/slash";
import { useEffect as useSlashEffect, useState } from "react";

/** Caixa de input do terraforme: título com provedor e modelo, status à direita. */
export function TfInput({
  provider,
  model,
  status,
  statusKind,
  value,
  insert,
  placeholder,
  disabled,
  onChange,
  onSubmit,
  onSlash,
}: {
  provider: string;
  model: string;
  status: string;
  statusKind: "idle" | "busy" | "off" | "err";
  value: string;
  insert: boolean;
  placeholder: string;
  disabled?: boolean;
  onChange: (value: string) => void;
  onSubmit: () => void;
  onSlash?: (name: string) => boolean;
}) {
  const area = useRef<HTMLTextAreaElement>(null);
  const [commands, setCommands] = useState<SlashCommand[]>([]);
  const slashOpen = insert && value.trimStart().startsWith("/") && !value.trim().includes(" ");

  useSlashEffect(() => {
    if (!slashOpen) {
      setCommands([]);
      return;
    }
    slash.list(value.trim()).then(setCommands).catch(() => setCommands([]));
  }, [slashOpen, value]);

  useEffect(() => {
    if (insert) area.current?.focus();
  }, [insert]);

  return (
    <div className={`tf-input${insert ? " is-insert" : ""}`}>
      <div className="tf-input-title">
        <span className="tf-pill">{provider}</span>
        <span>{model}</span>
        <span className={`tf-status is-${statusKind}`}>{status}</span>
      </div>
      <textarea
        ref={area}
        rows={3}
        value={value}
        placeholder={placeholder}
        readOnly={!insert || disabled}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (!insert) return;
          if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
            e.preventDefault();
            const name = slashName(value);
            if (name && onSlash?.(name)) return;
            onSubmit();
          }
        }}
      />
      {slashOpen && commands.length > 0 && (
        <div className="slash-list" role="listbox" aria-label="Comandos">
          {commands.map((c) => (
            <button key={c.name} className="slash-item" onClick={() => onSlash?.(c.name)}>
              <strong>/{c.name}</strong>
              <span>{c.description}</span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
