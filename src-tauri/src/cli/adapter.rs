use serde::{Deserialize, Serialize};

use super::claude::Claude;
use super::event::AgentEvent;

/// Opções de uma execução, vindas do input do usuário.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunOptions {
    pub permission_mode: Option<String>,
    pub model: Option<String>,
}

/// Contrato que cada CLI implementa para o Terra conseguir conversar com ela.
pub trait CliAdapter: Send + Sync {
    fn id(&self) -> &'static str;
    fn label(&self) -> &'static str;
    /// Nome do executável procurado no PATH.
    fn binary(&self) -> &'static str;
    /// Argumentos da linha de comando. O prompt vai pelo stdin.
    fn args(&self, opts: &RunOptions, resume: Option<&str>) -> Vec<String>;
    /// Converte uma linha do stdout em zero ou mais eventos.
    fn parse_line(&self, line: &str) -> Vec<AgentEvent>;
    fn permission_modes(&self) -> &'static [&'static str] {
        &[]
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub installed: bool,
    pub binary_path: Option<String>,
    pub permission_modes: &'static [&'static str],
}

pub fn all() -> Vec<Box<dyn CliAdapter>> {
    vec![Box::new(Claude)]
}

pub fn find(id: &str) -> Option<Box<dyn CliAdapter>> {
    all().into_iter().find(|a| a.id() == id)
}

pub fn info(a: &dyn CliAdapter) -> AgentInfo {
    let path = which::which(a.binary()).ok();
    AgentInfo {
        id: a.id(),
        label: a.label(),
        installed: path.is_some(),
        binary_path: path.map(|p| p.to_string_lossy().to_string()),
        permission_modes: a.permission_modes(),
    }
}
