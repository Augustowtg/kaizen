use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use terra_base::error::AppResult;

const KEY: &str = "settings";

/// Configurações do Terra, gravadas como um JSON só na tabela `settings`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Provedor usado ao abrir o input (ex.: "claude").
    pub default_provider: Option<String>,
    /// Modelo Default desse provedor. Vazio = o Default da própria CLI.
    pub default_model: Option<String>,
    pub providers: BTreeMap<String, ProviderSettings>,
    /// Larguras dos painéis arrastáveis, em px.
    pub layout: Layout,
    /// Time de agentes (Config → Time).
    pub team: Team,
    /// Instruções mandadas junto de cada mensagem do input. `None` = padrão (ligado).
    pub agent_prompt: Option<AgentPrompt>,
    /// Divisor: separa cada pedido em tarefas antes do agente (Config → Agente → Time).
    pub splitter: Splitter,
    /// Teto de memória do agente e dos programas que ele abre, em MB.
    /// `None` = automático (metade da RAM), `0` = sem limite.
    pub memory_limit_mb: Option<u64>,
    /// Quantas tasks o executor roda ao mesmo tempo em cada workspace. `None` = uma.
    pub max_tasks: Option<u32>,
    /// Bots da aba Teams: provedor, modelo e se cada um está ativo.
    pub teams: BTreeMap<String, TeamsBot>,
    /// Barra de contexto embaixo do chat (Config → Contexto).
    pub context: ContextSettings,
    /// Barra de consumo da sessão e o consumo geral (Config → Consumo).
    pub usage: UsageDisplay,
}

/// Contexto da sessão: a barra embaixo do chat, como no terraforme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ContextSettings {
    pub visible: bool,
    pub auto_compact: bool,
    pub limit: Option<u64>,
    pub compact_at: u8,
}

impl Default for ContextSettings {
    fn default() -> Self {
        Self { visible: false, auto_compact: false, limit: Some(200_000), compact_at: 75 }
    }
}

/// Consumo: a barra da sessão no chat e o total ao lado de Sair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UsageDisplay {
    pub visible: bool,
    pub total_visible: bool,
}

impl Default for UsageDisplay {
    fn default() -> Self {
        Self { visible: false, total_visible: true }
    }
}

/// Escolha de um bot da aba Teams. Campo vazio = o padrão do input.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TeamsBot {
    pub provider: Option<String>,
    pub model: Option<String>,
    /// `None` = o padrão do bot (Segurança, Tester e Deployment começam desligados).
    pub disabled: Option<bool>,
}

/// Máximo de tasks simultâneas que dá para configurar.
const MAX_TASKS_LIMIT: u32 = 10;

impl Settings {
    /// Tarefas simultâneas do executor, sempre entre 1 e o limite.
    pub fn parallel_tasks(&self) -> usize {
        self.max_tasks.unwrap_or(1).clamp(1, MAX_TASKS_LIMIT) as usize
    }
}

/// Escolhas do Divisor. Quem resolve os padrões é o frontend, ao mandar o pedido.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Splitter {
    /// `false` = o pedido vai direto para o agente, que divide ele mesmo.
    pub enabled: bool,
    /// `None` = o provedor e o modelo padrão do input.
    pub provider: Option<String>,
    pub model: Option<String>,
    /// `None` = o prompt padrão do Divisor.
    pub prompt: Option<String>,
}

impl Default for Splitter {
    fn default() -> Self {
        Self { enabled: true, provider: None, model: None, prompt: None }
    }
}

/// Prompt "Melhorar o pedido antes de executar" (Config → Agente → Time).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AgentPrompt {
    pub enabled: bool,
    /// `None` = o prompt padrão do Terra.
    pub text: Option<String>,
}

impl Default for AgentPrompt {
    fn default() -> Self {
        Self { enabled: true, text: None }
    }
}

/// Time de agentes: os Default do Terra (orquestrador, analista…) e os criados pelo usuário.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Team {
    /// `false` = time desativado: a mensagem vai direto para o agente geral, sem melhorar nem dividir.
    pub enabled: bool,
    /// Provedor usado pelos agentes que não escolheram um ("claude", "opencode", "agy", "terra").
    pub default_provider: Option<String>,
    /// Modelo usado pelos agentes que não escolheram um. `None` = o padrão da CLI.
    pub default_model: Option<String>,
    /// Agentes customizados e as alterações feitas nos Default. Os Default sem alteração não ficam aqui.
    pub agents: Vec<TeamAgent>,
    /// Ordem das etapas depois do Orquestrador (ids dos agentes). `None` = a ordem Default.
    pub flow: Option<Vec<String>>,
}

impl Default for Team {
    fn default() -> Self {
        Self { enabled: true, default_provider: None, default_model: None, agents: vec![], flow: None }
    }
}

/// Máximo Default de instâncias de um agente com spawn ligado.
pub const DEFAULT_MAX_INSTANCES: u32 = 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TeamAgent {
    pub id: String,
    /// `true` = agente Default do Terra (não pode ser excluído; nome e função são fixos).
    pub builtin: bool,
    /// `false` = desativado: fica fora do time, na seção Desativados.
    pub enabled: bool,
    pub name: String,
    /// Função do agente, em uma linha.
    pub description: String,
    /// `None` = o prompt Default do agente (só nos Default).
    pub prompt: Option<String>,
    /// `None` = o provedor Default do time.
    pub provider: Option<String>,
    /// `None` = o modelo Default do time.
    pub model: Option<String>,
    /// `true` = o Orquestrador pode spawnar várias instâncias deste agente em paralelo.
    /// `false` = uma instância só.
    pub spawn: bool,
    /// Máximo de instâncias ao mesmo tempo quando `spawn`.
    pub max_instances: u32,
}

impl Default for TeamAgent {
    fn default() -> Self {
        Self {
            id: String::new(),
            builtin: false,
            enabled: true,
            name: String::new(),
            description: String::new(),
            prompt: None,
            provider: None,
            model: None,
            spawn: false,
            max_instances: DEFAULT_MAX_INSTANCES,
        }
    }
}

/// `None` = usa o tamanho padrão da interface.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Layout {
    pub sidebar_width: Option<u32>,
    pub todo_width: Option<u32>,
    /// Altura do terminal do modo código.
    pub terminal_height: Option<u32>,
    /// Sidebar da esquerda recolhida (só os ícones).
    pub sidebar_collapsed: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProviderSettings {
    /// Esforço escolhido para cada modelo (modelo → nível).
    pub effort: BTreeMap<String, String>,
    /// Modelos digitados à mão (quando a CLI não lista os dela).
    pub custom_models: Vec<String>,
    /// Modo de permissão usado ao rodar o agente. `None` = o padrão do provedor.
    pub permission_mode: Option<String>,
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

/// O usuário desligou o Executar sozinho neste workspace. Fica fora do JSON, que o frontend regrava inteiro.
fn auto_run_off_key(workspace_id: i64) -> String {
    format!("auto-run-off:{workspace_id}")
}

/// O Executar sozinho liga ao abrir o workspace.
pub fn auto_run(conn: &Connection, workspace_id: i64) -> AppResult<bool> {
    let sql = "SELECT NOT EXISTS (SELECT 1 FROM settings WHERE key = ?1)";
    Ok(conn.query_row(sql, [auto_run_off_key(workspace_id)], |r| r.get(0))?)
}

pub fn set_auto_run(conn: &Connection, workspace_id: i64, on: bool) -> AppResult<()> {
    let sql = if on {
        "DELETE FROM settings WHERE key = ?1"
    } else {
        "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, 'true')"
    };
    conn.execute(sql, [auto_run_off_key(workspace_id)])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executar_sozinho_liga_por_padrao_e_guarda_a_escolha() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL)").unwrap();
        assert!(auto_run(&conn, 1).unwrap());
        set_auto_run(&conn, 1, false).unwrap();
        assert!(!auto_run(&conn, 1).unwrap());
        assert!(auto_run(&conn, 2).unwrap());
        set_auto_run(&conn, 1, true).unwrap();
        assert!(auto_run(&conn, 1).unwrap());
    }

    #[test]
    fn time_e_divisor_antigos_continuam_ligados() {
        let s: Settings = serde_json::from_str(r#"{"team":{"agents":[]},"splitter":{}}"#).unwrap();
        assert!(s.team.enabled && s.splitter.enabled);
        assert!(Settings::default().team.enabled);
        let off: Settings = serde_json::from_str(r#"{"team":{"enabled":false}}"#).unwrap();
        assert!(!off.team.enabled);
    }

    #[test]
    fn configuracao_antiga_sem_time_ainda_carrega() {
        let s: Settings = serde_json::from_str(r#"{"defaultProvider":"claude","layout":{}}"#).unwrap();
        assert!(s.team.agents.is_empty());
        assert_eq!(s.team.default_provider, None);
    }

    #[test]
    fn divisor_vai_e_volta_igual() {
        let raw = r#"{"splitter":{"provider":"opencode","model":"a/b","prompt":"divida"}}"#;
        let s: Settings = serde_json::from_str(raw).unwrap();
        let back = serde_json::to_value(&s).unwrap();
        assert_eq!(back["splitter"], serde_json::json!({"enabled": true, "provider": "opencode", "model": "a/b", "prompt": "divida"}));
        let old: Settings = serde_json::from_str("{}").unwrap();
        assert!(old.splitter.provider.is_none() && old.splitter.prompt.is_none());
    }

    #[test]
    fn tasks_simultaneas_ficam_no_limite() {
        let n = |max_tasks| Settings { max_tasks, ..Settings::default() }.parallel_tasks();
        assert_eq!((n(None), n(Some(0)), n(Some(4)), n(Some(99))), (1, 1, 4, 10));
    }

    #[test]
    fn time_vai_e_volta_igual() {
        let raw = r#"{"team":{"defaultProvider":"opencode","defaultModel":"a/b","agents":[
            {"id":"tester","builtin":true,"prompt":"teste tudo","provider":"agy"},
            {"id":"custom-1","name":"Revisor","description":"revisa PR","prompt":"revise"}]}}"#;
        let s: Settings = serde_json::from_str(raw).unwrap();
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.team.default_provider.as_deref(), Some("opencode"));
        assert_eq!(back.team.agents.len(), 2);
        assert_eq!(back.team.agents[0].provider.as_deref(), Some("agy"));
        assert_eq!(back.team.agents[1].model, None);
        assert!(!back.team.agents[1].builtin);
        // Sem o campo, o agente continua ativo.
        assert!(back.team.agents[0].enabled);
        // Sem fluxo e spawn salvos: ordem Default e uma instância por agente.
        assert_eq!(back.team.flow, None);
        assert!(!back.team.agents[0].spawn);
        assert_eq!(back.team.agents[0].max_instances, 3);
    }
}
