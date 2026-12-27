use std::path::Path;

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use crate::shared::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    pub id: i64,
    pub name: String,
    pub path: String,
    pub created_at: String,
    pub last_opened_at: Option<String>,
}

const COLS: &str = "id, name, path, created_at, last_opened_at";

fn from_row(r: &Row) -> rusqlite::Result<Workspace> {
    Ok(Workspace {
        id: r.get(0)?,
        name: r.get(1)?,
        path: r.get(2)?,
        created_at: r.get(3)?,
        last_opened_at: r.get(4)?,
    })
}

pub fn list(conn: &Connection) -> AppResult<Vec<Workspace>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLS} FROM workspaces ORDER BY last_opened_at IS NULL, last_opened_at DESC, name"
    ))?;
    let rows = stmt.query_map([], from_row)?.collect::<Result<_, _>>()?;
    Ok(rows)
}

pub fn get(conn: &Connection, id: i64) -> AppResult<Workspace> {
    conn.query_row(
        &format!("SELECT {COLS} FROM workspaces WHERE id = ?1"),
        [id],
        from_row,
    )
    .optional()?
    .ok_or_else(|| AppError(format!("workspace {id} não encontrado")))
}

/// Registra a pasta como workspace (ou reaproveita a existente) e marca como aberta agora.
pub fn open(conn: &Connection, path: &str) -> AppResult<Workspace> {
    let dir = Path::new(path);
    if !dir.is_dir() {
        return Err(AppError(format!("a pasta não existe: {path}")));
    }
    let normalized = dir.to_string_lossy().trim_end_matches(['\\', '/']).to_string();
    let name = dir
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| normalized.clone());

    conn.execute(
        "INSERT INTO workspaces (name, path, last_opened_at)
         VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%SZ','now'))
         ON CONFLICT(path) DO UPDATE SET last_opened_at = excluded.last_opened_at",
        params![name, normalized],
    )?;
    let id: i64 = conn.query_row(
        "SELECT id FROM workspaces WHERE path = ?1",
        [&normalized],
        |r| r.get(0),
    )?;
    get(conn, id)
}

pub fn touch(conn: &Connection, id: i64) -> AppResult<Workspace> {
    conn.execute(
        "UPDATE workspaces SET last_opened_at = strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id = ?1",
        [id],
    )?;
    get(conn, id)
}

pub fn rename(conn: &Connection, id: i64, name: &str) -> AppResult<Workspace> {
    let name = name.trim();
    if name.is_empty() {
        return Err("o nome não pode ficar vazio".into());
    }
    conn.execute("UPDATE workspaces SET name = ?1 WHERE id = ?2", params![name, id])?;
    get(conn, id)
}

pub fn remove(conn: &Connection, id: i64) -> AppResult<()> {
    conn.execute("DELETE FROM workspaces WHERE id = ?1", [id])?;
    Ok(())
}
