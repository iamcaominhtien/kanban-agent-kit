mod common;
use common::*;
use serde_json::{json, Value};
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
#[cfg(unix)]
use std::time::Instant;

const SETTINGS: &str = "{\n  \"model\": \"opus\",\n  \"enabledPlugins\": {\n    \"flow@flow\": true,\n    \"utsushi@utsushi\": true\n  },\n  \"permissions\": {\"allow\": [\"Bash(ls)\"]}\n}\n";

fn sb_with_settings() -> Sb {
    let sb = Sb::new();
    sb.write(&sb.user_settings(), SETTINGS);
    sb
}

#[test]
fn tc01_real_home_is_never_used() {
    // Live Claude Code sessions rewrite ~/.claude.json all the time, so comparing it is flaky.
    // Instead: nothing of ours may appear in the real HOME (no backup dir, no manifest, no temp file).
    let real = kit_core::paths::home_dir().unwrap();
    let ours = [".claude/backups/kanban-kit", ".claude/kanban-kit"];
    let before: Vec<bool> = ours.iter().map(|p| real.join(p).exists()).collect();
    let sb = sb_with_settings();
    sb.ok(&["disable", "plugin", "flow@flow", "--scope", "user"]);
    sb.ok(&["disable", "agent", "helper", "--scope", "project"]);
    sb.ok(&["list", "--scope", "user"]);
    let after: Vec<bool> = ours.iter().map(|p| real.join(p).exists()).collect();
    assert_eq!(before, after);
    assert!(!fs::read_dir(real.join(".claude"))
        .map(|r| r
            .filter_map(Result::ok)
            .any(|e| e.file_name().to_string_lossy().contains(".kanban-kit-")))
        .unwrap_or(false));
    assert!(
        sb.home().join(".claude/kanban-kit/manifest.json").exists(),
        "the sandbox HOME was the one used"
    );
}

#[test]
fn tc02_disable_plugin_changes_one_line() {
    let sb = sb_with_settings();
    let before = sb.read(&sb.user_settings());
    sb.ok(&["disable", "plugin", "flow@flow", "--scope", "user"]);
    let after = sb.read(&sb.user_settings());
    assert_eq!(changed_lines(&before, &after), 1);
    assert_eq!(
        after,
        before.replace("\"flow@flow\": true", "\"flow@flow\": false")
    );
    assert!(!sb.local_settings().exists());
}

#[test]
fn tc03_idempotent() {
    let sb = sb_with_settings();
    sb.ok(&["disable", "plugin", "flow@flow", "--scope", "user"]);
    let text = sb.read(&sb.user_settings());
    let mtime = fs::metadata(sb.user_settings())
        .unwrap()
        .modified()
        .unwrap();
    let nb = sb.backups().len();
    let out = sb.ok(&["disable", "plugin", "flow@flow", "--scope", "user"]);
    assert!(out.contains("already disabled"), "{out}");
    assert_eq!(sb.read(&sb.user_settings()), text);
    assert_eq!(
        fs::metadata(sb.user_settings())
            .unwrap()
            .modified()
            .unwrap(),
        mtime
    );
    assert_eq!(sb.backups().len(), nb);
    let j = sb.json(&[
        "disable",
        "plugin",
        "flow@flow",
        "--scope",
        "user",
        "--json",
    ]);
    assert_eq!(j["changed"], false);
    sb.ok(&["enable", "plugin", "flow@flow", "--scope", "user"]);
    assert_eq!(sb.read(&sb.user_settings()), SETTINGS);
    let again = sb.json(&["enable", "plugin", "flow@flow", "--scope", "user", "--json"]);
    assert_eq!(again["changed"], false);
}

#[test]
fn tc04_unknown_keys_numbers_unicode_kept() {
    let sb = Sb::new();
    let text = "{\n  \"futureKey2027\": {\"a\": [1, 2, {\"b\": null}]},\n  \"$schema\": \"https://json.schemastore.org/claude-code-settings.json\",\n  \"enabledPlugins\": {\"x@y\": true, \"zzz@future\": \"weird-string-value\"},\n  \"n1\": 1.0,\n  \"n2\": 1e3,\n  \"n3\": 12345678901234567890,\n  \"note\": \"Tiến é 😀 \\u00e9 \\/\"\n}\n";
    sb.write(&sb.user_settings(), text);
    sb.ok(&["disable", "plugin", "x@y", "--scope", "user"]);
    let after = sb.read(&sb.user_settings());
    assert_eq!(after, text.replace("\"x@y\": true", "\"x@y\": false"));
}

#[test]
fn tc05_key_order_and_append() {
    let sb = Sb::new();
    let text = "{\n  \"zeta\": 1,\n  \"enabledPlugins\": {\n    \"b@m\": true,\n    \"a@m\": true\n  },\n  \"alpha\": 2\n}\n";
    sb.write(&sb.user_settings(), text);
    sb.ok(&["disable", "plugin", "a@m", "--scope", "user"]);
    let v: Value = serde_json::from_str(&sb.read(&sb.user_settings())).unwrap();
    assert_eq!(keys(&v), ["zeta", "enabledPlugins", "alpha"]);
    assert_eq!(keys(&v["enabledPlugins"]), ["b@m", "a@m"]);
    sb.ok(&["disable", "plugin", "c@m", "--scope", "user"]);
    let v: Value = serde_json::from_str(&sb.read(&sb.user_settings())).unwrap();
    assert_eq!(keys(&v["enabledPlugins"]), ["b@m", "a@m", "c@m"]);
    assert_eq!(v["enabledPlugins"]["c@m"], false);
    // no enabledPlugins at all
    let sb2 = Sb::new();
    sb2.write(
        &sb2.user_settings(),
        "{\n  \"zeta\": 1,\n  \"alpha\": 2\n}\n",
    );
    sb2.ok(&["disable", "plugin", "a@m", "--scope", "user"]);
    let v: Value = serde_json::from_str(&sb2.read(&sb2.user_settings())).unwrap();
    assert_eq!(keys(&v), ["zeta", "alpha", "enabledPlugins"]);
    assert_eq!(v["enabledPlugins"], json!({"a@m": false}));
}

#[test]
fn tc06_missing_file_created_only_on_write() {
    let sb = Sb::new();
    let j = sb.json(&["list", "--scope", "project", "--json"]);
    assert!(j.is_array());
    assert!(!sb.proj().join(".claude").exists());
    sb.ok(&["disable", "plugin", "flow@flow", "--scope", "project"]);
    let v: Value = serde_json::from_str(&sb.read(&sb.local_settings())).unwrap();
    assert_eq!(v, json!({"enabledPlugins": {"flow@flow": false}}));
    assert!(sb.read(&sb.local_settings()).ends_with('\n'));
    assert!(
        sb.backups().is_empty(),
        "no backup for a file that did not exist"
    );
}

#[test]
fn tc07_empty_and_whitespace_file() {
    for content in ["", "\n  \n"] {
        let sb = Sb::new();
        sb.write(&sb.user_settings(), content);
        sb.ok(&["list", "--scope", "user"]);
        sb.ok(&["disable", "plugin", "flow@flow", "--scope", "user"]);
        let v: Value = serde_json::from_str(&sb.read(&sb.user_settings())).unwrap();
        assert_eq!(v, json!({"enabledPlugins": {"flow@flow": false}}));
        assert_eq!(sb.backups().len(), 1);
        assert_eq!(fs::read_to_string(&sb.backups()[0]).unwrap(), content);
    }
}

#[test]
fn tc08_invalid_json_refused() {
    let fixtures = [
        "{\"a\":1,}",
        "// comment\n{\"a\":1}",
        "{\"enabledPlugins\": {",
        "[1,2]",
    ];
    for f in fixtures {
        let sb = Sb::new();
        sb.write(&sb.user_settings(), f);
        let err = sb.fail(&["disable", "plugin", "flow@flow", "--scope", "user"]);
        assert!(err.contains("settings.json"), "{err}");
        assert_eq!(sb.read(&sb.user_settings()), f);
        assert!(sb.backups().is_empty());
        let leftovers: Vec<_> = fs::read_dir(sb.home().join(".claude"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains(".tmp"))
            .collect();
        assert!(leftovers.is_empty());
        assert_eq!(
            sb.run(&["disable", "plugin", "a@b", "--scope", "user"])
                .status
                .code(),
            Some(2)
        );
        sb.fail(&["list", "--scope", "user"]);
    }
}

#[test]
fn tc09_backup_has_original_bytes() {
    let sb = sb_with_settings();
    let out = sb.ok(&["disable", "plugin", "flow@flow", "--scope", "user"]);
    let b = sb.backups();
    assert_eq!(b.len(), 1);
    assert_eq!(fs::read_to_string(&b[0]).unwrap(), SETTINGS);
    assert!(out.contains(&b[0].display().to_string()));
    assert!(
        fs::metadata(&b[0]).unwrap().modified().unwrap()
            <= fs::metadata(sb.user_settings())
                .unwrap()
                .modified()
                .unwrap()
    );
    let j = sb.json(&[
        "disable",
        "plugin",
        "utsushi@utsushi",
        "--scope",
        "user",
        "--json",
    ]);
    assert!(j["backup"].is_string());
    assert_eq!(sb.backups().len(), 2);
}

#[test]
fn tc12_dry_run_writes_nothing() {
    let sb = sb_with_settings();
    let out = sb.ok(&[
        "disable",
        "plugin",
        "flow@flow",
        "--scope",
        "user",
        "--dry-run",
    ]);
    assert!(
        out.contains("-    \"flow@flow\": true,") && out.contains("+    \"flow@flow\": false,"),
        "{out}"
    );
    assert_eq!(sb.read(&sb.user_settings()), SETTINGS);
    assert!(sb.backups().is_empty());
    let j = sb.json(&[
        "disable",
        "plugin",
        "flow@flow",
        "--scope",
        "user",
        "--dry-run",
        "--json",
    ]);
    assert_eq!(j["dry_run"], true);
    assert_eq!(j["changed"], true);
    assert!(j["files"][0]["diff"]
        .as_str()
        .unwrap()
        .contains("flow@flow"));
}

#[test]
fn tc13_json_shapes() {
    let sb = Sb::new();
    sb.write(&sb.user_settings(), "{\n  \"enabledPlugins\": {\"p@m\": true},\n  \"skillOverrides\": {\"other\": \"name-only\"}\n}\n");
    sb.write(
        &sb.home().join(".claude/skills/demo/SKILL.md"),
        "---\nname: demo\ndescription: demo skill\n---\nbody\n",
    );
    sb.write(
        &sb.claude_json(),
        &serde_json::to_string_pretty(&json!({"mcpServers": {"kanban": {"command": "k"}}}))
            .unwrap(),
    );
    let list = sb.json(&["list", "--scope", "user", "--json"]);
    let arr = list.as_array().unwrap();
    assert!(!arr.is_empty());
    for i in arr {
        for k in [
            "kind",
            "name",
            "source",
            "scope",
            "enabled",
            "est_tokens",
            "controllable",
        ] {
            assert!(i.get(k).is_some(), "missing {k} in {i}");
        }
        assert!(i["est_tokens"].is_u64());
        assert!([
            "plugin",
            "mcp",
            "skill",
            "agent",
            "desktop_tool",
            "connector"
        ]
        .contains(&i["kind"].as_str().unwrap()));
    }
    let st = sb.json(&["status", "--scope", "user", "--json"]);
    assert!(st["est_tokens_total"].is_u64() && st["counts"].is_object());
    let d = sb.json(&["disable", "skill", "demo", "--scope", "user", "--json"]);
    assert_eq!(d["changed"], true);
    assert_eq!(d["name"], "demo");
}

#[test]
fn tc14_scopes_pick_files() {
    let sb = Sb::new();
    sb.ok(&["disable", "plugin", "p1@m", "--scope", "user"]);
    assert!(sb.user_settings().exists() && !sb.local_settings().exists());
    sb.ok(&["disable", "plugin", "p2@m", "--scope", "project"]);
    assert!(sb.local_settings().exists() && !sb.proj().join(".claude/settings.json").exists());
    let out = sb.ok(&[
        "disable", "plugin", "p3@m", "--scope", "project", "--shared",
    ]);
    assert!(out.contains("warning") && out.contains("team"), "{out}");
    assert!(sb.proj().join(".claude/settings.json").exists());
    sb.fail(&["disable", "plugin", "p4@m", "--scope", "user", "--shared"]);
}

#[test]
fn tc15_effective_precedence() {
    let sb = Sb::new();
    sb.write(
        &sb.user_settings(),
        "{\n  \"enabledPlugins\": {\"a@m\": true, \"b@m\": true}\n}\n",
    );
    sb.write(
        &sb.proj().join(".claude/settings.json"),
        "{\n  \"enabledPlugins\": {\"a@m\": false}\n}\n",
    );
    sb.write(
        &sb.local_settings(),
        "{\n  \"enabledPlugins\": {\"a@m\": true, \"b@m\": false}\n}\n",
    );
    let find = |v: &Value, n: &str| {
        v.as_array()
            .unwrap()
            .iter()
            .find(|i| i["name"] == n && i["kind"] == "plugin")
            .cloned()
            .unwrap()
    };
    let p = sb.json(&["list", "--scope", "project", "--json"]);
    assert_eq!(find(&p, "a@m")["enabled"], true);
    assert!(find(&p, "a@m")["source"]
        .as_str()
        .unwrap()
        .ends_with("settings.local.json"));
    assert_eq!(find(&p, "b@m")["enabled"], false);
    let u = sb.json(&["list", "--scope", "user", "--json"]);
    assert_eq!(find(&u, "a@m")["enabled"], true);
    assert_eq!(find(&u, "b@m")["enabled"], true);
    assert!(find(&u, "b@m")["source"]
        .as_str()
        .unwrap()
        .ends_with(".claude/settings.json"));
}

#[test]
fn tc16_override_at_project_leaves_shared_file() {
    let sb = Sb::new();
    let shared = "{\n  \"enabledPlugins\": {\"team@mkt\": true}\n}\n";
    sb.write(&sb.proj().join(".claude/settings.json"), shared);
    sb.write(
        &sb.user_settings(),
        "{\n  \"enabledPlugins\": {\"x@synced\": true}\n}\n",
    );
    sb.ok(&["disable", "plugin", "team@mkt", "--scope", "project"]);
    assert_eq!(sb.read(&sb.proj().join(".claude/settings.json")), shared);
    assert_eq!(
        serde_json::from_str::<Value>(&sb.read(&sb.local_settings())).unwrap(),
        json!({"enabledPlugins": {"team@mkt": false}})
    );
    sb.ok(&["disable", "plugin", "x@synced", "--scope", "user"]);
    assert!(sb.read(&sb.user_settings()).contains("\"x@synced\": false"));
    assert!(!sb
        .home()
        .join(".claude/plugins/installed_plugins.json")
        .exists());
}

fn claude_json_fixture(sb: &Sb, disabled: Value) -> String {
    let blob = "x".repeat(250_000);
    let v = json!({
        "numStartups": 42,
        "oauthAccount": {"emailAddress": "x@example.com"},
        "mcpServers": {"kanban": {"command": "k"}},
        "projects": {
            sb.proj_key(): {"allowedTools": [], "disabledMcpServers": disabled, "lastCost": 1.5},
            "/other": {"disabledMcpServers": []}
        },
        "cachedStuff": blob
    });
    serde_json::to_string_pretty(&v).unwrap()
}

#[test]
fn tc17_mcp_disable_touches_only_project_list() {
    let sb = Sb::new();
    let text = claude_json_fixture(&sb, json!(["web-search"]));
    sb.write(&sb.claude_json(), &text);
    sb.ok(&["disable", "mcp", "kanban", "--scope", "project"]);
    sb.ok(&[
        "disable",
        "mcp",
        "plugin:github:github",
        "--scope",
        "project",
    ]);
    let after = sb.read(&sb.claude_json());
    let mut want: Value = serde_json::from_str(&text).unwrap();
    want["projects"][sb.proj_key()]["disabledMcpServers"] =
        json!(["web-search", "kanban", "plugin:github:github"]);
    assert_eq!(serde_json::from_str::<Value>(&after).unwrap(), want);
    assert!(after.contains(&"x".repeat(250_000)));
    assert!(after.contains("\"mcpServers\": {\n    \"kanban\""));
    assert!(!sb.backups().is_empty());
    // user scope is a different switch (tests/mcp_user.rs): a server that is not in the user
    // file is still refused there
    let err = sb.fail(&["disable", "mcp", "web-search", "--scope", "user"]);
    assert!(err.contains("--scope project"), "{err}");
}

#[test]
fn tc18_mcp_enable_and_missing_block() {
    let sb = Sb::new();
    sb.write(
        &sb.claude_json(),
        &claude_json_fixture(&sb, json!(["web-search", "kanban"])),
    );
    sb.ok(&["enable", "mcp", "kanban", "--scope", "project"]);
    let v: Value = serde_json::from_str(&sb.read(&sb.claude_json())).unwrap();
    assert_eq!(
        v["projects"][sb.proj_key()]["disabledMcpServers"],
        json!(["web-search"])
    );
    // B: no project entry
    let sb = Sb::new();
    sb.write(
        &sb.claude_json(),
        &serde_json::to_string_pretty(&json!({"projects": {"/other": {"a": 1}}, "numStartups": 1}))
            .unwrap(),
    );
    sb.ok(&["disable", "mcp", "kanban", "--scope", "project"]);
    let v: Value = serde_json::from_str(&sb.read(&sb.claude_json())).unwrap();
    assert_eq!(keys(&v["projects"]), ["/other", &sb.proj_key()]);
    assert_eq!(
        v["projects"][sb.proj_key()],
        json!({"disabledMcpServers": ["kanban"]})
    );
    // C: no ~/.claude.json
    let sb = Sb::new();
    let err = sb.fail(&["disable", "mcp", "kanban", "--scope", "project"]);
    assert!(err.contains("start Claude Code once"), "{err}");
    assert!(!sb.claude_json().exists());
}

#[test]
fn tc19_mcp_json_and_builtin_default_off() {
    let sb = Sb::new();
    let mcpjson = "{\"mcpServers\": {\"localdb\": {\"command\": \"db\"}}}\n";
    sb.write(&sb.proj().join(".mcp.json"), mcpjson);
    sb.write(&sb.claude_json(), &claude_json_fixture(&sb, json!([])));
    sb.ok(&["disable", "mcp", "localdb", "--scope", "project"]);
    let v: Value = serde_json::from_str(&sb.read(&sb.local_settings())).unwrap();
    assert_eq!(v["disabledMcpjsonServers"], json!(["localdb"]));
    assert_eq!(sb.read(&sb.proj().join(".mcp.json")), mcpjson);
    sb.ok(&["enable", "mcp", "computer-use", "--scope", "project"]);
    let c: Value = serde_json::from_str(&sb.read(&sb.claude_json())).unwrap();
    assert_eq!(
        c["projects"][sb.proj_key()]["enabledMcpServers"],
        json!(["computer-use"])
    );
    sb.ok(&["enable", "mcp", "localdb", "--scope", "project"]);
    let v: Value = serde_json::from_str(&sb.read(&sb.local_settings())).unwrap();
    assert_eq!(v["disabledMcpjsonServers"], json!([]));
    assert_eq!(v["enabledMcpjsonServers"], json!(["localdb"]));
    let list = sb.json(&["list", "--scope", "project", "--json"]);
    let it = list
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["name"] == "localdb")
        .unwrap();
    assert_eq!(it["enabled"], true);
}

#[test]
fn tc20_skills() {
    let sb = Sb::new();
    sb.write(
        &sb.home().join(".claude/skills/demo/SKILL.md"),
        "---\nname: demo\ndescription: d\n---\n",
    );
    sb.write(
        &sb.proj().join(".claude/skills/projskill/SKILL.md"),
        "---\nname: projskill\ndescription: p\n---\n",
    );
    sb.write(
        &sb.local_settings(),
        "{\n  \"skillOverrides\": {\"other\": \"name-only\"}\n}\n",
    );
    sb.ok(&["disable", "skill", "projskill", "--scope", "project"]);
    let v: Value = serde_json::from_str(&sb.read(&sb.local_settings())).unwrap();
    assert_eq!(
        v["skillOverrides"],
        json!({"other": "name-only", "projskill": "off"})
    );
    sb.ok(&["enable", "skill", "projskill", "--scope", "project"]);
    let v: Value = serde_json::from_str(&sb.read(&sb.local_settings())).unwrap();
    assert_eq!(v["skillOverrides"], json!({"other": "name-only"}));
    sb.ok(&["disable", "skill", "demo", "--scope", "user"]);
    assert!(sb.read(&sb.user_settings()).contains("\"demo\": \"off\""));
    let err = sb.fail(&["disable", "skill", "plugx:sk", "--scope", "project"]);
    assert!(err.contains("plugin skill"), "{err}");
    // enabling a skill the tool did not switch off never touches name-only
    let before = sb.read(&sb.local_settings());
    sb.ok(&["enable", "skill", "other", "--scope", "project"]);
    assert_eq!(sb.read(&sb.local_settings()), before);
}

#[test]
fn tc21_agent_deny_ownership() {
    let sb = Sb::new();
    sb.write(
        &sb.proj().join(".claude/agents/reviewer.md"),
        "---\nname: reviewer\ndescription: r\n---\n",
    );
    sb.write(
        &sb.proj().join(".claude/agents/helper.md"),
        "---\nname: helper\ndescription: h\n---\n",
    );
    let original = "{\n  \"permissions\": {\n    \"deny\": [\n      \"Bash(rm -rf *)\",\n      \"Agent(reviewer)\"\n    ],\n    \"allow\": [\n      \"Read\"\n    ]\n  }\n}\n";
    sb.write(&sb.local_settings(), original);
    sb.ok(&["disable", "agent", "helper", "--scope", "project"]);
    let v: Value = serde_json::from_str(&sb.read(&sb.local_settings())).unwrap();
    assert_eq!(
        v["permissions"]["deny"],
        json!(["Bash(rm -rf *)", "Agent(reviewer)", "Agent(helper)"])
    );
    assert_eq!(v["permissions"]["allow"], json!(["Read"]));
    assert!(sb
        .read(&sb.home().join(".claude/kanban-kit/manifest.json"))
        .contains("Agent(helper)"));
    sb.ok(&["enable", "agent", "helper", "--scope", "project"]);
    assert_eq!(sb.read(&sb.local_settings()), original);
    let err = sb.fail(&["enable", "agent", "reviewer", "--scope", "project"]);
    assert!(err.contains("not recorded as added by kanban-kit"), "{err}");
    assert_eq!(sb.read(&sb.local_settings()), original);
}

#[test]
fn tc22_manifest_edge_cases() {
    let sb = Sb::new();
    sb.ok(&["disable", "desktop", "visualize", "--scope", "project"]);
    let manifest = sb.home().join(".claude/kanban-kit/manifest.json");
    // 1. manifest lost: ownership unknown -> refuse, file unchanged
    let saved = sb.read(&manifest);
    let before = sb.read(&sb.local_settings());
    fs::remove_file(&manifest).unwrap();
    let err = sb.fail(&["enable", "desktop", "visualize", "--scope", "project"]);
    assert!(err.contains("not recorded"), "{err}");
    assert_eq!(sb.read(&sb.local_settings()), before);
    // 2. user also has the rule at user scope: only the owned one goes
    sb.write(&manifest, &saved);
    sb.write(
        &sb.user_settings(),
        "{\n  \"permissions\": {\n    \"deny\": [\n      \"mcp__visualize\"\n    ]\n  }\n}\n",
    );
    let out = sb.ok(&["enable", "desktop", "visualize", "--scope", "project"]);
    assert!(out.contains("still disabled"), "{out}");
    assert!(sb.read(&sb.user_settings()).contains("mcp__visualize"));
    assert!(!sb.read(&sb.local_settings()).contains("mcp__visualize"));
    // 3. user edited the tool-added entry: no longer matches -> not removed
    let sb = Sb::new();
    sb.ok(&["disable", "desktop", "visualize", "--scope", "project"]);
    let edited = sb
        .read(&sb.local_settings())
        .replace("mcp__visualize", "mcp__visualize__*");
    sb.write(&sb.local_settings(), &edited);
    sb.ok(&["enable", "desktop", "visualize", "--scope", "project"]);
    assert_eq!(sb.read(&sb.local_settings()), edited);
}

#[test]
fn tc23_blocked_by_other_scope() {
    let sb = Sb::new();
    sb.write(
        &sb.user_settings(),
        "{\n  \"permissions\": {\n    \"deny\": [\n      \"Agent(helper)\"\n    ]\n  }\n}\n",
    );
    sb.write(
        &sb.proj().join(".claude/agents/helper.md"),
        "---\nname: helper\ndescription: h\n---\n",
    );
    let err = sb.fail(&["enable", "agent", "helper", "--scope", "project"]);
    assert!(
        err.contains("denied at") && err.contains("cannot be overridden"),
        "{err}"
    );
    assert!(!sb.local_settings().exists());
    let list = sb.json(&["status", "--scope", "project", "--json"]);
    let it = list["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["name"] == "helper")
        .unwrap();
    assert_eq!(it["enabled"], false);
    assert!(it["source"]
        .as_str()
        .unwrap()
        .ends_with(".claude/settings.json"));
}

#[test]
fn tc24_connectors() {
    let sb = Sb::new();
    sb.write(&sb.claude_json(), &claude_json_fixture(&sb, json!([])));
    sb.ok(&[
        "disable",
        "connector",
        "claude.ai Slack",
        "--scope",
        "project",
    ]);
    let v: Value = serde_json::from_str(&sb.read(&sb.claude_json())).unwrap();
    assert_eq!(
        v["projects"][sb.proj_key()]["disabledMcpServers"],
        json!(["claude.ai Slack"])
    );
    sb.ok(&["disable", "connectors", "--all", "--scope", "user"]);
    let u: Value = serde_json::from_str(&sb.read(&sb.user_settings())).unwrap();
    assert_eq!(u, json!({"disableClaudeAiConnectors": true}));
    sb.ok(&["enable", "connectors", "--all", "--scope", "user"]);
    let u: Value = serde_json::from_str(&sb.read(&sb.user_settings())).unwrap();
    assert_eq!(u, json!({}));
    // a value the user set himself is not removed
    sb.write(
        &sb.user_settings(),
        "{\n  \"disableClaudeAiConnectors\": true\n}\n",
    );
    sb.fail(&["enable", "connectors", "--all", "--scope", "user"]);
    let list = sb.json(&["list", "--scope", "project", "--json"]);
    assert!(list
        .as_array()
        .unwrap()
        .iter()
        .any(|i| i["name"] == "claude.ai Slack" && i["enabled"] == false));
}

#[test]
fn tc25_desktop_tools_are_experimental_and_app_files_untouched() {
    let sb = Sb::new();
    let app = sb.home().join("Library/Application Support/Claude");
    sb.write(
        &app.join("claude_desktop_config.json"),
        "{\"preferences\": {}}",
    );
    sb.write(&app.join("mcp-user-tool-toggles.json"), "{\"v\":3}");
    let snap = || {
        (
            fs::read(app.join("claude_desktop_config.json")).unwrap(),
            fs::read(app.join("mcp-user-tool-toggles.json")).unwrap(),
        )
    };
    let before = snap();
    let list = sb.json(&["list", "--scope", "user", "--json"]);
    let d: Vec<_> = list
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "desktop_tool")
        .collect();
    assert!(
        d.iter().any(|i| i["name"] == "Claude_Browser")
            && d.iter().any(|i| i["name"] == "Claude_Code_iOS_Simulator")
    );
    let ctl = |n: &str| d.iter().find(|i| i["name"] == n).unwrap()["controllable"].clone();
    assert_eq!(ctl("Claude_Browser"), "experimental");
    assert_eq!(ctl("Claude_Code_iOS_Simulator"), "no");
    assert!(d
        .iter()
        .filter(|i| i["controllable"] == "experimental")
        .all(|i| i["note"].as_str().unwrap().contains("experimental")));
    let out = sb.ok(&["disable", "desktop", "Claude_Browser", "--scope", "user"]);
    assert!(out.contains("experimental"), "{out}");
    assert!(sb.read(&sb.user_settings()).contains("mcp__Claude_Browser"));
    sb.fail(&["disable", "desktop", "nope", "--scope", "user"]);
    let settings = sb.read(&sb.user_settings());
    let err = sb.fail(&[
        "disable",
        "desktop",
        "Claude_Code_iOS_Simulator",
        "--scope",
        "user",
    ]);
    assert!(
        err.contains("disableMobileSimulatorTools") && err.contains("does not write"),
        "{err}"
    );
    assert_eq!(
        sb.read(&sb.user_settings()),
        settings,
        "refusal writes nothing"
    );
    assert_eq!(before, snap());
}

#[test]
fn tc26_worktree_local_settings_at_main_checkout() {
    let sb = Sb::new();
    let git = |args: &[&str], dir: &std::path::Path| {
        let o = std::process::Command::new("git")
            .args(["-c", "user.email=t@t", "-c", "user.name=t"])
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    };
    git(&["commit", "--allow-empty", "-m", "init"], &sb.proj());
    let wt = sb.dir.path().join("wt");
    git(
        &["worktree", "add", wt.to_str().unwrap(), "-b", "feat"],
        &sb.proj(),
    );
    let o = sb.run_in(
        &wt,
        &[
            "disable",
            "plugin",
            "flow@flow",
            "--scope",
            "project",
            "--dry-run",
        ],
    );
    // (on Windows the path is printed with backslashes: compare with slashes)
    let out = so(&o).replace('\\', "/");
    assert!(
        out.contains(&format!(
            "{}/.claude/settings.local.json",
            sb.proj()
                .canonicalize()
                .unwrap()
                .display()
                .to_string()
                .replace('\\', "/")
        )),
        "{out}"
    );
    let o = sb.run_in(
        &wt,
        &["disable", "plugin", "flow@flow", "--scope", "project"],
    );
    assert!(o.status.success());
    assert!(sb
        .read(&sb.local_settings())
        .contains("\"flow@flow\": false"));
    assert!(!wt.join(".claude/settings.local.json").exists());
    for dir in [&wt, &sb.proj()] {
        let j: Value = serde_json::from_str(&so(
            &sb.run_in(dir, &["list", "--scope", "project", "--json"])
        ))
        .unwrap();
        let it = j
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["name"] == "flow@flow")
            .unwrap()
            .clone();
        assert_eq!(it["enabled"], false);
    }
}

#[test]
fn tc27_estimate_is_chars_over_3_18_and_labelled() {
    let sb = Sb::new();
    // The estimate measures the line Claude Code lists: `- <name>: <description>`.
    let pad = |name: &str, line_len: usize| {
        let desc = "a".repeat(line_len - format!("- {name}: ").len());
        format!("---\nname: {name}\ndescription: {desc}\n---\nbody\n")
    };
    sb.write(
        &sb.home().join(".claude/skills/demo/SKILL.md"),
        &pad("demo", 318),
    );
    sb.write(&sb.home().join(".claude/agents/ag.md"), &pad("ag", 636));
    let human = sb.ok(&["list", "--scope", "user"]);
    assert!(
        human.contains("~100 tokens (estimate)") && human.contains("~200 tokens (estimate)"),
        "{human}"
    );
    assert!(human.to_lowercase().contains("estimate"));
    let j = sb.json(&["list", "--scope", "user", "--json"]);
    let est = |n: &str| {
        j.as_array()
            .unwrap()
            .iter()
            .find(|i| i["name"] == n)
            .unwrap()["est_tokens"]
            .as_u64()
            .unwrap()
    };
    assert_eq!((est("demo"), est("ag")), (100, 200));
    let st = sb.json(&["status", "--scope", "user", "--json"]);
    let total = st["est_tokens_total"].as_u64().unwrap();
    sb.ok(&["disable", "skill", "demo", "--scope", "user"]);
    let st2 = sb.json(&["status", "--scope", "user", "--json"]);
    assert_eq!(st2["est_tokens_total"].as_u64().unwrap(), total - 100);
}

#[test]
fn tc28_version_and_help() {
    let sb = Sb::new();
    fs::remove_dir_all(sb.home()).unwrap();
    let o = sb.run_in(sb.dir.path(), &["--version"]);
    assert!(o.status.success());
    assert_eq!(
        so(&o).trim(),
        format!("kanban-kit {}", env!("CARGO_PKG_VERSION"))
    );
    assert!(!sb.home().exists());
    fs::create_dir_all(sb.home()).unwrap();
    let h = so(&sb.run(&["--help"]));
    for w in [
        "list",
        "enable",
        "disable",
        "status",
        "tui",
        "--scope",
        "--json",
        "--dry-run",
    ] {
        assert!(h.contains(w), "help lacks {w}");
    }
    assert_eq!(sb.run(&["frobnicate"]).status.code(), Some(2));
}

#[cfg(unix)]
#[test]
fn tc33_names_are_validated() {
    let sb = Sb::new();
    sb.write(&sb.user_settings(), SETTINGS);
    let before = sb.read(&sb.user_settings());
    for (kind, name) in [
        ("skill", "../../etc/passwd"),
        ("agent", "x) Bash(*"),
        ("mcp", "a\nb"),
        ("plugin", ""),
        ("skill", "a/b"),
    ] {
        let err = sb.fail(&["disable", kind, name, "--scope", "project"]);
        assert!(err.contains("invalid name"), "{kind} {name:?}: {err}");
    }
    let long = "a".repeat(10_000);
    sb.fail(&["disable", "plugin", &long, "--scope", "user"]);
    assert_eq!(sb.read(&sb.user_settings()), before);
    assert!(!sb.local_settings().exists() && sb.backups().is_empty());
    // a skill dir that is a symlink out of the tree is listed without being followed for writes
    std::os::unix::fs::symlink("/etc", sb.proj().join("evil")).ok();
    fs::create_dir_all(sb.proj().join(".claude/skills")).unwrap();
    std::os::unix::fs::symlink("/etc", sb.proj().join(".claude/skills/evil")).unwrap();
    sb.ok(&["list", "--scope", "project"]);
}

// it uses files only Unix has (fifo, device)
#[cfg(unix)]
#[test]
fn tc34_large_nested_and_irregular_files() {
    // (a) 50 MB ~/.claude.json
    let sb = Sb::new();
    let blob = "y".repeat(50 * 1024 * 1024);
    let text = format!("{{\n  \"cache\": \"{blob}\",\n  \"projects\": {{\n    \"{}\": {{\n      \"disabledMcpServers\": []\n    }}\n  }}\n}}", sb.proj_key().replace('\\', "\\\\"));
    sb.write(&sb.claude_json(), &text);
    let t = Instant::now();
    sb.ok(&["disable", "mcp", "kanban", "--scope", "project"]);
    eprintln!("tc34(a) 50 MB disable took {:?} (debug build)", t.elapsed());
    assert!(t.elapsed().as_secs() < 60);
    let after = sb.read(&sb.claude_json());
    assert!(after.starts_with(&text[..1_000]) && after.contains("\"kanban\""));
    // (b) 100,000 nested arrays
    let sb = Sb::new();
    let deep = format!(
        "{{\"deep\": {}{}}}",
        "[".repeat(100_000),
        "]".repeat(100_000)
    );
    sb.write(&sb.user_settings(), &deep);
    let o = sb.run(&["disable", "plugin", "a@b", "--scope", "user"]);
    assert!(
        !o.status.success() && o.status.code().is_some(),
        "must not crash: {}",
        se(&o)
    );
    assert_eq!(sb.read(&sb.user_settings()), deep);
    // (c) too large (sparse) and not a regular file
    let sb = Sb::new();
    let f = fs::File::create(sb.user_settings()).unwrap();
    f.set_len(2 * 1024 * 1024 * 1024).unwrap();
    let err = sb.fail(&["list", "--scope", "user"]);
    assert!(err.contains("too large"), "{err}");
    fs::remove_file(sb.user_settings()).unwrap();
    let st = std::process::Command::new("mkfifo")
        .arg(sb.user_settings())
        .status()
        .unwrap();
    assert!(st.success());
    let err = sb.fail(&["list", "--scope", "user"]);
    assert!(err.contains("not a regular file"), "{err}");
}

#[cfg(unix)]
#[test]
fn tc35_readonly_dir_and_symlink() {
    // (a) read-only file
    let sb = sb_with_settings();
    fs::set_permissions(sb.user_settings(), fs::Permissions::from_mode(0o444)).unwrap();
    let err = sb.fail(&["disable", "plugin", "flow@flow", "--scope", "user"]);
    assert!(err.contains("permission denied"), "{err}");
    assert_eq!(sb.read(&sb.user_settings()), SETTINGS);
    assert_eq!(
        fs::metadata(sb.user_settings())
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o444
    );
    // (b) read-only directory
    let sb = sb_with_settings();
    let dir = sb.home().join(".claude");
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
    let err = sb.fail(&["disable", "plugin", "flow@flow", "--scope", "user"]);
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(err.contains("permission denied"), "{err}");
    assert_eq!(sb.read(&sb.user_settings()), SETTINGS);
    let leftovers: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains(".tmp"))
        .collect();
    assert!(leftovers.is_empty());
    // (c) symlinked settings.json is written through, link stays
    let sb = Sb::new();
    let real = sb.dir.path().join("real/settings.json");
    sb.write(&real, SETTINGS);
    std::os::unix::fs::symlink(&real, sb.user_settings()).unwrap();
    sb.ok(&["disable", "plugin", "flow@flow", "--scope", "user"]);
    assert!(fs::symlink_metadata(sb.user_settings())
        .unwrap()
        .file_type()
        .is_symlink());
    assert!(sb.read(&real).contains("\"flow@flow\": false"));
}

fn plugin_on(sb: &Sb, name: &str) -> bool {
    let j = sb.json(&["list", "--scope", "project", "--json"]);
    j.as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == name)
        .unwrap_or_else(|| panic!("no plugin {name}"))["enabled"]
        .as_bool()
        .unwrap()
}

#[test]
fn tc85_project_plugin_override_is_dropped_when_it_matches_the_user_setting() {
    let sb = Sb::new();
    sb.write(
        &sb.user_settings(),
        "{\n  \"enabledPlugins\": {\n    \"demo@m\": true\n  }\n}\n",
    );
    // off in this project only: an override in the local file, the user file untouched
    let user_before = sb.read(&sb.user_settings());
    sb.ok(&["disable", "plugin", "demo@m", "--scope", "project"]);
    assert_eq!(
        serde_json::from_str::<Value>(&sb.read(&sb.local_settings())).unwrap(),
        json!({"enabledPlugins": {"demo@m": false}})
    );
    assert_eq!(sb.read(&sb.user_settings()), user_before);
    assert!(!plugin_on(&sb, "demo@m"));
    // back on: the override is removed, not pinned to true
    let out = sb.ok(&["enable", "plugin", "demo@m", "--scope", "project"]);
    assert!(
        out.contains("removed the override") && out.contains("follows"),
        "{out}"
    );
    let v: Value = serde_json::from_str(&sb.read(&sb.local_settings())).unwrap();
    assert_eq!(v, json!({}), "no enabledPlugins left behind");
    assert!(plugin_on(&sb, "demo@m"));
    // so a later switch-off at user level now reaches this project too
    sb.ok(&["disable", "plugin", "demo@m", "--scope", "user"]);
    assert!(!plugin_on(&sb, "demo@m"));
    // asking for what is already inherited changes nothing
    let before = sb.read(&sb.local_settings());
    let out = sb.ok(&["disable", "plugin", "demo@m", "--scope", "project"]);
    assert!(out.contains("no change"), "{out}");
    assert_eq!(sb.read(&sb.local_settings()), before);
}

#[test]
fn tc86_project_override_over_an_explicit_off_and_over_the_shared_file() {
    let sb = Sb::new();
    sb.write(
        &sb.user_settings(),
        "{\n  \"enabledPlugins\": {\n    \"demo@m\": false\n  }\n}\n",
    );
    // on in this project only
    sb.ok(&["enable", "plugin", "demo@m", "--scope", "project"]);
    let v: Value = serde_json::from_str(&sb.read(&sb.local_settings())).unwrap();
    assert_eq!(v, json!({"enabledPlugins": {"demo@m": true}}));
    assert!(plugin_on(&sb, "demo@m"));
    // off again: the override is dropped, the user setting (off) applies
    sb.ok(&["disable", "plugin", "demo@m", "--scope", "project"]);
    assert_eq!(
        serde_json::from_str::<Value>(&sb.read(&sb.local_settings())).unwrap(),
        json!({})
    );
    assert!(!plugin_on(&sb, "demo@m"));
    // the committed file says on; the local file overrides it and drops the override again
    sb.write(
        &sb.proj().join(".claude/settings.json"),
        "{\n  \"enabledPlugins\": {\"demo@m\": true}\n}\n",
    );
    assert!(plugin_on(&sb, "demo@m"));
    sb.ok(&["disable", "plugin", "demo@m", "--scope", "project"]);
    assert!(!plugin_on(&sb, "demo@m"));
    sb.ok(&["enable", "plugin", "demo@m", "--scope", "project"]);
    assert!(plugin_on(&sb, "demo@m"));
    assert_eq!(
        serde_json::from_str::<Value>(&sb.read(&sb.local_settings())).unwrap(),
        json!({})
    );
}
