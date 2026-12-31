//! Editor de skill: lê e regrava o `SKILL.md` (frontmatter e corpo) e os outros `.md` da pasta.
//!
//! O frontmatter é editado linha a linha: só `name`, `description` e `version` mudam,
//! o resto (outros campos, comentários, ordem) fica como estava.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::extensions;
use crate::shared::error::{AppError, AppResult};

/// Arquivos maiores que isso ficam fora do editor.
const MAX_FILE: u64 = 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillFile {
    /// Caminho relativo à pasta da skill, com `/`.
    pub path: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillDoc {
    pub dir: String,
    pub name: String,
    pub description: String,
    pub version: String,
    /// Corpo do SKILL.md (depois do frontmatter).
    pub body: String,
    /// Os outros `.md` da pasta.
    pub files: Vec<SkillFile>,
    /// Pasta da skill no disco.
    #[serde(default)]
    pub location: String,
}

pub fn read(data_dir: &Path, dir: &str) -> AppResult<SkillDoc> {
    let root = extensions::skill_path(data_dir, dir)?;
    let text = normalize(&std::fs::read_to_string(root.join("SKILL.md"))?);
    let (front, body) = split(&text);
    let lines: Vec<&str> = front.as_deref().map(|f| f.lines().collect()).unwrap_or_default();
    let mut files = Vec::new();
    collect_md(&root, &root, &mut files)?;
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(SkillDoc {
        dir: dir.to_string(),
        name: get_value(&lines, "name", 0).unwrap_or_default(),
        description: get_value(&lines, "description", 0).unwrap_or_default(),
        version: get_value(&lines, "version", 0)
            .or_else(|| nested_block(&lines, "metadata").and_then(|(s, e)| get_value(&lines[s..e], "version", 1)))
            .unwrap_or_default(),
        body: body.to_string(),
        files,
        location: root.to_string_lossy().to_string(),
    })
}

pub fn save(data_dir: &Path, doc: &SkillDoc) -> AppResult<SkillDoc> {
    let root = extensions::skill_path(data_dir, &doc.dir)?;
    let skill_md = root.join("SKILL.md");
    let original = std::fs::read_to_string(&skill_md)?;
    let crlf = original.contains("\r\n");
    let text = normalize(&original);
    let (front, _) = split(&text);
    let mut lines: Vec<String> = front.as_deref().map(|f| f.lines().map(String::from).collect()).unwrap_or_default();

    set_value(&mut lines, "name", Some(doc.name.trim()));
    set_value(&mut lines, "description", Some(doc.description.trim()));
    let version = doc.version.trim();
    let nested = {
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        get_value(&refs, "version", 0).is_none()
            && nested_block(&refs, "metadata").is_some_and(|(s, e)| find_key(&refs[s..e], "version", 1).is_some())
    };
    if nested {
        set_nested_version(&mut lines, version);
    } else {
        set_value(&mut lines, "version", (!version.is_empty()).then_some(version));
    }

    let body = doc.body.strip_prefix('\n').unwrap_or(&doc.body);
    let out = format!("---\n{}\n---\n{}", lines.join("\n"), body);
    write_text(&skill_md, &out, crlf)?;

    for f in &doc.files {
        let path = file_path(&root, &f.path)?;
        let current = std::fs::read_to_string(&path)?;
        if normalize(&current) != normalize(&f.content) {
            write_text(&path, &normalize(&f.content), current.contains("\r\n"))?;
        }
    }
    read(data_dir, &doc.dir)
}

// ---------- arquivos ----------

fn normalize(s: &str) -> String {
    s.replace("\r\n", "\n")
}

fn write_text(path: &Path, text: &str, crlf: bool) -> AppResult<()> {
    let text = if crlf { text.replace('\n', "\r\n") } else { text.to_string() };
    let tmp = path.with_extension("terra-tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Os `.md` da pasta (menos o SKILL.md da raiz), em qualquer subpasta.
fn collect_md(root: &Path, dir: &Path, out: &mut Vec<SkillFile>) -> AppResult<()> {
    for entry in std::fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() {
            let name = entry.file_name();
            if !name.to_string_lossy().starts_with('.') && name != "node_modules" {
                collect_md(root, &path, out)?;
            }
            continue;
        }
        let is_md = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("md"));
        if !kind.is_file() || !is_md || (dir == root && entry.file_name() == "SKILL.md") {
            continue;
        }
        if entry.metadata().map_or(true, |m| m.len() > MAX_FILE) {
            continue;
        }
        let Ok(content) = std::fs::read_to_string(&path) else { continue };
        let rel = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        out.push(SkillFile { path: rel, content: normalize(&content) });
    }
    Ok(())
}

/// Caminho de um `.md` da skill, sem deixar sair da pasta dela.
fn file_path(root: &Path, rel: &str) -> AppResult<PathBuf> {
    let bad = rel.is_empty()
        || rel.split(['/', '\\']).any(|p| p.is_empty() || p == "." || p == "..")
        || rel.contains(':')
        || !rel.to_lowercase().ends_with(".md")
        || rel.eq_ignore_ascii_case("SKILL.md");
    let path = root.join(rel);
    if bad || !path.is_file() {
        return Err(AppError(format!("arquivo inválido na skill: {rel}")));
    }
    Ok(path)
}

// ---------- frontmatter ----------

/// Separa o frontmatter (sem os `---`) do corpo.
fn split(text: &str) -> (Option<String>, &str) {
    let Some(rest) = text.strip_prefix("---\n") else { return (None, text) };
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end() == "---" {
            let front = rest[..offset].trim_end_matches('\n').to_string();
            return (Some(front), &rest[offset + line.len()..]);
        }
        offset += line.len();
    }
    (None, text)
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// Linha de `key:` com exatamente `indent` espaços.
fn find_key(lines: &[&str], key: &str, indent: usize) -> Option<usize> {
    lines.iter().position(|l| {
        indent_of(l) == indent && l.trim_start().strip_prefix(key).is_some_and(|r| r.starts_with(':'))
    })
}

/// Fim (exclusivo) do valor que começa na linha `i`: as linhas seguintes mais indentadas ou vazias.
fn value_end(lines: &[&str], i: usize) -> usize {
    let base = indent_of(lines[i]);
    let mut end = i + 1;
    let mut last = i + 1;
    while end < lines.len() {
        let l = lines[end];
        if l.trim().is_empty() {
            end += 1;
            continue;
        }
        if indent_of(l) <= base {
            break;
        }
        end += 1;
        last = end;
    }
    last
}

/// Linhas de dentro de um bloco `key:` da raiz (ex.: `metadata:`).
fn nested_block(lines: &[&str], key: &str) -> Option<(usize, usize)> {
    let i = find_key(lines, key, 0)?;
    let end = value_end(lines, i);
    let first = lines[i + 1..end].iter().find(|l| !l.trim().is_empty())?;
    (indent_of(first) > 0).then_some((i + 1, end))
}

fn get_value(lines: &[&str], key: &str, min_indent: usize) -> Option<String> {
    let indent = if min_indent == 0 {
        0
    } else {
        lines.iter().find(|l| !l.trim().is_empty()).map(|l| indent_of(l))?
    };
    let i = find_key(lines, key, indent)?;
    let end = value_end(lines, i);
    let head = lines[i].trim_start()[key.len() + 1..].trim();
    let rest: Vec<&str> = lines[i + 1..end].iter().map(|l| l.trim()).collect();
    Some(parse_scalar(head, &rest))
}

fn parse_scalar(head: &str, rest: &[&str]) -> String {
    if head.starts_with('|') || head.starts_with('>') {
        let sep = if head.starts_with('|') { "\n" } else { " " };
        return rest.iter().filter(|l| !l.is_empty()).copied().collect::<Vec<_>>().join(sep);
    }
    let joined = std::iter::once(head).chain(rest.iter().copied()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
    if joined.starts_with('"') {
        return serde_json::from_str::<String>(&joined).unwrap_or_else(|_| joined.trim_matches('"').to_string());
    }
    if let Some(inner) = joined.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
        return inner.replace("''", "'");
    }
    // Comentário no fim de um valor simples.
    match joined.find(" #") {
        Some(i) => joined[..i].trim_end().to_string(),
        None => joined,
    }
}

/// Valor em YAML: simples quando dá, entre aspas quando precisa.
fn yaml_scalar(v: &str) -> String {
    let special = v.is_empty()
        || v.contains(": ")
        || v.contains(" #")
        || v.ends_with(':')
        || v.contains('\n')
        || v.starts_with([
            '"', '\'', '-', '?', ':', ',', '[', ']', '{', '}', '#', '&', '*', '!', '|', '>', '%', '@', '`', ' ',
        ])
        || v.ends_with(' ')
        || matches!(v.to_lowercase().as_str(), "true" | "false" | "yes" | "no" | "null" | "~" | "on" | "off")
        || v.parse::<f64>().is_ok();
    if special {
        serde_json::to_string(v).unwrap_or_else(|_| format!("\"{v}\""))
    } else {
        v.to_string()
    }
}

fn set_value(lines: &mut Vec<String>, key: &str, value: Option<&str>) {
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let found = find_key(&refs, key, 0).map(|i| (i, value_end(&refs, i)));
    let new = value.map(|v| format!("{key}: {}", yaml_scalar(v)));
    match (found, new) {
        (Some((i, end)), Some(line)) => {
            lines.splice(i..end, [line]);
        }
        (Some((i, end)), None) => {
            lines.drain(i..end);
        }
        (None, Some(line)) => lines.push(line),
        (None, None) => {}
    }
}

fn set_nested_version(lines: &mut Vec<String>, value: &str) {
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let Some((s, e)) = nested_block(&refs, "metadata") else { return };
    let indent = refs[s..e].iter().find(|l| !l.trim().is_empty()).map_or(2, |l| indent_of(l));
    let Some(rel) = find_key(&refs[s..e], "version", indent) else { return };
    let i = s + rel;
    let end = s + value_end(&refs[s..e], rel);
    if value.is_empty() {
        lines.drain(i..end);
    } else {
        lines.splice(i..end, [format!("{}version: {}", " ".repeat(indent), yaml_scalar(value))]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(s: &str) -> Vec<String> {
        s.lines().map(String::from).collect()
    }

    #[test]
    fn splits_frontmatter() {
        let (front, body) = split("---\nname: a\n---\n# Corpo\n");
        assert_eq!(front.as_deref(), Some("name: a"));
        assert_eq!(body, "# Corpo\n");
        assert_eq!(split("# sem frontmatter").0, None);
    }

    #[test]
    fn reads_values() {
        let l = ["name: x", "description: >", "  linha um", "  linha dois", "version: \"1.0\"", "other: y"];
        assert_eq!(get_value(&l, "description", 0).as_deref(), Some("linha um linha dois"));
        assert_eq!(get_value(&l, "version", 0).as_deref(), Some("1.0"));
        assert_eq!(get_value(&l, "name", 0).as_deref(), Some("x"));
    }

    #[test]
    fn edits_keep_other_keys() {
        let mut l = lines("name: x\ndescription: >\n  velho\n  texto\nallowed-tools: Read");
        set_value(&mut l, "description", Some("novo: com dois pontos"));
        set_value(&mut l, "version", Some("1.2"));
        assert_eq!(l, lines("name: x\ndescription: \"novo: com dois pontos\"\nallowed-tools: Read\nversion: \"1.2\""));
        set_value(&mut l, "version", None);
        assert_eq!(l.len(), 3);
    }

    #[test]
    fn read_and_save_on_disk() {
        let base = std::env::temp_dir().join(format!("terra-skill-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let skill = base.join("claude").join("skills").join("minha");
        std::fs::create_dir_all(skill.join("refs")).unwrap();
        std::fs::write(
            skill.join("SKILL.md"),
            "---\r\nname: minha\r\ndescription: velha\r\nallowed-tools: Read, Grep\r\n# comentário\r\n---\r\n# Corpo\r\n",
        )
        .unwrap();
        std::fs::write(skill.join("refs").join("guia.md"), "antigo\n").unwrap();
        // Só este teste usa CLAUDE_CONFIG_DIR.
        unsafe { std::env::set_var("CLAUDE_CONFIG_DIR", base.join("claude")) };
        let data = base.join("data");

        let mut doc = read(&data, "minha").unwrap();
        assert_eq!((doc.name.as_str(), doc.description.as_str(), doc.version.as_str()), ("minha", "velha", ""));
        assert_eq!(doc.body, "# Corpo\n");
        assert_eq!(doc.files.len(), 1);
        assert_eq!(doc.files[0].path, "refs/guia.md");

        doc.description = "nova: descrição".into();
        doc.version = "1.0.0".into();
        doc.body = "# Corpo novo\n".into();
        doc.files[0].content = "novo\n".into();
        let saved = save(&data, &doc).unwrap();
        assert_eq!(saved.version, "1.0.0");

        let text = std::fs::read_to_string(skill.join("SKILL.md")).unwrap();
        assert_eq!(
            text,
            "---\r\nname: minha\r\ndescription: \"nova: descrição\"\r\nallowed-tools: Read, Grep\r\n# comentário\r\nversion: 1.0.0\r\n---\r\n# Corpo novo\r\n"
        );
        assert_eq!(std::fs::read_to_string(skill.join("refs").join("guia.md")).unwrap(), "novo\n");

        // Arquivo fora da pasta é recusado.
        doc.files[0].path = "../fora.md".into();
        assert!(save(&data, &doc).is_err());
        unsafe { std::env::remove_var("CLAUDE_CONFIG_DIR") };
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn nested_version() {
        let mut l = lines("name: x\nmetadata:\n  version: 0.1.0\n  author: a");
        set_nested_version(&mut l, "0.2.0");
        assert_eq!(l, lines("name: x\nmetadata:\n  version: 0.2.0\n  author: a"));
    }
}
