use std::path::Path;

use serde_json::Value;

use super::adapter::{CliAdapter, Model, RunOptions, YOLO};
use super::event::{AgentEvent, Denial};
use super::process;
use super::usage::{Tokens, Window};

/// Apelidos estáveis, usados quando a CLI não informa a lista (versão antiga).
const ALIASES: [&str; 4] = ["fable", "opus", "sonnet", "haiku"];

/// Pedido de `initialize` do protocolo stream-json: a resposta traz os modelos da conta.
/// Não manda prompt, então não gasta tokens nem cria sessão.
const INITIALIZE: &str = r#"{"type":"control_request","request_id":"terra-models","request":{"subtype":"initialize"}}"#;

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
        // O modo "default" saiu da CLI. Em modo headless não há quem aprove: o que pediria
        // permissão é negado. No "auto" um classificador aprova as ações seguras.
        &["auto", "acceptEdits", "plan", "bypassPermissions", YOLO]
    }

    fn default_permission_mode(&self) -> Option<&'static str> {
        Some("auto")
    }

    fn efforts(&self) -> &'static [&'static str] {
        &["low", "medium", "high", "xhigh", "max"]
    }

    /// Todas as versões que a CLI oferece, perguntadas a ela.
    fn models(&self, binary: &Path) -> Result<Vec<Model>, String> {
        let args = ["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose"];
        // O modo seguro evita rodar hooks, plugins e MCPs do usuário só para listar modelos.
        let envs = [("CLAUDE_CODE_SAFE_MODE", "1")];
        let out = process::capture_with_input(binary, &args, &envs, &format!("{INITIALIZE}\n"))?;
        let models = parse_models(&out);
        Ok(if models.is_empty() { ALIASES.map(Model::new).to_vec() } else { models })
    }

    fn args(&self, opts: &RunOptions, resume: Option<&str>, _prompt: &str) -> Vec<String> {
        let mut a: Vec<String> = ["-p", "--output-format", "stream-json", "--verbose"]
            .map(String::from)
            .to_vec();
        // Sem terminal, a ferramenta de perguntas não tem quem responda: as perguntas vêm pelo `<terra-pergunta>`.
        a.extend(["--disallowedTools".into(), "AskUserQuestion".into()]);
        if opts.subagent_text {
            a.push("--forward-subagent-text".into());
        }
        if let Some(id) = resume {
            a.extend(["--resume".into(), id.into()]);
        }
        if opts.read_only {
            // Sem as outras ferramentas, nem MCP: não há como alterar o projeto.
            a.extend(["--tools", "Read,Glob,Grep", "--strict-mcp-config"].map(String::from));
        }
        match opts.permission_mode() {
            _ if opts.read_only => {}
            Some(YOLO) => a.push("--dangerously-skip-permissions".into()),
            Some(m) => a.extend(["--permission-mode".into(), m.into()]),
            None => {}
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

    fn tokens_of(&self, line: &str) -> Option<Tokens> {
        result_tokens(line)
    }

    /// O mesmo pedido de controle do `/usage`: não manda prompt, então não gasta tokens.
    fn quota(&self, binary: &Path) -> Result<Vec<Window>, String> {
        let args = ["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose"];
        let envs = [("CLAUDE_CODE_SAFE_MODE", "1")];
        let out = process::capture_with_input(binary, &args, &envs, &format!("{GET_USAGE}\n"))?;
        parse_quota(&out).ok_or_else(|| "o Claude Code não respondeu à consulta de uso (atualize a CLI)".into())
    }

    fn parent_of(&self, line: &str) -> Option<String> {
        // Quase toda linha é do agente principal: só lê o JSON quando há o que procurar.
        if !line.contains("parent_tool_use_id") {
            return None;
        }
        s(&serde_json::from_str(line.trim()).ok()?, "parent_tool_use_id")
    }
}

const GET_USAGE: &str = r#"{"type":"control_request","request_id":"terra-usage","request":{"subtype":"get_usage"}}"#;

/// Janelas de cota que o Claude tem: campo, rótulo e duração em minutos.
const WINDOWS: [(&str, &str, u32); 2] = [("five_hour", "5 horas", 300), ("seven_day", "7 dias", 10_080)];

/// `None` = não veio resposta. Vazio = a conta não tem limite por janela (ex.: chave de API).
fn parse_quota(out: &str) -> Option<Vec<Window>> {
    let res = out
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok())
        .find(|v| v.get("type").and_then(Value::as_str) == Some("control_response"))?;
    let data = res.pointer("/response/response")?;
    let windows: Vec<Window> = WINDOWS
            .iter()
            .filter_map(|(key, label, minutes)| {
                let w = data.get("rate_limits")?.get(key)?;
                let used = w.get("utilization")?.as_f64()?;
                Some(Window {
                    label: (*label).into(),
                    minutes: *minutes,
                    remaining: (100.0 - used).clamp(0.0, 100.0),
                    resets_at: s(w, "resets_at"),
                })
            })
            .collect();
    // A conta tem limites, mas não vieram: é falha, e não pode apagar a cota salva.
    let limited = data.get("rate_limits_available").and_then(Value::as_bool).unwrap_or(false);
    (!windows.is_empty() || !limited).then_some(windows)
}

/// Tokens do turno que o `result` fecha, com os subagentes. Ao retomar uma conversa, `modelUsage`
/// acumula os turnos anteriores; `model_usage_since_last_result` é só o que é novo.
pub(super) fn result_tokens(line: &str) -> Option<Tokens> {
    if !line.contains("\"result\"") {
        return None;
    }
    let v: Value = serde_json::from_str(line.trim()).ok()?;
    if v.get("type").and_then(Value::as_str) != Some("result") {
        return None;
    }
    let n = |v: &Value, k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0);
    if let Some(models) = v.get("model_usage_since_last_result").and_then(Value::as_object) {
        return Some(models.values().fold(Tokens::default(), |t, m| Tokens {
            input: t.input + n(m, "inputTokens"),
            output: t.output + n(m, "outputTokens"),
        }));
    }
    let u = v.get("usage")?;
    Some(Tokens { input: n(u, "input_tokens"), output: n(u, "output_tokens") })
}

/// Modelos da resposta do `initialize`. O "default" fica de fora: a interface já tem "Default da CLI".
fn parse_models(out: &str) -> Vec<Model> {
    let list = out
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok())
        .filter(|v| v.get("type").and_then(Value::as_str) == Some("control_response"))
        .find_map(|v| v.pointer("/response/response/models").and_then(Value::as_array).cloned())
        .unwrap_or_default();
    // Só dá para dizer que um modelo não tem esforço se a CLI informa isso para algum.
    let reports_effort = list.iter().any(|m| m.get("supportedEffortLevels").is_some());
    list.iter()
        .filter_map(|m| {
            let id = s(m, "value").filter(|id| id != "default")?;
            let efforts = reports_effort.then(|| {
                let levels = m.get("supportedEffortLevels").and_then(Value::as_array);
                levels.into_iter().flatten().filter_map(Value::as_str).map(String::from).collect()
            });
            let resolved = s(m, "resolvedModel").filter(|r| *r != id);
            Some(Model { id, name: s(m, "displayName"), resolved, efforts })
        })
        .collect()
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
                // Modelos novos não devolvem o texto do raciocínio: bloco vazio não vira evento.
                "thinking" => s(b, "thinking")
                    .filter(|t| !t.trim().is_empty())
                    .map(|text| AgentEvent::Thinking { text }),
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
            denied: denials(v),
        }],
        _ => vec![],
    }
}

/// `permission_denials` do resultado: o que o modo de permissão bloqueou.
fn denials(v: &Value) -> Vec<Denial> {
    let Some(list) = v.get("permission_denials").and_then(Value::as_array) else { return vec![] };
    list.iter()
        .map(|d| {
            let input = d.get("tool_input");
            let detail = ["command", "file_path", "path", "url", "pattern"]
                .iter()
                .find_map(|k| input.and_then(|i| i.get(*k)).and_then(Value::as_str))
                .map(str::to_string)
                .or_else(|| input.map(|i| i.to_string()))
                .unwrap_or_default();
            Denial { tool: s(d, "tool_name").unwrap_or_default(), detail: detail.lines().next().unwrap_or("").chars().take(200).collect() }
        })
        .collect()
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
    fn tokens_do_turno_sem_cache() {
        let line = r#"{"type":"result","usage":{"input_tokens":2,"output_tokens":6},"model_usage_since_last_result":{"a":{"inputTokens":2,"outputTokens":6,"cacheReadInputTokens":900},"b":{"inputTokens":1,"outputTokens":1,"cacheCreationInputTokens":50}}}"#;
        assert_eq!(result_tokens(line), Some(Tokens { input: 3, output: 7 }));
        let old = r#"{"type":"result","usage":{"input_tokens":2,"output_tokens":6,"cache_read_input_tokens":900}}"#;
        assert_eq!(result_tokens(old), Some(Tokens { input: 2, output: 6 }));
        assert_eq!(result_tokens(r#"{"type":"assistant","message":{"content":"result"}}"#), None);
    }

    #[test]
    fn le_as_janelas_de_cota() {
        let out = r#"{"type":"control_response","response":{"response":{"rate_limits":{"five_hour":{"utilization":50,"resets_at":"2026-12-30T04:50:00+00:00"},"seven_day":{"utilization":5,"resets_at":null},"seven_day_opus":null}}}}"#;
        let q = parse_quota(out).unwrap();
        assert_eq!(q.iter().map(|w| (w.minutes, w.remaining)).collect::<Vec<_>>(), [(300, 50.0), (10_080, 95.0)]);
        assert_eq!(parse_quota(r#"{"type":"control_response","response":{"response":{}}}"#), Some(vec![]));
        let failed = r#"{"type":"control_response","response":{"response":{"rate_limits_available":true,"rate_limits":null}}}"#;
        assert_eq!(parse_quota(failed), None);
        assert_eq!(parse_quota("erro"), None);
    }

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

    #[test]
    fn le_acoes_negadas_e_ignora_raciocinio_vazio() {
        let c = Claude;
        let r = c.parse_line(r#"{"type":"result","is_error":false,"permission_denials":[{"tool_name":"Bash","tool_use_id":"t","tool_input":{"command":"godot.exe --path jogo\nsegunda","description":"x"}}]}"#);
        assert!(matches!(&r[..], [AgentEvent::Result { denied, .. }]
            if denied == &vec![Denial { tool: "Bash".into(), detail: "godot.exe --path jogo".into() }]));
        let t = c.parse_line(r#"{"type":"assistant","message":{"content":[{"type":"thinking","thinking":""}]}}"#);
        assert!(t.is_empty());
    }

    #[test]
    fn le_varias_versoes_do_mesmo_modelo() {
        assert!(parse_models("texto solto").is_empty());

        let out = r#"{"type":"system","subtype":"hook_started"}
{"type":"control_response","response":{"subtype":"success","response":{"models":[{"value":"default","displayName":"Default"},{"value":"opus","resolvedModel":"claude-opus-5-5","displayName":"Opus 5.5","supportedEffortLevels":["low","high"]},{"value":"claude-opus-5-6","resolvedModel":"claude-opus-5-6","displayName":"Opus 5.6","supportedEffortLevels":["low"]},{"value":"claude-haiku-4-5","displayName":"Haiku 4.5"}]}}}"#;
        let m = parse_models(out);
        assert_eq!(m.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["opus", "claude-opus-5-6", "claude-haiku-4-5"]);
        assert_eq!(m[0].resolved.as_deref(), Some("claude-opus-5-5"));
        assert_eq!(m[0].efforts, Some(vec!["low".into(), "high".into()]));
        assert_eq!(m[1].name.as_deref(), Some("Opus 5.6"));
        assert_eq!(m[1].resolved, None);
        assert_eq!(m[2].efforts, Some(vec![]));
    }

    /// Usa a CLI instalada: `cargo test -- --ignored lista_da_cli_real`.
    #[test]
    #[ignore]
    fn lista_da_cli_real() {
        let m = Claude.models(&which::which("claude").unwrap()).unwrap();
        println!("{m:#?}");
        assert!(m.len() > ALIASES.len());
    }

    #[test]
    fn separa_o_que_e_de_subagente() {
        let c = Claude;
        assert_eq!(c.parent_of(r#"{"type":"assistant","parent_tool_use_id":"toolu_1","message":{}}"#).as_deref(), Some("toolu_1"));
        assert_eq!(c.parent_of(r#"{"type":"assistant","parent_tool_use_id":null,"message":{}}"#), None);
        assert_eq!(c.parent_of("texto solto"), None);
        let flag = "--forward-subagent-text".to_string();
        assert!(!c.args(&RunOptions::default(), None, "").contains(&flag));
        assert!(c.args(&RunOptions { subagent_text: true, ..Default::default() }, None, "").contains(&flag));
    }

    #[test]
    fn padrao_e_auto() {
        assert_eq!(Claude.default_permission_mode(), Some("auto"));
        assert!(!Claude.permission_modes().contains(&"default"));
    }
}
