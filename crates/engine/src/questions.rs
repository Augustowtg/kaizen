//! Protocolo de perguntas entre o agente e o Terra.
//!
//! O agente escreve blocos `<terra-pergunta>{json}</terra-pergunta>` no texto da resposta.
//! O Terra tira os blocos da conversa e mostra cada pergunta como um cartão para o usuário
//! responder (aceitar/não aceitar, escolher uma opção ou várias, ou escrever outra resposta).
use serde::Deserialize;

use terra_cli::event::{AgentEvent, QuestionOption};

const OPEN: &str = "<terra-pergunta>";
const CLOSE: &str = "</terra-pergunta>";
/// Rótulo padrão da opção com campo livre.
pub const DEFAULT_OTHER: &str = "Outro";

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Tipo {
    /// Aceitar ou não aceitar.
    Confirmar,
    /// Uma opção (ou várias, com `multipla`).
    Escolha,
}

#[derive(Debug, Clone, Deserialize)]
struct Opcao {
    rotulo: String,
    #[serde(default)]
    descricao: Option<String>,
    #[serde(default)]
    recomendada: bool,
}

/// `"outro": "Outro provedor"` muda o rótulo do campo livre; `"outro": false` tira ele.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum Outro {
    Ligado(bool),
    Rotulo(String),
}

#[derive(Debug, Clone, Deserialize)]
struct Bloco {
    #[serde(default)]
    id: String,
    tipo: Tipo,
    pergunta: String,
    #[serde(default)]
    detalhe: Option<String>,
    #[serde(default)]
    opcoes: Vec<Opcao>,
    #[serde(default)]
    multipla: bool,
    #[serde(default)]
    outro: Option<Outro>,
}

pub fn has_block(text: &str) -> bool {
    text.contains(OPEN)
}

/// Separa os blocos do texto: devolve o texto sem eles e as perguntas lidas (ou o erro de cada bloco).
pub fn extract(text: &str) -> (String, Vec<Result<AgentEvent, String>>) {
    let mut clean = String::new();
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(OPEN) {
        let after = &rest[start + OPEN.len()..];
        let Some(end) = after.find(CLOSE) else { break };
        clean.push_str(&rest[..start]);
        let body = terra_agente::tasks::strip_fence(after[..end].trim());
        found.push(
            serde_json::from_str::<Bloco>(body)
                .map_err(|e| format!("bloco de pergunta inválido: {e}"))
                .and_then(|b| to_event(b, found.len())),
        );
        rest = &after[end + CLOSE.len()..];
    }
    clean.push_str(rest);
    (terra_agente::tasks::tidy(&clean), found)
}

fn to_event(b: Bloco, index: usize) -> Result<AgentEvent, String> {
    let question = b.pergunta.trim().to_string();
    if question.is_empty() {
        return Err("pergunta sem texto".into());
    }
    let options: Vec<QuestionOption> = b
        .opcoes
        .into_iter()
        .filter(|o| !o.rotulo.trim().is_empty())
        .map(|o| QuestionOption {
            label: o.rotulo.trim().into(),
            description: o.descricao.map(|d| d.trim().to_string()).filter(|d| !d.is_empty()),
            recommended: o.recomendada,
        })
        .collect();
    let other = match b.outro {
        Some(Outro::Ligado(false)) => None,
        Some(Outro::Rotulo(r)) if !r.trim().is_empty() => Some(r.trim().to_string()),
        _ => Some(DEFAULT_OTHER.to_string()),
    };
    let (mode, options, multiple, other) = match b.tipo {
        Tipo::Confirmar => ("confirm", vec![], false, None),
        Tipo::Escolha => {
            if options.is_empty() && other.is_none() {
                return Err(format!("a pergunta \"{question}\" não tem opções"));
            }
            ("choice", options, b.multipla, other)
        }
    };
    let id = b.id.trim();
    Ok(AgentEvent::Question {
        question_id: if id.is_empty() { format!("p{}", index + 1) } else { id.to_string() },
        mode: mode.into(),
        question,
        detail: b.detalhe.map(|d| d.trim().to_string()).filter(|d| !d.is_empty()),
        options,
        multiple,
        other,
    })
}

/// Regras de perguntas mandadas junto de cada mensagem.
pub fn instructions() -> String {
    [
        "Perguntas ao usuário (Terra):".to_string(),
        "- Quando precisar de uma decisão do usuário, não escreva a pergunta solta no texto nem use a ferramenta AskUserQuestion: escreva um bloco por pergunta. O Terra mostra cada uma como um cartão e devolve as respostas na próxima mensagem.".into(),
        "- Aceitar ou não aceitar (aprovar um plano, uma ação arriscada, uma suposição):".into(),
        format!(r#"{OPEN}{{"id":"<id-curto>","tipo":"confirmar","pergunta":"<pergunta>","detalhe":"<opcional>"}}{CLOSE}"#),
        "- Escolha entre opções (\"multipla\": true quando dá para marcar mais de uma; marque a recomendada):".into(),
        format!(r#"{OPEN}{{"id":"<id-curto>","tipo":"escolha","pergunta":"<pergunta>","multipla":false,"opcoes":[{{"rotulo":"<opção>","descricao":"<opcional>","recomendada":true}},{{"rotulo":"<opção>"}}],"outro":"<rótulo do campo livre, ex.: Outro nome>"}}{CLOSE}"#),
        "  O campo livre deixa o usuário escrever a própria resposta; o rótulo padrão é \"Outro\" e \"outro\": false tira o campo.".into(),
        "- Escreva cada bloco sozinho numa linha, fora de bloco de código. Depois das perguntas, pare e espere as respostas.".into(),
    ]
    .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_confirmacao_e_escolha_multipla() {
        let text = "Antes de seguir:\n\n<terra-pergunta>{\"id\":\"apagar\",\"tipo\":\"confirmar\",\"pergunta\":\"Posso apagar?\"}</terra-pergunta>\n<terra-pergunta>{\"tipo\":\"escolha\",\"pergunta\":\"Quais?\",\"multipla\":true,\"opcoes\":[{\"rotulo\":\"A\",\"recomendada\":true},{\"rotulo\":\"B\"}],\"outro\":\"Outro nome\"}</terra-pergunta>";
        let (clean, qs) = extract(text);
        assert_eq!(clean, "Antes de seguir:");
        assert!(matches!(&qs[0], Ok(AgentEvent::Question { question_id, mode, options, other: None, .. })
            if question_id == "apagar" && mode == "confirm" && options.is_empty()));
        assert!(matches!(&qs[1], Ok(AgentEvent::Question { question_id, mode, multiple: true, options, other: Some(o), .. })
            if question_id == "p2" && mode == "choice" && options.len() == 2 && options[0].recommended && o == "Outro nome"));
    }

    #[test]
    fn outro_padrao_desligado_e_erros() {
        let (_, qs) = extract("<terra-pergunta>{\"tipo\":\"escolha\",\"pergunta\":\"X?\",\"opcoes\":[{\"rotulo\":\"a\"}]}</terra-pergunta>");
        assert!(matches!(&qs[0], Ok(AgentEvent::Question { other: Some(o), multiple: false, .. }) if o == DEFAULT_OTHER));
        let (_, qs) = extract("<terra-pergunta>{\"tipo\":\"escolha\",\"pergunta\":\"X?\",\"opcoes\":[{\"rotulo\":\"a\"}],\"outro\":false}</terra-pergunta>");
        assert!(matches!(&qs[0], Ok(AgentEvent::Question { other: None, .. })));
        let (_, qs) = extract("<terra-pergunta>{\"tipo\":\"escolha\",\"pergunta\":\"X?\",\"outro\":false}</terra-pergunta>");
        assert!(qs[0].is_err());
        let (_, qs) = extract("<terra-pergunta>{oi}</terra-pergunta>");
        assert!(qs[0].is_err());
    }
}
