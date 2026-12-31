//! Protocolo de tarefas na execução: o agente escreve blocos, o Terra grava no to-do.
//! As regras mandadas ao agente ficam no pacote `agente`.
use terra_agente::tasks::ListedTodo;

use crate::todo::Todo;

pub use terra_agente::tasks::{extract, instructions as rules, TaskAction, TRAILER};

fn listed(open: &[Todo]) -> Vec<ListedTodo> {
    open.iter()
        .map(|t| ListedTodo {
            key: t.key.clone(),
            name: t.name.clone(),
            description: t.description.clone(),
            status: t.status.clone(),
        })
        .collect()
}

/// Regras de tarefas mandadas junto de cada mensagem.
pub fn instructions(session_number: i64, open: &[Todo], is_git: bool, lookup: Option<&str>) -> String {
    rules(session_number, &listed(open), is_git, lookup)
}
