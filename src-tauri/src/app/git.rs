//! Git do workspace, só leitura: o Terra não faz commit, só confere e liga o commit à tarefa.
use std::path::Path;
use std::process::Stdio;

use crate::cli::process;

/// Linha que liga um commit à tarefa: `Terra-Tarefa: <chave>`.
pub const TRAILER: &str = "Terra-Tarefa";

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let bin = which::which("git").ok()?;
    let out = process::command(&bin)
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// A pasta está dentro de um repositório git?
pub fn is_repo(dir: &Path) -> bool {
    git(dir, &["rev-parse", "--is-inside-work-tree"]).as_deref() == Some("true")
}

/// Hash completo de um commit que existe, a partir do hash (curto ou completo) informado.
pub fn resolve_commit(dir: &Path, hash: &str) -> Option<String> {
    let hash = hash.trim();
    // Só hexadecimal: o valor vem do agente e vai como argumento do git.
    if hash.len() < 4 || hash.len() > 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    git(dir, &["rev-parse", "--verify", "--quiet", &format!("{hash}^{{commit}}")]).filter(|h| !h.is_empty())
}

/// Commit mais recente com a linha `Terra-Tarefa: <chave>` (exata) na mensagem.
pub fn find_by_trailer(dir: &Path, key: &str) -> Option<String> {
    // A chave já vem normalizada (a-z, 0-9 e hífen), então é segura dentro da regex.
    if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return None;
    }
    let pattern = format!("^{TRAILER}: {key}$");
    let out = git(dir, &["log", "-1", "--format=%H", &format!("--grep={pattern}")])?;
    out.lines().next().map(str::to_string).filter(|h| !h.is_empty())
}

/// Commit da tarefa: o informado pelo agente (se existir) ou o achado pela linha `Terra-Tarefa`.
pub fn commit_for(dir: &Path, reported: Option<&str>, key: &str) -> Option<String> {
    reported.and_then(|h| resolve_commit(dir, h)).or_else(|| find_by_trailer(dir, key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acha_o_commit_pela_linha_da_tarefa() {
        let dir = std::env::temp_dir().join(format!("terra-git-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let run = |args: &[&str]| assert!(git(&dir, args).is_some(), "git {args:?}");
        run(&["init", "-q"]);
        assert!(is_repo(&dir));
        std::fs::write(dir.join("a.txt"), "a").unwrap();
        run(&["add", "a.txt"]);
        run(&[
            "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false",
            "commit", "-q", "-m", "Login\n\n- botão\n\nTerra-Tarefa: login",
        ]);
        let head = git(&dir, &["rev-parse", "HEAD"]).unwrap();
        // Uma chave que começa igual não pode ser confundida.
        std::fs::write(dir.join("b.txt"), "b").unwrap();
        run(&["add", "b.txt"]);
        run(&[
            "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false",
            "commit", "-q", "-m", "Outra\n\nTerra-Tarefa: login-google",
        ]);
        let other = git(&dir, &["rev-parse", "HEAD"]).unwrap();
        assert_eq!(find_by_trailer(&dir, "login-google").as_deref(), Some(other.as_str()));
        assert_eq!(find_by_trailer(&dir, "login").as_deref(), Some(head.as_str()));
        assert_eq!(find_by_trailer(&dir, "outra"), None);
        assert_eq!(resolve_commit(&dir, &head[..7]).as_deref(), Some(head.as_str()));
        assert_eq!(resolve_commit(&dir, "zzzz"), None);
        assert_eq!(resolve_commit(&dir, "--all"), None);
        assert_eq!(commit_for(&dir, Some("deadbeef"), "login").as_deref(), Some(head.as_str()));
        assert_eq!(find_by_trailer(&dir, "x.*"), None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
