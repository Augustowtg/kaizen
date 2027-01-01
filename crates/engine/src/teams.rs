//! Orquestração da aba Teams: o Geral fala com o Diretor, ele chama os bots
//! com `@Nome: tarefa` e as respostas voltam ao Diretor até não sobrar chamada.
//! A execução de cada bot passa pelo runner; este módulo só decide a ordem.

use std::collections::HashMap;
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use terra_agente::teams::{self, BOTS, GERAL};
use terra_cli::adapter::RunOptions;
use terra_cli::event::AgentEvent;
use terra_base::db::Db;
use terra_base::error::{AppError, AppResult};

use crate::history::{self, RunRef};
use crate::runner::{self, Runner};
use crate::settings::{self, Settings, TeamsBot};

pub const EVENT: &str = "teams://changed";

/// Estado da aba Teams de um workspace.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamsState {
    pub workspace_id: i64,
    pub running: bool,
    pub note: Option<String>,
}

/// Workspaces com o fluxo Teams em andamento.
#[derive(Default)]
pub struct Teams {
    running: Mutex<HashMap<i64, Option<String>>>,
}

impl Teams {
    pub fn state(&self, workspace_id: i64) -> TeamsState {
        let running = self.running.lock().unwrap_or_else(|p| p.into_inner());
        match running.get(&workspace_id) {
            Some(note) => TeamsState { workspace_id, running: true, note: note.clone() },
            None => TeamsState { workspace_id, running: false, note: None },
        }
    }

    fn set(&self, workspace_id: i64, note: Option<String>) {
        self.running.lock().unwrap_or_else(|p| p.into_inner()).insert(workspace_id, note);
    }

    fn clear(&self, workspace_id: i64) {
        self.running.lock().unwrap_or_else(|p| p.into_inner()).remove(&workspace_id);
    }

    fn busy(&self, workspace_id: i64) -> bool {
        self.running.lock().unwrap_or_else(|p| p.into_inner()).contains_key(&workspace_id)
    }
}

/// Lista dos bots com a escolha salva, para a interface e a config.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BotInfo {
    pub id: String,
    pub name: String,
    pub role: String,
    pub off: bool,
    pub provider: Option<String>,
    pub model: Option<String>,
}

pub fn bots(settings: &Settings) -> Vec<BotInfo> {
    BOTS.iter()
        .map(|bot| {
            let saved = settings.teams.get(bot.id);
            BotInfo {
                id: bot.id.into(),
                name: bot.name.into(),
                role: bot.role().into(),
                off: is_off(settings, bot.id),
                provider: saved.and_then(|s| s.provider.clone()),
                model: saved.and_then(|s| s.model.clone()),
            }
        })
        .collect()
}

fn is_off(settings: &Settings, id: &str) -> bool {
    settings
        .teams
        .get(id)
        .and_then(|s| s.disabled)
        .unwrap_or_else(|| BOTS.iter().any(|b| b.id == id && b.off))
}

fn choice(settings: &Settings, id: &str) -> (String, RunOptions) {
    let saved = settings.teams.get(id).cloned().unwrap_or_default();
    let provider = saved
        .provider
        .clone()
        .filter(|s| !s.is_empty())
        .or_else(|| settings.default_provider.clone())
        .unwrap_or_else(|| "claude".into());
    let model = saved.model.clone().filter(|s| !s.is_empty()).or_else(|| {
        if saved.provider.is_none() {
            settings.default_model.clone()
        } else {
            BOTS.iter().find(|b| b.id == id).and_then(|b| b.model.map(str::to_string))
        }
    });
    let effort = model.as_ref().and_then(|m| settings.providers.get(&provider).and_then(|p| p.effort.get(m).cloned()));
    let permission = settings.providers.get(&provider).and_then(|p| p.permission_mode.clone());
    (
        provider,
        RunOptions {
            permission_mode: permission,
            model,
            effort,
            instructions: None,
            splitter: None,
            ..Default::default()
        },
    )
}

fn disabled_names(settings: &Settings) -> Vec<&'static str> {
    BOTS.iter().filter(|b| is_off(settings, b.id)).map(|b| b.name).collect()
}

fn note(app: &AppHandle, workspace_id: i64, chat: &str, agent: &str, event: AgentEvent) {
    let run = RunRef {
        workspace_id,
        agent: agent.into(),
        run_id: format!("teams-{chat}"),
        task_key: Some(teams::history_key(chat)),
    };
    runner::emit(app, &run, None, &event);
    let _ = app.emit(EVENT, runner::WorkspaceRef { workspace_id });
}

fn last_reply(app: &AppHandle, workspace_id: i64, chat: &str) -> String {
    let db = app.state::<Db>();
    let Ok(list) = history::list(&db.conn(), workspace_id, Some(&teams::history_key(chat))) else {
        return String::new();
    };
    let mut text = String::new();
    for msg in list.iter().rev() {
        let kind = msg.event.get("kind").and_then(|k| k.as_str()).unwrap_or("");
        if kind == "user" {
            break;
        }
        if kind == "text" {
            if let Some(t) = msg.event.get("text").and_then(|t| t.as_str()) {
                if text.is_empty() {
                    text = t.to_string();
                } else {
                    text = format!("{t}\n{text}");
                }
            }
        }
    }
    text
}

fn wait_run(app: &AppHandle, workspace_id: i64, chat: &str) {
    let key = teams::history_key(chat);
    loop {
        if !app.state::<Runner>().is_running(workspace_id, Some(&key)) {
            break;
        }
        thread::sleep(Duration::from_millis(200));
    }
}

fn run_bot(app: &AppHandle, workspace_id: i64, bot_id: &str, prompt: &str, settings: &Settings) -> AppResult<()> {
    let bot = BOTS.iter().find(|b| b.id == bot_id).ok_or_else(|| AppError(format!("bot desconhecido: {bot_id}")))?;
    if is_off(settings, bot.id) {
        note(app, workspace_id, bot.id, bot.id, AgentEvent::Error { message: format!("{} está desativado.", bot.name) });
        return Ok(());
    }
    let (provider, mut opts) = choice(settings, bot.id);
    opts.instructions = Some(teams::bot_instructions(bot, &disabled_names(settings)));
    let key = teams::history_key(bot.id);
    runner::send(app, workspace_id, Some(&key), &provider, prompt, opts)?;
    wait_run(app, workspace_id, bot.id);
    Ok(())
}

/// Envia a mensagem da aba Teams. `chat` é `geral` ou o id do bot.
pub fn send(app: &AppHandle, workspace_id: i64, chat: &str, text: &str) -> AppResult<()> {
    let text = text.trim();
    if text.is_empty() {
        return Err("mensagem vazia".into());
    }
    if app.state::<Teams>().busy(workspace_id) {
        return Err("o time ainda está trabalhando neste workspace".into());
    }
    let settings = settings::get(&app.state::<Db>().conn())?;
    app.state::<Teams>().set(workspace_id, Some("O time está trabalhando.".into()));
    let _ = app.emit(EVENT, runner::WorkspaceRef { workspace_id });

    let app = app.clone();
    let chat = chat.to_string();
    let text = text.to_string();
    thread::spawn(move || {
        let result = drive(&app, workspace_id, &chat, &text, &settings);
        if let Err(e) = result {
            let target = if chat == "geral" { "geral" } else { chat.as_str() };
            note(&app, workspace_id, target, "teams", AgentEvent::Error { message: e.0 });
        }
        app.state::<Teams>().clear(workspace_id);
        let _ = app.emit(EVENT, runner::WorkspaceRef { workspace_id });
    });
    Ok(())
}

fn drive(app: &AppHandle, workspace_id: i64, chat: &str, text: &str, settings: &Settings) -> AppResult<()> {
    if chat != "geral" {
        let bot = BOTS.iter().find(|b| b.id == chat).ok_or_else(|| AppError(format!("chat desconhecido: {chat}")))?;
        return run_bot(app, workspace_id, bot.id, text, settings);
    }

    note(app, workspace_id, "geral", "geral", AgentEvent::User { text: text.into() });
    let (targets, rest) = teams::mentions(text);
    if !targets.is_empty() {
        let body = if rest.is_empty() { text.to_string() } else { rest };
        for i in targets {
            let bot = &BOTS[i];
            if is_off(settings, bot.id) {
                note(app, workspace_id, "geral", "geral", AgentEvent::Text { text: format!("{} está desativado.", bot.name) });
                continue;
            }
            run_bot(app, workspace_id, bot.id, &body, settings)?;
            let reply = last_reply(app, workspace_id, bot.id);
            if !reply.is_empty() {
                note(app, workspace_id, "geral", bot.id, AgentEvent::Text { text: format!("{}: {reply}", bot.name) });
            }
        }
        return Ok(());
    }

    if is_off(settings, "diretor") {
        note(app, workspace_id, "geral", "diretor", AgentEvent::Error { message: "Diretor está desativado.".into() });
        return Ok(());
    }

    let mut director_prompt = text.to_string();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    loop {
        app.state::<Teams>().set(workspace_id, Some("Diretor".into()));
        let _ = app.emit(EVENT, runner::WorkspaceRef { workspace_id });
        run_bot(app, workspace_id, "diretor", &director_prompt, settings)?;
        let reply = last_reply(app, workspace_id, "diretor");
        if !reply.is_empty() {
            note(app, workspace_id, "geral", "diretor", AgentEvent::Text { text: reply.clone() });
        }
        let jobs = teams::assignments(&reply);
        if jobs.is_empty() {
            break;
        }
        let mut reports = Vec::new();
        for (i, task) in jobs {
            let bot = &BOTS[i];
            let used = counts.entry(bot.id).or_insert(0);
            if *used >= teams::MAX_TASKS_PER_BOT {
                reports.push(format!("{}: limite de {} tarefas neste pedido.", bot.name, teams::MAX_TASKS_PER_BOT));
                continue;
            }
            *used += 1;
            if is_off(settings, bot.id) {
                reports.push(format!("{} está desativado.", bot.name));
                continue;
            }
            app.state::<Teams>().set(workspace_id, Some(bot.name.into()));
            let _ = app.emit(EVENT, runner::WorkspaceRef { workspace_id });
            let job = format!("[Diretor] {task}");
            run_bot(app, workspace_id, bot.id, &job, settings)?;
            let answer = last_reply(app, workspace_id, bot.id);
            let shown = if answer.is_empty() { "(sem resposta)".into() } else { answer };
            note(app, workspace_id, "geral", bot.id, AgentEvent::Text { text: format!("{}: {shown}", bot.name) });
            reports.push(format!("{}:\n{shown}", bot.name));
        }
        director_prompt = format!("Respostas dos bots:\n\n{}", reports.join("\n\n"));
    }
    Ok(())
}

/// Para o fluxo Teams e os bots que ainda estão rodando.
pub fn cancel(app: &AppHandle, workspace_id: i64) -> AppResult<()> {
    let runner = app.state::<Runner>();
    for bot in BOTS.iter() {
        let key = teams::history_key(bot.id);
        let _ = runner.cancel(workspace_id, Some(&key));
    }
    app.state::<Teams>().clear(workspace_id);
    let _ = app.emit(EVENT, runner::WorkspaceRef { workspace_id });
    Ok(())
}

pub fn chat_key(chat: &str) -> String {
    if chat == "geral" || chat.eq_ignore_ascii_case(GERAL) {
        teams::history_key("geral")
    } else {
        teams::history_key(chat)
    }
}

/// Grava a escolha de um bot.
pub fn save_bot(settings: &mut Settings, id: &str, patch: TeamsBot) -> AppResult<()> {
    if teams::find_bot(id).is_none() {
        return Err(AppError(format!("bot desconhecido: {id}")));
    }
    settings.teams.insert(id.into(), patch);
    Ok(())
}
