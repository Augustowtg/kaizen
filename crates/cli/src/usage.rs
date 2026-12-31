use serde::{Deserialize, Serialize};

/// Tokens de uma resposta da CLI, sem os de cache.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Tokens {
    pub input: u64,
    pub output: u64,
}

impl Tokens {
    pub fn total(&self) -> u64 {
        self.input + self.output
    }
}

/// Uma janela de cota (5 horas, semana…).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Window {
    pub label: String,
    /// Duração da janela: ordena da menor para a maior.
    pub minutes: u32,
    /// Quanto falta da cota, de 0 a 100.
    pub remaining: f64,
    /// Quando renova (ISO 8601).
    pub resets_at: Option<String>,
}
