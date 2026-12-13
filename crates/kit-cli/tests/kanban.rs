//! `kanban-kit kanban skill|mcp`, the built-in `kanban-ticket` bundle and the TUI key `K` (M3).
mod common;
use common::*;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use kit_cli::tui::{App, Mode};
use kit_core::{Engine, Env, Kind, Scope};
use serde_json::Value;
use std::fs;

const SKILL: &str = "kanban-ticket";

fn sb() -> Sb {
    let sb = Sb::new();
    sb.write(
        &sb.claude_json(),
        "{\"mcpServers\":{\"kanban\":{\"command\":\"kb-mcp\"}}}\n",
    );
    sb
}

fn disabled_mcp(sb: &Sb) -> Vec<String> {
    let v: Value = serde_json::from_str(&sb.read(&sb.claude_json())).unwrap();
    v["projects"][sb.proj_key()]["disabledMcpServers"]
        .as_array()
        .map(|a| a.iter().map(|x| x.as_str().unwrap().to_string()).collect())
        .unwrap_or_default()
}

fn skill_override(sb: &Sb) -> Option<String> {
    let t = fs::read_to_string(sb.local_settings()).ok()?;
    let v: Value = serde_json::from_str(&t).ok()?;
    v["skillOverrides"][SKILL].as_str().map(String::from)
}

fn skill_dir(sb: &Sb) -> std::path::PathBuf {
    sb.home().join(".claude/skills").join(SKILL)
}

#[test]
fn the_bundle_is_built_in_and_lists_without_any_environment_variable() {
    let sb = sb();
    let out = sb.ok(&["bundles"]);
    assert!(
        out.contains(SKILL) && out.contains("not installed"),
        "{out}"
    );
}

#[test]
fn skill_mode_installs_only_the_skill_text_and_leaves_the_mcp_server_on() {
    let sb = sb();
    let out = sb.ok(&["kanban", "skill"]);
    assert!(!skill_dir(&sb).join("kb.py").exists(), "no script any more");
    assert!(sb
        .read(&skill_dir(&sb).join("SKILL.md"))
        .contains("name: kanban-ticket"));
    assert!(
        disabled_mcp(&sb).is_empty(),
        "the MCP server is not touched"
    );
    assert_eq!(skill_override(&sb), None, "the skill is on");
    assert!(
        out.contains("left as it is") && out.contains("--mcp-off"),
        "{out}"
    );
    let out = sb.ok(&["bundles"]);
    assert!(out.contains("installed: user"), "{out}");
}

#[test]
fn mcp_off_turns_the_server_off_says_what_is_lost_and_mcp_turns_it_back_on() {
    let sb = sb();
    let out = sb.ok(&["kanban", "skill", "--mcp-off"]);
    assert_eq!(disabled_mcp(&sb), vec!["kanban"]);
    assert!(
        out.contains("typed tool schemas") && out.contains("ai_run") && out.contains("kb tool"),
        "{out}"
    );
    let again = sb.ok(&["kanban", "skill", "--mcp-off"]);
    assert!(again.contains("no change"), "{again}");
    assert_eq!(disabled_mcp(&sb), vec!["kanban"], "not listed twice");
    let back = sb.ok(&["kanban", "mcp"]);
    assert!(disabled_mcp(&sb).is_empty(), "{back}");
    assert_eq!(skill_override(&sb).as_deref(), Some("off"));
    assert!(back.contains("on again"), "{back}");
}

#[test]
fn mcp_mode_does_not_turn_on_a_server_the_user_had_turned_off() {
    let sb = sb();
    sb.ok(&["disable", "mcp", "kanban"]);
    assert_eq!(disabled_mcp(&sb), vec!["kanban"]);
    sb.ok(&["kanban", "skill"]);
    let out = sb.ok(&["kanban", "mcp"]);
    assert_eq!(
        disabled_mcp(&sb),
        vec!["kanban"],
        "it was off before the kit; the kit leaves it off"
    );
    assert!(
        out.contains("was off before") && out.contains("enable mcp kanban"),
        "{out}"
    );
}

#[test]
fn an_old_record_of_the_kit_turning_a_server_off_does_not_outlive_the_users_own_change() {
    let sb = sb();
    sb.ok(&["kanban", "skill", "--mcp-off"]);
    sb.ok(&["enable", "mcp", "kanban"]);
    sb.ok(&["disable", "mcp", "kanban"]);
    let out = sb.ok(&["kanban", "mcp"]);
    assert!(out.contains("was off before"), "{out}");
    assert_eq!(disabled_mcp(&sb), vec!["kanban"]);
}

#[test]
fn mcp_off_is_only_for_skill_mode() {
    let sb = sb();
    let o = sb.run(&["kanban", "mcp", "--mcp-off"]);
    assert_eq!(o.status.code(), Some(2), "{}", se(&o));
    assert!(se(&o).contains("--mcp-off"), "{}", se(&o));
}

#[test]
fn switching_back_and_forth_is_idempotent_and_leaves_no_trace_of_the_other_mode() {
    let sb = sb();
    sb.ok(&["kanban", "skill", "--mcp-off"]);
    let again = sb.ok(&["kanban", "skill", "--mcp-off"]);
    assert!(again.contains("no change"), "{again}");
    sb.ok(&["kanban", "mcp"]);
    assert!(disabled_mcp(&sb).is_empty());
    assert_eq!(skill_override(&sb).as_deref(), Some("off"));
    let again = sb.ok(&["kanban", "mcp"]);
    assert!(again.contains("no change"), "{again}");
    sb.ok(&["kanban", "skill", "--mcp-off"]);
    assert_eq!(disabled_mcp(&sb), vec!["kanban"]);
    assert_eq!(
        skill_override(&sb),
        None,
        "the override is gone, not left as `on`"
    );
}

#[test]
fn mcp_mode_without_the_bundle_installed_does_not_install_it() {
    let sb = sb();
    sb.ok(&["kanban", "mcp"]);
    assert!(!skill_dir(&sb).exists());
    assert!(skill_override(&sb).is_none());
}

#[test]
fn user_scope_the_home_folder_and_a_dry_run_are_handled() {
    let sb = sb();
    let e = sb.fail(&["kanban", "skill", "--scope", "user"]);
    assert!(e.contains("per project"), "{e}");
    let o = sb.run_in(&sb.home(), &["kanban", "skill"]);
    assert_eq!(o.status.code(), Some(2), "{}", se(&o));
    let before = fs::read(sb.claude_json()).unwrap();
    let out = sb.ok(&["kanban", "skill", "--dry-run"]);
    assert!(out.contains("dry run"), "{out}");
    assert!(!skill_dir(&sb).exists());
    assert_eq!(fs::read(sb.claude_json()).unwrap(), before);
    let j = sb.json(&["kanban", "skill", "--json", "--dry-run"]);
    assert_eq!(j["action"], "kanban-skill");
    assert_eq!(j["bundle"], SKILL);
}

#[test]
fn uninstalling_the_bundle_leaves_the_mcp_switch_alone() {
    let sb = sb();
    sb.ok(&["kanban", "skill", "--mcp-off"]);
    sb.ok(&["uninstall", SKILL, "--scope", "user"]);
    assert!(!skill_dir(&sb).exists());
    assert_eq!(
        disabled_mcp(&sb),
        vec!["kanban"],
        "the MCP stays off until the user switches it"
    );
}

// ---- the TUI key K ----------------------------------------------------------------------

fn ch(c: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)
}

fn app(sb: &Sb) -> App {
    let env = Env::new(sb.home(), &sb.proj());
    App::new(Engine::new(env), Scope::Project)
}

#[test]
fn k_steps_both_then_skill_only_then_mcp_only_then_both() {
    let sb = sb();
    sb.ok(&["install", SKILL, "--scope", "user"]);
    let mut a = app(&sb);
    a.on_key(ch('K'));
    // both were on: skill only, so only the MCP row changes
    assert_eq!(a.pending.len(), 1);
    assert_eq!(
        a.pending.get(&(Scope::Project, Kind::Mcp, "kanban".into())),
        Some(&false)
    );
    a.on_key(ch('K'));
    // MCP only: MCP on again (nothing staged for it), the skill off
    assert_eq!(a.pending.len(), 1);
    assert_eq!(
        a.pending.get(&(Scope::Project, Kind::Skill, SKILL.into())),
        Some(&false)
    );
    a.on_key(ch('K'));
    // back to both: nothing differs from disk
    assert!(a.pending.is_empty(), "{:?}", a.pending);
    a.on_key(ch('K'));
    assert_eq!(a.pending.len(), 1);
}

#[test]
fn k_switches_the_server_named_by_mcp_name() {
    let sb = Sb::new();
    sb.write(
        &sb.claude_json(),
        "{\"mcpServers\":{\"board\":{\"command\":\"b\"}}}\n",
    );
    sb.ok(&["install", SKILL, "--scope", "user"]);
    let mut a = app(&sb);
    a.on_key(ch('K'));
    assert!(matches!(a.mode, Mode::Message(_)), "no server named kanban");
    a.mode = Mode::List;
    a.kanban_mcp = "board".into();
    a.on_key(ch('K'));
    assert_eq!(
        a.pending.get(&(Scope::Project, Kind::Mcp, "board".into())),
        Some(&false)
    );
}

#[test]
fn k_says_what_is_missing_instead_of_staging_half_a_switch() {
    let sb = sb();
    let mut a = app(&sb);
    a.on_key(ch('K'));
    assert!(matches!(a.mode, Mode::Message(_)), "no skill installed yet");
    assert!(a.pending.is_empty());
}

// ---- more cases of the tester (TC-91..TC-106) ------------------------------------------

#[test]
fn tc91_a_server_defined_in_mcp_json_is_switched_without_touching_that_file() {
    let sb = Sb::new();
    let mcp = "{\n  \"mcpServers\": {\"kanban\": {\"command\": \"x\"}}\n}\n";
    sb.write(&sb.proj().join(".mcp.json"), mcp);
    sb.ok(&["kanban", "skill", "--mcp-off"]);
    assert_eq!(sb.read(&sb.proj().join(".mcp.json")), mcp);
    let v: Value = serde_json::from_str(&sb.read(&sb.local_settings())).unwrap();
    assert_eq!(v["disabledMcpjsonServers"][0], "kanban");
    assert!(skill_dir(&sb).join("SKILL.md").exists());
}

#[test]
fn tc92_only_the_keys_the_tool_owns_change_in_claude_json() {
    let sb = Sb::new();
    let orig = "{\n  \"numStartups\": 12,\n  \"mcpServers\": {\"kanban\": {\"command\": \"kb\"}},\n  \"projects\": {}\n}\n";
    sb.write(&sb.claude_json(), orig);
    sb.ok(&["kanban", "skill", "--mcp-off"]);
    let now = sb.read(&sb.claude_json());
    assert!(
        now.contains("\"numStartups\": 12") && now.contains("\"command\": \"kb\""),
        "{now}"
    );
    assert_eq!(disabled_mcp(&sb), vec!["kanban"]);
    assert!(!sb.backups().is_empty());
}

#[test]
fn tc96_a_missing_server_is_never_written_into_the_config() {
    let sb = Sb::new();
    sb.write(&sb.claude_json(), "{\"mcpServers\":{}}\n");
    let before = sb.read(&sb.claude_json());
    let e = sb.fail(&["kanban", "mcp"]);
    assert!(e.contains("--mcp-name"), "{e}");
    assert_eq!(sb.read(&sb.claude_json()), before);
    let o = sb.run(&["kanban", "skill", "--mcp-off"]);
    assert!(o.status.success(), "{}", se(&o));
    assert!(se(&o).contains("nothing to turn off"), "{}", se(&o));
    assert_eq!(
        sb.read(&sb.claude_json()),
        before,
        "no junk key for a server that does not exist"
    );
    assert!(skill_dir(&sb).join("SKILL.md").exists());
    for odd in ["", "a b/../c"] {
        let o = sb.run(&["kanban", "mcp", "--mcp-name", odd]);
        assert_eq!(o.status.code(), Some(2), "{odd:?}: {}", se(&o));
    }
    assert_eq!(sb.read(&sb.claude_json()), before);
}

#[test]
fn tc97_only_the_named_server_is_switched() {
    let sb = Sb::new();
    sb.write(
        &sb.claude_json(),
        "{\"mcpServers\":{\"board\":{\"command\":\"b\"},\"kanban\":{\"command\":\"k\"}}}\n",
    );
    sb.ok(&["kanban", "skill", "--mcp-off", "--mcp-name", "board"]);
    assert_eq!(disabled_mcp(&sb), vec!["board"]);
    sb.ok(&["kanban", "mcp", "--mcp-name", "board"]);
    assert!(disabled_mcp(&sb).is_empty());
}

#[test]
fn tc99_a_foreign_skill_file_stops_the_switch_before_anything_changes() {
    let sb = sb();
    sb.write(&skill_dir(&sb).join("SKILL.md"), "my own skill\n");
    let before_claude = sb.read(&sb.claude_json());
    let o = sb.run(&["kanban", "skill"]);
    assert_eq!(o.status.code(), Some(3), "{}", se(&o));
    assert_eq!(
        sb.read(&sb.claude_json()),
        before_claude,
        "the MCP toggle must not be half done"
    );
    assert_eq!(sb.read(&skill_dir(&sb).join("SKILL.md")), "my own skill\n");
}

#[test]
fn tc99b_tc101_an_edited_skill_file_survives_the_switch_and_the_uninstall() {
    let sb = sb();
    sb.ok(&["kanban", "skill"]);
    let skill = skill_dir(&sb).join("SKILL.md");
    let mut b = sb.read(&skill);
    b.push_str("my note\n");
    sb.write(&skill, &b);
    sb.ok(&["kanban", "mcp"]);
    sb.ok(&["kanban", "skill"]);
    assert_eq!(sb.read(&skill), b);
    let j = sb.json(&["uninstall", SKILL, "--scope", "user", "--json"]);
    assert_eq!(j["kept"].as_array().unwrap().len(), 1);
    assert_eq!(sb.read(&skill), b);
}

#[test]
fn tc100_uninstall_then_switch_again_leaves_no_duplicate_override() {
    let sb = sb();
    sb.ok(&["kanban", "skill"]);
    sb.ok(&["kanban", "mcp"]); // the skill is now overridden off
    sb.ok(&["uninstall", SKILL, "--scope", "user"]);
    sb.ok(&["list"]);
    sb.ok(&["kanban", "skill"]);
    assert!(skill_dir(&sb).join("SKILL.md").exists());
    assert_eq!(skill_override(&sb), None);
    let t = fs::read_to_string(sb.local_settings()).unwrap_or_default();
    assert!(!t.contains("kanban-ticket"), "{t}");
}

#[test]
fn tc102_a_broken_claude_json_stops_the_switch_with_nothing_half_done() {
    let sb = Sb::new();
    sb.write(&sb.claude_json(), "{broken");
    let o = sb.run(&["kanban", "skill"]);
    assert_eq!(o.status.code(), Some(2), "{}", se(&o));
    assert_eq!(sb.read(&sb.claude_json()), "{broken");
    assert!(!skill_dir(&sb).exists());
    assert!(!sb.home().join(".claude/kanban-kit/manifest.json").exists());
}

#[test]
fn tc105_help_and_readme_describe_the_command() {
    let sb = sb();
    let h = sb.ok(&["kanban", "--help"]);
    assert!(
        h.contains("--mcp-name") && h.contains("skill") && h.contains("mcp"),
        "{h}"
    );
    assert_eq!(sb.run(&["kanban", "foo"]).status.code(), Some(2));
    // the README links to the reference; the reference describes every command
    let usage = fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/usage.md"),
    )
    .unwrap();
    assert!(usage.contains("kanban-kit kanban") && usage.contains("kanban-ticket"));
}

#[test]
fn tc106_the_installed_skill_text_calls_kb_and_names_only_commands_that_exist() {
    let sb = sb();
    sb.ok(&["install", SKILL, "--scope", "user"]);
    let t = sb.read(&skill_dir(&sb).join("SKILL.md"));
    assert!(
        t.starts_with("---\nname: kanban-ticket\ndescription: "),
        "{t}"
    );
    let desc = t
        .lines()
        .find_map(|l| l.strip_prefix("description: "))
        .unwrap();
    assert!(
        desc.chars().count() <= 300,
        "{} characters",
        desc.chars().count()
    );
    // every command the skill names is one `kb help` lists
    let help = sb.ok(&["kb", "help"]);
    for line in t.lines().filter(|l| l.starts_with("- `")) {
        for span in line.split('`').skip(1).step_by(2) {
            let span = span.strip_prefix("kanban-kit kb ").unwrap_or(span);
            let w = span.split_whitespace().next().unwrap_or("");
            if !w.starts_with('-')
                && w.chars().all(|c| c.is_ascii_lowercase() || c == '-')
                && !w.is_empty()
            {
                assert!(
                    help.contains(w),
                    "SKILL.md names `{w}` but `kb help` does not list it"
                );
            }
        }
    }
    assert!(t.contains("kanban-kit") && t.contains(" kb ") && t.contains("kb batch"));
    assert!(!t.contains("kb.py") && !t.contains("python"));
    assert!(t.contains("never to `done`") && t.to_lowercase().contains("do what the user asks"));
}

#[test]
fn recheck_the_switch_says_what_it_did_and_names_an_edited_skill_file() {
    let sb = sb();
    let out = sb.ok(&["kanban", "skill"]);
    assert!(
        out.contains("the kanban-ticket skill is on in this project"),
        "{out}"
    );
    let skill = skill_dir(&sb).join("SKILL.md");
    let mut t = sb.read(&skill);
    t.push_str("# mine\n");
    sb.write(&skill, &t);
    let o = sb.run(&["kanban", "mcp"]);
    assert!(o.status.success(), "{}", se(&o));
    assert!(
        se(&o).contains("SKILL.md") && se(&o).contains("left as it is"),
        "{}",
        se(&o)
    );
    assert_eq!(sb.read(&skill), t);
    let o = sb.run_in(&sb.home(), &["kanban", "skill"]);
    assert!(
        !se(&o).contains("--scope user"),
        "this command cannot run at user scope: {}",
        se(&o)
    );
}

// ---- the Opus review: the record "kanban-kit turned it off" ----------------------------------

fn enabled_json(sb: &Sb) -> Vec<String> {
    let t = fs::read_to_string(sb.local_settings()).unwrap_or_default();
    let v: Value = serde_json::from_str(&t).unwrap_or(Value::Null);
    v["enabledMcpjsonServers"]
        .as_array()
        .map(|a| a.iter().map(|x| x.as_str().unwrap().to_string()).collect())
        .unwrap_or_default()
}

#[test]
fn r3_a_mcp_json_server_the_user_never_approved_is_not_approved_by_kanban_mcp() {
    let sb = Sb::new();
    sb.write(
        &sb.proj().join(".mcp.json"),
        "{\"mcpServers\":{\"kanban\":{\"command\":\"x\"}}}\n",
    );
    sb.ok(&["kanban", "skill", "--mcp-off"]);
    sb.ok(&["kanban", "mcp"]);
    assert!(
        enabled_json(&sb).is_empty(),
        "kanban-kit approved a server nobody approved: {:?}",
        enabled_json(&sb)
    );
}

#[test]
fn r3_a_mcp_json_server_that_was_approved_is_approved_again() {
    let sb = Sb::new();
    sb.write(
        &sb.proj().join(".mcp.json"),
        "{\"mcpServers\":{\"kanban\":{\"command\":\"x\"}}}\n",
    );
    sb.write(
        &sb.local_settings(),
        "{\"enabledMcpjsonServers\":[\"kanban\"]}\n",
    );
    sb.ok(&["kanban", "skill", "--mcp-off"]);
    assert!(enabled_json(&sb).is_empty());
    sb.ok(&["kanban", "mcp"]);
    assert_eq!(enabled_json(&sb), vec!["kanban"]);
}

#[test]
fn r3_a_server_rejected_in_shared_settings_is_not_recorded_or_turned_on() {
    let sb = Sb::new();
    sb.write(
        &sb.proj().join(".mcp.json"),
        "{\"mcpServers\":{\"kanban\":{\"command\":\"x\"}}}\n",
    );
    let shared = sb.proj().join(".claude/settings.json");
    let text = "{\"disabledMcpjsonServers\":[\"kanban\"]}\n";
    sb.write(&shared, text);
    let out = sb.ok(&["kanban", "skill", "--mcp-off"]);
    assert!(out.contains("already off"), "{out}");
    let out = sb.ok(&["kanban", "mcp"]);
    assert!(out.contains("was off before"), "{out}");
    assert_eq!(sb.read(&shared), text);
    assert!(enabled_json(&sb).is_empty());
}

#[test]
fn r3_a_record_is_dropped_when_the_server_is_seen_on() {
    let sb = sb();
    sb.ok(&["kanban", "skill", "--mcp-off"]);
    // the user turns it on by hand (not through kanban-kit), then off again by hand
    let cj = sb.claude_json();
    let on: Value = {
        let mut v: Value = serde_json::from_str(&sb.read(&cj)).unwrap();
        v["projects"][sb.proj_key()]["disabledMcpServers"] = serde_json::json!([]);
        v
    };
    sb.write(&cj, &serde_json::to_string(&on).unwrap());
    sb.ok(&["kanban", "mcp"]); // sees it on: the record is stale and goes
    let mut off = on.clone();
    off["projects"][sb.proj_key()]["disabledMcpServers"] = serde_json::json!(["kanban"]);
    sb.write(&cj, &serde_json::to_string(&off).unwrap());
    let out = sb.ok(&["kanban", "mcp"]);
    assert!(out.contains("was off before"), "{out}");
    assert_eq!(disabled_mcp(&sb), vec!["kanban"]);
}

#[test]
fn r3_tui_k_records_that_it_turned_the_server_off() {
    let sb = sb();
    sb.ok(&["install", SKILL, "--scope", "user"]);
    let mut a = app(&sb);
    a.on_key(ch('K'));
    a.on_key(ch('w'));
    a.on_key(ch('y'));
    assert_eq!(disabled_mcp(&sb), vec!["kanban"], "K turned it off");
    let out = sb.ok(&["kanban", "mcp"]);
    assert!(!out.contains("was off before"), "{out}");
    assert!(disabled_mcp(&sb).is_empty(), "kanban mcp undoes what K did");
}

#[test]
fn r6_the_installed_skill_names_the_kit_by_its_path_so_nobody_has_to_put_it_on_path() {
    // the skill names the kit as a shell word: on Windows with forward slashes
    // the kit on PATH if there is one (a developer's `cargo install`), else this very binary
    let on_path = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .map(|d| d.join(kit_core::paths::BIN_NAME))
        .find(|c| c.is_file());
    let named = on_path.unwrap_or_else(|| env!("CARGO_BIN_EXE_kanban-kit").into());
    let bin = kit_core::paths::for_shell(&named);
    let bin = bin.as_str();
    for how in [
        vec!["install", SKILL, "--scope", "user"],
        vec!["kanban", "skill"],
    ] {
        let sb = sb();
        sb.ok(&how);
        let t = sb.read(&skill_dir(&sb).join("SKILL.md"));
        assert!(!t.contains("{{"), "placeholder left: {how:?}");
        assert!(
            t.contains(&format!("{bin} kb")),
            "{how:?}: the skill does not name {bin}"
        );
        assert!(
            !t.to_lowercase().contains("put it on path"),
            "the kit must not push this to the user"
        );
        // installing again is a no change, and an edit of the file is still noticed
        assert!(sb
            .ok(&["install", SKILL, "--scope", "user"])
            .contains("no change"));
    }
}

#[test]
fn r7_the_two_guides_are_installed_beside_the_skill_and_hold_the_syntax_an_agent_needs() {
    let sb = sb();
    sb.ok(&["install", SKILL, "--scope", "user"]);
    let dir = skill_dir(&sb);
    let skill = sb.read(&dir.join("SKILL.md"));
    let docs = sb.read(&dir.join("docs-guide.md"));
    let diagram = sb.read(&dir.join("diagram-guide.md"));
    assert!(skill.contains("docs-guide.md") && skill.contains("diagram-guide.md"));
    for w in [
        "==",
        "[!WARNING]",
        "b-",
        "base_version",
        "[[Page",
        "kb doc edit",
        "kb doc comment",
    ] {
        assert!(docs.contains(w), "docs-guide.md lacks {w}");
    }
    for w in ["<mxfile", "mxCell", "kb diagram new", "diagram:dg_"] {
        assert!(diagram.contains(w), "diagram-guide.md lacks {w}");
    }
    assert!(
        docs.len() <= 10_000 && diagram.len() <= 7_000,
        "{} {}",
        docs.len(),
        diagram.len()
    );
    // every `kb` command the guides name exists in `kb help`
    let help = sb.ok(&["kb", "help"]);
    for text in [&docs, &diagram] {
        for span in text.split('`').skip(1).step_by(2) {
            if let Some(rest) = span.strip_prefix("kb ") {
                let w = rest.split_whitespace().next().unwrap_or("");
                if w.chars().all(|c| c.is_ascii_lowercase()) && !w.is_empty() {
                    assert!(
                        help.contains(w),
                        "a guide names `kb {w}` but `kb help` does not list it"
                    );
                }
            }
        }
    }
    assert!(sb
        .ok(&["install", SKILL, "--scope", "user"])
        .contains("no change"));
    sb.ok(&["uninstall", SKILL, "--scope", "user"]);
    assert!(!dir.join("docs-guide.md").exists());
}
