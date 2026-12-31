import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { ask } from "@tauri-apps/plugin-dialog";
import { FitAddon } from "@xterm/addon-fit";
import { Terminal } from "@xterm/xterm";
import "@xterm/xterm/css/xterm.css";
import { errorText } from "../../shared/format";

interface Instance {
  term: Terminal;
  fit: FitAddon;
  element: HTMLDivElement;
  /** O shell terminou (ou não abriu): Enter abre outro. */
  ended: boolean;
  /** A última abertura do shell. */
  ready: Promise<void>;
  /** Há algo digitado e ainda não enviado. */
  typed: boolean;
}

/** Um terminal por workspace, fora do React: trocar de modo ou de workspace não apaga a tela nem o shell. */
const instances = new Map<number, Instance>();
let listening: Promise<unknown> | null = null;

const listenOnce = () =>
  (listening ??= listen<{ workspaceId: number; data: string | null }>("term://output", ({ payload }) => {
    const t = instances.get(payload.workspaceId);
    if (!t) return;
    if (payload.data !== null) return t.term.write(payload.data);
    t.ended = true;
    t.term.write("\r\n[o terminal encerrou. Enter abre outro]\r\n");
  }));

async function start(workspaceId: number, t: Instance) {
  t.ended = false;
  t.typed = false;
  const size = () => ({ workspaceId, cols: t.term.cols, rows: t.term.rows });
  try {
    await listenOnce();
    // Já estava aberto (a tela foi recarregada): só acerta o tamanho.
    if (!(await invoke<boolean>("term_open", size()))) await invoke("term_resize", size());
  } catch (e) {
    t.ended = true;
    t.term.write(`${errorText(e)}\r\n[Enter tenta de novo]\r\n`);
  }
}

/** Respostas que o xterm manda sozinho (posição do cursor, foco) e apagar não contam como digitação. */
const SILENT = /^(\x1b\[(\d+;\d+R|I|O|[?>][\d;]*c)|\x7f)$/;

/** Depois de `data`, a linha do shell tem algo não enviado? Enter, Ctrl+C e Esc a esvaziam. */
function stillTyped(typed: boolean, data: string) {
  if (SILENT.test(data)) return typed;
  if (data === "\x1b") return false;
  const sent = Math.max(data.lastIndexOf("\r"), data.lastIndexOf("\x03"));
  return sent < 0 || sent < data.length - 1;
}

function create(workspaceId: number): Instance {
  const term = new Terminal({
    cursorBlink: true,
    fontFamily: '"Cascadia Code", "Cascadia Mono", Consolas, monospace',
    fontSize: 12.5,
    theme: { background: "#12110f", foreground: "#ebe5dc", cursor: "#ebe5dc", selectionBackground: "#5a3a2a" },
  });
  const fit = new FitAddon();
  term.loadAddon(fit);
  const element = document.createElement("div");
  element.className = "terminal-screen";
  const t: Instance = { term, fit, element, ended: false, ready: Promise.resolve(), typed: false };

  term.onData((data) => {
    if (!t.ended) {
      t.typed = stillTyped(t.typed, data);
      void invoke("term_write", { workspaceId, data });
    } else if (data === "\r") t.ready = start(workspaceId, t);
  });
  term.onResize(({ cols, rows }) => void invoke("term_resize", { workspaceId, cols, rows }));
  // Como no Windows Terminal: Ctrl+C copia quando há seleção e Ctrl+V cola.
  term.attachCustomKeyEventHandler((e) => {
    if (e.type !== "keydown" || !e.ctrlKey || e.altKey) return true;
    const key = e.key.toLowerCase();
    if (key === "v") return false;
    if (key !== "c" || !term.hasSelection()) return true;
    e.preventDefault();
    void navigator.clipboard.writeText(term.getSelection());
    term.clearSelection();
    return false;
  });
  return t;
}

/** Mostra o terminal do workspace em `host`, abrindo o shell na primeira vez. Devolve o desligamento. */
export function attachTerminal(workspaceId: number, host: HTMLElement): () => void {
  const found = instances.get(workspaceId);
  const t = found ?? create(workspaceId);
  instances.set(workspaceId, t);
  host.appendChild(t.element);
  if (!found) t.term.open(t.element);
  const fit = () => host.clientWidth && host.clientHeight && t.fit.fit();
  fit();
  if (!found) t.ready = start(workspaceId, t);
  const watch = new ResizeObserver(fit);
  watch.observe(host);
  return () => {
    watch.disconnect();
    t.element.remove();
  };
}

/** Digita `command` no terminal do workspace; se ele estiver ocupado, pergunta antes. */
export async function runInTerminal(workspaceId: number, command: string) {
  const t = instances.get(workspaceId);
  if (!t) return;
  if (t.ended) t.ready = start(workspaceId, t);
  await t.ready;
  const busy = (await invoke<boolean>("term_busy", { workspaceId }))
    ? "Há um programa rodando no terminal."
    : t.typed
      ? "Há texto digitado e não enviado no terminal."
      : null;
  if (busy && !(await ask(`${busy} Digitar "${command}" mesmo assim?`, { title: "Terra", kind: "warning" }))) return;
  await invoke("term_run", { workspaceId, command });
  t.typed = false;
  t.term.focus();
}

/** Workspace removido: o backend encerra o shell; aqui sai a tela. */
export function disposeTerminal(workspaceId: number) {
  instances.get(workspaceId)?.term.dispose();
  instances.delete(workspaceId);
}
