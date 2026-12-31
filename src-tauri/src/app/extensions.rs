//! Extensões do Claude Code: as padrão do Terra e as que o usuário já tem instaladas.
//!
//! Uma extensão é um conjunto de peças na configuração do usuário do Claude Code:
//! hooks (`settings.json`), servidores MCP (`.claude.json`), plugins (`enabledPlugins`)
//! e skills (`skills/<nome>`). Desativar tira as peças de lá e guarda no Terra;
//! ativar devolve. Plugins usam o próprio liga/desliga do Claude Code.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::cli::process;
use crate::shared::error::{AppError, AppResult};

const STASH_KEY: &str = "extensions";

struct DefaultExt {
    id: &'static str,
    label: &'static str,
    description: &'static str,
    url: &'static str,
    /// Nome que identifica as peças dela (hooks, MCP, skills, plugin).
    marker: &'static str,
    binary: Option<&'static str>,
    /// Comando que liga a extensão no Claude Code quando ainda não há nada guardado.
    setup: Option<&'static [&'static str]>,
}

const DEFAULTS: &[DefaultExt] = &[
    DefaultExt {
        id: "rtk",
        label: "RTK",
        description: "Enxuga a saída dos comandos do agente (60-90% menos tokens)",
        url: "https://github.com/rtk-ai/rtk",
        marker: "rtk",
        binary: Some("rtk"),
        setup: Some(&["init", "-g", "--auto-patch"]),
    },
    DefaultExt {
        id: "graphify",
        label: "Graphify",
        description: "Grafo de conhecimento do projeto, que o agente consulta antes de ler os arquivos",
        url: "https://github.com/Graphify-Labs/graphify",
        marker: "graphify",
        binary: Some("graphify"),
        setup: None,
    },
    DefaultExt {
        id: "headroom",
        label: "Headroom",
        description: "Comprime a saída das ferramentas antes de chegar ao agente, com os originais recuperáveis",
        url: "https://github.com/headroomlabs-ai/headroom",
        marker: "headroom",
        binary: Some("headroom"),
        setup: None,
    },
    DefaultExt {
        id: "ponytail",
        label: "Ponytail",
        description: "Skill que faz o agente escrever menos código, com revisão de diffs e ledger de atalhos",
        url: "https://github.com/dietrichgebert/ponytail",
        marker: "ponytail",
        binary: None,
        setup: None,
    },
    DefaultExt {
        id: "ai-memory",
        label: "ai-memory",
        description: "Memória de longo prazo entre sessões e agentes (MCP e hooks)",
        url: "https://github.com/akitaonrails/ai-memory",
        marker: "ai-memory",
        binary: Some("ai-memory"),
        setup: None,
    },
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Extension {
    pub id: String,
    pub label: String,
    pub description: String,
    pub url: Option<String>,
    /// "default" (catálogo do Terra) ou "user" (achada na configuração do usuário).
    pub origin: &'static str,
    /// Para as do usuário: "skill", "plugin", "mcp" ou "hook".
    pub kind: Option<&'static str>,
    pub installed: bool,
    pub enabled: bool,
    pub can_toggle: bool,
    /// Resumo das peças, ex.: ["9 hooks", "MCP", "6 skills"].
    pub parts: Vec<String>,
    pub note: Option<String>,
    /// Pastas das skills dela (ativas e as guardadas pelo Terra), para abrir no editor.
    pub skills: Vec<String>,
}

/// O que foi tirado da configuração ao desativar, para devolver depois.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Stash {
    hooks: Vec<StashedHook>,
    mcp: BTreeMap<String, Value>,
    skills: Vec<String>,
    plugins: Vec<String>,
}

impl Stash {
    fn is_empty(&self) -> bool {
        self.hooks.is_empty() && self.mcp.is_empty() && self.skills.is_empty() && self.plugins.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StashedHook {
    event: String,
    matcher: Option<Value>,
    hook: Value,
}

/// Peças de uma extensão que estão ativas agora.
#[derive(Default)]
struct Live {
    hooks: usize,
    mcp: Vec<String>,
    skills: Vec<String>,
    plugins_on: Vec<String>,
    plugins_off: Vec<String>,
}

impl Live {
    fn is_active(&self) -> bool {
        self.hooks > 0 || !self.mcp.is_empty() || !self.skills.is_empty() || !self.plugins_on.is_empty()
    }
}

/// Caminhos da configuração do Claude Code (respeita `CLAUDE_CONFIG_DIR`).
struct Paths {
    settings: PathBuf,
    state: PathBuf,
    skills: PathBuf,
    installed_plugins: PathBuf,
    /// Onde o Terra guarda as skills desativadas.
    disabled_skills: PathBuf,
}

impl Paths {
    fn new(data_dir: &Path) -> AppResult<Self> {
        let home = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from)
            .ok_or("pasta do usuário não encontrada")?;
        let (dir, state) = match std::env::var_os("CLAUDE_CONFIG_DIR") {
            Some(d) if !d.is_empty() => {
                let d = PathBuf::from(d);
                (d.clone(), d.join(".claude.json"))
            }
            _ => (home.join(".claude"), home.join(".claude.json")),
        };
        Ok(Self {
            settings: dir.join("settings.json"),
            state,
            skills: dir.join("skills"),
            installed_plugins: dir.join("plugins").join("installed_plugins.json"),
            disabled_skills: data_dir.join("disabled-skills"),
        })
    }
}

/// Pasta de uma skill do usuário: a ativa em `skills/<dir>` ou a desativada guardada no Terra.
pub fn skill_path(data_dir: &Path, dir: &str) -> AppResult<PathBuf> {
    if dir.is_empty() || dir == "." || dir == ".." || dir.contains(['/', '\\', ':']) {
        return Err(AppError(format!("nome de skill inválido: {dir}")));
    }
    let p = Paths::new(data_dir)?;
    [p.skills.join(dir), p.disabled_skills.join(dir)]
        .into_iter()
        .find(|d| d.join("SKILL.md").is_file())
        .ok_or_else(|| AppError(format!("a skill {dir} não foi encontrada")))
}

// ---------- leitura e escrita dos JSON ----------

fn read_json(path: &Path) -> AppResult<Value> {
    match std::fs::read_to_string(path) {
        Ok(s) if s.trim().is_empty() => Ok(json!({})),
        Ok(s) => serde_json::from_str(&s).map_err(|e| AppError(format!("{}: {e}", path.display()))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(json!({})),
        Err(e) => Err(e.into()),
    }
}

/// Grava de forma atômica e, na primeira vez, guarda uma cópia do original em `.terra-backup`.
fn write_json(path: &Path, value: &Value) -> AppResult<()> {
    if path.exists() {
        let backup = path.with_extension(match path.extension() {
            Some(ext) => format!("{}.terra-backup", ext.to_string_lossy()),
            None => "terra-backup".into(),
        });
        if !backup.exists() {
            std::fs::copy(path, &backup)?;
        }
    } else if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("terra-tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(value)? + "\n")?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn obj(v: &mut Value) -> &mut Map<String, Value> {
    if !v.is_object() {
        *v = json!({});
    }
    v.as_object_mut().expect("objeto")
}

// ---------- quem é dono de cada peça ----------

/// `marker` aparece em `text` como palavra (não colado em letras ou números).
fn has_word(text: &str, marker: &str) -> bool {
    let text = text.to_lowercase();
    let bytes = text.as_bytes();
    let mut from = 0;
    while let Some(i) = text[from..].find(marker) {
        let start = from + i;
        let end = start + marker.len();
        let before = start == 0 || !bytes[start - 1].is_ascii_alphanumeric();
        let after = end >= bytes.len() || !bytes[end].is_ascii_alphanumeric();
        if before && after {
            return true;
        }
        from = start + 1;
    }
    false
}

fn hook_command(hook: &Value) -> String {
    hook.get("command").and_then(Value::as_str).unwrap_or_default().to_string()
}

/// Programa que um hook roda, para agrupar os hooks do usuário (ex.: "ai-memory").
fn hook_program(command: &str) -> String {
    let cmd = command.trim();
    let first = if let Some(rest) = cmd.strip_prefix('"') {
        rest.split('"').next().unwrap_or(rest)
    } else {
        cmd.split_whitespace().next().unwrap_or(cmd)
    };
    let name = first.rsplit(['\\', '/']).next().unwrap_or(first);
    let name = name
        .strip_suffix(".exe")
        .or_else(|| name.strip_suffix(".cmd"))
        .or_else(|| name.strip_suffix(".bat"))
        .unwrap_or(name);
    name.to_lowercase()
}

fn skill_matches(dir: &str, marker: &str) -> bool {
    let d = dir.to_lowercase();
    d == marker || d.starts_with(&format!("{marker}-"))
}

fn plugin_name(key: &str) -> &str {
    key.split('@').next().unwrap_or(key)
}

/// Dono de uma peça: id de uma extensão padrão, se alguma reconhece; senão a extensão do usuário.
fn owner_hook(command: &str) -> String {
    DEFAULTS
        .iter()
        .find(|d| has_word(command, d.marker))
        .map(|d| d.id.to_string())
        .unwrap_or_else(|| format!("hook:{}", hook_program(command)))
}
fn owner_mcp(name: &str) -> String {
    DEFAULTS
        .iter()
        .find(|d| has_word(name, d.marker))
        .map(|d| d.id.to_string())
        .unwrap_or_else(|| format!("mcp:{name}"))
}
fn owner_skill(dir: &str) -> String {
    DEFAULTS
        .iter()
        .find(|d| skill_matches(dir, d.marker))
        .map(|d| d.id.to_string())
        .unwrap_or_else(|| format!("skill:{dir}"))
}
fn owner_plugin(key: &str) -> String {
    DEFAULTS
        .iter()
        .find(|d| plugin_name(key).eq_ignore_ascii_case(d.marker))
        .map(|d| d.id.to_string())
        .unwrap_or_else(|| format!("plugin:{key}"))
}

// ---------- estado atual ----------

struct Scan {
    live: BTreeMap<String, Live>,
    /// Descrição das extensões do usuário (skills e plugins).
    descriptions: BTreeMap<String, String>,
}

fn scan(p: &Paths) -> AppResult<Scan> {
    let mut live: BTreeMap<String, Live> = BTreeMap::new();
    let mut descriptions = BTreeMap::new();

    let settings = read_json(&p.settings)?;
    if let Some(events) = settings.get("hooks").and_then(Value::as_object) {
        for groups in events.values() {
            for group in groups.as_array().into_iter().flatten() {
                for hook in group.get("hooks").and_then(Value::as_array).into_iter().flatten() {
                    live.entry(owner_hook(&hook_command(hook))).or_default().hooks += 1;
                }
            }
        }
    }
    let enabled = settings.get("enabledPlugins").and_then(Value::as_object);
    for (key, on) in enabled.into_iter().flatten() {
        let l = live.entry(owner_plugin(key)).or_default();
        if on.as_bool().unwrap_or(false) {
            l.plugins_on.push(key.clone());
        } else {
            l.plugins_off.push(key.clone());
        }
    }
    // Plugins instalados que nunca apareceram em `enabledPlugins` ficam ativos por padrão.
    let installed = read_json(&p.installed_plugins)?;
    for (key, entries) in installed.get("plugins").and_then(Value::as_object).into_iter().flatten() {
        if enabled.is_some_and(|e| e.contains_key(key)) {
            continue;
        }
        live.entry(owner_plugin(key)).or_default().plugins_on.push(key.clone());
        let path = entries
            .as_array()
            .and_then(|a| a.first())
            .and_then(|e| e.get("installPath"))
            .and_then(Value::as_str);
        if let Some(desc) = path.and_then(|dir| plugin_description(Path::new(dir))) {
            descriptions.insert(format!("plugin:{key}"), desc);
        }
    }

    let state = read_json(&p.state)?;
    for name in state.get("mcpServers").and_then(Value::as_object).into_iter().flatten().map(|(k, _)| k) {
        live.entry(owner_mcp(name)).or_default().mcp.push(name.clone());
    }

    for dir in skill_dirs(&p.skills) {
        let id = owner_skill(&dir);
        if id.contains(':') {
            if let Some(desc) = skill_description(&p.skills.join(&dir)) {
                descriptions.insert(id.clone(), desc);
            }
        }
        live.entry(id).or_default().skills.push(dir);
    }

    Ok(Scan { live, descriptions })
}

/// Pastas de skill do usuário. `synced` é do app do Claude e fica de fora.
fn skill_dirs(root: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join("SKILL.md").is_file())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n != "synced")
        .collect();
    out.sort();
    out
}

fn skill_description(dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join("SKILL.md")).ok()?;
    let front = text.strip_prefix("---")?.split("\n---").next()?;
    let line = front.lines().find_map(|l| l.trim().strip_prefix("description:"))?;
    let desc = line.trim().trim_matches(['"', '\'']).to_string();
    Some(short(&desc))
}

fn plugin_description(dir: &Path) -> Option<String> {
    let v = read_json(&dir.join(".claude-plugin").join("plugin.json")).ok()?;
    v.get("description").and_then(Value::as_str).map(short)
}

fn short(s: &str) -> String {
    let first = s.split(". ").next().unwrap_or(s).trim();
    if first.chars().count() > 160 {
        format!("{}…", first.chars().take(157).collect::<String>())
    } else {
        first.to_string()
    }
}

fn load_stash(conn: &Connection) -> AppResult<BTreeMap<String, Stash>> {
    let raw: Option<String> = conn
        .query_row("SELECT value FROM settings WHERE key = ?1", [STASH_KEY], |r| r.get(0))
        .optional()?;
    Ok(raw.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
}

fn save_stash(conn: &Connection, stash: &BTreeMap<String, Stash>) -> AppResult<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![STASH_KEY, serde_json::to_string(stash)?],
    )?;
    Ok(())
}

fn parts(live: &Live, stash: Option<&Stash>) -> Vec<String> {
    let hooks = live.hooks + stash.map_or(0, |s| s.hooks.len());
    let mcp = live.mcp.len() + stash.map_or(0, |s| s.mcp.len());
    let skills = live.skills.len() + stash.map_or(0, |s| s.skills.len());
    let plugins = live.plugins_on.len() + live.plugins_off.len();
    let mut out = Vec::new();
    let mut push = |n: usize, one: &str, many: &str| match n {
        0 => {}
        1 => out.push(one.to_string()),
        n => out.push(format!("{n} {many}")),
    };
    push(hooks, "hook", "hooks");
    push(mcp, "MCP", "MCPs");
    push(plugins, "plugin", "plugins");
    push(skills, "skill", "skills");
    out
}

fn skill_list(live: &Live, stash: Option<&Stash>) -> Vec<String> {
    let all: BTreeSet<&String> = live.skills.iter().chain(stash.into_iter().flat_map(|s| &s.skills)).collect();
    all.into_iter().cloned().collect()
}

pub fn list(conn: &Connection, data_dir: &Path) -> AppResult<Vec<Extension>> {
    let p = Paths::new(data_dir)?;
    let Scan { live, descriptions } = scan(&p)?;
    let stash = load_stash(conn)?;
    let empty = Live::default();
    let mut out = Vec::new();

    for d in DEFAULTS {
        let l = live.get(d.id).unwrap_or(&empty);
        let s = stash.get(d.id).filter(|s| !s.is_empty());
        let on_path = d.binary.is_some_and(|b| which::which(b).is_ok());
        let has_parts = l.is_active() || !l.plugins_off.is_empty() || s.is_some();
        let installed = on_path || has_parts;
        let enabled = l.is_active();
        let can_setup = on_path && d.setup.is_some();
        let can_toggle = enabled || s.is_some() || !l.plugins_off.is_empty() || can_setup;
        let note = if !installed {
            Some("Não instalada".to_string())
        } else if !enabled && !can_toggle {
            Some("Instalada, mas sem nada no Claude Code para ativar".to_string())
        } else if !enabled && s.is_none() && l.plugins_off.is_empty() && can_setup {
            Some(format!("Ativar roda `{} {}`", d.binary.unwrap_or_default(), d.setup.unwrap_or_default().join(" ")))
        } else {
            None
        };
        out.push(Extension {
            id: d.id.into(),
            label: d.label.into(),
            description: d.description.into(),
            url: Some(d.url.into()),
            origin: "default",
            kind: None,
            installed,
            enabled,
            can_toggle,
            parts: parts(l, s),
            note,
            skills: skill_list(l, s),
        });
    }

    let user_ids: BTreeSet<&String> = live
        .keys()
        .chain(stash.iter().filter(|(_, s)| !s.is_empty()).map(|(k, _)| k))
        .filter(|k| k.contains(':'))
        .collect();
    for id in user_ids {
        let l = live.get(id).unwrap_or(&empty);
        let s = stash.get(id).filter(|s| !s.is_empty());
        let (kind, name) = id.split_once(':').unwrap_or(("", id));
        let kind = match kind {
            "skill" => "skill",
            "plugin" => "plugin",
            "mcp" => "mcp",
            _ => "hook",
        };
        let label = if kind == "plugin" { plugin_name(name) } else { name };
        let description = descriptions.get(id).cloned().unwrap_or_else(|| match kind {
            "mcp" => "Servidor MCP".into(),
            "hook" => "Hooks do Claude Code".into(),
            "plugin" => format!("Plugin {name}"),
            _ => "Skill".into(),
        });
        out.push(Extension {
            id: id.clone(),
            label: label.to_string(),
            description,
            url: None,
            origin: "user",
            kind: Some(kind),
            installed: true,
            enabled: l.is_active(),
            can_toggle: true,
            parts: parts(l, s),
            note: None,
            skills: skill_list(l, s),
        });
    }
    Ok(out)
}

pub fn set(conn: &Connection, data_dir: &Path, id: &str, enable: bool) -> AppResult<Vec<Extension>> {
    let p = Paths::new(data_dir)?;
    let mut stash = load_stash(conn)?;
    if enable {
        let s = stash.remove(id).unwrap_or_default();
        let had_plugins_off = restore(&p, id, &s)?;
        if s.is_empty() && !had_plugins_off {
            run_setup(id)?;
        }
    } else {
        let taken = take(&p, id)?;
        let entry = stash.entry(id.to_string()).or_default();
        entry.hooks.extend(taken.hooks);
        entry.mcp.extend(taken.mcp);
        entry.skills.extend(taken.skills);
        entry.plugins.extend(taken.plugins);
    }
    save_stash(conn, &stash)?;
    list(conn, data_dir)
}

fn run_setup(id: &str) -> AppResult<()> {
    let d = DEFAULTS
        .iter()
        .find(|d| d.id == id)
        .ok_or("nada guardado para ativar esta extensão")?;
    let (Some(bin), Some(args)) = (d.binary, d.setup) else {
        return Err(AppError(format!("{} não tem nada configurado no Claude Code para ativar", d.label)));
    };
    let path = which::which(bin).map_err(|_| AppError(format!("`{bin}` não está no PATH")))?;
    process::capture(&path, args).map(|_| ()).map_err(|e| AppError(format!("{bin}: {e}")))
}

/// Tira da configuração do Claude Code as peças ativas da extensão.
fn take(p: &Paths, id: &str) -> AppResult<Stash> {
    let mut out = Stash::default();

    let mut settings = read_json(&p.settings)?;
    let mut settings_changed = false;
    if let Some(events) = settings.get_mut("hooks").and_then(Value::as_object_mut) {
        for (event, groups) in events.iter_mut() {
            let Some(groups) = groups.as_array_mut() else { continue };
            for group in groups.iter_mut() {
                let matcher = group.get("matcher").cloned();
                let Some(hooks) = group.get_mut("hooks").and_then(Value::as_array_mut) else { continue };
                hooks.retain(|hook| {
                    if owner_hook(&hook_command(hook)) != id {
                        return true;
                    }
                    out.hooks.push(StashedHook { event: event.clone(), matcher: matcher.clone(), hook: hook.clone() });
                    settings_changed = true;
                    false
                });
            }
            groups.retain(|g| g.get("hooks").and_then(Value::as_array).is_none_or(|h| !h.is_empty()));
        }
        events.retain(|_, g| g.as_array().is_none_or(|a| !a.is_empty()));
    }
    // Plugins: desliga pelo `enabledPlugins` (inclusive os que nunca apareceram lá).
    let installed = read_json(&p.installed_plugins)?;
    let mut keys: Vec<String> = settings
        .get("enabledPlugins")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(k, on)| on.as_bool().unwrap_or(false) && owner_plugin(k) == id)
        .map(|(k, _)| k.clone())
        .collect();
    let known = settings.get("enabledPlugins").and_then(Value::as_object).cloned().unwrap_or_default();
    for key in installed.get("plugins").and_then(Value::as_object).into_iter().flatten().map(|(k, _)| k) {
        if !known.contains_key(key) && owner_plugin(key) == id {
            keys.push(key.clone());
        }
    }
    if !keys.is_empty() {
        let plugins = obj(obj(&mut settings).entry("enabledPlugins").or_insert_with(|| json!({})));
        for k in &keys {
            plugins.insert(k.clone(), Value::Bool(false));
        }
        out.plugins = keys;
        settings_changed = true;
    }
    if settings_changed {
        write_json(&p.settings, &settings)?;
    }

    let mut state = read_json(&p.state)?;
    if let Some(servers) = state.get_mut("mcpServers").and_then(Value::as_object_mut) {
        let names: Vec<String> = servers.keys().filter(|n| owner_mcp(n) == id).cloned().collect();
        for n in names {
            if let Some(v) = servers.remove(&n) {
                out.mcp.insert(n, v);
            }
        }
        if !out.mcp.is_empty() {
            write_json(&p.state, &state)?;
        }
    }

    for dir in skill_dirs(&p.skills) {
        if owner_skill(&dir) != id {
            continue;
        }
        std::fs::create_dir_all(&p.disabled_skills)?;
        let dest = p.disabled_skills.join(&dir);
        if dest.exists() {
            return Err(AppError(format!("já existe uma cópia desativada da skill {dir} em {}", dest.display())));
        }
        std::fs::rename(p.skills.join(&dir), &dest)?;
        out.skills.push(dir);
    }

    if out.is_empty() {
        return Err("nada ativo para desativar".into());
    }
    Ok(out)
}

/// Devolve as peças guardadas. Retorna `true` se religou algum plugin desligado.
fn restore(p: &Paths, id: &str, s: &Stash) -> AppResult<bool> {
    let mut settings = read_json(&p.settings)?;
    let mut changed = false;

    for h in &s.hooks {
        let events = obj(obj(&mut settings).entry("hooks").or_insert_with(|| json!({})));
        let groups = events.entry(h.event.clone()).or_insert_with(|| json!([]));
        if !groups.is_array() {
            *groups = json!([]);
        }
        let groups = groups.as_array_mut().expect("lista");
        let pos = groups.iter().position(|g| g.get("matcher") == h.matcher.as_ref());
        let group = match pos {
            Some(i) => &mut groups[i],
            None => {
                let mut g = Map::new();
                if let Some(m) = &h.matcher {
                    g.insert("matcher".into(), m.clone());
                }
                g.insert("hooks".into(), json!([]));
                groups.push(Value::Object(g));
                groups.last_mut().expect("grupo")
            }
        };
        let hooks = obj(group).entry("hooks").or_insert_with(|| json!([]));
        if let Some(list) = hooks.as_array_mut() {
            if !list.contains(&h.hook) {
                list.push(h.hook.clone());
            }
        }
        changed = true;
    }

    // Plugins guardados + os que já estavam desligados no Claude Code.
    let mut plugin_keys: BTreeSet<String> = s.plugins.iter().cloned().collect();
    for (k, on) in settings.get("enabledPlugins").and_then(Value::as_object).into_iter().flatten() {
        if !on.as_bool().unwrap_or(false) && owner_plugin(k) == id {
            plugin_keys.insert(k.clone());
        }
    }
    let had_plugins_off = !plugin_keys.is_empty();
    if had_plugins_off {
        let plugins = obj(obj(&mut settings).entry("enabledPlugins").or_insert_with(|| json!({})));
        for k in plugin_keys {
            plugins.insert(k, Value::Bool(true));
        }
        changed = true;
    }
    if changed {
        write_json(&p.settings, &settings)?;
    }

    if !s.mcp.is_empty() {
        let mut state = read_json(&p.state)?;
        let servers = obj(obj(&mut state).entry("mcpServers").or_insert_with(|| json!({})));
        for (name, v) in &s.mcp {
            servers.entry(name.clone()).or_insert_with(|| v.clone());
        }
        write_json(&p.state, &state)?;
    }

    for dir in &s.skills {
        let from = p.disabled_skills.join(dir);
        let to = p.skills.join(dir);
        if !from.exists() {
            continue;
        }
        if to.exists() {
            return Err(AppError(format!("a skill {dir} já existe em {}", to.display())));
        }
        std::fs::create_dir_all(&p.skills)?;
        std::fs::rename(&from, &to)?;
    }
    Ok(had_plugins_off)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_is_a_word() {
        assert!(has_word(r#"C:\x\ai-memory\ai-memory.exe hook"#, "ai-memory"));
        assert!(has_word("rtk hook claude", "rtk"));
        assert!(!has_word("artk run", "rtk"));
        assert!(!has_word("rtkx", "rtk"));
    }

    #[test]
    fn program_of_a_hook() {
        assert_eq!(hook_program(r#""C:\Program Files\Foo\foo.exe" --x"#), "foo");
        assert_eq!(hook_program("node ./hook.js"), "node");
        assert_eq!(owner_hook(r#"C:\a\ai-memory.exe hook"#), "ai-memory");
        assert_eq!(owner_skill("ai-memory-handoff"), "ai-memory");
        assert_eq!(owner_skill("awesome-design"), "skill:awesome-design");
        assert_eq!(owner_plugin("ponytail@ponytail"), "ponytail");
    }
}
