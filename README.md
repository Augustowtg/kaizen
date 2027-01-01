# Terra

Aplicativo desktop que fica entre você e os agentes de CLI (Claude Code e outros).
Você abre uma pasta como **workspace**, e o Terra roda o agente dentro dela,
mostra o que ele está fazendo e guarda um to-do do projeto.

Windows primeiro; Linux e macOS depois (o stack já é multiplataforma).

## Instalando (Windows)

Um comando só, sem precisar de Rust nem Node: o instalador já vem compilado na release.

No PowerShell:

```powershell
irm https://raw.githubusercontent.com/Augustowtg/terra-ide/main/install.ps1 | iex
```

No Git Bash:

```bash
curl -fsSL https://raw.githubusercontent.com/Augustowtg/terra-ide/main/install.sh | bash
```

Sem mais nada vem a última versão. Para instalar outra, informe a tag em `TERRA_REF`:

```powershell
$env:TERRA_REF='v0.0.1'; irm https://raw.githubusercontent.com/Augustowtg/terra-ide/main/install.ps1 | iex
```

```bash
curl -fsSL https://raw.githubusercontent.com/Augustowtg/terra-ide/main/install.sh | TERRA_REF=v0.0.1 bash
```

No PowerShell a variável continua valendo na mesma janela; `Remove-Item Env:TERRA_REF` volta para a última versão.
Instalar uma versão mais antiga por cima também funciona, mas o Terra volta a oferecer a atualização.
Linux e macOS ainda não têm instalador.

O [install.ps1](install.ps1) (o [install.sh](install.sh) roda ele) baixa o instalador da release, confere o tamanho e o SHA-256 informados pelo
GitHub e instala só para o seu usuário. Feche o Terra (e qualquer `terra.exe`) antes: o instalador encerraria o
processo, e por isso o script para sem instalar. Rodar de novo atualiza; os dados em `%APPDATA%` ficam.

O instalador não é assinado com certificado do Windows. Baixado à mão pela
[página de releases](https://github.com/Augustowtg/terra-ide/releases), o SmartScreen pode avisar antes de abrir.

### Comando `terra`

Depois de instalar, `terra` no PowerShell, no CMD ou no Git Bash abre o app. Se o terminal não enxergar o
comando, abra um novo. Para isso o script põe a pasta do Terra no **fim** do PATH do seu usuário (o PATH da máquina
não muda); instalar de novo não repete a entrada.

O terraforme também tem um comando `terra`. Se ele, ou qualquer outro
`terra`, já estiver no PATH, continua respondendo pelo comando: o instalador avisa qual é o caminho, e o app abre
pelo menu Iniciar ou pelo caminho completo do `terra.exe` mostrado no aviso (em geral
`%LOCALAPPDATA%\Terra\terra.exe`). Desinstalar o Terra não tira a entrada do PATH.

## Atualizando pelo app

O Terra instalado procura versão nova ao abrir e depois a cada hora. Quando há, a sidebar mostra
**Atualização X.Y.Z** acima do uso: clicar abre as notas da versão e o botão **Atualizar** baixa, confere a
assinatura, fecha o Terra, instala e abre de novo. Os dados em `%APPDATA%` ficam. Com um agente ou um programa do
terminal rodando, ou com algo não salvo, ele pergunta antes. Sem internet nada aparece; se o download ou a
instalação falhar, a versão atual continua e o motivo aparece junto do botão.

## Stack

- [Tauri 2](https://tauri.app) — app nativo (Rust + WebView)
- React 19 + TypeScript + Vite
- SQLite (`rusqlite`, embutido)
- Modo código: CodeMirror (editor e gramáticas), xterm.js e portable-pty (terminal)

## Rodando

Requisitos: Node 20+, Rust (toolchain MSVC no Windows), WebView2 e, para usar o agente, a CLI do provedor no PATH (`claude`, `opencode`, `agy` ou `agent`).

```bash
npm install
npm run tauri dev     # desenvolvimento
npm run tauri build   # instalador
```

### CLI `kaizen`

O comando `kaizen` é o binário da CLI (crate `crates/kaizen`). Ele passa pelas fachadas de provedores, login e uso em `crates/cli`.

```bash
cargo run -p kaizen -- version   # imprime a versão (0.1.0)
cargo run -p kaizen              # abre o chat Teams: Geral, bots e input
```

Com o binário no PATH:

```bash
kaizen version
kaizen
```

`kaizen version` mostra a versão do projeto. `kaizen` sem argumentos abre o chat Teams: à esquerda o Geral e os bots ativos, à direita o histórico do selecionado e o input. `/proximo` e `/anterior` trocam de chat, `/chat <nome>` escolhe um, e `/config` mostra o provedor, o modelo e se cada bot está ativo. Essa fatia fica em `config.json` na pasta de dados `kaizen`. Enviar um pedido ainda **não** chama o modelo: a execução fica para depois, e a interface avisa isso. `sair` ou o fim da entrada fecha a CLI.

## Publicando uma versão

1. Escreva o que mudou em `## [Unreleased]` no [CHANGELOG.md](CHANGELOG.md).
2. Abra o PR e aceite-o na `main`.

Quando o `ci` do merge na `main` termina com sucesso, o workflow `cd` (`.github/workflows/cd.yml`) confere se o
commit é um PR aceito. Se for, sobe o patch em `package.json`, `package-lock.json`, `src-tauri/tauri.conf.json`,
nos `Cargo.toml` do workspace, no `Cargo.lock` e no CHANGELOG, grava esse commit, cria a próxima tag e dispara o
GitHub Actions (`.github/workflows/release.yml`). Ele testa, gera o instalador do Windows
(`Terra_X.Y.Z_x64-setup.exe`) e cria a release, junto com a assinatura (`.sig`) e o `latest.json` que o app
instalado consulta. A tag criada pelo Actions não dispara o `release` sozinha; o `cd` chama o workflow. Se a versão
do commit ainda não tiver tag, o `cd` só publica essa versão e não cria outra. Tag já existente não é republicada.
O commit que só sobe a versão não gera uma segunda tag. Continua possível enviar a tag ou rodar o `release` pelo
Actions com a tag no campo `tag`. O `release` para se a tag não bater com a versão do app ou se o CHANGELOG não
tiver a seção. Para conferir antes: `node scripts/release-notes.mjs vX.Y.Z`. Para mudar só os arquivos de versão,
sem publicar: `node scripts/bump-patch.mjs`.

As atualizações são assinadas com uma chave própria do Tauri (não é o certificado do Windows). A privada fica fora
do repositório: no segredo `TAURI_SIGNING_PRIVATE_KEY` do GitHub Actions e numa cópia em
`%USERPROFILE%\.tauri\terra-updater.key`. **Guarde um backup dela:** o segredo do GitHub não pode ser lido de volta,
e sem a chave as versões já instaladas deixam de atualizar. A pública está em `src-tauri/tauri.conf.json`.
`npm run tauri build` local não assina nem precisa da chave.

O cache do Rust vem do workflow `ci` (`.github/workflows/ci.yml`), que roda a cada push na `main` e em pull request.
Os testes e a compilação da release correm em jobs paralelos. O `cd` só começa depois que o `ci` do push na `main`
termina, então a release reaproveita esse cache. Sem cache (primeira execução, ou `Cargo.lock` novo) a compilação é
do zero. Com cache e o mesmo código, o CI reaproveita também os crates do workspace.

A pasta `target/` (e, em builds antigos, `src-tauri/target/`) guarda objetos do Cargo e cresce com o tempo: neste
repositório um ciclo de teste + release passou de 2 GB. Ela não entra no git. Para liberar disco de vez em quando:

```bash
npm run clean:target
```

O comando apaga só `target/` e `src-tauri/target/`. Código, git e os dados do Terra em `%APPDATA%` ficam. O próximo
`cargo build`, `cargo test` ou `npm run tauri build` recompila. Para só limpar quando passar de um teto:
`node scripts/clean-target.mjs --if-bigger-than-gb 3`.

Para compilar de dentro de um agente do próprio Terra, o teto de memória vale para tudo que ele abre. Se o `rustc`
falhar com `memory allocation failed` ou `only metadata stub found`, use menos jobs (`cargo build -j 2`), aumente o
limite em Config → Provedor → Memória ou reduza as Tarefas simultâneas.

## Onde ficam os dados

Tarefas, conversas e configurações ficam num único arquivo SQLite:

- padrão: pasta de dados do app (`%APPDATA%\com.terra.app\terra.sqlite` no Windows)
- ou o caminho na variável de ambiente `TERRA_DB_PATH`

Uso e tokens ficam em `%APPDATA%\kaizen`:

- `temp.sqlite`: tokens de todos os projetos (a soma da janela de cota) e a última cota informada por cada CLI;
- `workspace\[nome do projeto]\tokens.sqlite`: os tokens de cada projeto, com sessão, provedor, agente e data.
  Projetos de mesmo nome ganham `(2)`, `(3)`…; caracteres que o Windows não aceita viram `_`; ao renomear o
  workspace, a pasta acompanha no próximo acesso. Remover o workspace da lista não apaga a pasta.

Os tokens que já estavam no banco do app são copiados para lá na primeira abertura, e os originais ficam.
A tela mostra primeiro a cota salva e, em seguida, consulta a CLI de novo: ao abrir o app ou as abas de uso, ao
clicar na barra ou em verificar de novo, ao terminar uma execução, quando chegam tokens, ao trocar de workspace ou de
provedor e a cada 5 minutos. Se a consulta falhar, o valor salvo continua visível, com um aviso.

Na mesma pasta, `extensions\[nome]\extension.json` são as **extensões do editor** do modo código (cores e comandos de
Rust, TypeScript, JSON, Markdown, HTML e CSS). O Terra cria as que faltam e não sobrescreve as que você alterou.

Na primeira abertura, se `%APPDATA%\kaizen` ainda não existir e `%APPDATA%\terraforme` existir, a pasta antiga é movida para `%APPDATA%\kaizen` (uso, tokens e extensões). Se `kaizen` já existir, a pasta antiga fica onde está.

Com `TERRA_DB_PATH` apontando para outro banco (testes), a pasta fica ao lado dele, em `[banco]-kaizen`. A mesma migração vale para `[banco]-terraforme`.

## Telas

- **Navbar**: marca + workspace atual e o caminho dele.
- **Modo código** (botão **Código** na mini-navbar): árvore de arquivos, editor e terminal do workspace, com
  cores e botões de executar conforme as extensões do editor (ver `docs/interface.md`).
- **Sidebar**: lista de workspaces (abrir pasta, trocar, remover da lista), botão para recolher e, no rodapé,
  **Config**: modal com uma sidebar em quatro grupos, **Geral** (Tarefas, Uso, Tokens), **Agente** (Provedor, Time), **Editor** (Extensões do editor) e **Extensões** (Plugins, Skills):
  - **Provedor**: provedor, modelo e permissões usados pelo input e, para cada provedor
    (Claude Code, OpenCode, Antigravity, Cursor), a lista de modelos com o esforço de cada um;
  - **Time**: o time de agentes. **Usar o time** liga ou desliga o time inteiro: desligado, cada mensagem vai direto para o
    agente geral, sem melhorar o pedido nem passar pelo Divisor. Em **Antes de executar** ficam os dois agentes que
    preparam cada mensagem, cada um com o próprio liga/desliga: **Melhorar o pedido antes de executar** (pedido simples
    segue direto; o complexo volta reescrito e com perguntas, e só executa depois da resposta) e **Divisor**
    (separa o pedido em tarefas). O histórico mostra só o que o usuário escreveu.
    Clicar no **nome de um agente** abre ele numa aba do workspace, como as skills: nome (não muda), provedor, modelo e o
    prompt no editor de markdown, com **Restaurar prompt padrão**. "Melhorar o pedido" roda no próprio agente geral, então
    o provedor e o modelo dele são os do input. O Divisor pode ter os próprios, que valem a partir da próxima divisão; sem
    escolha, usa os do input. Com outro provedor e sem modelo escolhido, usa o padrão da CLI dele.
    Embaixo, o **Padrão do time** (provedor e modelo); embaixo, os agentes
    padrão do Kaizen (Orquestrador, Analista, Desenvolvedor, Tester, QA, Segurança, Deploy, Versionador)
    e os criados pelo usuário. Cada agente tem prompt, provedor (Claude Code, OpenCode, Antigravity, Cursor ou Terra)
    e modelo; sem escolha própria, usa o Padrão do time. Cada agente pode ser desativado: ele sai da lista e vai
    para a seção **Desativados**, com a configuração guardada. Os agentes padrão podem ser editados e restaurados; os customizados
    têm nome e função editáveis e podem ser excluídos. Na seção **Fluxo** fica a ordem de funcionamento, na horizontal: Orquestrador → Analista → Desenvolvedor →
    Tester → QA → Segurança → Versionador → Deploy (a ordem padrão). Passando o mouse numa etapa dá para movê-la
    para a esquerda/direita ou tirá-la do fluxo; **Adicionar etapa** coloca outro agente (inclusive custom) no fim.
    Agente desativado aparece riscado e é pulado. **Instâncias em paralelo** é por agente, igual ao ativar/desativar: ligadas, o
    Orquestrador pode rodar várias instâncias daquele agente ao mesmo tempo (2 a 10, padrão 3); desligadas, uma só.
    A ordem e quem pode ter instâncias em paralelo viram um texto (`teamBriefing`) para ir junto do prompt do Orquestrador quando a
    orquestração existir.
    O provedor **Terra** fica escolhível, mas a orquestração
    dele ainda vai ser definida;
  - **Plugins**: liga/desliga as extensões padrão do Terra (RTK, Graphify, Headroom, Ponytail, ai-memory)
    e os plugins, MCPs e hooks que o usuário já tem no Claude Code;
  - **Skills**: liga/desliga cada skill do usuário. As que vêm com um plugin (ex.: ai-memory) seguem o plugin.
    Em Plugins e em Skills, desligar tira as peças de
    `~/.claude/settings.json`, `~/.claude.json` e `~/.claude/skills` e guarda no Terra; ligar devolve.
    Na primeira alteração fica uma cópia do original em `*.terra-backup`.
- **Workspace → Sandbox** (primeira aba da mini-navbar):
  - esquerda: histórico do agente (mensagens, ferramentas usadas, resultados) e o input embaixo;
  - direita: to-do com **Sessão** (tarefas da sessão atual, com três botões de filtro: A fazer, Em andamento e Concluídas) e **Backlog** (todos os itens).
    Cada item tem nome, descrição, tag e data. A tag é o tipo da tarefa: um select oferece feature, bug, refactor,
    docs e chore; ao digitar, ele vira um input, e a tag nova entra na lista do workspace sozinha.

Os painéis são arrastáveis: a sidebar e o to-do podem ser alargados pela borda, e o tamanho
fica salvo. Regras completas da interface em [docs/interface.md](docs/interface.md).

## Tarefas, sessões e git

- **Sessão = uma conversa com o agente.** "Nova conversa" fecha a sessão e abre a próxima; o que não foi
  finalizado (backlog e em andamento) passa para ela, e o que foi concluído fica na sessão em que foi feito.
  O to-do mostra a sessão atual; a aba **Sessão** traz só as tarefas dela e **Backlog** traz todas.
- **Toda mudança em arquivo fica ligada a uma tarefa.** Em cada mensagem, o Terra manda ao agente as regras e as
  tarefas abertas da sessão (`crates/agente/src/tasks.rs`). Cada atualização que o pedido precisa vira uma tarefa em
  andamento, com a documentação dela na descrição. No input, quem analisa e registra é o Divisor (abaixo); sem ele
  (executor, ou Divisor que falhou), é o próprio agente, antes de mexer nos arquivos:
  `<terra-tarefa>{"acao":"criar","chave":"login-google","nome":"Login com Google",...}</terra-tarefa>`.
  Chave que já existe retoma a tarefa em vez de duplicar.
- **Divisor** (`crates/agente/src/splitter.rs`): todo pedido do input passa primeiro por ele, na mesma conversa. Ele lê o
  projeto sem alterar arquivos e registra as tarefas. Quem as faz depende do **Executar sozinho** do workspace:
  - **Ligado:** entram na fila do executor. Cada tarefa roda com um agente geral próprio (Config → Agente → Provedor),
    até o número de **Tarefas simultâneas**, e a conversa fica livre enquanto elas rodam.
  - **Uma tarefa por mudança** que dá para entregar e conferir sozinha, venham várias na mesma mensagem ou uma por
    mensagem. Mexer na mesma tela ou nos mesmos arquivos não junta; pedido pequeno, e etapas da mesma mudança, são uma
    só. Uma tarefa aberta só é reaproveitada quando o pedido continua ou corrige a mesma mudança. Essas regras valem
    também com um prompt próprio do Divisor.
  - **Ordem:** a tarefa que depende de outra, ou mexe nos mesmos arquivos, é registrada com `"depois":["chave"]`. O
    executor só a começa quando essas forem concluídas; as demais rodam em paralelo. A ordem fica salva no to-do. Se a
    anterior parar sem concluir, a dependente espera e o motivo aparece; apagada, ela não prende mais. O **Começar** não
    olha a ordem.
  - **Desligado:** o agente da conversa as faz no próprio Sandbox, na ordem, e conclui cada uma. A resposta, as
    ferramentas e os arquivos aparecem no chat, e a conversa continua na mesma sessão. Nada vai para a aba Tarefas.
  - Se o pedido não muda arquivos (pergunta, explicação), ou se o agente deve tirar dúvidas antes, o Divisor não registra
    nada e o pedido segue para o agente da conversa. A resposta às dúvidas passa pelo Divisor de novo.
  - O agente da conversa recebe, como contexto, os pedidos que viraram tarefas desde a última vez que ele rodou.
  - **Parar** durante a divisão: nada começa. As tarefas já registradas ficam no to-do.
  - Se o Divisor falha, a conversa mostra o motivo e o agente recebe o pedido e divide ele mesmo.
  - Ele roda numa sessão própria da CLI, com um resumo do fim da conversa. A sessão do agente continua a mesma.
  - Só leitura, seja qual for o modo de permissão: no Claude Code, só as ferramentas Read, Glob e Grep, sem MCP; no
    OpenCode, o agente `plan`; no Antigravity, o modo `plan`.
  - As tarefas do executor e o **Liberar com YoLo e tentar de novo** não passam por ele: já foram divididas.
- **Começar** (to-do, tarefas A fazer): manda a tarefa para o chat do Sandbox, com o nome, a documentação e a chave. Ela
  fica em andamento e o agente da conversa a executa até concluir, sem passar pelo Divisor nem por "Melhorar o pedido";
  depois a conversa continua normalmente. Vale com o Executar sozinho ligado ou desligado. A tarefa é da conversa: o
  executor não a pega (e, se o Divisor a registrar de novo numa resposta, quem faz é o agente do chat) até ela ser
  concluída, o Executar sozinho ser desligado e ligado ou vir uma "Nova conversa". Com o Sandbox trabalhando, o botão
  fica desativado.
- **Assumir** (to-do, tarefas em andamento com um agente rodando na aba Tarefas): encerra só o agente daquela tarefa e
  continua ela no chat do Sandbox, que recebe a documentação, os arquivos já alterados e o fim do histórico dela. Não
  retém a tarefa, não pausa o executor nem mexe nas outras. A tarefa passa a ser da conversa, como no Começar, também
  depois de fechar e abrir o app. Com o Sandbox trabalhando, o botão fica desativado.
- **Executor de tarefas** (pacote `engine`, `crates/engine/src/execution/`): **Executar sozinho**, em Config → Geral → Tarefas.
  **Começa ligado**: ao abrir um workspace, ele começa ou retoma as tarefas da sessão, primeiro as em andamento, depois as
  a fazer. Quem desliga num workspace encontra desligado na próxima vez. Desligado, tarefas paradas no to-do não começam
  sozinhas, e os pedidos do input são feitos no chat do Sandbox. Só roda com a conversa do Sandbox parada.
  **Tarefas simultâneas** (1 a 10, padrão 1) diz quantas rodam ao mesmo tempo; todas trabalham na mesma pasta e dividem o
  limite de memória. Usa o provedor, modelo e permissão de Config → Agente → Provedor, sem o prompt de melhorar o pedido.
  - Se uma execução termina sem concluir a tarefa (erro, cancelamento, pergunta), nada novo começa e o motivo aparece
    embaixo das abas. Volta quando a tarefa é concluída, quando chega outro pedido (a parada não é repetida) ou quando o
    Executar sozinho é desligado e ligado de novo. As outras que estão rodando vão até o fim.
  - Tarefa que fez uma pergunta continua esperando a resposta depois de fechar e abrir o app.
- **Terra trabalhando nele mesmo:** abra com `npm run app`. No `tauri dev` comum, cada mudança em Rust reinicia o app e
  encerra os agentes no meio da tarefa. O `npm run app` não reinicia (as mudanças em Rust aparecem ao reabrir) e compila em
  `target/app`, para o agente conseguir compilar com o app aberto. Se o app fechar no meio de uma tarefa, ele avisa ao
  abrir, e a aba Tarefas oferece **Continuar**.
- **Aba Tarefas** (ao lado de Sandbox): aparece quando a primeira tarefa começa e fica até ser fechada ou "Nova conversa". O **×**
  fecha o histórico de uma tarefa ou a aba inteira (menos o que está rodando); **Reabrir tarefas** traz de volta. Cada
  tarefa é uma aba, com o histórico do agente principal e de cada subagente que ele abriu, o botão Parar, um input para
  continuar a conversa (na mesma sessão, sem passar pelo Divisor; vale também para concluídas) e as respostas
  às perguntas do agente. Cada tarefa tem a própria sessão na CLI, separada da conversa do Sandbox. Os subagentes só
  aparecem separados no Claude Code, a CLI que informa de quem é cada mensagem.
- **O agente pesquisa as tarefas** rodando o próprio Terra: `terra tarefas [texto] [--status active|todo|done|todas]`.
  Sem nada, lista as ativas com a documentação; o texto procura no nome, chave, tag, documentação e no que foi feito.
  O Terra roda o agente com `TERRA_DB_PATH` e `TERRA_WORKSPACE_ID` no ambiente e manda o comando pronto nas regras;
  a busca só lê o banco (`crates/engine/src/lookup.rs`).
- **Ao terminar**, o agente faz um commit local só com os arquivos da tarefa (sem push), com o título,
  os bullets do que foi feito e a linha `Terra-Tarefa: <chave>`, e conclui:
  `<terra-tarefa>{"acao":"concluir","chave":"login-google","feito":["…","…"],"commit":"<hash>"}</terra-tarefa>`.
- O Terra tira os blocos da conversa (aparece só "tarefa registrada/concluída"), grava no to-do, confere o
  commit no git (o hash informado ou o commit com `Terra-Tarefa: <chave>`) e liga à tarefa. O card mostra os
  bullets e o commit. Fora de um repositório git, a tarefa conclui sem commit. O Terra só lê o git: quem faz o
  commit é o agente.

## Uso

Acima de Config, uma barra mostra quanto falta da cota de menor prazo do provedor do input e os tokens gastos nela
(sem os de cache). Config → Geral traz **Uso** (cotas) e **Tokens** (por workspace e sessão, provedor e agente).
Detalhes em [docs/interface.md](docs/interface.md).

## Perguntas do agente

Quando precisa de uma decisão, o agente escreve um bloco por pergunta (`crates/engine/src/questions.rs`),
e o Terra mostra um cartão no histórico:

- **Aceitar / Não aceitar**: `<terra-pergunta>{"id":"apagar","tipo":"confirmar","pergunta":"Posso apagar a tabela antiga?"}</terra-pergunta>`.
  Em "Não aceitar" dá para escrever o motivo (opcional).
- **Escolha**: `{"tipo":"escolha","pergunta":"…","multipla":true,"opcoes":[{"rotulo":"A","recomendada":true},{"rotulo":"B"}],"outro":"Outro nome"}`.
  Sem `multipla` é uma opção só (rádio); com `multipla` marca várias (caixas). A opção de campo livre se chama "Outro"
  por padrão, `outro` troca o rótulo e `"outro": false` tira ela.

As perguntas do mesmo turno ficam num cartão só, com **Usar as recomendadas** e **Enviar respostas**. As respostas
vão para o agente como a próxima mensagem, e o cartão fica como respondido. No Claude Code a ferramenta
`AskUserQuestion` fica desligada, porque sem terminal ninguém responderia a ela.

## Modo YoLo

Em Config → Agente → Provedor → Permissões, todas as CLIs têm o modo **YoLo**: o agente executa sem pedir
permissão e, se tiver dúvida, segue a opção recomendada e lista no final o que assumiu.

| provedor | flag usada |
|---|---|
| Claude Code | `--dangerously-skip-permissions` |
| OpenCode | `--auto` (o OpenCode não tem um modo mais aberto) |
| Antigravity | `--dangerously-skip-permissions` |
| Cursor | `--force` (apelido documentado: `--yolo`) |

Junto do pedido vai uma instrução (`YOLO_INSTRUCTIONS` em `crates/agente/src/yolo.rs`) que manda
não perguntar, inclusive quando o prompt do agente mandaria perguntar antes. O input mostra a marca **YoLo**
quando o modo está ligado.

## Limite de memória

O agente e todos os programas que ele abre (o app que acabou de criar, um `npm run dev`…) rodam dentro de um
Job Object do Windows com teto de memória somado (`crates/cli/src/memory.rs`). Quem tenta passar do teto
recebe erro de falta de memória e cai sozinho, em vez de travar o computador; o histórico mostra um aviso.

- Padrão: metade da RAM física (mínimo 1 GB). Muda em Config → Agente → Provedor → **Memória** (2 a 32 GB ou sem limite).
- **Parar** encerra a árvore inteira, e o que o agente deixar rodando é encerrado quando a resposta termina.
- Fora do Windows ainda não há teto.

## Nomes dos modelos

A interface mostra os modelos com nome legível, versão no fim e custo quando se sabe
(`src/cli/models.ts`); o id original continua sendo o que vai para a CLI.

- Claude Code: as versões vêm da própria CLI e ficam agrupadas por família, da mais nova para a mais antiga
  (Opus: `Opus 5.6`, `Opus 5.5 · 2x`, `Opus 4.8`…). A marcada como **padrão** é o apelido (`opus`): acompanha a
  versão que a CLI usar para a família; as outras ficam fixas na versão escolhida. O custo por token (relativo
  ao Sonnet 5.5) só aparece nas versões cadastradas em `COST`.
- OpenCode: agrupados pelo provedor (`LM Studio`, `OpenCode`…). O provedor aparece no select,
  mas não é selecionável. Modelos `-free` aparecem como `· Free`.
- Os demais: `deepseek-v4.1-flash` → `DeepSeek Flash 4.1`, `qwen3-coder-30b` → `Qwen Coder 3 · 30B`.

## Arquitetura

O backend é um workspace Cargo. A interface continua em `src/`. Os comandos do Tauri ficam em `src-tauri` e só delegam.

| pacote | onde | responsabilidade |
|---|---|---|
| `interface` | `src/` | tudo que é tela |
| `api` | `crates/api` | servidor local na porta 9981, isolado do resto do app |
| `cli` | `crates/cli` | adaptadores das CLIs, processo, modelos e cota |
| `agente` | `crates/agente` | prompts e regras: Divisor, tarefas, YoLo |
| `engine` | `crates/engine` | execução, to-do, tokens, atualização, workspace e o restante do app |
| `base` | `crates/base` | banco, erros e tipos comuns |

O pacote `cli` usa adaptadores (`crates/cli/src/adapter.rs`). Cada CLI implementa `CliAdapter`:
quais argumentos usar e como converter cada linha da saída num `AgentEvent` comum
(`text`, `tool_use`, `tool_result`, `result`…). O frontend só conhece `AgentEvent`,
então uma CLI nova entra com um adaptador novo, sem mexer na interface.

A lista de modelos de todos os provedores passa por uma fachada (`crates/cli/src/models.rs`): ela acha o
executável, chama o adaptador, limita a consulta a 90s, tira ids vazios ou repetidos e garante que
toda falha chegue à tela com o motivo. No OpenCode, se o serviço dele ainda estiver subindo
(`Location plugins did not finish activating`), a consulta é repetida até 3 vezes.

Provedores:

| provedor | comando | modelos | esforço |
|---|---|---|---|
| Claude Code | `claude -p --output-format stream-json` | resposta do `initialize` (stream-json); sem ela, os apelidos `fable`, `opus`, `sonnet`, `haiku` | `--effort`, conforme o modelo |
| OpenCode | `opencode run --format json` | `opencode models` | variante: `provedor/modelo#nível` |
| Antigravity | `agy --output-format stream-json -p=…` | `agy models` (precisa de login) | `--effort` |
| Cursor | `agent -p --output-format stream-json --trust` | `agent models` | a CLI não tem esse ajuste |

O adaptador do Claude Code roda `claude -p --output-format stream-json --verbose` na pasta
do workspace, com o prompt pelo stdin, e continua a conversa com `--resume <sessão>`.
O Cursor CLI roda `agent -p --output-format stream-json --trust`, com o prompt no argumento,
e continua com `--resume <sessão>`. No modo só leitura do Divisor usa `--mode ask`; para gravar, `--force`.
Cada evento é salvo no SQLite e enviado para a tela (`agent://message`).
O motor (`crates/engine`) orquestra a execução: Divisor, to-do, YoLo e o time valem para todos os provedores.
