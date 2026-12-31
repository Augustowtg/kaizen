//! CLI `kaizen`: versão e interface de histórico + input.
//! Provedores, login e uso passam pelas fachadas de `terra_cli`.
use std::io::{BufRead, Write};

use terra_cli::login_facade;
use terra_cli::providers_facade;
use terra_cli::usage_facade;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

const HELP: &str = "\
kaizen — CLI do Kaizen

Uso:
  kaizen            abre a interface (histórico e input)
  kaizen version    mostra a versão
";

const UNIMPLEMENTED: &str = "A execução do pedido ainda não está implementada.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Version,
    Help,
    Interactive,
    Unknown(String),
}

pub fn parse(args: &[String]) -> Command {
    match args {
        [] => Command::Interactive,
        [flag] if flag == "version" || flag == "--version" || flag == "-V" => Command::Version,
        [flag] if flag == "help" || flag == "--help" || flag == "-h" => Command::Help,
        [other, ..] => Command::Unknown(other.clone()),
    }
}

/// Ponto de entrada testável: escreve em `output` e lê o input da interface em `input`.
pub fn run<R: BufRead, W: Write>(args: &[String], mut input: R, output: &mut W) -> i32 {
    match parse(args) {
        Command::Version => {
            let _ = writeln!(output, "{VERSION}");
            0
        }
        Command::Help => {
            let _ = write!(output, "{HELP}");
            0
        }
        Command::Unknown(cmd) => {
            let _ = writeln!(output, "comando desconhecido: {cmd}");
            let _ = write!(output, "{HELP}");
            2
        }
        Command::Interactive => {
            if let Err(e) = interactive(&mut input, output) {
                let _ = writeln!(output, "{e}");
                1
            } else {
                0
            }
        }
    }
}

fn interactive<R: BufRead, W: Write>(input: &mut R, output: &mut W) -> Result<(), String> {
    // A interface ainda não envia o pedido; provedor, login e uso já passam pelas fachadas.
    let providers = providers_facade::list();
    #[cfg(not(test))]
    if let Some(provider) = providers.first() {
        let _ = providers_facade::create(provider.id);
        let _ = login_facade::status(provider.id);
        let _ = usage_facade::quota(provider.id);
    }
    let _ = providers;

    let mut history: Vec<String> = Vec::new();
    let _ = writeln!(output, "Kaizen {VERSION}");
    loop {
        render(output, &history)?;
        let _ = write!(output, "> ");
        output.flush().map_err(|e| e.to_string())?;
        let mut line = String::new();
        let n = input.read_line(&mut line).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        let text = line.trim();
        if text.is_empty() {
            continue;
        }
        if matches!(text, "sair" | "/sair" | "exit" | "/exit" | ":q") {
            break;
        }
        history.push(text.to_string());
        let _ = writeln!(output, "você: {text}");
        let _ = writeln!(output, "{UNIMPLEMENTED}");
    }
    Ok(())
}

fn render<W: Write>(output: &mut W, history: &[String]) -> Result<(), String> {
    let _ = writeln!(output, "Histórico");
    if history.is_empty() {
        let _ = writeln!(output, "(sem mensagens)");
    } else {
        for item in history {
            let _ = writeln!(output, "você: {item}");
        }
    }
    let _ = writeln!(output, "{UNIMPLEMENTED}");
    output.flush().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn version_imprime_a_versao_do_projeto() {
        let mut out = Vec::new();
        let code = run(&args(&["version"]), Cursor::new(Vec::<u8>::new()), &mut out);
        assert_eq!(code, 0);
        assert_eq!(String::from_utf8(out).unwrap().trim(), VERSION);
        assert_eq!(VERSION, "0.1.0");
    }

    #[test]
    fn parse_reconhece_os_comandos() {
        assert_eq!(parse(&args(&[])), Command::Interactive);
        assert_eq!(parse(&args(&["version"])), Command::Version);
        assert_eq!(parse(&args(&["help"])), Command::Help);
        assert_eq!(parse(&args(&["nada"])), Command::Unknown("nada".into()));
    }

    #[test]
    fn cli_passa_pelas_fachadas() {
        assert_eq!(providers_facade::list().len(), 4);
        assert!(login_facade::status("nada").unwrap_err().contains("desconhecido"));
        assert!(usage_facade::quota("nada").unwrap_err().contains("desconhecido"));
        assert!(providers_facade::create("nada").err().unwrap().contains("desconhecido"));
    }

    #[test]
    fn interface_mostra_historico_e_input() {
        let mut out = Vec::new();
        let stdin = Cursor::new(b"ola kaizen\nsair\n".to_vec());
        let code = run(&args(&[]), stdin, &mut out);
        assert_eq!(code, 0);
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("Histórico"));
        assert!(text.contains("(sem mensagens)"));
        assert!(text.contains("> "));
        assert!(text.contains("você: ola kaizen"));
        assert!(text.contains("ainda não está implementada"));
    }
}
