/** Pedido de abrir uma aba no workspace (vem de Config). O id é `skill:<pasta>` ou `agent:<id>`. */
const EVENT = "terra:open-tab";

export const skillTab = (dir: string) => `skill:${dir}`;
export const agentTab = (id: string) => `agent:${id}`;

const open = (tab: string) => window.dispatchEvent(new CustomEvent<string>(EVENT, { detail: tab }));

export const openSkill = (dir: string) => open(skillTab(dir));
export const openAgent = (id: string) => open(agentTab(id));

export function onOpenTab(cb: (tab: string) => void): () => void {
  const fn = (e: Event) => cb((e as CustomEvent<string>).detail);
  window.addEventListener(EVENT, fn);
  return () => window.removeEventListener(EVENT, fn);
}

/** O que a barra de abas mostra de um documento aberto. */
export interface DocTabState {
  title: string;
  dirty: boolean;
}
