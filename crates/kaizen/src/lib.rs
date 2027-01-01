//! CLI `kaizen`: versão e chat Teams (histórico, bots e input).
//! Provedores, login e uso passam pelas fachadas de `terra_cli`.
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use terra_cli::login_facade;
use terra_cli::providers_facade;
use terra_cli::usage_facade;

mod config;
mod teams;
pub mod tui;

use config::TeamsConfig;
use teams::{BOTS, GERAL};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

const HELP: &str = "\
kaizen — CLI do Kaizen

Uso:
  kaizen            abre o chat Teams (Geral, bots e input)
  kaizen version    mostra a versão
  kaizen status     mostra o login de cada provedor
  kaizen comandos   lista os comandos de /
";

const UNIMPLEMENTED: &str = "A execução do pedido ainda não está implementada.";

const COMMANDS: &str = "Comandos: /chat <nome> · /proximo · /anterior · /config · sair";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Version,
    Help,
    Status,
    Slash,
    Interactive,
    Unknown(String),
}

pub fn parse(args: &[String]) -> Command {
    match args {
        [] => Command::Interactive,
        [flag] if flag == "version" || flag == "--version" || flag == "-V" => Command::Version,
        [flag] if flag == "help" || flag == "--help" || flag == "-h" => Command::Help,
        [flag] if flag == "status" => Command::Status,
        [flag] if flag == "comandos" || flag == "commands" => Command::Slash,
        [other, ..] => Command::Unknown(other.clone()),
    }
}

/// Ponto de entrada testável: escreve em `output` e lê o input da interface em `input`.
pub fn run<R: BufRead, W: Write>(args: &[String], input: R, output: &mut W) -> i32 {
    run_with(args, input, output, &config::config_file())
}

/// Como [`run`], com o arquivo de config do chat Teams informado.
pub fn run_with<R: BufRead, W: Write>(
    args: &[String],
    mut input: R,
    output: &mut W,
    config_path: &Path,
) -> i32 {
    match parse(args) {
        Command::Version => {
            let _ = writeln!(output, "{VERSION}");
            0
        }
        Command::Help => {
            let _ = write!(output, "{HELP}");
            0
        }
        Command::Status => {
            for row in login_facade::all() {
                let state = match row.logged_in {
                    Some(true) => "autenticado",
                    Some(false) => "sem login",
                    None => "login desconhecido",
                };
                let _ = writeln!(output, "{} · {state} · {}", row.provider, row.detail);
            }
            0
        }
        Command::Slash => {
            for cmd in terra_cli::slash::catalog() {
                let _ = writeln!(output, "/{}  {}", cmd.name, cmd.description);
            }
            0
        }
        Command::Unknown(cmd) => {
            let _ = writeln!(output, "comando desconhecido: {cmd}");
            let _ = write!(output, "{HELP}");
            2
        }
        Command::Interactive => {
            if let Err(e) = interactive(&mut input, output, config_path) {
                let _ = writeln!(output, "{e}");
                1
            } else {
                0
            }
        }
    }
}

struct Session {
    config: TeamsConfig,
    config_path: PathBuf,
    selected: usize,
    config_bot: usize,
    in_config: bool,
    /// Histórico do Geral (0) e de cada bot (1..).
    history: Vec<Vec<String>>,
}

impl Session {
    fn new(config_path: &Path) -> Self {
        Self {
            config: TeamsConfig::load_file(config_path),
            config_path: config_path.to_path_buf(),
            selected: 0,
            config_bot: 0,
            in_config: false,
            history: vec![Vec::new(); BOTS.len() + 1],
        }
    }

    fn visible(&self) -> Vec<usize> {
        std::iter::once(0)
            .chain((1..=BOTS.len()).filter(|i| !self.config.team_bot_off(BOTS[i - 1].id)))
            .collect()
    }

    fn chat_name(&self, index: usize) -> &'static str {
        if index == 0 {
            GERAL
        } else {
            BOTS[index - 1].name
        }
    }

    fn step(&mut self, down: bool) {
        let rows = self.visible();
        let at = rows.iter().position(|i| *i == self.selected).unwrap_or(0);
        let next = (at + if down { 1 } else { rows.len() - 1 }) % rows.len();
        self.selected = rows[next];
    }

    fn select_chat(&mut self, name: &str) -> Result<(), String> {
        if name.eq_ignore_ascii_case(GERAL) || name.eq_ignore_ascii_case("geral") {
            self.selected = 0;
            return Ok(());
        }
        let Some(bot) = teams::find_bot(name) else {
            return Err(format!("chat desconhecido: {name}"));
        };
        if self.config.team_bot_off(BOTS[bot].id) {
            return Err(format!("{} está desativado.", BOTS[bot].name));
        }
        self.selected = bot + 1;
        Ok(())
    }

    fn save(&self) -> Result<(), String> {
        self.config.save_file(&self.config_path)
    }
}

fn interactive<R: BufRead, W: Write>(
    input: &mut R,
    output: &mut W,
    config_path: &Path,
) -> Result<(), String> {
    // A interface ainda não envia o pedido; provedor, login e uso já passam pelas fachadas.
    let providers = providers_facade::list();
    #[cfg(not(test))]
    if let Some(provider) = providers.first() {
        let _ = providers_facade::create(provider.id);
        let _ = login_facade::status(provider.id);
        let _ = usage_facade::quota(provider.id);
    }
    let _ = providers;

    let mut session = Session::new(config_path);
    let _ = writeln!(output, "Kaizen {VERSION}");
    loop {
        render(output, &session)?;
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
        if handle_command(&mut session, output, text)? {
            continue;
        }
        submit(&mut session, output, text)?;
    }
    Ok(())
}

fn handle_command<W: Write>(
    session: &mut Session,
    output: &mut W,
    text: &str,
) -> Result<bool, String> {
    let mut parts = text.split_whitespace();
    let Some(cmd) = parts.next() else {
        return Ok(false);
    };
    match cmd {
        "/proximo" | "/baixo" => {
            session.in_config = false;
            session.step(true);
            Ok(true)
        }
        "/anterior" | "/cima" => {
            session.in_config = false;
            session.step(false);
            Ok(true)
        }
        "/chat" => {
            session.in_config = false;
            let name = parts.collect::<Vec<_>>().join(" ");
            if name.is_empty() {
                let _ = writeln!(output, "uso: /chat <nome>");
            } else if let Err(e) = session.select_chat(&name) {
                let _ = writeln!(output, "{e}");
            }
            Ok(true)
        }
        "/config" => {
            let rest: Vec<&str> = parts.collect();
            apply_config(session, output, &rest)?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

fn apply_config<W: Write>(
    session: &mut Session,
    output: &mut W,
    rest: &[&str],
) -> Result<(), String> {
    session.in_config = true;
    match rest {
        [] => {}
        ["voltar"] => session.in_config = false,
        ["bot", name] => {
            let Some(i) = teams::find_bot(name) else {
                let _ = writeln!(output, "bot desconhecido: {name}");
                return Ok(());
            };
            session.config_bot = i;
        }
        ["ativo", value] => {
            let disabled = match value.to_lowercase().as_str() {
                "sim" | "s" | "yes" => false,
                "nao" | "não" | "n" | "no" => true,
                _ => {
                    let _ = writeln!(output, "use /config ativo sim ou /config ativo nao");
                    return Ok(());
                }
            };
            let id = BOTS[session.config_bot].id;
            session.config.bot_mut(id).disabled = disabled;
            session.save()?;
            if session.selected > 0 && session.config.team_bot_off(BOTS[session.selected - 1].id) {
                session.selected = 0;
            }
        }
        ["provedor", value] => {
            let id = BOTS[session.config_bot].id;
            let provider = match value.to_lowercase().as_str() {
                "chat" | "do" | "padrao" | "padrão" => None,
                other => {
                    if providers_facade::find(other).is_none() {
                        let _ = writeln!(output, "provedor desconhecido: {other}");
                        return Ok(());
                    }
                    Some(other.to_string())
                }
            };
            let bot = session.config.bot_mut(id);
            bot.provider = provider;
            bot.model = None;
            session.save()?;
        }
        ["modelo", value] => {
            let id = BOTS[session.config_bot].id;
            let model = match value.to_lowercase().as_str() {
                "padrao" | "padrão" => None,
                _ => Some((*value).to_string()),
            };
            session.config.bot_mut(id).model = model;
            session.save()?;
        }
        _ => {
            let _ = writeln!(
                output,
                "uso: /config [bot <nome>|ativo sim|nao|provedor <id>|modelo <id>|voltar]"
            );
        }
    }
    Ok(())
}

fn submit<W: Write>(session: &mut Session, output: &mut W, text: &str) -> Result<(), String> {
    session.in_config = false;
    if session.selected == 0 {
        session.history[0].push(format!("você: {text}"));
        let (targets, _) = teams::mentions(text);
        if targets.is_empty() {
            let diretor = teams::diretor();
            let _ = writeln!(output, "você: {text}");
            if session.config.team_bot_off(BOTS[diretor].id) {
                let note = format!("{} está desativado.", BOTS[diretor].name);
                session.history[0].push(note.clone());
                let _ = writeln!(output, "{note}");
            } else {
                session.history[diretor + 1].push(format!("você: {text}"));
                let _ = writeln!(output, "→ {}", BOTS[diretor].name);
            }
        } else {
            let _ = writeln!(output, "você: {text}");
            for i in targets {
                if session.config.team_bot_off(BOTS[i].id) {
                    let note = format!("{} está desativado.", BOTS[i].name);
                    session.history[0].push(note.clone());
                    let _ = writeln!(output, "{note}");
                } else {
                    session.history[i + 1].push(format!("você: {text}"));
                    let _ = writeln!(output, "→ {}", BOTS[i].name);
                }
            }
        }
    } else {
        let bot = session.selected - 1;
        if session.config.team_bot_off(BOTS[bot].id) {
            let _ = writeln!(output, "{} está desativado.", BOTS[bot].name);
            return Ok(());
        }
        session.history[session.selected].push(format!("você: {text}"));
        let _ = writeln!(output, "você: {text}");
    }
    let _ = writeln!(output, "{UNIMPLEMENTED}");
    Ok(())
}

fn render<W: Write>(output: &mut W, session: &Session) -> Result<(), String> {
    if session.in_config {
        render_config(output, session)?;
        return output.flush().map_err(|e| e.to_string());
    }
    let _ = writeln!(output, "Chat");
    for i in session.visible() {
        let marker = if i == session.selected { "▌" } else { " " };
        let _ = writeln!(output, " {marker} {}", session.chat_name(i));
    }
    if session.selected == 0 {
        let _ = writeln!(output, "{GERAL} · a mensagem vai para todos os bots");
    } else {
        let bot = &BOTS[session.selected - 1];
        let (provider, model) = session.config.resolved(bot);
        let _ = writeln!(output, "{} · {provider} · {model}", bot.name);
        let _ = writeln!(output, "{}", bot.role);
    }
    let history = &session.history[session.selected];
    if history.is_empty() {
        let _ = writeln!(output, "(sem mensagens)");
    } else {
        for item in history {
            let _ = writeln!(output, "{item}");
        }
    }
    let _ = writeln!(output, "{UNIMPLEMENTED}");
    let _ = writeln!(output, "{COMMANDS}");
    output.flush().map_err(|e| e.to_string())
}

fn render_config<W: Write>(output: &mut W, session: &Session) -> Result<(), String> {
    let bot = &BOTS[session.config_bot];
    let saved = session.config.team_bot(bot.id);
    let active = if saved.disabled { "Não" } else { "Sim" };
    let provider = saved
        .provider
        .as_deref()
        .map(str::to_string)
        .unwrap_or_else(|| "Do chat".to_string());
    let (_, model) = session.config.resolved(bot);
    let _ = writeln!(output, "Teams");
    let _ = writeln!(output, "  Bot        {}", bot.name);
    let _ = writeln!(output, "  Ativo      {active}");
    let _ = writeln!(output, "  Provedor   {provider}");
    let _ = writeln!(output, "  Modelo     {model}");
    let _ = writeln!(
        output,
        "/config bot <nome> · /config ativo sim|nao · /config provedor <id> · /config modelo <id> · /config voltar"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn temp_config(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kaizen-cli-{}-{}", std::process::id(), name));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("config.json")
    }

    fn run_ui(name: &str, stdin: &str) -> String {
        let path = temp_config(name);
        let mut out = Vec::new();
        let code = run_with(
            &args(&[]),
            Cursor::new(stdin.as_bytes().to_vec()),
            &mut out,
            &path,
        );
        assert_eq!(code, 0);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn version_imprime_a_versao_do_projeto() {
        let mut out = Vec::new();
        let code = run(&args(&["version"]), Cursor::new(Vec::<u8>::new()), &mut out);
        assert_eq!(code, 0);
        assert_eq!(String::from_utf8(out).unwrap().trim(), VERSION);
    }

    #[test]
    fn parse_reconhece_os_comandos() {
        assert_eq!(parse(&args(&[])), Command::Interactive);
        assert_eq!(parse(&args(&["version"])), Command::Version);
        assert_eq!(parse(&args(&["help"])), Command::Help);
        assert_eq!(parse(&args(&["status"])), Command::Status);
        assert_eq!(parse(&args(&["comandos"])), Command::Slash);
        assert_eq!(parse(&args(&["nada"])), Command::Unknown("nada".into()));
    }

    #[test]
    fn cli_passa_pelas_fachadas() {
        assert_eq!(providers_facade::list().len(), 4);
        assert!(
            login_facade::status("nada")
                .unwrap_err()
                .contains("desconhecido")
        );
        assert!(
            usage_facade::quota("nada")
                .unwrap_err()
                .contains("desconhecido")
        );
        assert!(
            providers_facade::create("nada")
                .err()
                .unwrap()
                .contains("desconhecido")
        );
    }

    #[test]
    fn tela_do_terminal_segue_o_terraforme() {
        let chat = crate::tui::render_chat();
        assert!(chat.contains("Chat"));
        assert!(chat.contains("Teams"));
        assert!(chat.contains("Consumo"));
        assert!(chat.contains("Configurações"));
        assert!(chat.contains("Sair"));
        assert!(!chat.contains("Terminal"));
        assert!(!chat.contains("Docs"));
        assert!(!chat.contains("Extensões"));
        assert!(!chat.contains("Orquestrador"));
        assert!(chat.contains("Converse com o"));
        assert!(chat.contains("Modelo padrão"));
        assert!(chat.contains("Ocioso"));
        assert!(chat.contains("Pressione i para escrever"));
        assert!(chat.contains("Modo: Accept Edits"));
        assert!(chat.contains("i escrever"));
        let teams = crate::tui::render_teams();
        assert!(teams.contains("Geral"));
        assert!(teams.contains("Diretor"));
        assert!(teams.contains("a mensagem vai para todos os bots"));
    }

    #[test]
    fn interface_mostra_o_chat_teams_e_o_input() {
        let text = run_ui("chat", "ola kaizen\nsair\n");
        assert!(text.contains("Chat"));
        assert!(text.contains("Geral"));
        assert!(text.contains("Diretor"));
        assert!(text.contains("Analista"));
        assert!(!text.contains("Segurança"));
        assert!(!text.contains("Tester"));
        assert!(!text.contains("Deployment"));
        assert!(text.contains("(sem mensagens)"));
        assert!(text.contains("> "));
        assert!(text.contains("você: ola kaizen"));
        assert!(text.contains("→ Diretor"));
        assert!(text.contains("ainda não está implementada"));
    }

    #[test]
    fn proximo_abre_o_chat_do_bot() {
        let text = run_ui("proximo", "/proximo\nsair\n");
        assert!(text.contains("Diretor · "));
        assert!(text.contains("Coordena o time"));
    }

    #[test]
    fn cerquilha_manda_so_ao_bot() {
        let text = run_ui("hash", "#QA confira o login\nsair\n");
        assert!(text.contains("→ QA"));
        assert!(!text.contains("→ Diretor"));
        let qa = run_ui("hash-qa", "#QA confira o login\n/chat QA\nsair\n");
        assert!(qa.contains("você: #QA confira o login"));
    }

    #[test]
    fn geral_sem_diretor_avisa_que_esta_desativado() {
        let path = temp_config("diretor-off");
        let mut config = TeamsConfig::default();
        config.bot_mut("diretor").disabled = true;
        config.save_file(&path).unwrap();
        let mut out = Vec::new();
        let code = run_with(
            &args(&[]),
            Cursor::new(b"ola\nsair\n".to_vec()),
            &mut out,
            &path,
        );
        assert_eq!(code, 0);
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("Diretor está desativado."));
        assert!(!text.contains("→ Diretor"));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn mensagem_do_geral_aparece_no_chat_do_diretor() {
        let text = run_ui("geral-diretor", "ola kaizen\n/chat Diretor\nsair\n");
        assert!(text.contains("Diretor · "));
        assert!(text.contains("você: ola kaizen"));
    }

    #[test]
    fn config_desativa_o_bot_e_grava() {
        let path = temp_config("cfg");
        let mut out = Vec::new();
        let stdin =
            Cursor::new(b"/config bot qa\n/config ativo nao\n/config voltar\nsair\n".to_vec());
        let code = run_with(&args(&[]), stdin, &mut out, &path);
        assert_eq!(code, 0);
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("Teams"));
        assert!(text.contains("Bot        QA") || text.contains("QA"));
        assert!(text.contains("Ativo      Não") || text.contains("Não"));
        let loaded = TeamsConfig::load_file(&path);
        assert!(loaded.team_bot_off("qa"));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn bot_desativado_some_da_lista() {
        let path = temp_config("off");
        let mut config = TeamsConfig::default();
        config.bot_mut("qa").disabled = true;
        config.save_file(&path).unwrap();
        let mut out = Vec::new();
        let code = run_with(&args(&[]), Cursor::new(b"sair\n".to_vec()), &mut out, &path);
        assert_eq!(code, 0);
        let text = String::from_utf8(out).unwrap();
        assert!(!text.contains("QA"));
        assert!(text.contains("Diretor"));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
