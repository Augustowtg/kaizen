//! Divisor: antes do agente do input, analisa o pedido sem alterar arquivos e registra as
//! atualizações como tarefas. Provedor, modelo e prompt vêm de Config → Agente → Time.
//!
//! O prompt configurável diz *como* dividir. O que o Terra precisa para funcionar (só leitura,
//! formato dos blocos, quando não registrar) fica aqui e vai sempre junto.
//!
//! O Divisor não participa da conversa da CLI do agente: recebe um resumo dela no pedido.
use serde::Deserialize;

use super::history::AgentMessage;
use super::tasks;
use crate::app::todo::Todo;

/// O que o Divisor responde quando o pedido não vira tarefa. Não aparece na conversa.
const NOTHING: &str = "Sem atualizações.";

/// Quanto da conversa vai junto do pedido. O agy recebe tudo pela linha de comando, que tem limite.
const CONTEXT_CHARS: usize = 8_000;
/// Uma mensagem longa não ocupa o resumo todo.
const MESSAGE_CHARS: usize = 3_000;

/// Escolhas de Config → Agente → Time, já resolvidas pelo frontend.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SplitterOptions {
    pub agent: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub prompt: String,
}

/// Instruções do Divisor. `agent_rules`: o prompt do agente, que decide quando ele pergunta antes.
/// `parallel`: quantas tarefas rodam ao mesmo tempo.
pub fn instructions(
    prompt: &str,
    agent_rules: Option<&str>,
    yolo: bool,
    parallel: usize,
    session_number: i64,
    open: &[Todo],
) -> String {
    let mut parts = vec![prompt.trim().to_string()];
    parts.push(format!(
        "Regras do Terra para o Divisor (valem acima de tudo):
- Você só analisa e registra. Não altere arquivos e não execute o pedido: depois de você, outro agente executa cada tarefa, sem ter visto a sua análise: documente tudo o que ele precisa saber.
- Registre cada atualização com um bloco, sozinho numa linha e fora de bloco de código:
{}
- Uma tarefa por mudança que dá para entregar e conferir sozinha, venham várias na mesma mensagem ou uma por mensagem. Mexer na mesma tela ou nos mesmos arquivos não é motivo para juntar. Pedido pequeno, e etapas da mesma mudança (código, teste, estilo), ficam numa tarefa só.
- Registre na ordem em que devem ser feitas. Se uma tarefa depende de outra, ou mexe nos mesmos arquivos que ela, acrescente ao bloco o campo \"depois\" com as chaves dessas (registradas antes dela ou abertas), como em \"depois\":[\"chave-da-outra\"]. Ela só começa quando essas forem concluídas; sem o campo, pode rodar ao mesmo tempo que as outras.
- Use a chave de uma das tarefas abertas abaixo só quando o pedido continua ou corrige a mesma mudança dela. Mudança nova é tarefa nova, mesmo na mesma tela ou área.
- Além dos blocos, escreva no máximo uma ou duas frases. Não faça perguntas ao usuário e não conclua tarefas.
- Se o pedido não muda arquivos (pergunta, explicação, conversa), não registre nada e responda só: {NOTHING}",
        tasks::create_block()
    ));
    if parallel > 1 {
        parts.push(format!("Até {parallel} tarefas rodam ao mesmo tempo, na mesma pasta: não esqueça o \"depois\" nas que mexem nos mesmos arquivos."));
    }
    if yolo {
        parts.push("O agente está no modo YoLo e não faz perguntas: registre as atualizações mesmo com decisões em aberto.".into());
    } else if let Some(rules) = agent_rules {
        parts.push(format!(
            "O agente que executa segue as instruções abaixo. Elas são dele, não suas: use só para prever o que ele vai fazer. Se, por elas, ele deve tirar dúvidas com o usuário antes de executar este pedido, não registre nada e responda só: {NOTHING}
A resposta do usuário volta para você, e aí sim você registra.
<instrucoes-do-agente>
{rules}
</instrucoes-do-agente>"
        ));
    }
    parts.push(tasks::open_list(session_number, open));
    parts.join("\n\n")
}

/// Vai para o agente da conversa quando é ele que faz as tarefas do Divisor (Executar sozinho desligado).
pub fn handoff(keys: &[String]) -> String {
    let keys: Vec<String> = keys.iter().map(|k| format!("`{k}`")).collect();
    format!(
        "O Divisor já analisou este pedido e registrou as tarefas dele: {}. Elas já estão em andamento no to-do. Faça-as agora, você mesmo, nesta conversa, nesta ordem, uma de cada vez, e conclua cada uma ao terminar, com a mesma chave. Não crie outra tarefa para o que elas já cobrem.",
        keys.join(", ")
    )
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

/// O texto é só o aviso de que não há o que registrar.
pub fn is_nothing(text: &str) -> bool {
    let bare = |s: &str| s.trim().trim_matches(['.', '*', '"', '`']).to_lowercase();
    bare(text) == bare(NOTHING)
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
    fn regras_fixas_vao_com_qualquer_prompt() {
        let text = instructions("divida do meu jeito", Some("pergunte antes"), false, 1, 3, &[]);
        assert!(!text.contains("rodam ao mesmo tempo"));
        assert!(instructions("p", None, false, 4, 3, &[]).contains("Até 4 tarefas"));
        assert!(text.starts_with("divida do meu jeito\n\n"));
        assert!(text.contains("<terra-tarefa>{\"acao\":\"criar\""));
        assert!(!text.contains("\"acao\":\"concluir\""));
        assert!(text.contains("<instrucoes-do-agente>\npergunte antes"));
        assert!(text.contains("Sessão 3. Tarefas abertas:\n  (nenhuma)"));
    }

    #[test]
    fn uma_tarefa_por_mudanca_com_qualquer_prompt_e_limite() {
        for parallel in [1, 3] {
            let text = instructions("junte tudo numa tarefa", None, false, parallel, 1, &[]);
            assert!(text.contains("Uma tarefa por mudança que dá para entregar e conferir sozinha"));
            assert!(text.contains("não é motivo para juntar"));
            assert!(text.contains("\"depois\":[\"chave-da-outra\"]"));
            assert!(text.contains("só quando o pedido continua ou corrige a mesma mudança"));
            assert!(!text.contains("Junte numa tarefa só"));
        }
    }

    #[test]
    fn no_yolo_o_agente_nao_pergunta() {
        let text = instructions("p", Some("pergunte antes"), true, 1, 1, &[]);
        assert!(text.contains("modo YoLo"));
        assert!(!text.contains("pergunte antes"));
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
        // Depois que o agente roda, já está na sessão dele.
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

    #[test]
    fn agente_recebe_as_tarefas_na_ordem() {
        assert!(handoff(&["b".into(), "a".into()]).contains("tarefas dele: `b`, `a`."));
    }

    #[test]
    fn aviso_de_nada_a_registrar() {
        assert!(is_nothing("Sem atualizações."));
        assert!(is_nothing(" **sem atualizações** "));
        assert!(!is_nothing("Sem atualizações no banco, mas registrei a tela."));
    }
}
