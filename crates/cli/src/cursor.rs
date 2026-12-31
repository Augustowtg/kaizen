use std::path::Path;

use serde_json::Value;

use super::adapter::{CliAdapter, Model, RunOptions, YOLO};
use super::event::AgentEvent;
use super::process;

/// Cursor CLI (`agent`) em modo print. O prompt vai no argumento, como a documentação pede.
pub struct Cursor;

impl CliAdapter for Cursor {
    fn id(&self) -> &'static str {
        "cursor"
    }

    fn label(&self) -> &'static str {
        "Cursor"
    }

    fn binary(&self) -> &'static str {
        "agent"
    }

    fn permission_modes(&self) -> &'static [&'static str] {
        &["ask", "plan", "force", YOLO]
    }

    fn default_permission_mode(&self) -> Option<&'static str> {
        // Sem terminal, o modo print só aplica o que estiver na allowlist, a menos que venha `--force`.
        Some("force")
    }

    fn models(&self, binary: &Path) -> Result<Vec<Model>, String> {
        let out = process::capture(binary, &["models"])?;
        Ok(parse_models(&out))
    }

    /// A documentação mostra o prompt como argumento de `-p`, não pelo stdin.
    fn prompt_on_stdin(&self) -> bool {
        false
    }

    fn args(&self, opts: &RunOptions, resume: Option<&str>, prompt: &str) -> Vec<String> {
        let mut a: Vec<String> = ["-p", "--output-format", "stream-json", "--trust"].map(String::from).to_vec();
        if let Some(id) = resume {
            a.extend(["--resume".into(), id.into()]);
        }
        if opts.read_only {
            a.extend(["--mode".into(), "ask".into()]);
        } else {
            match opts.permission_mode() {
                Some(YOLO) | Some("force") => a.push("--force".into()),
                Some("plan") => a.extend(["--mode".into(), "plan".into()]),
                Some("ask") => a.extend(["--mode".into(), "ask".into()]),
                Some(_) | None => a.push("--force".into()),
            }
        }
        if let Some(m) = opts.model() {
            a.extend(["--model".into(), m.into()]);
        }
        a.push(prompt.into());
        a
    }

    fn parse_line(&self, line: &str) -> Vec<AgentEvent> {
        let line = line.trim();
        if line.is_empty() {
            return vec![];
        }
        match serde_json::from_str::<Value>(line) {
            Ok(v) => parse_stream_json(&v),
            Err(_) => vec![AgentEvent::Text { text: line.to_string() }],
        }
    }
}

fn parse_models(out: &str) -> Vec<Model> {
    out.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.ends_with(':') && !l.ends_with("..."))
        .filter_map(|l| l.split_whitespace().next())
        .filter(|id| *id != "Available" && *id != "Models" && *id != "model")
        .map(Model::new)
        .collect()
}

fn s(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(Value::as_str).map(str::to_string)
}

fn blocks(v: &Value) -> Vec<Value> {
    v.pointer("/message/content").and_then(Value::as_array).cloned().unwrap_or_default()
}

/// `stream-json` do Cursor: `system`/`init`, `assistant`, `tool_call` e `result`.
/// Também aceita blocos `tool_use`/`tool_result` no formato de mensagem, quando a CLI os emite.
fn parse_stream_json(v: &Value) -> Vec<AgentEvent> {
    match v.get("type").and_then(Value::as_str) {
        Some("system") if v.get("subtype").and_then(Value::as_str) == Some("init") => {
            match s(v, "session_id") {
                Some(session_id) => vec![AgentEvent::Session { session_id, model: s(v, "model") }],
                None => vec![],
            }
        }
        Some("assistant") => blocks(v)
            .iter()
            .filter_map(|b| match b.get("type").and_then(Value::as_str)? {
                "text" => s(b, "text").filter(|t| !t.is_empty()).map(|text| AgentEvent::Text { text }),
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
                content: b.get("content").map(|c| c.to_string()).unwrap_or_default(),
                is_error: b.get("is_error").and_then(Value::as_bool).unwrap_or(false),
            })
            .collect(),
        Some("tool_call") => parse_tool_call(v),
        Some("result") => vec![AgentEvent::Result {
            is_error: v.get("is_error").and_then(Value::as_bool).unwrap_or(false)
                || v.get("subtype").and_then(Value::as_str) == Some("error"),
            duration_ms: v.get("duration_ms").and_then(Value::as_u64),
            cost_usd: None,
            denied: vec![],
        }],
        _ => vec![],
    }
}

fn parse_tool_call(v: &Value) -> Vec<AgentEvent> {
    let id = s(v, "call_id").unwrap_or_default();
    let subtype = v.get("subtype").and_then(Value::as_str).unwrap_or("");
    let call = v.get("tool_call").cloned().unwrap_or(Value::Null);
    let (name, payload) = tool_parts(&call);
    match subtype {
        "started" => vec![AgentEvent::ToolUse { id, name, input: payload }],
        "completed" => {
            let is_error = payload.get("error").is_some()
                || payload.pointer("/success").is_none() && payload.get("failure").is_some();
            let content = payload
                .pointer("/success/content")
                .or_else(|| payload.get("success"))
                .or_else(|| payload.get("error"))
                .map(|c| match c {
                    Value::String(t) => t.clone(),
                    other => other.to_string(),
                })
                .unwrap_or_default();
            vec![AgentEvent::ToolResult { tool_use_id: id, content, is_error }]
        }
        _ => vec![],
    }
}

fn tool_parts(call: &Value) -> (String, Value) {
    let Some(obj) = call.as_object() else {
        return (String::new(), Value::Null);
    };
    if let Some(func) = obj.get("function") {
        let name = func.get("name").and_then(Value::as_str).unwrap_or("function").to_string();
        let input = func.get("arguments").cloned().or_else(|| func.get("args").cloned()).unwrap_or(Value::Null);
        return (name, input);
    }
    let Some((key, body)) = obj.iter().next() else {
        return (String::new(), Value::Null);
    };
    let name = key.strip_suffix("ToolCall").unwrap_or(key).to_string();
    let payload = body.get("args").cloned().or_else(|| body.get("result").cloned()).unwrap_or_else(|| body.clone());
    (name, payload)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monta_a_linha_de_comando_documentada() {
        let args = Cursor.args(&RunOptions::default(), None, "oi");
        assert_eq!(args[..4], ["-p", "--output-format", "stream-json", "--trust"]);
        assert!(args.contains(&"--force".into()));
        assert_eq!(args.last().map(String::as_str), Some("oi"));

        let resume = Cursor.args(&RunOptions { model: Some("gpt-5".into()), ..Default::default() }, Some("chat-1"), "segue");
        assert!(resume.contains(&"--resume".into()) && resume.contains(&"chat-1".into()));
        assert!(resume.contains(&"--model".into()) && resume.contains(&"gpt-5".into()));

        let plan = Cursor.args(&RunOptions { permission_mode: Some("plan".into()), ..Default::default() }, None, "x");
        assert!(plan.windows(2).any(|w| w == ["--mode", "plan"]));
        assert!(!plan.contains(&"--force".into()));

        let yolo = Cursor.args(&RunOptions { permission_mode: Some(YOLO.into()), ..Default::default() }, None, "x");
        assert!(yolo.contains(&"--force".into()));

        let read = Cursor.args(&RunOptions { read_only: true, permission_mode: Some(YOLO.into()), ..Default::default() }, None, "x");
        assert!(read.windows(2).any(|w| w == ["--mode", "ask"]));
        assert!(!read.contains(&"--force".into()));
    }

    #[test]
    fn le_o_stream_json_documentado() {
        let init = Cursor.parse_line(r#"{"type":"system","subtype":"init","session_id":"s1","model":"gpt-5"}"#);
        assert!(matches!(&init[0], AgentEvent::Session { session_id, model } if session_id == "s1" && model.as_deref() == Some("gpt-5")));

        let text = Cursor.parse_line(r#"{"type":"assistant","message":{"content":[{"type":"text","text":"olá"}]}}"#);
        assert!(matches!(&text[0], AgentEvent::Text { text } if text == "olá"));

        let start = Cursor.parse_line(r#"{"type":"tool_call","subtype":"started","call_id":"c1","tool_call":{"readToolCall":{"args":{"path":"a.rs"}}}}"#);
        assert!(matches!(&start[0], AgentEvent::ToolUse { id, name, .. } if id == "c1" && name == "read"));

        let done = Cursor.parse_line(r#"{"type":"tool_call","subtype":"completed","call_id":"c1","tool_call":{"readToolCall":{"result":{"success":{"content":"fn main(){}"}}}}}"#);
        assert!(matches!(&done[0], AgentEvent::ToolResult { tool_use_id, content, is_error } if tool_use_id == "c1" && content.contains("fn main") && !is_error));

        let end = Cursor.parse_line(r#"{"type":"result","subtype":"success","is_error":false,"duration_ms":12,"session_id":"s1"}"#);
        assert!(matches!(&end[0], AgentEvent::Result { is_error, duration_ms, .. } if !is_error && *duration_ms == Some(12)));
    }

    #[test]
    fn le_a_lista_de_modelos() {
        let models = parse_models("Available models:\ngpt-5\nsonnet-4.5  Sonnet\n");
        let ids: Vec<_> = models.into_iter().map(|m| m.id).collect();
        assert_eq!(ids, ["gpt-5", "sonnet-4.5"]);
    }
}
