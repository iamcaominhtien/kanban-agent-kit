//! End-to-end rendered TUI tests for Antigravity (`Agent: Antigravity`) across all 6 tabs.
mod common;
use common::*;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use kit_cli::tui::App;
use kit_core::{Engine, Env, Harness, Scope};
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::Terminal;

fn key(c: KeyCode) -> KeyEvent {
    KeyEvent::new(c, KeyModifiers::NONE)
}
fn press(app: &mut App, keys: &str) {
    for c in keys.chars() {
        app.on_key(key(KeyCode::Char(c)));
    }
}
fn render(app: &mut App, w: u16, h: u16) -> Buffer {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
    t.backend().buffer().clone()
}
fn text(b: &Buffer) -> String {
    let w = b.area.width as usize;
    b.content()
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
}

fn agy_sandbox() -> Sb {
    let sb = Sb::new();
    // Put a Claude limits.json in sandbox HOME to prove Antigravity TUI never shows it
    sb.write(
        &sb.home().join(".claude/kanban-kit/limits.json"),
        "{\"opus\": 1, \"sonnet\": 3}\n",
    );
    sb.write(
        &sb.home().join(".gemini/config/config.json"),
        "{\n  \"plugins\": {\n    \"demo\": {\n      \"installProvenance\": {\"installedAt\": \"2026-12-10T00:00:00Z\"}\n    }\n  }\n}\n",
    );
    sb.write(
        &sb.home().join(".gemini/config/plugins/demo/plugin.json"),
        "{\n  \"name\": \"demo\"\n}\n",
    );
    sb.write(
        &sb.home()
            .join(".gemini/config/plugins/demo/skills/demo-skill/SKILL.md"),
        "---\nname: demo-skill\ndescription: Demo plugin skill\n---\nBody\n",
    );
    sb.write(
        &sb.home().join(".gemini/config/mcp_config.json"),
        "{\n  \"mcpServers\": {\n    \"kanban\": {\n      \"command\": \"kanban-mcp\"\n    }\n  }\n}\n",
    );
    sb.write(
        &sb.home()
            .join(".gemini/antigravity/mcp/kanban/get_ticket.json"),
        "{\"name\":\"get_ticket\"}",
    );
    sb.write(
        &sb.home().join(".gemini/config/hooks.json"),
        "{\n  \"lint-check\": {\n    \"PostToolUse\": [{\"matcher\": \"run_command\", \"hooks\": [{\"command\": \"./lint.sh\"}]}]\n  }\n}\n",
    );
    sb.write(
        &sb.home().join(".gemini/config/skills/my-skill/SKILL.md"),
        "---\nname: my-skill\ndescription: Loose skill\n---\nBody\n",
    );
    sb.write(
        &sb.home().join(".gemini/config/agents/my-agent.md"),
        "---\nname: my-agent\ndescription: Standalone Antigravity agent\nmodel: flash\n---\nBody\n",
    );
    sb
}

#[test]
fn switch_harness_key_toggles_claude_and_antigravity_and_adapts_tabs() {
    let sb = agy_sandbox();
    let mut app = App::new(
        Engine::new(Env::with_harness(sb.home(), &sb.proj(), Harness::Claude)),
        Scope::Project,
    );
    let t_claude = text(&render(&mut app, 110, 24));
    assert!(t_claude.contains("Agent: Claude Code"), "{t_claude}");
    assert!(t_claude.contains("Desktop"), "{t_claude}");
    assert!(t_claude.contains("Limits"), "{t_claude}");

    // Press `a` to switch to Antigravity
    press(&mut app, "a");
    let t_agy = text(&render(&mut app, 80, 24));
    assert!(t_agy.contains("Agent: Antigravity"), "{t_agy}");
    assert!(t_agy.contains("Scope: user"), "{t_agy}");
    assert!(t_agy.contains("Hooks"), "{t_agy}");
    assert!(t_agy.contains("Bundles"), "{t_agy}");
    assert!(!t_agy.contains("Desktop"), "Desktop tab leaked:\n{t_agy}");
    assert!(t_agy.contains("Limits"), "Limits tab missing:\n{t_agy}");
    assert!(!t_agy.contains("200k"), "200k leaked:\n{t_agy}");
    assert!(
        !t_agy.contains("no transcripts found"),
        "Claude fallback subtitle leaked:\n{t_agy}"
    );
    assert!(
        t_agy.contains("Antigravity configs & cached lazy MCP listings"),
        "{t_agy}"
    );

    // Cycle all 9 Antigravity tabs (all except Claude Desktop tools tab 4)
    let mut visited = Vec::new();
    for _ in 0..9 {
        visited.push(app.tab);
        let _screen = text(&render(&mut app, 100, 24));
        app.on_key(key(KeyCode::Tab));
    }
    assert_eq!(visited, vec![0, 1, 2, 3, 5, 6, 7, 8, 9]);
    assert_eq!(app.tab, 0); // wrapped cleanly back to Plugins

    // Stage a pending toggle on Plugins (`demo`), then `a` must refuse switching
    press(&mut app, " ");
    assert_eq!(app.pending_count(), 1);
    press(&mut app, "a");
    let warn = text(&render(&mut app, 100, 24));
    assert!(warn.contains("pending change(s)"), "{warn}");
    // Dismiss message, review diff (`w`), confirm (`y`)
    app.on_key(key(KeyCode::Esc));
    press(&mut app, "w");
    let diff = text(&render(&mut app, 100, 24));
    assert!(diff.contains("\"enabled\": false"), "{diff}");
    press(&mut app, "y");
    assert_eq!(app.pending_count(), 0);
    app.on_key(key(KeyCode::Esc)); // dismiss write confirmation message
    assert!(sb
        .read(&sb.home().join(".gemini/config/config.json"))
        .contains("\"enabled\": false"));

    // Now `a` switches cleanly back to Claude Code
    press(&mut app, "a");
    let back = text(&render(&mut app, 110, 24));
    assert!(back.contains("Agent: Claude Code"), "{back}");
    assert!(back.contains("Limits"), "{back}");
}

#[test]
fn antigravity_hooks_mcp_agents_and_bundles_tabs_work_end_to_end() {
    let sb = agy_sandbox();
    let mut app = App::new(
        Engine::new(Env::with_harness(
            sb.home(),
            &sb.proj(),
            Harness::Antigravity,
        )),
        Scope::User,
    );

    // Tab 1: MCP shows `kanban` with `c` (cached) source mark
    app.on_key(key(KeyCode::Tab));
    assert_eq!(app.tab, 1);
    let mcp_screen = text(&render(&mut app, 100, 24));
    assert!(mcp_screen.contains("kanban"), "{mcp_screen}");
    assert!(
        mcp_screen.contains(" c "),
        "expected cached mark:\n{mcp_screen}"
    );

    // Tab 2: Skills -> stash `my-skill` off, verify `[ ]` in TUI, then re-enable and restore
    app.on_key(key(KeyCode::Tab)); // Skills (2)
    assert_eq!(app.tab, 2);
    let sk_before = text(&render(&mut app, 100, 24));
    assert!(sk_before.contains("[x] my-skill"), "{sk_before}");
    press(&mut app, " ");
    press(&mut app, "w");
    let sk_diff = text(&render(&mut app, 100, 24));
    assert!(sk_diff.contains("stash skill my-skill"), "{sk_diff}");
    press(&mut app, "y");
    app.on_key(key(KeyCode::Esc));
    assert!(!sb.home().join(".gemini/config/skills/my-skill").exists());
    assert!(sb
        .home()
        .join(".gemini/config/kanban-kit/disabled-skills/my-skill/SKILL.md")
        .is_file());
    let sk_off = text(&render(&mut app, 100, 24));
    assert!(sk_off.contains("[ ] my-skill"), "{sk_off}");
    // Re-enable from TUI -> restored to original folder
    press(&mut app, " ");
    press(&mut app, "w");
    let sk_restore = text(&render(&mut app, 100, 24));
    assert!(
        sk_restore.contains("restore skill my-skill"),
        "{sk_restore}"
    );
    press(&mut app, "y");
    app.on_key(key(KeyCode::Esc));
    assert!(sb
        .home()
        .join(".gemini/config/skills/my-skill/SKILL.md")
        .is_file());
    let sk_on = text(&render(&mut app, 100, 24));
    assert!(sk_on.contains("[x] my-skill"), "{sk_on}");

    // Tab 3: Agents -> `m` cycles flash -> pro, `d` and `F` explain Antigravity rules
    app.on_key(key(KeyCode::Tab)); // Agents (3)
    assert_eq!(app.tab, 3);
    let ag_screen = text(&render(&mut app, 100, 24));
    assert!(ag_screen.contains("my-agent"), "{ag_screen}");
    press(&mut app, "d");
    let d_msg = text(&render(&mut app, 100, 24));
    assert!(d_msg.contains("tools:"), "{d_msg}");
    app.on_key(key(KeyCode::Esc));
    press(&mut app, "F");
    let f_msg = text(&render(&mut app, 100, 24));
    assert!(f_msg.contains("Claude Code only"), "{f_msg}");
    app.on_key(key(KeyCode::Esc));
    press(&mut app, "m");
    press(&mut app, "w");
    let m_diff = text(&render(&mut app, 100, 24));
    assert!(m_diff.contains("model: pro"), "{m_diff}");
    press(&mut app, "n"); // cancel preview
    press(&mut app, "m"); // cycle back to none -> flash_lite -> flash (undo)
    press(&mut app, "m");
    press(&mut app, "m");
    assert_eq!(app.pending_count(), 0);

    // Tab 5: Hooks -> toggle `lint-check` off and write
    app.on_key(key(KeyCode::Tab));
    assert_eq!(app.tab, 5);
    let hooks_screen = text(&render(&mut app, 100, 24));
    assert!(hooks_screen.contains("Hooks"), "{hooks_screen}");
    assert!(hooks_screen.contains("lint-check"), "{hooks_screen}");
    press(&mut app, " ");
    press(&mut app, "w");
    let h_diff = text(&render(&mut app, 100, 24));
    assert!(h_diff.contains("\"enabled\": false"), "{h_diff}");
    press(&mut app, "y");
    app.on_key(key(KeyCode::Esc)); // dismiss write confirmation message
    assert!(sb
        .read(&sb.home().join(".gemini/config/hooks.json"))
        .contains("\"enabled\": false"));

    // Tab 6: Limits -> renders Antigravity model families (pro, flash, flash_lite) and never Claude's
    app.on_key(key(KeyCode::Tab));
    assert_eq!(app.tab, 6);
    let limits_screen = text(&render(&mut app, 100, 24));
    assert!(
        limits_screen.contains("pro subagents at once"),
        "{limits_screen}"
    );
    assert!(
        limits_screen.contains("flash subagents at once"),
        "{limits_screen}"
    );
    assert!(
        limits_screen.contains("flash_lite subagents at once"),
        "{limits_screen}"
    );
    assert!(
        !limits_screen.contains("opus subagents at once"),
        "{limits_screen}"
    );
    assert!(
        limits_screen.contains("--agent antigravity install")
            && limits_screen.contains("limit-agents"),
        "{limits_screen}"
    );

    // Tab 7: Bundles -> check rendering and staging `limit-agents`
    app.on_key(key(KeyCode::Tab));
    assert_eq!(app.tab, 7);
    let bundles_screen = text(&render(&mut app, 100, 24));
    assert!(bundles_screen.contains("kanban-ticket"), "{bundles_screen}");
    assert!(bundles_screen.contains("lean-agents"), "{bundles_screen}");
    assert!(bundles_screen.contains("limit-agents"), "{bundles_screen}");
    // Move to limit-agents (3rd bundle) and press space -> staged cleanly
    app.on_key(key(KeyCode::Down));
    app.on_key(key(KeyCode::Down));
    press(&mut app, " ");
    assert_eq!(app.pending_count(), 1);
}

#[test]
fn no_claude_leaks_on_any_antigravity_tui_screen() {
    let sb = agy_sandbox();
    let mut app = App::new(
        Engine::new(Env::with_harness(
            sb.home(),
            &sb.proj(),
            Harness::Antigravity,
        )),
        Scope::User,
    );
    let forbidden = [
        "Claude",
        "CLAUDE.md",
        ".claude",
        "Haiku",
        "Sonnet",
        "Opus",
        "opus subagents",
        "sonnet subagents",
        "haiku subagents",
    ];
    // Visit every visible Antigravity tab (9 tabs)
    for step in 0..9 {
        let screen = text(&render(&mut app, 110, 32));
        for bad in forbidden {
            assert!(
                !screen.contains(bad),
                "found Claude-only string {bad:?} on Antigravity tab {} (step {step}):\n{screen}",
                app.tab
            );
        }
        if app.tab == 7 {
            // Inspect every single bundle's detail panel
            let count = kit_core::bundles::all().unwrap().len();
            for i in 0..count {
                let bscreen = text(&render(&mut app, 110, 36));
                for bad in forbidden {
                    assert!(
                        !bscreen.contains(bad),
                        "found Claude-only string {bad:?} on Antigravity Bundles row {i}:\n{bscreen}"
                    );
                }
                app.on_key(key(KeyCode::Down));
            }
        }
        app.on_key(key(KeyCode::Tab));
    }
}
