use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Stdio};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use terra_cli::adapter::{CliAdapter, RunOptions};
use terra_cli::providers_facade;
use terra_cli::event::AgentEvent;
use crate::handover;
use super::history::{self, RunRef};
use terra_cli::memory::{self, Job};
use terra_cli::process;
use crate::questions;
use crate::splitter::{self, SplitterOptions};
use crate::tasks::{self, TaskAction};
use crate::usage;
use crate::{git, session, settings, todo, workspace};
use crate::execution::task_executor;
use terra_base::db::Db;
use terra_base::error::{AppError, AppResult};

pub const EVENT_MESSAGE: &str = "agent://message";
pub const EVENT_STATUS: &str = "agent://status";
/// As tarefas do workspace mudaram (o agente registrou ou concluiu uma).
pub const EVENT_TODOS: &str = "todo://changed";
/// Foram gastos mais tokens.
pub const EVENT_USAGE: &str = "usage://changed";

/// Processos de agente em execução, por `run_id`. Em cada workspace: no máximo uma conversa
/// do Sandbox e uma execução por tarefa do executor.
#[derive(Default)]
pub struct Runner {
    running: Mutex<HashMap<String, Running>>,
}

/// A CLI e o job com o teto de memória dela (e dos programas que ela abriu).
struct Running {
    workspace_id: i64,
    /// Tarefa do executor. `None` = conversa do Sandbox.
    task: Option<String>,
    /// Tarefas que esta execução registrou: são dela, o executor não manda outro agente fazer.
    registered: Vec<String>,
    /// `None` = o Divisor terminou e o agente ainda não começou: a conversa continua ocupada.
    child: Option<Child>,
    job: Option<Job>,
    /// O usuário mandou parar.
    cancelled: bool,
}

/// O que a execução faz com o pedido.
enum Stage {
    /// O agente recebe o pedido e, se precisar, ele mesmo divide em tarefas.
    Direct,
    /// O Divisor analisa e registra as tarefas. Com o Executar sozinho ligado, vão para a fila do executor.
    /// Desligado, sem nenhuma tarefa (pergunta, dúvida antes) ou com erro, `next` vai para o agente da conversa.
    Split { splitter: SplitterOptions, next: Request },
    /// O agente da conversa entra no lugar do Divisor. `after`: a execução do Divisor.
    /// `tasks`: as que o Divisor registrou e este agente faz (Executar sozinho desligado).
    Execute { after: String, tasks: Vec<String> },
}

/// Um pedido para um agente.
#[derive(Clone)]
struct Request {
    workspace_id: i64,
    task: Option<String>,
    agent: String,
    prompt: String,
    opts: RunOptions,
    /// Tarefas que já são desta execução quando ela começa (o Começar e o Assumir do to-do).
    tasks: Vec<String>,
    /// Vai para a CLI antes do pedido, sem aparecer no histórico.
    context: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceRef {
    pub workspace_id: i64,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    workspace_id: i64,
    /// Tarefa do executor que começou ou terminou. `None` = conversa do Sandbox.
    task_key: Option<String>,
    running: bool,
    /// Ainda há algum agente rodando no workspace (conversa ou tarefa).
    workspace_running: bool,
}

impl Runner {
    /// A conversa do Sandbox (`task` = `None`) ou a tarefa está rodando.
    pub fn is_running(&self, workspace_id: i64, task: Option<&str>) -> bool {
        self.lock().values().any(|r| r.is(workspace_id, task))
    }

    /// Algum agente está rodando no workspace.
    pub fn any_running(&self, workspace_id: i64) -> bool {
        self.lock().values().any(|r| r.workspace_id == workspace_id)
    }

    /// Execuções de agente em andamento, em todos os workspaces.
    pub fn count(&self) -> usize {
        self.lock().len()
    }

    /// Tarefas registradas pelas execuções que ainda estão rodando no workspace.
    pub fn registered(&self, workspace_id: i64) -> Vec<String> {
        let running = self.lock();
        running.values().filter(|r| r.workspace_id == workspace_id).flat_map(|r| r.registered.clone()).collect()
    }

    fn register(&self, run_id: &str, key: String) {
        if let Some(r) = self.lock().get_mut(run_id) {
            if !r.registered.contains(&key) {
                r.registered.push(key);
            }
        }
    }

    /// A conversa do Sandbox está fazendo esta tarefa.
    pub fn chat_has(&self, workspace_id: i64, key: &str) -> bool {
        self.lock().values().any(|r| r.is(workspace_id, None) && r.registered.iter().any(|k| k == key))
    }

    pub fn cancel(&self, workspace_id: i64, task: Option<&str>) -> AppResult<()> {
        if let Some(r) = self.lock().values_mut().find(|r| r.is(workspace_id, task)) {
            r.stop()?;
        }
        Ok(())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Running>> {
        self.running.lock().unwrap_or_else(|p| p.into_inner())
    }
}

impl Running {
    fn stop(&mut self) -> std::io::Result<()> {
        self.cancelled = true;
        // Com job, para a árvore toda: a CLI e o que ela iniciou.
        match (&self.job, &mut self.child) {
            (Some(job), _) => job.terminate(),
            (None, Some(child)) => child.kill()?,
            (None, None) => {}
        }
        Ok(())
    }

    fn is(&self, workspace_id: i64, task: Option<&str>) -> bool {
        self.workspace_id == workspace_id && self.task.as_deref() == task
    }
}

/// Envia `prompt` para o agente rodando na pasta do workspace, na conversa do Sandbox
/// (`task` = `None`) ou no histórico de uma tarefa do executor. Na conversa, com `opts.splitter`,
/// o Divisor roda antes: com o Executar sozinho ligado, as tarefas que ele registrar vão para o executor;
/// desligado, o próprio agente da conversa as faz. Sem nenhuma, o agente responde.
/// A saída chega ao frontend pelos eventos `agent://message` e `agent://status`.
pub fn send(
    app: &AppHandle,
    workspace_id: i64,
    task: Option<&str>,
    agent_id: &str,
    prompt: &str,
    mut opts: RunOptions,
) -> AppResult<String> {
    let prompt = prompt.trim();
    if prompt.is_empty() {
        return Err("mensagem vazia".into());
    }
    if app.state::<Runner>().is_running(workspace_id, task) {
        return Err("o agente ainda está trabalhando neste workspace".into());
    }
    // Sem o agente que executa, não adianta dividir.
    find_cli(agent_id)?;
    opts.subagent_text = task.is_some();
    let splitter = opts.splitter.take().filter(|_| task.is_none());
    let req = Request {
        workspace_id,
        task: task.map(str::to_string),
        agent: agent_id.into(),
        prompt: prompt.into(),
        opts,
        tasks: vec![],
        context: None,
    };

    let Some(splitter) = splitter else { return launch(app, req, Stage::Direct) };
    let divide = Request {
        agent: splitter.agent.clone(),
        opts: RunOptions {
            model: splitter.model.clone(),
            effort: splitter.effort.clone(),
            read_only: true,
            ..Default::default()
        },
        ..req.clone()
    };
    launch(app, divide, Stage::Split { splitter, next: req.clone() }).or_else(|e| {
        // O pedido já está na conversa; o agente segue e divide ele mesmo.
        let run = RunRef { workspace_id, agent: agent_id.into(), run_id: new_run_id(), task_key: None };
        emit(app, &run, None, &AgentEvent::Error { message: format!("O Divisor não rodou: {}. O agente vai dividir o pedido.", e.0) });
        start(app, req, Stage::Direct, false)
    })
}

/// Assumir: encerra só o agente da tarefa, deixando no histórico dela que ela passou para o Sandbox.
/// Devolve o contexto do que ele já fez, para quem vai continuar.
pub fn take_over(app: &AppHandle, workspace_id: i64, key: &str) -> AppResult<Option<String>> {
    let found = {
        let runner = app.state::<Runner>();
        let running = runner.lock();
        running.iter().find(|(_, r)| r.is(workspace_id, Some(key))).map(|(id, _)| id.clone())
    };
    if let Some(run_id) = found {
        let db = app.state::<Db>();
        // O agente da execução é o que já está no histórico dela.
        let agent = history::list(&db.conn(), workspace_id, Some(key))?.pop().map(|m| m.agent).unwrap_or_default();
        let run = RunRef { workspace_id, agent, run_id, task_key: Some(key.into()) };
        emit(app, &run, None, &AgentEvent::Taken);
        app.state::<Runner>().cancel(workspace_id, Some(key))?;
    }
    let past = history::list(&app.state::<Db>().conn(), workspace_id, Some(key))?;
    Ok(handover::context(&past))
}

/// Manda uma tarefa do to-do para a conversa do Sandbox, sem o Divisor: ela já está registrada.
/// A tarefa é da execução desde o início, então o executor não manda outro agente fazer.
pub fn send_task(
    app: &AppHandle,
    workspace_id: i64,
    key: &str,
    agent_id: &str,
    prompt: &str,
    context: Option<String>,
    mut opts: RunOptions,
) -> AppResult<String> {
    check_chat(app, workspace_id, agent_id)?;
    opts.splitter = None;
    let req = Request {
        workspace_id,
        task: None,
        agent: agent_id.into(),
        prompt: prompt.into(),
        opts,
        tasks: vec![key.into()],
        context,
    };
    launch(app, req, Stage::Direct)
}

/// A conversa do Sandbox está livre e a CLI existe.
pub fn check_chat(app: &AppHandle, workspace_id: i64, agent_id: &str) -> AppResult<()> {
    if app.state::<Runner>().is_running(workspace_id, None) {
        return Err("o agente ainda está trabalhando neste workspace".into());
    }
    find_cli(agent_id).map(drop)
}

/// A CLI do agente e o executável dela no PATH.
fn find_cli(id: &str) -> AppResult<(Box<dyn CliAdapter>, PathBuf)> {
    providers_facade::resolve(id).map_err(AppError)
}

/// Cria o provedor da execução: adaptador, binário e o login pela fachada.
fn create_cli(id: &str) -> AppResult<(Box<dyn CliAdapter>, PathBuf)> {
    let created = providers_facade::create(id).map_err(AppError)?;
    Ok((created.adapter, created.binary))
}

/// Mostra o pedido do usuário na conversa e inicia a CLI.
fn launch(app: &AppHandle, req: Request, stage: Stage) -> AppResult<String> {
    start(app, req, stage, true)
}

/// Inicia a CLI do pedido. `show`: o pedido ainda não está na conversa.
fn start(app: &AppHandle, req: Request, stage: Stage, show: bool) -> AppResult<String> {
    let Request { workspace_id, task, agent: agent_id, prompt, opts, tasks: taken, context } = req;
    let task = task.as_deref();
    let db = app.state::<Db>();
    let (ws, resume, sess, open, cfg, past, auto) = {
        let conn = db.conn();
        (
            workspace::get(&conn, workspace_id)?,
            match (&stage, task) {
                // O Divisor não entra na conversa da CLI: recebe um resumo dela.
                (Stage::Split { .. }, _) => None,
                (_, Some(key)) => history::task_session(&conn, workspace_id, &agent_id, key)?,
                (_, None) => history::session(&conn, workspace_id, &agent_id)?,
            },
            session::current(&conn, workspace_id)?,
            todo::open_in_session(&conn, workspace_id)?,
            settings::get(&conn)?,
            if task.is_none() { history::list(&conn, workspace_id, None)? } else { vec![] },
            settings::auto_run(&conn, workspace_id)?,
        )
    };
    let run = RunRef {
        workspace_id,
        agent: agent_id.clone(),
        run_id: new_run_id(),
        task_key: task.map(str::to_string),
    };
    // O histórico guarda só o que o usuário escreveu; a CLI recebe as instruções junto.
    if show {
        // A mensagem é para o agente que executa, mesmo quando o Divisor lê primeiro.
        let to = match &stage {
            Stage::Split { next, .. } => RunRef { agent: next.agent.clone(), ..run.clone() },
            _ => run.clone(),
        };
        emit(app, &to, None, &AgentEvent::User { text: prompt.clone() });
    }
    let (adapter, binary) = create_cli(&agent_id)?;
    let ws_path = PathBuf::from(&ws.path);
    let full = match &stage {
        Stage::Split { splitter, next } => {
            // Desligado, um agente só faz todas: não precisa juntar as que mexem nos mesmos arquivos.
            let parallel = if auto { cfg.parallel_tasks() } else { 1 };
            let rules =
                splitter::instructions(&splitter.prompt, next.opts.instructions(), next.opts.yolo(), parallel, sess.number, &open);
            with_instructions(Some(&rules), &splitter::request(&past, &prompt))
        }
        Stage::Direct | Stage::Execute { .. } => {
            // A aba Teams manda o prompt do bot nas instruções; as regras do to-do ficam de fora.
            let teams = task.is_some_and(|k| k.starts_with(terra_agente::teams::KEY_PREFIX));
            // O agente pesquisa as tarefas rodando o próprio Terra (`terra tarefas`).
            let lookup = std::env::current_exe().ok().map(|exe| crate::lookup::instructions(&exe));
            let mut rules = if teams {
                questions::instructions().to_string()
            } else {
                format!(
                    "{}\n\n{}",
                    tasks::instructions(sess.number, &open, git::is_repo(&ws_path), lookup.as_deref()),
                    questions::instructions()
                )
            };
            if let Stage::Execute { tasks, .. } = &stage {
                if !tasks.is_empty() {
                    rules = format!("{rules}\n\n{}", splitter::handoff(tasks));
                }
            }
            let request = [splitter::missed(&past, &prompt), context, Some(prompt.clone())]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join("\n\n");
            with_instructions(opts.full_instructions(Some(&rules)).as_deref(), &request)
        }
    };

    let mut cmd = process::command(&binary);
    cmd.args(adapter.args(&opts, resume.as_deref(), &full))
        .current_dir(&ws.path)
        .env(crate::lookup::ENV_DB, db.path())
        .env(crate::lookup::ENV_WORKSPACE, workspace_id.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let msg = format!("não foi possível iniciar {}: {e}", adapter.label());
            // Nas etapas do Divisor, quem chamou mostra a falha (e, se der, segue com o agente).
            if matches!(stage, Stage::Direct) {
                emit(app, &run, None, &AgentEvent::Error { message: msg.clone() });
            }
            return Err(AppError(msg));
        }
    };

    // Entra no job antes de a CLI ter tempo de abrir outros processos: eles herdam o teto.
    // Tarefas em paralelo dividem o teto entre elas.
    let parts = if task.is_some() { cfg.parallel_tasks() } else { 1 };
    let limit = memory::limit_bytes(cfg.memory_limit_mb).map(|l| memory::share(l, parts));
    let job = memory::attach(&child, limit);

    let stdin = child.stdin.take();
    let stdout = child.stdout.take().expect("stdout piped");
    let stderr = child.stderr.take().expect("stderr piped");
    {
        let runner = app.state::<Runner>();
        let mut running = runner.lock();
        let mut entry = Running {
            workspace_id,
            task: run.task_key.clone(),
            registered: taken,
            child: Some(child),
            job,
            cancelled: false,
        };
        // Troca de lugar com o Divisor de uma vez: a conversa não fica livre nem por um instante,
        // e um Parar que chegou entre os dois vale para o agente.
        if let Stage::Execute { after, .. } = &stage {
            if let Some(prev) = running.remove(after) {
                entry.registered = prev.registered;
                if prev.cancelled {
                    let _ = entry.stop();
                }
            }
        }
        running.insert(run.run_id.clone(), entry);
    }
    if matches!(stage, Stage::Split { .. }) {
        emit(app, &run, None, &AgentEvent::Splitter { model: opts.model().map(str::to_string) });
    }
    emit_status(app, &run, true);

    // Fechar o stdin logo avisa a CLI que não vem mais nada. Se ela já saiu, o motivo vem no stderr.
    if let Some(mut stdin) = stdin {
        if adapter.prompt_on_stdin() {
            let _ = stdin.write_all(full.as_bytes());
        }
    }

    let err_thread = std::thread::spawn(move || {
        let mut buf = String::new();
        let _ = BufReader::new(stderr).read_to_string(&mut buf);
        buf
    });

    let app = app.clone();
    let run_id = run.run_id.clone();
    std::thread::spawn(move || {
        let (keys, asked) = follow(&app, &run, &ws_path, stdout, matches!(stage, Stage::Split { .. }));

        // A CLI fechou a saída; a entrada em `running` fica até o fim, para a conversa seguir ocupada.
        let (child, job) = match app.state::<Runner>().lock().get_mut(&run.run_id) {
            Some(r) => (r.child.take(), r.job.take()),
            None => (None, None),
        };
        let code = child.and_then(|mut c| c.wait().ok()).and_then(|s| s.code());
        let stderr = err_thread.join().unwrap_or_default();
        if code != Some(0) && !stderr.trim().is_empty() {
            emit(&app, &run, None, &AgentEvent::Error { message: stderr.trim().into() });
        }
        if let Some(job) = job.as_ref().filter(|j| memory::hit_limit(j)) {
            let message = format!(
                "O agente e os programas que ele abriu chegaram ao limite de memória ({}). Algum processo pode ter sido encerrado por falta de memória. Ajuste em Config → Provedor → Memória.",
                memory::format_gb(job.limit)
            );
            emit(&app, &run, None, &AgentEvent::Error { message });
        }
        // Fechar o job encerra o que o agente deixou rodando.
        drop(job);
        emit(&app, &run, None, &AgentEvent::Exit { code });

        let cancelled = app.state::<Runner>().lock().get(&run.run_id).is_none_or(|r| r.cancelled);
        // A conversa parou no meio: o executor não continua sozinho as tarefas que ela registrou.
        let mut halted = cancelled || asked || code != Some(0);
        if let Stage::Split { next, .. } = stage {
            // Lido agora: o usuário pode ter mudado enquanto o Divisor rodava.
            let auto = settings::auto_run(&app.state::<Db>().conn(), workspace_id).unwrap_or(true);
            // Tarefa que é do chat (Começar) continua nele, mesmo com o Executar sozinho ligado.
            let in_chat = !auto || app.state::<task_executor::TaskExecutor>().any_claimed(workspace_id, &keys);
            if !in_chat && !cancelled && code == Some(0) && !keys.is_empty() {
                let text = "Cada tarefa vai para um agente. Acompanhe na aba Tarefas.".into();
                emit(&app, &run, None, &AgentEvent::Text { text });
                // Entra na fila antes de liberar a conversa: nenhuma outra tarefa passa na frente.
                task_executor::enqueue(&app, workspace_id, keys);
            } else if !cancelled {
                if code != Some(0) {
                    let message = "O Divisor não terminou. O agente vai dividir o pedido.".into();
                    emit(&app, &run, None, &AgentEvent::Error { message });
                }
                let tasks = if in_chat { keys } else { vec![] };
                match start(&app, next, Stage::Execute { after: run.run_id.clone(), tasks }, false) {
                    Ok(_) => return,
                    Err(e) => emit(&app, &run, None, &AgentEvent::Error { message: e.0 }),
                }
                halted = true;
            }
        }
        let registered = app.state::<Runner>().lock().remove(&run.run_id).map(|r| r.registered).unwrap_or_default();
        emit_status(&app, &run, false);
        let unfinished = if halted { registered } else { vec![] };
        task_executor::on_run_finished(&app, workspace_id, run.task_key.as_deref(), unfinished);
    });

    Ok(run_id)
}

/// Lê a saída da CLI até o fim, gravando e mostrando cada evento.
/// Devolve as chaves das tarefas registradas ou retomadas, na ordem, e se o agente fez alguma pergunta.
fn follow(app: &AppHandle, run: &RunRef, ws_path: &Path, stdout: ChildStdout, splitting: bool) -> (Vec<String>, bool) {
    let workspace_id = run.workspace_id;
    let adapter = providers_facade::find(&run.agent).expect("adapter");
    let mut last_session: Option<String> = None;
    let mut keys: Vec<String> = Vec::new();
    let mut has_question = false;
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        let parent = adapter.parent_of(&line);
        let parent = parent.as_deref();
        if let Some(tokens) = adapter.tokens_of(&line) {
            let role = match (&run.task_key, splitting) {
                (_, true) => "divisor",
                (Some(_), _) => "executor",
                (None, _) => "agente",
            };
            let db = app.state::<Db>();
            let store = app.state::<usage::Store>();
            match store.record(&db.conn(), workspace_id, &run.agent, role, tokens) {
                Ok(()) => drop(app.emit(EVENT_USAGE, WorkspaceRef { workspace_id })),
                Err(e) => eprintln!("terra: falha ao gravar o uso: {}", e.0),
            }
        }
        for ev in adapter.parse_line(&line) {
            if let AgentEvent::Session { session_id, .. } = &ev {
                // Algumas CLIs repetem a sessão em todo evento.
                if last_session.as_deref() == Some(session_id) {
                    continue;
                }
                last_session = Some(session_id.clone());
                // A sessão de uma tarefa sai do histórico dela (`history::task_session`).
                // A do Divisor não é a da conversa: não pode ser retomada por ela.
                if run.task_key.is_none() && !splitting {
                    let db = app.state::<Db>();
                    let _ = history::save_session(&db.conn(), workspace_id, &run.agent, session_id);
                }
            }
            // Blocos de tarefa e de pergunta saem do texto: viram tarefas no to-do e cartões de pergunta.
            if let AgentEvent::Text { text } = &ev {
                if splitting && splitter::is_nothing(text) {
                    continue;
                }
                if text.contains("<terra-tarefa>") || questions::has_block(text) {
                    let (clean, actions) = tasks::extract(text);
                    let (clean, asked) = questions::extract(&clean);
                    if !clean.is_empty() {
                        emit(app, run, parent, &AgentEvent::Text { text: clean });
                    }
                    if !actions.is_empty() {
                        for action in actions {
                            // Quem conclui é o agente que executa.
                            if splitting && matches!(action, Ok(TaskAction::Concluir { .. })) {
                                continue;
                            }
                            let ev = apply_task(app, run, ws_path, action, splitting);
                            if let AgentEvent::Task { action, key, .. } = &ev {
                                if matches!(action.as_str(), "created" | "resumed") && !keys.contains(key) {
                                    keys.push(key.clone());
                                }
                            }
                            emit(app, run, parent, &ev);
                        }
                        let _ = app.emit(EVENT_TODOS, WorkspaceRef { workspace_id });
                    }
                    // O Divisor não pergunta: a conversa seguiria sem esperar a resposta.
                    for q in asked.into_iter().filter(|_| !splitting) {
                        has_question = true;
                        let ev = q.unwrap_or_else(|message| AgentEvent::Error { message });
                        emit(app, run, parent, &ev);
                    }
                    continue;
                }
            }
            emit(app, run, parent, &ev);
        }
    }
    (keys, has_question)
}

/// Grava no histórico e avisa o frontend.
pub(crate) fn emit(app: &AppHandle, run: &RunRef, parent: Option<&str>, ev: &AgentEvent) {
    let db = app.state::<Db>();
    let saved = history::insert(&db.conn(), run, parent, ev);
    match saved {
        Ok(msg) => {
            let _ = app.emit(EVENT_MESSAGE, msg);
        }
        Err(e) => eprintln!("terra: falha ao gravar evento: {e}"),
    }
}

fn emit_status(app: &AppHandle, run: &RunRef, running: bool) {
    let status = Status {
        workspace_id: run.workspace_id,
        task_key: run.task_key.clone(),
        running,
        workspace_running: app.state::<Runner>().any_running(run.workspace_id),
    };
    let _ = app.emit(EVENT_STATUS, status);
}

/// Grava no to-do o que o agente registrou e devolve o evento que aparece na conversa.
/// `splitting`: quem registra é o Divisor, e só ele define a ordem entre as tarefas.
fn apply_task(
    app: &AppHandle,
    run: &RunRef,
    dir: &Path,
    action: Result<TaskAction, String>,
    splitting: bool,
) -> AgentEvent {
    let workspace_id = run.workspace_id;
    let task = |action: &str, t: &todo::Todo, message: Option<String>| AgentEvent::Task {
        action: action.into(),
        key: t.key.clone(),
        name: t.name.clone(),
        commit: t.commit_hash.clone(),
        message,
    };
    let fail = |key: &str, message: String| AgentEvent::Task {
        action: "error".into(),
        key: key.into(),
        name: String::new(),
        commit: None,
        message: Some(message),
    };
    let db = app.state::<Db>();
    match action {
        Err(m) => fail("", m),
        Ok(TaskAction::Criar { chave, nome, descricao, tag, depois }) => {
            // Antes de gravar: em andamento no to-do, o executor poderia mandar outro agente fazer.
            let key = todo::normalize_key(&chave);
            let key = if key.is_empty() { todo::normalize_key(&nome) } else { key };
            app.state::<Runner>().register(&run.run_id, key);
            let conn = db.conn();
            match todo::agent_start(&conn, workspace_id, &chave, &nome, &descricao, &tag) {
                Ok((t, created)) => {
                    // O agente que executa registra a tarefa de novo, sem a ordem: ela fica como está.
                    let order = if splitting { todo::set_depends_on(&conn, workspace_id, &t.key, &depois) } else { Ok(()) };
                    let note = order.err().map(|e| format!("não gravei a ordem da tarefa: {}", e.0));
                    task(if created { "created" } else { "resumed" }, &t, note)
                }
                Err(e) => fail(&chave, e.0),
            }
        }
        Ok(TaskAction::Concluir { chave, feito, commit }) => {
            let key = todo::normalize_key(&chave);
            // O git roda fora da trava do banco.
            let repo = git::is_repo(dir);
            let hash = if repo { git::commit_for(dir, commit.as_deref(), &key) } else { None };
            let note = (repo && hash.is_none())
                .then(|| format!("nenhum commit com \"{}: {key}\" foi encontrado", git::TRAILER));
            match todo::agent_complete(&db.conn(), workspace_id, &key, &feito, hash.as_deref()) {
                Ok(t) => task("completed", &t, note),
                Err(e) => fail(&key, e.0),
            }
        }
    }
}

/// Junta as instruções do Terra (Config → Agente) ao pedido do usuário.
fn with_instructions(instructions: Option<&str>, prompt: &str) -> String {
    match instructions {
        Some(i) => format!("<instrucoes-do-terra>\n{i}\n</instrucoes-do-terra>\n\n{prompt}"),
        None => prompt.to_string(),
    }
}

fn new_run_id() -> String {
    let n = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("run-{n:x}")
}

#[cfg(test)]
mod tests {
    use super::with_instructions;

    #[test]
    fn prompt_sem_instrucoes_fica_igual() {
        assert_eq!(with_instructions(None, "oi"), "oi");
    }

    #[test]
    fn instrucoes_vao_antes_do_pedido() {
        let full = with_instructions(Some("pergunte antes"), "faça X");
        assert!(full.starts_with("<instrucoes-do-terra>\npergunte antes\n</instrucoes-do-terra>"));
        assert!(full.ends_with("\n\nfaça X"));
    }
}
