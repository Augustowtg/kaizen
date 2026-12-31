//! Extensões do editor do modo código: uma pasta por extensão em `terraforme\extensions`, com um
//! manifesto que é só configuração (tipos de arquivo, gramática de cores e comandos). Nada daqui é
//! carregado nem executado; as gramáticas vêm embutidas no app e os comandos vão para o terminal.
//!
//! Não confundir com `extensions.rs`, que liga e desliga Plugins e Skills do Claude Code.

use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use crate::shared::error::{AppError, AppResult};

const MANIFEST: &str = "extension.json";
/// Arquivo que marca a extensão como desativada, sem reescrever o manifesto do usuário.
const DISABLED: &str = "disabled";
/// Gramáticas que o editor conhece (`src/app/code/languages.ts`).
const LANGUAGES: [&str; 6] = ["rust", "typescript", "json", "markdown", "html", "css"];

struct Builtin {
    id: &'static str,
    name: &'static str,
    files: &'static [&'static str],
    commands: &'static [(&'static str, &'static str)],
}

/// As extensões que o Terra cria. O `id` é a pasta e também a gramática.
const BUILTINS: [Builtin; 6] = [
    Builtin {
        id: "rust",
        name: "Rust",
        files: &["rs"],
        commands: &[("Executar", "cargo run"), ("Compilar", "cargo build"), ("Testar", "cargo test")],
    },
    Builtin {
        id: "typescript",
        name: "TypeScript",
        files: &["ts", "tsx"],
        // `--no-install`: sem o TypeScript no projeto, o npx não baixa outro pacote no lugar.
        commands: &[("Checar tipos", "npx --no-install tsc --noEmit")],
    },
    Builtin { id: "json", name: "JSON", files: &["json"], commands: &[] },
    Builtin { id: "markdown", name: "Markdown", files: &["md"], commands: &[] },
    Builtin { id: "html", name: "HTML", files: &["html"], commands: &[] },
    Builtin { id: "css", name: "CSS", files: &["css"], commands: &[] },
];

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Command {
    pub label: String,
    pub command: String,
}

#[derive(Debug, Serialize)]
pub struct EditorExtension {
    /// Nome da pasta.
    pub id: String,
    pub name: String,
    pub dir: String,
    /// Tipos de arquivo atendidos, sem o ponto e em minúsculas.
    pub files: Vec<String>,
    pub language: Option<String>,
    pub commands: Vec<Command>,
    pub enabled: bool,
    /// Por que o manifesto não vale.
    pub error: Option<String>,
}

pub struct EditorExtensions {
    dir: PathBuf,
}

impl EditorExtensions {
    /// `root` é a pasta `terraforme`.
    pub fn new(root: &Path) -> Self {
        Self { dir: root.join("extensions") }
    }

    /// Cria as iniciais cuja pasta não existe. Pasta que já existe não é tocada.
    pub fn seed(&self) -> AppResult<()> {
        fs::create_dir_all(&self.dir)?;
        for b in &BUILTINS {
            let dir = self.dir.join(b.id);
            if dir.exists() {
                continue;
            }
            fs::create_dir(&dir)?;
            fs::write(dir.join(MANIFEST), manifest(b))?;
        }
        Ok(())
    }

    /// Todas as extensões instaladas, em ordem de pasta. Manifesto inválido vem com o motivo.
    pub fn list(&self) -> AppResult<Vec<EditorExtension>> {
        self.seed()?;
        let mut list = Vec::new();
        for item in fs::read_dir(&self.dir)? {
            let item = item?;
            if item.path().is_dir() {
                list.push(load(&item.path(), item.file_name().to_string_lossy().to_string()));
            }
        }
        list.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(list)
    }

    pub fn set(&self, id: &str, enabled: bool) -> AppResult<Vec<EditorExtension>> {
        let mut parts = Path::new(id).components();
        let single = matches!((parts.next(), parts.next()), (Some(Component::Normal(_)), None));
        let dir = self.dir.join(id);
        if !single || !dir.is_dir() {
            return Err(AppError(format!("extensão não encontrada: {id}")));
        }
        let marker = dir.join(DISABLED);
        if !enabled {
            fs::write(marker, "")?;
        } else if marker.exists() {
            fs::remove_file(marker)?;
        }
        self.list()
    }
}

fn manifest(b: &Builtin) -> String {
    let commands: Vec<Value> =
        b.commands.iter().map(|(label, command)| serde_json::json!({ "label": label, "command": command })).collect();
    let value = serde_json::json!({ "name": b.name, "files": b.files, "language": b.id, "commands": commands });
    format!("{value:#}\n")
}

fn load(dir: &Path, id: String) -> EditorExtension {
    let builtin = BUILTINS.iter().find(|b| b.id == id);
    let mut ext = EditorExtension {
        name: builtin.map_or_else(|| id.clone(), |b| b.name.to_string()),
        dir: dir.display().to_string(),
        files: Vec::new(),
        language: None,
        commands: Vec::new(),
        enabled: !dir.join(DISABLED).exists(),
        error: None,
        id,
    };
    ext.error = read(&dir.join(MANIFEST), &mut ext).err();
    if ext.error.is_some() {
        ext.commands.clear();
        // Sem os tipos no manifesto, as iniciais ainda sabem quais arquivos explicar.
        if ext.files.is_empty() {
            ext.files = builtin.map_or_else(Vec::new, |b| b.files.iter().map(|f| f.to_string()).collect());
        }
    }
    ext
}

fn text(value: Option<&Value>) -> Option<&str> {
    value.and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
}

/// Preenche `ext` com o que der para ler; o primeiro problema invalida o manifesto.
fn read(path: &Path, ext: &mut EditorExtension) -> Result<(), String> {
    let raw = fs::read_to_string(path).map_err(|e| format!("não foi possível ler {MANIFEST}: {e}"))?;
    // O Bloco de Notas e o PowerShell gravam BOM.
    let value: Value =
        serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e| format!("JSON inválido: {e}"))?;

    ext.files = value["files"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| text(Some(f)))
        .map(|f| f.trim_start_matches('.').to_lowercase())
        .collect();
    ext.name = text(value.get("name")).ok_or("falta \"name\"")?.to_string();
    if ext.files.is_empty() {
        return Err("\"files\" precisa de ao menos um tipo de arquivo".into());
    }
    let language = text(value.get("language")).ok_or("falta \"language\"")?;
    if !LANGUAGES.contains(&language) {
        return Err(format!("linguagem de cores desconhecida: {language} (há {})", LANGUAGES.join(", ")));
    }
    ext.language = Some(language.to_string());

    let commands = match value.get("commands") {
        None => return Ok(()),
        Some(v) => v.as_array().ok_or("\"commands\" precisa ser uma lista")?,
    };
    for item in commands {
        let (Some(label), Some(command)) = (text(item.get("label")), text(item.get("command"))) else {
            return Err("cada comando precisa de \"label\" e \"command\"".into());
        };
        // Uma quebra de linha executaria dois comandos com um rótulo só.
        if command.chars().any(char::is_control) {
            return Err(format!("o comando \"{label}\" precisa caber numa linha"));
        }
        ext.commands.push(Command { label: label.to_string(), command: command.to_string() });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(name: &str) -> (EditorExtensions, PathBuf) {
        let root = std::env::temp_dir().join(format!("terra-ext-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        (EditorExtensions::new(&root), root)
    }

    fn get<'a>(list: &'a [EditorExtension], id: &str) -> &'a EditorExtension {
        list.iter().find(|e| e.id == id).unwrap()
    }

    #[test]
    fn cria_as_seis_e_nao_sobrescreve_a_alterada() {
        let (store, root) = setup("seed");
        let list = store.list().unwrap();
        assert_eq!(list.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), [
            "css", "html", "json", "markdown", "rust", "typescript"
        ]);
        assert!(list.iter().all(|e| e.enabled && e.error.is_none()));
        assert_eq!(get(&list, "typescript").files, ["ts", "tsx"]);
        assert_eq!(get(&list, "rust").commands[0].command, "cargo run");

        let file = root.join("extensions/rust/extension.json");
        let mine = "\u{feff}{\"name\":\"Meu Rust\",\"files\":[\".RS\"],\"language\":\"rust\"}";
        fs::write(&file, mine).unwrap();
        fs::remove_dir_all(root.join("extensions/css")).unwrap();
        let list = store.list().unwrap();
        let rust = get(&list, "rust");
        assert_eq!((rust.name.as_str(), rust.files.as_slice(), &rust.error), ("Meu Rust", &["rs".to_string()][..], &None));
        assert!(rust.commands.is_empty());
        assert_eq!(fs::read_to_string(&file).unwrap(), mine);
        assert!(get(&list, "css").error.is_none(), "pasta apagada volta");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn manifesto_invalido_diz_o_motivo_e_guarda_os_tipos() {
        let (store, root) = setup("invalid");
        store.seed().unwrap();
        let put = |id: &str, content: &str| {
            fs::create_dir_all(root.join("extensions").join(id)).unwrap();
            fs::write(root.join("extensions").join(id).join(MANIFEST), content).unwrap();
        };
        put("rust", "{ quebrado");
        put("toml", r#"{"name":"TOML","files":["toml"],"language":"toml"}"#);
        put("duas", r#"{"name":"d","files":["x"],"language":"css","commands":[{"label":"a","command":"b\nc"}]}"#);
        fs::create_dir_all(root.join("extensions/vazia")).unwrap();
        let list = store.list().unwrap();
        assert!(get(&list, "rust").error.as_ref().unwrap().contains("JSON"));
        assert_eq!(get(&list, "rust").files, ["rs"]);
        assert!(get(&list, "toml").error.as_ref().unwrap().contains("desconhecida"));
        assert_eq!(get(&list, "toml").files, ["toml"]);
        assert!(get(&list, "duas").error.is_some() && get(&list, "duas").commands.is_empty());
        assert!(get(&list, "vazia").error.is_some());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn desativar_marca_a_pasta_sem_mexer_no_manifesto() {
        let (store, root) = setup("disable");
        store.seed().unwrap();
        let file = root.join("extensions/html/extension.json");
        let before = fs::read(&file).unwrap();
        assert!(!get(&store.set("html", false).unwrap(), "html").enabled);
        assert!(!get(&EditorExtensions::new(&root).list().unwrap(), "html").enabled);
        assert!(get(&store.set("html", true).unwrap(), "html").enabled);
        assert_eq!(fs::read(&file).unwrap(), before);
        for id in ["", "..", "rust/..", "nada"] {
            assert!(store.set(id, false).is_err(), "{id}");
        }
        let _ = fs::remove_dir_all(root);
    }
}
