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
    // 3 — sessões e tarefas ligadas ao git
    r#"
    CREATE TABLE sessions (
        id           INTEGER PRIMARY KEY AUTOINCREMENT,
        workspace_id INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
        number       INTEGER NOT NULL,
        started_at   TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')),
        ended_at     TEXT,
        UNIQUE (workspace_id, number)
    );

    ALTER TABLE todos ADD COLUMN session_id  INTEGER REFERENCES sessions(id) ON DELETE SET NULL;
    -- Chave curta que o agente usa para falar da tarefa (e no commit: `Terra-Tarefa: <chave>`).
    ALTER TABLE todos ADD COLUMN key         TEXT;
    -- O que foi feito, em bullets (JSON: lista de textos).
    ALTER TABLE todos ADD COLUMN summary     TEXT NOT NULL DEFAULT '[]';
    ALTER TABLE todos ADD COLUMN commit_hash TEXT;
    -- Quem criou: 'user' (to-do) ou 'agent' (protocolo de tarefas).
    ALTER TABLE todos ADD COLUMN origin      TEXT NOT NULL DEFAULT 'user';

    -- Tudo que já existia fica na sessão 1 do workspace.
    INSERT INTO sessions (workspace_id, number) SELECT id, 1 FROM workspaces;
    UPDATE todos SET
        session_id = (SELECT s.id FROM sessions s WHERE s.workspace_id = todos.workspace_id),
        key = 't' || id;
    CREATE UNIQUE INDEX idx_todos_key ON todos(workspace_id, key);
    "#,
    // 4 — histórico por tarefa do executor
    r#"
    -- Chave da tarefa que o executor mandou rodar. NULL = conversa do Sandbox.
    ALTER TABLE agent_messages ADD COLUMN task_key  TEXT;
    -- Subagente que gerou o evento (id do tool_use que o spawnou). NULL = agente principal.
    ALTER TABLE agent_messages ADD COLUMN parent_id TEXT;
    CREATE INDEX idx_agent_messages_task ON agent_messages(workspace_id, task_key, id);
    "#,
    // 5 — a lista de tarefas ficou maior: esquece uma vez a largura escolhida com o padrão antigo
    r#"
    UPDATE settings SET value = json_remove(value, '$.layout.todoWidth')
    WHERE key = 'settings' AND json_valid(value);
    "#,
    // 6 — tokens gastos (sem os de cache). Não some em "Nova conversa".
    r#"
    CREATE TABLE token_usage (
        id           INTEGER PRIMARY KEY AUTOINCREMENT,
        workspace_id INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
        session_id   INTEGER NOT NULL,
        provider     TEXT    NOT NULL,
        role         TEXT    NOT NULL,
        input        INTEGER NOT NULL,
        output       INTEGER NOT NULL,
        created_at   TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now'))
    );
    CREATE INDEX idx_token_usage_workspace ON token_usage(workspace_id, session_id);
    CREATE INDEX idx_token_usage_provider ON token_usage(provider, created_at);
    "#,
    // 7 — ordem entre tarefas: chaves das que precisam ser concluídas antes (JSON: lista de textos)
    r#"
    ALTER TABLE todos ADD COLUMN depends_on TEXT NOT NULL DEFAULT '[]';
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migracao_3_leva_tarefas_antigas_para_a_sessao_1() {
        let dir = std::env::temp_dir().join(format!("terra-mig-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("old.sqlite");
        {
            let mut conn = Connection::open(&path).unwrap();
            for (i, sql) in MIGRATIONS.iter().take(2).enumerate() {
                let tx = conn.transaction().unwrap();
                tx.execute_batch(sql).unwrap();
                tx.pragma_update(None, "user_version", (i + 1) as i64).unwrap();
                tx.commit().unwrap();
            }
            conn.execute_batch(
                "INSERT INTO workspaces (name, path) VALUES ('w', '/w');
                 INSERT INTO todos (workspace_id, name, date) VALUES (1, 'velha', '2026-01-01');",
            )
            .unwrap();
        }
        let db = Db::open(&path).unwrap();
        let (key, number): (String, i64) = db
            .conn()
            .query_row(
                "SELECT t.key, s.number FROM todos t JOIN sessions s ON s.id = t.session_id",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((key.as_str(), number), ("t1", 1));
        drop(db);
        let _ = std::fs::remove_dir_all(dir);
    }
}
