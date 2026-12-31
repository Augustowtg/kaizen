//! Assumir: o que a execução separada de uma tarefa já fez, para o agente do Sandbox continuar.
use serde_json::Value;

use crate::execution::history::AgentMessage;

/// Quanto do histórico vai junto. O agy recebe tudo pela linha de comando, que tem limite.
const CONTEXT_CHARS: usize = 8_000;
/// Uma mensagem longa não ocupa o resumo todo.
const LINE_CHARS: usize = 1_500;

/// Resumo do histórico de uma tarefa: os arquivos alterados e o fim do que o agente disse e fez.
pub fn context(history: &[AgentMessage]) -> Option<String> {
    let mut files: Vec<&str> = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    for m in history {
        let get = |v: &'_ Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().trim().to_string();
        let kind = get(&m.event, "kind");
        if kind == "tool_use" {
            let name = get(&m.event, "name");
            let input = m.event.get("input").unwrap_or(&Value::Null);
            // Claude Code usa `file_path`; o OpenCode, `filePath`.
            let file = input.get("file_path").or_else(|| input.get("filePath")).and_then(Value::as_str);
            let changes = matches!(name.to_lowercase().as_str(), "edit" | "write" | "multiedit" | "notebookedit");
            if let Some(f) = file.filter(|f| changes && !files.contains(f)) {
                files.push(f);
            }
        }
        // Dos subagentes só interessam os arquivos.
        if m.parent_id.is_some() {
            continue;
        }
        let line = match kind.as_str() {
            "text" => format!("Agente: {}", get(&m.event, "text")),
            "user" => format!("Pedido: {}", get(&m.event, "text")),
            "question" => format!("Agente perguntou: {}", get(&m.event, "question")),
            "tool_use" => {
                let input = m.event.get("input").unwrap_or(&Value::Null);
                let what = ["description", "command", "file_path", "filePath", "pattern"]
                    .iter()
                    .find_map(|k| input.get(k).and_then(Value::as_str))
                    .unwrap_or_default();
                format!("Ferramenta {}: {}", get(&m.event, "name"), what.lines().next().unwrap_or_default())
            }
            _ => continue,
        };
        // O pedido do executor repete a documentação, que já vai no pedido novo.
        if !line.starts_with("Pedido: [Executor do Terra]") {
            lines.push(line);
        }
    }

    let mut left = CONTEXT_CHARS;
    let mut tail = Vec::new();
    for line in lines.iter().rev() {
        let mut cut: String = line.chars().take(LINE_CHARS).collect();
        if cut.len() < line.len() {
            cut.push('…');
        }
        let size = cut.chars().count();
        if size > left {
            break;
        }
        left -= size;
        tail.push(cut);
    }
    tail.reverse();

    let mut parts = Vec::new();
    if !files.is_empty() {
        parts.push(format!("Arquivos que ele alterou:\n{}", files.join("\n")));
    }
    if !tail.is_empty() {
        parts.push(format!("Fim do histórico dele:\n{}", tail.join("\n")));
    }
    (!parts.is_empty()).then(|| format!("<execucao-anterior>\n{}\n</execucao-anterior>", parts.join("\n\n")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn msg(event: Value, parent: Option<&str>) -> AgentMessage {
        AgentMessage {
            id: 1,
            workspace_id: 1,
            agent: "claude".into(),
            run_id: "r".into(),
            task_key: Some("t".into()),
            parent_id: parent.map(Into::into),
            event,
            created_at: String::new(),
        }
    }

    #[test]
    fn leva_arquivos_alterados_e_o_que_o_agente_disse() {
        let edit = |f: &str| json!({"kind": "tool_use", "name": "Edit", "input": {"file_path": f}});
        let history = [
            msg(json!({"kind": "user", "text": "[Executor do Terra] Execute a tarefa"}), None),
            msg(edit("a.rs"), None),
            msg(edit("a.rs"), None),
            msg(edit("sub.rs"), Some("u")),
            msg(json!({"kind": "text", "text": "falta o teste"}), None),
        ];
        let text = context(&history).unwrap();
        assert!(text.contains("Arquivos que ele alterou:\na.rs\nsub.rs\n"));
        assert!(text.contains("Agente: falta o teste"));
        assert!(!text.contains("[Executor do Terra]"));
        assert_eq!(context(&[]), None);
    }

    #[test]
    fn historico_longo_fica_com_o_fim() {
        let history: Vec<_> =
            (0..50).map(|i| msg(json!({"kind": "text", "text": format!("m{i} {}", "x".repeat(900))}), None)).collect();
        let text = context(&history).unwrap();
        assert!(text.chars().count() <= CONTEXT_CHARS + 200);
        assert!(text.contains("m49 ") && !text.contains("m0 "));
    }
}
