//! Tela de terminal do Kaizen, no desenho do terraforme: abas, chat, Teams e rodapé.

use std::io::{self, stdout};
use std::time::Duration;

use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::ExecutableCommand;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Paragraph};
use ratatui::{Frame, Terminal};
use terra_cli::adapter::RunOptions;
use terra_cli::event::AgentEvent;
use terra_cli::process;
use terra_cli::providers_facade;

use crate::teams::{BOTS, GERAL};

const TABS: [&str; 8] = [
    "Chat",
    "Teams",
    "Terminal",
    "Docs",
    "Consumo",
    "Extensões",
    "Orquestrador",
    "Configurações",
];

const BASE: Color = Color::Rgb(0x1e, 0x1e, 0x2e);
const TEXT: Color = Color::Rgb(0xcd, 0xd6, 0xf4);
const MUTED: Color = Color::Rgb(0xa6, 0xad, 0xc8);
const MAUVE: Color = Color::Rgb(0xcb, 0xa6, 0xf7);
const LAVENDER: Color = Color::Rgb(0xb4, 0xbe, 0xfe);
const GREEN: Color = Color::Rgb(0xa6, 0xe3, 0xa1);
const RED: Color = Color::Rgb(0xf3, 0x8b, 0xa8);
const SURFACE: Color = Color::Rgb(0x45, 0x47, 0x5a);

struct App {
    tab: usize,
    insert: bool,
    input: String,
    chat: Vec<String>,
    teams_chat: usize,
    teams_hist: Vec<Vec<String>>,
    status: &'static str,
    mode: usize,
    quit: bool,
    ask_quit: bool,
}

const MODES: [&str; 5] = ["Agente", "Yolo", "Manual", "Accept Edits", "Plan Mode"];

impl App {
    fn new() -> Self {
        Self {
            tab: 0,
            insert: false,
            input: String::new(),
            chat: Vec::new(),
            teams_chat: 0,
            teams_hist: vec![Vec::new(); BOTS.len() + 1],
            status: "Ocioso",
            mode: 3,
            quit: false,
            ask_quit: false,
        }
    }

    fn help(&self) -> &'static str {
        if self.ask_quit {
            return " ←/→ escolher · Enter confirmar · Esc cancelar";
        }
        if self.insert {
            " Enter enviar · Esc parar · / comando"
        } else if self.status == "Pensando" {
            " Esc interromper · i escrever · Shift+Tab modo · Tab trocar aba"
        } else {
            " i escrever · Shift+Tab modo · PgUp/PgDn rolar · Tab trocar aba · Esc ir para Sair"
        }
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
            KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => app.ask_quit = false,
            _ => {}
        }
        return;
    }
    if code == KeyCode::Tab && modifiers.contains(KeyModifiers::SHIFT) {
        app.mode = (app.mode + 1) % MODES.len();
        return;
    }
    if code == KeyCode::Tab {
        app.tab = (app.tab + 1) % TABS.len();
        app.insert = false;
        return;
    }
    if code == KeyCode::Esc {
        if app.insert {
            app.insert = false;
        } else {
            app.ask_quit = true;
        }
        return;
    }
    if !app.insert && code == KeyCode::Char('i') {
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
    match code {
        KeyCode::Char(c) => app.input.push(c),
        KeyCode::Backspace => {
            app.input.pop();
        }
        KeyCode::Enter => submit(app),
        _ => {}
    }
}

fn submit(app: &mut App) {
    let text = app.input.trim().to_string();
    app.input.clear();
    if text.is_empty() {
        return;
    }
    if app.tab == 0 {
        app.chat.push(format!("você: {text}"));
        app.status = "Pensando";
        match ask_provider(&text) {
            Ok(reply) => app.chat.push(reply),
            Err(e) => app.chat.push(e),
        }
        app.status = "Ocioso";
        return;
    }
    if app.tab == 1 {
        let slot = app.teams_chat;
        app.teams_hist[slot].push(format!("você: {text}"));
        app.status = "Pensando";
        let target = if slot == 0 { "diretor" } else { visible_bots()[slot - 1].id };
        match ask_bot(target, &text) {
            Ok(reply) => {
                app.teams_hist[slot].push(reply.clone());
                if slot != 0 {
                    app.teams_hist[0].push(reply);
                }
            }
            Err(e) => app.teams_hist[slot].push(e),
        }
        app.status = "Ocioso";
    }
}

fn visible_bots() -> Vec<&'static crate::teams::Bot> {
    BOTS.iter().filter(|b| !b.off).collect()
}

fn ask_provider(prompt: &str) -> Result<String, String> {
    let provider = match providers_facade::create("claude") {
        Ok(provider) => provider,
        Err(_) => ask_any()?,
    };
    run_cli(provider.adapter.as_ref(), &provider.binary, prompt, None)
}

fn ask_bot(id: &str, prompt: &str) -> Result<String, String> {
    let bot = BOTS.iter().find(|b| b.id == id).ok_or_else(|| format!("bot desconhecido: {id}"))?;
    let instructions = terra_agente_prompt(bot);
    let provider = providers_facade::create("claude").or_else(|_| ask_any())?;
    run_cli(provider.adapter.as_ref(), &provider.binary, prompt, Some(&instructions))
}

fn ask_any() -> Result<providers_facade::Provider, String> {
    providers_facade::list()
        .into_iter()
        .find(|p| p.installed)
        .ok_or_else(|| "nenhum provedor no PATH".to_string())
        .and_then(|p| providers_facade::create(p.id))
}

fn terra_agente_prompt(bot: &crate::teams::Bot) -> String {
    format!("Sua função: {}. {}", bot.name, bot.role)
}

fn run_cli(
    adapter: &dyn terra_cli::adapter::CliAdapter,
    binary: &std::path::Path,
    prompt: &str,
    instructions: Option<&str>,
) -> Result<String, String> {
    let opts = RunOptions {
        instructions: instructions.map(str::to_string),
        permission_mode: Some("acceptEdits".into()),
        ..Default::default()
    };
    let args = adapter.args(&opts, None, prompt);
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let stdout = if adapter.prompt_on_stdin() {
        process::capture_with_input(binary, &arg_refs, &[], prompt)?
    } else {
        process::capture(binary, &arg_refs)?
    };
    let mut text = String::new();
    for line in stdout.lines() {
        for event in adapter.parse_line(line) {
            if let AgentEvent::Text { text: piece } = event {
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(&piece);
            }
        }
    }
    if text.is_empty() {
        text = stdout.trim().to_string();
    }
    if text.is_empty() {
        Err("o provedor não respondeu".into())
    } else {
        Ok(text)
    }
}

fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    frame.render_widget(Block::new().style(Style::new().bg(BASE).fg(TEXT)), area);
    let [nav, body, foot] = Layout::vertical([Constraint::Length(3), Constraint::Fill(1), Constraint::Length(1)]).areas(area);
    draw_nav(frame, nav, app);
    match app.tab {
        0 => draw_chat(frame, body, app, &app.chat, "Claude"),
        1 => draw_teams(frame, body, app),
        i => {
            let text = format!(" {}", TABS[i]);
            frame.render_widget(Paragraph::new(text).style(Style::new().fg(MAUVE).add_modifier(Modifier::BOLD)), body);
        }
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
        .border_style(Style::new().fg(SURFACE))
        .style(Style::new().bg(BASE));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let mut spans = Vec::new();
    for (i, title) in TABS.iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw(" "));
        }
        let style = if i == app.tab {
            Style::new().bg(SURFACE).fg(LAVENDER).add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(MUTED)
        };
        spans.push(Span::styled(format!(" {title} "), style));
    }
    spans.push(Span::raw("  "));
    spans.push(Span::styled(" Sair ", Style::new().fg(RED).add_modifier(Modifier::BOLD)));
    frame.render_widget(Paragraph::new(Line::from(spans)), inner);
}

fn draw_chat(frame: &mut Frame, area: Rect, app: &App, history: &[String], provider: &str) {
    let [hist, input, badges] = Layout::vertical([Constraint::Fill(1), Constraint::Length(5), Constraint::Length(2)]).areas(area);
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
        let lines: Vec<Line> = history.iter().map(|l| Line::raw(l.clone())).collect();
        frame.render_widget(Paragraph::new(lines), hist);
    }
    draw_input(frame, input, app, provider);
    frame.render_widget(
        Paragraph::new(Span::styled(format!(" Modo: {} ", MODES[app.mode]), Style::new().fg(GREEN).add_modifier(Modifier::BOLD))),
        badges,
    );
}

fn draw_input(frame: &mut Frame, area: Rect, app: &App, provider: &str) {
    let title = Line::from(vec![
        Span::styled(format!(" {provider} "), Style::new().bg(SURFACE).fg(LAVENDER).add_modifier(Modifier::BOLD)),
        Span::styled(" Modelo padrão ", Style::new().fg(TEXT)),
    ]);
    let status = Span::styled(format!(" {} ", app.status), Style::new().fg(if app.status == "Ocioso" { GREEN } else { MAUVE }));
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(if app.insert { MAUVE } else { SURFACE }))
        .title(title)
        .title(status.into_right_aligned_line())
        .style(Style::new().bg(BASE).fg(TEXT));
    let text = if app.input.is_empty() && !app.insert {
        "Pressione i para escrever"
    } else {
        app.input.as_str()
    };
    frame.render_widget(Paragraph::new(text).style(Style::new().fg(if app.input.is_empty() { MUTED } else { TEXT })).block(block), area);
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
    lines.push(Line::styled("0 Tokens", Style::new().fg(MUTED)));
    frame.render_widget(
        Paragraph::new(lines).block(Block::bordered().border_type(BorderType::Rounded).border_style(Style::new().fg(SURFACE))),
        side,
    );
    let header = if app.teams_chat == 0 {
        " Geral · a mensagem vai para todos os bots".to_string()
    } else {
        format!(" {} · Claude · Padrão", bots[app.teams_chat - 1].name)
    };
    let [head, rest] = Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(main);
    frame.render_widget(Paragraph::new(Span::styled(header, Style::new().fg(MAUVE).add_modifier(Modifier::BOLD))), head);
    let provider = if app.teams_chat == 0 { "Diretor" } else { bots[app.teams_chat - 1].name };
    draw_chat(frame, rest, app, &app.teams_hist[app.teams_chat], provider);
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
