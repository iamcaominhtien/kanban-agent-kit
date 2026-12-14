//! The TUI key `A` with no `kanban-kit-app` anywhere shows the same message as `kanban-kit app`.
//! Its own test file: it empties PATH for the whole process, so no other test may share it.
mod common;
use common::*;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use kit_cli::tui::App;
use kit_core::{Engine, Env, Scope};
use ratatui::backend::TestBackend;
use ratatui::Terminal;

#[test]
fn key_a_without_the_window_binary_shows_the_message_in_the_status_line() {
    let sb = Sb::new(); // needs git on PATH
    std::env::set_var("PATH", "");
    let mut app = App::new(Engine::new(Env::new(sb.home(), &sb.proj())), Scope::User);
    app.on_key(KeyEvent::new(KeyCode::Char('A'), KeyModifiers::NONE));
    let mut t = Terminal::new(TestBackend::new(200, 40)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
    let b = t.backend().buffer().clone();
    let w = b.area.width as usize;
    let text: String = b
        .content()
        .chunks(w)
        .map(|r| r.iter().map(|c| c.symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        text.contains("kanban-kit-app") && text.contains("was not found"),
        "{text}"
    );
}
