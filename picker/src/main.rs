use std::env;
use std::error::Error;
use std::io;
use std::process;

use crossterm::cursor::{Hide, Show};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::terminal::{self, EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::execute;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::{Frame, Terminal};

struct Options {
    installed: Option<String>,
    latest: Option<String>,
    versions: Vec<String>,
    color: bool,
    unicode: bool,
}

struct PickerState {
    selected: usize,
    top: usize,
}

fn has_utf8_locale() -> bool {
    for key in ["LC_ALL", "LC_CTYPE", "LANG"] {
        if let Ok(value) = env::var(key) {
            if !value.is_empty() {
                return value.contains("UTF-8")
                    || value.contains("utf-8")
                    || value.contains("UTF8")
                    || value.contains("utf8");
            }
        }
    }
    false
}

fn parse_args() -> Result<Options, String> {
    let mut installed = None;
    let mut latest = None;
    let mut versions = Vec::new();
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--installed" => installed = args.next(),
            "--latest" => latest = args.next(),
            "--" => {
                versions.extend(args.by_ref());
                break;
            }
            _ => versions.push(arg),
        }
    }
    if versions.is_empty() {
        return Err("no versions provided".to_string());
    }
    let color = env::var_os("NO_COLOR").is_none()
        && env::var("TERM").map(|term| term != "dumb").unwrap_or(true);
    Ok(Options {
        installed,
        latest,
        versions,
        color,
        unicode: has_utf8_locale(),
    })
}

fn base_style(color: bool) -> Style {
    if color {
        Style::new()
    } else {
        Style::new()
    }
}

fn colored(style: Style, color: bool, value: Color) -> Style {
    if color {
        style.fg(value)
    } else {
        style
    }
}

fn parse_version(version: &str) -> Option<[u64; 3]> {
    let version = version.trim_start_matches('v');
    let core = version.split('-').next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some([major, minor, patch])
}

fn is_downgrade(selected: &str, installed: Option<&str>) -> bool {
    match (parse_version(selected), installed.and_then(parse_version)) {
        (Some(selected), Some(installed)) => selected < installed,
        _ => false,
    }
}

fn draw(frame: &mut Frame, state: &mut PickerState, options: &Options) {
    let area = frame.area();
    let rows = area.height as usize;
    let cols = area.width as usize;
    let per = if rows > 12 {
        (rows - 7).clamp(4, 15)
    } else if rows > 7 {
        rows - 7
    } else {
        1
    };
    let total = options.versions.len();
    if state.selected < state.top {
        state.top = state.selected;
    }
    if state.selected >= state.top + per {
        state.top = state.selected + 1 - per;
    }
    if state.top + per > total {
        state.top = total.saturating_sub(per);
    }
    let accent = Color::Indexed(45);
    let accent2 = Color::Indexed(51);
    let muted = Color::Indexed(244);
    let good = Color::Indexed(46);
    let warn = Color::Indexed(214);
    let bold = Modifier::BOLD;
    let pointer = if options.unicode { "❯" } else { ">" };
    let up = if options.unicode { "↑" } else { "^" };
    let down = if options.unicode { "↓" } else { "v" };
    let mut lines: Vec<Line> = Vec::new();
    lines.push(Line::from(vec![
        Span::raw("  "),
        Span::styled(
            "opencode version manager",
            colored(base_style(options.color), options.color, accent).add_modifier(bold),
        ),
    ]));
    if let Some(installed) = &options.installed {
        lines.push(Line::from(vec![
            Span::raw("  "),
            Span::styled(
                "installed",
                colored(base_style(options.color), options.color, muted),
            ),
            Span::raw(" "),
            Span::raw(installed.clone()),
            Span::raw("   "),
            Span::styled(
                "latest",
                colored(base_style(options.color), options.color, muted),
            ),
            Span::raw(" "),
            Span::raw(options.latest.clone().unwrap_or_else(|| "unknown".to_string())),
        ]));
    } else {
        lines.push(Line::from(vec![
            Span::raw("  "),
            Span::styled(
                "installed",
                colored(base_style(options.color), options.color, muted),
            ),
            Span::raw(" none   "),
            Span::styled(
                "latest",
                colored(base_style(options.color), options.color, muted),
            ),
            Span::raw(" "),
            Span::raw(options.latest.clone().unwrap_or_else(|| "unknown".to_string())),
        ]));
    }
    lines.push(Line::from(""));
    if state.top > 0 {
        lines.push(Line::from(vec![
            Span::raw("  "),
            Span::styled(
                format!("{} {} newer", up, state.top),
                colored(base_style(options.color), options.color, muted),
            ),
        ]));
    } else {
        lines.push(Line::from(""));
    }
    for row in 0..per {
        let index = state.top + row;
        if index >= total {
            lines.push(Line::from(""));
            continue;
        }
        let version = &options.versions[index];
        if index == state.selected {
            let mut spans = vec![
                Span::raw("  "),
                Span::styled(
                    format!("{} ", pointer),
                    colored(base_style(options.color), options.color, accent),
                ),
            ];
            let mut selected_style = base_style(options.color).add_modifier(bold);
            if options.color {
                selected_style = selected_style.bg(Color::Indexed(236));
            }
            spans.push(Span::styled(version.clone(), selected_style));
            if options.latest.as_deref() == Some(version.as_str()) {
                spans.push(Span::raw("  "));
                spans.push(Span::styled(
                    "latest",
                    colored(base_style(options.color), options.color, good),
                ));
            }
            if options.installed.as_deref() == Some(version.as_str()) {
                spans.push(Span::raw("  "));
                spans.push(Span::styled(
                    "installed",
                    colored(base_style(options.color), options.color, accent2),
                ));
            }
            lines.push(Line::from(spans));
        } else {
            let mut spans = vec![
                Span::raw("    "),
                Span::styled(
                    version.clone(),
                    base_style(options.color).add_modifier(bold),
                ),
            ];
            if options.latest.as_deref() == Some(version.as_str()) {
                spans.push(Span::raw("  "));
                spans.push(Span::styled(
                    "latest",
                    colored(base_style(options.color), options.color, good),
                ));
            }
            if options.installed.as_deref() == Some(version.as_str()) {
                spans.push(Span::raw("  "));
                spans.push(Span::styled(
                    "installed",
                    colored(base_style(options.color), options.color, accent2),
                ));
            }
            lines.push(Line::from(spans));
        }
    }
    if state.top + per < total {
        lines.push(Line::from(vec![
            Span::raw("  "),
            Span::styled(
                format!("{} {} older", down, total - state.top - per),
                colored(base_style(options.color), options.color, muted),
            ),
        ]));
    } else {
        lines.push(Line::from(""));
    }
    let selected_version = &options.versions[state.selected];
    if is_downgrade(selected_version, options.installed.as_deref()) {
        lines.push(Line::from(vec![
            Span::raw("  "),
            Span::styled(
                "warning: downgrade may corrupt your files",
                colored(base_style(options.color), options.color, warn),
            ),
        ]));
    } else {
        lines.push(Line::from(""));
    }
    let help = if cols >= 44 {
        format!(
            "  {} choose   {} install   {} quit",
            if options.unicode { "↑/↓" } else { "up/down" },
            "enter",
            "q"
        )
    } else {
        "  enter install  q quit".to_string()
    };
    lines.push(Line::from(Span::styled(
        help,
        colored(base_style(options.color), options.color, accent2),
    )));
    frame.render_widget(Paragraph::new(lines), area);
}

fn event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stderr>>,
    options: &Options,
) -> Result<Option<String>, Box<dyn Error>> {
    let total = options.versions.len();
    let selected = options
        .installed
        .as_ref()
        .and_then(|installed| options.versions.iter().position(|v| v == installed))
        .unwrap_or(0);
    let mut state = PickerState { selected, top: 0 };
    loop {
        terminal.draw(|frame| draw(frame, &mut state, options))?;
        let key = match event::read()? {
            Event::Key(key) => key,
            Event::Resize(_, _) => continue,
            _ => continue,
        };
        if key.kind == KeyEventKind::Release {
            continue;
        }
        match key {
            KeyEvent {
                code: KeyCode::Char('c'),
                modifiers,
                ..
            } if modifiers.contains(KeyModifiers::CONTROL) => return Ok(None),
            KeyEvent {
                code: KeyCode::Up | KeyCode::Char('k'),
                ..
            } => state.selected = (state.selected + total - 1) % total,
            KeyEvent {
                code: KeyCode::Down | KeyCode::Char('j'),
                ..
            } => state.selected = (state.selected + 1) % total,
            KeyEvent {
                code: KeyCode::PageUp,
                ..
            } => {
                let step = 10.min(state.selected);
                state.selected -= step;
            }
            KeyEvent {
                code: KeyCode::PageDown,
                ..
            } => state.selected = (state.selected + 10).min(total - 1),
            KeyEvent {
                code: KeyCode::Home | KeyCode::Char('g'),
                ..
            } => state.selected = 0,
            KeyEvent {
                code: KeyCode::End | KeyCode::Char('G'),
                ..
            } => state.selected = total - 1,
            KeyEvent {
                code: KeyCode::Enter,
                ..
            } => return Ok(Some(options.versions[state.selected].clone())),
            KeyEvent {
                code: KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('Q'),
                ..
            } => return Ok(None),
            _ => {}
        }
    }
}

fn run(options: &Options) -> Result<Option<String>, Box<dyn Error>> {
    terminal::enable_raw_mode()?;
    execute!(io::stderr(), EnterAlternateScreen, Hide)?;
    let backend = CrosstermBackend::new(io::stderr());
    let mut terminal = Terminal::new(backend)?;
    let result = event_loop(&mut terminal, options);
    let _ = terminal::disable_raw_mode();
    let _ = execute!(io::stderr(), LeaveAlternateScreen, Show);
    let _ = terminal.show_cursor();
    result
}

fn main() {
    let options = match parse_args() {
        Ok(options) => options,
        Err(message) => {
            eprintln!("opencode-picker: {}", message);
            process::exit(2);
        }
    };
    match run(&options) {
        Ok(Some(version)) => {
            println!("{}", version);
        }
        Ok(None) => process::exit(1),
        Err(error) => {
            eprintln!("opencode-picker: {}", error);
            process::exit(2);
        }
    }
}
