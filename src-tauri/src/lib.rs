mod app;
mod cli;
mod engine;
mod shared;

use tauri::Manager;

use shared::db::{self, Db};

/// Subcomandos de linha de comando (ex.: `terra tarefas`). `None` = abrir o app.
pub fn cli() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some(cli::lookup::SUBCOMMAND) => Some(cli::lookup::run(&args[1..])),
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
            let app_data = app.path().app_data_dir()?;
            let path = db::resolve_path(app_data.clone());
            let db = Db::open(&path)?;
            let root = cli::usage::resolve_root(&path, &app_data, &app.path().data_dir()?);
            let editor_extensions = app::editor_extensions::EditorExtensions::new(&root);
            // Sem as iniciais o app abre; a lista tenta de novo.
            if let Err(e) = editor_extensions.seed() {
                eprintln!("terra: falha ao criar as extensões do editor: {}", e.0);
            }
            app.manage(editor_extensions);
            let usage = cli::usage::Store::new(root);
            // Uso e tokens não impedem o app de abrir.
            if let Err(e) = usage.init(&db.conn()) {
                eprintln!("terra: falha ao preparar a pasta de uso e tokens: {}", e.0);
            }
            app.manage(usage);
            let executor = engine::task_executor::TaskExecutor::default();
            engine::task_executor::note_interrupted(&executor, &db)?;
            app.manage(db);
            app.manage(cli::runner::Runner::default());
            app.manage(executor);
            app.manage(app::terminal::Terminals::default());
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
            app::update::update_blockers,
            app::commands::session_current,
            app::commands::settings_get,
            app::commands::settings_save,
            app::commands::extensions_list,
            app::commands::extensions_set,
            app::commands::skill_read,
            app::commands::skill_save,
            app::commands::code_list,
            app::commands::code_read,
            app::commands::code_write,
            app::commands::term_open,
            app::commands::term_write,
            app::commands::term_resize,
            app::commands::term_busy,
            app::commands::term_run,
            app::commands::editor_extensions_list,
            app::commands::editor_extensions_set,
            cli::commands::agent_list,
            cli::commands::agent_send,
            cli::commands::agent_cancel,
            cli::commands::agent_running,
            cli::commands::agent_history,
            cli::commands::agent_task_keys,
            cli::commands::agent_reset,
            cli::commands::agent_models,
            cli::commands::usage_quota,
            cli::commands::usage_saved_quota,
            cli::commands::usage_summary,
            cli::commands::usage_window,
            engine::commands::task_executor_get,
            engine::commands::task_executor_set,
            engine::commands::task_executor_open,
            engine::commands::task_start_in_sandbox,
            engine::commands::task_take_over,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o Terra");
}
