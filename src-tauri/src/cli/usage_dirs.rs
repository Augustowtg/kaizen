//! A pasta de cada projeto em `terraforme/workspace/[nome]`.
//!
//! O dono de uma pasta é o caminho do projeto, gravado no banco dela: o nome é só o rótulo.
//! Assim dois projetos com o mesmo nome não dividem o arquivo e renomear não perde o histórico.
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};

use crate::shared::error::AppResult;

/// Banco de tokens dentro da pasta do projeto.
pub const PROJECT_DB: &str = "tokens.sqlite";

const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS project (
        id   INTEGER PRIMARY KEY CHECK (id = 1),
        name TEXT NOT NULL,
        path TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS token_usage (
        id         INTEGER PRIMARY KEY AUTOINCREMENT,
        source_id  INTEGER UNIQUE,
        session_id INTEGER NOT NULL,
        provider   TEXT    NOT NULL,
        role       TEXT    NOT NULL,
        input      INTEGER NOT NULL,
        output     INTEGER NOT NULL,
        created_at TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now'))
    );";

/// Nome do projeto transformado num nome de pasta que o Windows aceita.
pub fn folder_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c })
        .take(80)
        .collect();
    let clean = clean.trim_start().trim_end_matches([' ', '.']);
    if clean.is_empty() {
        return "projeto".into();
    }
    // Nomes de dispositivo do DOS, com ou sem extensão.
    let stem = clean.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.ends_with(|c: char| c.is_ascii_digit()));
    if reserved { format!("_{clean}") } else { clean.to_string() }
}

fn same_path(a: &str, b: &str) -> bool {
    if cfg!(windows) { a.to_lowercase() == b.to_lowercase() } else { a == b }
}

/// Caminho do projeto dono da pasta, se ela já tem banco.
fn owner(dir: &Path) -> Option<String> {
    let file = dir.join(PROJECT_DB);
    if !file.is_file() {
        return None;
    }
    let conn = Connection::open(file).ok()?;
    conn.query_row("SELECT path FROM project WHERE id = 1", [], |r| r.get(0)).optional().ok()?
}

/// `dir` é `base` ou `base (n)`.
fn is_variant(dir: &Path, base: &str) -> bool {
    let Some(found) = dir.file_name().and_then(|n| n.to_str()) else { return false };
    let found = found.to_lowercase();
    let base = base.to_lowercase();
    found == base
        || found
            .strip_prefix(&format!("{base} ("))
            .and_then(|rest| rest.strip_suffix(')'))
            .is_some_and(|n| n.parse::<u32>().is_ok())
}

/// Primeira pasta `base`, `base (2)`… que ainda não é de ninguém.
fn free_dir(root: &Path, base: &str) -> PathBuf {
    let mut n = 1;
    loop {
        let dir = root.join(if n == 1 { base.to_string() } else { format!("{base} ({n})") });
        if !dir.exists() || (dir.is_dir() && owner(&dir).is_none() && !dir.join(PROJECT_DB).exists()) {
            return dir;
        }
        n += 1;
    }
}

/// Banco do projeto, criando a pasta se for preciso. Se o projeto mudou de nome, a pasta
/// acompanha; quando não dá para renomear, continua usando a antiga.
pub fn open(root: &Path, name: &str, path: &str) -> AppResult<Connection> {
    std::fs::create_dir_all(root)?;
    let base = folder_name(name);
    let mine = |dir: &Path| owner(dir).is_some_and(|p| same_path(&p, path));

    let direct = root.join(&base);
    let found = if mine(&direct) {
        Some(direct)
    } else {
        std::fs::read_dir(root)?.flatten().map(|e| e.path()).find(|d| mine(d))
    };
    let dir = match found {
        Some(dir) if is_variant(&dir, &base) => dir,
        Some(old) => {
            let new = free_dir(root, &base);
            match std::fs::rename(&old, &new) {
                Ok(()) => new,
                Err(_) => old,
            }
        }
        None => free_dir(root, &base),
    };

    std::fs::create_dir_all(&dir)?;
    let conn = Connection::open(dir.join(PROJECT_DB))?;
    conn.execute_batch(SCHEMA)?;
    conn.execute(
        "INSERT INTO project (id, name, path) VALUES (1, ?1, ?2)
         ON CONFLICT(id) DO UPDATE SET name = excluded.name, path = excluded.path",
        params![name, path],
    )?;
    Ok(conn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nome_de_pasta_valido() {
        assert_eq!(folder_name("meu app"), "meu app");
        assert_eq!(folder_name(r#"C:\a/b?"#), "C__a_b_");
        assert_eq!(folder_name("fim. . "), "fim");
        assert_eq!(folder_name(".."), "projeto");
        assert_eq!(folder_name("   "), "projeto");
        assert_eq!(folder_name("con"), "_con");
        assert_eq!(folder_name("LPT1.txt"), "_LPT1.txt");
        assert_eq!(folder_name("console"), "console");
    }
}
