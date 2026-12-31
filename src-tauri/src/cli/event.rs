use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Evento normalizado, independente de qual CLI gerou.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AgentEvent {
    /// Mensagem enviada pelo usuário.
    User { text: String },
    /// O Divisor começou a analisar o pedido.
    Splitter { model: Option<String> },
    /// A CLI abriu (ou retomou) uma sessão.
    Session {
        #[serde(rename = "sessionId")]
        session_id: String,
        model: Option<String>,
    },
    Text { text: String },
    Thinking { text: String },
    ToolUse { id: String, name: String, input: Value },
    ToolResult {
        #[serde(rename = "toolUseId")]
        tool_use_id: String,
        content: String,
        #[serde(rename = "isError")]
        is_error: bool,
    },
    /// Fim de um turno, com métricas quando a CLI informa.
    Result {
        #[serde(rename = "isError")]
        is_error: bool,
        #[serde(rename = "durationMs")]
        duration_ms: Option<u64>,
        #[serde(rename = "costUsd")]
        cost_usd: Option<f64>,
        /// Ações que o modo de permissão bloqueou neste turno (sem ninguém para aprovar).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        denied: Vec<Denial>,
    },
    Error { message: String },
    /// O agente registrou ou concluiu uma tarefa (protocolo `<terra-tarefa>`).
    Task {
        /// "created", "resumed", "completed" ou "error".
        action: String,
        key: String,
        name: String,
        /// Commit ligado, quando concluída num repositório git.
        commit: Option<String>,
        message: Option<String>,
    },
    /// O agente fez uma pergunta ao usuário (protocolo `<terra-pergunta>`).
    Question {
        #[serde(rename = "questionId")]
        question_id: String,
        /// "confirm" (aceitar ou não) ou "choice" (opções).
        mode: String,
        question: String,
        detail: Option<String>,
        #[serde(default)]
        options: Vec<QuestionOption>,
        /// Dá para marcar mais de uma opção.
        #[serde(default)]
        multiple: bool,
        /// Rótulo da opção com campo livre; `None` = sem campo livre.
        other: Option<String>,
    },
    /// A tarefa saiu desta execução e passou para a conversa do Sandbox (Assumir).
    Taken,
    /// O processo terminou.
    Exit { code: Option<i32> },
}

/// Uma opção de pergunta.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuestionOption {
    pub label: String,
    pub description: Option<String>,
    #[serde(default)]
    pub recommended: bool,
}

/// Uma ação negada pelo modo de permissão.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Denial {
    /// Ferramenta (ex.: "Bash").
    pub tool: String,
    /// O que ela ia fazer (o comando, o arquivo…), em uma linha.
    pub detail: String,
}

impl AgentEvent {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::User { .. } => "user",
            Self::Splitter { .. } => "splitter",
            Self::Session { .. } => "session",
            Self::Text { .. } => "text",
            Self::Thinking { .. } => "thinking",
            Self::ToolUse { .. } => "tool_use",
            Self::ToolResult { .. } => "tool_result",
            Self::Result { .. } => "result",
            Self::Error { .. } => "error",
            Self::Task { .. } => "task",
            Self::Question { .. } => "question",
            Self::Taken => "taken",
            Self::Exit { .. } => "exit",
        }
    }
}
