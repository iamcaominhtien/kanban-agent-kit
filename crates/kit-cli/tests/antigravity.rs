mod common;

use common::Sb;
use std::fs;

fn setup_agy_sandbox(sb: &Sb) {
    // Global config.json with unrelated keys (userSettings, sidecars, installProvenance)
    sb.write(
        &sb.home().join(".gemini/config/config.json"),
        "{\n  \"plugins\": {\n    \"demo\": {\n      \"installProvenance\": {\n        \"installedAt\": \"2026-12-10T00:00:00Z\"\n      }\n    }\n  },\n  \"sidecars\": {\n    \"demo/viewer\": {}\n  },\n  \"userSettings\": {\n    \"fontSize\": 14\n  }\n}\n",
    );
    // Installed user plugin `demo` with a skill and a rule
    sb.write(
        &sb.home().join(".gemini/config/plugins/demo/plugin.json"),
        "{\n  \"name\": \"demo\"\n}\n",
    );
    sb.write(
        &sb.home()
            .join(".gemini/config/plugins/demo/skills/demo-skill/SKILL.md"),
        "---\nname: demo-skill\ndescription: A demo plugin skill\n---\nBody\n",
    );
    sb.write(
        &sb.home()
            .join(".gemini/config/plugins/demo/rules/AGENTS.md"),
        "# Demo Rule\nAlways verify outputs.\n",
    );
    // Global mcp_config.json + cached lazy tool schemas
    sb.write(
        &sb.home().join(".gemini/config/mcp_config.json"),
        "{\n  \"mcpServers\": {\n    \"kanban\": {\n      \"command\": \"kanban-mcp\",\n      \"env\": {\n        \"PORT\": \"3000\"\n      }\n    }\n  }\n}\n",
    );
    sb.write(
        &sb.home()
            .join(".gemini/antigravity/mcp/kanban/get_ticket.json"),
        "{\"name\":\"get_ticket\",\"description\":\"Get a ticket\"}",
    );
    sb.write(
        &sb.home()
            .join(".gemini/antigravity/mcp/kanban/instructions.md"),
        "Kanban MCP instructions text.",
    );
    // Named user hook in ~/.gemini/config/hooks.json
    sb.write(
        &sb.home().join(".gemini/config/hooks.json"),
        "{\n  \"lint-check\": {\n    \"PostToolUse\": [\n      {\n        \"matcher\": \"run_command\",\n        \"hooks\": [{\"command\": \"./lint.sh\"}]\n      }\n    ]\n  }\n}\n",
    );
    // Standalone user skill
    sb.write(
        &sb.home().join(".gemini/config/skills/my-skill/SKILL.md"),
        "---\nname: my-skill\ndescription: A loose user skill\n---\nSteps\n",
    );
    // User GEMINI.md + project AGENTS.md
    sb.write(
        &sb.home().join(".gemini/GEMINI.md"),
        "# User instructions\n",
    );
    sb.write(&sb.proj().join("AGENTS.md"), "# Project instructions\n");
}

#[test]
fn list_status_context_and_memory_work_for_antigravity() {
    let sb = Sb::new();
    setup_agy_sandbox(&sb);

    // list --json
    let list = sb.json(&[
        "--agent",
        "antigravity",
        "list",
        "--scope",
        "user",
        "--json",
    ]);
    let arr = list.as_array().expect("list is array");
    let find = |kind: &str, name: &str| {
        arr.iter()
            .find(|i| i["kind"] == kind && i["name"] == name)
            .cloned()
    };
    let plugin = find("plugin", "demo").expect("demo plugin listed");
    assert_eq!(plugin["enabled"], true);
    assert_eq!(plugin["controllable"], "yes");
    assert!(plugin["est_tokens"].as_u64().unwrap() > 0);

    let mcp = find("mcp", "kanban").expect("kanban mcp listed");
    assert_eq!(mcp["enabled"], true);
    assert_eq!(mcp["controllable"], "yes");
    assert!(mcp["est_tokens"].as_u64().unwrap() > 0);
    assert!(mcp["note"].as_str().unwrap().contains("1 lazy tool(s)"));

    let hook = find("hook", "lint-check").expect("lint-check hook listed");
    assert_eq!(hook["enabled"], true);
    assert_eq!(hook["controllable"], "yes");

    let skill = find("skill", "my-skill").expect("my-skill listed");
    assert_eq!(skill["controllable"], "yes");

    // status --json
    let status = sb.json(&[
        "--agent",
        "antigravity",
        "status",
        "--scope",
        "user",
        "--json",
    ]);
    assert_eq!(status["scope"], "user");
    assert_eq!(status["counts"]["plugin"]["enabled"], 1);
    assert_eq!(status["counts"]["mcp"]["enabled"], 1);
    assert_eq!(status["counts"]["hook"]["enabled"], 1);

    // context --json + what-if
    let ctx = sb.json(&[
        "--agent",
        "antigravity",
        "context",
        "--scope",
        "user",
        "--disable",
        "plugin:demo",
        "--json",
    ]);
    assert_eq!(ctx["method"], "estimated");
    assert!(ctx["delta"].as_i64().unwrap() < 0);
    assert!(ctx["after"]["tokens"].as_u64().unwrap() < ctx["now"]["tokens"].as_u64().unwrap());

    // memory --json
    let mem = sb.json(&["--agent", "antigravity", "memory", "--json"]);
    let mem_arr = mem.as_array().expect("memory array");
    assert!(mem_arr
        .iter()
        .any(|m| m["path"].as_str().unwrap().ends_with("GEMINI.md")));
    assert!(mem_arr
        .iter()
        .any(|m| m["path"].as_str().unwrap().ends_with("AGENTS.md")));
}

#[test]
fn toggle_plugin_mcp_and_hook_writes_minimal_edit_backup_and_manifest() {
    let sb = Sb::new();
    setup_agy_sandbox(&sb);

    // Dry-run writes nothing
    let dry = sb.ok(&[
        "--agent",
        "antigravity",
        "disable",
        "plugin",
        "demo",
        "--scope",
        "user",
        "--dry-run",
    ]);
    assert!(dry.contains("\"enabled\": false"));
    assert!(!sb
        .read(&sb.home().join(".gemini/config/config.json"))
        .contains("\"enabled\""));

    // Disable plugin -> minimal edit, backup, manifest
    sb.ok(&[
        "--agent",
        "antigravity",
        "disable",
        "plugin",
        "demo",
        "--scope",
        "user",
    ]);
    let cfg = sb.read(&sb.home().join(".gemini/config/config.json"));
    assert!(cfg.contains("\"enabled\": false"));
    assert!(cfg.contains("\"installProvenance\""));
    assert!(cfg.contains("\"sidecars\""));
    assert!(cfg.contains("\"fontSize\": 14"));
    assert!(sb
        .home()
        .join(".gemini/config/kanban-kit/manifest.json")
        .is_file());
    let backups: Vec<_> = fs::read_dir(sb.home().join(".gemini/config/backups/kanban-kit"))
        .unwrap()
        .collect();
    assert!(!backups.is_empty());

    // Disable MCP -> minimal edit
    sb.ok(&[
        "--agent",
        "antigravity",
        "disable",
        "mcp",
        "kanban",
        "--scope",
        "user",
    ]);
    let mcp = sb.read(&sb.home().join(".gemini/config/mcp_config.json"));
    assert!(mcp.contains("\"disabled\": true"));
    assert!(mcp.contains("\"PORT\": \"3000\""));

    // Re-enable MCP -> removes `disabled`
    sb.ok(&[
        "--agent",
        "antigravity",
        "enable",
        "mcp",
        "kanban",
        "--scope",
        "user",
    ]);
    let mcp2 = sb.read(&sb.home().join(".gemini/config/mcp_config.json"));
    assert!(!mcp2.contains("\"disabled\""));

    // Disable named hook -> preserves PostToolUse
    sb.ok(&[
        "--agent",
        "antigravity",
        "disable",
        "hook",
        "lint-check",
        "--scope",
        "user",
    ]);
    let hooks = sb.read(&sb.home().join(".gemini/config/hooks.json"));
    assert!(hooks.contains("\"enabled\": false"));
    assert!(hooks.contains("\"PostToolUse\""));

    // Project scope refusal for global MCP
    let err = sb.fail(&[
        "--agent",
        "antigravity",
        "disable",
        "mcp",
        "kanban",
        "--scope",
        "project",
    ]);
    assert!(err.contains("--scope user"));
}

#[test]
fn toggle_project_plugin_and_skills_json_exclude() {
    let sb = Sb::new();
    // Project plugin in .agents/plugins/team-kit/plugin.json
    sb.write(
        &sb.proj().join(".agents/plugins/team-kit/plugin.json"),
        "{\n  \"name\": \"team-kit\"\n}\n",
    );
    sb.ok(&[
        "--agent",
        "antigravity",
        "disable",
        "plugin",
        "team-kit",
        "--scope",
        "project",
        "--shared",
    ]);
    let pj = sb.read(&sb.proj().join(".agents/plugins/team-kit/plugin.json"));
    assert!(pj.contains("\"disabled\": true"));

    sb.ok(&[
        "--agent",
        "antigravity",
        "enable",
        "plugin",
        "team-kit",
        "--scope",
        "project",
        "--shared",
    ]);
    let pj2 = sb.read(&sb.proj().join(".agents/plugins/team-kit/plugin.json"));
    assert!(!pj2.contains("\"disabled\""));

    // skills.json declared skill toggled via `exclude`
    sb.write(
        &sb.proj().join("team-skills/alpha/SKILL.md"),
        "---\nname: alpha\ndescription: Team alpha skill\n---\nBody\n",
    );
    sb.write(
        &sb.proj().join(".agents/skills.json"),
        "{\n  \"entries\": [\n    { \"path\": \"team-skills\" }\n  ]\n}\n",
    );
    sb.ok(&[
        "--agent",
        "antigravity",
        "disable",
        "skill",
        "alpha",
        "--scope",
        "project",
        "--shared",
    ]);
    let sj = sb.read(&sb.proj().join(".agents/skills.json"));
    assert!(sj.contains("\"exclude\""));
    assert!(sj.contains("\"alpha\""));

    sb.ok(&[
        "--agent",
        "antigravity",
        "enable",
        "skill",
        "alpha",
        "--scope",
        "project",
        "--shared",
    ]);
    let sj2 = sb.read(&sb.proj().join(".agents/skills.json"));
    assert!(!sj2.contains("\"alpha\""));
}

#[test]
fn bundles_install_uninstall_agent_model_and_kanban_mode() {
    let sb = Sb::new();
    setup_agy_sandbox(&sb);

    // All bundles (including limit-agents, end-check, session-tick) are supported on Antigravity
    let b = sb.json(&["--agent", "antigravity", "bundles", "--json"]);
    let barr = b.as_array().unwrap();
    for name in [
        "kanban-ticket",
        "lean-agents",
        "limit-agents",
        "end-check",
        "session-tick",
    ] {
        let entry = barr.iter().find(|x| x["name"] == name).unwrap();
        assert_eq!(entry["supported"], true, "{name} should be supported");
    }

    // Installs limit-agents as a native Antigravity plugin with hooks.json and sets limits
    let fake_bin = sb.home().join("bin/kanban-kit");
    sb.write(&fake_bin, "#!/bin/sh\nexit 0\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&fake_bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    sb.ok(&[
        "--agent",
        "antigravity",
        "install",
        "limit-agents",
        "--scope",
        "user",
        "--hook-command",
        fake_bin.to_str().unwrap(),
    ]);
    let lim_hooks = sb.read(
        &sb.home()
            .join(".gemini/config/plugins/limit-agents/hooks.json"),
    );
    assert!(lim_hooks.contains("invoke_subagent"), "{lim_hooks}");
    assert!(lim_hooks.contains("hook agent-limit"), "{lim_hooks}");

    sb.ok(&["--agent", "antigravity", "limits", "--total", "1"]);
    assert!(sb
        .home()
        .join(".gemini/config/kanban-kit/limits.json")
        .is_file());

    // Antigravity PreToolUse hook enforces total=1: 1st invoke_subagent allowed, 2nd denied
    let ctx = kit_core::limits::HookCtx {
        home: sb.home().to_path_buf(),
        project_dir: Some(sb.proj().to_path_buf()),
        env_model: None,
        env_force: false,
        now: 1_700_000_000,
    };
    let call1 = r#"{"hookEventName":"PreToolUse","conversationId":"conv-parent-1","modelName":"gemini-4-neon-medium","toolCall":{"id":"tc-1","name":"invoke_subagent","args":{"Model":"flash","TypeName":"research"}}}"#;
    let call2 = r#"{"hookEventName":"PreToolUse","conversationId":"conv-parent-1","modelName":"gemini-4-neon-medium","toolCall":{"id":"tc-2","name":"invoke_subagent","args":{"Model":"flash","TypeName":"research"}}}"#;
    let r1 = kit_core::limits::handle_antigravity(&ctx, call1).unwrap();
    assert!(r1.contains("\"decision\":\"allow\""), "{r1}");
    let r2 = kit_core::limits::handle_antigravity(&ctx, call2).unwrap();
    assert!(r2.contains("\"decision\":\"deny\""), "{r2}");

    // Installs lean-agents as native Antigravity plugin with adapted subagent frontmatter
    sb.ok(&[
        "--agent",
        "antigravity",
        "install",
        "lean-agents",
        "--scope",
        "user",
    ]);
    let pjson = sb.read(
        &sb.home()
            .join(".gemini/config/plugins/lean-agents/plugin.json"),
    );
    assert!(pjson.contains("\"name\": \"lean-agents\""));
    let explorer = sb.read(
        &sb.home()
            .join(".gemini/config/plugins/lean-agents/agents/kk-explorer.md"),
    );
    assert!(explorer.contains("model: flash_lite"));
    assert!(explorer.contains("subagent: true"));
    assert!(explorer.contains("tools: [read_file, run_command]"));
    assert!(!explorer.contains("disallowedTools:"));

    // Edit installed Antigravity subagent model
    sb.ok(&[
        "--agent",
        "antigravity",
        "agent",
        "kk-explorer",
        "--model",
        "pro",
        "--scope",
        "user",
    ]);
    let explorer2 = sb.read(
        &sb.home()
            .join(".gemini/config/plugins/lean-agents/agents/kk-explorer.md"),
    );
    assert!(explorer2.contains("model: pro"));

    // doctor reports clean install (limit-agents + lean-agents)
    let doc = sb.json(&["--agent", "antigravity", "doctor", "--json"]);
    assert_eq!(doc["orphans"], 0);
    assert_eq!(doc["records"].as_array().unwrap().len(), 2);

    // kanban skill --mcp-off installs kanban-ticket plugin and disables kanban MCP
    sb.ok(&["--agent", "antigravity", "kanban", "skill", "--mcp-off"]);
    assert!(sb
        .home()
        .join(".gemini/config/plugins/kanban-ticket/plugin.json")
        .is_file());
    assert!(sb
        .read(&sb.home().join(".gemini/config/mcp_config.json"))
        .contains("\"disabled\": true"));

    // kanban mcp disables kanban-ticket plugin and restores kanban MCP
    sb.ok(&["--agent", "antigravity", "kanban", "mcp"]);
    assert!(sb
        .read(&sb.home().join(".gemini/config/config.json"))
        .contains("\"enabled\": false"));
    assert!(!sb
        .read(&sb.home().join(".gemini/config/mcp_config.json"))
        .contains("\"disabled\""));

    // Uninstall kanban-ticket cleanly removes plugin files
    sb.ok(&[
        "--agent",
        "antigravity",
        "uninstall",
        "kanban-ticket",
        "--scope",
        "user",
    ]);
    assert!(!sb
        .home()
        .join(".gemini/config/plugins/kanban-ticket/plugin.json")
        .exists());

    // Re-installing lean-agents preserves the model set by `agent --model pro`
    sb.ok(&[
        "--agent",
        "antigravity",
        "install",
        "lean-agents",
        "--scope",
        "user",
    ]);
    assert!(sb
        .read(
            &sb.home()
                .join(".gemini/config/plugins/lean-agents/agents/kk-explorer.md")
        )
        .contains("model: pro"));

    // Uninstalling lean-agents after `agent --model` removes kk-explorer.md (manifest hash refreshed)
    // and keeps the pre-existing ~/.gemini/config/plugins/ folder intact.
    sb.ok(&[
        "--agent",
        "antigravity",
        "uninstall",
        "lean-agents",
        "--scope",
        "user",
    ]);
    assert!(!sb
        .home()
        .join(".gemini/config/plugins/lean-agents/agents/kk-explorer.md")
        .exists());
    assert!(sb.home().join(".gemini/config/plugins").is_dir());
}

#[test]
fn utf8_memory_and_sandbox_isolation() {
    let sb = Sb::new();
    // Multi-byte UTF-8 rule file
    sb.write(
        &sb.proj().join("GEMINI.md"),
        "# Quy ước dự án\nKhông bao giờ đụng vào thư mục thật.\n",
    );
    let mem = sb.json(&["--agent", "antigravity", "memory", "--json"]);
    let arr = mem.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert!(arr[0]["est_tokens"].as_u64().unwrap() > 0);
    // Sandbox paths must live under the temp dir, never real HOME
    assert!(arr[0]["path"]
        .as_str()
        .unwrap()
        .starts_with(sb.proj().canonicalize().unwrap().to_str().unwrap()));
}

#[test]
fn antigravity_usage_setups_and_new_bundles_work_in_isolation() {
    let sb = Sb::new();

    // 1. Antigravity transcripts under ~/.gemini/antigravity/brain/
    let tr = sb
        .home()
        .join(".gemini/antigravity/brain/conv-123/.system_generated/logs/transcript.jsonl");
    sb.write(
        &tr,
        concat!(
            r#"{"step_index":0,"source":"USER_EXPLICIT","type":"USER_INPUT","status":"DONE","created_at":"2026-12-19T02:00:00Z","content":"<USER_REQUEST>\nCheck usage\n</USER_REQUEST>"}"#,
            "\n",
            r#"{"step_index":1,"source":"MODEL","type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-12-19T02:00:05Z","model":"gemini-4-neon-medium","input_tokens":12000,"cache_read_tokens":3000,"output_tokens":250,"content":"OK","tool_calls":[]}"#,
            "\n"
        ),
    );
    let sess = sb.json(&["--agent", "antigravity", "usage", "sessions", "--json"]);
    let rows = sess["sessions"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["session_id"], "conv-123");
    assert!(sb
        .home()
        .join(".gemini/config/kanban-kit/usage-index.json")
        .is_file());
    assert!(!sb.home().join(".claude/kanban-kit").exists());

    let rep = sb.json(&[
        "--agent",
        "antigravity",
        "usage",
        "report",
        "--by",
        "model",
        "--json",
    ]);
    assert_eq!(rep["groups"]["gemini-4-neon-medium"]["output"], 250);

    // 2. Rule and hook bundles install as native Antigravity plugins with rules/ and hooks.json.
    sb.ok(&[
        "--agent",
        "antigravity",
        "install",
        "finish-rule",
        "--scope",
        "user",
    ]);
    assert!(sb
        .home()
        .join(".gemini/config/plugins/finish-rule/rules/finish-rule.md")
        .is_file());
    let fake_bin = sb.home().join("bin/kanban-kit");
    sb.write(&fake_bin, "#!/bin/sh\nexit 0\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&fake_bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    sb.ok(&[
        "--agent",
        "antigravity",
        "install",
        "end-check",
        "--scope",
        "user",
        "--hook-command",
        fake_bin.to_str().unwrap(),
    ]);
    assert!(sb
        .read(
            &sb.home()
                .join(".gemini/config/plugins/end-check/hooks.json")
        )
        .contains("hook end-check"));
    sb.ok(&[
        "--agent",
        "antigravity",
        "install",
        "session-tick",
        "--scope",
        "user",
        "--hook-command",
        fake_bin.to_str().unwrap(),
    ]);
    assert!(sb
        .read(
            &sb.home()
                .join(".gemini/config/plugins/session-tick/hooks.json")
        )
        .contains("jobs tick --quiet"));

    // 3. Setups route personal-all blocks to ~/.gemini/GEMINI.md and keep state in ~/.gemini/config/kanban-kit/
    let setup_file = sb.proj().join("agy-setup.json");
    sb.write(
        &setup_file,
        r#"{
  "id": "agy-note",
  "version": "1.0",
  "description": "Test Antigravity setup",
  "artifacts": [
    { "kind": "block", "dest": "personal-all", "id": "rule-1", "text": "Always run tests." }
  ]
}"#,
    );
    sb.ok(&[
        "--agent",
        "antigravity",
        "setups",
        "install",
        setup_file.to_str().unwrap(),
        "--yes",
    ]);
    let gemini_md = sb.read(&sb.home().join(".gemini/GEMINI.md"));
    assert!(gemini_md.contains("Always run tests."));
    assert!(!sb.home().join(".claude/kanban-kit").exists());
}

#[test]
fn antigravity_zero_leaks_bundles_setups_and_learner() {
    let sb = Sb::new();
    setup_agy_sandbox(&sb);

    // 1. All Antigravity bundle descriptions must be free of Claude/Haiku/Sonnet/Opus leaks
    let bundles = sb.json(&["--agent", "antigravity", "bundles", "--json"]);
    for entry in bundles.as_array().unwrap() {
        let name = entry["name"].as_str().unwrap();
        let desc = entry["description"].as_str().unwrap();
        for bad in ["Claude", "Haiku", "Sonnet", "Opus", "CLAUDE.md", ".claude"] {
            assert!(
                !desc.contains(bad),
                "bundle {name} description leaked {bad:?} on Antigravity: {desc}"
            );
        }
    }

    // 2. Installed rule/skill bundle files are adapted for Antigravity
    sb.ok(&[
        "--agent",
        "antigravity",
        "install",
        "kk-setup",
        "--scope",
        "user",
    ]);
    let kk_skill = sb.read(
        &sb.home()
            .join(".gemini/config/plugins/kk-setup/skills/kk-setup/SKILL.md"),
    );
    assert!(
        !kk_skill.contains("CLAUDE.md") && !kk_skill.contains("CLAUDE.local.md"),
        "{kk_skill}"
    );
    assert!(
        kk_skill.contains("--agent antigravity"),
        "expected --agent antigravity in adapted kk-setup skill"
    );

    // 3. Built-in daily-learn setup uses Antigravity wording and models
    let daily = kit_core::setup::read_setup_text_for("daily-learn", kit_core::Harness::Antigravity)
        .unwrap();
    assert!(daily.contains("Antigravity"), "{daily}");
    assert!(daily.contains("flash_lite"), "{daily}");
    assert!(
        !daily.contains("Claude") && !daily.contains("haiku"),
        "{daily}"
    );

    // 4. Digest & learner discover parse Antigravity transcript.jsonl under brain/
    let raw = concat!(
        "{\"type\":\"USER_INPUT\",\"content\":\"<USER_REQUEST>Always use pnpm</USER_REQUEST>\"}\n",
        "{\"type\":\"PLANNER_RESPONSE\",\"response\":\"Got it.\",\"tool_calls\":[{\"name\":\"run_command\"}]}\n",
        "{\"type\":\"GENERIC\",\"data\":{}}\n"
    );
    let d = kit_core::digest::from_text("conv-1", raw);
    assert_eq!(d.user_turns(), 1);
    assert!(d.unknown_types.is_empty(), "{:?}", d.unknown_types);
    assert!(kit_core::digest::quote_is_verbatim(
        &d,
        1,
        "Always use pnpm"
    ));

    let conv_path = sb
        .home()
        .join(".gemini/antigravity/brain/conv-1/.system_generated/logs/transcript.jsonl");
    sb.write(&conv_path, raw);
    let env = kit_core::paths::Env::with_harness(
        sb.home().to_path_buf(),
        &sb.proj(),
        kit_core::Harness::Antigravity,
    );
    let spec = kit_core::jobs::LearnerSpec {
        stage1_model: "flash_lite".into(),
        stage2_model: "flash".into(),
        window_days: 7,
        finished_hours: 0,
        max_proposals: 5,
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
        + 60;
    let found = kit_core::learner::discover(&env, &spec, &std::collections::BTreeMap::new(), now);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].session, "conv-1");
}
