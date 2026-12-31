use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

/// `Command` já configurado para não abrir janela de console no Windows.
pub fn command(binary: &Path) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(binary);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Roda a CLI com `input` no stdin e devolve o stdout. O stdin é fechado em seguida.
pub fn capture_with_input(binary: &Path, args: &[&str], envs: &[(&str, &str)], input: &str) -> Result<String, String> {
    let mut child = command(binary)
        .args(args)
        .envs(envs.iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        // Se a CLI já saiu, o erro aparece na falta de resposta.
        let _ = stdin.write_all(input.as_bytes());
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

/// Roda a CLI sem stdin e devolve código de saída, stdout e stderr.
pub fn output(binary: &Path, args: &[&str]) -> Result<Output, String> {
    command(binary).args(args).stdin(Stdio::null()).output().map_err(|e| e.to_string())
}

/// Roda a CLI e devolve o stdout. Em falha, devolve a mensagem de erro dela.
pub fn capture(binary: &Path, args: &[&str]) -> Result<String, String> {
    let out = output(binary, args)?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    let error_line = stdout
        .lines()
        .chain(stderr.lines())
        .find(|l| l.trim_start().starts_with("Error"));
    match error_line {
        Some(l) => Err(l.trim().trim_start_matches("Error:").trim().to_string()),
        None if !out.status.success() => Err(stderr.trim().to_string()),
        None => Ok(stdout),
    }
}
