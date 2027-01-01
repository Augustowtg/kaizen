//! Tela de terminal do Kaizen, no desenho do terraforme: abas, chat, Teams, consumo e config.

use std::fs;
use std::io::{self, stdout};
use std::path::PathBuf;
use std::time::Duration;

use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::ExecutableCommand;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Padding, Paragraph};
use ratatui::{Frame, Terminal};
use serde_json::{Value, json};
use terra_cli::adapter::RunOptions;
use terra_cli::event::AgentEvent;
use terra_cli::process;
use terra_cli::providers_facade;
use terra_cli::slash;
use terra_cli::usage::Window;
use terra_cli::usage_facade;

use crate::config;
use crate::teams::{BOTS, GERAL};

const TABS: [&str; 4] = ["Chat", "Teams", "Consumo", "Configurações"];
const QUIT_LABEL: &str = " Sair ";
const TAB_GAP: &str = " ";

const BASE: Color = Color::Rgb(0x1e, 0x1e, 0x2e);
const TEXT: Color = Color::Rgb(0xcd, 0xd6, 0xf4);
const MUTED: Color = Color::Rgb(0xa6, 0xad, 0xc8);
const MAUVE: Color = Color::Rgb(0xcb, 0xa6, 0xf7);
const LAVENDER: Color = Color::Rgb(0xb4, 0xbe, 0xfe);
const GREEN: Color = Color::Rgb(0xa6, 0xe3, 0xa1);
const RED: Color = Color::Rgb(0xf3, 0x8b, 0xa8);
const SURFACE: Color = Color::Rgb(0x45, 0x47, 0x5a);
const OVERLAY: Color = Color::Rgb(0x6c, 0x70, 0x86);
const USER: Color = Color::Rgb(0x9e, 0x2a, 0x4f);

const MODES: [&str; 5] = ["Agente", "Yolo", "Manual", "Accept Edits", "Plan Mode"];
const MODE_KEYS: [&str; 5] = ["auto", "yolo", "default", "acceptEdits", "plan"];

#[derive(Clone)]
enum Entry {
    User(String),
    Agent(String),
    Tool(String),
    Error(String),
}

struct Prefs {
    provider: String,
    model: String,
    context: bool,
    usage: bool,
    compact_at: u8,
    limit: u64,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            provider: "claude".into(),
            model: String::new(),
            context: true,
            usage: true,
            compact_at: 75,
            limit: 200_000,
        }
    }
}

struct App {
    tab: usize,
    insert: bool,
    input: String,
    cursor: usize,
    sent: Vec<String>,
    chat: Vec<Entry>,
    teams_chat: usize,
    teams_hist: Vec<Vec<Entry>>,
    status: &'static str,
    mode: usize,
    quit: bool,
    focus_quit: bool,
    ask_quit: bool,
    slash_at: usize,
    mention_at: usize,
    files: Vec<String>,
    prefs: Prefs,
    quota: Option<Vec<Window>>,
    quota_error: Option<String>,
    config_focus: usize,
    tokens: u64,
}

impl App {
    fn new() -> Self {
        let mut app = Self {
            tab: 0,
            insert: false,
            input: String::new(),
            cursor: 0,
            sent: Vec::new(),
            chat: Vec::new(),
            teams_chat: 0,
            teams_hist: vec![Vec::new(); BOTS.len() + 1],
            status: "Ocioso",
            mode: 3,
            quit: false,
            focus_quit: false,
            ask_quit: false,
            slash_at: 0,
            mention_at: 0,
            files: Vec::new(),
            prefs: load_prefs(),
            quota: None,
            quota_error: None,
            config_focus: 0,
            tokens: 0,
        };
        app.files = list_files();
        app
    }

    fn help(&self) -> &'static str {
        if self.ask_quit {
            return " ←/→ escolher · Enter confirmar · Esc cancelar";
        }
        if self.focus_quit {
            return " Enter sair · Tab/Esc voltar às abas";
        }
        if self.tab == 2 {
            return " r atualizar · Tab trocar aba · Esc ir para Sair";
        }
        if self.tab == 3 {
            return " ↑/↓ escolher · ←/→ alterar · Tab trocar aba · Esc ir para Sair";
        }
        if self.insert {
            " Enter enviar · Esc parar · @ arquivo · / comando"
        } else if self.status == "Pensando" {
            " Esc interromper · i escrever · Shift+Tab modo · Tab trocar aba"
        } else {
            " i escrever · Shift+Tab modo · PgUp/PgDn rolar · Tab trocar aba · Esc ir para Sair"
        }
    }

    fn provider_label(&self) -> String {
        providers_facade::list()
            .into_iter()
            .find(|p| p.id == self.prefs.provider)
            .map(|p| p.label.to_string())
            .unwrap_or_else(|| self.prefs.provider.clone())
    }
}

/// Abre a tela ratatui. Só faz sentido com um terminal de verdade.
pub fn run() -> i32 {
    if let Err(e) = run_loop() {
        let _ = disable_raw_mode();
        let _ = stdout().execute(LeaveAlternateScreen);
        eprintln!("{e}");
        return 1;
    }
    0
}

fn run_loop() -> io::Result<()> {
    enable_raw_mode()?;
    stdout().execute(EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout()))?;
    let mut app = App::new();
    let result = loop {
        terminal.draw(|frame| draw(frame, &app))?;
        if app.quit {
            break Ok(());
        }
        if event::poll(Duration::from_millis(200))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    on_key(&mut app, key.code, key.modifiers);
                }
            }
        }
    };
    disable_raw_mode()?;
    stdout().execute(LeaveAlternateScreen)?;
    result
}

fn on_key(app: &mut App, code: KeyCode, modifiers: KeyModifiers) {
    if app.ask_quit {
        match code {
            KeyCode::Enter | KeyCode::Char('s') | KeyCode::Char('S') => app.quit = true,
            KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => {
                app.ask_quit = false;
                app.focus_quit = true;
            }
            _ => {}
        }
        return;
    }
    if app.focus_quit {
        match code {
            KeyCode::Enter => {
                app.focus_quit = false;
                app.ask_quit = true;
            }
            KeyCode::Tab | KeyCode::Esc => app.focus_quit = false,
            _ => {}
        }
        return;
    }
    if code == KeyCode::Tab && modifiers.contains(KeyModifiers::SHIFT) {
        app.mode = (app.mode + 1) % MODES.len();
        return;
    }
    if code == KeyCode::Tab && !app.insert {
        app.tab = (app.tab + 1) % TABS.len();
        if app.tab == 2 {
            refresh_quota(app);
        }
        return;
    }
    if code == KeyCode::Esc {
        if app.insert {
            app.insert = false;
        } else {
            app.focus_quit = true;
        }
        return;
    }
    if app.tab == 2 && matches!(code, KeyCode::Char('r') | KeyCode::Char('R')) {
        refresh_quota(app);
        return;
    }
    if app.tab == 3 && !app.insert {
        config_key(app, code);
        return;
    }
    if !app.insert && matches!(code, KeyCode::Char('i') | KeyCode::Char('I') | KeyCode::Char('a') | KeyCode::Char('A')) {
        app.insert = true;
        return;
    }
    if app.tab == 1 && !app.insert {
        if code == KeyCode::Down || code == KeyCode::Char('j') {
            app.teams_chat = (app.teams_chat + 1) % (visible_bots().len() + 1);
        }
        if code == KeyCode::Up || code == KeyCode::Char('k') {
            let n = visible_bots().len() + 1;
            app.teams_chat = (app.teams_chat + n - 1) % n;
        }
    }
    if !app.insert {
        return;
    }
    let slash_open = app.input.starts_with('/') && !app.input.contains(' ');
    if slash_open {
        let found = slash::filter(&app.input);
        if code == KeyCode::Down && !found.is_empty() {
            app.slash_at = (app.slash_at + 1) % found.len();
            return;
        }
        if code == KeyCode::Up && !found.is_empty() {
            app.slash_at = (app.slash_at + found.len() - 1) % found.len();
            return;
        }
        if matches!(code, KeyCode::Tab | KeyCode::Enter) && !found.is_empty() {
            let name = found[app.slash_at.min(found.len() - 1)].name.clone();
            if run_slash(app, &name) {
                app.input.clear();
                app.cursor = 0;
                return;
            }
        }
    }
    if let Some((start, query)) = mention_query(&app.input, app.cursor) {
        let hits = mention_hits(&app.files, &query);
        if code == KeyCode::Down && !hits.is_empty() {
            app.mention_at = (app.mention_at + 1) % hits.len();
            return;
        }
        if code == KeyCode::Up && !hits.is_empty() {
            app.mention_at = (app.mention_at + hits.len() - 1) % hits.len();
            return;
        }
        if matches!(code, KeyCode::Tab | KeyCode::Enter) && !hits.is_empty() {
            let path = hits[app.mention_at.min(hits.len() - 1)].clone();
            let after: String = app.input.chars().skip(app.cursor).collect();
            let before: String = app.input.chars().take(start).collect();
            app.input = format!("{before}@{path} {after}");
            app.cursor = before.chars().count() + path.chars().count() + 2;
            return;
        }
    }
    match code {
        KeyCode::Char(c) if !modifiers.contains(KeyModifiers::CONTROL) => {
            let at = byte_at(&app.input, app.cursor);
            app.input.insert(at, c);
            app.cursor += 1;
        }
        KeyCode::Backspace => {
            if app.cursor > 0 {
                app.cursor -= 1;
                let at = byte_at(&app.input, app.cursor);
                app.input.remove(at);
            }
        }
        KeyCode::Left => app.cursor = app.cursor.saturating_sub(1),
        KeyCode::Right => app.cursor = (app.cursor + 1).min(app.input.chars().count()),
        KeyCode::Enter if modifiers.contains(KeyModifiers::SHIFT) || modifiers.contains(KeyModifiers::ALT) => {
            let at = byte_at(&app.input, app.cursor);
            app.input.insert(at, '\n');
            app.cursor += 1;
        }
        KeyCode::Enter => submit(app),
        _ => {}
    }
}

fn run_slash(app: &mut App, name: &str) -> bool {
    match name {
        "clear" => {
            if app.tab == 0 {
                app.chat.clear();
            } else if app.tab == 1 {
                app.teams_hist[app.teams_chat].clear();
            }
            true
        }
        "usage" => {
            app.tab = 2;
            app.insert = false;
            refresh_quota(app);
            true
        }
        "model" | "login" => {
            app.tab = 3;
            app.insert = false;
            true
        }
        _ => false,
    }
}

fn submit(app: &mut App) {
    let text = app.input.trim().to_string();
    if text.is_empty() {
        return;
    }
    if let Some(name) = slash::name_of(&text) {
        if run_slash(app, name) {
            app.input.clear();
            app.cursor = 0;
            return;
        }
    }
    app.sent.push(text.clone());
    app.input.clear();
    app.cursor = 0;
    if app.tab == 0 {
        app.chat.push(Entry::User(text.clone()));
        app.status = "Pensando";
        match ask_provider(app, &text) {
            Ok(entries) => app.chat.extend(entries),
            Err(e) => app.chat.push(Entry::Error(e)),
        }
        app.status = "Ocioso";
        return;
    }
    if app.tab == 1 {
        let slot = app.teams_chat;
        app.teams_hist[slot].push(Entry::User(text.clone()));
        app.status = "Pensando";
        let target = if slot == 0 { "diretor" } else { visible_bots()[slot - 1].id };
        match ask_bot(app, target, &text) {
            Ok(entries) => {
                app.teams_hist[slot].extend(entries.clone());
                if slot != 0 {
                    app.teams_hist[0].extend(entries);
                }
            }
            Err(e) => app.teams_hist[slot].push(Entry::Error(e)),
        }
        app.status = "Ocioso";
    }
}

fn visible_bots() -> Vec<&'static crate::teams::Bot> {
    BOTS.iter().filter(|b| !b.off).collect()
}

fn ask_provider(app: &mut App, prompt: &str) -> Result<Vec<Entry>, String> {
    let provider = providers_facade::create(&app.prefs.provider).or_else(|_| ask_any())?;
    run_cli(app, provider.adapter.as_ref(), &provider.binary, prompt, None)
}

fn ask_bot(app: &mut App, id: &str, prompt: &str) -> Result<Vec<Entry>, String> {
    let bot = BOTS.iter().find(|b| b.id == id).ok_or_else(|| format!("bot desconhecido: {id}"))?;
    let instructions = format!("Sua função: {}. {}", bot.name, bot.role);
    let provider = providers_facade::create(&app.prefs.provider).or_else(|_| ask_any())?;
    run_cli(app, provider.adapter.as_ref(), &provider.binary, prompt, Some(&instructions))
}

fn ask_any() -> Result<providers_facade::Provider, String> {
    providers_facade::list()
        .into_iter()
        .find(|p| p.installed)
        .ok_or_else(|| "nenhum provedor no PATH".to_string())
        .and_then(|p| providers_facade::create(p.id))
}

fn run_cli(
    app: &mut App,
    adapter: &dyn terra_cli::adapter::CliAdapter,
    binary: &std::path::Path,
    prompt: &str,
    instructions: Option<&str>,
) -> Result<Vec<Entry>, String> {
    let opts = RunOptions {
        instructions: instructions.map(str::to_string),
        permission_mode: Some(MODE_KEYS[app.mode].into()),
        model: if app.prefs.model.is_empty() { None } else { Some(app.prefs.model.clone()) },
        ..Default::default()
    };
    let args = adapter.args(&opts, None, prompt);
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let stdout = if adapter.prompt_on_stdin() {
        process::capture_with_input(binary, &arg_refs, &[], prompt)?
    } else {
        process::capture(binary, &arg_refs)?
    };
    let mut entries = Vec::new();
    let mut text = String::new();
    for line in stdout.lines() {
        for event in adapter.parse_line(line) {
            match event {
                AgentEvent::Text { text: piece } => {
                    if !text.is_empty() {
                        text.push('\n');
                    }
                    text.push_str(&piece);
                }
                AgentEvent::ToolUse { name, input, .. } => {
                    if !text.is_empty() {
                        entries.push(Entry::Agent(std::mem::take(&mut text)));
                    }
                    entries.push(Entry::Tool(format!("{name} {}", tool_detail(&input))));
                }
                AgentEvent::Thinking { .. } => entries.push(Entry::Tool("Pensando...".into())),
                AgentEvent::Error { message } => entries.push(Entry::Error(message)),
                _ => {}
            }
        }
    }
    if !text.is_empty() {
        entries.push(Entry::Agent(text));
    }
    if entries.is_empty() {
        let fallback = stdout.trim().to_string();
        if fallback.is_empty() {
            return Err("o provedor não respondeu".into());
        }
        entries.push(Entry::Agent(fallback));
    }
    app.tokens = app.tokens.saturating_add(prompt.len() as u64);
    Ok(entries)
}

fn tool_detail(input: &serde_json::Value) -> String {
    for key in ["description", "command", "file_path", "pattern", "path", "url"] {
        if let Some(s) = input.get(key).and_then(|v| v.as_str()) {
            return s.lines().next().unwrap_or("").to_string();
        }
    }
    String::new()
}

fn refresh_quota(app: &mut App) {
    match usage_facade::quota(&app.prefs.provider) {
        Ok(windows) => {
            app.quota = Some(windows);
            app.quota_error = None;
        }
        Err(e) => app.quota_error = Some(e),
    }
}

fn config_key(app: &mut App, code: KeyCode) {
    const LAST: usize = 8;
    match code {
        KeyCode::Up | KeyCode::Char('k') => app.config_focus = app.config_focus.saturating_sub(1),
        KeyCode::Down | KeyCode::Char('j') => app.config_focus = (app.config_focus + 1).min(LAST),
        KeyCode::Left | KeyCode::Right | KeyCode::Enter | KeyCode::Char('l') | KeyCode::Char('h') => {
            let step = if matches!(code, KeyCode::Left | KeyCode::Char('h')) { -1 } else { 1 };
            change_pref(app, step);
            save_prefs(&app.prefs);
        }
        _ => {}
    }
}

fn change_pref(app: &mut App, step: i32) {
    let providers = providers_facade::list();
    match app.config_focus {
        0 if !providers.is_empty() => {
            let i = providers.iter().position(|p| p.id == app.prefs.provider).unwrap_or(0);
            let n = providers.len() as i32;
            let next = (i as i32 + step).rem_euclid(n) as usize;
            app.prefs.provider = providers[next].id.to_string();
        }
        1 => app.mode = ((app.mode as i32 + step).rem_euclid(MODES.len() as i32)) as usize,
        2 => app.prefs.context = !app.prefs.context,
        3 => app.prefs.usage = !app.prefs.usage,
        4 => {
            let opts = [50u8, 55, 60, 65, 70, 75, 80, 85, 90, 95];
            let i = opts.iter().position(|v| *v == app.prefs.compact_at).unwrap_or(5);
            app.prefs.compact_at = opts[((i as i32 + step).rem_euclid(opts.len() as i32)) as usize];
        }
        5 => {
            let opts = [50_000u64, 100_000, 150_000, 200_000, 250_000, 300_000, 400_000, 500_000];
            let i = opts.iter().position(|v| *v == app.prefs.limit).unwrap_or(3);
            app.prefs.limit = opts[((i as i32 + step).rem_euclid(opts.len() as i32)) as usize];
        }
        _ => {}
    }
}

fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    frame.render_widget(Block::new().style(Style::new().bg(BASE).fg(TEXT)), area);
    let [nav, body, foot] = Layout::vertical([Constraint::Length(3), Constraint::Fill(1), Constraint::Length(1)]).areas(area);
    draw_nav(frame, nav, app);
    match app.tab {
        0 => draw_chat(frame, body, app, &app.chat, &app.provider_label()),
        1 => draw_teams(frame, body, app),
        2 => draw_consumo(frame, body, app),
        _ => draw_config(frame, body, app),
    }
    frame.render_widget(Paragraph::new(app.help()).style(Style::new().fg(MUTED).bg(BASE)), foot);
    if app.ask_quit {
        let quit = Paragraph::new("Deseja sair do Kaizen?\n\n  Sim     Não")
            .style(Style::new().fg(TEXT).bg(BASE))
            .block(Block::bordered().border_type(BorderType::Rounded).border_style(Style::new().fg(RED)).title(" Sair "));
        let popup = centered(area, 36, 7);
        frame.render_widget(quit, popup);
    }
}

fn draw_nav(frame: &mut Frame, area: Rect, app: &App) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(OVERLAY))
        .padding(Padding::horizontal(1));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [tabs_area, quit_area] = Layout::horizontal([
        Constraint::Min(0),
        Constraint::Length(QUIT_LABEL.chars().count() as u16),
    ])
    .areas(inner);
    let mut spans = Vec::new();
    for (i, title) in TABS.iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw(TAB_GAP));
        }
        let style = if i == app.tab && !app.focus_quit && !app.ask_quit {
            Style::new().bg(SURFACE).fg(LAVENDER).add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(MUTED)
        };
        spans.push(Span::styled(format!(" {title} "), style));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), tabs_area);
    let quit_style = if app.focus_quit || app.ask_quit {
        Style::new().bg(RED).fg(BASE).add_modifier(Modifier::BOLD)
    } else {
        Style::new().fg(RED)
    };
    frame.render_widget(
        Paragraph::new(Span::styled(QUIT_LABEL, quit_style)).alignment(Alignment::Right),
        quit_area,
    );
}

fn draw_chat(frame: &mut Frame, area: Rect, app: &App, history: &[Entry], provider: &str) {
    let meters = app.prefs.context || (app.prefs.usage && app.quota.as_ref().is_some_and(|w| !w.is_empty()));
    let badge_h = if meters { 3 } else { 2 };
    let [hist, input, badges] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(5), Constraint::Length(badge_h)]).areas(area);
    if history.is_empty() {
        let lines = vec![
            Line::styled("Chat", Style::new().fg(MAUVE).add_modifier(Modifier::BOLD)),
            Line::styled(
                format!("Converse com o {provider}: i para escrever, Enter para enviar."),
                Style::new().fg(MUTED),
            ),
        ];
        frame.render_widget(Paragraph::new(lines), hist);
    } else {
        frame.render_widget(Paragraph::new(history_lines(history, hist.width)), hist);
    }
    if app.status == "Pensando" {
        // A linha de atividade fica no histórico quando o agente responde.
    }
    draw_input(frame, input, app, provider);
    draw_pickers(frame, input, app);
    let mut badge_area = badges;
    if meters {
        let [row, rest] = Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(badges);
        badge_area = rest;
        draw_meters(frame, row, app);
    }
    frame.render_widget(
        Paragraph::new(Span::styled(
            format!(" Modo: {} ", MODES[app.mode]),
            Style::new().fg(GREEN).add_modifier(Modifier::BOLD),
        )),
        badge_area,
    );
}

fn history_lines(history: &[Entry], width: u16) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let inner = width.saturating_sub(4).max(8) as usize;
    for entry in history {
        match entry {
            Entry::User(text) => lines.extend(boxed(text, USER, inner)),
            Entry::Agent(text) => {
                for (i, raw) in text.lines().enumerate() {
                    let mark = if i == 0 { "⏺ " } else { "  " };
                    let styled = markdown_line(raw);
                    let mut spans = vec![Span::styled(mark, Style::new().fg(MAUVE))];
                    spans.extend(styled);
                    lines.push(Line::from(spans));
                }
            }
            Entry::Tool(text) => lines.push(Line::styled(format!("├─ {text}"), Style::new().fg(MUTED))),
            Entry::Error(text) => lines.push(Line::styled(text.clone(), Style::new().fg(RED))),
        }
        lines.push(Line::raw(""));
    }
    lines
}

fn boxed(text: &str, border: Color, inner: usize) -> Vec<Line<'static>> {
    let style = Style::new().fg(border);
    let mut lines = vec![Line::styled(format!("╭{}╮", "─".repeat(inner + 2)), style)];
    for raw in text.lines() {
        let mut body = raw.to_string();
        if body.chars().count() > inner {
            body = body.chars().take(inner).collect();
        }
        let pad = inner.saturating_sub(body.chars().count());
        lines.push(Line::from(vec![
            Span::styled("│ ", style),
            Span::styled(body, Style::new().fg(TEXT)),
            Span::raw(" ".repeat(pad)),
            Span::styled(" │", style),
        ]));
    }
    lines.push(Line::styled(format!("╰{}╯", "─".repeat(inner + 2)), style));
    lines
}

fn markdown_line(raw: &str) -> Vec<Span<'static>> {
    let text = raw.trim_start_matches('#').trim();
    if raw.starts_with("```") {
        return vec![Span::styled(raw.to_string(), Style::new().fg(LAVENDER))];
    }
    if raw.starts_with('#') {
        return vec![Span::styled(text.to_string(), Style::new().fg(MAUVE).add_modifier(Modifier::BOLD))];
    }
    if raw.starts_with("- ") || raw.starts_with("* ") {
        return vec![Span::styled(raw.to_string(), Style::new().fg(TEXT))];
    }
    vec![Span::styled(raw.to_string(), Style::new().fg(TEXT))]
}

fn draw_input(frame: &mut Frame, area: Rect, app: &App, provider: &str) {
    let model = if app.prefs.model.is_empty() { "Modelo padrão" } else { app.prefs.model.as_str() };
    let title = Line::from(vec![
        Span::styled(format!(" {provider} "), Style::new().bg(SURFACE).fg(LAVENDER).add_modifier(Modifier::BOLD)),
        Span::styled(format!(" {model} "), Style::new().fg(TEXT)),
    ]);
    let status = Span::styled(
        format!(" {} ", app.status),
        Style::new().fg(if app.status == "Ocioso" { GREEN } else { MAUVE }),
    );
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(if app.insert { MAUVE } else { SURFACE }))
        .title(title)
        .title(status.into_right_aligned_line())
        .style(Style::new().bg(BASE).fg(TEXT));
    let shown = if app.input.is_empty() && !app.insert {
        "Pressione i para escrever".to_string()
    } else {
        let mut chars: Vec<char> = app.input.chars().collect();
        if app.insert {
            chars.insert(app.cursor.min(chars.len()), '▏');
        }
        chars.into_iter().collect()
    };
    frame.render_widget(
        Paragraph::new(shown).style(Style::new().fg(if app.input.is_empty() && !app.insert { MUTED } else { TEXT })).block(block),
        area,
    );
}

fn draw_pickers(frame: &mut Frame, input: Rect, app: &App) {
    if !app.insert || input.y < 4 {
        return;
    }
    let area = Rect { y: input.y.saturating_sub(6), height: 6, ..input };
    if app.input.starts_with('/') && !app.input.contains(' ') {
        let found = slash::filter(&app.input);
        let lines: Vec<Line> = found
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let style = if i == app.slash_at { Style::new().fg(LAVENDER) } else { Style::new().fg(TEXT) };
                Line::styled(format!(" /{}  {}", c.name, c.description), style)
            })
            .collect();
        frame.render_widget(
            Paragraph::new(lines).block(Block::bordered().title(" Comandos ").border_style(Style::new().fg(MAUVE))),
            area,
        );
        return;
    }
    if let Some((_, query)) = mention_query(&app.input, app.cursor) {
        let hits = mention_hits(&app.files, &query);
        let lines: Vec<Line> = hits
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let style = if i == app.mention_at { Style::new().fg(LAVENDER) } else { Style::new().fg(TEXT) };
                Line::styled(format!(" @{p}"), style)
            })
            .collect();
        frame.render_widget(
            Paragraph::new(lines).block(Block::bordered().title(" Arquivos ").border_style(Style::new().fg(MAUVE))),
            area,
        );
    }
}

fn draw_meters(frame: &mut Frame, area: Rect, app: &App) {
    let mut parts = Vec::new();
    if app.prefs.usage {
        if let Some(window) = app.quota.as_ref().and_then(|w| w.iter().min_by_key(|w| w.minutes)) {
            parts.push((format!(" {:.0}% · {} ", window.remaining, window.label), window.remaining / 100.0, GREEN));
        }
    }
    if app.prefs.context && app.tokens > 0 {
        let compact = app.prefs.limit * u64::from(app.prefs.compact_at) / 100;
        let ratio = (app.tokens as f64 / compact as f64).min(1.0);
        parts.push((format!(" {} / {} ", app.tokens, compact), ratio, MAUVE));
    }
    if parts.is_empty() {
        return;
    }
    let text = parts
        .iter()
        .map(|(label, ratio, _)| {
            let filled = ((*ratio) * 10.0).round() as usize;
            format!("{label} {}{}", "█".repeat(filled.min(10)), "░".repeat(10usize.saturating_sub(filled)))
        })
        .collect::<Vec<_>>()
        .join("  ");
    frame.render_widget(Paragraph::new(text).style(Style::new().fg(GREEN)), area);
}

fn draw_teams(frame: &mut Frame, area: Rect, app: &App) {
    let [side, main] = Layout::horizontal([Constraint::Length(28), Constraint::Fill(1)]).areas(area);
    let bots = visible_bots();
    let mut lines = Vec::new();
    let names = std::iter::once(GERAL).chain(bots.iter().map(|b| b.name));
    for (i, name) in names.enumerate() {
        let selected = i == app.teams_chat;
        let marker = if selected { "▌" } else { " " };
        let style = if selected {
            Style::new().bg(SURFACE).fg(LAVENDER).add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(TEXT)
        };
        lines.push(Line::from(vec![
            Span::styled(format!("{marker} "), style),
            Span::styled("● ", Style::new().fg(MUTED)),
            Span::styled(name.to_string(), style),
        ]));
    }
    lines.push(Line::raw(""));
    lines.push(Line::styled(format!("{} Tokens", app.tokens), Style::new().fg(MUTED)));
    frame.render_widget(
        Paragraph::new(lines).block(Block::bordered().border_type(BorderType::Rounded).border_style(Style::new().fg(SURFACE))),
        side,
    );
    let header = if app.teams_chat == 0 {
        " Geral · a mensagem vai para todos os bots".to_string()
    } else {
        format!(" {} · {} · Padrão", bots[app.teams_chat - 1].name, app.provider_label())
    };
    let [head, rest] = Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(main);
    frame.render_widget(Paragraph::new(Span::styled(header, Style::new().fg(MAUVE).add_modifier(Modifier::BOLD))), head);
    let provider = if app.teams_chat == 0 { "Diretor".to_string() } else { bots[app.teams_chat - 1].name.to_string() };
    draw_chat(frame, rest, app, &app.teams_hist[app.teams_chat], &provider);
}

fn draw_consumo(frame: &mut Frame, area: Rect, app: &App) {
    let mut lines = vec![
        Line::styled(" Consumo", Style::new().fg(MAUVE).add_modifier(Modifier::BOLD)),
        Line::from(vec![
            Span::styled(" Route           ", Style::new().fg(MUTED)),
            Span::styled(app.provider_label(), Style::new().fg(GREEN)),
        ]),
        Line::raw(""),
    ];
    if let Some(err) = &app.quota_error {
        lines.push(Line::styled(format!(" {err}"), Style::new().fg(RED)));
    }
    match &app.quota {
        None if app.quota_error.is_none() => {
            lines.push(Line::styled(" Carregando o consumo...", Style::new().fg(LAVENDER)));
        }
        Some(windows) if windows.is_empty() => {
            lines.push(Line::styled(" Este provedor não informa consumo.", Style::new().fg(MUTED)));
        }
        Some(windows) => {
            for window in windows {
                let left = window.remaining.clamp(0.0, 100.0);
                let filled = ((left / 100.0) * 28.0).round() as usize;
                lines.push(Line::styled(format!(" {}", window.label), Style::new().fg(TEXT)));
                lines.push(Line::from(vec![
                    Span::raw("  "),
                    Span::styled("█".repeat(filled), Style::new().fg(GREEN)),
                    Span::styled("░".repeat(28usize.saturating_sub(filled)), Style::new().fg(MUTED)),
                    Span::styled(format!("  {left:.0}% restantes"), Style::new().fg(GREEN)),
                ]));
                if let Some(reset) = &window.resets_at {
                    lines.push(Line::styled(format!("  Reseta {reset}"), Style::new().fg(MUTED)));
                }
                lines.push(Line::raw(""));
            }
        }
        None => {}
    }
    lines.push(Line::styled(
        " Os tokens por dia e por workspace ficam no banco de uso do app.",
        Style::new().fg(MUTED),
    ));
    frame.render_widget(Paragraph::new(lines), area);
}

fn draw_config(frame: &mut Frame, area: Rect, app: &App) {
    let rows = [
        ("Provedor", app.provider_label()),
        ("Modo inicial", MODES[app.mode].to_string()),
        ("Contexto", if app.prefs.context { "Visível" } else { "Oculto" }.into()),
        ("Consumo", if app.prefs.usage { "Visível" } else { "Oculto" }.into()),
        ("Compactar em", format!("{}%", app.prefs.compact_at)),
        ("Limite de tokens", format!("{}K", app.prefs.limit / 1000)),
        ("Modelo", if app.prefs.model.is_empty() { "Padrão da CLI".into() } else { app.prefs.model.clone() }),
        ("Teams", "bots no app e em kaizen /config".into()),
        ("Interface", "Agente Kaizen".into()),
    ];
    let mut lines = vec![Line::styled(" Agente", Style::new().fg(MAUVE).add_modifier(Modifier::BOLD))];
    for (i, (label, value)) in rows.iter().enumerate() {
        let mark = if i == app.config_focus { "▌" } else { " " };
        lines.push(Line::from(vec![
            Span::styled(format!(" {mark} {label:<18}"), Style::new().fg(if i == app.config_focus { LAVENDER } else { TEXT })),
            Span::styled(format!("‹ {value} ›"), Style::new().fg(GREEN)),
        ]));
        if i == 1 {
            lines.push(Line::styled(" Contexto", Style::new().fg(MAUVE).add_modifier(Modifier::BOLD)));
        }
        if i == 2 {
            lines.push(Line::styled(" Consumo", Style::new().fg(MAUVE).add_modifier(Modifier::BOLD)));
        }
    }
    lines.push(Line::raw(""));
    lines.push(Line::styled(
        " Sub agentes, Teams e Skills ficam na aba Configurações do app.",
        Style::new().fg(MUTED),
    ));
    frame.render_widget(Paragraph::new(lines), area);
}

fn mention_query(text: &str, cursor: usize) -> Option<(usize, String)> {
    let before: String = text.chars().take(cursor).collect();
    let at = before.rfind('@')?;
    if at > 0 && before[..at].chars().last().is_some_and(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    let query = before[at + 1..].to_string();
    if query.chars().any(char::is_whitespace) {
        return None;
    }
    Some((before[..at].chars().count(), query))
}

fn mention_hits(files: &[String], query: &str) -> Vec<String> {
    let q = query.to_lowercase();
    files.iter().filter(|f| f.to_lowercase().contains(&q)).take(8).cloned().collect()
}

fn list_files() -> Vec<String> {
    let mut out = Vec::new();
    walk(PathBuf::from("."), "", &mut out, 0);
    out
}

fn walk(dir: PathBuf, prefix: &str, out: &mut Vec<String>, depth: usize) {
    if out.len() >= 300 || depth > 4 {
        return;
    }
    let Ok(entries) = fs::read_dir(&dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name == ".git" || name == "node_modules" || name == "target" {
            continue;
        }
        let rel = if prefix.is_empty() { name.clone() } else { format!("{prefix}/{name}") };
        if entry.path().is_dir() {
            walk(entry.path(), &rel, out, depth + 1);
        } else {
            out.push(rel);
        }
        if out.len() >= 300 {
            return;
        }
    }
}

fn byte_at(text: &str, cursor: usize) -> usize {
    text.char_indices().nth(cursor).map(|(i, _)| i).unwrap_or(text.len())
}

fn load_prefs() -> Prefs {
    let path = config::config_file();
    let Ok(text) = fs::read_to_string(path) else { return Prefs::default() };
    let Ok(json) = serde_json::from_str::<Value>(&text) else { return Prefs::default() };
    let mut prefs = Prefs::default();
    if let Some(p) = json["agent"]["provider"].as_str() {
        prefs.provider = p.to_string();
    }
    if let Some(m) = json["agent"]["model"].as_str() {
        prefs.model = m.to_string();
    }
    if json["agent"]["context"]["display"].as_str() == Some("hidden") {
        prefs.context = false;
    }
    if json["agent"]["usage"]["display"].as_str() == Some("hidden") {
        prefs.usage = false;
    }
    if let Some(n) = json["agent"]["context"]["compact_at"].as_u64() {
        prefs.compact_at = n as u8;
    }
    if let Some(n) = json["agent"]["context"]["limit"].as_u64() {
        prefs.limit = n;
    }
    prefs
}

fn save_prefs(prefs: &Prefs) {
    let path = config::config_file();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let mut json = fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .unwrap_or_else(|| json!({}));
    if !json["agent"].is_object() {
        json["agent"] = json!({});
    }
    json["agent"]["provider"] = json!(prefs.provider);
    json["agent"]["model"] = json!(prefs.model);
    json["agent"]["context"] = json!({
        "display": if prefs.context { "visible" } else { "hidden" },
        "compact_at": prefs.compact_at,
        "limit": prefs.limit,
    });
    json["agent"]["usage"] = json!({
        "display": if prefs.usage { "visible" } else { "hidden" },
    });
    if let Ok(text) = serde_json::to_string_pretty(&json) {
        let _ = fs::write(path, text);
    }
}

fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let x = area.x + area.width.saturating_sub(width) / 2;
    let y = area.y + area.height.saturating_sub(height) / 2;
    Rect::new(x, y, width.min(area.width), height.min(area.height))
}

/// Desenha a aba Chat num buffer, para o teste da tela.
pub fn render_chat() -> String {
    render(0)
}

/// Desenha a aba Teams num buffer, para o teste da tela.
pub fn render_teams() -> String {
    render(1)
}

fn render(tab: usize) -> String {
    let mut app = App::new();
    app.tab = tab;
    let backend = ratatui::backend::TestBackend::new(100, 28);
    let mut terminal = Terminal::new(backend).expect("terminal de teste");
    terminal.draw(|frame| draw(frame, &app)).expect("desenho");
    let buf = terminal.backend().buffer();
    let mut out = String::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            out.push_str(buf[(x, y)].symbol());
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn draw_app(app: &App, width: u16, height: u16) -> ratatui::buffer::Buffer {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("terminal de teste");
        terminal.draw(|frame| draw(frame, app)).expect("desenho");
        terminal.backend().buffer().clone()
    }

    fn row(buf: &ratatui::buffer::Buffer, y: u16) -> String {
        (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect()
    }

    #[test]
    fn navbar_alinha_abas_e_sair_no_canto() {
        let app = App::new();
        let buf = draw_app(&app, 100, 8);
        assert_eq!(row(&buf, 0), format!("╭{}╮", "─".repeat(98)));
        let line = row(&buf, 1);
        assert!(
            line.starts_with("│  Chat   Teams   Consumo   Configurações"),
            "{line}"
        );
        assert!(line.ends_with(" Sair  │"), "{line}");
        assert_eq!(row(&buf, 2), format!("╰{}╯", "─".repeat(98)));
        // O pill " Chat " começa depois da borda e do recuo interno.
        assert_eq!(buf[(3, 1)].bg, SURFACE);
        assert_eq!(buf[(4, 1)].fg, LAVENDER);
        // "Sair" fica no canto, vermelho e sem fundo até o Esc.
        let sair_x = 100 - 2 - QUIT_LABEL.chars().count() as u16;
        assert_eq!(buf[(sair_x + 1, 1)].symbol(), "S");
        assert_eq!(buf[(sair_x + 1, 1)].fg, RED);
        assert_ne!(buf[(sair_x + 1, 1)].bg, RED);
    }

    #[test]
    fn esc_pinta_sair_de_vermelho() {
        let mut app = App::new();
        on_key(&mut app, KeyCode::Esc, KeyModifiers::NONE);
        assert!(app.focus_quit);
        assert!(!app.ask_quit);
        let buf = draw_app(&app, 100, 8);
        let sair_x = 100 - 2 - QUIT_LABEL.chars().count() as u16;
        assert!((sair_x..sair_x + QUIT_LABEL.chars().count() as u16).all(|x| buf[(x, 1)].bg == RED));
        assert_eq!(buf[(sair_x + 1, 1)].fg, BASE);
        // Com o Sair em foco, a aba deixa o destaque.
        assert_ne!(buf[(3, 1)].bg, SURFACE);
        on_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        assert!(app.ask_quit);
        on_key(&mut app, KeyCode::Esc, KeyModifiers::NONE);
        assert!(!app.ask_quit);
        assert!(app.focus_quit);
        on_key(&mut app, KeyCode::Esc, KeyModifiers::NONE);
        assert!(!app.focus_quit);
    }
}
