mod commands;

use tauri::Manager;

use terra_base::db::{self, Db};

/// Subcomandos de linha de comando (ex.: `terra tarefas`). `None` = abrir o app.
pub fn cli() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some(terra_engine::lookup::SUBCOMMAND) => Some(terra_engine::lookup::run(&args[1..])),
        _ => None,
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            if let Err(e) = terra_api::start() {
                eprintln!("terra: servidor local na porta {} não subiu: {e}", terra_api::PORT);
            }
            let app_data = app.path().app_data_dir()?;
            let path = db::resolve_path(app_data.clone());
            let db = Db::open(&path)?;
            let root = terra_engine::usage::resolve_root(&path, &app_data, &app.path().data_dir()?);
            let editor_extensions = terra_engine::editor_extensions::EditorExtensions::new(&root);
            if let Err(e) = editor_extensions.seed() {
                eprintln!("terra: falha ao criar as extensões do editor: {}", e.0);
            }
            app.manage(editor_extensions);
            let usage = terra_engine::usage::Store::new(root);
            if let Err(e) = usage.init(&db.conn()) {
                eprintln!("terra: falha ao preparar a pasta de uso e tokens: {}", e.0);
            }
            app.manage(usage);
            let executor = terra_engine::task_executor::TaskExecutor::default();
            terra_engine::task_executor::note_interrupted(&executor, &db)?;
            app.manage(db);
            app.manage(terra_engine::runner::Runner::default());
            app.manage(executor);
            app.manage(terra_engine::terminal::Terminals::default());
            app.manage(terra_engine::teams::Teams::default());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app::workspace_list,
            commands::app::workspace_open,
            commands::app::workspace_cwd,
            commands::app::workspace_touch,
            commands::app::workspace_rename,
            commands::app::workspace_remove,
            commands::app::todo_list,
            commands::app::todo_create,
            commands::app::todo_update,
            commands::app::todo_remove,
            commands::app::db_path,
            commands::app::update_blockers,
            commands::app::session_current,
            commands::app::settings_get,
            commands::app::settings_save,
            commands::app::extensions_list,
            commands::app::extensions_set,
            commands::app::skill_read,
            commands::app::skill_save,
            commands::app::code_list,
            commands::app::code_read,
            commands::app::code_write,
            commands::app::term_open,
            commands::app::term_write,
            commands::app::term_resize,
            commands::app::term_busy,
            commands::app::term_run,
            commands::app::editor_extensions_list,
            commands::app::editor_extensions_set,
            commands::cli::agent_list,
            commands::cli::agent_send,
            commands::cli::agent_cancel,
            commands::cli::agent_running,
            commands::cli::agent_history,
            commands::cli::agent_task_keys,
            commands::cli::agent_reset,
            commands::cli::agent_models,
            commands::cli::usage_quota,
            commands::cli::usage_saved_quota,
            commands::cli::usage_summary,
            commands::cli::usage_window,
            commands::cli::usage_daily,
            commands::engine::task_executor_get,
            commands::engine::task_executor_set,
            commands::engine::task_executor_open,
            commands::engine::task_start_in_sandbox,
            commands::engine::task_take_over,
            commands::cli::slash_list,
            commands::cli::login_status,
            commands::cli::login_command,
            commands::engine::teams_bots,
            commands::engine::teams_send,
            commands::engine::teams_cancel,
            commands::engine::teams_state,
            commands::engine::teams_save_bot,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o Terra");
}
