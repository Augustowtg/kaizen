use tauri::{AppHandle, State};

use terra_engine::settings::{self, TeamsBot};
use terra_engine::task_executor::{self, TaskExecutor};
use terra_engine::teams::{self, BotInfo, Teams, TeamsState};
use terra_cli::adapter::RunOptions;
use terra_base::db::Db;
use terra_base::error::AppResult;

#[tauri::command]
pub fn task_executor_get(exec: State<TaskExecutor>, workspace_id: i64) -> task_executor::State {
    exec.get(workspace_id)
}

#[tauri::command]
pub fn task_executor_set(app: AppHandle, workspace_id: i64, enabled: bool) -> AppResult<task_executor::State> {
    task_executor::set(&app, workspace_id, enabled)
}

/// O usuário abriu o workspace: começa ou retoma as tarefas dele.
#[tauri::command]
pub fn task_executor_open(app: AppHandle, workspace_id: i64) -> AppResult<task_executor::State> {
    task_executor::open(&app, workspace_id)
}

/// Começar, no to-do: a tarefa vai para o chat do Sandbox.
#[tauri::command]
pub fn task_start_in_sandbox(
    app: AppHandle,
    workspace_id: i64,
    todo_id: i64,
    agent: String,
    options: RunOptions,
) -> AppResult<String> {
    task_executor::start_in_chat(&app, workspace_id, todo_id, &agent, options)
}

/// Assumir, no to-do: encerra o agente da tarefa e continua ela no chat do Sandbox.
#[tauri::command]
pub fn task_take_over(
    app: AppHandle,
    workspace_id: i64,
    todo_id: i64,
    agent: String,
    options: RunOptions,
) -> AppResult<String> {
    task_executor::take_over(&app, workspace_id, todo_id, &agent, options)
}

/// Bots da aba Teams, com a escolha salva.
#[tauri::command]
pub fn teams_bots(db: State<Db>) -> AppResult<Vec<BotInfo>> {
    Ok(teams::bots(&settings::get(&db.conn())?))
}

/// Manda a mensagem da aba Teams. A orquestração fica no engine.
#[tauri::command]
pub fn teams_send(app: AppHandle, workspace_id: i64, chat: String, text: String) -> AppResult<()> {
    teams::send(&app, workspace_id, &chat, &text)
}

#[tauri::command]
pub fn teams_cancel(app: AppHandle, workspace_id: i64) -> AppResult<()> {
    teams::cancel(&app, workspace_id)
}

#[tauri::command]
pub fn teams_state(teams: State<Teams>, workspace_id: i64) -> TeamsState {
    teams.state(workspace_id)
}

/// Grava provedor, modelo e se o bot está ativo.
#[tauri::command]
pub fn teams_save_bot(db: State<Db>, id: String, bot: TeamsBot) -> AppResult<Vec<BotInfo>> {
    let conn = db.conn();
    let mut cfg = settings::get(&conn)?;
    teams::save_bot(&mut cfg, &id, bot)?;
    let saved = settings::save(&conn, &cfg)?;
    Ok(teams::bots(&saved))
}
