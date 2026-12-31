//! Fachada da consulta de modelos: o único caminho até a lista de qualquer provedor.
//! Acha o executável, chama o `CliAdapter`, limita o tempo, normaliza a lista e garante
//! que toda falha tenha um motivo. Um provedor novo só precisa do adaptador e do registro.
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use super::adapter::{self, CliAdapter, Model};

/// Teto da consulta: cobre uma CLI que sobe um serviço na primeira chamada.
const TIMEOUT: Duration = Duration::from_secs(90);

/// Modelos do provedor `agent`. Bloqueia: chame fora da thread da interface.
pub fn list(agent: &str) -> Result<Vec<Model>, String> {
    let a = adapter::find(agent).ok_or_else(|| format!("agente desconhecido: {agent}"))?;
    let bin = which::which(a.binary()).map_err(|_| format!("{} não encontrado no PATH", a.label()))?;
    query(a, bin, TIMEOUT)
}

fn query(a: Box<dyn CliAdapter>, binary: PathBuf, timeout: Duration) -> Result<Vec<Model>, String> {
    let label = a.label();
    let (tx, rx) = mpsc::channel();
    // Uma CLI travada fica na thread dela; a interface recebe o motivo.
    thread::spawn(move || {
        let _ = tx.send(a.models(&binary));
    });
    match rx.recv_timeout(timeout) {
        Ok(Ok(models)) => Ok(normalize(models)),
        Ok(Err(e)) if e.trim().is_empty() => Err(format!("{label} falhou ao listar os modelos sem explicar o motivo")),
        Ok(Err(e)) => Err(format!("{label}: {}", e.trim())),
        Err(mpsc::RecvTimeoutError::Timeout) => {
            Err(format!("{label} não respondeu em {}s ao listar os modelos", timeout.as_secs()))
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => Err(format!("{label}: erro interno ao listar os modelos")),
    }
}

/// Sem ids vazios nem repetidos, na ordem em que a CLI listou.
fn normalize(models: Vec<Model>) -> Vec<Model> {
    let mut seen = HashSet::new();
    models.into_iter().filter(|m| !m.id.is_empty() && seen.insert(m.id.clone())).collect()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::cli::adapter::RunOptions;
    use crate::cli::event::AgentEvent;

    struct Fake(Result<Vec<&'static str>, &'static str>, Duration);

    impl CliAdapter for Fake {
        fn id(&self) -> &'static str {
            "fake"
        }
        fn label(&self) -> &'static str {
            "Fake"
        }
        fn binary(&self) -> &'static str {
            "fake"
        }
        fn args(&self, _: &RunOptions, _: Option<&str>, _: &str) -> Vec<String> {
            vec![]
        }
        fn parse_line(&self, _: &str) -> Vec<AgentEvent> {
            vec![]
        }
        fn models(&self, _: &Path) -> Result<Vec<Model>, String> {
            thread::sleep(self.1);
            self.0.clone().map(|ids| ids.into_iter().map(Model::new).collect()).map_err(String::from)
        }
    }

    fn run(result: Result<Vec<&'static str>, &'static str>, delay: u64) -> Result<Vec<Model>, String> {
        query(Box::new(Fake(result, Duration::from_millis(delay))), PathBuf::new(), Duration::from_millis(200))
    }

    #[test]
    fn normaliza_a_lista() {
        let ids: Vec<String> = run(Ok(vec!["a", "", "b", "a"]), 0).unwrap().into_iter().map(|m| m.id).collect();
        assert_eq!(ids, ["a", "b"]);
    }

    #[test]
    fn toda_falha_tem_motivo() {
        assert_eq!(run(Err("sem login"), 0).unwrap_err(), "Fake: sem login");
        assert!(run(Err("  "), 0).unwrap_err().contains("sem explicar"));
        assert!(run(Ok(vec![]), 2_000).unwrap_err().contains("não respondeu"));
        assert!(list("nada").unwrap_err().contains("desconhecido"));
    }
}
