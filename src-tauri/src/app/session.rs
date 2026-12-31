//! Sessões de trabalho de um workspace. Uma sessão dura uma conversa com o agente:
//! "Nova conversa" fecha a atual e abre a próxima, levando junto as tarefas não finalizadas.
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use crate::shared::error::AppResult;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: i64,
    pub workspace_id: i64,
    /// 1, 2, 3… dentro do workspace.
    pub number: i64,
    pub started_at: String,
}

fn from_row(r: &Row) -> rusqlite::Result<Session> {
    Ok(Session { id: r.get(0)?, workspace_id: r.get(1)?, number: r.get(2)?, started_at: r.get(3)? })
}

/// Sessão aberta do workspace; cria a primeira se ainda não houver.
pub fn current(conn: &Connection, workspace_id: i64) -> AppResult<Session> {
    let open = conn
        .query_row(
            "SELECT id, workspace_id, number, started_at FROM sessions
             WHERE workspace_id = ?1 AND ended_at IS NULL ORDER BY number DESC LIMIT 1",
            [workspace_id],
            from_row,
        )
        .optional()?;
    match open {
        Some(s) => Ok(s),
        None => start(conn, workspace_id),
    }
}

fn start(conn: &Connection, workspace_id: i64) -> AppResult<Session> {
    conn.execute(
        "INSERT INTO sessions (workspace_id, number)
         SELECT ?1, COALESCE(MAX(number), 0) + 1 FROM sessions WHERE workspace_id = ?1",
        [workspace_id],
    )?;
    let id = conn.last_insert_rowid();
    Ok(conn.query_row(
        "SELECT id, workspace_id, number, started_at FROM sessions WHERE id = ?1",
        [id],
        from_row,
    )?)
}

/// Fecha a sessão atual e abre a próxima. As tarefas não finalizadas (backlog e em andamento)
/// passam para a nova; as finalizadas ficam na sessão em que foram feitas.
pub fn rotate(conn: &Connection, workspace_id: i64) -> AppResult<Session> {
    let old = current(conn, workspace_id)?;
    conn.execute(
        "UPDATE sessions SET ended_at = strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id = ?1",
        [old.id],
    )?;
    let new = start(conn, workspace_id)?;
    conn.execute(
        "UPDATE todos SET session_id = ?1
         WHERE workspace_id = ?2 AND status != 'done' AND (session_id = ?3 OR session_id IS NULL)",
        params![new.id, workspace_id, old.id],
    )?;
    Ok(new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::todo::{self, NewTodo};
    use crate::shared::db::Db;

    fn db() -> (Db, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("terra-test-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&dir);
        let db = Db::open(&dir.join("t.sqlite")).unwrap();
        db.conn().execute("INSERT INTO workspaces (name, path) VALUES ('w', '/w')", []).unwrap();
        (db, dir)
    }

    #[test]
    fn nao_finalizadas_passam_para_a_proxima_sessao() {
        let (db, dir) = db();
        let conn = db.conn();
        let s1 = current(&conn, 1).unwrap();
        assert_eq!(s1.number, 1);
        let new = |name: &str, status: &str| {
            todo::create(&conn, NewTodo {
                workspace_id: 1,
                name: name.into(),
                description: String::new(),
                tag: String::new(),
                status: Some(status.into()),
                date: "2026-12-28".into(),
            })
            .unwrap()
        };
        let a = new("a", "in_progress");
        let b = new("b", "done");
        let c = new("c", "backlog");
        assert_eq!(a.key, format!("t{}", a.id));

        let s2 = rotate(&conn, 1).unwrap();
        assert_eq!(s2.number, 2);
        assert_eq!(current(&conn, 1).unwrap().id, s2.id);
        assert_eq!(todo::get(&conn, a.id).unwrap().session_number, Some(2));
        assert_eq!(todo::get(&conn, c.id).unwrap().session_number, Some(2));
        assert_eq!(todo::get(&conn, b.id).unwrap().session_number, Some(1));
        drop(conn);
        drop(db);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn agente_cria_retoma_e_conclui() {
        let (db, dir) = db();
        let conn = db.conn();
        let (t, created) = todo::agent_start(&conn, 1, "Login Google!", "Login com Google", "botão", "feature").unwrap();
        assert!(created);
        assert_eq!((t.key.as_str(), t.status.as_str(), t.origin.as_str()), ("login-google", "in_progress", "agent"));

        let done = todo::agent_complete(&conn, 1, "login-google", &["botão".into(), " ".into(), "rota".into()], Some("abc"))
            .unwrap();
        assert_eq!(done.status, "done");
        assert_eq!(done.summary, vec!["botão".to_string(), "rota".to_string()]);
        assert_eq!(done.commit_hash.as_deref(), Some("abc"));

        // Mesma chave de novo: retoma, não duplica.
        let (again, created) = todo::agent_start(&conn, 1, "login-google", "", "", "").unwrap();
        assert!(!created);
        assert_eq!((again.id, again.status.as_str()), (t.id, "in_progress"));
        assert_eq!(again.name, "Login com Google");

        assert!(todo::agent_complete(&conn, 1, "nao-existe", &[], None).is_err());
        assert_eq!(todo::open_in_session(&conn, 1).unwrap().len(), 1);
        drop(conn);
        drop(db);
        let _ = std::fs::remove_dir_all(dir);
    }
}
