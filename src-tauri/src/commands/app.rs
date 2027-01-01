use std::path::PathBuf;

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use terra_engine::editor_extensions::{EditorExtension, EditorExtensions};
use terra_engine::extensions::{self, Extension};
use terra_engine::files::{self, Entry, FileContent, Written};
use terra_engine::session::{self, Session};
use terra_engine::settings::{self, Settings};
use terra_engine::skills::{self, SkillDoc};
use terra_engine::terminal::{Output, Terminals};
use terra_engine::todo::{self, NewTodo, Todo, TodoPatch};
use terra_engine::workspace::{self, Workspace};
use terra_base::db::Db;
use terra_base::error::{AppError, AppResult};

#[tauri::command]
pub fn workspace_list(db: State<Db>) -> AppResult<Vec<Workspace>> {
    workspace::list(&db.conn())
}

#[tauri::command]
pub fn workspace_open(db: State<Db>, path: String) -> AppResult<Workspace> {
    workspace::open(&db.conn(), &path)
}

/// Pasta atual do processo, para o app abrir um workspace sem o botão Abrir pasta.
#[tauri::command]
pub fn workspace_cwd() -> AppResult<String> {
    let dir = std::env::current_dir().map_err(|e| AppError(format!("não achei a pasta atual: {e}")))?;
    let dir = dir.canonicalize().unwrap_or(dir);
    Ok(dir.to_string_lossy().into_owned())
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
pub fn workspace_remove(db: State<Db>, terminals: State<Terminals>, id: i64) -> AppResult<()> {
    terminals.close(id);
    workspace::remove(&db.conn(), id)
}

#[tauri::command]
pub fn todo_list(db: State<Db>, workspace_id: i64) -> AppResult<Vec<Todo>> {
    todo::list(&db.conn(), workspace_id)
}

#[tauri::command]
pub fn todo_create(app: AppHandle, db: State<Db>, todo: NewTodo) -> AppResult<Todo> {
    let created = todo::create(&db.conn(), todo)?;
    terra_engine::task_executor::on_todos_changed(&app, created.workspace_id);
    Ok(created)
}

#[tauri::command]
pub fn todo_update(app: AppHandle, db: State<Db>, id: i64, patch: TodoPatch) -> AppResult<Todo> {
    let updated = todo::update(&db.conn(), id, patch)?;
    terra_engine::task_executor::on_todos_changed(&app, updated.workspace_id);
    Ok(updated)
}

#[tauri::command]
pub fn todo_remove(app: AppHandle, db: State<Db>, id: i64) -> AppResult<()> {
    let workspace_id = {
        let conn = db.conn();
        let found = todo::get(&conn, id)?;
        todo::remove(&conn, id)?;
        found.workspace_id
    };
    terra_engine::task_executor::on_todos_changed(&app, workspace_id);
    Ok(())
}

/// Sessão de tarefas aberta do workspace.
#[tauri::command]
pub fn session_current(db: State<Db>, workspace_id: i64) -> AppResult<Session> {
    session::current(&db.conn(), workspace_id)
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
pub fn settings_save(app: AppHandle, db: State<Db>, settings: Settings) -> AppResult<Settings> {
    let (before, saved) = {
        let conn = db.conn();
        (settings::get(&conn)?.parallel_tasks(), settings::save(&conn, &settings)?)
    };
    if saved.parallel_tasks() > before {
        terra_engine::task_executor::on_limit_raised(&app);
    }
    Ok(saved)
}

/// Pasta de dados do Terra (onde fica o banco).
fn data_dir(db: &Db) -> std::path::PathBuf {
    db.path().parent().map(|p| p.to_path_buf()).unwrap_or_default()
}

#[tauri::command(async)]
pub fn extensions_list(db: State<'_, Db>) -> AppResult<Vec<Extension>> {
    extensions::list(&db.conn(), &data_dir(&db))
}

#[tauri::command(async)]
pub fn extensions_set(db: State<'_, Db>, id: String, enabled: bool) -> AppResult<Vec<Extension>> {
    extensions::set(&db.conn(), &data_dir(&db), &id, enabled)
}

#[tauri::command(async)]
pub fn skill_read(db: State<'_, Db>, dir: String) -> AppResult<SkillDoc> {
    skills::read(&data_dir(&db), &dir)
}

#[tauri::command(async)]
pub fn skill_save(db: State<'_, Db>, doc: SkillDoc) -> AppResult<SkillDoc> {
    skills::save(&data_dir(&db), &doc)
}

#[tauri::command(async)]
pub fn editor_extensions_list(extensions: State<'_, EditorExtensions>) -> AppResult<Vec<EditorExtension>> {
    extensions.list()
}

#[tauri::command(async)]
pub fn editor_extensions_set(
    extensions: State<'_, EditorExtensions>,
    id: String,
    enabled: bool,
) -> AppResult<Vec<EditorExtension>> {
    extensions.set(&id, enabled)
}

/// Há um programa rodando no terminal do workspace.
#[tauri::command]
pub fn term_busy(terminals: State<Terminals>, workspace_id: i64) -> bool {
    terminals.busy(workspace_id)
}

/// Digita um comando no terminal do workspace, na pasta dele.
#[tauri::command(async)]
pub fn term_run(
    db: State<'_, Db>,
    terminals: State<'_, Terminals>,
    workspace_id: i64,
    command: String,
) -> AppResult<()> {
    terminals.run(workspace_id, &root(&db, workspace_id)?, &command)
}

/// Pasta do workspace: os arquivos e o terminal do modo código ficam presos a ela.
fn root(db: &Db, workspace_id: i64) -> AppResult<PathBuf> {
    Ok(workspace::get(&db.conn(), workspace_id)?.path.into())
}

#[tauri::command(async)]
pub fn code_list(db: State<'_, Db>, workspace_id: i64, path: String) -> AppResult<Vec<Entry>> {
    files::list(&root(&db, workspace_id)?, &path)
}

#[tauri::command(async)]
pub fn code_read(db: State<'_, Db>, workspace_id: i64, path: String) -> AppResult<FileContent> {
    files::read(&root(&db, workspace_id)?, &path)
}

#[tauri::command(async)]
pub fn code_write(
    db: State<'_, Db>,
    workspace_id: i64,
    path: String,
    content: String,
    expected: String,
    force: bool,
) -> AppResult<Written> {
    files::write(&root(&db, workspace_id)?, &path, &content, &expected, force)
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TermEvent {
    workspace_id: i64,
    /// `None` = o shell terminou.
    data: Option<String>,
}

/// Abre o terminal do workspace; se já estiver aberto, não faz nada e devolve `false`.
#[tauri::command(async)]
pub fn term_open(
    app: AppHandle,
    db: State<'_, Db>,
    terminals: State<'_, Terminals>,
    workspace_id: i64,
    cols: u16,
    rows: u16,
) -> AppResult<bool> {
    let dir = root(&db, workspace_id)?;
    terminals.open(workspace_id, &dir, cols, rows, move |out| {
        let data = match out {
            Output::Data(text) => Some(text),
            Output::Exit => None,
        };
        let _ = app.emit("term://output", TermEvent { workspace_id, data });
    })
}

// Síncronos: rodam na ordem em que as teclas chegam.
#[tauri::command]
pub fn term_write(terminals: State<Terminals>, workspace_id: i64, data: String) -> AppResult<()> {
    terminals.write(workspace_id, &data)
}

#[tauri::command]
pub fn term_resize(terminals: State<Terminals>, workspace_id: i64, cols: u16, rows: u16) -> AppResult<()> {
    terminals.resize(workspace_id, cols, rows)
}

/// O instalador encerra o Terra: a tela pergunta antes se houver algo rodando.
#[tauri::command]
pub fn update_blockers(
    runner: tauri::State<terra_engine::runner::Runner>,
    terminals: tauri::State<terra_engine::terminal::Terminals>,
) -> terra_engine::update::Blockers {
    terra_engine::update::blockers(&runner, &terminals)
}
