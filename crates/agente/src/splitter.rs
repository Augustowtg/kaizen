//! Divisor: regras mandadas antes do agente do input.
//!
//! O prompt configurável diz *como* dividir. O que o Terra precisa para funcionar (só leitura,
//! formato dos blocos, quando não registrar) fica aqui e vai sempre junto.
use serde::Deserialize;

use crate::tasks::{self, ListedTodo};

/// O que o Divisor responde quando o pedido não vira tarefa. Não aparece na conversa.
pub const NOTHING: &str = "Sem atualizações.";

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
    open: &[ListedTodo],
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

/// O texto é só o aviso de que não há o que registrar.
pub fn is_nothing(text: &str) -> bool {
    let bare = |s: &str| s.trim().trim_matches(['.', '*', '"', '`']).to_lowercase();
    bare(text) == bare(NOTHING)
}

#[cfg(test)]
mod tests {
    use super::*;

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
