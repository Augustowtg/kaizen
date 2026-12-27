use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::Value;

use super::event::AgentEvent;
use crate::shared::error::AppResult;

/// Uma linha do histórico do agente, pronta para o frontend.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentMessage {
    pub id: i64,
    pub workspace_id: i64,
    pub agent: String,
    pub run_id: String,
    pub event: Value,
    pub created_at: String,
}

pub fn insert(
    conn: &Connection,
    workspace_id: i64,
    agent: &str,
    run_id: &str,
    event: &AgentEvent,
) -> AppResult<AgentMessage> {
    let payload = serde_json::to_value(event)?;
    conn.execute(
        "INSERT INTO agent_messages (workspace_id, agent, run_id, kind, payload)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![workspace_id, agent, run_id, event.kind(), payload.to_string()],
    )?;
    let id = conn.last_insert_rowid();
    let created_at: String = conn.query_row(
        "SELECT created_at FROM agent_messages WHERE id = ?1",
        [id],
        |r| r.get(0),
    )?;
    Ok(AgentMessage {
        id,
        workspace_id,
        agent: agent.into(),
        run_id: run_id.into(),
        event: payload,
        created_at,
    })
}

pub fn list(conn: &Connection, workspace_id: i64) -> AppResult<Vec<AgentMessage>> {
    let mut stmt = conn.prepare(
        "SELECT id, workspace_id, agent, run_id, payload, created_at
         FROM agent_messages WHERE workspace_id = ?1 ORDER BY id",
    )?;
    let rows = stmt
        .query_map([workspace_id], |r| {
            let payload: String = r.get(4)?;
            Ok(AgentMessage {
                id: r.get(0)?,
                workspace_id: r.get(1)?,
                agent: r.get(2)?,
                run_id: r.get(3)?,
                event: serde_json::from_str(&payload).unwrap_or(Value::Null),
                created_at: r.get(5)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(rows)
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
