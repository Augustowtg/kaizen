use tauri::State;

use super::settings::{self, Settings};
use super::todo::{self, NewTodo, Todo, TodoPatch};
use super::workspace::{self, Workspace};
use crate::shared::db::Db;
use crate::shared::error::AppResult;

#[tauri::command]
pub fn workspace_list(db: State<Db>) -> AppResult<Vec<Workspace>> {
    workspace::list(&db.conn())
}

#[tauri::command]
pub fn workspace_open(db: State<Db>, path: String) -> AppResult<Workspace> {
    workspace::open(&db.conn(), &path)
}

#[tauri::command]
pub fn workspace_touch(db: State<Db>, id: i64) -> AppResult<Workspace> {
    workspace::touch(&db.conn(), id)
}

#[tauri::command]
pub fn workspace_rename(db: State<Db>, id: i64, name: String) -> AppResult<Workspace> {
    workspace::rename(&db.conn(), id, &name)
}

#[tauri::command]
pub fn workspace_remove(db: State<Db>, id: i64) -> AppResult<()> {
    workspace::remove(&db.conn(), id)
}

#[tauri::command]
pub fn todo_list(db: State<Db>, workspace_id: i64) -> AppResult<Vec<Todo>> {
    todo::list(&db.conn(), workspace_id)
}

#[tauri::command]
pub fn todo_create(db: State<Db>, todo: NewTodo) -> AppResult<Todo> {
    todo::create(&db.conn(), todo)
}

#[tauri::command]
pub fn todo_update(db: State<Db>, id: i64, patch: TodoPatch) -> AppResult<Todo> {
    todo::update(&db.conn(), id, patch)
}

#[tauri::command]
pub fn todo_remove(db: State<Db>, id: i64) -> AppResult<()> {
    todo::remove(&db.conn(), id)
}

#[tauri::command]
pub fn db_path(db: State<Db>) -> String {
    db.path().to_string_lossy().to_string()
}

#[tauri::command]
pub fn settings_get(db: State<Db>) -> AppResult<Settings> {
    settings::get(&db.conn())
}

#[tauri::command]
pub fn settings_save(db: State<Db>, settings: Settings) -> AppResult<Settings> {
    settings::save(&db.conn(), &settings)
}
