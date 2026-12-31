# Interface do Terra

Regras da interface. Toda tela nova segue estas regras.

## 1. Painéis arrastáveis

A interface é dinâmica: os painéis lado a lado podem ser alargados ou estreitados
arrastando a borda entre eles.

| painel | onde arrastar | padrão | mínimo | máximo |
|---|---|---|---|---|
| Sidebar | borda direita da sidebar | 232 px | 180 px | 480 px, e sempre sobram 640 px para o workspace |
| To-do (Sandbox) | borda esquerda do to-do | 46% do Sandbox, até 720 px | 300 px | o painel do agente fica com pelo menos 380 px |
| Terminal (modo código) | borda de cima do terminal (setas ↑ ↓) | 240 px | 100 px | o editor fica com pelo menos 140 px |

Como funciona:

- **Arrastar** a borda muda a largura. A linha da borda fica na cor de destaque ao passar o mouse.
- **Duplo clique** na borda volta ao tamanho padrão.
- **Teclado**: com a borda em foco (Tab), as setas ← e → mudam a largura de 16 em 16 px.
- O tamanho fica salvo no SQLite (configurações, campo `layout`) e volta igual quando o app abre de novo.
- Se a janela ficar pequena, o CSS limita a largura sozinho (`clamp`), sem esconder o painel vizinho.

Para criar um painel arrastável novo:

1. Adicione o campo da largura em `Layout` (`crates/engine/src/settings.rs` e `src/app/types.ts`).
2. No componente, use `usePanelWidth("campo", padrão)` (`src/app/settings/usePanelWidth.ts`).
3. Passe a largura para o CSS como variável (`style={{ "--x-w": ... }}`) e limite com `clamp()`.
4. Coloque um `<Resizer>` (`src/shared/Resizer.tsx`) na borda, com `direction={1}` se o painel
   cresce para a direita ou `direction={-1}` se cresce para a esquerda.

## 2. Config no centro da tela

O botão **Config**, no rodapé da sidebar, abre as configurações num modal **no centro da tela**,
com o fundo escurecido.

- Fecha com **Esc**, com o **×** ou clicando fora do modal.
- Abre em **Geral → Tarefas** (Executar sozinho e o número de tarefas simultâneas); pela barra de uso, em **Geral → Uso**.
- A sidebar do modal tem quatro grupos: **Geral** (Tarefas, Uso, Tokens), **Agente** (Provedor, Time), **Editor**
  (Extensões do editor, ver a seção 5) e **Extensões** (Plugins, Skills, do Claude Code).
- Em **Provedor**, no topo fica o **Padrão do input**: o provedor e o modelo usados pelo input do Sandbox.
- Embaixo ficam os **Provedores** (Claude Code, OpenCode, Antigravity). Clicando num deles,
  aparece a lista de modelos e o **esforço** de cada modelo (só os níveis que ele aceita).
- A lista vem da própria CLI. No Claude Code, as versões ficam agrupadas por família, da mais nova para a
  mais antiga, e a marca **padrão** indica a que acompanha a versão usada pela CLI. No OpenCode, o grupo é o provedor.
- Se a consulta falhar (CLI ausente, erro ou demora), o motivo aparece no provedor e nos selects de modelo,
  e abrir de novo tenta outra vez.
- Diálogos novos seguem o mesmo padrão: centralizados, renderizados em `document.body`
  (`createPortal`) e fecháveis com Esc.

## 3. Layout geral

```
┌─────────────────────────── navbar ───────────────────────────┐
│ sidebar ┊ mini-navbar (Sandbox, Tarefas)                     │
│         ┊ ┌──────────── agente ───────────┐┊┌──── to-do ────┐ │
│ work-   ┊ │ histórico                     │┊│ Sessão        │ │
│ spaces  ┊ │                               │┊│ Backlog       │ │
│         ┊ │ input                         │┊│               │ │
│ Config  ┊ └───────────────────────────────┘┊└───────────────┘ │
└──────────────────────────────────────────────────────────────┘
           ┊ = borda arrastável
```

- O input e os cartões de pergunta ocupam a mesma largura da conversa: as bordas dos dois lados ficam alinhadas.
- A janela mínima é 900 × 560. Nesse tamanho, nenhum texto é cortado sem reticências e nenhum botão some:
  - o input quebra linha, com **Nova conversa** e **Enviar** sempre juntos no fim;
  - os filtros do to-do perdem a bolinha de cor e cada um ocupa só a largura do próprio texto;
  - as abas de tarefa encolhem com reticências antes de a barra rolar.

## Começar uma tarefa

No cartão de uma tarefa **A fazer**, o botão **▶** manda a tarefa para o chat do Sandbox: o pedido aparece no histórico,
o agente começa a trabalhar e o filtro do to-do passa para **Em andamento**. Não abre histórico na aba Tarefas.

O botão fica **desativado**, com o motivo na dica ao passar o mouse, enquanto o Sandbox está trabalhando (a conversa não
é interrompida), se um agente já está fazendo a tarefa ou se a CLI do provedor não foi encontrada.

## Assumir uma tarefa

No cartão de uma tarefa **Em andamento** que um agente está fazendo na aba Tarefas, o botão de **mão** (**Assumir**)
encerra aquele agente e continua a tarefa no chat do Sandbox, de onde ele parou. O pedido aparece no histórico do
Sandbox, o histórico da tarefa registra "tarefa assumida no Sandbox" e as outras tarefas seguem rodando.

O botão só aparece enquanto há agente rodando na tarefa. Fica **desativado**, com o motivo na dica, enquanto o Sandbox
está trabalhando ou se a CLI do provedor não foi encontrada.

## Uso: cota e tokens

**Acima de Config**, na sidebar, fica o uso do provedor do input:

- os **tokens** gastos pelo Terra na janela de cota de menor prazo (soma todos os workspaces);
- quanto **falta** dessa cota, numa barra **verde**, **amarela** abaixo de 50% e **vermelha** abaixo de 20%.

Clicar abre **Config → Geral → Uso**. Com a sidebar recolhida, fica só a barra.

- **Uso**: para cada CLI instalada, a cota de menor prazo e a de maior, com quando renova. Consulta de novo sempre que
  a aba abre. A consulta não gasta tokens. O Claude Code informa 5 horas e 7 dias; o Antigravity, o que o `agy usage`
  listar; o OpenCode não informa cota.
- **Tokens**: o total do **workspace** e o da **sessão** atual, cada um dividido **por provedor** e **por agente**
  (agente do input, Divisor, executor de tarefas; os subagentes contam em quem os chamou). Cada barra mostra a parte
  no total e, no fim, a quantidade (`950`, `12,3k`, `100k`, `1,2kk`).

Os tokens são os de entrada e saída, **sem os de cache**. Contam a partir de quando o Terra passou a registrá-los, e
"Nova conversa" não apaga. Uma execução parada antes de a CLI informar o total não entra na conta.

A barra e a aba Uso mostram o mesmo valor: primeiro o último salvo, depois o da consulta nova. Consultam de novo ao
abrir, ao clicar para ver, quando uma execução termina (também parada ou com erro), quando chegam tokens (no máximo a
cada 20 segundos), ao trocar de workspace ou de provedor e a cada 5 minutos. **Nova conversa** recarrega os tokens da
sessão. Se a consulta falhar, fica o valor salvo, com um ⚠ na barra e o aviso na aba Uso.

Uso e tokens são gravados em `%APPDATA%\terraforme`, com um banco por projeto em `workspace\[nome]` (ver o README).

## 4. Aba de skill

Em **Config → Extensões → Skills**, clicar numa skill (sua ou de um plugin) abre ela numa
**aba própria na mini-navbar**, ao lado de Sandbox e Tarefas. Sem workspace aberto, a lista só mostra as skills.

- Cada skill abre uma aba só: clicar de novo numa skill já aberta só volta para a aba dela.
- O título da aba é o nome da skill. Um ponto na aba indica **mudanças não salvas**.
- Fecha com o **×** ou com o **clique do meio**. Se houver mudanças não salvas, o Terra pergunta antes de fechar.
- As abas ficam montadas enquanto abertas: trocar de aba não perde o que foi editado.

O que a aba mostra, de cima para baixo:

1. O **caminho da pasta** da skill e o botão **Salvar** (também **Ctrl+S**, só na aba visível).
   O botão fica desligado enquanto não há mudança.
2. Os campos do frontmatter: **Versão**, **Título** (`name`) e **Resumo** (`description`).
   Só esses três mudam ao salvar; os outros campos, comentários e a ordem do frontmatter ficam como estavam.
   A versão vale tanto em `version` quanto em `metadata.version`; versão vazia tira o campo.
3. O **corpo do SKILL.md**, no editor formatado.
4. Cada **outro `.md` da pasta** (inclusive em subpastas), um embaixo do outro, também no editor formatado.
   Ao salvar, só os arquivos que mudaram são regravados, mantendo a quebra de linha (CRLF ou LF) de cada um.

### Aba de agente

Em **Config → Agente → Time**, clicar no nome de um agente abre ele numa aba igual à de skill (ponto de não salvo, **×**,
Ctrl+S). Ela mostra o **nome** (só leitura), o **provedor**, o **modelo** e o **prompt** no editor formatado. **Restaurar
prompt padrão** troca só o texto do prompt e vale depois de salvar; agente criado pelo usuário não tem esse botão.

### Históricos de tarefa

A aba **Tarefas** e cada tarefa dentro dela fecham com o **×** ou o clique do meio, menos o que está rodando. Fechar só
esconde: **Reabrir tarefas**, no fim da mini-navbar, traz tudo de volta, e uma tarefa que roda de novo reaparece sozinha.

### Conversar numa tarefa

Embaixo do histórico de cada tarefa fica um input igual ao do Sandbox (`src/cli/Composer.tsx`), sem **Nova conversa**.

- A mensagem continua a conversa daquela tarefa, na mesma sessão. Não passa pelo Divisor nem aparece no Sandbox.
- Vale para tarefa parada ou concluída. Enquanto o agente dela trabalha, dá para escrever, mas não enviar: o botão vira **Parar**.
- O texto não enviado fica guardado ao trocar de tarefa ou de aba, até o app fechar.
- Na visão de um subagente não há input: a conversa é com o **Agente principal**.

### Editor formatado

O editor (`src/shared/MarkdownEditor.tsx`) mostra o markdown já formatado: títulos, listas,
checklists, citações, tabelas, blocos de código, linhas horizontais, **negrito**, *itálico*,
~~riscado~~, `código` e links. A **linha clicada vira texto cru** até o cursor sair dela.

| ação | o que faz |
|---|---|
| clique numa linha | edita aquela linha em texto cru |
| Enter | quebra a linha; numa lista, já começa o próximo item; num item vazio, encerra a lista |
| Backspace no início / Delete no fim | junta com a linha anterior / seguinte |
| ← → ↑ ↓ na borda da linha | passa para a linha vizinha (numa linha longa, ↑ ↓ andam dentro dela primeiro) |
| Tab / Shift+Tab | em lista ou código, aumenta / diminui o recuo |
| clique no checkbox | marca ou desmarca o item sem entrar na edição |
| Ctrl+clique num link | abre o link (http/https) no navegador |
| colar várias linhas | vira várias linhas do documento |
| Esc | sai da edição |

Para usar o editor em outra tela: `<MarkdownEditor value onChange label />`; com `readOnly`, só mostra.

## 5. Modo código

O botão **Código**, no fim da mini-navbar (ao lado de **Reabrir tarefas**), mostra o código do workspace ativo. Um novo
clique, ou o clique numa aba, volta. O Sandbox continua montado: a conversa, o texto do input e os agentes não param.

```
┌──────────────┬─ Sandbox · Tarefas ·····················  Código ─┐
│ árvore de    ┊ src/main.rs •                           [Salvar] │
│ arquivos     ┊ editor                                           │
│              ┊┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈ arrastável ┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈│
│ Config       ┊ terminal (PowerShell)                            │
└──────────────┴──────────────────────────────────────────────────┘
```

**Árvore** (no lugar da lista de workspaces; o uso e o Config continuam no rodapé):

- Não mostra `.git` nem o que o `.gitignore` exclui, mesmo em pasta que não é repositório.
- Se atualiza sozinha a cada poucos segundos e ao voltar para a janela.
- Com a sidebar recolhida, o botão do topo mostra ela de novo.

**Editor** (CodeMirror), com numeração de linhas, busca (Ctrl+F) e desfazer:

- Cores e botões de comando vêm das **extensões do editor** (abaixo). Tipo sem extensão abre como texto puro.
- `.md` abre no **editor formatado** (seção 4): a linha clicada vira o markdown cru. Salvar, o ponto, o aviso de
  mudança no disco e o CRLF/LF são os mesmos; abrir e salvar sem editar não altera o arquivo. Nessa visão não há busca
  (Ctrl+F) nem o desfazer do CodeMirror. `.html` abre como código, sem pré-visualização.
- **Salvar** ou **Ctrl+S**. Um ponto ao lado do caminho indica mudança não salva. Trocar de arquivo, sair do modo,
  trocar de workspace ou fechar o app pergunta antes de perder a mudança.
- Se o arquivo mudar no disco (um agente, o terminal) e não houver mudança sua, o editor recarrega. Se houver, avisa, e
  salvar não grava: você escolhe entre **Sobrescrever com o meu**, **Descartar o meu e recarregar** ou **Cancelar**.
- Binário, texto fora de UTF-8 ou acima de 2 MB não abre. Só dá para ler e gravar dentro da pasta do workspace.
- O fim de linha do arquivo (CRLF ou LF) é mantido.

**Extensões do editor** (**Config → Editor → Extensões do editor**). Cada uma é uma pasta em
`%APPDATA%\terraforme\extensions` com um `extension.json`. É só configuração: nada dela é carregado nem executado, e as
gramáticas de cores vêm embutidas no app (`src/app/code/languages.ts`).

```json
{
  "name": "Rust",
  "files": ["rs"],
  "language": "rust",
  "commands": [{ "label": "Executar", "command": "cargo run" }]
}
```

| campo | o que é |
|---|---|
| `name` | nome mostrado |
| `files` | tipos de arquivo, pela extensão do nome |
| `language` | `rust`, `typescript`, `json`, `markdown`, `html` ou `css` |
| `commands` | opcional; cada um tem `label` e `command`, numa linha só. Sem comando, não há botão |

O Terra cria as iniciais cuja pasta não existe (uma pasta apagada volta) e nunca sobrescreve a que já existe:

| pasta | arquivos | botões |
|---|---|---|
| `rust` | `.rs` | Executar (`cargo run`), Compilar (`cargo build`), Testar (`cargo test`) |
| `typescript` | `.ts`, `.tsx` | Checar tipos (`npx --no-install tsc --noEmit`) |
| `json`, `markdown`, `html`, `css` | `.json`, `.md`, `.html`, `.css` | nenhum |

- O liga/desliga cria ou apaga um arquivo `disabled` na pasta, sem mexer no manifesto. Mudanças nas pastas valem em
  poucos segundos, com o arquivo aberto.
- Se duas ativas atendem o mesmo tipo, vale a primeira pasta em ordem alfabética.
- Extensão desativada ou com manifesto inválido não impede o arquivo de abrir: ele abre como texto puro, com o motivo
  numa faixa em cima. Um manifesto ilegível numa pasta criada por você aparece só em Config, porque não se sabe que
  arquivos ele atendia.

**Botões de comando**, ao lado de **Salvar**: digitam o comando no terminal de baixo, voltando antes para a pasta do
workspace. Se o arquivo tiver mudança não salva, salva primeiro (se não conseguir salvar, não roda). Se houver um
programa rodando no terminal, ou texto digitado e não enviado, o Terra pergunta antes. Um comando interno do PowerShell
ainda em execução (`Start-Sleep`, por exemplo) não é detectado.

**Terminal** (PowerShell interativo, na pasta do workspace):

- Um por workspace. Continua rodando ao sair do modo código ou trocar de workspace.
- Fecha, junto com tudo que abriu, ao remover o workspace ou fechar o app. Depois de um `exit`, **Enter** abre outro.
- **Ctrl+C** copia quando há texto selecionado (senão interrompe o comando); **Ctrl+V** cola.
