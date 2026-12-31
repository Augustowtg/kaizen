//! Atualização do app: o que instalar uma versão nova interromperia.
use serde::Serialize;

use crate::execution::runner::Runner;
use crate::terminal::Terminals;

#[derive(Serialize)]
pub struct Blockers {
    /// Execuções de agente (conversas e tarefas).
    pub agents: usize,
    /// Terminais com um programa rodando.
    pub terminals: usize,
}

/// O instalador encerra o Terra: a tela pergunta antes se houver algo rodando.
pub fn blockers(runner: &Runner, terminals: &Terminals) -> Blockers {
    Blockers { agents: runner.count(), terminals: terminals.busy_count() }
}
