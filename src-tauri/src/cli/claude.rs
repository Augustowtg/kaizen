use std::path::Path;

use serde_json::Value;

use super::adapter::{CliAdapter, RunOptions};
use super::event::AgentEvent;

/// Claude Code em modo headless (`claude -p --output-format stream-json`).
pub struct Claude;

impl CliAdapter for Claude {
    fn id(&self) -> &'static str {
        "claude"
    }

    fn label(&self) -> &'static str {
        "Claude Code"
    }

    fn binary(&self) -> &'static str {
        "claude"
    }

    fn permission_modes(&self) -> &'static [&'static str] {
        &["default", "acceptEdits", "plan", "bypassPermissions"]
    }

    fn default_permission_mode(&self) -> Option<&'static str> {
        Some("acceptEdits")
    }

    fn efforts(&self) -> &'static [&'static str] {
        &["low", "medium", "high", "xhigh", "max"]
    }

    /// Apelidos estáveis: sempre apontam para a versão mais recente de cada família.
    fn models(&self, _binary: &Path) -> Result<Vec<String>, String> {
        Ok(["fable", "opus", "sonnet", "haiku"].map(String::from).to_vec())
    }

    fn args(&self, opts: &RunOptions, resume: Option<&str>, _prompt: &str) -> Vec<String> {
        let mut a: Vec<String> = ["-p", "--output-format", "stream-json", "--verbose"]
            .map(String::from)
            .to_vec();
        if let Some(id) = resume {
            a.extend(["--resume".into(), id.into()]);
        }
        if let Some(m) = opts.permission_mode() {
            a.extend(["--permission-mode".into(), m.into()]);
        }
        if let Some(m) = opts.model() {
            a.extend(["--model".into(), m.into()]);
        }
        if let Some(e) = opts.effort() {
            a.extend(["--effort".into(), e.into()]);
        }
        a
    }

    fn parse_line(&self, line: &str) -> Vec<AgentEvent> {
        let line = line.trim();
        if line.is_empty() {
            return vec![];
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            // Saída fora do protocolo: mostra como texto mesmo.
            return vec![AgentEvent::Text { text: line.to_string() }];
        };
        parse_stream_json(&v)
    }
}

fn s(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(Value::as_str).map(str::to_string)
}

/// Protocolo `stream-json` do Claude Code (o agy usa o mesmo formato).
pub(super) fn parse_stream_json(v: &Value) -> Vec<AgentEvent> {
    match v.get("type").and_then(Value::as_str) {
        Some("system") if v.get("subtype").and_then(Value::as_str) == Some("init") => {
            match s(v, "session_id").or_else(|| s(v, "conversation_id")) {
                Some(session_id) => vec![AgentEvent::Session { session_id, model: s(v, "model") }],
                None => vec![],
            }
        }
        Some("assistant") => blocks(v)
            .iter()
            .filter_map(|b| match b.get("type").and_then(Value::as_str)? {
                "text" => Some(AgentEvent::Text { text: s(b, "text")? }),
                "thinking" => Some(AgentEvent::Thinking { text: s(b, "thinking")? }),
                "tool_use" => Some(AgentEvent::ToolUse {
                    id: s(b, "id").unwrap_or_default(),
                    name: s(b, "name").unwrap_or_default(),
                    input: b.get("input").cloned().unwrap_or(Value::Null),
                }),
                _ => None,
            })
            .collect(),
        Some("user") => blocks(v)
            .iter()
            .filter(|b| b.get("type").and_then(Value::as_str) == Some("tool_result"))
            .map(|b| AgentEvent::ToolResult {
                tool_use_id: s(b, "tool_use_id").unwrap_or_default(),
                content: result_text(b.get("content")),
                is_error: b.get("is_error").and_then(Value::as_bool).unwrap_or(false),
            })
            .collect(),
        Some("result") => vec![AgentEvent::Result {
            is_error: v.get("is_error").and_then(Value::as_bool).unwrap_or(false),
            duration_ms: v.get("duration_ms").and_then(Value::as_u64),
            cost_usd: v.get("total_cost_usd").and_then(Value::as_f64),
        }],
        _ => vec![],
    }
}

fn blocks(v: &Value) -> Vec<Value> {
    v.pointer("/message/content")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn result_text(c: Option<&Value>) -> String {
    match c {
        Some(Value::String(t)) => t.clone(),
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|i| i.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        Some(other) => other.to_string(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_stream() {
        let c = Claude;
        let init = c.parse_line(r#"{"type":"system","subtype":"init","session_id":"abc","model":"m"}"#);
        assert!(matches!(&init[..], [AgentEvent::Session { session_id, .. }] if session_id == "abc"));

        let a = c.parse_line(r#"{"type":"assistant","message":{"content":[{"type":"text","text":"oi"},{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"ls"}}]}}"#);
        assert_eq!(a.len(), 2);

        let u = c.parse_line(r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":[{"type":"text","text":"a.txt"}]}]}}"#);
        assert!(matches!(&u[..], [AgentEvent::ToolResult { content, .. }] if content == "a.txt"));

        let r = c.parse_line(r#"{"type":"result","subtype":"success","is_error":false,"duration_ms":10,"total_cost_usd":0.01}"#);
        assert!(matches!(&r[..], [AgentEvent::Result { is_error: false, .. }]));

        assert!(matches!(&c.parse_line("texto solto")[..], [AgentEvent::Text { .. }]));
    }
}
