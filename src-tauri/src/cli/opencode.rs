use std::path::Path;
use std::thread;
use std::time::Duration;

use serde_json::Value;

use super::adapter::{CliAdapter, Model, RunOptions, YOLO};
use super::event::AgentEvent;
use super::process;
use super::usage::Tokens;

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
        &["default", "auto", YOLO]
    }

    fn default_permission_mode(&self) -> Option<&'static str> {
        Some("default")
    }

    /// Vira a "variante" do modelo: `provedor/modelo#high`.
    fn efforts(&self) -> &'static [&'static str] {
        &["low", "medium", "high", "max"]
    }

    fn models(&self, binary: &Path) -> Result<Vec<Model>, String> {
        retry(Duration::from_secs(2), || {
            let out = process::output(binary, &["models"]).map_err(ListError::fatal)?;
            read_models(
                out.status.success(),
                &String::from_utf8_lossy(&out.stdout),
                &String::from_utf8_lossy(&out.stderr),
            )
        })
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
        // O OpenCode não tem um modo mais aberto que o `--auto`; o YoLo usa ele.
        if opts.read_only {
            // O agente "plan" da própria CLI não edita arquivos.
            a.extend(["--agent".into(), "plan".into()]);
        } else if matches!(opts.permission_mode(), Some("auto") | Some(YOLO)) {
            a.push("--auto".into());
        }
        a
    }

    /// Cada passo informa os próprios tokens, inclusive os que só chamam ferramentas.
    fn tokens_of(&self, line: &str) -> Option<Tokens> {
        if !line.contains("step_finish") {
            return None;
        }
        let v: Value = serde_json::from_str(line.trim()).ok()?;
        if v.get("type").and_then(Value::as_str) != Some("step_finish") {
            return None;
        }
        let n = |ptr: &str| v.pointer(ptr).and_then(Value::as_u64).unwrap_or(0);
        Some(Tokens {
            input: n("/part/tokens/input"),
            output: n("/part/tokens/output") + n("/part/tokens/reasoning"),
        })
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

/// Tentativas de `opencode models` enquanto o serviço dele ainda está subindo.
const ATTEMPTS: u32 = 3;

#[derive(Debug)]
struct ListError {
    message: String,
    /// Vale tentar de novo: o serviço ainda não terminou de carregar.
    transient: bool,
}

impl ListError {
    fn fatal(message: String) -> Self {
        Self { message, transient: false }
    }
}

fn retry(
    wait: Duration,
    mut list: impl FnMut() -> Result<Vec<Model>, ListError>,
) -> Result<Vec<Model>, String> {
    let mut attempt = 1;
    loop {
        match list() {
            Err(e) if e.transient && attempt < ATTEMPTS => thread::sleep(wait),
            result => return result.map_err(|e| e.message),
        }
        attempt += 1;
    }
}

/// Lê o `opencode models`: um `provedor/modelo` por linha. A lista vale se o comando
/// terminou bem, mesmo com avisos no stderr (um plugin ou provedor com "Error").
fn read_models(success: bool, stdout: &str, stderr: &str) -> Result<Vec<Model>, ListError> {
    let (stdout, stderr) = (strip_ansi(stdout), strip_ansi(stderr));
    let models: Vec<Model> = stdout
        .lines()
        .map(str::trim)
        .filter(|l| l.contains('/') && !l.contains(char::is_whitespace))
        .map(Model::new)
        .collect();
    if success && !models.is_empty() {
        return Ok(models);
    }

    let all = format!("{stderr}\n{stdout}");
    // O OpenCode pode mandar várias linhas "Error:"; o motivo costuma vir na última.
    let errors: Vec<&str> = all
        .lines()
        .filter_map(|l| l.trim().strip_prefix("Error:"))
        .map(str::trim)
        .collect();
    let message = if !errors.is_empty() {
        errors.join(" ")
    } else if !stderr.trim().is_empty() {
        stderr.trim().to_string()
    } else if success {
        "`opencode models` não listou nenhum modelo; confira os provedores no OpenCode".to_string()
    } else {
        "`opencode models` falhou sem mensagem".to_string()
    };
    let transient = all.contains("did not finish activating") || all.contains("ServiceUnavailable");
    Err(ListError { message, transient })
}

/// Tira as cores do terminal (`ESC [ … letra`).
fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
        } else if chars.next() == Some('[') {
            chars.by_ref().find(|c| c.is_ascii_alphabetic());
        }
    }
    out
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
                denied: vec![],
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

    fn ids(models: Vec<Model>) -> Vec<String> {
        models.into_iter().map(|m| m.id).collect()
    }

    #[test]
    fn le_a_lista_de_modelos() {
        let out = "lmstudio/qwen/qwen3-4b\r\n\u{1b}[32mopencode/big-pickle\u{1b}[0m\r\nAvailable models:\r\n\r\n";
        let m = read_models(true, out, "").unwrap();
        assert_eq!(ids(m), ["lmstudio/qwen/qwen3-4b", "opencode/big-pickle"]);
    }

    #[test]
    fn aviso_com_error_nao_derruba_a_lista() {
        let m = read_models(true, "opencode/a\n", "Error: plugin x falhou\n").unwrap();
        assert_eq!(ids(m), ["opencode/a"]);
    }

    /// A falha vista no log do OpenCode: serviço recém-subido responde 503 depois de 10s.
    #[test]
    fn servico_carregando_tenta_de_novo() {
        let stderr = "Error: ServiceUnavailableError: Location plugins did not finish activating\n";
        let mut calls = 0;
        let m = retry(Duration::ZERO, || {
            calls += 1;
            if calls == 1 {
                read_models(false, "", stderr)
            } else {
                read_models(true, "opencode/a\n", "")
            }
        })
        .unwrap();
        assert_eq!((calls, ids(m)), (2, vec!["opencode/a".to_string()]));

        let mut calls = 0;
        let e = retry(Duration::ZERO, || {
            calls += 1;
            read_models(false, "", stderr)
        })
        .unwrap_err();
        assert_eq!(calls, ATTEMPTS);
        assert!(e.contains("did not finish activating"));
    }

    #[test]
    fn falha_definitiva_mostra_o_motivo_sem_repetir() {
        let stderr = "Error: Server process exited with code 1\nError: port 1 is already in use\n    at x\n";
        let e = read_models(false, "", stderr).unwrap_err();
        assert!(!e.transient);
        assert!(e.message.contains("already in use"));
        assert!(read_models(true, "", "").unwrap_err().message.contains("nenhum modelo"));
        assert!(read_models(false, "", "").unwrap_err().message.contains("sem mensagem"));
    }

    /// Precisa do OpenCode instalado: `cargo test lista_real -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn lista_real() {
        let m = crate::cli::models::list("opencode").unwrap();
        println!("{} modelos: {:?}", m.len(), ids(m));
    }

    #[test]
    fn model_gets_effort_variant() {
        let opts = RunOptions { model: Some("openai/gpt-5".into()), effort: Some("high".into()), ..Default::default() };
        let a = OpenCode.args(&opts, None, "");
        assert!(a.windows(2).any(|w| w[0] == "--model" && w[1] == "openai/gpt-5#high"));
    }
}
