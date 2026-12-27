# Interface do Terra

Regras da interface. Toda tela nova segue estas regras.

## 1. Painéis arrastáveis

A interface é dinâmica: os painéis lado a lado podem ser alargados ou estreitados
arrastando a borda entre eles.

| painel | onde arrastar | padrão | mínimo | máximo |
|---|---|---|---|---|
| Sidebar | borda direita da sidebar | 232 px | 180 px | 480 px, e sempre sobram 640 px para o workspace |
| To-do (Sandbox) | borda esquerda do to-do | 420 px | 300 px | o painel do agente fica com pelo menos 380 px |

Como funciona:

- **Arrastar** a borda muda a largura. A linha da borda fica na cor de destaque ao passar o mouse.
- **Duplo clique** na borda volta ao tamanho padrão.
- **Teclado**: com a borda em foco (Tab), as setas ← e → mudam a largura de 16 em 16 px.
- O tamanho fica salvo no SQLite (configurações, campo `layout`) e volta igual quando o app abre de novo.
- Se a janela ficar pequena, o CSS limita a largura sozinho (`clamp`), sem esconder o painel vizinho.

Para criar um painel arrastável novo:

1. Adicione o campo da largura em `Layout` (`src-tauri/src/app/settings.rs` e `src/app/types.ts`).
2. No componente, use `usePanelWidth("campo", padrão)` (`src/app/settings/usePanelWidth.ts`).
3. Passe a largura para o CSS como variável (`style={{ "--x-w": ... }}`) e limite com `clamp()`.
4. Coloque um `<Resizer>` (`src/shared/Resizer.tsx`) na borda, com `direction={1}` se o painel
   cresce para a direita ou `direction={-1}` se cresce para a esquerda.

## 2. Config no centro da tela

O botão **Config**, no rodapé da sidebar, abre as configurações num modal **no centro da tela**,
com o fundo escurecido.

- Fecha com **Esc**, com o **×** ou clicando fora do modal.
- No topo fica o **Padrão**: o provedor e o modelo usados pelo input do Sandbox.
- Embaixo ficam os **Provedores** (Claude Code, OpenCode, Antigravity). Clicando num deles,
  aparece a lista de modelos e o **esforço** de cada modelo.
- Diálogos novos seguem o mesmo padrão: centralizados, renderizados em `document.body`
  (`createPortal`) e fecháveis com Esc.

## 3. Layout geral

```
┌─────────────────────────── navbar ───────────────────────────┐
│ sidebar ┊ mini-navbar (Sandbox, …)                           │
│         ┊ ┌──────────── agente ───────────┐┊┌──── to-do ────┐ │
│ work-   ┊ │ histórico                     │┊│ Active        │ │
│ spaces  ┊ │                               │┊│ Backlog       │ │
│         ┊ │ input                         │┊│               │ │
│ Config  ┊ └───────────────────────────────┘┊└───────────────┘ │
└──────────────────────────────────────────────────────────────┘
           ┊ = borda arrastável
```

- O input quebra linha quando o painel do agente fica estreito; nenhum botão some.
