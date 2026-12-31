//! Divisor na execução: monta o pedido com o fim da conversa e aplica as regras do pacote `agente`.
use terra_agente::tasks::ListedTodo;

use crate::execution::history::AgentMessage;
use crate::todo::Todo;

pub use terra_agente::splitter::{handoff, is_nothing, SplitterOptions};

/// Quanto da conversa vai junto do pedido. O agy recebe tudo pela linha de comando, que tem limite.
const CONTEXT_CHARS: usize = 8_000;
/// Uma mensagem longa não ocupa o resumo todo.
const MESSAGE_CHARS: usize = 3_000;

fn listed(open: &[Todo]) -> Vec<ListedTodo> {
    open.iter()
        .map(|t| ListedTodo {
            key: t.key.clone(),
            name: t.name.clone(),
            description: t.description.clone(),
            status: t.status.clone(),
        })
        .collect()
}

/// Instruções do Divisor, com as tarefas abertas do to-do.
pub fn instructions(
    prompt: &str,
    agent_rules: Option<&str>,
    yolo: bool,
    parallel: usize,
    session_number: i64,
    open: &[Todo],
) -> String {
    terra_agente::splitter::instructions(prompt, agent_rules, yolo, parallel, session_number, &listed(open))
}

/// O pedido, com o fim da conversa antes dele: uma resposta curta ("pode seguir") só faz sentido assim.
pub fn request(history: &[AgentMessage], prompt: &str) -> String {
    let context = conversation(history);
    if context.is_empty() {
        return prompt.to_string();
    }
    format!("<conversa-ate-aqui>\n{context}\n</conversa-ate-aqui>\n\nPedido atual do usuário:\n{prompt}")
}

/// O que o usuário e o agente disseram, do mais antigo ao mais novo, só até o limite.
fn conversation(history: &[AgentMessage]) -> String {
    let mut lines = Vec::new();
    let mut left = CONTEXT_CHARS;
    for m in history.iter().rev().filter(|m| m.parent_id.is_none()) {
        let text = |k: &str| m.event.get(k).and_then(|v| v.as_str()).unwrap_or_default().trim();
        let (who, said) = match m.event.get("kind").and_then(|k| k.as_str()) {
            Some("user") => ("Usuário", text("text")),
            Some("text") => ("Agente", text("text")),
            Some("question") => ("Agente perguntou", text("question")),
            _ => continue,
        };
        if said.is_empty() {
            continue;
        }
        let mut line = format!("{who}: {}", said.chars().take(MESSAGE_CHARS).collect::<String>());
        if said.chars().count() > MESSAGE_CHARS {
            line.push('…');
        }
        let size = line.chars().count();
        if size > left {
            break;
        }
        left -= size;
        lines.push(line);
    }
    lines.reverse();
    lines.join("\n\n")
}

/// O que foi dito desde a última vez que o agente da conversa rodou. Pedidos divididos vão para as tarefas
/// e não passam pela sessão dele: sem isto, ele não saberia deles. O pedido atual (`prompt`) fica de fora.
pub fn missed(history: &[AgentMessage], prompt: &str) -> Option<String> {
    let kind = |m: &AgentMessage| m.event.get("kind").and_then(|k| k.as_str()).unwrap_or_default().to_string();
    let end = match history.iter().rposition(|m| kind(m) == "user") {
        Some(i) if history[i].event.get("text").and_then(|t| t.as_str()) == Some(prompt) => i,
        _ => history.len(),
    };
    let split: Vec<&str> = history.iter().filter(|m| kind(m) == "splitter").map(|m| m.run_id.as_str()).collect();
    let before = &history[..end];
    let start = before.iter().rposition(|m| !split.contains(&m.run_id.as_str())).map_or(0, |i| i + 1);
    let context = conversation(&before[start..]);
    (!context.is_empty()).then(|| {
        format!("<pedidos-anteriores>\nEstes pedidos viraram tarefas e foram para outros agentes. Servem só de contexto: não execute de novo.\n{context}\n</pedidos-anteriores>")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn msg(event: Value, parent: Option<&str>) -> AgentMessage {
        AgentMessage {
            id: 1,
            workspace_id: 1,
            agent: "claude".into(),
            run_id: "r".into(),
            task_key: None,
            parent_id: parent.map(Into::into),
            event,
            created_at: String::new(),
        }
    }

    #[test]
    fn pedido_leva_a_conversa_sem_ferramentas_nem_subagentes() {
        assert_eq!(request(&[], "faça X"), "faça X");
        let history = [
            msg(json!({"kind": "user", "text": "quero login"}), None),
            msg(json!({"kind": "tool_use", "name": "Read"}), None),
            msg(json!({"kind": "text", "text": "interno"}), Some("sub")),
            msg(json!({"kind": "question", "question": "Google ou GitHub?"}), None),
        ];
        let text = request(&history, "Google");
        assert!(text.contains("Usuário: quero login\n\nAgente perguntou: Google ou GitHub?\n</conversa"));
        assert!(text.ends_with("Pedido atual do usuário:\nGoogle"));
        assert!(!text.contains("interno"));
    }

    #[test]
    fn agente_recebe_os_pedidos_que_foram_para_as_tarefas() {
        let run = |id: &str, event: Value| AgentMessage { run_id: id.into(), ..msg(event, None) };
        let user = |id: &str, t: &str| run(id, json!({"kind": "user", "text": t}));
        let mut h = vec![
            user("a", "oi"),
            run("a", json!({"kind": "text", "text": "olá"})),
            user("s1", "crie o login"),
            run("s1", json!({"kind": "splitter"})),
            user("s2", "o que você fez?"),
            run("s2", json!({"kind": "splitter"})),
        ];
        let text = missed(&h, "o que você fez?").unwrap();
        assert!(text.contains("Usuário: crie o login"));
        assert!(!text.contains("olá") && !text.contains("o que você fez?"));
        h.push(run("b", json!({"kind": "text", "text": "fiz o login"})));
        assert_eq!(missed(&h, "e agora?"), None);
        assert_eq!(missed(&[], "x"), None);
    }

    #[test]
    fn conversa_longa_fica_com_o_fim() {
        let history: Vec<_> = (0..50).map(|i| msg(json!({"kind": "user", "text": format!("m{i} {}", "x".repeat(900))}), None)).collect();
        let text = conversation(&history);
        assert!(text.chars().count() <= CONTEXT_CHARS + 100);
        assert!(text.contains("m49 ") && !text.contains("m0 "));
    }
}
