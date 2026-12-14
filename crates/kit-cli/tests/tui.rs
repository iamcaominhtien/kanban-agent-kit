mod common;
use common::Sb;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use kit_cli::tui::{Action, App, Mode};
use kit_core::{Engine, Env, Scope};
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use std::fs;

fn key(c: KeyCode) -> KeyEvent {
    KeyEvent::new(c, KeyModifiers::NONE)
}
fn ch(c: char) -> KeyEvent {
    key(KeyCode::Char(c))
}

/// A skill whose listing line `- <name>: <description>` is exactly `total` chars.
fn frontmatter(total: usize, head: &str) -> String {
    let name = head
        .trim_start_matches("name: ")
        .split('\n')
        .next()
        .unwrap()
        .to_string();
    let desc = "a".repeat(total - format!("- {name}: ").len());
    format!("---\nname: {name}\ndescription: {desc}\n---\nbody\n")
}

fn fixture() -> (Sb, App) {
    let sb = Sb::new();
    sb.write(&sb.user_settings(), "{\n  \"enabledPlugins\": {\n    \"a@m\": true,\n    \"b@m\": true,\n    \"c@m\": true\n  }\n}\n");
    sb.write(
        &sb.home().join(".claude/skills/s1/SKILL.md"),
        &frontmatter(318, "name: s1\ndescription: "),
    );
    sb.write(
        &sb.home().join(".claude/skills/s2/SKILL.md"),
        &frontmatter(318, "name: s2\ndescription: "),
    );
    let env = Env::new(sb.home(), &sb.proj());
    let app = App::new(Engine::new(env), Scope::User);
    (sb, app)
}

fn screen(app: &mut App) -> String {
    let mut term = Terminal::new(TestBackend::new(110, 30)).unwrap();
    term.draw(|f| app.draw(f)).unwrap();
    let buf = term.backend().buffer().clone();
    let w = buf.area.width as usize;
    buf.content()
        .chunks(w)
        .map(|r| {
            r.iter()
                .map(|c| c.symbol())
                .collect::<String>()
                .trim_end()
                .to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
        // paths are written with backslashes on Windows: the checks compare with slashes
        .replace('\\', "/")
}

fn total_of(s: &str) -> u64 {
    let i = s.find("Listed pieces on: ~").unwrap() + "Listed pieces on: ~".len();
    s[i..].split_whitespace().next().unwrap().parse().unwrap()
}

#[test]
fn tc29_tabs_navigation_toggle_and_total() {
    let (_sb, mut app) = fixture();
    let s = screen(&mut app);
    assert!(
        s.contains("Plugins") && s.contains("Scope: user") && s.contains("(estimate)"),
        "{s}"
    );
    assert!(s.contains("[x] a@m"));
    for t in [
        "MCP",
        "Skills",
        "Agents",
        "Desktop tools",
        "Built-in tools",
        "Limits",
        "Bundles",
        "Jobs",
        "Inbox",
    ] {
        app.on_key(key(KeyCode::Right));
        assert!(screen(&mut app).contains(t));
    }
    app.on_key(key(KeyCode::Right)); // wraps
    assert_eq!(app.tab, 0);
    app.on_key(key(KeyCode::Down));
    app.on_key(key(KeyCode::Down));
    app.on_key(key(KeyCode::Up));
    assert_eq!(app.sel[0], 1);
    app.on_key(ch(' '));
    let s = screen(&mut app);
    assert!(
        s.contains("[ ] b@m") && s.contains("b@m") && s.contains(" *"),
        "{s}"
    );
    app.on_key(ch(' ')); // toggle back: pending cleared
    assert_eq!(app.pending_count(), 0);
    // skills tab: total goes down by the skill's estimate
    app.on_key(key(KeyCode::Right));
    app.on_key(key(KeyCode::Right));
    let before = total_of(&screen(&mut app));
    app.on_key(ch(' '));
    let after = total_of(&screen(&mut app));
    assert_eq!(before - after, 100);
    app.on_key(ch(' '));
    assert_eq!(total_of(&screen(&mut app)), before);
}

#[test]
fn tc30_scope_switch_keeps_pending_per_scope() {
    let sb = Sb::new();
    sb.write(
        &sb.user_settings(),
        "{\n  \"enabledPlugins\": {\"a@m\": true}\n}\n",
    );
    sb.write(
        &sb.local_settings(),
        "{\n  \"enabledPlugins\": {\"a@m\": false}\n}\n",
    );
    let mut app = App::new(Engine::new(Env::new(sb.home(), &sb.proj())), Scope::User);
    let s = screen(&mut app).replace('\\', "/");
    assert!(
        s.contains("Scope: user") && s.contains("[x] a@m") && s.contains(".claude/settings.json"),
        "{s}"
    );
    app.on_key(ch('p'));
    let s = screen(&mut app);
    assert!(
        s.contains("Scope: project") && s.contains("[ ] a@m") && s.contains("settings.local.json"),
        "{s}"
    );
    app.on_key(ch(' ')); // pending enable in project scope
    app.on_key(ch('u'));
    assert!(screen(&mut app).contains("[x] a@m"));
    assert_eq!(app.pending_count(), 1, "not dropped, not written");
    assert_eq!(
        sb.read(&sb.local_settings()),
        "{\n  \"enabledPlugins\": {\"a@m\": false}\n}\n"
    );
    app.on_key(ch('p'));
    assert!(
        screen(&mut app).contains("[x] a@m"),
        "pending shown again on return"
    );
}

#[test]
fn tc31_preview_then_confirm_writes_exactly_the_diff() {
    let (sb, mut app) = fixture();
    let before = sb.read(&sb.user_settings());
    app.on_key(ch(' ')); // a@m off
    app.on_key(key(KeyCode::Right));
    app.on_key(key(KeyCode::Right)); // skills
    app.on_key(ch(' ')); // s1 off
    app.on_key(ch('w'));
    let s = screen(&mut app);
    assert!(matches!(app.mode, Mode::Preview(_)), "{s}");
    assert!(
        s.contains("-    \"a@m\": true,")
            && s.contains("+    \"a@m\": false,")
            && s.contains("\"s1\": \"off\""),
        "{s}"
    );
    assert_eq!(
        sb.read(&sb.user_settings()),
        before,
        "nothing written before confirm"
    );
    app.on_key(ch('y'));
    let s = screen(&mut app);
    assert!(s.contains("saved") && s.contains("backups"), "{s}");
    let after = sb.read(&sb.user_settings());
    assert!(after.contains("\"a@m\": false") && after.contains("\"s1\": \"off\""));
    assert_eq!(sb.backups().len(), 1);
    assert_eq!(app.pending_count(), 0);
    app.on_key(ch('x')); // dismiss the message
    assert!(screen(&mut app).contains("Skills"));
}

#[test]
fn tc32_cancel_writes_nothing() {
    let (sb, mut app) = fixture();
    let before = sb.read(&sb.user_settings());
    app.on_key(ch(' '));
    app.on_key(ch('w'));
    assert!(matches!(app.mode, Mode::Preview(_)));
    assert_eq!(app.on_key(ch('n')), Action::None);
    assert_eq!(app.mode, Mode::List);
    assert_eq!(app.pending_count(), 1, "pending kept after cancel");
    app.on_key(ch('w'));
    app.on_key(key(KeyCode::Esc));
    assert_eq!(app.mode, Mode::List);
    // quit with pending asks first; any key other than y keeps editing
    assert_eq!(app.on_key(ch('q')), Action::None);
    assert_eq!(app.mode, Mode::ConfirmQuit);
    assert_eq!(app.on_key(ch('n')), Action::None);
    assert_eq!(app.on_key(ch('q')), Action::None);
    assert_eq!(app.on_key(ch('y')), Action::Quit);
    // Ctrl+C inside the preview quits without writing
    app.on_key(ch('w'));
    assert_eq!(
        app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)),
        Action::Interrupt
    );
    assert_eq!(sb.read(&sb.user_settings()), before);
    assert!(sb.backups().is_empty());
    let tmp: Vec<_> = fs::read_dir(sb.home().join(".claude"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains(".tmp"))
        .collect();
    assert!(tmp.is_empty());
}

#[test]
fn quitting_without_pending_is_immediate_and_uncontrollable_items_explain() {
    let (_sb, mut app) = fixture();
    assert_eq!(app.on_key(ch('q')), Action::Quit);
    // a server turned off for every project is read-only in a project: toggling shows where
    let sb = Sb::new();
    sb.write(
        &sb.claude_json(),
        "{\n  \"mcpServers\": {\"kanban\": {\"command\": \"k\"}}\n}",
    );
    sb.ok(&["disable", "mcp", "kanban", "--scope", "user"]);
    let mut app = App::new(Engine::new(Env::new(sb.home(), &sb.proj())), Scope::Project);
    app.on_key(key(KeyCode::Right));
    app.on_key(key(KeyCode::Down)); // 'all connectors', then computer-use, then kanban
    app.on_key(key(KeyCode::Down));
    app.on_key(ch(' '));
    let s = screen(&mut app);
    assert!(
        s.contains("cannot be changed at this scope") && s.contains("user scope"),
        "{s}"
    );
}

#[test]
fn tc31_project_scope_writes_local_settings() {
    let sb = Sb::new();
    sb.write(
        &sb.home().join(".claude/skills/s1/SKILL.md"),
        &frontmatter(318, "name: s1\ndescription: "),
    );
    sb.write(
        &sb.user_settings(),
        "{\n  \"enabledPlugins\": {\n    \"a@m\": true\n  }\n}\n",
    );
    let user_before = sb.read(&sb.user_settings());
    let mut app = App::new(Engine::new(Env::new(sb.home(), &sb.proj())), Scope::Project);
    app.on_key(ch(' ')); // plugin a@m off at project scope
    app.on_key(key(KeyCode::Right));
    app.on_key(key(KeyCode::Right));
    app.on_key(ch(' ')); // skill s1 off
    app.on_key(ch('w'));
    let s = screen(&mut app);
    assert!(s.contains("settings.local.json"), "{s}");
    app.on_key(ch('y'));
    let v: serde_json::Value = serde_json::from_str(&sb.read(&sb.local_settings())).unwrap();
    assert_eq!(v["enabledPlugins"]["a@m"], false);
    assert_eq!(v["skillOverrides"]["s1"], "off");
    assert_eq!(
        sb.read(&sb.user_settings()),
        user_before,
        "user file untouched"
    );
}

#[test]
fn s9_confirm_never_writes_a_diff_the_user_did_not_see() {
    let (sb, mut app) = fixture();
    app.on_key(ch(' ')); // a@m off
    app.on_key(ch('w'));
    // the file changes after the preview was drawn
    let changed = sb
        .read(&sb.user_settings())
        .replace("\"c@m\": true", "\"c@m\": false");
    sb.write(&sb.user_settings(), &changed);
    app.on_key(ch('y'));
    let s = screen(&mut app);
    assert!(s.contains("changed since"), "{s}");
    assert_eq!(
        sb.read(&sb.user_settings()),
        changed,
        "nothing written on the first y"
    );
    app.on_key(ch('y')); // now the user has seen the new diff
    let after = sb.read(&sb.user_settings());
    assert!(after.contains("\"a@m\": false") && after.contains("\"c@m\": false"));
}

#[test]
fn s10_tui_dry_run_never_writes_and_shared_targets_the_committed_file() {
    let (sb, mut app) = fixture();
    let before = sb.read(&sb.user_settings());
    app.dry_run = true;
    app.on_key(ch(' '));
    app.on_key(ch('w'));
    app.on_key(ch('y'));
    assert!(screen(&mut app).contains("dry run"));
    assert_eq!(sb.read(&sb.user_settings()), before);
    assert!(sb.backups().is_empty());

    let sb = Sb::new();
    sb.write(
        &sb.user_settings(),
        "{\n  \"enabledPlugins\": {\n    \"a@m\": true\n  }\n}\n",
    );
    let mut app = App::new(Engine::new(Env::new(sb.home(), &sb.proj())), Scope::Project);
    app.shared = true;
    app.on_key(ch(' '));
    app.on_key(ch('w'));
    app.on_key(ch('y'));
    assert!(sb.proj().join(".claude/settings.json").exists());
    assert!(!sb.local_settings().exists());
}
