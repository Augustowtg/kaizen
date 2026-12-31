//! Uso: a cota que cada CLI informa e os tokens que o Terra gastou com elas.
//!
//! Os tokens são só os de entrada e saída: os de cache ficam de fora.
//!
//! Tudo fica em `%APPDATA%\kaizen`: `temp.sqlite` (tokens de todos os projetos, para a
//! janela de cota, e a última cota de cada CLI) e `workspace\[nome]\tokens.sqlite` (os tokens
//! de cada projeto). Na primeira abertura, a pasta antiga `terraforme` passa a ser `kaizen`.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::usage_dirs;
use crate::{session, workspace};
use terra_base::error::AppResult;

const FOLDER: &str = "kaizen";
/// Nome da pasta de dados antes da troca para `kaizen`.
const LEGACY_FOLDER: &str = "terraforme";
const TEMP_DB: &str = "temp.sqlite";

const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS token_usage (
        id           INTEGER PRIMARY KEY AUTOINCREMENT,
        source_id    INTEGER UNIQUE,
        project_path TEXT    NOT NULL,
        provider     TEXT    NOT NULL,
        role         TEXT    NOT NULL,
        input        INTEGER NOT NULL,
        output       INTEGER NOT NULL,
        created_at   TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now'))
    );
    CREATE INDEX IF NOT EXISTS idx_token_usage_provider ON token_usage(provider, created_at);
    CREATE TABLE IF NOT EXISTS quota (
        provider   TEXT PRIMARY KEY,
        windows    TEXT NOT NULL,
        updated_at TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);";

pub use terra_cli::usage::{Tokens, Window};

/// A última cota que a CLI informou, como está no banco.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedQuota {
    pub windows: Vec<Window>,
    /// Quando foi consultada (ISO 8601).
    pub updated_at: String,
}

/// Quem gastou: o agente do input, o Divisor ou o executor de tarefas.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Spent {
    pub provider: String,
    pub role: String,
    pub tokens: u64,
}

/// Tokens do workspace inteiro e da sessão atual dele.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub workspace: Vec<Spent>,
    pub session: Vec<Spent>,
}

/// Onde fica a pasta `kaizen`. Só o banco padrão do app usa a pasta real do usuário; com
/// outro banco (`TERRA_DB_PATH`, nos testes) ela fica ao lado dele.
///
/// Se `kaizen` ainda não existe e a pasta antiga existe, a antiga é movida (ou copiada) para
/// `kaizen` antes de devolver o caminho.
pub fn resolve_root(db_path: &Path, app_data_dir: &Path, data_dir: &Path) -> PathBuf {
    let root = planned_root(db_path, app_data_dir, data_dir);
    migrate_legacy_root(&root)
}

fn planned_root(db_path: &Path, app_data_dir: &Path, data_dir: &Path) -> PathBuf {
    if db_path == app_data_dir.join("terra.sqlite") {
        return data_dir.join(FOLDER);
    }
    let stem = db_path.file_stem().unwrap_or_default().to_string_lossy();
    db_path.with_file_name(format!("{stem}-{FOLDER}"))
}

/// Pasta antiga ao lado da nova: `terraforme` ou `[banco]-terraforme`.
fn legacy_root(new_root: &Path) -> Option<PathBuf> {
    let name = new_root.file_name()?.to_str()?;
    let legacy = if name == FOLDER {
        LEGACY_FOLDER.to_string()
    } else {
        let stem = name.strip_suffix(&format!("-{FOLDER}"))?;
        format!("{stem}-{LEGACY_FOLDER}")
    };
    Some(new_root.with_file_name(legacy))
}

/// Move a pasta antiga para `kaizen` quando a nova ainda não existe. Se o rename falhar,
/// copia e só então apaga a antiga. Se nem isso der, continua usando a pasta antiga.
fn migrate_legacy_root(new_root: &Path) -> PathBuf {
    let Some(old) = legacy_root(new_root) else {
        return new_root.to_path_buf();
    };
    if new_root.exists() || !old.is_dir() {
        return new_root.to_path_buf();
    }
    if fs::rename(&old, new_root).is_ok() {
        return new_root.to_path_buf();
    }
    if copy_dir(&old, new_root).is_ok() {
        let _ = fs::remove_dir_all(&old);
        return new_root.to_path_buf();
    }
    let _ = fs::remove_dir_all(new_root);
    if old.is_dir() { old } else { new_root.to_path_buf() }
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &dest)?;
        } else {
            fs::copy(entry.path(), dest)?;
        }
    }
    Ok(())
}

/// Os bancos de uso e tokens. As conexões são abertas a cada operação, uma de cada vez.
pub struct Store {
    root: PathBuf,
    lock: Mutex<()>,
}

impl Store {
    pub fn new(root: PathBuf) -> Self {
        Self { root, lock: Mutex::new(()) }
    }

    fn lock(&self) -> MutexGuard<'_, ()> {
        self.lock.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn temp(&self) -> AppResult<Connection> {
        std::fs::create_dir_all(&self.root)?;
        let conn = Connection::open(self.root.join(TEMP_DB))?;
        conn.execute_batch(SCHEMA)?;
        Ok(conn)
    }

    fn project(&self, name: &str, path: &str) -> AppResult<Connection> {
        usage_dirs::open(&self.root.join("workspace"), name, path)
    }

    /// Cria a pasta e o banco da raiz e, uma única vez, copia os tokens que estavam no banco
    /// do app (`main`). Os originais ficam lá.
    pub fn init(&self, main: &Connection) -> AppResult<()> {
        let _guard = self.lock();
        let mut temp = self.temp()?;
        let done: bool =
            temp.query_row("SELECT EXISTS(SELECT 1 FROM meta WHERE key = 'imported')", [], |r| r.get(0))?;
        if done {
            return Ok(());
        }
        let tx = temp.transaction()?;
        for w in workspace::list(main)? {
            let mut stmt = main.prepare(
                "SELECT id, session_id, provider, role, input, output, created_at
                 FROM token_usage WHERE workspace_id = ?1 ORDER BY id",
            )?;
            let mut rows = stmt.query([w.id])?;
            let mut project: Option<Connection> = None;
            while let Some(r) = rows.next()? {
                let (id, session): (i64, i64) = (r.get(0)?, r.get(1)?);
                let (provider, role): (String, String) = (r.get(2)?, r.get(3)?);
                let (input, output): (i64, i64) = (r.get(4)?, r.get(5)?);
                let created: String = r.get(6)?;
                if project.is_none() {
                    let conn = self.project(&w.name, &w.path)?;
                    conn.execute_batch("BEGIN")?;
                    project = Some(conn);
                }
                if let Some(p) = &project {
                    p.execute(
                        "INSERT OR IGNORE INTO token_usage
                         (source_id, session_id, provider, role, input, output, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                        params![id, session, provider, role, input, output, created],
                    )?;
                }
                tx.execute(
                    "INSERT OR IGNORE INTO token_usage
                     (source_id, project_path, provider, role, input, output, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![id, w.path, provider, role, input, output, created],
                )?;
            }
            if let Some(p) = project {
                p.execute_batch("COMMIT")?;
            }
        }
        tx.execute("INSERT INTO meta (key, value) VALUES ('imported', '1')", [])?;
        tx.commit()?;
        Ok(())
    }

    pub fn record(&self, main: &Connection, workspace_id: i64, provider: &str, role: &str, t: Tokens) -> AppResult<()> {
        if t.total() == 0 {
            return Ok(());
        }
        let w = workspace::get(main, workspace_id)?;
        let session = session::current(main, workspace_id)?;
        let (input, output) = (t.input as i64, t.output as i64);
        let _guard = self.lock();
        self.project(&w.name, &w.path)?.execute(
            "INSERT INTO token_usage (session_id, provider, role, input, output) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![session.id, provider, role, input, output],
        )?;
        self.temp()?.execute(
            "INSERT INTO token_usage (project_path, provider, role, input, output) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![w.path, provider, role, input, output],
        )?;
        Ok(())
    }

    pub fn summary(&self, main: &Connection, workspace_id: i64) -> AppResult<Summary> {
        let w = workspace::get(main, workspace_id)?;
        let session = session::current(main, workspace_id)?;
        let _guard = self.lock();
        let conn = self.project(&w.name, &w.path)?;
        Ok(Summary { workspace: spent(&conn, None)?, session: spent(&conn, Some(session.id))? })
    }

    /// Tokens do provedor na janela de cota que termina em `resets_at` (sem ela, a que termina
    /// agora). Soma todos os projetos: a cota é da conta.
    pub fn in_window(&self, provider: &str, minutes: u32, resets_at: Option<&str>) -> AppResult<u64> {
        let _guard = self.lock();
        let total: i64 = self.temp()?.query_row(
            "SELECT COALESCE(SUM(input + output), 0) FROM token_usage
             WHERE provider = ?1 AND datetime(created_at) >= datetime(COALESCE(datetime(?2), 'now'), ?3)",
            params![provider, resets_at, format!("-{minutes} minutes")],
            |r| r.get(0),
        )?;
        Ok(total as u64)
    }

    /// Guarda a última cota que a CLI informou.
    pub fn save_quota(&self, provider: &str, windows: &[Window]) -> AppResult<()> {
        let json = serde_json::to_string(windows).map_err(|e| terra_base::error::AppError(e.to_string()))?;
        let _guard = self.lock();
        self.temp()?.execute(
            "INSERT INTO quota (provider, windows, updated_at)
             VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%SZ','now'))
             ON CONFLICT(provider) DO UPDATE SET windows = excluded.windows, updated_at = excluded.updated_at",
            params![provider, json],
        )?;
        Ok(())
    }

    /// `None` = esse provedor nunca respondeu.
    pub fn saved_quota(&self, provider: &str) -> AppResult<Option<SavedQuota>> {
        let _guard = self.lock();
        let row: Option<(String, String)> = self
            .temp()?
            .query_row("SELECT windows, updated_at FROM quota WHERE provider = ?1", [provider], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()?;
        // Um registro ilegível conta como nunca consultado: a próxima consulta regrava.
        Ok(row.and_then(|(json, updated_at)| {
            serde_json::from_str(&json).ok().map(|windows| SavedQuota { windows, updated_at })
        }))
    }
}

fn spent(conn: &Connection, session_id: Option<i64>) -> AppResult<Vec<Spent>> {
    let mut stmt = conn.prepare(
        "SELECT provider, role, SUM(input + output) FROM token_usage
         WHERE ?1 IS NULL OR session_id = ?1
         GROUP BY provider, role ORDER BY 3 DESC",
    )?;
    let rows = stmt
        .query_map(params![session_id], |r| {
            Ok(Spent { provider: r.get(0)?, role: r.get(1)?, tokens: r.get::<_, i64>(2)? as u64 })
        })?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use terra_base::db::Db;

    fn setup(tag: &str) -> (Db, Store, PathBuf) {
        let dir = std::env::temp_dir().join(format!("terra-usage-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let db = Db::open(&dir.join("t.sqlite")).unwrap();
        (db, Store::new(dir.join("kaizen")), dir)
    }

    fn t(input: u64, output: u64) -> Tokens {
        Tokens { input, output }
    }

    fn total(s: &[Spent]) -> u64 {
        s.iter().map(|x| x.tokens).sum()
    }

    #[test]
    fn soma_por_workspace_sessao_e_janela() {
        let (db, store, dir) = setup("soma");
        let conn = db.conn();
        conn.execute("INSERT INTO workspaces (name, path) VALUES ('w', '/w'), ('x', '/x')", []).unwrap();
        store.record(&conn, 1, "claude", "agente", t(1, 9)).unwrap();
        store.record(&conn, 1, "claude", "divisor", t(0, 5)).unwrap();
        store.record(&conn, 1, "claude", "agente", t(0, 0)).unwrap();
        session::rotate(&conn, 1).unwrap();
        store.record(&conn, 1, "opencode", "executor", t(2, 2)).unwrap();
        store.record(&conn, 2, "claude", "agente", t(0, 100)).unwrap();

        let s = store.summary(&conn, 1).unwrap();
        assert_eq!(total(&s.workspace), 19);
        assert_eq!(s.session, [Spent { provider: "opencode".into(), role: "executor".into(), tokens: 4 }]);
        assert_eq!(store.in_window("claude", 300, None).unwrap(), 115);
        // Janela que já terminou há muito tempo atrás não pega o que é de agora.
        assert_eq!(store.in_window("claude", 300, Some("2999-01-01T00:00:00+00:00")).unwrap(), 0);
        assert!(dir.join("kaizen/temp.sqlite").is_file());
        assert!(dir.join("kaizen/workspace/w/tokens.sqlite").is_file());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn cota_salva_volta_igual_e_e_substituida() {
        let (_db, store, dir) = setup("cota");
        assert!(store.saved_quota("claude").unwrap().is_none());
        let window = |remaining| Window { label: "5 horas".into(), minutes: 300, remaining, resets_at: None };
        store.save_quota("claude", &[window(80.0)]).unwrap();
        store.save_quota("claude", &[window(47.5)]).unwrap();
        let saved = store.saved_quota("claude").unwrap().unwrap();
        assert_eq!(saved.windows, [window(47.5)]);
        assert!(saved.updated_at.ends_with('Z'));
        assert!(store.saved_quota("agy").unwrap().is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn mesmo_nome_nao_divide_e_renomear_nao_perde() {
        let (db, store, dir) = setup("nomes");
        let conn = db.conn();
        conn.execute("INSERT INTO workspaces (name, path) VALUES ('app', '/a/app'), ('app', '/b/app')", [])
            .unwrap();
        store.record(&conn, 1, "claude", "agente", t(1, 0)).unwrap();
        store.record(&conn, 2, "claude", "agente", t(2, 0)).unwrap();
        let ws = dir.join("kaizen/workspace");
        assert!(ws.join("app/tokens.sqlite").is_file() && ws.join("app (2)/tokens.sqlite").is_file());

        workspace::rename(&conn, 1, "novo: nome").unwrap();
        assert_eq!(total(&store.summary(&conn, 1).unwrap().workspace), 1);
        assert!(ws.join("novo_ nome").is_dir() && !ws.join("app").exists());
        assert_eq!(total(&store.summary(&conn, 2).unwrap().workspace), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn copia_o_historico_uma_vez_sem_apagar() {
        let (db, store, dir) = setup("import");
        let conn = db.conn();
        conn.execute("INSERT INTO workspaces (name, path) VALUES ('w', '/w')", []).unwrap();
        let s = session::current(&conn, 1).unwrap();
        conn.execute(
            "INSERT INTO token_usage (workspace_id, session_id, provider, role, input, output)
             VALUES (1, ?1, 'claude', 'agente', 3, 4)",
            [s.id],
        )
        .unwrap();
        store.init(&conn).unwrap();
        store.init(&conn).unwrap();
        // Sem o banco da raiz a cópia roda de novo: o do projeto não pode duplicar.
        std::fs::remove_file(dir.join("kaizen/temp.sqlite")).unwrap();
        store.init(&conn).unwrap();

        assert_eq!(total(&store.summary(&conn, 1).unwrap().session), 7);
        assert_eq!(store.in_window("claude", 300, None).unwrap(), 7);
        let kept: i64 = conn.query_row("SELECT COUNT(*) FROM token_usage", [], |r| r.get(0)).unwrap();
        assert_eq!(kept, 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn banco_de_teste_nao_usa_a_pasta_real() {
        let app = Path::new("/dados/com.terra.app");
        let data = Path::new("/dados");
        assert_eq!(resolve_root(&app.join("terra.sqlite"), app, data), data.join("kaizen"));
        assert_eq!(resolve_root(Path::new("/dados/t.sqlite"), app, data), data.join("t-kaizen"));
    }

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("terra-migrate-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn pasta_antiga_vira_kaizen_na_primeira_abertura() {
        let dir = scratch("padrao");
        let app = dir.join("com.terra.app");
        std::fs::create_dir_all(&app).unwrap();
        let old = dir.join("terraforme");
        std::fs::create_dir_all(old.join("workspace/w")).unwrap();
        std::fs::write(old.join("temp.sqlite"), b"tokens").unwrap();
        std::fs::write(old.join("workspace/w/tokens.sqlite"), b"projeto").unwrap();

        let root = resolve_root(&app.join("terra.sqlite"), &app, &dir);
        assert_eq!(root, dir.join("kaizen"));
        assert_eq!(std::fs::read(root.join("temp.sqlite")).unwrap(), b"tokens");
        assert_eq!(std::fs::read(root.join("workspace/w/tokens.sqlite")).unwrap(), b"projeto");
        assert!(!old.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn pasta_de_teste_antiga_vira_kaizen() {
        let dir = scratch("teste");
        let app = dir.join("com.terra.app");
        let old = dir.join("t-terraforme");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("temp.sqlite"), b"teste").unwrap();

        let root = resolve_root(&dir.join("t.sqlite"), &app, &dir);
        assert_eq!(root, dir.join("t-kaizen"));
        assert_eq!(std::fs::read(root.join("temp.sqlite")).unwrap(), b"teste");
        assert!(!old.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn kaizen_existente_nao_e_sobrescrito() {
        let dir = scratch("ambas");
        let app = dir.join("com.terra.app");
        std::fs::create_dir_all(&app).unwrap();
        let old = dir.join("terraforme");
        let new = dir.join("kaizen");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(old.join("temp.sqlite"), b"antiga").unwrap();
        std::fs::write(new.join("temp.sqlite"), b"nova").unwrap();

        let root = resolve_root(&app.join("terra.sqlite"), &app, &dir);
        assert_eq!(root, new);
        assert_eq!(std::fs::read(new.join("temp.sqlite")).unwrap(), b"nova");
        assert_eq!(std::fs::read(old.join("temp.sqlite")).unwrap(), b"antiga");
        let _ = std::fs::remove_dir_all(dir);
    }
}
