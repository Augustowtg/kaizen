use std::path::Path;

use serde::{Deserialize, Serialize};

use super::agy::Agy;
use super::claude::Claude;
use super::event::AgentEvent;
use super::opencode::OpenCode;
use super::splitter::SplitterOptions;
use super::usage::{Tokens, Window};

/// Modo de permissão YoLo: executa tudo sem pedir permissão e, se houver dúvida,
/// segue com a opção recomendada. Cada adaptador traduz para a flag da própria CLI.
pub const YOLO: &str = "yolo";

/// Vai junto do pedido no modo YoLo, depois das instruções do Terra.
pub const YOLO_INSTRUCTIONS: &str = "Modo YoLo: o usuário autorizou executar tudo sem perguntar. Não peça confirmação e não pare para tirar dúvidas. Quando houver uma decisão em aberto, escolha a opção recomendada (se nenhuma for, a mais segura e fácil de desfazer) e siga em frente. Isso vale também para instruções acima que mandem perguntar ou esperar resposta antes de executar. No final, liste o que você assumiu.";

/// Opções de uma execução, vindas do input do usuário.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunOptions {
    pub permission_mode: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    /// Instruções do Terra mandadas antes do prompt (não vão para o histórico).
    pub instructions: Option<String>,
    /// Pede à CLI o que os subagentes escrevem, além das ferramentas que usam (tasks do executor).
    #[serde(skip)]
    pub subagent_text: bool,
    /// Passa o pedido pelo Divisor antes do agente. `None` = direto para o agente.
    pub splitter: Option<SplitterOptions>,
    /// Só lê o projeto, seja qual for o modo de permissão (Divisor).
    #[serde(skip)]
    pub read_only: bool,
}

impl RunOptions {
    pub fn model(&self) -> Option<&str> {
        self.model.as_deref().filter(|s| !s.is_empty())
    }
    pub fn effort(&self) -> Option<&str> {
        self.effort.as_deref().filter(|s| !s.is_empty())
    }
    pub fn permission_mode(&self) -> Option<&str> {
        self.permission_mode.as_deref().filter(|s| !s.is_empty())
    }
    pub fn instructions(&self) -> Option<&str> {
        self.instructions.as_deref().map(str::trim).filter(|s| !s.is_empty())
    }
    pub fn yolo(&self) -> bool {
        self.permission_mode() == Some(YOLO)
    }
    /// Instruções do Terra, depois as `extra` (ex.: tarefas) e, no modo YoLo, as do YoLo.
    pub fn full_instructions(&self, extra: Option<&str>) -> Option<String> {
        let yolo = self.yolo().then_some(YOLO_INSTRUCTIONS);
        let parts: Vec<&str> = self.instructions().into_iter().chain(extra).chain(yolo).collect();
        (!parts.is_empty()).then(|| parts.join("

"))
    }
}

/// Modelo que a CLI oferece. Uma família pode ter várias versões (Opus 5.6, 5.5, 4.8…).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Model {
    /// Valor mandado para a CLI no `--model`.
    pub id: String,
    /// Nome dado pela CLI (ex.: "Opus 5.5"). `None` = a interface monta a partir do id.
    pub name: Option<String>,
    /// Versão para a qual um apelido aponta agora (`opus` → `claude-opus-5-5`).
    pub resolved: Option<String>,
    /// Esforços que o modelo aceita. `None` = os do provedor; vazio = não tem esse ajuste.
    pub efforts: Option<Vec<String>>,
}

impl Model {
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into(), ..Default::default() }
    }
}

/// Contrato que cada CLI implementa para o Terra conseguir conversar com ela.
pub trait CliAdapter: Send + Sync {
    fn id(&self) -> &'static str;
    fn label(&self) -> &'static str;
    /// Nome do executável procurado no PATH.
    fn binary(&self) -> &'static str;
    /// Argumentos da linha de comando.
    fn args(&self, opts: &RunOptions, resume: Option<&str>, prompt: &str) -> Vec<String>;
    /// `true`: o prompt vai pelo stdin. `false`: já está em `args`.
    fn prompt_on_stdin(&self) -> bool {
        true
    }
    /// Converte uma linha do stdout em zero ou mais eventos.
    fn parse_line(&self, line: &str) -> Vec<AgentEvent>;
    /// Subagente que gerou a linha (id do tool_use que o spawnou). `None` = o agente principal.
    fn parent_of(&self, _line: &str) -> Option<String> {
        None
    }
    /// Tokens (sem cache) que a linha informa, para somar ao gasto.
    fn tokens_of(&self, _line: &str) -> Option<Tokens> {
        None
    }
    /// Cota da conta, da CLI, sem gastar tokens. Vazio = a CLI não informa.
    fn quota(&self, _binary: &Path) -> Result<Vec<Window>, String> {
        Ok(vec![])
    }
    fn permission_modes(&self) -> &'static [&'static str] {
        &[]
    }
    fn default_permission_mode(&self) -> Option<&'static str> {
        None
    }
    /// Níveis de esforço aceitos. Vazio = a CLI não tem esse ajuste.
    fn efforts(&self) -> &'static [&'static str] {
        &[]
    }
    /// Modelos disponíveis. Pode consultar a própria CLI.
    fn models(&self, _binary: &Path) -> Result<Vec<Model>, String> {
        Ok(vec![])
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub installed: bool,
    pub binary_path: Option<String>,
    pub permission_modes: &'static [&'static str],
    pub default_permission_mode: Option<&'static str>,
    pub efforts: &'static [&'static str],
}

pub fn all() -> Vec<Box<dyn CliAdapter>> {
    vec![Box::new(Claude), Box::new(OpenCode), Box::new(Agy)]
}

pub fn find(id: &str) -> Option<Box<dyn CliAdapter>> {
    all().into_iter().find(|a| a.id() == id)
}

pub fn info(a: &dyn CliAdapter) -> AgentInfo {
    let path = which::which(a.binary()).ok();
    AgentInfo {
        id: a.id(),
        label: a.label(),
        installed: path.is_some(),
        binary_path: path.map(|p| p.to_string_lossy().to_string()),
        permission_modes: a.permission_modes(),
        default_permission_mode: a.default_permission_mode(),
        efforts: a.efforts(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn yolo() -> RunOptions {
        RunOptions { permission_mode: Some(YOLO.into()), ..Default::default() }
    }

    #[test]
    fn todas_as_clis_tem_yolo() {
        for a in all() {
            assert!(a.permission_modes().contains(&YOLO), "{} sem YoLo", a.id());
        }
    }

    #[test]
    fn yolo_vira_a_flag_de_cada_cli() {
        let claude = find("claude").unwrap().args(&yolo(), None, "x");
        assert!(claude.contains(&"--dangerously-skip-permissions".into()));
        assert!(!claude.contains(&"--permission-mode".into()));

        let opencode = find("opencode").unwrap().args(&yolo(), None, "x");
        assert!(opencode.contains(&"--auto".into()));

        let agy = find("agy").unwrap().args(&yolo(), None, "x");
        assert!(agy.contains(&"--dangerously-skip-permissions".into()));
        assert!(!agy.contains(&"--mode".into()));
    }

    #[test]
    fn so_leitura_vale_mais_que_o_modo_de_permissao() {
        let opts = RunOptions { read_only: true, ..yolo() };
        let args = |id: &str| find(id).unwrap().args(&opts, None, "x").join(" ");
        assert!(args("claude").contains("--tools Read,Glob,Grep --strict-mcp-config"));
        assert!(args("opencode").contains("--agent plan"));
        assert!(args("agy").contains("--mode plan"));
        for id in ["claude", "opencode", "agy"] {
            assert!(!args(id).contains("--dangerously-skip-permissions") && !args(id).contains("--auto"));
        }
    }

    #[test]
    fn yolo_manda_aceitar_a_recomendada() {
        assert_eq!(yolo().full_instructions(None).as_deref(), Some(YOLO_INSTRUCTIONS));
        let both = RunOptions { instructions: Some("pergunte antes".into()), ..yolo() };
        let text = both.full_instructions(Some("tarefas")).unwrap();
        assert!(text.starts_with("pergunte antes\n\ntarefas\n\nModo YoLo"));
        // Sem YoLo, nada muda.
        let normal = RunOptions { instructions: Some("oi".into()), ..Default::default() };
        assert_eq!(normal.full_instructions(None).as_deref(), Some("oi"));
        assert_eq!(RunOptions::default().full_instructions(None), None);
    }
}
