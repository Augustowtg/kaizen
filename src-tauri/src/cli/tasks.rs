//! Protocolo de tarefas entre o agente e o Terra.
//!
//! O agente escreve blocos `<terra-tarefa>{json}</terra-tarefa>` no texto da resposta:
//! `{"acao":"criar",...}` antes de mexer em arquivos e `{"acao":"concluir",...}` ao terminar.
//! O Terra tira os blocos da conversa, grava no to-do e liga o commit à tarefa.
use serde::Deserialize;

use crate::app::git::TRAILER;
use crate::app::todo::Todo;

const OPEN: &str = "<terra-tarefa>";
const CLOSE: &str = "</terra-tarefa>";

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "acao", rename_all = "lowercase")]
pub enum TaskAction {
    Criar {
        #[serde(default)]
        chave: String,
        nome: String,
        #[serde(default)]
        descricao: String,
        #[serde(default)]
        tag: String,
        /// Só o Divisor manda: chaves das tarefas que precisam ser concluídas antes.
        #[serde(default, deserialize_with = "keys")]
        depois: Vec<String>,
    },
    Concluir {
        chave: String,
        #[serde(default)]
        feito: Vec<String>,
        #[serde(default)]
        commit: Option<String>,
    },
}

/// Aceita uma lista, uma chave só ou `null`: um campo torto não pode perder a tarefa.
fn keys<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Keys {
        One(String),
        Many(Vec<String>),
    }
    Ok(match Option::<Keys>::deserialize(d)? {
        None => vec![],
        Some(Keys::One(k)) => vec![k],
        Some(Keys::Many(k)) => k,
    })
}

/// Separa os blocos do texto: devolve o texto sem eles e as ações lidas (ou o erro de cada bloco).
pub fn extract(text: &str) -> (String, Vec<Result<TaskAction, String>>) {
    let mut clean = String::new();
    let mut actions = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(OPEN) {
        let after = &rest[start + OPEN.len()..];
        let Some(end) = after.find(CLOSE) else { break };
        clean.push_str(&rest[..start]);
        let body = strip_fence(after[..end].trim());
        actions.push(serde_json::from_str::<TaskAction>(body).map_err(|e| format!("bloco de tarefa inválido: {e}")));
        rest = &after[end + CLOSE.len()..];
    }
    clean.push_str(rest);
    (tidy(&clean), actions)
}

/// Aceita o JSON também dentro de ```json … ```.
pub(super) fn strip_fence(s: &str) -> &str {
    let s = s.strip_prefix("```json").or_else(|| s.strip_prefix("```")).unwrap_or(s);
    s.strip_suffix("```").unwrap_or(s).trim()
}

/// Tira as linhas em branco que sobram onde estavam os blocos.
pub(super) fn tidy(s: &str) -> String {
    let mut out = String::new();
    let mut blanks = 0;
    for line in s.trim().lines() {
        if line.trim().is_empty() {
            blanks += 1;
            if blanks > 1 {
                continue;
            }
        } else {
            blanks = 0;
        }
        out.push_str(line);
        out.push('\n');
    }
    out.trim_end().to_string()
}

const STATUS: &[(&str, &str)] = &[("in_progress", "em andamento"), ("backlog", "backlog")];

/// Modelo do bloco que registra uma tarefa.
pub fn create_block() -> String {
    format!(
        r#"{OPEN}{{"acao":"criar","chave":"<chave-curta-com-hifens>","nome":"<nome curto>","descricao":"<documentação da atualização>","tag":"<feature|bug|refactor|docs|chore>"}}{CLOSE}
     A descrição é a documentação da atualização, em linguagem do produto: o que muda, por quê e como saber que ficou pronto (separe as partes com \n)."#
    )
}

/// As tarefas abertas da sessão, uma por linha.
pub fn open_list(session_number: i64, open: &[Todo]) -> String {
    let mut l = vec![format!("Sessão {session_number}. Tarefas abertas:")];
    if open.is_empty() {
        l.push("  (nenhuma)".into());
    }
    for t in open {
        let st = STATUS.iter().find(|(k, _)| *k == t.status).map(|(_, v)| *v).unwrap_or(&t.status);
        let desc = if t.description.is_empty() { String::new() } else { format!(" — {}", t.description) };
        l.push(format!("  - [{st}] {}: {}{desc}", t.key, t.name));
    }
    l.join("\n")
}

/// Regras de tarefas mandadas junto de cada mensagem, com as tarefas abertas da sessão.
/// `lookup`: linha com o comando de busca de tarefas, quando o Terra sabe o próprio caminho.
pub fn instructions(session_number: i64, open: &[Todo], is_git: bool, lookup: Option<&str>) -> String {
    let complete = format!(
        r#"{OPEN}{{"acao":"concluir","chave":"<chave>","feito":["<o que foi feito>","<o que foi feito>"],"commit":"<hash>"}}{CLOSE}"#
    );
    let mut l: Vec<String> = vec!["Tarefas do Terra (obrigatório):".into()];
    l.extend([
        "- Todo pedido que muda arquivos do projeto (funcionalidade, correção, refatoração, documentação) começa por uma análise, antes de mexer em qualquer arquivo:".into(),
        "  1. Leia o código e a documentação que o pedido toca e verifique o que já existe.".into(),
        "  2. Liste as atualizações que precisam ser feitas: uma por mudança que dá para entregar sozinha. Pedido pequeno pode ser uma só.".into(),
        "  3. Registre cada atualização como tarefa. Ela entra no to-do em andamento:".into(),
        create_block(),
        "  4. Só depois comece a mexer nos arquivos, uma tarefa por vez.".into(),
        "  Se uma atualização continua ou corrige a mesma mudança de uma das tarefas abertas abaixo, registre com a chave dela (ela volta para em andamento) em vez de criar outra.".into(),
        "- Perguntas e explicações que não mudam arquivos não precisam de tarefa.".into(),
    ]);
    l.push("- Ao terminar cada tarefa:".into());
    if is_git {
        l.extend([
            "  1. Faça um commit local só com os arquivos desta tarefa (`git add <arquivos>`; nunca `git add -A` ou `git add .`, nunca arquivos com segredos) e sem push, com esta mensagem:".into(),
            "       <nome da tarefa>".into(),
            String::new(),
            "       - <o que foi feito>".into(),
            "       - <o que foi feito>".into(),
            String::new(),
            format!("       {TRAILER}: <chave>"),
            "  2. Registre a conclusão com os mesmos bullets e o hash do commit:".into(),
        ]);
    } else {
        l.extend([
            "  A pasta não é um repositório git: conclua sem commit (deixe \"commit\" de fora) e não rode `git init`.".into(),
            "  Registre a conclusão:".into(),
        ]);
    }
    l.push(complete);
    if let Some(line) = lookup {
        l.push(line.to_string());
    }
    l.push("- Escreva cada bloco sozinho numa linha, fora de bloco de código. O Terra lê o bloco e tira ele da conversa.".into());
    l.push(String::new());
    l.push(open_list(session_number, open));
    l.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tira_os_blocos_e_le_as_acoes() {
        let text = "Vou começar.\n\n<terra-tarefa>{\"acao\":\"criar\",\"chave\":\"login\",\"nome\":\"Login\"}</terra-tarefa>\n\nPronto.";
        let (clean, actions) = extract(text);
        assert_eq!(clean, "Vou começar.\n\nPronto.");
        assert_eq!(
            actions,
            vec![Ok(TaskAction::Criar {
                chave: "login".into(),
                nome: "Login".into(),
                descricao: String::new(),
                tag: String::new(),
                depois: vec![]
            })]
        );
    }

    #[test]
    fn le_o_depois_como_lista_ou_chave_so() {
        let after = |field: &str| {
            let text = format!("<terra-tarefa>{{\"acao\":\"criar\",\"nome\":\"x\"{field}}}</terra-tarefa>");
            match extract(&text).1.remove(0) {
                Ok(TaskAction::Criar { depois, .. }) => depois,
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(after(",\"depois\":[\"a\",\"b\"]"), ["a", "b"]);
        assert_eq!(after(",\"depois\":\"a\""), ["a"]);
        assert!(after(",\"depois\":null").is_empty());
        assert!(after("").is_empty());
    }

    #[test]
    fn le_conclusao_com_bullets_e_commit() {
        let text = "<terra-tarefa>```json\n{\"acao\":\"concluir\",\"chave\":\"login\",\"feito\":[\"a\",\"b\"],\"commit\":\"abc1234\"}\n```</terra-tarefa>";
        let (clean, actions) = extract(text);
        assert_eq!(clean, "");
        assert_eq!(
            actions,
            vec![Ok(TaskAction::Concluir {
                chave: "login".into(),
                feito: vec!["a".into(), "b".into()],
                commit: Some("abc1234".into())
            })]
        );
    }

    #[test]
    fn bloco_invalido_vira_erro_e_bloco_aberto_fica_no_texto() {
        let (_, actions) = extract("<terra-tarefa>{oi}</terra-tarefa>");
        assert!(actions[0].is_err());
        let (clean, actions) = extract("texto <terra-tarefa>{\"acao\":");
        assert_eq!(clean, "texto <terra-tarefa>{\"acao\":");
        assert!(actions.is_empty());
    }

    #[test]
    fn instrucoes_listam_as_tarefas_abertas() {
        let t = Todo {
            id: 1,
            workspace_id: 1,
            name: "Login".into(),
            description: "com Google".into(),
            tag: "feature".into(),
            status: "in_progress".into(),
            date: "2026-12-28".into(),
            created_at: String::new(),
            updated_at: String::new(),
            session_id: Some(1),
            session_number: Some(2),
            key: "login".into(),
            summary: vec![],
            commit_hash: None,
            origin: "agent".into(),
            depends_on: vec![],
        };
        let text = instructions(2, &[t], true, Some("- busca"));
        assert!(text.contains("Sessão 2. Tarefas abertas:\n  - [em andamento] login: Login — com Google"));
        assert!(text.contains("Terra-Tarefa: <chave>"));
        assert!(text.contains("começa por uma análise"));
        assert!(text.contains("\n- busca\n"));
        assert!(instructions(1, &[], false, None).contains("não é um repositório git"));
    }
}
