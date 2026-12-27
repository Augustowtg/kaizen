use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Evento normalizado, independente de qual CLI gerou.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AgentEvent {
    /// Mensagem enviada pelo usuário.
    User { text: String },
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
    },
    Error { message: String },
    /// O processo terminou.
    Exit { code: Option<i32> },
}

impl AgentEvent {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::User { .. } => "user",
            Self::Session { .. } => "session",
            Self::Text { .. } => "text",
            Self::Thinking { .. } => "thinking",
            Self::ToolUse { .. } => "tool_use",
            Self::ToolResult { .. } => "tool_result",
            Self::Result { .. } => "result",
            Self::Error { .. } => "error",
            Self::Exit { .. } => "exit",
        }
    }
}
