use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use rusqlite::Connection;

use super::error::AppResult;

/// Conexão SQLite compartilhada entre os contextos `app` e `cli`.
pub struct Db {
    conn: Mutex<Connection>,
    path: PathBuf,
}

/// Migrações aplicadas em ordem; o índice + 1 vira o `user_version`.
const MIGRATIONS: &[&str] = &[
    // 1 — estrutura inicial
    r#"
    CREATE TABLE workspaces (
        id             INTEGER PRIMARY KEY AUTOINCREMENT,
        name           TEXT    NOT NULL,
        path           TEXT    NOT NULL UNIQUE,
        created_at     TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')),
        last_opened_at TEXT
    );

    CREATE TABLE todos (
        id           INTEGER PRIMARY KEY AUTOINCREMENT,
        workspace_id INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
        name         TEXT    NOT NULL,
        description  TEXT    NOT NULL DEFAULT '',
        tag          TEXT    NOT NULL DEFAULT '',
        status       TEXT    NOT NULL DEFAULT 'backlog'
                     CHECK (status IN ('backlog','in_progress','done')),
        date         TEXT    NOT NULL,
        created_at   TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')),
        updated_at   TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now'))
    );
    CREATE INDEX idx_todos_workspace ON todos(workspace_id, status);

    CREATE TABLE agent_messages (
        id           INTEGER PRIMARY KEY AUTOINCREMENT,
        workspace_id INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
        agent        TEXT    NOT NULL,
        run_id       TEXT    NOT NULL,
        kind         TEXT    NOT NULL,
        payload      TEXT    NOT NULL,
        created_at   TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now'))
    );
    CREATE INDEX idx_agent_messages_workspace ON agent_messages(workspace_id, id);

    CREATE TABLE agent_sessions (
        workspace_id INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
        agent        TEXT    NOT NULL,
        session_id   TEXT    NOT NULL,
        updated_at   TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')),
        PRIMARY KEY (workspace_id, agent)
    );
    "#,
    // 2 — configurações (chave → JSON)
    r#"
    CREATE TABLE settings (
        key   TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
    "#,
];

impl Db {
    pub fn open(path: &Path) -> AppResult<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")?;
        migrate(&mut conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
            path: path.to_path_buf(),
        })
    }

    pub fn conn(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

fn migrate(conn: &mut Connection) -> AppResult<()> {
    let current: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}

/// Local do arquivo: `TERRA_DB_PATH` se definido, senão a pasta de dados do app.
pub fn resolve_path(app_data_dir: PathBuf) -> PathBuf {
    match std::env::var_os("TERRA_DB_PATH") {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => app_data_dir.join("terra.sqlite"),
    }
}
