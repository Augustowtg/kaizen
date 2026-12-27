use std::path::Path;

use serde::{Deserialize, Serialize};

use super::agy::Agy;
use super::claude::Claude;
use super::event::AgentEvent;
use super::opencode::OpenCode;

/// Opções de uma execução, vindas do input do usuário.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunOptions {
    pub permission_mode: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
}

impl RunOptions {
    pub fn model(&self) -> Option<&str> {
        self.model.as_deref().filter(|s| !s.is_empty())
    }
    pub fn effort(&self) -> Option<&str> {
        self.effort.as_deref().filter(|s| !s.is_empty())
    }
    pub fn permission_mode(&self) -> Option<&str> {
        self.permission_mode.as_deref().filter(|s| !s.is_empty())
    }
}

/// Contrato que cada CLI implementa para o Terra conseguir conversar com ela.
pub trait CliAdapter: Send + Sync {
    fn id(&self) -> &'static str;
    fn label(&self) -> &'static str;
    /// Nome do executável procurado no PATH.
    fn binary(&self) -> &'static str;
    /// Argumentos da linha de comando.
    fn args(&self, opts: &RunOptions, resume: Option<&str>, prompt: &str) -> Vec<String>;
    /// `true`: o prompt vai pelo stdin. `false`: já está em `args`.
    fn prompt_on_stdin(&self) -> bool {
        true
    }
    /// Converte uma linha do stdout em zero ou mais eventos.
    fn parse_line(&self, line: &str) -> Vec<AgentEvent>;
    fn permission_modes(&self) -> &'static [&'static str] {
        &[]
    }
    fn default_permission_mode(&self) -> Option<&'static str> {
        None
    }
    /// Níveis de esforço aceitos. Vazio = a CLI não tem esse ajuste.
    fn efforts(&self) -> &'static [&'static str] {
        &[]
    }
    /// Modelos disponíveis. Pode consultar a própria CLI.
    fn models(&self, _binary: &Path) -> Result<Vec<String>, String> {
        Ok(vec![])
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
    pub default_permission_mode: Option<&'static str>,
    pub efforts: &'static [&'static str],
}

pub fn all() -> Vec<Box<dyn CliAdapter>> {
    vec![Box::new(Claude), Box::new(OpenCode), Box::new(Agy)]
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
        default_permission_mode: a.default_permission_mode(),
        efforts: a.efforts(),
    }
}
