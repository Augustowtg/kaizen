//! Fachada de uso: o único caminho para ler a cota de qualquer provedor.
//! Acha o adaptador pela fachada de provedores e chama o `quota` que a CLI já implementa.
use super::providers_facade;
use super::usage::Window;

/// Cota do provedor `agent`. Vazio = a CLI não informa. Bloqueia: chame fora da thread da interface.
pub fn quota(agent: &str) -> Result<Vec<Window>, String> {
    let (adapter, binary) = providers_facade::resolve(agent)?;
    adapter.quota(&binary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provedor_desconhecido_falha() {
        assert!(quota("nada").unwrap_err().contains("desconhecido"));
    }

    #[test]
    fn passa_pela_fachada_de_provedores() {
        // Sem o executável no PATH, o erro vem da escolha do provedor, não de um adaptador solto.
        let err = quota("claude").err();
        if which::which("claude").is_err() {
            assert!(err.unwrap().contains("não encontrado"));
        }
    }
}
