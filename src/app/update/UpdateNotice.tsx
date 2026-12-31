import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Download, X } from "lucide-react";
import { MarkdownEditor } from "../../shared/MarkdownEditor";
import { useAppUpdate } from "./useAppUpdate";

/** "Atualização x.y.z" no rodapé da sidebar; clicar abre as notas e o botão Atualizar. */
export function UpdateNotice({ collapsed }: { collapsed: boolean }) {
  const { update, phase, error, install } = useAppUpdate();
  const [open, setOpen] = useState(false);
  const panel = useRef<HTMLDivElement>(null);
  const shown = open && !!update;

  useEffect(() => {
    if (!shown) return;
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    window.addEventListener("keydown", onKey);
    panel.current?.focus();
    return () => window.removeEventListener("keydown", onKey);
  }, [shown]);

  if (!update) return null;

  const label = `Atualização ${update.version}`;
  const busy = phase.step !== "idle";
  const action =
    phase.step === "downloading"
      ? `Baixando${phase.percent === null ? "…" : ` ${phase.percent}%`}`
      : phase.step === "installing"
        ? "Instalando…"
        : "Atualizar";

  return (
    <>
      {collapsed ? (
        <button className="icon-btn side-update-icon" title={label} aria-label={label} onClick={() => setOpen(true)}>
          <Download size={15} />
        </button>
      ) : (
        <button className="side-update" onClick={() => setOpen(true)}>
          <Download size={15} />
          <span>{label}</span>
        </button>
      )}
      {shown &&
        createPortal(
          <div className="modal-backdrop" onMouseDown={(e) => e.target === e.currentTarget && setOpen(false)}>
            <div className="config update" ref={panel} role="dialog" aria-modal="true" aria-label={label} tabIndex={-1}>
              <header className="config-head">
                <span>{label}</span>
                <button className="icon-btn" title="Fechar (Esc)" onClick={() => setOpen(false)}>
                  <X size={15} />
                </button>
              </header>
              <div className="update-notes">
                <MarkdownEditor value={update.body || "Esta versão não tem notas."} readOnly label="Notas da versão" />
              </div>
              <footer className="update-foot">
                {error && (
                  <p className="inline-error" role="alert">
                    {error}
                  </p>
                )}
                <span className="update-hint">O Terra fecha para instalar e abre de novo. Seus dados ficam.</span>
                <button className="btn-primary" disabled={busy} onClick={() => void install()}>
                  {action}
                </button>
              </footer>
            </div>
          </div>,
          document.body,
        )}
    </>
  );
}
