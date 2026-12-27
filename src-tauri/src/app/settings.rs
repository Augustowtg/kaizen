use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::shared::error::AppResult;

const KEY: &str = "settings";

/// Configurações do Terra, gravadas como um JSON só na tabela `settings`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Provedor usado ao abrir o input (ex.: "claude").
    pub default_provider: Option<String>,
    /// Modelo padrão desse provedor. Vazio = o padrão da própria CLI.
    pub default_model: Option<String>,
    pub providers: BTreeMap<String, ProviderSettings>,
    /// Larguras dos painéis arrastáveis, em px.
    pub layout: Layout,
}

/// `None` = usa o tamanho padrão da interface.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Layout {
    pub sidebar_width: Option<u32>,
    pub todo_width: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProviderSettings {
    /// Esforço escolhido para cada modelo (modelo → nível).
    pub effort: BTreeMap<String, String>,
    /// Modelos digitados à mão (quando a CLI não lista os dela).
    pub custom_models: Vec<String>,
}

pub fn get(conn: &Connection) -> AppResult<Settings> {
    let raw: Option<String> = conn
        .query_row("SELECT value FROM settings WHERE key = ?1", [KEY], |r| r.get(0))
        .optional()?;
    Ok(raw
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default())
}

pub fn save(conn: &Connection, s: &Settings) -> AppResult<Settings> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![KEY, serde_json::to_string(s)?],
    )?;
    Ok(s.clone())
}
