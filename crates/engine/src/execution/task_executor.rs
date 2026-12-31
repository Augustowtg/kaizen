//! Task-executor: com a conversa do Sandbox parada, roda as tarefas com o agente geral, até `max_tasks`
//! ao mesmo tempo (Config → Aplicação → Tarefas), cada uma com o próprio agente e o próprio histórico
//! (aba Tarefas do workspace). Duas origens, nesta ordem:
//! - a fila: o que o Divisor acabou de registrar com o Executar sozinho ligado (desligado, quem faz é o
//!   agente da conversa do Sandbox e nada entra aqui);
//! - com ele ligado, as tarefas da sessão: primeiro as em andamento, depois as a fazer.
//!
//! Tarefa com `depends_on` (o `depois` do Divisor) só começa quando essas forem concluídas ou apagadas; as
//! outras seguem em paralelo. A ordem fica no to-do, então vale também depois de fechar o app.
//! O Executar sozinho liga ao abrir o workspace, a não ser que o usuário tenha desligado nele.
//! Se uma execução termina sem concluir a tarefa (erro, cancelamento, pergunta ao usuário…), ela fica
//! retida e nada novo começa até a tarefa ser concluída, chegar outro pedido ou o usuário religar.
//! Desligar não interrompe as tarefas que já estão rodando.
//! Tarefa mandada ao chat do Sandbox (Começar, no to-do) é da conversa: o executor não a pega até ela ser
//! concluída, o usuário religar o Executar sozinho ou começar uma conversa nova.
//! Assumir (to-do) faz o mesmo com uma tarefa que está rodando: encerra só o agente dela, sem reter nada.
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::{session, settings, todo};
use crate::settings::Settings;
use crate::todo::Todo;
use terra_cli::adapter::RunOptions;
use terra_cli::providers_facade;
use crate::execution::history;
use crate::execution::runner::{self, Runner, WorkspaceRef};
use terra_base::db::Db;
use terra_base::error::AppResult;

pub const EVENT: &str = "engine://task-executor";

/// Estado do executor num workspace, como o frontend vê.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub workspace_id: i64,
    pub enabled: bool,
    /// Chaves das tarefas que estão rodando agora, na ordem em que começaram.
    /// Continua valendo com o executor desligado, até elas terminarem.
    pub running: Vec<String>,
    /// Por que ele parou (a última execução não concluiu a tarefa, erro ao iniciar…).
    pub stopped_reason: Option<String>,
    /// Tarefas que o Divisor registrou e ainda não começaram, na ordem.
    #[serde(skip)]
    queue: Vec<String>,
    /// Tarefas que pararam sem concluir: não são repetidas sozinhas.
    #[serde(skip)]
    held: Vec<String>,
    /// Nada novo começa enquanto houver tarefa retida.
    #[serde(skip)]
    paused: bool,
    /// Tarefas que estão com a conversa do Sandbox.
    #[serde(skip)]
    claimed: Vec<String>,
    /// O workspace já foi aberto desde que o app iniciou.
    #[serde(skip)]
    opened: bool,
    /// `stopped_reason` é só o aviso de tarefas esperando outra: refeito a cada passada.
    #[serde(skip)]
    waiting: bool,
}

impl State {
    /// Retém as tarefas e pausa.
    fn hold(&mut self, keys: Vec<String>, reason: String) {
        self.queue.retain(|k| !keys.contains(k));
        for k in keys {
            if !self.held.contains(&k) {
                self.held.push(k);
            }
        }
        self.paused = true;
        self.waiting = false;
        self.stopped_reason = Some(reason);
    }

    /// Libera a pausa. As retidas continuam fora, a menos que `retry`.
    fn resume(&mut self, retry: bool) {
        if retry {
            self.held.clear();
        }
        self.paused = false;
        self.waiting = false;
        self.stopped_reason = None;
    }

    fn enqueue(&mut self, keys: Vec<String>) {
        self.held.retain(|k| !keys.contains(k));
        for k in keys {
            if !self.queue.contains(&k) {
                self.queue.push(k);
            }
        }
        self.resume(false);
    }

    /// Esquece o que já foi concluído ou apagado; sem mais nada retido, sai da pausa.
    fn refresh(&mut self, todos: &[Todo]) {
        let open = |k: &String| todos.iter().any(|t| t.key == *k && t.status != "done");
        self.queue.retain(open);
        self.held.retain(open);
        self.claimed.retain(open);
        if self.paused && self.held.is_empty() {
            self.resume(false);
        }
    }

    /// A tarefa passa para a conversa do Sandbox: sai da fila e das retidas.
    fn claim(&mut self, key: &str) {
        self.queue.retain(|k| k != key);
        self.held.retain(|k| k != key);
        if self.paused && self.held.is_empty() {
            self.resume(false);
        }
        if !self.claimed.iter().any(|k| k == key) {
            self.claimed.push(key.to_string());
        }
    }

    /// A próxima tarefa: a fila do Divisor primeiro; com o Executar sozinho ligado, as da sessão.
    /// `busy`: chaves que já estão com algum agente.
    fn next<'a>(&self, todos: &'a [Todo], session_id: i64, busy: &[String]) -> Option<&'a Todo> {
        if self.paused {
            return None;
        }
        let free = |k: &&String| !busy.contains(k) && !self.claimed.contains(k);
        let ready = |t: &&Todo| self.blockers(todos, t).is_empty();
        let queued = self.queue.iter().filter(free).filter_map(|k| todos.iter().find(|t| t.key == *k)).find(ready);
        if queued.is_some() || !self.enabled {
            return queued;
        }
        let mut skip: Vec<String> = busy.iter().chain(&self.held).chain(&self.claimed).cloned().collect();
        skip.extend(todos.iter().filter(|t| !ready(t)).map(|t| t.key.clone()));
        next_task(todos, session_id, &skip)
    }

    /// De quais tarefas `t` ainda precisa: as não concluídas, ou com o agente ainda rodando.
    /// Apagada não prende mais.
    fn blockers(&self, todos: &[Todo], t: &Todo) -> Vec<String> {
        let open = |k: &&String| todos.iter().any(|o| o.key == **k && (o.status != "done" || self.running.contains(*k)));
        t.depends_on.iter().filter(open).cloned().collect()
    }

    /// Avisa das tarefas que o executor faria agora, mas esperam outra que não vai andar sozinha:
    /// uma retida, ou qualquer uma quando não há mais nada rodando.
    fn waiting_reason(&self, todos: &[Todo], session_id: i64) -> Option<String> {
        let wanted = |t: &&Todo| {
            let in_session = self.enabled && t.session_id == Some(session_id);
            t.status != "done"
                && (in_session || self.queue.contains(&t.key))
                && ![&self.running, &self.claimed, &self.held].iter().any(|l| l.contains(&t.key))
        };
        let lines: Vec<String> = todos
            .iter()
            .filter(wanted)
            .filter_map(|t| {
                let blockers = self.blockers(todos, t);
                let stuck = self.running.is_empty() || blockers.iter().any(|k| self.held.contains(k));
                (!blockers.is_empty() && stuck).then(|| format!("\"{}\" espera {}", t.key, quoted(&blockers)))
            })
            .collect();
        (!lines.is_empty()).then(|| format!("Esperando outra tarefa ser concluída: {}.", lines.join("; ")))
    }
}

fn quoted(keys: &[String]) -> String {
    keys.iter().map(|k| format!("\"{k}\"")).collect::<Vec<_>>().join(", ")
}

#[derive(Default)]
pub struct TaskExecutor {
    states: Mutex<HashMap<i64, State>>,
}

impl TaskExecutor {
    fn lock(&self) -> MutexGuard<'_, HashMap<i64, State>> {
        self.states.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn get(&self, workspace_id: i64) -> State {
        self.lock().get(&workspace_id).cloned().unwrap_or(State { workspace_id, ..State::default() })
    }

    /// Alguma destas tarefas está com a conversa do Sandbox.
    pub fn any_claimed(&self, workspace_id: i64, keys: &[String]) -> bool {
        self.lock().get(&workspace_id).is_some_and(|st| keys.iter().any(|k| st.claimed.contains(k)))
    }
}

/// Ao abrir o app: avisa das tarefas que ele deixou pela metade quando fechou (o agente fecha junto).
pub fn note_interrupted(exec: &TaskExecutor, db: &Db) -> AppResult<()> {
    let mut by_workspace: HashMap<i64, Vec<String>> = HashMap::new();
    for (workspace_id, key) in history::interrupted_tasks(&db.conn())? {
        by_workspace.entry(workspace_id).or_default().push(format!("\"{key}\""));
    }
    let mut states = exec.lock();
    for (workspace_id, keys) in by_workspace {
        let stopped_reason = Some(format!(
            "O Terra fechou durante {}. Ligue o Executar sozinho para retomar, ou use Continuar na aba Tarefas.",
            keys.join(", ")
        ));
        states.insert(workspace_id, State { workspace_id, stopped_reason, ..State::default() });
    }
    Ok(())
}

/// A próxima tarefa a executar: as Em andamento da sessão primeiro, depois as A fazer, na ordem do to-do.
/// `busy`: chaves que já estão com algum agente.
pub fn next_task<'a>(todos: &'a [Todo], session_id: i64, busy: &[String]) -> Option<&'a Todo> {
    let in_session = || todos.iter().filter(move |t| t.session_id == Some(session_id) && !busy.contains(&t.key));
    in_session()
        .find(|t| t.status == "in_progress")
        .or_else(|| in_session().find(|t| t.status == "backlog"))
}

/// Pedido mandado ao agente para executar a tarefa. `parallel`: outras podem rodar ao mesmo tempo.
pub fn prompt(t: &Todo, parallel: bool) -> String {
    request("[Executor do Terra]", "as próximas o executor manda depois", t, parallel)
}

/// O mesmo pedido, quando o usuário começa a tarefa no chat do Sandbox.
pub fn chat_prompt(t: &Todo, parallel: bool) -> String {
    request("[Começar]", "não comece outras do to-do", t, parallel)
}

/// O pedido de quando o usuário assume uma tarefa que outro agente estava fazendo.
pub fn take_over_prompt(t: &Todo, parallel: bool) -> String {
    let mut p = request("[Assumir]", "não comece outras do to-do", t, parallel);
    p.push_str("\n\nOutro agente estava fazendo esta tarefa e foi encerrado para você continuar. Confira o que já está nos arquivos antes de mexer e siga de onde ele parou, sem refazer nem desfazer o que ele fez.");
    p
}

fn request(from: &str, rest: &str, t: &Todo, parallel: bool) -> String {
    let mut p = format!("{from} Execute a tarefa \"{}\" (chave `{}`), que está no to-do.\n", t.name, t.key);
    if !t.description.trim().is_empty() {
        p.push_str(&format!("\nDocumentação da tarefa:\n{}\n", t.description.trim()));
    }
    p.push_str(&format!(
        "\nRegistre a tarefa com a chave `{}` antes de mexer em arquivos (ela já existe: registrar retoma) e conclua quando terminar. Faça só esta tarefa; {rest}.",
        t.key
    ));
    if parallel {
        p.push_str(
            "\n\nOutros agentes podem estar executando outras tarefas nesta mesma pasta agora. Mexa só nos arquivos desta tarefa, não desfaça mudanças que você não fez e, ao commitar, limite o commit aos seus arquivos (`git add <arquivos>` e `git commit <arquivos> -m …`). Se o git estiver travado por outro commit, espere e tente de novo.",
        );
    }
    p
}

/// Provedor, modelo, esforço e permissão que o input usaria (Config → Agente → Provedor).
/// O prompt "Melhorar o pedido" (Config → Agente → Time) fica de fora: ele pode parar para perguntar, e o executor roda sozinho.
fn run_options(s: &Settings) -> Option<(String, RunOptions)> {
    let agent = s
        .default_provider
        .clone()
        .filter(|p| providers_facade::find(p).is_some())
        .or_else(|| providers_facade::all().first().map(|a| a.id().to_string()))?;
    let cli = providers_facade::find(&agent)?;
    let cfg = s.providers.get(&agent);
    let model = s.default_model.clone().filter(|m| !m.is_empty());
    let effort = model.as_ref().and_then(|m| cfg.and_then(|c| c.effort.get(m)).cloned());
    let mode = cfg
        .and_then(|c| c.permission_mode.clone())
        .filter(|m| cli.permission_modes().contains(&m.as_str()))
        .or_else(|| cli.default_permission_mode().map(str::to_string));
    Some((agent, RunOptions { permission_mode: mode, model, effort, ..Default::default() }))
}

fn emit(app: &AppHandle, state: &State) {
    let _ = app.emit(EVENT, state.clone());
}

/// Liga ou desliga o Executar sozinho do workspace e guarda a escolha. Ligar já tenta começar,
/// inclusive o que ficou retido; desligar também esvazia a fila.
pub fn set(app: &AppHandle, workspace_id: i64, enabled: bool) -> AppResult<State> {
    settings::set_auto_run(&app.state::<Db>().conn(), workspace_id, enabled)?;
    let exec = app.state::<TaskExecutor>();
    {
        let mut states = exec.lock();
        let st = states.entry(workspace_id).or_insert(State { workspace_id, ..State::default() });
        st.opened = true;
        st.enabled = enabled;
        st.resume(true);
        // Religar é pedir para o executor retomar também o que ficou parado no chat.
        st.claimed.clear();
        if !enabled {
            st.queue.clear();
        }
        emit(app, st);
    }
    if enabled {
        tick(app, workspace_id);
    }
    Ok(exec.get(workspace_id))
}

/// O usuário abriu o workspace. Na primeira vez desde que o app iniciou, liga o Executar sozinho (se ele
/// não foi desligado aqui) e começa ou retoma as tarefas. As que esperam uma resposta continuam esperando.
pub fn open(app: &AppHandle, workspace_id: i64) -> AppResult<State> {
    let (auto, awaiting, taken) = {
        let db = app.state::<Db>();
        let conn = db.conn();
        (
            settings::auto_run(&conn, workspace_id)?,
            history::awaiting_answer(&conn, workspace_id)?,
            history::taken_tasks(&conn, workspace_id)?,
        )
    };
    let exec = app.state::<TaskExecutor>();
    {
        let mut states = exec.lock();
        let st = states.entry(workspace_id).or_insert(State { workspace_id, ..State::default() });
        if !st.opened {
            st.opened = true;
            for key in &taken {
                st.claim(key);
            }
            if auto {
                st.enabled = true;
                st.resume(true);
                if !awaiting.is_empty() {
                    let reason = format!("Esperando a sua resposta em {}, na aba Tarefas.", quoted(&awaiting));
                    st.hold(awaiting, reason);
                }
            }
            emit(app, st);
        }
    }
    tick(app, workspace_id);
    Ok(exec.get(workspace_id))
}

/// O Divisor registrou estas tarefas: entram na fila e começam quando a conversa for liberada.
pub fn enqueue(app: &AppHandle, workspace_id: i64, keys: Vec<String>) {
    let exec = app.state::<TaskExecutor>();
    let mut states = exec.lock();
    let st = states.entry(workspace_id).or_insert(State { workspace_id, ..State::default() });
    st.enqueue(keys);
    emit(app, st);
}

/// "Nova conversa": a fila e as retidas eram da conversa apagada.
pub fn forget(app: &AppHandle, workspace_id: i64) {
    let exec = app.state::<TaskExecutor>();
    let mut states = exec.lock();
    if let Some(st) = states.get_mut(&workspace_id) {
        st.queue.clear();
        st.claimed.clear();
        st.resume(true);
        emit(app, st);
    }
}

/// Uma execução terminou no workspace: de uma tarefa (`task`) ou da conversa do Sandbox.
/// `unfinished`: tarefas registradas por uma conversa que parou no meio (Parar, erro ou pergunta).
pub fn on_run_finished(app: &AppHandle, workspace_id: i64, task: Option<&str>, unfinished: Vec<String>) {
    let mut open = task.map_or(unfinished, |k| vec![k.to_string()]);
    {
        let db = app.state::<Db>();
        let conn = db.conn();
        open.retain(|k| {
            let found = todo::find_by_key(&conn, workspace_id, k).ok().flatten();
            // Apagada no meio também não prende as outras.
            found.is_some_and(|t| t.status != "done")
        });
    }
    {
        let exec = app.state::<TaskExecutor>();
        let mut states = exec.lock();
        let st = states.entry(workspace_id).or_insert(State { workspace_id, ..State::default() });
        if let Some(key) = task {
            st.running.retain(|k| k != key);
            // Assumida no Sandbox: o fim desta execução não retém nem pausa.
            if st.claimed.iter().any(|k| k == key) {
                open.clear();
            }
        }
        if !open.is_empty() {
            let reason = if task.is_some() {
                format!("A execução terminou sem concluir {}. Responda ou continue na aba Tarefas para seguir com as próximas.", quoted(&open))
            } else {
                format!("A conversa parou antes de concluir {}. Mande outra mensagem para seguir.", quoted(&open))
            };
            st.hold(open, reason);
        } else if let Some(key) = task.filter(|k| st.queue.iter().any(|q| q == k)) {
            // Um pedido novo retomou a tarefa enquanto ela rodava: a conclusão era do pedido anterior.
            let db = app.state::<Db>();
            let conn = db.conn();
            if let Ok(Some(t)) = todo::find_by_key(&conn, workspace_id, key) {
                let again = todo::TodoPatch { status: Some("in_progress".into()), ..Default::default() };
                let _ = todo::update(&conn, t.id, again);
            }
        }
        emit(app, st);
    }
    tick(app, workspace_id);
}

/// As tarefas mudaram (o usuário criou ou mexeu em uma): se houver vaga, começa.
pub fn on_todos_changed(app: &AppHandle, workspace_id: i64) {
    tick(app, workspace_id);
}

/// O número de tasks simultâneas aumentou: preenche as vagas novas.
pub fn on_limit_raised(app: &AppHandle) {
    let ids: Vec<i64> = app.state::<TaskExecutor>().lock().keys().copied().collect();
    for id in ids {
        tick(app, id);
    }
}

/// O usuário respondeu a uma tarefa parada (pergunta do agente, ação bloqueada…): continua ela
/// na mesma conversa, com o executor ligado ou não.
pub fn reply(
    app: &AppHandle,
    workspace_id: i64,
    key: &str,
    agent: &str,
    text: &str,
    options: RunOptions,
) -> AppResult<String> {
    let exec = app.state::<TaskExecutor>();
    let mut states = exec.lock();
    if app.state::<Runner>().chat_has(workspace_id, key) {
        return Err("esta tarefa está com o agente do Sandbox".into());
    }
    let run_id = runner::send(app, workspace_id, Some(key), agent, text, options)?;
    let st = states.entry(workspace_id).or_insert(State { workspace_id, ..State::default() });
    // Continuada na aba Tarefas, deixa de ser da conversa.
    st.claimed.retain(|k| k != key);
    st.running.push(key.to_string());
    emit(app, st);
    Ok(run_id)
}

/// O usuário mandou começar uma tarefa no chat do Sandbox. Ela fica em andamento e é da conversa.
pub fn start_in_chat(
    app: &AppHandle,
    workspace_id: i64,
    todo_id: i64,
    agent: &str,
    options: RunOptions,
) -> AppResult<String> {
    let exec = app.state::<TaskExecutor>();
    // Com a trava, o executor não pega a tarefa entre a mudança de status e o início do agente.
    let mut states = exec.lock();
    let st = states.entry(workspace_id).or_insert(State { workspace_id, ..State::default() });
    let db = app.state::<Db>();
    let (task, parallel) = {
        let conn = db.conn();
        let t = todo::get(&conn, todo_id)?;
        if t.workspace_id != workspace_id || t.status == "done" {
            return Err("esta tarefa não pode ser começada".into());
        }
        if st.running.contains(&t.key) || app.state::<Runner>().registered(workspace_id).contains(&t.key) {
            return Err("um agente já está fazendo esta tarefa".into());
        }
        (t, !st.running.is_empty() || settings::get(&conn)?.parallel_tasks() > 1)
    };
    let run_id = runner::send_task(app, workspace_id, &task.key, agent, &chat_prompt(&task, parallel), None, options)?;
    st.claim(&task.key);
    let patch = todo::TodoPatch { status: Some("in_progress".into()), ..Default::default() };
    todo::update(&db.conn(), task.id, patch)?;
    let _ = app.emit(runner::EVENT_TODOS, WorkspaceRef { workspace_id });
    emit(app, st);
    Ok(run_id)
}

/// O usuário assumiu no Sandbox uma tarefa que está rodando: o agente dela é encerrado e a conversa
/// continua de onde ele parou. As outras seguem.
pub fn take_over(
    app: &AppHandle,
    workspace_id: i64,
    todo_id: i64,
    agent: &str,
    options: RunOptions,
) -> AppResult<String> {
    let exec = app.state::<TaskExecutor>();
    let mut states = exec.lock();
    let st = states.entry(workspace_id).or_insert(State { workspace_id, ..State::default() });
    let db = app.state::<Db>();
    let (task, parallel) = {
        let conn = db.conn();
        let t = todo::get(&conn, todo_id)?;
        if t.workspace_id != workspace_id || t.status != "in_progress" || !st.running.contains(&t.key) {
            return Err("nenhum agente está fazendo esta tarefa".into());
        }
        (t, st.running.len() > 1 || settings::get(&conn)?.parallel_tasks() > 1)
    };
    // Antes de encerrar: sem onde continuar, a tarefa segue rodando.
    runner::check_chat(app, workspace_id, agent)?;
    // Antes de encerrar também: o executor não a retém nem a pega de volta.
    st.claim(&task.key);
    let context = runner::take_over(app, workspace_id, &task.key)?;
    let prompt = take_over_prompt(&task, parallel);
    let run_id = runner::send_task(app, workspace_id, &task.key, agent, &prompt, context, options);
    emit(app, st);
    run_id
}

/// Com a conversa do Sandbox parada, manda as próximas tarefas até ocupar todas as vagas.
fn tick(app: &AppHandle, workspace_id: i64) {
    let exec = app.state::<TaskExecutor>();
    // A trava fica com o executor enquanto ele decide e inicia: duas chamadas ao mesmo tempo não
    // iniciam a mesma tarefa, e uma execução que termina logo só é tratada depois de entrar em `running`.
    let mut states = exec.lock();
    let Some(st) = states.get_mut(&workspace_id) else { return };
    if (!st.enabled && st.queue.is_empty() && !st.paused && !st.waiting)
        || app.state::<Runner>().is_running(workspace_id, None)
    {
        return;
    }
    if std::mem::take(&mut st.waiting) {
        st.stopped_reason = None;
    }
    loop {
        match start_next(app, workspace_id, st) {
            Ok(true) => {}
            Ok(false) => break,
            Err(e) => {
                st.stopped_reason = Some(format!("Não consegui iniciar o agente: {}", e.0));
                break;
            }
        }
    }
    if !st.paused {
        if let Ok(Some(reason)) = waiting(app, workspace_id, st) {
            st.stopped_reason = Some(reason);
            st.waiting = true;
        }
    }
    emit(app, st);
}

fn waiting(app: &AppHandle, workspace_id: i64, st: &State) -> AppResult<Option<String>> {
    let db = app.state::<Db>();
    let conn = db.conn();
    let sess = session::current(&conn, workspace_id)?;
    Ok(st.waiting_reason(&todo::list(&conn, workspace_id)?, sess.id))
}

/// Marca a próxima tarefa como em andamento e manda um agente executá-la. `false` = sem vaga ou nada pendente.
fn start_next(app: &AppHandle, workspace_id: i64, st: &mut State) -> AppResult<bool> {
    let db = app.state::<Db>();
    let mut busy = app.state::<Runner>().registered(workspace_id);
    busy.extend_from_slice(&st.running);
    let (task, (agent, options), max) = {
        let conn = db.conn();
        let cfg = settings::get(&conn)?;
        let max = cfg.parallel_tasks();
        let sess = session::current(&conn, workspace_id)?;
        let todos = todo::list(&conn, workspace_id)?;
        st.refresh(&todos);
        if st.running.len() >= max {
            return Ok(false);
        }
        let Some(t) = st.next(&todos, sess.id, &busy).cloned() else { return Ok(false) };
        let opts = run_options(&cfg).ok_or("nenhum provedor configurado")?;
        if t.status != "in_progress" {
            todo::update(&conn, t.id, todo::TodoPatch { status: Some("in_progress".into()), ..Default::default() })?;
        }
        (t, opts, max)
    };
    let _ = app.emit(runner::EVENT_TODOS, WorkspaceRef { workspace_id });
    if let Err(e) = runner::send(app, workspace_id, Some(&task.key), &agent, &prompt(&task, max > 1), options) {
        // Retida, para não tentar de novo a cada mudança no to-do.
        st.hold(vec![task.key], String::new());
        return Err(e);
    }
    st.queue.retain(|k| *k != task.key);
    st.running.push(task.key);
    st.stopped_reason = None;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(id: i64, status: &str, session: i64) -> Todo {
        Todo {
            id,
            workspace_id: 1,
            name: format!("t{id}"),
            description: String::new(),
            tag: String::new(),
            status: status.into(),
            date: "2026-12-28".into(),
            created_at: String::new(),
            updated_at: String::new(),
            session_id: Some(session),
            session_number: Some(session),
            key: format!("t{id}"),
            summary: vec![],
            commit_hash: None,
            origin: "user".into(),
            depends_on: vec![],
        }
    }

    #[test]
    fn active_primeiro_depois_todo_de_cima_para_baixo() {
        let list = [t(1, "backlog", 2), t(2, "done", 2), t(3, "in_progress", 2), t(4, "in_progress", 2)];
        assert_eq!(next_task(&list, 2, &[]).map(|t| t.id), Some(3));
        let list = [t(1, "done", 2), t(2, "backlog", 2), t(3, "backlog", 2)];
        assert_eq!(next_task(&list, 2, &[]).map(|t| t.id), Some(2));
    }

    #[test]
    fn ignora_outras_sessoes_e_concluidas() {
        let list = [t(1, "in_progress", 1), t(2, "done", 2)];
        assert!(next_task(&list, 2, &[]).is_none());
    }

    #[test]
    fn pula_as_que_ja_estao_com_um_agente() {
        let list = [t(1, "in_progress", 2), t(2, "backlog", 2), t(3, "backlog", 2)];
        let next = |busy: &[&str]| {
            let busy: Vec<String> = busy.iter().map(|k| k.to_string()).collect();
            next_task(&list, 2, &busy).map(|t| t.id)
        };
        assert_eq!(next(&["t1"]), Some(2));
        assert_eq!(next(&["t1", "t2"]), Some(3));
        assert_eq!(next(&["t1", "t2", "t3"]), None);
    }

    fn keys(list: &[&str]) -> Vec<String> {
        list.iter().map(|k| k.to_string()).collect()
    }

    #[test]
    fn fila_do_divisor_roda_na_ordem_antes_das_outras() {
        let list = [t(1, "in_progress", 2), t(2, "in_progress", 2), t(3, "in_progress", 2)];
        let mut st = State::default();
        assert!(st.next(&list, 2, &[]).is_none());
        st.enqueue(keys(&["t3", "t2"]));
        assert_eq!(st.next(&list, 2, &[]).map(|t| t.id), Some(3));
        assert_eq!(st.next(&list, 2, &keys(&["t3"])).map(|t| t.id), Some(2));
        // A t1 não é da fila: só com o Executar sozinho ligado.
        assert!(st.next(&list, 2, &keys(&["t3", "t2"])).is_none());
        st.enabled = true;
        assert_eq!(st.next(&list, 2, &keys(&["t3", "t2"])).map(|t| t.id), Some(1));
    }

    #[test]
    fn retida_pausa_ate_concluir() {
        let mut list = [t(1, "in_progress", 2), t(2, "backlog", 2)];
        let mut st = State { enabled: true, ..State::default() };
        st.hold(keys(&["t1"]), "parou".into());
        st.refresh(&list);
        assert!(st.next(&list, 2, &[]).is_none());
        list[0].status = "done".into();
        st.refresh(&list);
        assert_eq!(st.stopped_reason, None);
        assert_eq!(st.next(&list, 2, &[]).map(|t| t.id), Some(2));
    }

    #[test]
    fn pedido_novo_segue_sem_repetir_a_retida() {
        let list = [t(1, "in_progress", 2), t(2, "in_progress", 2)];
        let mut st = State { enabled: true, ..State::default() };
        st.hold(keys(&["t1"]), "parou".into());
        st.enqueue(keys(&["t2"]));
        assert_eq!(st.next(&list, 2, &[]).map(|t| t.id), Some(2));
        assert!(st.next(&list, 2, &keys(&["t2"])).is_none());
        // Retomada pelo pedido, volta para a fila.
        st.enqueue(keys(&["t1"]));
        assert_eq!(st.next(&list, 2, &keys(&["t2"])).map(|t| t.id), Some(1));
    }

    #[test]
    fn tarefa_do_chat_fica_fora_do_executor() {
        let mut list = [t(1, "in_progress", 2), t(2, "backlog", 2)];
        let mut st = State { enabled: true, ..State::default() };
        st.enqueue(keys(&["t1"]));
        st.hold(keys(&["t1"]), "parou".into());
        st.claim("t1");
        assert_eq!(st.stopped_reason, None);
        assert_eq!(st.next(&list, 2, &[]).map(|t| t.id), Some(2));
        // Nem o Divisor, registrando a mesma chave, a tira do chat.
        st.enqueue(keys(&["t1"]));
        assert_eq!(st.next(&list, 2, &keys(&["t2"])).map(|t| t.id), None);
        list[0].status = "done".into();
        st.refresh(&list);
        assert!(st.claimed.is_empty());
    }

    fn after(mut task: Todo, deps: &[&str]) -> Todo {
        task.depends_on = keys(deps);
        task
    }

    #[test]
    fn dependente_espera_e_as_independentes_seguem() {
        let mut list = vec![
            t(1, "in_progress", 2),
            after(t(2, "in_progress", 2), &["t1"]),
            t(3, "in_progress", 2),
        ];
        let mut st = State::default();
        st.enqueue(keys(&["t1", "t2", "t3"]));
        let next = |st: &State, list: &[Todo], busy: &[&str]| st.next(list, 2, &keys(busy)).map(|t| t.id);
        assert_eq!(next(&st, &list, &[]), Some(1));
        st.running = keys(&["t1"]);
        assert_eq!(next(&st, &list, &["t1"]), Some(3));
        assert_eq!(st.waiting_reason(&list, 2), None);
        // Concluída, mas com o agente ainda rodando: espera o fim dele.
        list[0].status = "done".into();
        assert_eq!(next(&st, &list, &["t1", "t3"]), None);
        st.running.clear();
        st.refresh(&list);
        assert_eq!(next(&st, &list, &["t3"]), Some(2));
    }

    #[test]
    fn anterior_parada_mostra_o_motivo_e_apagada_nao_prende() {
        let mut list = vec![t(1, "in_progress", 2), after(t(2, "backlog", 2), &["t1"])];
        let mut st = State { enabled: true, ..State::default() };
        st.hold(keys(&["t1"]), "parou".into());
        st.enqueue(keys(&["t2"]));
        st.refresh(&list);
        assert!(st.next(&list, 2, &[]).is_none());
        let reason = st.waiting_reason(&list, 2).unwrap();
        assert!(reason.contains("\"t2\" espera \"t1\""), "{reason}");
        list.remove(0);
        st.refresh(&list);
        assert_eq!(st.next(&list, 2, &[]).map(|t| t.id), Some(2));
        assert_eq!(st.waiting_reason(&[], 2), None);
    }

    #[test]
    fn retomada_da_sessao_respeita_a_ordem() {
        // Depois de reabrir o app não há fila: a ordem vem do to-do.
        let mut list = [after(t(1, "in_progress", 2), &["t2"]), t(2, "backlog", 2)];
        let st = State { enabled: true, ..State::default() };
        assert_eq!(st.next(&list, 2, &[]).map(|t| t.id), Some(2));
        list[1].status = "done".into();
        assert_eq!(st.next(&list, 2, &[]).map(|t| t.id), Some(1));
    }

    #[test]
    fn pedido_tem_chave_e_documentacao() {
        let mut task = t(7, "backlog", 1);
        task.description = "O que muda: x".into();
        assert!(prompt(&task, true).contains("Outros agentes"));
        let p = prompt(&task, false);
        assert!(!p.contains("Outros agentes"));
        assert!(p.contains("chave `t7`"));
        assert!(chat_prompt(&task, false).starts_with("[Começar] Execute a tarefa"));
        assert!(take_over_prompt(&task, false).starts_with("[Assumir] "));
        assert!(take_over_prompt(&task, false).contains("sem refazer nem desfazer"));
        assert!(p.contains("Documentação da tarefa:\nO que muda: x"));
    }
}
