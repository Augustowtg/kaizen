import { useRef } from "react";

interface Props {
  /** Largura atual do painel, em px. */
  value: number;
  min: number;
  /** Calculado na hora do arraste, porque depende do tamanho da janela. */
  max: () => number;
  /** "x" (padrão) ajusta largura; "y", altura. */
  axis?: "x" | "y";
  /** 1: arrastar para a direita (ou para baixo) aumenta o painel. -1: para a esquerda (ou para cima). */
  direction: 1 | -1;
  /** Durante o arraste (não grava). */
  onChange: (px: number) => void;
  /** Ao soltar (grava). */
  onCommit: (px: number) => void;
  /** Duplo clique volta ao tamanho padrão. */
  onReset: () => void;
  label: string;
  className?: string;
}

const STEP = 16;

/** Alça na borda de um painel, para redimensionar com o mouse ou com as setas do teclado. */
export function Resizer({ value, min, max, axis = "x", direction, onChange, onCommit, onReset, label, className }: Props) {
  const at = (e: React.PointerEvent) => (axis === "x" ? e.clientX : e.clientY);
  const resizing = axis === "x" ? "is-resizing" : "is-resizing-row";
  const drag = useRef<{ x: number; start: number; last: number } | null>(null);
  const clamp = (px: number) => Math.round(Math.min(Math.max(px, min), Math.max(min, max())));

  const onPointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    // A largura salva pode ser maior que a mostrada (janela diminuiu): parte do que está na tela.
    const start = clamp(value);
    drag.current = { x: at(e), start, last: start };
    document.body.classList.add("is-resizing", resizing);
  };

  const onPointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    if (!d) return;
    d.last = clamp(d.start + (at(e) - d.x) * direction);
    onChange(d.last);
  };

  const end = (e: React.PointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    if (!d) return;
    drag.current = null;
    e.currentTarget.releasePointerCapture(e.pointerId);
    document.body.classList.remove("is-resizing", "is-resizing-row");
    if (d.last !== d.start) onCommit(d.last);
  };

  const onKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    const [more, less] = axis === "x" ? ["ArrowRight", "ArrowLeft"] : ["ArrowDown", "ArrowUp"];
    const sign = e.key === more ? 1 : e.key === less ? -1 : 0;
    if (!sign) return;
    e.preventDefault();
    onCommit(clamp(clamp(value) + sign * direction * STEP));
  };

  return (
    <div
      className={`resizer${className ? ` ${className}` : ""}`}
      role="separator"
      aria-orientation={axis === "x" ? "vertical" : "horizontal"}
      aria-label={label}
      aria-valuenow={Math.round(value)}
      aria-valuemin={min}
      tabIndex={0}
      title={`${label} — arraste para ajustar, duplo clique para o padrão`}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={end}
      onPointerCancel={end}
      onDoubleClick={onReset}
      onKeyDown={onKeyDown}
    />
  );
}
