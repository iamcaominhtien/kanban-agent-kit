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

#[cfg(unix)]
#[test]
fn skill_mode_installs_the_skill_and_turns_the_mcp_server_off_in_this_project() {
    use std::os::unix::fs::PermissionsExt;
    let sb = sb();
    sb.ok(&["kanban", "skill"]);
    let script = skill_dir(&sb).join("kb.py");
    assert!(script.is_file());
    assert_eq!(
        fs::metadata(&script).unwrap().permissions().mode() & 0o777,
        0o755
    );
    assert!(sb
        .read(&skill_dir(&sb).join("SKILL.md"))
        .contains("name: kanban-ticket"));
    assert_eq!(disabled_mcp(&sb), vec!["kanban"]);
    assert_eq!(skill_override(&sb), None, "the skill is on");
    let out = sb.ok(&["bundles"]);
    assert!(out.contains("installed: user"), "{out}");
}

#[test]
fn switching_back_and_forth_is_idempotent_and_leaves_no_trace_of_the_other_mode() {
    let sb = sb();
    sb.ok(&["kanban", "skill"]);
    let again = sb.ok(&["kanban", "skill"]);
    assert!(again.contains("no change"), "{again}");
    sb.ok(&["kanban", "mcp"]);
    assert!(disabled_mcp(&sb).is_empty());
    assert_eq!(skill_override(&sb).as_deref(), Some("off"));
    let again = sb.ok(&["kanban", "mcp"]);
    assert!(again.contains("no change"), "{again}");
    sb.ok(&["kanban", "skill"]);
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
    sb.ok(&["kanban", "skill"]);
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
fn k_swaps_the_two_rows_in_one_key_and_back_again() {
    let sb = sb();
    sb.ok(&["install", SKILL, "--scope", "user"]);
    let mut a = app(&sb);
    a.on_key(ch('K'));
    // both were on: the first press makes it skill mode, so only the MCP row changes
    assert_eq!(a.pending.len(), 1);
    assert_eq!(
        a.pending.get(&(Scope::Project, Kind::Mcp, "kanban".into())),
        Some(&false)
    );
    a.on_key(ch('K'));
    // now MCP mode: MCP on again (nothing staged for it), the skill off
    assert_eq!(a.pending.len(), 1);
    assert_eq!(
        a.pending.get(&(Scope::Project, Kind::Skill, SKILL.into())),
        Some(&false)
    );
    a.on_key(ch('K'));
    assert_eq!(a.pending.len(), 1);
    assert_eq!(
        a.pending.get(&(Scope::Project, Kind::Mcp, "kanban".into())),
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
    sb.ok(&["kanban", "skill"]);
    assert_eq!(sb.read(&sb.proj().join(".mcp.json")), mcp);
    let v: Value = serde_json::from_str(&sb.read(&sb.local_settings())).unwrap();
    assert_eq!(v["disabledMcpjsonServers"][0], "kanban");
    assert!(skill_dir(&sb).join("kb.py").exists());
}

#[test]
fn tc92_only_the_keys_the_tool_owns_change_in_claude_json() {
    let sb = Sb::new();
    let orig = "{\n  \"numStartups\": 12,\n  \"mcpServers\": {\"kanban\": {\"command\": \"kb\"}},\n  \"projects\": {}\n}\n";
    sb.write(&sb.claude_json(), orig);
    sb.ok(&["kanban", "skill"]);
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
    let o = sb.run(&["kanban", "skill"]);
    assert!(o.status.success(), "{}", se(&o));
    assert!(se(&o).contains("only the skill"), "{}", se(&o));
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
    sb.ok(&["kanban", "skill", "--mcp-name", "board"]);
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
fn tc99b_tc101_edited_skill_files_survive_the_switch_and_the_uninstall() {
    let sb = sb();
    sb.ok(&["kanban", "skill"]);
    let kb = skill_dir(&sb).join("kb.py");
    let skill = skill_dir(&sb).join("SKILL.md");
    let (mut a, mut b) = (sb.read(&kb), sb.read(&skill));
    a.push_str("# mine\n");
    b.push_str("my note\n");
    sb.write(&kb, &a);
    sb.write(&skill, &b);
    sb.ok(&["kanban", "mcp"]);
    sb.ok(&["kanban", "skill"]);
    assert_eq!((sb.read(&kb), sb.read(&skill)), (a.clone(), b.clone()));
    let j = sb.json(&["uninstall", SKILL, "--scope", "user", "--json"]);
    assert_eq!(j["kept"].as_array().unwrap().len(), 2);
    assert_eq!(sb.read(&kb), a);
}

#[test]
fn tc100_uninstall_then_switch_again_leaves_no_duplicate_override() {
    let sb = sb();
    sb.ok(&["kanban", "skill"]);
    sb.ok(&["kanban", "mcp"]); // the skill is now overridden off
    sb.ok(&["uninstall", SKILL, "--scope", "user"]);
    sb.ok(&["list"]);
    sb.ok(&["kanban", "skill"]);
    assert!(skill_dir(&sb).join("kb.py").exists());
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
    let readme = fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../README.md"),
    )
    .unwrap();
    assert!(readme.contains("kanban-kit kanban") && readme.contains("kanban-ticket"));
}

#[test]
fn tc106_the_installed_skill_text_is_short_and_points_at_its_script() {
    let sb = sb();
    sb.ok(&["install", SKILL, "--scope", "user"]);
    let t = sb.read(&skill_dir(&sb).join("SKILL.md"));
    assert!(
        t.starts_with("---\nname: kanban-ticket\ndescription: "),
        "{t}"
    );
    assert!(t.lines().count() <= 20, "{} lines", t.lines().count());
    assert!(
        t.contains("~/.claude/skills/kanban-ticket/kb.py")
            && t.contains("instead of the Kanban MCP tools")
    );
    assert!(t.contains("KAK-6") && t.contains("python3 -I") && t.contains("kb.py"));
    assert!(t.contains("never to `done`"));
}

#[test]
fn recheck_the_switch_says_what_it_did_and_names_an_edited_skill_file() {
    let sb = sb();
    let out = sb.ok(&["kanban", "skill"]);
    assert!(
        out.contains("Kanban now works through the kanban-ticket skill"),
        "{out}"
    );
    assert!(out.contains("\"kanban\" off"), "{out}");
    let kb = skill_dir(&sb).join("kb.py");
    let mut t = sb.read(&kb);
    t.push_str("# mine\n");
    sb.write(&kb, &t);
    let o = sb.run(&["kanban", "mcp"]);
    assert!(o.status.success(), "{}", se(&o));
    assert!(
        se(&o).contains("kb.py") && se(&o).contains("left as it is"),
        "{}",
        se(&o)
    );
    assert_eq!(sb.read(&kb), t);
    let o = sb.run_in(&sb.home(), &["kanban", "skill"]);
    assert!(
        !se(&o).contains("--scope user"),
        "this command cannot run at user scope: {}",
        se(&o)
    );
}
