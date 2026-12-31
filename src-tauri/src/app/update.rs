//! Atualização do app: o que instalar uma versão nova interromperia.

use serde::Serialize;
use tauri::State;

use crate::app::terminal::Terminals;
use crate::cli::runner::Runner;

#[derive(Serialize)]
pub struct Blockers {
    /// Execuções de agente (conversas e tarefas).
    agents: usize,
    /// Terminais com um programa rodando.
    terminals: usize,
}

/// O instalador encerra o Terra: a tela pergunta antes se houver algo rodando.
#[tauri::command]
pub fn update_blockers(runner: State<Runner>, terminals: State<Terminals>) -> Blockers {
    Blockers { agents: runner.count(), terminals: terminals.busy_count() }
}
