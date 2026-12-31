import { useEffect, useRef } from "react";
import { CodeEditor } from "./CodeEditor";
import { attachTerminal } from "./terminals";
import { usePanelWidth } from "../settings/usePanelWidth";
import { Resizer } from "../../shared/Resizer";

const TERMINAL = { initial: 240, min: 100 };
/** Altura mínima que sobra para o editor. */
const EDITOR_MIN = 140;

interface Props {
  workspaceId: number;
  /** Arquivo aberto, escolhido na árvore da sidebar. */
  file: string | null;
  onDirty: (dirty: boolean) => void;
}

/** Editor em cima, terminal embaixo. */
export function CodeView({ workspaceId, file, onDirty }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const screen = useRef<HTMLDivElement>(null);
  const height = usePanelWidth("terminalHeight", TERMINAL.initial);

  useEffect(() => attachTerminal(workspaceId, screen.current!), [workspaceId]);

  return (
    <div className="code-view" ref={box} style={{ "--term-h": `${height.width}px` } as React.CSSProperties}>
      {file ? (
        <CodeEditor key={`${workspaceId}:${file}`} workspaceId={workspaceId} path={file} onDirty={onDirty} />
      ) : (
        <p className="code-empty">Escolha um arquivo na árvore à esquerda.</p>
      )}
      <Resizer
        className="resizer-terminal"
        axis="y"
        label="Altura do terminal"
        value={height.width}
        min={TERMINAL.min}
        max={() => (box.current?.clientHeight ?? window.innerHeight) - EDITOR_MIN}
        direction={-1}
        onChange={height.setLive}
        onCommit={height.commit}
        onReset={height.reset}
      />
      <section className="terminal" aria-label="Terminal">
        <div className="terminal-host" ref={screen} />
      </section>
    </div>
  );
}
