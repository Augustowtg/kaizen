use std::path::Path;

use serde_json::Value;

use super::adapter::{CliAdapter, RunOptions};
use super::event::AgentEvent;
use super::process;

/// OpenCode em modo não interativo (`opencode run --format json`).
pub struct OpenCode;

impl CliAdapter for OpenCode {
    fn id(&self) -> &'static str {
        "opencode"
    }

    fn label(&self) -> &'static str {
        "OpenCode"
    }

    fn binary(&self) -> &'static str {
        "opencode"
    }

    fn permission_modes(&self) -> &'static [&'static str] {
        &["default", "auto"]
    }

    fn default_permission_mode(&self) -> Option<&'static str> {
        Some("default")
    }

    /// Vira a "variante" do modelo: `provedor/modelo#high`.
    fn efforts(&self) -> &'static [&'static str] {
        &["low", "medium", "high", "max"]
    }

    fn models(&self, binary: &Path) -> Result<Vec<String>, String> {
        let out = process::capture(binary, &["models"])?;
        Ok(out
            .lines()
            .map(str::trim)
            .filter(|l| l.contains('/') && !l.contains(' '))
            .map(String::from)
            .collect())
    }

    fn args(&self, opts: &RunOptions, resume: Option<&str>, _prompt: &str) -> Vec<String> {
        let mut a: Vec<String> = ["run", "--format", "json"].map(String::from).to_vec();
        if let Some(id) = resume {
            a.extend(["--session".into(), id.into()]);
        }
        if let Some(m) = opts.model() {
            let model = match opts.effort() {
                Some(e) if !m.contains('#') => format!("{m}#{e}"),
                _ => m.to_string(),
            };
            a.extend(["--model".into(), model]);
        }
        if opts.permission_mode() == Some("auto") {
            a.push("--auto".into());
        }
        a
    }

    fn parse_line(&self, line: &str) -> Vec<AgentEvent> {
        let line = line.trim();
        if line.is_empty() {
            return vec![];
        }
        match serde_json::from_str::<Value>(line) {
            Ok(v) => parse(&v),
            Err(_) => vec![AgentEvent::Text { text: line.to_string() }],
        }
    }
}

fn str_at(v: &Value, ptr: &str) -> Option<String> {
    v.pointer(ptr).and_then(Value::as_str).map(str::to_string)
}

fn parse(v: &Value) -> Vec<AgentEvent> {
    match v.get("type").and_then(Value::as_str) {
        // O runner ignora sessões repetidas; aqui basta repassar.
        Some("step_start") => str_at(v, "/sessionID")
            .map(|session_id| vec![AgentEvent::Session { session_id, model: None }])
            .unwrap_or_default(),
        Some("text") => str_at(v, "/part/text")
            .filter(|t| !t.trim().is_empty())
            .map(|text| vec![AgentEvent::Text { text }])
            .unwrap_or_default(),
        Some("reasoning") => str_at(v, "/part/text")
            .filter(|t| !t.trim().is_empty())
            .map(|text| vec![AgentEvent::Thinking { text }])
            .unwrap_or_default(),
        Some("tool_use") => {
            let id = str_at(v, "/part/id").or_else(|| str_at(v, "/part/callID")).unwrap_or_default();
            let mut out = vec![AgentEvent::ToolUse {
                id: id.clone(),
                name: str_at(v, "/part/tool").unwrap_or_default(),
                input: v.pointer("/part/state/input").cloned().unwrap_or(Value::Null),
            }];
            match v.pointer("/part/state/status").and_then(Value::as_str) {
                Some("completed") => out.push(AgentEvent::ToolResult {
                    tool_use_id: id,
                    content: str_at(v, "/part/state/output").unwrap_or_default(),
                    is_error: false,
                }),
                Some("error") => out.push(AgentEvent::ToolResult {
                    tool_use_id: id,
                    content: str_at(v, "/part/state/error").unwrap_or_default(),
                    is_error: true,
                }),
                _ => {}
            }
            out
        }
        Some("step_finish") if str_at(v, "/part/reason").as_deref() != Some("tool-calls") => {
            vec![AgentEvent::Result {
                is_error: str_at(v, "/part/reason").as_deref() == Some("error"),
                duration_ms: None,
                cost_usd: v.pointer("/part/cost").and_then(Value::as_f64),
            }]
        }
        Some("error") => vec![AgentEvent::Error {
            message: str_at(v, "/error/data/message")
                .or_else(|| str_at(v, "/error/message"))
                .or_else(|| str_at(v, "/error/name"))
                .unwrap_or_else(|| v.to_string()),
        }],
        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_run_json() {
        let c = OpenCode;
        let s = c.parse_line(r#"{"type":"step_start","sessionID":"ses_1","part":{"type":"step-start"}}"#);
        assert!(matches!(&s[..], [AgentEvent::Session { session_id, .. }] if session_id == "ses_1"));

        let t = c.parse_line(r#"{"type":"tool_use","sessionID":"ses_1","part":{"id":"p1","type":"tool","tool":"shell","state":{"status":"completed","input":{"command":"ls"},"output":"a.txt"}}}"#);
        assert!(matches!(&t[..], [AgentEvent::ToolUse { .. }, AgentEvent::ToolResult { content, .. }] if content == "a.txt"));

        let x = c.parse_line(r#"{"type":"text","part":{"type":"text","text":"ok"}}"#);
        assert!(matches!(&x[..], [AgentEvent::Text { text }] if text == "ok"));

        assert!(c.parse_line(r#"{"type":"step_finish","part":{"reason":"tool-calls","cost":0}}"#).is_empty());
        let r = c.parse_line(r#"{"type":"step_finish","part":{"reason":"stop","cost":0.5}}"#);
        assert!(matches!(&r[..], [AgentEvent::Result { cost_usd: Some(_), .. }]));
    }

    #[test]
    fn model_gets_effort_variant() {
        let opts = RunOptions { model: Some("openai/gpt-5".into()), effort: Some("high".into()), ..Default::default() };
        let a = OpenCode.args(&opts, None, "");
        assert!(a.windows(2).any(|w| w[0] == "--model" && w[1] == "openai/gpt-5#high"));
    }
}
