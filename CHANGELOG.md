# Changelog

Todas as mudanças relevantes do Terra. O formato segue o
[Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e o projeto usa
[Versionamento Semântico](https://semver.org/lang/pt-BR/).

O trecho de cada versão é o texto da release no GitHub.

## [Unreleased]

## [0.1.7] - 2027-01-01

Atualização da main.

## [0.1.6] - 2027-01-01

### Corrigido

- A barra de abas segue o terraforme: abas à esquerda, Sair no canto direito e fundo vermelho no Sair depois do Esc.

## [0.1.5] - 2027-01-01

Atualização da main.

## [0.1.4] - 2027-01-01

### Alterado

- A aba Chat do app e o `kaizen` no terminal seguem a tela do terraforme: linha de status, modo, `i` para escrever e a lista do Teams.

## [0.1.3] - 2027-01-01

### Alterado

- A interface do app segue as abas e o tema Catppuccin Mocha do terraforme: Chat, Teams, Terminal, Docs, Consumo, Extensões, Orquestrador e Configurações.
- A aba Teams chama o Diretor e os bots, inclusive com Cursor, Antigravity e OpenCode. O `/` no Chat lista os comandos `/clear`, `/model`, `/login` e `/usage`.

## [0.1.2] - 2027-01-01

### Alterado

- Cada PR aceito na `main` ganha a próxima tag e a release dessa tag. O commit da versão não cria outra tag.
- O teste de `kaizen version` confere a versão do crate, e não um número fixo.

## [0.1.1] - 2026-12-31

### Adicionado

- Chat Teams na CLI `kaizen`: Geral, bots, troca de conversa e a config de cada bot (ativo, provedor e modelo). Enviar um pedido ainda não chama o modelo.

### Alterado

- Depois que o CI da `main` passa, se houver mudanças que a última tag ainda não tem, a versão sobe o patch e a release publica sozinha. Uma tag já existente não é republicada.

## [0.1.0] - 2026-12-31

O backend passou a um workspace Cargo. A interface continua em `src/` e o Tauri em `src-tauri` só delega. O Cursor CLI entra junto de OpenCode e Antigravity.

### Adicionado

- Provedor Cursor: a CLI `agent` entra no mesmo fluxo de tarefas, Divisor, YoLo e lista de modelos das outras CLIs. Roda `agent -p --output-format stream-json --trust`, com o prompt no argumento, e continua a conversa com `--resume`. Os modelos vêm de `agent models`. YoLo e o modo padrão de escrita usam `--force`; o Divisor em só leitura usa `--mode ask`. A CLI não tem ajuste de esforço.
- Instalação no Windows com um comando, no PowerShell ou no Git Bash. `TERRA_REF` escolhe a versão.
- Depois de instalar, o comando `terra` fica no PATH do usuário. Se outro `terra` já estiver no PATH, o instalador avisa.

### Alterado

- Workspace Cargo com os pacotes `base` (banco, erros e tipos comuns), `cli` (adaptadores das CLIs, processo, modelos e cota), `agente` (prompts e regras: Divisor, tarefas, YoLo), `engine` (execução, to-do, tokens, atualização e workspace) e `api` (servidor local isolado na porta 9981).
- A interface continua em `src/`.
- Os comandos do Tauri ficam em `src-tauri` e só delegam para os pacotes.
- OpenCode e Antigravity seguem no pacote `cli`, no mesmo fluxo de tarefas, Divisor e YoLo.
- O CI e a release compilam em jobs paralelos, reaproveitam o cache dos crates do workspace quando o código não mudou e não geram a tela duas vezes. O instalador continua com LTO thin e `opt-level = 3`; `codegen-units` da release passou de 16 para 256 para encurtar essa compilação.
- Depois do workspace Cargo, o instalador sai em `target/release/bundle/nsis/`. A release procura esse caminho e o antigo `src-tauri/target/`.
- `target/` e `src-tauri/target/` ficam fora do git. `npm run clean:target` apaga só essas pastas de compilação, quando o disco encher; o próximo build recompila.
- Uso, tokens e extensões do editor ficam em `%APPDATA%\kaizen`. Na primeira abertura, se essa pasta ainda não existir e `%APPDATA%\terraforme` existir, a pasta antiga é movida para `kaizen`.

## [0.0.1] - 2026-12-30

Primeira versão publicada, com instalador para Windows.

### Adicionado

- Workspaces: abrir uma pasta, trocar entre elas e rodar o agente dentro dela.
- Sandbox: conversa com o agente, com o histórico das ferramentas usadas, e o to-do do projeto ao lado.
- Tarefas: cada mudança vira uma tarefa, com Divisor e executor que roda tarefas em paralelo.
- Provedores Claude Code, OpenCode e Antigravity, com escolha de modelo, esforço e permissões.
- Modo código: árvore de arquivos, editor e terminal.
- Configuração de time de agentes, plugins, skills e extensões do editor.
- Acompanhamento de cota e de tokens usados.
- Cartões para as perguntas do agente, modo YoLo e limite de memória para o agente.
- Aviso de versão nova na sidebar, com as notas e o botão Atualizar.
