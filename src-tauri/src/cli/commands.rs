use tauri::{AppHandle, State};

use super::adapter::{self, AgentInfo, RunOptions};
use super::history::{self, AgentMessage};
use super::runner::{self, Runner};
use crate::shared::db::Db;
use crate::shared::error::{AppError, AppResult};

#[tauri::command]
pub fn agent_list() -> Vec<AgentInfo> {
    adapter::all().iter().map(|a| adapter::info(a.as_ref())).collect()
}

#[tauri::command]
pub fn agent_send(
    app: AppHandle,
    workspace_id: i64,
    agent: String,
    prompt: String,
    options: Option<RunOptions>,
) -> AppResult<String> {
    runner::send(&app, workspace_id, &agent, &prompt, options.unwrap_or_default())
}

#[tauri::command]
pub fn agent_cancel(runner: State<Runner>, workspace_id: i64) -> AppResult<()> {
    runner.cancel(workspace_id)
}

#[tauri::command]
pub fn agent_running(runner: State<Runner>, workspace_id: i64) -> bool {
    runner.is_running(workspace_id)
}

#[tauri::command]
pub fn agent_history(db: State<Db>, workspace_id: i64) -> AppResult<Vec<AgentMessage>> {
    history::list(&db.conn(), workspace_id)
}

/// Apaga o histórico e esquece a sessão: a próxima mensagem começa uma conversa nova.
#[tauri::command]
pub fn agent_reset(db: State<Db>, runner: State<Runner>, workspace_id: i64) -> AppResult<()> {
    if runner.is_running(workspace_id) {
        return Err("pare o agente antes de limpar a conversa".into());
    }
    history::clear(&db.conn(), workspace_id)
}

/// Modelos que a CLI conhece. Algumas precisam ser consultadas (e podem demorar).
#[tauri::command]
pub async fn agent_models(agent: String) -> AppResult<Vec<String>> {
    tauri::async_runtime::spawn_blocking(move || {
        let a = adapter::find(&agent).ok_or_else(|| AppError(format!("agente desconhecido: {agent}")))?;
        let bin = which::which(a.binary())
            .map_err(|_| AppError(format!("{} não encontrado no PATH", a.label())))?;
        a.models(&bin).map_err(AppError)
    })
    .await
    .map_err(|e| AppError(e.to_string()))?
}
