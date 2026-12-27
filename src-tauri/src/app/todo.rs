use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::shared::error::{AppError, AppResult};

pub const STATUSES: [&str; 3] = ["backlog", "in_progress", "done"];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Todo {
    pub id: i64,
    pub workspace_id: i64,
    pub name: String,
    pub description: String,
    pub tag: String,
    pub status: String,
    pub date: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewTodo {
    pub workspace_id: i64,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tag: String,
    pub status: Option<String>,
    pub date: String,
}

/// Campos ausentes ficam como estão.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoPatch {
    pub name: Option<String>,
    pub description: Option<String>,
    pub tag: Option<String>,
    pub status: Option<String>,
    pub date: Option<String>,
}

const COLS: &str =
    "id, workspace_id, name, description, tag, status, date, created_at, updated_at";

fn from_row(r: &Row) -> rusqlite::Result<Todo> {
    Ok(Todo {
        id: r.get(0)?,
        workspace_id: r.get(1)?,
        name: r.get(2)?,
        description: r.get(3)?,
        tag: r.get(4)?,
        status: r.get(5)?,
        date: r.get(6)?,
        created_at: r.get(7)?,
        updated_at: r.get(8)?,
    })
}

fn check_status(s: &str) -> AppResult<()> {
    if STATUSES.contains(&s) {
        Ok(())
    } else {
        Err(AppError(format!("status inválido: {s}")))
    }
}

fn check_name(s: &str) -> AppResult<String> {
    let s = s.trim();
    if s.is_empty() {
        Err("o nome é obrigatório".into())
    } else {
        Ok(s.to_string())
    }
}

pub fn list(conn: &Connection, workspace_id: i64) -> AppResult<Vec<Todo>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLS} FROM todos WHERE workspace_id = ?1 ORDER BY date, id"
    ))?;
    let rows = stmt
        .query_map([workspace_id], from_row)?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

pub fn get(conn: &Connection, id: i64) -> AppResult<Todo> {
    conn.query_row(&format!("SELECT {COLS} FROM todos WHERE id = ?1"), [id], from_row)
        .optional()?
        .ok_or_else(|| AppError(format!("item {id} não encontrado")))
}

pub fn create(conn: &Connection, t: NewTodo) -> AppResult<Todo> {
    let name = check_name(&t.name)?;
    let status = t.status.unwrap_or_else(|| "backlog".into());
    check_status(&status)?;
    conn.execute(
        "INSERT INTO todos (workspace_id, name, description, tag, status, date)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![t.workspace_id, name, t.description.trim(), t.tag.trim(), status, t.date],
    )?;
    get(conn, conn.last_insert_rowid())
}

pub fn update(conn: &Connection, id: i64, p: TodoPatch) -> AppResult<Todo> {
    let cur = get(conn, id)?;
    let name = match p.name {
        Some(n) => check_name(&n)?,
        None => cur.name,
    };
    let status = p.status.unwrap_or(cur.status);
    check_status(&status)?;
    conn.execute(
        "UPDATE todos SET name = ?1, description = ?2, tag = ?3, status = ?4, date = ?5,
                updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
         WHERE id = ?6",
        params![
            name,
            p.description.map(|s| s.trim().to_string()).unwrap_or(cur.description),
            p.tag.map(|s| s.trim().to_string()).unwrap_or(cur.tag),
            status,
            p.date.unwrap_or(cur.date),
            id
        ],
    )?;
    get(conn, id)
}

pub fn remove(conn: &Connection, id: i64) -> AppResult<()> {
    conn.execute("DELETE FROM todos WHERE id = ?1", [id])?;
    Ok(())
}
