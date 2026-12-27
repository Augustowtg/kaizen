# Terra

Aplicativo desktop que fica entre você e os agentes de CLI (Claude Code e outros).
Você abre uma pasta como **workspace**, e o Terra roda o agente dentro dela,
mostra o que ele está fazendo e guarda um to-do do projeto.

Windows primeiro; Linux e macOS depois (o stack já é multiplataforma).

## Stack

- [Tauri 2](https://tauri.app) — app nativo (Rust + WebView)
- React 19 + TypeScript + Vite
- SQLite (`rusqlite`, embutido)

## Rodando

Requisitos: Node 20+, Rust (toolchain MSVC no Windows), WebView2 e, para usar o agente, o `claude` no PATH.

```bash
npm install
npm run tauri dev     # desenvolvimento
npm run tauri build   # instalador
```

## Onde ficam os dados

Um único arquivo SQLite:

- padrão: pasta de dados do app (`%APPDATA%\com.terra.app\terra.sqlite` no Windows)
- ou o caminho na variável de ambiente `TERRA_DB_PATH`

## Telas

- **Navbar**: marca + workspace atual e o caminho dele.
- **Sidebar**: lista de workspaces (abrir pasta, trocar, remover da lista) e, no rodapé, **Config**:
  abre um modal no centro da tela com o provedor e o modelo padrão e, para cada provedor
  (Claude Code, OpenCode, Antigravity), a lista de modelos com o esforço de cada um.
- **Workspace → Sandbox** (primeira aba da mini-navbar):
  - esquerda: histórico do agente (mensagens, ferramentas usadas, resultados) e o input embaixo;
  - direita: to-do com **Active** (In progress / Done) e **Backlog** (todos os itens).
    Cada item tem nome, descrição, tag e data.

Os painéis são arrastáveis: a sidebar e o to-do podem ser alargados pela borda, e o tamanho
fica salvo. Regras completas da interface em [docs/interface.md](docs/interface.md).

## Arquitetura

Dois contextos, iguais no backend e no frontend:

| contexto | Rust (`src-tauri/src`) | React (`src`) | responsabilidade |
|---|---|---|---|
| `app` | `app/` | `app/` | workspaces, to-do, layout |
| `cli` | `cli/` | `cli/` | tudo sobre as CLIs de agentes |
| `shared` | `shared/` | `shared/` | banco, erros, utilitários |

O contexto `cli` usa adaptadores (`cli/adapter.rs`). Cada CLI implementa `CliAdapter`:
quais argumentos usar e como converter cada linha da saída num `AgentEvent` comum
(`text`, `tool_use`, `tool_result`, `result`…). O frontend só conhece `AgentEvent`,
então uma CLI nova entra com um adaptador novo, sem mexer na interface.

Provedores:

| provedor | comando | modelos | esforço |
|---|---|---|---|
| Claude Code | `claude -p --output-format stream-json` | `fable`, `opus`, `sonnet`, `haiku` | `--effort` |
| OpenCode | `opencode run --format json` | `opencode models` | variante: `provedor/modelo#nível` |
| Antigravity | `agy --output-format stream-json -p=…` | `agy models` (precisa de login) | `--effort` |

O adaptador do Claude Code roda `claude -p --output-format stream-json --verbose` na pasta
do workspace, com o prompt pelo stdin, e continua a conversa com `--resume <sessão>`.
Cada evento é salvo no SQLite e enviado para a tela (`agent://message`).
