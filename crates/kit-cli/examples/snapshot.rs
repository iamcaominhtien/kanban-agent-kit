//! Dev tool: render the TUI to a coloured HTML file so it can be looked at.
//!   cargo run -p kit-cli --example snapshot -- OUT.html WIDTH HEIGHT SCOPE KEYS...
//! KEYS are tokens: tab down up pgdn pgup home end space enter esc, or one character.
//! Uses $HOME and the current directory, read only (it never presses y).
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use kit_cli::tui::App;
use kit_core::{Engine, Env, Scope};
use ratatui::backend::TestBackend;
use ratatui::style::{Color, Modifier};
use ratatui::Terminal;

fn css(c: Color, default: &str, light: bool) -> String {
    if light {
        // a typical light terminal palette (Solarized-like ANSI colours)
        return match c {
            Color::Reset => default.into(),
            Color::Red => "#dc322f".into(),
            Color::Green => "#2a7f2a".into(),
            Color::Yellow => "#9a6700".into(),
            Color::Cyan => "#0f7f8f".into(),
            Color::DarkGray => "#7a8590".into(),
            Color::Gray => "#586069".into(),
            Color::Black => "#000000".into(),
            Color::White => "#24292f".into(),
            _ => default.into(),
        };
    }
    match c {
        Color::Reset => default.into(),
        Color::Black => "#000000".into(),
        Color::Red => "#e5534b".into(),
        Color::Green => "#57ab5a".into(),
        Color::Yellow => "#daaa3f".into(),
        Color::Blue => "#539bf5".into(),
        Color::Magenta => "#b083f0".into(),
        Color::Cyan => "#39c5cf".into(),
        Color::Gray => "#909dab".into(),
        Color::DarkGray => "#636e7b".into(),
        Color::White => "#cdd9e5".into(),
        Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
        _ => default.into(),
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let out = a[0].clone();
    let (w, h): (u16, u16) = (a[1].parse().unwrap(), a[2].parse().unwrap());
    let scope = if a[3] == "user" {
        Scope::User
    } else {
        Scope::Project
    };
    let env = Env::detect().unwrap();
    let mut app = App::new(Engine::new(env), scope);
    for t in &a[4..] {
        let code = match t.as_str() {
            "tab" => KeyCode::Tab,
            "down" => KeyCode::Down,
            "up" => KeyCode::Up,
            "pgdn" => KeyCode::PageDown,
            "pgup" => KeyCode::PageUp,
            "home" => KeyCode::Home,
            "end" => KeyCode::End,
            "space" => KeyCode::Char(' '),
            "enter" => KeyCode::Enter,
            "esc" => KeyCode::Esc,
            s => KeyCode::Char(s.chars().next().unwrap()),
        };
        app.on_key(KeyEvent::new(code, KeyModifiers::NONE));
    }
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| app.draw(f)).unwrap();
    let buf = term.backend().buffer().clone();
    let light = std::env::var("THEME")
        .map(|t| t == "light")
        .unwrap_or(false);
    let (bg0, fg0) = if light {
        ("#ffffff", "#24292f")
    } else {
        ("#22272e", "#adbac7")
    };
    let mut html = format!("<!doctype html><meta charset=utf-8><body style='margin:0;background:{bg0}'><pre style=\"margin:12px;font:14px/1.25 Menlo,Consolas,monospace;color:{fg0}\">");
    for y in 0..h {
        for x in 0..w {
            let c = &buf[(x, y)];
            let (mut fg, mut bg) = (css(c.fg, fg0, light), css(c.bg, bg0, light));
            if c.modifier.contains(Modifier::REVERSED) {
                std::mem::swap(&mut fg, &mut bg);
                if bg == bg0 {
                    bg = fg0.into();
                }
            }
            let bold = if c.modifier.contains(Modifier::BOLD) {
                "font-weight:700;"
            } else {
                ""
            };
            let sym = c.symbol().replace('&', "&amp;").replace('<', "&lt;");
            html.push_str(&format!(
                "<span style='color:{fg};background:{bg};{bold}'>{sym}</span>"
            ));
        }
        html.push('\n');
    }
    html.push_str("</pre>");
    std::fs::write(out, html).unwrap();
}
