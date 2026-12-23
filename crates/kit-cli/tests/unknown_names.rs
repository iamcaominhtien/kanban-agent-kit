//! `disable` and `enable` tell the user when a name is not one kanban-kit has seen.

mod common;

use common::*;
use std::process::Output;

/// The start of the warning every unknown name gets.
const WARN: &str = "was found here";

/// A sandbox with one piece of each kind: a plugin, a skill, an agent and two MCP servers.
fn world() -> Sb {
    let sb = Sb::new();
    sb.write(
        &sb.home().join(".claude/plugins/installed_plugins.json"),
        "{\"plugins\": {\"flow@flow\": [{}]}}\n",
    );
    sb.skill("demo", 40);
    sb.write(
        &sb.home().join(".claude/skills/folder-name/SKILL.md"),
        "---\nname: front-name\ndescription: d\n---\n",
    );
    sb.write(
        &sb.home().join(".claude/agents/helper.md"),
        "---\nname: helper\ndescription: d\n---\n",
    );
    sb.write(
        &sb.claude_json(),
        "{\n  \"mcpServers\": {\"kanban\": {\"command\": \"x\"}}\n}\n",
    );
    sb.write(
        &sb.proj().join(".mcp.json"),
        "{\"mcpServers\": {\"localdb\": {\"command\": \"db\"}}}\n",
    );
    sb
}

/// Runs a toggle that must still succeed and returns what it wrote to stderr.
fn stderr_of(sb: &Sb, args: &[&str]) -> String {
    let o: Output = sb.run(args);
    assert!(o.status.success(), "{args:?}: {}", se(&o));
    se(&o)
}

#[test]
fn a_mistyped_name_is_reported_for_every_kind() {
    for (kind, label) in [
        ("plugin", "plugin"),
        ("skill", "skill"),
        ("agent", "agent"),
        ("mcp", "MCP server"),
        ("connector", "connector"),
    ] {
        for verb in ["disable", "enable"] {
            let sb = world();
            let err = stderr_of(&sb, &[verb, kind, "nosuch"]);
            let want = format!("no {label} named \"nosuch\" {WARN}");
            assert!(err.contains(&want), "{verb} {kind}: {err}");
            assert!(err.contains("kanban-kit list"), "{verb} {kind}: {err}");
        }
    }
}

#[test]
fn the_same_typo_is_reported_again_and_is_never_suggested() {
    let sb = world();
    for kind in ["plugin", "skill", "agent", "mcp"] {
        stderr_of(&sb, &["disable", kind, "nosuch"]);
        let err = stderr_of(&sb, &["disable", kind, "nosuch"]);
        assert!(err.contains(WARN), "{kind}: {err}");
        assert!(!err.contains("did you mean"), "{kind}: {err}");
    }
}

#[test]
fn the_closest_real_name_is_suggested() {
    let sb = world();
    for (kind, typed, meant) in [
        ("plugin", "flow", "flow@flow"),
        ("skill", "dmeo", "demo"),
        ("agent", "helpr", "helper"),
        ("agent", "explore", "Explore"),
        ("mcp", "kanbn", "kanban"),
    ] {
        let err = stderr_of(&sb, &["disable", kind, typed, "--dry-run"]);
        let want = format!("did you mean \"{meant}\"?");
        assert!(err.contains(&want), "{kind} {typed}: {err}");
    }
}

#[test]
fn a_real_name_is_not_reported() {
    let sb = world();
    sb.write(
        &sb.user_settings(),
        "{\n  \"enabledPlugins\": {\"team@synced\": true}\n}\n",
    );
    for (kind, name) in [
        ("plugin", "flow@flow"),
        ("plugin", "team@synced"),
        ("skill", "demo"),
        ("skill", "front-name"),
        ("skill", "folder-name"),
        ("agent", "helper"),
        ("agent", "Explore"),
        ("agent", "general-purpose"),
        ("mcp", "kanban"),
        ("mcp", "localdb"),
        ("mcp", "computer-use"),
    ] {
        for verb in ["disable", "enable"] {
            let err = stderr_of(&sb, &[verb, kind, name]);
            assert!(!err.contains(WARN), "{verb} {kind} {name}: {err}");
        }
    }
    let err = stderr_of(&sb, &["disable", "connector", "--all"]);
    assert!(!err.contains(WARN), "{err}");
}

#[test]
fn a_piece_known_only_from_your_sessions_is_not_reported() {
    let sb = world();
    let agents = "{\"type\":\"attachment\",\"attachment\":{\"type\":\"agent_listing_delta\",\"addedLines\":[\"- web:fetcher: reads pages\"]}}";
    sb.session(
        "s.jsonl",
        &[
            listing(&[("simplify", 40), ("web@synced-skill:go", 40)]),
            agents.to_string(),
            a(1_000),
        ],
    );
    for (kind, name) in [("skill", "simplify"), ("agent", "web:fetcher")] {
        let err = stderr_of(&sb, &["disable", kind, name, "--dry-run"]);
        assert!(!err.contains(WARN), "{kind} {name}: {err}");
    }
}

#[test]
fn json_carries_the_warning_in_notes() {
    let sb = world();
    let out = sb.json(&["disable", "plugin", "nosuch", "--json"]);
    let notes = out["notes"].to_string();
    assert!(notes.contains(WARN), "{notes}");
    let known = sb.json(&["disable", "plugin", "flow@flow", "--json"]);
    assert!(!known["notes"].to_string().contains(WARN), "{known}");
}

#[test]
fn an_unknown_antigravity_plugin_is_reported() {
    let sb = Sb::new();
    sb.write(
        &sb.home().join(".gemini/config/plugins/real/plugin.json"),
        "{}\n",
    );
    let base = ["--agent", "antigravity", "--scope", "user"];
    let run = |name: &str| {
        let mut args = vec!["disable", "plugin", name];
        args.extend(base);
        stderr_of(&sb, &args)
    };
    let err = run("rael");
    assert!(err.contains(WARN), "{err}");
    assert!(err.contains("did you mean \"real\"?"), "{err}");
    let ok = run("real");
    assert!(!ok.contains(WARN), "{ok}");
}
