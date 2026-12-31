//! Chat Teams da CLI: à esquerda, o Geral e os bots; à direita, a conversa
//! do selecionado e o input. O provedor, o modelo e se o bot está ativo
//! ficam na config Teams.

/// Um bot do chat Teams: o id (o que fica salvo na config), o nome e a função.
pub struct Bot {
    pub id: &'static str,
    pub name: &'static str,
    /// Modelo padrão no Claude quando a config não escolhe outro.
    pub model: Option<&'static str>,
    /// Começa desativado quando não há escolha salva.
    pub off: bool,
    pub role: &'static str,
}

pub const BOTS: [Bot; 10] = [
    Bot {
        id: "diretor",
        name: "Diretor",
        model: Some("sonnet"),
        off: false,
        role: "Coordena o time e é o único que recebe as mensagens do chat geral.",
    },
    Bot {
        id: "analista",
        name: "Analista",
        model: Some("opus"),
        off: false,
        role: "Entende o problema antes de alguém mexer no código.",
    },
    Bot {
        id: "seguranca",
        name: "Segurança",
        model: Some("haiku"),
        off: true,
        role: "Revisa o código e as mudanças atrás de vulnerabilidades.",
    },
    Bot {
        id: "desenvolvedor",
        name: "Desenvolvedor",
        model: Some("sonnet"),
        off: false,
        role: "Escreve o código da mudança pedida.",
    },
    Bot {
        id: "tester",
        name: "Tester",
        model: Some("sonnet"),
        off: true,
        role: "Escreve e roda os testes automatizados da mudança.",
    },
    Bot {
        id: "qa",
        name: "QA",
        model: Some("haiku"),
        off: false,
        role: "Valida a entrega como o usuário vai usá-la.",
    },
    Bot {
        id: "deployment",
        name: "Deployment",
        model: None,
        off: true,
        role: "Cuida de publicar: CI, build de release e deploy.",
    },
    Bot {
        id: "versionador",
        name: "Versionador",
        model: Some("haiku"),
        off: false,
        role: "Cuida do git e das versões.",
    },
    Bot {
        id: "revisor",
        name: "Revisor",
        model: Some("sonnet"),
        off: false,
        role: "Revisa o diff atrás de bugs, regressões e regras quebradas.",
    },
    Bot {
        id: "docs",
        name: "Docs",
        model: Some("sonnet"),
        off: false,
        role: "Escreve e mantém a documentação do projeto.",
    },
];

pub const GERAL: &str = "Geral";
const DIRETOR: usize = 0;

/// Os bots citados com `#Nome` (ou `#id`) e a mensagem sem as citações.
/// Sem citação, a lista volta vazia e o Geral fala com o Diretor.
pub fn mentions(message: &str) -> (Vec<usize>, String) {
    let mut targets = Vec::new();
    let mut words = Vec::new();
    for word in message.split_whitespace() {
        let bot = word.strip_prefix('#').and_then(|name| {
            let name = name
                .trim_end_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase();
            BOTS.iter()
                .position(|b| b.name.to_lowercase() == name || b.id == name)
        });
        match bot {
            Some(i) => {
                if !targets.contains(&i) {
                    targets.push(i);
                }
            }
            None => words.push(word),
        }
    }
    (targets, words.join(" "))
}

/// Índice do bot pelo nome ou pelo id. `None` se não existir.
pub fn find_bot(name: &str) -> Option<usize> {
    let key = name.trim().to_lowercase();
    BOTS.iter()
        .position(|b| b.id == key || b.name.to_lowercase() == key)
}

pub fn diretor() -> usize {
    DIRETOR
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cerquilha_escolhe_o_bot_e_tira_a_citacao() {
        let (targets, text) = mentions("#QA confira o login");
        assert_eq!(targets, vec![find_bot("qa").unwrap()]);
        assert_eq!(text, "confira o login");
        let (none, rest) = mentions("revisem o login");
        assert!(none.is_empty());
        assert_eq!(rest, "revisem o login");
    }

    #[test]
    fn bots_padrao_desativados() {
        let off: Vec<&str> = BOTS.iter().filter(|b| b.off).map(|b| b.id).collect();
        assert_eq!(off, ["seguranca", "tester", "deployment"]);
    }
}
