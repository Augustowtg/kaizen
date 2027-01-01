use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::Value;

use terra_cli::event::AgentEvent;
use terra_base::error::AppResult;

/// Uma linha do histórico do agente, pronta para o frontend.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentMessage {
    pub id: i64,
    pub workspace_id: i64,
    pub agent: String,
    pub run_id: String,
    /// Tarefa do executor a que a mensagem pertence. `None` = conversa do Sandbox.
    pub task_key: Option<String>,
    /// Subagente que gerou o evento (id do tool_use que o spawnou). `None` = agente principal.
    pub parent_id: Option<String>,
    pub event: Value,
    pub created_at: String,
}

/// De qual execução é o evento.
#[derive(Debug, Clone)]
pub struct RunRef {
    pub workspace_id: i64,
    pub agent: String,
    pub run_id: String,
    pub task_key: Option<String>,
}

pub fn insert(
    conn: &Connection,
    run: &RunRef,
    parent_id: Option<&str>,
    event: &AgentEvent,
) -> AppResult<AgentMessage> {
    let payload = serde_json::to_value(event)?;
    conn.execute(
        "INSERT INTO agent_messages (workspace_id, agent, run_id, kind, payload, task_key, parent_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![run.workspace_id, run.agent, run.run_id, event.kind(), payload.to_string(), run.task_key, parent_id],
    )?;
    let id = conn.last_insert_rowid();
    let created_at: String = conn.query_row(
        "SELECT created_at FROM agent_messages WHERE id = ?1",
        [id],
        |r| r.get(0),
    )?;
    Ok(AgentMessage {
        id,
        workspace_id: run.workspace_id,
        agent: run.agent.clone(),
        run_id: run.run_id.clone(),
        task_key: run.task_key.clone(),
        parent_id: parent_id.map(str::to_string),
        event: payload,
        created_at,
    })
}

/// Histórico da conversa do Sandbox (`task` = `None`) ou de uma tarefa do executor.
pub fn list(conn: &Connection, workspace_id: i64, task: Option<&str>) -> AppResult<Vec<AgentMessage>> {
    let mut stmt = conn.prepare(
        "SELECT id, workspace_id, agent, run_id, payload, created_at, task_key, parent_id
         FROM agent_messages WHERE workspace_id = ?1 AND task_key IS ?2 ORDER BY id",
    )?;
    let rows = stmt
        .query_map(params![workspace_id, task], |r| {
            let payload: String = r.get(4)?;
            Ok(AgentMessage {
                id: r.get(0)?,
                workspace_id: r.get(1)?,
                agent: r.get(2)?,
                run_id: r.get(3)?,
                event: serde_json::from_str(&payload).unwrap_or(Value::Null),
                created_at: r.get(5)?,
                task_key: r.get(6)?,
                parent_id: r.get(7)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

/// Tarefas que o executor rodou na conversa atual, na ordem em que começaram.
/// As chaves `teams:` da aba Teams ficam de fora: elas não são tarefas do executor.
pub fn task_keys(conn: &Connection, workspace_id: i64) -> AppResult<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT task_key FROM agent_messages WHERE workspace_id = ?1 AND task_key IS NOT NULL
         GROUP BY task_key ORDER BY MIN(id)",
    )?;
    let rows = stmt.query_map([workspace_id], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?;
    Ok(rows.into_iter().filter(|k| !k.starts_with(terra_agente::teams::KEY_PREFIX)).collect())
}

/// Tarefas em andamento cuja última execução não chegou ao fim (workspace, chave): o app fechou no meio.
/// Só faz sentido ao abrir o app, quando nenhum agente está rodando.
pub fn interrupted_tasks(conn: &Connection) -> AppResult<Vec<(i64, String)>> {
    let mut stmt = conn.prepare(
        "SELECT m.workspace_id, m.task_key FROM agent_messages m
         JOIN todos t ON t.workspace_id = m.workspace_id AND t.key = m.task_key AND t.status = 'in_progress'
         WHERE m.kind != 'exit' AND m.id IN (SELECT MAX(id) FROM agent_messages
                                             WHERE task_key IS NOT NULL GROUP BY workspace_id, task_key)
         ORDER BY m.id",
    )?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    Ok(rows)
}

/// Tarefas em andamento cuja última execução terminou com uma pergunta ao usuário, ainda sem resposta.
pub fn awaiting_answer(conn: &Connection, workspace_id: i64) -> AppResult<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT m.task_key FROM agent_messages m
         JOIN todos t ON t.workspace_id = m.workspace_id AND t.key = m.task_key AND t.status = 'in_progress'
         WHERE m.workspace_id = ?1 AND m.kind = 'question'
           AND m.run_id = (SELECT l.run_id FROM agent_messages l
                           WHERE l.workspace_id = ?1 AND l.task_key = m.task_key ORDER BY l.id DESC LIMIT 1)
         GROUP BY m.task_key ORDER BY MIN(m.id)",
    )?;
    let rows = stmt.query_map([workspace_id], |r| r.get(0))?.collect::<Result<_, _>>()?;
    Ok(rows)
}

/// Tarefas em andamento que o usuário assumiu no Sandbox e não rodaram mais depois disso: continuam com ele,
/// também depois de fechar e abrir o app.
pub fn taken_tasks(conn: &Connection, workspace_id: i64) -> AppResult<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT m.task_key FROM agent_messages m
         JOIN todos t ON t.workspace_id = m.workspace_id AND t.key = m.task_key AND t.status = 'in_progress'
         WHERE m.workspace_id = ?1 AND m.kind = 'taken'
           AND m.run_id = (SELECT l.run_id FROM agent_messages l
                           WHERE l.workspace_id = ?1 AND l.task_key = m.task_key ORDER BY l.id DESC LIMIT 1)
         GROUP BY m.task_key",
    )?;
    let rows = stmt.query_map([workspace_id], |r| r.get(0))?.collect::<Result<_, _>>()?;
    Ok(rows)
}

/// Sessão da CLI em que a tarefa rodou por último, para retomar de onde parou.
/// Só vale se o agente chegou a trabalhar nela: a CLI não retoma uma sessão que não começou.
pub fn task_session(conn: &Connection, workspace_id: i64, agent: &str, task: &str) -> AppResult<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT json_extract(m.payload, '$.sessionId') FROM agent_messages m
             WHERE m.workspace_id = ?1 AND m.agent = ?2 AND m.task_key = ?3 AND m.kind = 'session'
               AND EXISTS (SELECT 1 FROM agent_messages w WHERE w.workspace_id = ?1 AND w.task_key = ?3
                           AND w.run_id = m.run_id AND w.kind = 'tool_use')
             ORDER BY m.id DESC LIMIT 1",
            params![workspace_id, agent, task],
            |r| r.get(0),
        )
        .optional()?)
}

pub fn clear(conn: &Connection, workspace_id: i64) -> AppResult<()> {
    conn.execute("DELETE FROM agent_messages WHERE workspace_id = ?1", [workspace_id])?;
    conn.execute("DELETE FROM agent_sessions WHERE workspace_id = ?1", [workspace_id])?;
    Ok(())
}

pub fn session(conn: &Connection, workspace_id: i64, agent: &str) -> AppResult<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT session_id FROM agent_sessions WHERE workspace_id = ?1 AND agent = ?2",
            params![workspace_id, agent],
            |r| r.get(0),
        )
        .optional()?)
}

pub fn save_session(conn: &Connection, workspace_id: i64, agent: &str, id: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO agent_sessions (workspace_id, agent, session_id) VALUES (?1, ?2, ?3)
         ON CONFLICT(workspace_id, agent) DO UPDATE SET
            session_id = excluded.session_id,
            updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')",
        params![workspace_id, agent, id],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use terra_base::db::Db;

    #[test]
    fn conversa_e_tarefas_ficam_separadas() {
        let dir = std::env::temp_dir().join(format!("terra-hist-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let db = Db::open(&dir.join("t.sqlite")).unwrap();
        let conn = db.conn();
        conn.execute("INSERT INTO workspaces (name, path) VALUES ('w', '/w')", []).unwrap();
        let add = |run: &str, task: Option<&str>, parent: Option<&str>, ev: AgentEvent| {
            let run = RunRef { workspace_id: 1, agent: "claude".into(), run_id: run.into(), task_key: task.map(Into::into) };
            insert(&conn, &run, parent, &ev).unwrap()
        };
        let text = |t: &str| AgentEvent::Text { text: t.into() };
        let session = |id: &str| AgentEvent::Session { session_id: id.into(), model: None };
        let tool = || AgentEvent::ToolUse { id: "u".into(), name: "Agent".into(), input: Value::Null };

        add("r0", None, None, text("chat"));
        add("r2", Some("t2"), None, session("s2"));
        add("r1", Some("t1"), None, session("s1"));
        add("r1", Some("t1"), None, tool());
        add("r1", Some("t1"), Some("u"), text("sub"));

        assert_eq!(list(&conn, 1, None).unwrap().len(), 1);
        let t1 = list(&conn, 1, Some("t1")).unwrap();
        assert_eq!(t1.len(), 3);
        assert_eq!(t1[2].parent_id.as_deref(), Some("u"));
        assert_eq!(task_keys(&conn, 1).unwrap(), ["t2", "t1"]);
        // A t2 abriu a sessão mas não trabalhou: começa do zero.
        assert_eq!(task_session(&conn, 1, "claude", "t1").unwrap().as_deref(), Some("s1"));
        assert_eq!(task_session(&conn, 1, "claude", "t2").unwrap(), None);

        // Com o app fechado no meio, a execução fica sem `exit`; a que terminou não conta.
        conn.execute(
            "INSERT INTO todos (workspace_id, name, date, status, key) VALUES (1,'a','d','in_progress','t1'), (1,'b','d','in_progress','t2')",
            [],
        )
        .unwrap();
        add("r2", Some("t2"), None, AgentEvent::Exit { code: Some(0) });
        assert_eq!(interrupted_tasks(&conn).unwrap(), [(1, "t1".to_string())]);

        // Pergunta sem resposta espera; a resposta começa outra execução.
        let ask = AgentEvent::Question {
            question_id: "q".into(),
            mode: "confirm".into(),
            question: "?".into(),
            detail: None,
            options: vec![],
            multiple: false,
            other: None,
        };
        add("r3", Some("t2"), None, ask);
        assert_eq!(awaiting_answer(&conn, 1).unwrap(), ["t2"]);
        add("r4", Some("t2"), None, AgentEvent::User { text: "sim".into() });
        assert!(awaiting_answer(&conn, 1).unwrap().is_empty());

        // Assumida no Sandbox: vale até a tarefa rodar de novo.
        add("r4", Some("t2"), None, AgentEvent::Taken);
        add("r4", Some("t2"), None, AgentEvent::Exit { code: Some(1) });
        assert_eq!(taken_tasks(&conn, 1).unwrap(), ["t2"]);
        add("r5", Some("t2"), None, AgentEvent::User { text: "continue".into() });
        assert!(taken_tasks(&conn, 1).unwrap().is_empty());
        drop(conn);
        drop(db);
        let _ = std::fs::remove_dir_all(dir);
    }
}
