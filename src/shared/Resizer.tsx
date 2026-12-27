import { useRef } from "react";

interface Props {
  /** Largura atual do painel, em px. */
  value: number;
  min: number;
  /** Calculado na hora do arraste, porque depende do tamanho da janela. */
  max: () => number;
  /** 1: arrastar para a direita aumenta o painel. -1: arrastar para a esquerda aumenta. */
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

/** Alça vertical para redimensionar um painel com o mouse ou com as setas do teclado. */
export function Resizer({ value, min, max, direction, onChange, onCommit, onReset, label, className }: Props) {
  const drag = useRef<{ x: number; start: number; last: number } | null>(null);
  const clamp = (px: number) => Math.round(Math.min(Math.max(px, min), Math.max(min, max())));

  const onPointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    drag.current = { x: e.clientX, start: value, last: value };
    document.body.classList.add("is-resizing");
  };

  const onPointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    if (!d) return;
    d.last = clamp(d.start + (e.clientX - d.x) * direction);
    onChange(d.last);
  };

  const end = (e: React.PointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    if (!d) return;
    drag.current = null;
    e.currentTarget.releasePointerCapture(e.pointerId);
    document.body.classList.remove("is-resizing");
    if (d.last !== d.start) onCommit(d.last);
  };

  const onKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    const sign = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
    if (!sign) return;
    e.preventDefault();
    onCommit(clamp(value + sign * direction * STEP));
  };

  return (
    <div
      className={`resizer${className ? ` ${className}` : ""}`}
      role="separator"
      aria-orientation="vertical"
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
