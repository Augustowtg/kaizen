//! Config do chat Teams: provedor, modelo e se cada bot está ativo.
//!
//! Fica em `config.json` na pasta de dados `kaizen`. Outras chaves do
//! arquivo são mantidas; só a fatia `agent.teams` é lida e gravada.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::teams::{self, Bot};

/// Provedor e modelo de um bot; `None` é o do chat (no modelo, o padrão do
/// bot quando o provedor é o Claude).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TeamBot {
    pub provider: Option<String>,
    pub model: Option<String>,
    pub disabled: bool,
}

impl TeamBot {
    pub fn default_for(id: &str) -> Self {
        Self {
            disabled: teams::BOTS.iter().any(|b| b.id == id && b.off),
            ..Self::default()
        }
    }
}

/// A fatia da config que o chat Teams lê.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TeamsConfig {
    pub teams: BTreeMap<String, TeamBot>,
}

impl TeamsConfig {
    pub fn team_bot(&self, id: &str) -> TeamBot {
        self.teams
            .get(id)
            .cloned()
            .unwrap_or_else(|| TeamBot::default_for(id))
    }

    pub fn team_bot_off(&self, id: &str) -> bool {
        self.team_bot(id).disabled
    }

    pub fn bot_mut(&mut self, id: &str) -> &mut TeamBot {
        self.teams
            .entry(id.to_string())
            .or_insert_with(|| TeamBot::default_for(id))
    }

    /// Provedor e modelo que o bot usa, para o cabeçalho do chat.
    pub fn resolved(&self, bot: &Bot) -> (String, String) {
        let saved = self.team_bot(bot.id);
        let provider = saved
            .provider
            .clone()
            .unwrap_or_else(|| "Do chat".to_string());
        let claude = match saved.provider.as_deref() {
            Some(id) => id == "claude",
            None => true,
        };
        let model = saved.model.unwrap_or_else(|| {
            if claude {
                bot.model.unwrap_or("Padrão").to_string()
            } else {
                "Padrão".to_string()
            }
        });
        (provider_label(&provider), model)
    }

    pub fn load_file(path: &Path) -> Self {
        let Some(json) = fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        else {
            return Self::default();
        };
        let teams = json["agent"]["teams"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(id, _)| teams::BOTS.iter().any(|b| b.id == id.as_str()))
            .map(|(id, bot)| {
                let text = |key: &str| bot[key].as_str().map(str::to_string);
                (
                    id.clone(),
                    TeamBot {
                        provider: text("provider"),
                        model: text("model"),
                        disabled: bot["disabled"].as_bool().unwrap_or(false),
                    },
                )
            })
            .collect();
        Self { teams }
    }

    pub fn save_file(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let mut json = fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .unwrap_or_else(|| json!({}));
        if !json.is_object() {
            json = json!({});
        }
        if !json["agent"].is_object() {
            json["agent"] = json!({});
        }
        let mut teams = json["agent"]["teams"]
            .as_object()
            .cloned()
            .unwrap_or_default();
        teams.retain(|id, _| !crate::teams::BOTS.iter().any(|b| b.id == id));
        for (id, bot) in &self.teams {
            teams.insert(
                id.clone(),
                json!({
                    "provider": bot.provider,
                    "model": bot.model,
                    "disabled": bot.disabled,
                }),
            );
        }
        json["agent"]["teams"] = teams.into();
        let text = serde_json::to_string_pretty(&json).map_err(|e| e.to_string())?;
        fs::write(path, text).map_err(|e| e.to_string())
    }
}

fn provider_label(id: &str) -> String {
    if id == "Do chat" {
        return id.to_string();
    }
    terra_cli::providers_facade::list()
        .into_iter()
        .find(|p| p.id == id)
        .map(|p| p.label.to_string())
        .unwrap_or_else(|| id.to_string())
}

/// Pasta de dados da CLI: `%APPDATA%\kaizen` no Windows, senão
/// `$XDG_CONFIG_HOME/kaizen` ou `~/.config/kaizen`.
pub fn data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("KAIZEN_CONFIG_DIR") {
        return PathBuf::from(dir);
    }
    #[cfg(windows)]
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata).join("kaizen");
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        return PathBuf::from(xdg).join("kaizen");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".config").join("kaizen");
    }
    PathBuf::from("kaizen")
}

pub fn config_file() -> PathBuf {
    data_dir().join("config.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("kaizen-config-{}-{}", std::process::id(), name));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.join("config.json")
    }

    #[test]
    fn workspace_novo_comeca_com_o_time_padrao() {
        let config = TeamsConfig::default();
        let off: Vec<&str> = teams::BOTS
            .iter()
            .filter(|b| config.team_bot_off(b.id))
            .map(|b| b.id)
            .collect();
        assert_eq!(off, ["seguranca", "tester", "deployment"]);
    }

    #[test]
    fn grava_so_a_fatia_teams_e_mantem_o_resto() {
        let path = temp_file("slice");
        fs::write(
            &path,
            r#"{"agent":{"provider":"claude","model":"sonnet","teams":{}},"layout":{"sidebar":232}}"#,
        )
        .unwrap();
        let mut config = TeamsConfig::load_file(&path);
        {
            let bot = config.bot_mut("analista");
            bot.provider = Some("claude".into());
            bot.model = Some("opus".into());
            bot.disabled = true;
        }
        config.save_file(&path).unwrap();
        let json: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(json["agent"]["provider"], "claude");
        assert_eq!(json["agent"]["model"], "sonnet");
        assert_eq!(json["layout"]["sidebar"], 232);
        assert_eq!(json["agent"]["teams"]["analista"]["model"], "opus");
        assert_eq!(json["agent"]["teams"]["analista"]["disabled"], true);
        assert!(json["agent"].get("auto_answer_minutes").is_none());
        assert!(json["agent"]["teams"].get("aba-docs").is_none());
        let loaded = TeamsConfig::load_file(&path);
        assert_eq!(loaded.team_bot("analista").model.as_deref(), Some("opus"));
        assert!(loaded.team_bot_off("analista"));
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn entrada_salva_sem_disabled_fica_ativa() {
        let path = temp_file("disabled-missing");
        fs::write(
            &path,
            r#"{"agent":{"teams":{"seguranca":{"provider":"claude"}}}}"#,
        )
        .unwrap();
        let config = TeamsConfig::load_file(&path);
        assert!(!config.team_bot_off("seguranca"));
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn grava_os_bots_e_mantem_chave_que_nao_e_bot() {
        let path = temp_file("keep-docs");
        fs::write(
            &path,
            r#"{"agent":{"teams":{"aba-docs":{"disabled":true},"qa":{"disabled":false}}}}"#,
        )
        .unwrap();
        let mut config = TeamsConfig::load_file(&path);
        config.bot_mut("qa").disabled = true;
        config.save_file(&path).unwrap();
        let json: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(json["agent"]["teams"]["aba-docs"]["disabled"], true);
        assert_eq!(json["agent"]["teams"]["qa"]["disabled"], true);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn ignora_chave_que_nao_e_bot() {
        let path = temp_file("docs");
        fs::write(
            &path,
            r#"{"agent":{"teams":{"aba-docs":{"disabled":true},"qa":{"disabled":true}}}}"#,
        )
        .unwrap();
        let config = TeamsConfig::load_file(&path);
        assert!(config.team_bot_off("qa"));
        assert!(!config.teams.contains_key("aba-docs"));
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn bot_sem_modelo_salvo_usa_o_padrao_no_claude() {
        let config = TeamsConfig::default();
        for bot in &teams::BOTS {
            let (_, model) = config.resolved(bot);
            let expected = bot.model.unwrap_or("Padrão");
            assert_eq!(model, expected, "{}", bot.id);
        }
    }
}
