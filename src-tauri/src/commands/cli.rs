use tauri::{AppHandle, Emitter, Manager, State};

use terra_cli::adapter::{AgentInfo, Model, RunOptions};
use terra_engine::history::{self, AgentMessage};
use terra_cli::models;
use terra_cli::providers_facade;
use terra_cli::usage_facade;
use terra_engine::runner::{self, Runner};
use terra_engine::usage::{DailyReport, SavedQuota, Store, Summary, Window};
use terra_base::db::Db;
use terra_base::error::{AppError, AppResult};

#[tauri::command]
pub fn agent_list() -> Vec<AgentInfo> {
    providers_facade::list()
}

#[tauri::command]
pub fn agent_send(
    app: AppHandle,
    workspace_id: i64,
    agent: String,
    prompt: String,
    options: Option<RunOptions>,
    task: Option<String>,
) -> AppResult<String> {
    let options = options.unwrap_or_default();
    match task {
        Some(key) => terra_engine::task_executor::reply(&app, workspace_id, &key, &agent, &prompt, options),
        None => runner::send(&app, workspace_id, None, &agent, &prompt, options),
    }
}

#[tauri::command]
pub fn agent_cancel(runner: State<Runner>, workspace_id: i64, task: Option<String>) -> AppResult<()> {
    runner.cancel(workspace_id, task.as_deref())
}

#[tauri::command]
pub fn agent_running(runner: State<Runner>, workspace_id: i64, task: Option<String>) -> bool {
    runner.is_running(workspace_id, task.as_deref())
}

#[tauri::command]
pub fn agent_history(db: State<Db>, workspace_id: i64, task: Option<String>) -> AppResult<Vec<AgentMessage>> {
    history::list(&db.conn(), workspace_id, task.as_deref())
}

/// Tarefas que o executor rodou na conversa atual (as abas dentro de Tarefas).
#[tauri::command]
pub fn agent_task_keys(db: State<Db>, workspace_id: i64) -> AppResult<Vec<String>> {
    history::task_keys(&db.conn(), workspace_id)
}

/// Apaga o histórico e esquece a sessão: a próxima mensagem começa uma conversa nova.
/// Também fecha a sessão de tarefas: as não finalizadas passam para a próxima.
#[tauri::command]
pub fn agent_reset(app: AppHandle, db: State<Db>, runner: State<Runner>, workspace_id: i64) -> AppResult<()> {
    if runner.any_running(workspace_id) {
        return Err("pare o agente e as tarefas em execução antes de limpar a conversa".into());
    }
    {
        let conn = db.conn();
        history::clear(&conn, workspace_id)?;
        terra_engine::session::rotate(&conn, workspace_id)?;
    }
    terra_engine::task_executor::forget(&app, workspace_id);
    let _ = app.emit(runner::EVENT_TODOS, runner::WorkspaceRef { workspace_id });
    // Sessão nova: os tokens da sessão mudam.
    let _ = app.emit(runner::EVENT_USAGE, runner::WorkspaceRef { workspace_id });
    Ok(())
}

/// Cota da conta no provedor. Vazio = a CLI não informa.
#[tauri::command]
pub async fn usage_quota(app: AppHandle, agent: String) -> AppResult<Vec<Window>> {
    tauri::async_runtime::spawn_blocking(move || {
        let windows = usage_facade::quota(&agent).map_err(AppError)?;
        if let Err(e) = app.state::<Store>().save_quota(&agent, &windows) {
            eprintln!("terra: falha ao guardar a cota: {}", e.0);
        }
        Ok(windows)
    })
    .await
    .map_err(|e| AppError(e.to_string()))?
}

/// A última cota salva, para mostrar antes de a CLI responder.
#[tauri::command]
pub fn usage_saved_quota(store: State<Store>, agent: String) -> AppResult<Option<SavedQuota>> {
    store.saved_quota(&agent)
}

#[tauri::command]
pub fn usage_summary(db: State<Db>, store: State<Store>, workspace_id: i64) -> AppResult<Summary> {
    store.summary(&db.conn(), workspace_id)
}

#[tauri::command]
pub fn usage_window(store: State<Store>, agent: String, minutes: u32, resets_at: Option<String>) -> AppResult<u64> {
    store.in_window(&agent, minutes, resets_at.as_deref())
}

/// Tokens por dia da conta e do workspace, lidos do mesmo banco de uso.
#[tauri::command]
pub fn usage_daily(
    db: State<Db>,
    store: State<Store>,
    workspace_id: i64,
    days: Option<u32>,
    day: Option<String>,
) -> AppResult<DailyReport> {
    store.daily(&db.conn(), workspace_id, days.unwrap_or(14), day.as_deref())
}

/// Comandos de `/` que o chat oferece.
#[tauri::command]
pub fn slash_list(query: Option<String>) -> Vec<terra_cli::slash::SlashCommand> {
    terra_cli::slash::filter(query.as_deref().unwrap_or(""))
}

/// Estado de login de cada provedor instalado.
#[tauri::command]
pub async fn login_status() -> AppResult<Vec<terra_cli::login_facade::LoginStatus>> {
    tauri::async_runtime::spawn_blocking(terra_cli::login_facade::all)
        .await
        .map_err(|e| AppError(e.to_string()))
}

/// Comando da CLI que abre o login da conta.
#[tauri::command]
pub fn login_command(agent: String) -> AppResult<Vec<String>> {
    terra_cli::login_facade::login_command(&agent)
        .map(|args| {
            let binary = terra_cli::providers_facade::find(&agent).map(|a| a.binary().to_string()).unwrap_or(agent);
            std::iter::once(binary).chain(args.into_iter().map(str::to_string)).collect()
        })
        .map_err(AppError)
}

/// Modelos que a CLI conhece. Algumas precisam ser consultadas (e podem demorar).
#[tauri::command]
pub async fn agent_models(agent: String) -> AppResult<Vec<Model>> {
    tauri::async_runtime::spawn_blocking(move || models::list(&agent).map_err(AppError))
        .await
        .map_err(|e| AppError(e.to_string()))?
}
