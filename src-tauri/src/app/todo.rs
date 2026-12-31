use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use super::session;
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
    pub session_id: Option<i64>,
    /// Número da sessão (1, 2, 3…) a que a tarefa pertence agora.
    pub session_number: Option<i64>,
    /// Chave curta usada pelo agente e no commit (`Terra-Tarefa: <chave>`).
    pub key: String,
    /// O que foi feito, em bullets (registrado ao concluir).
    pub summary: Vec<String>,
    /// Commit local ligado à tarefa concluída.
    pub commit_hash: Option<String>,
    /// "user" (criada no to-do) ou "agent" (registrada pelo agente).
    pub origin: String,
    /// Chaves das tarefas que precisam ser concluídas antes desta começar (o `depois` do Divisor).
    pub depends_on: Vec<String>,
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

const SELECT: &str = "SELECT t.id, t.workspace_id, t.name, t.description, t.tag, t.status, t.date,
        t.created_at, t.updated_at, t.session_id, s.number, t.key, t.summary, t.commit_hash, t.origin, t.depends_on
    FROM todos t LEFT JOIN sessions s ON s.id = t.session_id";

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
        session_id: r.get(9)?,
        session_number: r.get(10)?,
        key: r.get::<_, Option<String>>(11)?.unwrap_or_default(),
        summary: serde_json::from_str(&r.get::<_, String>(12)?).unwrap_or_default(),
        commit_hash: r.get(13)?,
        origin: r.get(14)?,
        depends_on: serde_json::from_str(&r.get::<_, String>(15)?).unwrap_or_default(),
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
    let mut stmt = conn.prepare(&format!("{SELECT} WHERE t.workspace_id = ?1 ORDER BY t.date, t.id"))?;
    let rows = stmt
        .query_map([workspace_id], from_row)?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

pub fn get(conn: &Connection, id: i64) -> AppResult<Todo> {
    conn.query_row(&format!("{SELECT} WHERE t.id = ?1"), [id], from_row)
        .optional()?
        .ok_or_else(|| AppError(format!("item {id} não encontrado")))
}

pub fn create(conn: &Connection, t: NewTodo) -> AppResult<Todo> {
    let name = check_name(&t.name)?;
    let status = t.status.unwrap_or_else(|| "backlog".into());
    check_status(&status)?;
    let sess = session::current(conn, t.workspace_id)?;
    conn.execute(
        "INSERT INTO todos (workspace_id, name, description, tag, status, date, session_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![t.workspace_id, name, t.description.trim(), t.tag.trim(), status, t.date, sess.id],
    )?;
    let id = conn.last_insert_rowid();
    conn.execute("UPDATE todos SET key = 't' || id WHERE id = ?1", [id])?;
    get(conn, id)
}

/// Deixa a chave curta e segura: minúsculas, números e hífen (ex.: "Login Google!" → "login-google").
pub fn normalize_key(raw: &str) -> String {
    let mut out = String::new();
    for c in raw.trim().to_lowercase().chars() {
        let c = match c {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' => 'u',
            'ç' => 'c',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').chars().take(48).collect()
}

pub fn find_by_key(conn: &Connection, workspace_id: i64, key: &str) -> AppResult<Option<Todo>> {
    Ok(conn
        .query_row(&format!("{SELECT} WHERE t.workspace_id = ?1 AND t.key = ?2"), params![workspace_id, key], from_row)
        .optional()?)
}

/// O agente registrou a tarefa. Chave nova = tarefa nova em andamento na sessão atual;
/// chave existente = retoma a tarefa (volta para em andamento e vem para a sessão atual).
/// Devolve a tarefa e se ela foi criada agora.
pub fn agent_start(
    conn: &Connection,
    workspace_id: i64,
    key: &str,
    name: &str,
    description: &str,
    tag: &str,
) -> AppResult<(Todo, bool)> {
    let key = normalize_key(key);
    let key = if key.is_empty() { normalize_key(name) } else { key };
    if key.is_empty() {
        return Err("tarefa sem chave e sem nome".into());
    }
    let sess = session::current(conn, workspace_id)?;
    if let Some(cur) = find_by_key(conn, workspace_id, &key)? {
        conn.execute(
            "UPDATE todos SET status = 'in_progress', session_id = ?1,
                    name = COALESCE(NULLIF(?2, ''), name),
                    description = COALESCE(NULLIF(?3, ''), description),
                    tag = COALESCE(NULLIF(?4, ''), tag),
                    updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
             WHERE id = ?5",
            params![sess.id, name.trim(), description.trim(), tag.trim(), cur.id],
        )?;
        return Ok((get(conn, cur.id)?, false));
    }
    let name = check_name(name)?;
    conn.execute(
        "INSERT INTO todos (workspace_id, name, description, tag, status, date, session_id, key, origin)
         VALUES (?1, ?2, ?3, ?4, 'in_progress', date('now','localtime'), ?5, ?6, 'agent')",
        params![workspace_id, name, description.trim(), tag.trim(), sess.id, key],
    )?;
    Ok((get(conn, conn.last_insert_rowid())?, true))
}

/// Grava de quais tarefas esta depende. Ficam de fora ela mesma e as que já dependem dela, direta ou
/// indiretamente: um ciclo deixaria todas esperando para sempre.
pub fn set_depends_on(conn: &Connection, workspace_id: i64, key: &str, after: &[String]) -> AppResult<()> {
    let todos = list(conn, workspace_id)?;
    let waits_for_key = |start: &str| {
        let mut pending = vec![start.to_string()];
        let mut seen = Vec::new();
        while let Some(k) = pending.pop() {
            if k == key {
                return true;
            }
            if !seen.contains(&k) {
                if let Some(t) = todos.iter().find(|t| t.key == k) {
                    pending.extend(t.depends_on.iter().cloned());
                }
                seen.push(k);
            }
        }
        false
    };
    let mut keys: Vec<String> = Vec::new();
    for k in after.iter().map(|k| normalize_key(k)) {
        if !k.is_empty() && !keys.contains(&k) && !waits_for_key(&k) {
            keys.push(k);
        }
    }
    conn.execute(
        "UPDATE todos SET depends_on = ?1 WHERE workspace_id = ?2 AND key = ?3",
        params![serde_json::to_string(&keys)?, workspace_id, key],
    )?;
    Ok(())
}

/// O agente concluiu a tarefa: vira Concluída com o que foi feito e o commit (já conferido) ligado.
pub fn agent_complete(
    conn: &Connection,
    workspace_id: i64,
    key: &str,
    summary: &[String],
    commit_hash: Option<&str>,
) -> AppResult<Todo> {
    let key = normalize_key(key);
    let cur = find_by_key(conn, workspace_id, &key)?
        .ok_or_else(|| AppError(format!("tarefa \"{key}\" não encontrada")))?;
    let summary: Vec<&str> = summary.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    conn.execute(
        "UPDATE todos SET status = 'done', summary = ?1, commit_hash = COALESCE(?2, commit_hash),
                updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
         WHERE id = ?3",
        params![serde_json::to_string(&summary)?, commit_hash, cur.id],
    )?;
    get(conn, cur.id)
}

/// Tarefas não finalizadas da sessão atual (as que o agente pode retomar).
pub fn open_in_session(conn: &Connection, workspace_id: i64) -> AppResult<Vec<Todo>> {
    let sess = session::current(conn, workspace_id)?;
    let mut stmt = conn.prepare(&format!(
        "{SELECT} WHERE t.workspace_id = ?1 AND t.session_id = ?2 AND t.status != 'done'
         ORDER BY t.status = 'backlog', t.id"
    ))?;
    let rows = stmt.query_map(params![workspace_id, sess.id], from_row)?.collect::<Result<_, _>>()?;
    Ok(rows)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordem_fica_gravada_sem_ciclos() {
        let dir = std::env::temp_dir().join(format!("terra-ordem-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let db = crate::shared::db::Db::open(&dir.join("t.sqlite")).unwrap();
        let conn = db.conn();
        conn.execute("INSERT INTO workspaces (name, path) VALUES ('w', '/w')", []).unwrap();
        for key in ["a", "b", "c"] {
            agent_start(&conn, 1, key, key, "", "").unwrap();
        }
        let after = |key: &str| find_by_key(&conn, 1, key).unwrap().unwrap().depends_on;
        set_depends_on(&conn, 1, "b", &["A".into(), "a".into(), "b".into()]).unwrap();
        set_depends_on(&conn, 1, "c", &["b".into()]).unwrap();
        assert_eq!(after("b"), ["a"]);
        // "a" depois de "c" fecharia o ciclo a → c → b → a.
        set_depends_on(&conn, 1, "a", &["c".into()]).unwrap();
        assert!(after("a").is_empty());
        // Retomar a tarefa não apaga a ordem.
        agent_start(&conn, 1, "c", "", "", "").unwrap();
        assert_eq!(after("c"), ["b"]);
        drop(conn);
        drop(db);
        let _ = std::fs::remove_dir_all(dir);
    }
}
