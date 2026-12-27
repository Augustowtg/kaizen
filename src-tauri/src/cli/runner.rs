use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Stdio};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use super::adapter::{self, RunOptions};
use super::event::AgentEvent;
use super::history;
use super::process;
use crate::app::workspace;
use crate::shared::db::Db;
use crate::shared::error::{AppError, AppResult};

pub const EVENT_MESSAGE: &str = "agent://message";
pub const EVENT_STATUS: &str = "agent://status";

/// Processos de agente em execução, um por workspace.
#[derive(Default)]
pub struct Runner {
    running: Mutex<HashMap<i64, Child>>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    workspace_id: i64,
    running: bool,
}

impl Runner {
    pub fn is_running(&self, workspace_id: i64) -> bool {
        self.lock().contains_key(&workspace_id)
    }

    pub fn cancel(&self, workspace_id: i64) -> AppResult<()> {
        if let Some(child) = self.lock().get_mut(&workspace_id) {
            child.kill()?;
        }
        Ok(())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<i64, Child>> {
        self.running.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// Envia `prompt` para o agente rodando na pasta do workspace.
/// A saída chega ao frontend pelos eventos `agent://message` e `agent://status`.
pub fn send(
    app: &AppHandle,
    workspace_id: i64,
    agent_id: &str,
    prompt: &str,
    opts: RunOptions,
) -> AppResult<String> {
    let prompt = prompt.trim();
    if prompt.is_empty() {
        return Err("mensagem vazia".into());
    }
    let adapter = adapter::find(agent_id).ok_or_else(|| AppError(format!("agente desconhecido: {agent_id}")))?;
    let runner = app.state::<Runner>();
    if runner.is_running(workspace_id) {
        return Err("o agente ainda está trabalhando neste workspace".into());
    }
    let binary = which::which(adapter.binary()).map_err(|_| {
        AppError(format!("{} não encontrado no PATH ({})", adapter.label(), adapter.binary()))
    })?;

    let db = app.state::<Db>();
    let (ws, resume) = {
        let conn = db.conn();
        (workspace::get(&conn, workspace_id)?, history::session(&conn, workspace_id, agent_id)?)
    };
    let run_id = new_run_id();
    emit(app, workspace_id, agent_id, &run_id, &AgentEvent::User { text: prompt.into() });

    let mut cmd = process::command(&binary);
    cmd.args(adapter.args(&opts, resume.as_deref(), prompt))
        .current_dir(&ws.path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let msg = format!("não foi possível iniciar {}: {e}", adapter.label());
            emit(app, workspace_id, agent_id, &run_id, &AgentEvent::Error { message: msg.clone() });
            return Err(AppError(msg));
        }
    };

    // Fechar o stdin logo avisa a CLI que não vem mais nada.
    if let Some(mut stdin) = child.stdin.take() {
        if adapter.prompt_on_stdin() {
            stdin.write_all(prompt.as_bytes())?;
        }
    }
    let stdout = child.stdout.take().expect("stdout piped");
    let stderr = child.stderr.take().expect("stderr piped");
    runner.lock().insert(workspace_id, child);
    let _ = app.emit(EVENT_STATUS, Status { workspace_id, running: true });

    let err_thread = std::thread::spawn(move || {
        let mut buf = String::new();
        let _ = BufReader::new(stderr).read_to_string(&mut buf);
        buf
    });

    let app = app.clone();
    let agent = agent_id.to_string();
    let rid = run_id.clone();
    std::thread::spawn(move || {
        let adapter = adapter::find(&agent).expect("adapter");
        let mut last_session: Option<String> = None;
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            for ev in adapter.parse_line(&line) {
                if let AgentEvent::Session { session_id, .. } = &ev {
                    // Algumas CLIs repetem a sessão em todo evento.
                    if last_session.as_deref() == Some(session_id) {
                        continue;
                    }
                    last_session = Some(session_id.clone());
                    let db = app.state::<Db>();
                    let _ = history::save_session(&db.conn(), workspace_id, &agent, session_id);
                }
                emit(&app, workspace_id, &agent, &rid, &ev);
            }
        }

        let child = app.state::<Runner>().lock().remove(&workspace_id);
        let code = child.and_then(|mut c| c.wait().ok()).and_then(|s| s.code());
        let stderr = err_thread.join().unwrap_or_default();
        if code != Some(0) && !stderr.trim().is_empty() {
            emit(&app, workspace_id, &agent, &rid, &AgentEvent::Error { message: stderr.trim().into() });
        }
        emit(&app, workspace_id, &agent, &rid, &AgentEvent::Exit { code });
        let _ = app.emit(EVENT_STATUS, Status { workspace_id, running: false });
    });

    Ok(run_id)
}

/// Grava no histórico e avisa o frontend.
fn emit(app: &AppHandle, workspace_id: i64, agent: &str, run_id: &str, ev: &AgentEvent) {
    let db = app.state::<Db>();
    let saved = history::insert(&db.conn(), workspace_id, agent, run_id, ev);
    match saved {
        Ok(msg) => {
            let _ = app.emit(EVENT_MESSAGE, msg);
        }
        Err(e) => eprintln!("terra: falha ao gravar evento: {e}"),
    }
}

fn new_run_id() -> String {
    let n = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("run-{n:x}")
}
