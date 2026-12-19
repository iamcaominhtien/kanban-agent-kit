use kit_core::{Item, Kind};
use kit_usage::ai;
use kit_usage::index::{Index, INDEX_VERSION};
use kit_usage::loaded::loaded_vs_used;
use kit_usage::report;
use kit_usage::session_log;
use std::fs;
use std::io::Write;

fn sample_agy_lines() -> String {
    [
        r#"{"step_index":0,"source":"USER_EXPLICIT","type":"USER_INPUT","status":"DONE","created_at":"2026-12-19T02:20:52Z","content":"<USER_REQUEST>\nFix Antigravity usage parsing\n</USER_REQUEST>"}"#,
        r#"{"step_index":1,"source":"MODEL","type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-12-19T02:20:55Z","model":"gemini-4-neon-medium","input_tokens":20000,"cache_read_tokens":5000,"output_tokens":400,"content":"Checking files","thinking":"Need to read skill and call MCP","tool_calls":[{"name":"read_file","args":{"Path":"/Users/me/.gemini/config/skills/deploy-helper/SKILL.md"}},{"name":"call_mcp_tool","args":{"ServerName":"kanban","ToolName":"list_tickets"}},{"name":"invoke_subagent","args":{"TypeName":"kk-explorer","Role":"Explorer"}}]}"#,
        r#"{"step_index":2,"source":"MODEL","type":"GENERIC","status":"ERROR","created_at":"2026-12-19T02:21:00Z","content":"command exited with code 1"}"#,
    ]
    .join("\n")
        + "\n"
}

#[test]
fn antigravity_transcript_indexes_incrementally_and_skips_transcript_full() {
    let tmp = tempfile::tempdir().unwrap();
    let brain = tmp.path().join("brain");
    let logs = brain.join("5a8a4166-test/.system_generated/logs");
    fs::create_dir_all(&logs).unwrap();
    let tr = logs.join("transcript.jsonl");
    let full = logs.join("transcript_full.jsonl");
    fs::write(&tr, sample_agy_lines()).unwrap();
    // transcript_full.jsonl must be ignored so tokens are never double-counted.
    fs::write(&full, sample_agy_lines()).unwrap();

    let mut idx = Index {
        version: INDEX_VERSION,
        ..Default::default()
    };
    let s1 = idx.refresh(&brain).unwrap();
    assert_eq!(s1.files_seen, 1);
    assert_eq!(s1.files_changed, 1);

    let key = "5a8a4166-test/.system_generated/logs/transcript.jsonl";
    let e = idx.files.get(key).expect("indexed antigravity transcript");
    assert_eq!(e.agg.session_id, "5a8a4166-test");
    assert_eq!(e.agg.user_turns, 1);
    assert_eq!(e.agg.tool_calls, 3);
    assert_eq!(e.agg.tool_errors, 1);
    assert_eq!(e.agg.start_tokens, Some(25_000));
    assert_eq!(e.agg.display_title(), Some("Fix Antigravity usage parsing"));
    let mt = &e.agg.models["gemini-4-neon-medium"];
    assert_eq!(
        (mt.input, mt.cache_read, mt.output, mt.messages),
        (20_000, 5_000, 400, 1)
    );
    assert_eq!(e.agg.skills_used.get("deploy-helper"), Some(&1));
    assert_eq!(e.agg.agent_types_used.get("kk-explorer"), Some(&1));
    assert_eq!(e.agg.tools.get("mcp__kanban__list_tickets"), Some(&1));

    // Second refresh reads 0 new bytes; appending a new step increments cleanly.
    let s2 = idx.refresh(&brain).unwrap();
    assert_eq!((s2.bytes_read, s2.files_changed), (0, 0));

    let extra = r#"{"step_index":3,"source":"MODEL","type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-12-19T02:22:00Z","model":"gemini-4-neon-medium","input_tokens":1000,"cache_read_tokens":2000,"output_tokens":100,"content":"Done"}"#;
    let mut f = fs::OpenOptions::new().append(true).open(&tr).unwrap();
    writeln!(f, "{extra}").unwrap();
    let s3 = idx.refresh(&brain).unwrap();
    assert_eq!(s3.files_changed, 1);
    assert_eq!(
        idx.files[key].agg.models["gemini-4-neon-medium"].output,
        500
    );

    // Loaded-vs-used credits MCP server, skill, and agent from Antigravity tool calls.
    let item = |kind: Kind, name: &str| Item {
        kind,
        name: name.into(),
        source: String::new(),
        scope: "user".into(),
        enabled: true,
        est_tokens: 100,
        est_source: "frontmatter".into(),
        controllable: "yes".into(),
        note: None,
    };
    let rows = loaded_vs_used(
        &[
            item(Kind::Mcp, "kanban"),
            item(Kind::Skill, "deploy-helper"),
            item(Kind::Agent, "kk-explorer"),
            item(Kind::Hook, "my-hook"),
        ],
        &idx,
    );
    let calls = |n: &str| rows.iter().find(|r| r.name == n).unwrap().used;
    assert_eq!(calls("kanban"), 1);
    assert_eq!(calls("deploy-helper"), 1);
    assert_eq!(calls("kk-explorer"), 1);
    assert_eq!(calls("my-hook"), 0);

    // Report sessions works and prices Gemini 4 Neon via GEMINI_PRICES (estimated).
    let sess = report::sessions(&idx, "2026-12-19T03:00:00Z", 120);
    assert_eq!(sess.len(), 1);
    assert_eq!(sess[0].session_id, "5a8a4166-test");
    assert!(sess[0].cost.usd.is_some_and(|u| u > 0.0));
    assert!(sess[0].cost.price_table.is_some());

    // SessionLog loads Antigravity transcript into events for Session v2 / Event Log.
    let log = session_log::load(&tr, &mut |_| {});
    assert!(log.has_main);
    assert_eq!(log.id, "5a8a4166-test");
    assert_eq!(log.agents.len(), 1);
    assert_eq!(log.agents[0].errors, 1);
    assert!(log.events.iter().any(|ev| ev.kind == "user"));
    assert!(log.events.iter().any(|ev| ev.kind == "thinking"));
    assert!(log
        .events
        .iter()
        .any(|ev| ev.kind == "tool_use" && ev.mcp.as_deref() == Some("kanban")));

    // AI digest extracts user/assistant text from Antigravity transcript.
    let digest = ai::digest(fs::read(&tr).unwrap().as_slice(), 4000);
    assert!(digest.contains("Fix Antigravity usage parsing"));
    assert!(digest.contains("Checking files"));
    assert!(digest.contains("Tool errors: 1"));
}
