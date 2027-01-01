//! Comandos de `/` do chat: os do Kaizen e os que a CLI do provedor já expõe.
//! A função de cada um é da interface; aqui fica o catálogo e o que cada comando faz.

use serde::Serialize;

/// Um comando da lista que abre com `/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlashCommand {
    pub name: String,
    pub description: String,
    /// `true` = o Kaizen trata o comando; `false` = segue para o provedor.
    pub handled: bool,
}

/// Comandos que o Kaizen já trata na interface.
const HANDLED: &[(&str, &str)] = &[
    ("clear", "Começa uma conversa nova"),
    ("model", "Escolhe o modelo e o esforço desta conversa"),
    ("login", "Mostra o login da conta do provedor"),
    ("usage", "Abre a aba Consumo"),
];

/// Catálogo dos comandos do Kaizen, na ordem da lista.
pub fn catalog() -> Vec<SlashCommand> {
    HANDLED
        .iter()
        .map(|(name, description)| SlashCommand {
            name: (*name).into(),
            description: (*description).into(),
            handled: true,
        })
        .collect()
}

/// Nome do comando, sem a `/` e sem os argumentos.
pub fn name_of(input: &str) -> Option<&str> {
    let text = input.trim();
    let rest = text.strip_prefix('/')?;
    let name = rest.split_whitespace().next().unwrap_or("");
    if name.is_empty() { None } else { Some(name) }
}

/// Filtra o catálogo pelo que veio depois da `/`.
pub fn filter(query: &str) -> Vec<SlashCommand> {
    let q = query.trim().trim_start_matches('/').to_lowercase();
    catalog()
        .into_iter()
        .filter(|c| q.is_empty() || c.name.starts_with(&q) || c.description.to_lowercase().contains(&q))
        .collect()
}

/// O Kaizen trata este comando na interface.
pub fn handled(name: &str) -> bool {
    HANDLED.iter().any(|(n, _)| *n == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogo_tem_os_comandos_do_chat() {
        let names: Vec<_> = catalog().into_iter().map(|c| c.name).collect();
        assert_eq!(names, ["clear", "model", "login", "usage"]);
        assert!(handled("clear"));
        assert!(!handled("help"));
    }

    #[test]
    fn filtra_pelo_que_vem_depois_da_barra() {
        let found = filter("/us");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "usage");
        assert_eq!(name_of("/login conta"), Some("login"));
        assert_eq!(name_of("login"), None);
    }
}
