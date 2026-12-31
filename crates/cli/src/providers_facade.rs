//! Fachada dos provedores de CLI: o único caminho para criar ou escolher um adaptador.
//! A `kaizen` CLI e o restante do app passam por aqui, em vez de chamar `adapter::all` / `adapter::find`.
use std::path::PathBuf;

use super::adapter::{self, AgentInfo, CliAdapter};
use super::login_facade::{self, LoginStatus};

/// Provedor pronto para uso: o adaptador e o executável no PATH.
pub struct Provider {
    pub adapter: Box<dyn CliAdapter>,
    pub binary: PathBuf,
    pub login: LoginStatus,
}

/// Todos os adaptadores registrados.
pub fn all() -> Vec<Box<dyn CliAdapter>> {
    adapter::all()
}

/// Adaptador do provedor `id`. `None` = provedor desconhecido.
pub fn find(id: &str) -> Option<Box<dyn CliAdapter>> {
    adapter::find(id)
}

/// Metadados e instalação de um adaptador já escolhido.
pub fn info(a: &dyn CliAdapter) -> AgentInfo {
    adapter::info(a)
}

/// Lista de provedores para a interface e para a CLI.
pub fn list() -> Vec<AgentInfo> {
    all().iter().map(|a| info(a.as_ref())).collect()
}

/// Escolhe o adaptador. Falha se o id não existir.
pub fn select(id: &str) -> Result<Box<dyn CliAdapter>, String> {
    find(id).ok_or_else(|| format!("agente desconhecido: {id}"))
}

/// Cria o provedor: escolhe o adaptador, acha o executável e consulta o login pela fachada.
pub fn create(id: &str) -> Result<Provider, String> {
    let adapter = select(id)?;
    let binary = which::which(adapter.binary())
        .map_err(|_| format!("{} não encontrado no PATH ({})", adapter.label(), adapter.binary()))?;
    let login = login_facade::status(id)?;
    Ok(Provider { adapter, binary, login })
}

/// O adaptador e o executável, sem consultar o login (execução já em andamento).
pub fn resolve(id: &str) -> Result<(Box<dyn CliAdapter>, PathBuf), String> {
    let adapter = select(id)?;
    let binary = which::which(adapter.binary())
        .map_err(|_| format!("{} não encontrado no PATH ({})", adapter.label(), adapter.binary()))?;
    Ok((adapter, binary))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roteia_os_quatro_provedores() {
        let ids: Vec<&str> = all().iter().map(|a| a.id()).collect();
        assert_eq!(ids, ["claude", "opencode", "agy", "cursor"]);
        for id in ["claude", "opencode", "agy", "cursor"] {
            let a = find(id).unwrap_or_else(|| panic!("faltou {id}"));
            assert_eq!(a.id(), id);
            assert_eq!(select(id).unwrap().id(), id);
        }
        assert!(find("nada").is_none());
        assert!(select("nada").err().unwrap().contains("desconhecido"));
        assert!(create("nada").err().unwrap().contains("desconhecido"));
    }

    #[test]
    fn lista_os_provedores_registrados() {
        let listed: Vec<&str> = list().into_iter().map(|a| a.id).collect();
        assert_eq!(listed, ["claude", "opencode", "agy", "cursor"]);
    }
}
