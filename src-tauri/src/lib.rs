mod app;
mod cli;
mod shared;

use tauri::Manager;

use shared::db::{self, Db};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let path = db::resolve_path(app.path().app_data_dir()?);
            app.manage(Db::open(&path)?);
            app.manage(cli::runner::Runner::default());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app::commands::workspace_list,
            app::commands::workspace_open,
            app::commands::workspace_touch,
            app::commands::workspace_rename,
            app::commands::workspace_remove,
            app::commands::todo_list,
            app::commands::todo_create,
            app::commands::todo_update,
            app::commands::todo_remove,
            app::commands::db_path,
            app::commands::settings_get,
            app::commands::settings_save,
            cli::commands::agent_list,
            cli::commands::agent_send,
            cli::commands::agent_cancel,
            cli::commands::agent_running,
            cli::commands::agent_history,
            cli::commands::agent_reset,
            cli::commands::agent_models,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o Terra");
}
