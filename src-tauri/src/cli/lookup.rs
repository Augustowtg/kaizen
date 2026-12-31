//! Busca de tarefas pelo agente: `terra tarefas [texto] [--status ...]`.
//!
//! O Terra roda o agente com `TERRA_DB_PATH` e `TERRA_WORKSPACE_ID` no ambiente, e o agente
//! chama o próprio executável do Terra para consultar o to-do do workspace. Só lê o banco.
use std::path::Path;

use rusqlite::{Connection, OpenFlags};

use crate::app::todo::{self, Todo};
use crate::shared::error::{AppError, AppResult};

pub const SUBCOMMAND: &str = "tarefas";
pub const ENV_DB: &str = "TERRA_DB_PATH";
pub const ENV_WORKSPACE: &str = "TERRA_WORKSPACE_ID";

const USAGE: &str = "uso: terra tarefas [texto] [--status active|todo|done|todas]
  Sem --status, mostra as tarefas ativas (em andamento). O texto procura no nome, na chave,
  na tag, na documentação e no que foi feito; com várias palavras, todas precisam aparecer.";

/// Que status a busca mostra.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Filter {
    Status(&'static str),
    All,
}

#[derive(Debug, PartialEq)]
struct Query {
    words: Vec<String>,
    filter: Filter,
}

fn parse(args: &[String]) -> Result<Query, String> {
    let mut words = Vec::new();
    let mut filter = Filter::Status("in_progress");
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--status" | "-s" => {
                let v = it.next().ok_or("falta o valor de --status")?;
                filter = match v.to_lowercase().as_str() {
                    "active" | "ativa" | "ativas" | "in_progress" => Filter::Status("in_progress"),
                    "todo" | "to-do" | "backlog" => Filter::Status("backlog"),
                    "done" | "feita" | "feitas" | "concluida" | "concluidas" => Filter::Status("done"),
                    "todas" | "all" => Filter::All,
                    other => return Err(format!("status desconhecido: {other}")),
                };
            }
            "--todas" | "--all" => filter = Filter::All,
            "-h" | "--help" => return Err(String::new()),
            w => words.extend(w.split_whitespace().map(str::to_lowercase)),
        }
    }
    Ok(Query { words, filter })
}

fn matches(t: &Todo, q: &Query) -> bool {
    if let Filter::Status(s) = q.filter {
        if t.status != s {
            return false;
        }
    }
    let text = format!("{} {} {} {} {}", t.key, t.name, t.tag, t.description, t.summary.join(" ")).to_lowercase();
    q.words.iter().all(|w| text.contains(w))
}

const STATUS_LABEL: &[(&str, &str)] = &[("in_progress", "em andamento"), ("backlog", "a fazer"), ("done", "concluída")];

fn render(found: &[&Todo], q: &Query) -> String {
    let what = match q.filter {
        Filter::Status(s) => STATUS_LABEL.iter().find(|(k, _)| *k == s).map(|(_, v)| *v).unwrap_or(s),
        Filter::All => "todas",
    };
    let search = if q.words.is_empty() { String::new() } else { format!(" com \"{}\"", q.words.join(" ")) };
    if found.is_empty() {
        return format!("Nenhuma tarefa ({what}){search}.");
    }
    let mut out = vec![format!("{} tarefa(s) ({what}){search}:", found.len())];
    for t in found {
        let st = STATUS_LABEL.iter().find(|(k, _)| *k == t.status).map(|(_, v)| *v).unwrap_or(&t.status);
        let tag = if t.tag.is_empty() { String::new() } else { format!(" [{}]", t.tag) };
        let sess = t.session_number.map(|n| format!(", sessão {n}")).unwrap_or_default();
        out.push(String::new());
        out.push(format!("## {}: {}{tag}", t.key, t.name));
        out.push(format!("status: {st}{sess}, data {}", t.date));
        if !t.description.is_empty() {
            out.push("documentação:".into());
            out.extend(t.description.lines().map(|l| format!("  {l}")));
        }
        if !t.summary.is_empty() {
            out.push("feito:".into());
            out.extend(t.summary.iter().map(|s| format!("  - {s}")));
        }
        if let Some(c) = &t.commit_hash {
            out.push(format!("commit: {c}"));
        }
    }
    out.join("\n")
}

fn search(db: &Path, workspace_id: i64, q: &Query) -> AppResult<String> {
    let conn = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    let all = todo::list(&conn, workspace_id)?;
    let found: Vec<&Todo> = all.iter().filter(|t| matches(t, q)).collect();
    Ok(render(&found, q))
}

/// Roda o subcomando e devolve o código de saída.
pub fn run(args: &[String]) -> i32 {
    let q = match parse(args) {
        Ok(q) => q,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("{e}");
            }
            eprintln!("{USAGE}");
            return if e.is_empty() { 0 } else { 2 };
        }
    };
    let env = || -> AppResult<(String, i64)> {
        let db = std::env::var(ENV_DB).map_err(|_| AppError(format!("{ENV_DB} não definido: rode pelo agente do Terra")))?;
        let ws = std::env::var(ENV_WORKSPACE)
            .ok()
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| AppError(format!("{ENV_WORKSPACE} não definido: rode pelo agente do Terra")))?;
        Ok((db, ws))
    };
    match env().and_then(|(db, ws)| search(Path::new(&db), ws, &q)) {
        Ok(text) => {
            println!("{text}");
            0
        }
        Err(e) => {
            eprintln!("terra tarefas: {}", e.0);
            1
        }
    }
}

/// Linha das instruções do agente com o comando pronto para rodar.
pub fn instructions(exe: &Path) -> String {
    let exe = exe.to_string_lossy().replace('\\', "/");
    format!(
        "- Para pesquisar as tarefas (atualizações) do workspace, rode `\"{exe}\" {SUBCOMMAND} [texto]`: sem nada, lista as ativas com a documentação; o texto filtra por palavra; `--status todo|done|todas` muda o filtro. Use antes de criar uma tarefa, para retomar a que já existe, e para ver o que já foi feito."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    fn todo(key: &str, status: &str, desc: &str) -> Todo {
        Todo {
            id: 1,
            workspace_id: 1,
            name: "Login com Google".into(),
            description: desc.into(),
            tag: "feature".into(),
            status: status.into(),
            date: "2026-12-28".into(),
            created_at: String::new(),
            updated_at: String::new(),
            session_id: Some(1),
            session_number: Some(2),
            key: key.into(),
            summary: vec!["botão na tela de entrada".into()],
            commit_hash: None,
            origin: "agent".into(),
            depends_on: vec![],
        }
    }

    #[test]
    fn padrao_sao_as_ativas() {
        let q = parse(&[]).unwrap();
        assert_eq!(q.filter, Filter::Status("in_progress"));
        assert!(matches(&todo("login", "in_progress", ""), &q));
        assert!(!matches(&todo("login", "done", ""), &q));
    }

    #[test]
    fn texto_procura_em_tudo_e_exige_todas_as_palavras() {
        let t = todo("login", "done", "O que muda: entrar com Google");
        let q = parse(&args(&["GOOGLE entrada", "--status", "todas"])).unwrap();
        assert!(matches(&t, &q));
        let q = parse(&args(&["google facebook", "--todas"])).unwrap();
        assert!(!matches(&t, &q));
        assert!(parse(&args(&["--status", "xyz"])).is_err());
    }

    #[test]
    fn mostra_documentacao_e_feito() {
        let t = todo("login", "in_progress", "O que muda: x\nPor quê: y");
        let text = render(&[&t], &parse(&[]).unwrap());
        assert!(text.starts_with("1 tarefa(s) (em andamento):"));
        assert!(text.contains("## login: Login com Google [feature]"));
        assert!(text.contains("documentação:\n  O que muda: x\n  Por quê: y"));
        assert!(text.contains("feito:\n  - botão na tela de entrada"));
        assert_eq!(render(&[], &parse(&args(&["nada"])).unwrap()), "Nenhuma tarefa (em andamento) com \"nada\".");
    }
}
