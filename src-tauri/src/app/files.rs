//! Arquivos do workspace para o modo código: árvore, leitura e gravação, sempre dentro da pasta dele.

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Component, Path, PathBuf};

use ignore::gitignore::{Gitignore, GitignoreBuilder};
use serde::Serialize;

use crate::shared::error::{AppError, AppResult};

/// Acima disto o arquivo não abre no editor.
const MAX_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug, Serialize)]
pub struct Entry {
    pub name: String,
    /// Relativo ao workspace, com `/`.
    pub path: String,
    pub dir: bool,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum FileContent {
    /// `version` identifica o conteúdo lido; a gravação confere se o disco ainda é o mesmo.
    Text { content: String, version: String },
    Binary,
    TooLarge { size: u64 },
}

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum Written {
    Saved { version: String },
    /// O disco mudou (ou o arquivo sumiu) depois da leitura: nada foi gravado.
    Conflict,
}

/// Caminho absoluto de `rel` dentro de `root`. Recusa `..`, caminho absoluto e link que saia da pasta.
fn resolve(root: &Path, rel: &str) -> AppResult<PathBuf> {
    let rel = Path::new(rel);
    if !rel.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err("caminho fora do workspace".into());
    }
    let root = root.canonicalize()?;
    let full = root.join(rel);
    // O arquivo pode não existir mais: confere o primeiro pedaço do caminho que existe.
    let existing = full.ancestors().find(|p| p.symlink_metadata().is_ok()).unwrap_or(&root);
    if !existing.canonicalize()?.starts_with(&root) {
        return Err("caminho fora do workspace".into());
    }
    Ok(full)
}

/// Regras do `.gitignore` que valem para os filhos de `dir`, da pasta mais funda para a mais rasa.
/// Funciona com ou sem repositório git; dentro de um, inclui as pastas acima do workspace.
fn ignore_rules(root: &Path, dir: &Path) -> Vec<Gitignore> {
    let top = root.ancestors().find(|p| p.join(".git").exists()).unwrap_or(root);
    let mut rules = Vec::new();
    for base in dir.ancestors() {
        let mut builder = GitignoreBuilder::new(base);
        // A que vem depois ganha: o .gitignore vale mais que o info/exclude.
        if base == top {
            builder.add(base.join(".git").join("info").join("exclude"));
        }
        builder.add(base.join(".gitignore"));
        if let Ok(rule) = builder.build() {
            rules.push(rule);
        }
        if base == top {
            break;
        }
    }
    rules
}

fn ignored(rules: &[Gitignore], path: &Path, is_dir: bool) -> bool {
    rules
        .iter()
        .map(|r| r.matched(path, is_dir))
        .find(|m| !m.is_none())
        .is_some_and(|m| m.is_ignore())
}

/// Um nível da árvore: pastas primeiro, sem `.git` e sem o que o `.gitignore` exclui.
pub fn list(root: &Path, rel: &str) -> AppResult<Vec<Entry>> {
    resolve(root, rel)?;
    // Sem canonicalizar, para as regras acima do workspace compararem o mesmo tipo de caminho.
    let dir = root.join(rel);
    let rules = ignore_rules(root, &dir);
    let mut entries = Vec::new();
    for item in fs::read_dir(&dir)? {
        let item = item?;
        let name = item.file_name().to_string_lossy().to_string();
        let path = item.path();
        let is_dir = path.is_dir();
        if name == ".git" || ignored(&rules, &path, is_dir) {
            continue;
        }
        let child = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
        entries.push(Entry { name, path: child, dir: is_dir });
    }
    entries.sort_by_cached_key(|e| (!e.dir, e.name.to_lowercase()));
    Ok(entries)
}

fn version(bytes: &[u8]) -> String {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    format!("{:x}-{:x}", bytes.len(), h.finish())
}

pub fn read(root: &Path, rel: &str) -> AppResult<FileContent> {
    let path = resolve(root, rel)?;
    let meta = fs::metadata(&path)?;
    if !meta.is_file() {
        return Err("não é um arquivo".into());
    }
    if meta.len() > MAX_BYTES {
        return Ok(FileContent::TooLarge { size: meta.len() });
    }
    let bytes = fs::read(&path)?;
    let version = version(&bytes);
    Ok(match String::from_utf8(bytes) {
        Ok(content) if !content.contains('\0') => FileContent::Text { content, version },
        _ => FileContent::Binary,
    })
}

/// Grava se o disco ainda tem a versão `expected`; com `force`, grava de qualquer jeito.
pub fn write(root: &Path, rel: &str, content: &str, expected: &str, force: bool) -> AppResult<Written> {
    let path = resolve(root, rel)?;
    if !force {
        match fs::read(&path) {
            Ok(bytes) if version(&bytes) == expected => {}
            Ok(_) => return Ok(Written::Conflict),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Written::Conflict),
            Err(e) => return Err(e.into()),
        }
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&path, content).map_err(|e| AppError(format!("não foi possível salvar {rel}: {e}")))?;
    Ok(Written::Saved { version: version(content.as_bytes()) })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pasta temporária própria de cada teste, apagada no fim.
    struct Temp(PathBuf);

    impl Temp {
        fn new(name: &str) -> Temp {
            let dir = std::env::temp_dir().join(format!("terra-files-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Temp(dir)
        }
        fn put(&self, rel: &str, content: &[u8]) {
            let path = self.0.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn names(root: &Path, rel: &str) -> Vec<String> {
        list(root, rel).unwrap().into_iter().map(|e| e.path).collect()
    }

    #[test]
    fn arvore_esconde_gitignore_e_git_sem_repositorio() {
        let t = Temp::new("tree");
        t.put(".gitignore", b"target/\n*.log\n!keep.log\n");
        t.put("target/debug/x", b"");
        t.put(".git/config", b"");
        t.put("a.log", b"");
        t.put("keep.log", b"");
        t.put("src/main.rs", b"");
        t.put("src/.gitignore", b"gen.rs\n");
        t.put("src/gen.rs", b"");
        t.put("src/b.log", b"");
        assert_eq!(names(&t.0, ""), ["src", ".gitignore", "keep.log"]);
        assert_eq!(names(&t.0, "src"), ["src/.gitignore", "src/main.rs"]);
    }

    #[test]
    fn caminho_nao_sai_do_workspace() {
        let t = Temp::new("escape");
        t.put("ws/a.txt", b"a");
        t.put("fora.txt", b"segredo");
        let root = t.0.join("ws");
        assert!(read(&root, "../fora.txt").is_err());
        assert!(read(&root, t.0.join("fora.txt").to_str().unwrap()).is_err());
        assert!(write(&root, "../novo.txt", "x", "", true).is_err());
        assert!(list(&root, "..").is_err());
        assert!(!t.0.join("novo.txt").exists());
    }

    #[test]
    fn gravar_nao_passa_por_cima_de_mudanca_no_disco() {
        let t = Temp::new("write");
        t.put("a.rs", b"um");
        let FileContent::Text { content, version } = read(&t.0, "a.rs").unwrap() else { panic!("texto") };
        assert_eq!(content, "um");
        t.put("a.rs", b"do agente");
        assert!(matches!(write(&t.0, "a.rs", "meu", &version, false).unwrap(), Written::Conflict));
        assert_eq!(fs::read(t.0.join("a.rs")).unwrap(), b"do agente");
        let Written::Saved { version } = write(&t.0, "a.rs", "meu", &version, true).unwrap() else { panic!("forçado") };
        assert!(matches!(write(&t.0, "a.rs", "meu 2", &version, false).unwrap(), Written::Saved { .. }));
        fs::remove_file(t.0.join("a.rs")).unwrap();
        assert!(matches!(write(&t.0, "a.rs", "x", &version, false).unwrap(), Written::Conflict));
    }

    #[test]
    fn binario_e_grande_nao_abrem() {
        let t = Temp::new("binary");
        t.put("bin", b"a\0b");
        t.put("latin1", &[0x61, 0xe7]);
        t.put("big", &vec![b'a'; MAX_BYTES as usize + 1]);
        assert!(matches!(read(&t.0, "bin").unwrap(), FileContent::Binary));
        assert!(matches!(read(&t.0, "latin1").unwrap(), FileContent::Binary));
        assert!(matches!(read(&t.0, "big").unwrap(), FileContent::TooLarge { .. }));
    }
}
