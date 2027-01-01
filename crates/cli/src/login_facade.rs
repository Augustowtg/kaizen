//! Fachada de login: o único caminho para ler o estado de autenticação de cada CLI.
//! Não abre OAuth próprio: só chama o status que a CLI do provedor já expõe.
use std::path::Path;
use std::process::Output;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use super::process;
use super::providers_facade;

const TIMEOUT: Duration = Duration::from_secs(20);

/// Estado de login de um provedor.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginStatus {
    pub provider: String,
    pub installed: bool,
    /// `None` = a CLI não informou.
    pub logged_in: Option<bool>,
    pub detail: String,
}

/// Login de todos os provedores registrados.
pub fn all() -> Vec<LoginStatus> {
    providers_facade::all().iter().map(|a| status(a.id()).unwrap_or_else(|e| missing(a.id(), e))).collect()
}

/// Comando da CLI que abre o login da conta, sem argumentos do Kaizen.
pub fn login_command(id: &str) -> Result<Vec<&'static str>, String> {
    match id {
        "claude" => Ok(vec!["auth", "login"]),
        "opencode" => Ok(vec!["auth", "login"]),
        "agy" => Ok(vec!["login"]),
        "cursor" => Ok(vec!["login"]),
        other => Err(format!("provedor desconhecido: {other}")),
    }
}

/// Login do provedor `id`.
pub fn status(id: &str) -> Result<LoginStatus, String> {
    let adapter = providers_facade::select(id)?;
    let Ok(binary) = which::which(adapter.binary()) else {
        return Ok(LoginStatus {
            provider: id.into(),
            installed: false,
            logged_in: Some(false),
            detail: format!("{} não encontrado no PATH", adapter.label()),
        });
    };
    query(id, adapter.label(), &binary)
}

fn missing(id: &str, detail: String) -> LoginStatus {
    LoginStatus { provider: id.into(), installed: false, logged_in: None, detail }
}

fn query(id: &str, label: &str, binary: &Path) -> Result<LoginStatus, String> {
    let id_owned = id.to_string();
    let label_owned = label.to_string();
    let binary = binary.to_path_buf();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(read_status(&id_owned, &binary));
    });
    match rx.recv_timeout(TIMEOUT) {
        Ok(Ok(status)) => Ok(status),
        Ok(Err(e)) if e.trim().is_empty() => Ok(LoginStatus {
            provider: id.into(),
            installed: true,
            logged_in: None,
            detail: format!("{label} falhou ao ler o login sem explicar o motivo"),
        }),
        Ok(Err(e)) => Ok(LoginStatus {
            provider: id.into(),
            installed: true,
            logged_in: None,
            detail: format!("{label}: {}", e.trim()),
        }),
        Err(mpsc::RecvTimeoutError::Timeout) => Ok(LoginStatus {
            provider: id.into(),
            installed: true,
            logged_in: None,
            detail: format!("{label_owned} não respondeu em {}s ao consultar o login", TIMEOUT.as_secs()),
        }),
        Err(mpsc::RecvTimeoutError::Disconnected) => Err(format!("{label}: erro interno ao consultar o login")),
    }
}

fn read_status(id: &str, binary: &Path) -> Result<LoginStatus, String> {
    match id {
        "claude" => {
            let out = process::output(binary, &["auth", "status", "--json"])?;
            Ok(parse_claude(&combined(&out)))
        }
        "opencode" => {
            let out = process::output(binary, &["auth", "list"])?;
            Ok(parse_opencode(&combined(&out), out.status.success()))
        }
        "agy" => {
            let out = process::output(binary, &["login", "--status"])?;
            Ok(parse_agy(&combined(&out), out.status.success()))
        }
        "cursor" => {
            let out = process::output(binary, &["status", "--format", "json"])?;
            Ok(parse_cursor(&combined(&out)))
        }
        other => Err(format!("provedor sem consulta de login: {other}")),
    }
}

fn combined(out: &Output) -> String {
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    format!("{stdout}\n{stderr}")
}

fn parse_claude(out: &str) -> LoginStatus {
    let json = out.lines().find_map(|l| serde_json::from_str::<Value>(l.trim()).ok());
    match json.as_ref().and_then(|v| v.get("loggedIn").and_then(Value::as_bool)) {
        Some(true) => status_of("claude", true, "autenticado"),
        Some(false) => status_of("claude", false, "sem login"),
        None => LoginStatus {
            provider: "claude".into(),
            installed: true,
            logged_in: None,
            detail: "o Claude Code não informou o login".into(),
        },
    }
}

fn parse_opencode(out: &str, success: bool) -> LoginStatus {
    let text = out.to_lowercase();
    if text.contains("no authenticated integrations") || text.contains("not logged") {
        return status_of("opencode", false, "sem login");
    }
    if success && !out.trim().is_empty() {
        status_of("opencode", true, "autenticado")
    } else if !success {
        status_of("opencode", false, "sem login")
    } else {
        LoginStatus {
            provider: "opencode".into(),
            installed: true,
            logged_in: None,
            detail: "o OpenCode não informou o login".into(),
        }
    }
}

fn parse_agy(out: &str, success: bool) -> LoginStatus {
    let text = out.to_lowercase();
    if success && text.contains("signed in") {
        status_of("agy", true, "autenticado")
    } else if !success || text.contains("not signed") || text.contains("not logged") {
        status_of("agy", false, "sem login")
    } else {
        LoginStatus {
            provider: "agy".into(),
            installed: true,
            logged_in: None,
            detail: "o Antigravity não informou o login".into(),
        }
    }
}

fn parse_cursor(out: &str) -> LoginStatus {
    let json = out.lines().find_map(|l| serde_json::from_str::<Value>(l.trim()).ok()).or_else(|| {
        let trimmed = out.trim();
        serde_json::from_str::<Value>(trimmed).ok()
    });
    if let Some(v) = json {
        if let Some(ok) = v.get("isAuthenticated").and_then(Value::as_bool) {
            return status_of("cursor", ok, if ok { "autenticado" } else { "sem login" });
        }
    }
    let text = out.to_lowercase();
    if text.contains("not logged in") || text.contains("unauthenticated") {
        status_of("cursor", false, "sem login")
    } else if text.contains("logged in") {
        status_of("cursor", true, "autenticado")
    } else {
        LoginStatus {
            provider: "cursor".into(),
            installed: true,
            logged_in: None,
            detail: "o Cursor não informou o login".into(),
        }
    }
}

fn status_of(provider: &str, logged_in: bool, detail: &str) -> LoginStatus {
    LoginStatus {
        provider: provider.into(),
        installed: true,
        logged_in: Some(logged_in),
        detail: detail.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_o_status_que_cada_cli_ja_expoe() {
        assert_eq!(parse_claude(r#"{"loggedIn":true,"authMethod":"claude.ai"}"#).logged_in, Some(true));
        assert_eq!(parse_claude(r#"{"loggedIn":false}"#).logged_in, Some(false));
        assert_eq!(parse_claude("sem json").logged_in, None);

        assert_eq!(parse_opencode("No authenticated integrations\n", true).logged_in, Some(false));
        assert_eq!(parse_opencode("anthropic  api\n", true).logged_in, Some(true));

        assert_eq!(parse_agy("Signed in as user (Google OAuth).\n", true).logged_in, Some(true));
        assert_eq!(parse_agy("Not signed in\n", false).logged_in, Some(false));

        assert_eq!(
            parse_cursor(r#"{"status":"unauthenticated","isAuthenticated":false}"#).logged_in,
            Some(false)
        );
        assert_eq!(parse_cursor("Not logged in\n").logged_in, Some(false));
        assert_eq!(parse_cursor(r#"{"isAuthenticated":true}"#).logged_in, Some(true));
    }

    #[test]
    fn provedor_desconhecido_falha() {
        assert!(status("nada").unwrap_err().contains("desconhecido"));
    }

    #[test]
    fn comando_de_login_de_cada_provedor() {
        assert_eq!(login_command("claude").unwrap(), ["auth", "login"]);
        assert_eq!(login_command("agy").unwrap(), ["login"]);
        assert_eq!(login_command("cursor").unwrap(), ["login"]);
        assert!(login_command("nada").unwrap_err().contains("desconhecido"));
    }
}
