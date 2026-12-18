//! The parallel-subagent limit: `hook agent-limit`, the `limit-agents` bundle, `limits` and the
//! Limits tab (M5).
mod common;
use common::*;
use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};

fn hook_in(sb: &Sb, input: &str, extra: &[&str], env: &[(&str, &str)]) -> (i32, String) {
    let mut c = Command::new(bin());
    c.env_clear()
        .envs(common::os_env())
        .env("HOME", sb.home())
        .env("PATH", std::env::var("PATH").unwrap())
        .current_dir(sb.proj())
        .args(["hook", "agent-limit"])
        .args(extra)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in env {
        c.env(k, v);
    }
    let mut ch = c.spawn().unwrap();
    let mut stdin = ch.stdin.take().unwrap();
    let data = input.to_string();
    let w = std::thread::spawn(move || {
        let _ = stdin.write_all(data.as_bytes());
    });
    let out = ch.wait_with_output().unwrap();
    let _ = w.join();
    (out.status.code().unwrap(), so(&out))
}

fn hook(sb: &Sb, v: Value) -> (i32, String) {
    hook_in(sb, &v.to_string(), &[], &[])
}

fn pre(sid: &str, id: &str, model: &str) -> Value {
    json!({"hook_event_name":"PreToolUse","session_id":sid,"tool_name":"Agent",
           "tool_use_id":id,"tool_input":{"model":model},"model":"claude-sonnet-5-5"})
}

fn denied(out: &str) -> bool {
    out.contains("\"permissionDecision\":\"deny\"")
}

fn sb_with(limits: &str) -> Sb {
    let sb = Sb::new();
    sb.write(&sb.home().join(".claude/kanban-kit/limits.json"), limits);
    sb
}

fn state(sb: &Sb, sid: &str) -> Option<Value> {
    let p = sb
        .home()
        .join(format!(".claude/kanban-kit/agents/{sid}.json"));
    std::fs::read_to_string(p)
        .ok()
        .map(|t| serde_json::from_str(&t).unwrap())
}

#[test]
fn over_the_limit_is_denied_at_once_with_what_to_do_and_other_models_still_fit() {
    let sb = sb_with("{\"models\":{\"opus\":2,\"sonnet\":3},\"total\":4}");
    assert_eq!(hook(&sb, pre("s", "t1", "opus")), (0, String::new()));
    assert_eq!(
        hook(&sb, pre("s", "t2", "claude-opus-5-5[1m]")),
        (0, String::new())
    );
    let (code, out) = hook(&sb, pre("s", "t3", "opus"));
    assert_eq!(code, 0);
    assert!(
        denied(&out) && out.contains("2 of 2 opus") && out.contains("sonnet"),
        "{out}"
    );
    assert!(!out.contains("\"allow\""));
    assert_eq!(hook(&sb, pre("s", "t4", "sonnet")), (0, String::new()));
    assert_eq!(hook(&sb, pre("s", "t5", "haiku")), (0, String::new()));
    let (_, out) = hook(&sb, pre("s", "t6", "haiku"));
    assert!(denied(&out) && out.contains("4 of 4"), "{out}"); // total
    assert_eq!(
        state(&sb, "s").unwrap()["slots"].as_object().unwrap().len(),
        4
    );
}

#[test]
fn no_limits_file_means_no_limit_and_nothing_is_written() {
    let sb = Sb::new();
    for i in 0..5 {
        assert_eq!(
            hook(&sb, pre("s", &format!("t{i}"), "opus")),
            (0, String::new())
        );
    }
    assert!(!sb.home().join(".claude/kanban-kit").exists());
}

#[test]
fn zero_means_not_allowed_and_a_bad_limits_file_allows_and_logs() {
    let sb = sb_with("{\"models\":{\"haiku\":0}}");
    let (_, out) = hook(&sb, pre("s", "t1", "haiku"));
    assert!(denied(&out) && out.contains("not allowed"), "{out}");
    sb.write(&sb.home().join(".claude/kanban-kit/limits.json"), "{bad");
    assert_eq!(hook(&sb, pre("s", "t2", "haiku")), (0, String::new()));
    assert!(sb
        .read(&sb.home().join(".claude/kanban-kit/hook.log"))
        .contains("limits.json"));
    for bad in [
        "{\"total\":-1}",
        "{\"models\":{\"opus\":1000000000}}",
        "[]",
        "{\"total\":\"2\"}",
    ] {
        sb.write(&sb.home().join(".claude/kanban-kit/limits.json"), bad);
        assert_eq!(
            hook(&sb, pre("s", "t3", "opus")),
            (0, String::new()),
            "{bad}"
        );
    }
}

#[test]
fn sessions_do_not_share_slots_and_the_end_of_a_session_frees_its_own() {
    let sb = sb_with("{\"total\":1}");
    assert_eq!(hook(&sb, pre("a", "t1", "opus")).1, "");
    assert_eq!(hook(&sb, pre("b", "t1", "opus")).1, "");
    assert!(denied(&hook(&sb, pre("a", "t2", "opus")).1));
    hook(
        &sb,
        json!({"hook_event_name":"SessionEnd","session_id":"a"}),
    );
    assert!(state(&sb, "a").is_none() && state(&sb, "b").is_some());
    assert_eq!(hook(&sb, pre("a", "t3", "opus")).1, "");
}

#[test]
fn releases_follow_the_rules() {
    let sb = sb_with("{\"total\":2}");
    hook(&sb, pre("s", "t1", "opus"));
    hook(&sb, pre("s", "t2", "opus"));
    // foreground finished: Post without async_launched frees it
    hook(
        &sb,
        json!({"hook_event_name":"PostToolUse","session_id":"s","tool_name":"Agent",
        "tool_use_id":"t1","tool_response":{"status":"completed"}}),
    );
    assert_eq!(
        state(&sb, "s").unwrap()["slots"].as_object().unwrap().len(),
        1
    );
    // background: Post binds the agent id and the real model
    hook(
        &sb,
        json!({"hook_event_name":"PostToolUse","session_id":"s","tool_name":"Agent",
        "tool_use_id":"t2","tool_response":{"status":"async_launched","agentId":"a1","resolvedModel":"claude-haiku-5-5"}}),
    );
    let st = state(&sb, "s").unwrap();
    assert_eq!(st["slots"]["t2"]["agent_id"], "a1");
    assert_eq!(st["slots"]["t2"]["family"], "haiku");
    // a turn boundary does not free a bound background slot
    hook(
        &sb,
        json!({"hook_event_name":"UserPromptSubmit","session_id":"s"}),
    );
    assert!(state(&sb, "s").is_some());
    // an unknown agent id frees nothing
    hook(
        &sb,
        json!({"hook_event_name":"SubagentStop","session_id":"s","agent_id":"zzz"}),
    );
    assert!(state(&sb, "s").is_some());
    // the right one frees it; the file goes away when empty; a second stop is harmless
    for _ in 0..2 {
        hook(
            &sb,
            json!({"hook_event_name":"SubagentStop","session_id":"s","agent_id":"a1"}),
        );
    }
    // no slot is left (a note about the unknown stop id may stay for a few minutes)
    assert!(state(&sb, "s").is_none_or(|v| v["slots"].as_object().unwrap().is_empty()));
}

#[test]
fn a_spawn_that_never_got_its_post_is_freed_at_the_next_turn_and_stale_slots_expire() {
    let sb = sb_with("{\"total\":1,\"stale_after_minutes\":5}");
    hook(&sb, pre("s", "t1", "opus"));
    assert!(denied(&hook(&sb, pre("s", "t2", "opus")).1));
    hook(&sb, json!({"hook_event_name":"Stop","session_id":"s"}));
    assert_eq!(hook(&sb, pre("s", "t3", "opus")).1, "");
    // age the slot past the limit by editing the state file
    let p = sb.home().join(".claude/kanban-kit/agents/s.json");
    let t = sb.read(&p).replace(
        &format!("\"t\":{}", state(&sb, "s").unwrap()["slots"]["t3"]["t"]),
        "\"t\":1000",
    );
    sb.write(&p, &t);
    assert_eq!(hook(&sb, pre("s", "t4", "opus")).1, "");
}

#[test]
fn model_resolution_order() {
    let sb = sb_with("{\"models\":{\"opus\":0,\"haiku\":0}}");
    // the call's model beats the parent's
    let mut v = pre("s", "t1", "sonnet");
    v["model"] = json!("opus");
    assert_eq!(hook(&sb, v).1, "");
    // no model in the call: an agent file (found by its name:, not its file name) is used
    sb.write(
        &sb.home().join(".claude/agents/file-name.md"),
        "---\nname: reviewer-x\nmodel: haiku\n---\nb\n",
    );
    let call = |sid: &str, id: &str, agent: &str, parent: &str| {
        json!({"hook_event_name":"PreToolUse","session_id":sid,"tool_name":"Agent",
               "tool_use_id":id,"tool_input":{"subagent_type":agent},"model":parent})
    };
    assert!(denied(
        &hook(&sb, call("s", "t2", "reviewer-x", "sonnet")).1
    ));
    // a project agent of the same name beats the user one
    sb.write(
        &sb.proj().join(".claude/agents/p.md"),
        "---\nname: reviewer-x\nmodel: sonnet\n---\nb\n",
    );
    let out = hook_in(
        &sb,
        &call("s", "t3", "reviewer-x", "opus").to_string(),
        &[],
        &[("CLAUDE_PROJECT_DIR", sb.proj().to_str().unwrap())],
    );
    assert_eq!(out.1, "");
    // no file: the parent's model; `inherit` in the file falls through to it
    assert!(denied(
        &hook(&sb, call("s", "t4", "general-purpose", "claude-opus-5-5")).1
    ));
    sb.write(
        &sb.home().join(".claude/agents/file-name.md"),
        "---\nname: reviewer-x\nmodel: inherit\n---\nb\n",
    );
    assert!(denied(&hook(&sb, call("s", "t5", "reviewer-x", "opus")).1));
    // env: used when the call and file say nothing; FORCE beats the call
    let c = call("s", "t6", "general-purpose", "sonnet").to_string();
    let (_, o) = hook_in(&sb, &c, &[], &[("CLAUDE_CODE_SUBAGENT_MODEL", "haiku")]);
    assert!(denied(&o), "{o}");
    let (_, o) = hook_in(
        &sb,
        &pre("s", "t7", "sonnet").to_string(),
        &[],
        &[
            ("CLAUDE_CODE_SUBAGENT_MODEL", "haiku"),
            ("CLAUDE_CODE_SUBAGENT_MODEL_FORCE", "1"),
        ],
    );
    assert!(denied(&o), "{o}");
}

#[test]
fn model_names_are_sorted_into_families() {
    use kit_core::limits::family;
    for (raw, want) in [
        ("opus", "opus"),
        ("Opus", "opus"),
        ("claude-opus-5-5[1m]", "opus"),
        ("us.anthropic.claude-sonnet-5-5-v1:0", "sonnet"),
        ("claude-haiku-5-5@20260101", "haiku"),
        ("opusplan", "opus"),
        ("claude-fable-5-2", "fable"),
        ("gpt-4", "other"),
        ("", "other"),
    ] {
        assert_eq!(family(raw), want, "{raw}");
    }
}

#[test]
fn an_unknown_model_counts_only_in_the_total_and_is_named_in_the_message() {
    let sb = sb_with("{\"total\":1,\"models\":{\"opus\":5}}");
    assert_eq!(hook(&sb, pre("s", "t1", "weird-model-x")).1, "");
    let (_, out) = hook(&sb, pre("s", "t2", "weird-model-x"));
    assert!(denied(&out) && out.contains("1 of 1"), "{out}");
}

#[test]
fn hostile_and_broken_input_exits_0_prints_nothing_and_writes_nothing() {
    let sb = sb_with("{\"total\":0}");
    let big = "x".repeat(9 * 1024 * 1024);
    let mut inputs: Vec<String> = vec![
        "".into(),
        "not json".into(),
        "[]".into(),
        "{}".into(),
        big,
        pre("../../evil", "t", "opus").to_string(),
        pre("", "t", "opus").to_string(),
        pre(&"a".repeat(129), "t", "opus").to_string(),
        pre("a/b", "t", "opus").to_string(),
    ];
    let mut other = pre("s", "t", "opus");
    other["tool_name"] = json!("AgentX");
    inputs.push(other.to_string());
    let mut other = pre("s", "t", "opus");
    other["tool_name"] = json!("mcp__x__Agent");
    inputs.push(other.to_string());
    let mut other = pre("s", "t", "opus");
    other["hook_event_name"] = json!("Whatever");
    inputs.push(other.to_string());
    inputs.push(
        json!({"hook_event_name":"PreToolUse","session_id":"s","tool_name":"Agent"}).to_string(),
    );
    for i in &inputs {
        let (code, out) = hook_in(&sb, i, &[], &[]);
        assert_eq!(
            (code, out.as_str()),
            (0, ""),
            "input starting {:?}",
            &i[..i.len().min(60)]
        );
    }
    assert!(!sb.home().join(".claude/kanban-kit/agents").exists());
    assert!(!sb.home().join(".claude/settings.json").exists());
    // bad arguments after the subcommand do not make it fail
    assert_eq!(
        hook_in(&sb, "", &["--no-such-flag", "x"], &[]),
        (0, String::new())
    );
    let o = Command::new(bin())
        .args(["hook"])
        .env("HOME", sb.home())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(0));
}

#[test]
fn ten_parallel_spawns_reserve_exactly_the_limit() {
    let sb = sb_with("{\"models\":{\"opus\":2}}");
    let mut kids = Vec::new();
    for i in 0..10 {
        let input = pre("par", &format!("t{i}"), "opus").to_string();
        let mut ch = Command::new(bin())
            .env_clear()
            .envs(common::os_env())
            .env("HOME", sb.home())
            .args(["hook", "agent-limit"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        ch.stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        kids.push(ch);
    }
    let denials = kids
        .into_iter()
        .map(|k| k.wait_with_output().unwrap())
        .filter(|o| denied(&so(o)))
        .count();
    assert_eq!(denials, 8);
    assert_eq!(
        state(&sb, "par").unwrap()["slots"]
            .as_object()
            .unwrap()
            .len(),
        2
    );
}

#[cfg(unix)]
#[test]
fn a_symlinked_state_folder_is_not_followed() {
    #[cfg(unix)]
    {
        let sb = sb_with("{\"total\":0}");
        let elsewhere = sb.home().join("elsewhere");
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, sb.home().join(".claude/kanban-kit/agents"))
            .unwrap();
        assert_eq!(hook(&sb, pre("s", "t", "opus")), (0, String::new()));
        assert_eq!(std::fs::read_dir(&elsewhere).unwrap().count(), 0);
    }
}

// ---- the bundle and the commands --------------------------------------------------------

fn install(sb: &Sb) {
    let bin_path = bin();
    sb.ok(&[
        "install",
        "limit-agents",
        "--scope",
        "user",
        "--hook-command",
        bin_path,
    ]);
}

#[test]
fn install_adds_seven_hooks_and_uninstall_removes_only_them_and_the_state() {
    let sb = Sb::new();
    let own = "{\n  \"hooks\": {\"Stop\": [{\"hooks\": [{\"type\": \"command\", \"command\": \"echo mine\"}]}]}\n}\n";
    sb.write(&sb.user_settings(), own);
    install(&sb);
    let v: Value = serde_json::from_str(&sb.read(&sb.user_settings())).unwrap();
    for ev in [
        "PreToolUse",
        "PostToolUse",
        "SubagentStop",
        "Stop",
        "UserPromptSubmit",
        "SessionStart",
        "SessionEnd",
    ] {
        let groups = v["hooks"][ev].as_array().unwrap_or_else(|| panic!("{ev}"));
        let ours = groups
            .iter()
            .filter(|g| {
                g["hooks"][0]["command"]
                    .as_str()
                    .unwrap()
                    .contains("hook agent-limit")
            })
            .count();
        assert_eq!(ours, 1, "{ev}");
    }
    let pre = &v["hooks"]["PreToolUse"][0];
    assert_eq!(pre["matcher"], "Agent");
    assert_eq!(pre["hooks"][0]["timeout"], 5);
    assert_eq!(v["hooks"]["Stop"][0]["hooks"][0]["command"], "echo mine");
    sb.ok(&["limits", "--opus", "1"]);
    let sb_hook = pre_state(&sb);
    assert!(sb_hook);
    let out = sb.ok(&["uninstall", "limit-agents", "--scope", "user"]);
    assert!(
        out.contains("removed 1 session state") && out.contains("restart"),
        "{out}"
    );
    assert_eq!(sb.read(&sb.user_settings()), own);
    assert!(
        sb.home().join(".claude/kanban-kit/limits.json").exists(),
        "limits are kept"
    );
    assert!(!sb.home().join(".claude/kanban-kit/agents").exists());
}

fn pre_state(sb: &Sb) -> bool {
    hook(sb, pre("sess1", "t", "opus")).0 == 0 && state(sb, "sess1").is_some()
}

#[test]
fn limits_shows_sets_clears_and_refuses_bad_values() {
    let sb = Sb::new();
    let out = sb.ok(&["limits"]);
    assert!(
        out.contains("none set") && out.contains("not installed"),
        "{out}"
    );
    let o = sb.ok(&[
        "limits",
        "--opus",
        "2",
        "--total",
        "6",
        "--stale-minutes",
        "30",
    ]);
    assert!(o.contains("not installed yet"), "{o}");
    let t = sb.read(&sb.home().join(".claude/kanban-kit/limits.json"));
    let v: Value = serde_json::from_str(&t).unwrap();
    assert_eq!(
        (
            v["models"]["opus"].as_u64(),
            v["total"].as_u64(),
            v["stale_after_minutes"].as_u64()
        ),
        (Some(2), Some(6), Some(30))
    );
    sb.ok(&["limits", "--opus", "none", "--haiku", "0"]);
    let v: Value =
        serde_json::from_str(&sb.read(&sb.home().join(".claude/kanban-kit/limits.json"))).unwrap();
    assert!(v["models"].get("opus").is_none() && v["models"]["haiku"] == 0 && v["total"] == 6);
    for bad in [
        vec!["--opus", "101"],
        vec!["--opus", "-1"],
        vec!["--total", "x"],
        vec!["--stale-minutes", "2"],
        vec!["--off", "--opus", "1"],
    ] {
        let mut a = vec!["limits"];
        a.extend(bad.iter());
        assert_eq!(sb.run(&a).status.code(), Some(2), "{bad:?}");
    }
    let before = sb.read(&sb.home().join(".claude/kanban-kit/limits.json"));
    sb.ok(&["limits", "--total", "3", "--dry-run"]);
    assert_eq!(
        sb.read(&sb.home().join(".claude/kanban-kit/limits.json")),
        before
    );
    sb.ok(&["limits", "--off"]);
    assert!(!sb.home().join(".claude/kanban-kit/limits.json").exists());
    sb.ok(&["limits", "--recommended"]);
    assert!(sb
        .read(&sb.home().join(".claude/kanban-kit/limits.json"))
        .contains("\"sonnet\": 4"));
}

#[test]
fn the_limits_tab_stages_changes_and_writes_them_after_the_diff() {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use kit_cli::tui::App;
    use kit_core::{Engine, Env, Scope};
    let sb = Sb::new();
    let mut a = App::new(Engine::new(Env::new(sb.home(), &sb.proj())), Scope::User);
    let k = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
    a.on_key(KeyEvent::new(KeyCode::BackTab, KeyModifiers::NONE));
    a.on_key(KeyEvent::new(KeyCode::BackTab, KeyModifiers::NONE));
    a.on_key(KeyEvent::new(KeyCode::BackTab, KeyModifiers::NONE));
    a.on_key(KeyEvent::new(KeyCode::BackTab, KeyModifiers::NONE));
    assert_eq!(a.tab, 6);
    a.on_key(k('+')); // opus: no limit -> 1 (never straight to 0 = not allowed)
    assert_eq!(a.pending_count(), 1);
    assert_eq!(a.limits_now().models.get("opus"), Some(&1));
    a.on_key(k('-')); // 0 = not allowed
    assert_eq!(a.limits_now().models.get("opus"), Some(&0));
    a.on_key(k('-')); // back to no limit = what is on disk
    assert_eq!(a.pending_count(), 0);
    a.on_key(k('r'));
    assert_eq!(a.limits_now().total, Some(6));
    a.on_key(k('w'));
    a.on_key(k('y'));
    let v: Value =
        serde_json::from_str(&sb.read(&sb.home().join(".claude/kanban-kit/limits.json"))).unwrap();
    assert_eq!(v["models"]["sonnet"], 4);
    assert_eq!(a.pending_count(), 0);
}

#[test]
fn a_caller_that_never_closes_stdin_does_not_hang_the_hook() {
    let sb = sb_with("{\"total\":1}");
    let mut ch = Command::new(bin())
        .env_clear()
        .envs(common::os_env())
        .env("HOME", sb.home())
        .args(["hook", "agent-limit"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let _keep_open = ch.stdin.take().unwrap();
    let start = std::time::Instant::now();
    let out = ch.wait_with_output().unwrap();
    assert!(start.elapsed().as_secs() < 8);
    assert_eq!((out.status.code(), so(&out).as_str()), (Some(0), ""));
}

#[test]
fn off_and_recommended_repair_a_broken_limits_file_but_show_and_set_explain() {
    let sb = Sb::new();
    let p = sb.home().join(".claude/kanban-kit/limits.json");
    sb.write(&p, "{bad");
    let e = sb.fail(&["limits", "--opus", "1"]);
    assert!(e.contains("--off") && e.contains("--recommended"), "{e}");
    sb.ok(&["limits", "--recommended"]);
    assert!(sb.read(&p).contains("\"total\": 6"));
    sb.write(&p, "{bad");
    sb.ok(&["limits", "--off"]);
    assert!(!p.exists());
}

// ---- regressions from the final review ------------------------------------------------------

#[cfg(unix)]
#[test]
fn a_binary_that_does_not_handle_the_hook_is_refused_before_anything_is_written() {
    use std::os::unix::fs::PermissionsExt;
    let sb = Sb::new();
    let old = sb.home().join("old-kanban-kit");
    sb.write(&old, "#!/bin/sh\necho 'unknown subcommand' >&2\nexit 2\n");
    std::fs::set_permissions(&old, std::fs::Permissions::from_mode(0o755)).unwrap();
    let o = sb.run(&[
        "install",
        "limit-agents",
        "--scope",
        "user",
        "--hook-command",
        old.to_str().unwrap(),
    ]);
    assert_eq!(o.status.code(), Some(2), "{}", se(&o));
    assert!(se(&o).contains("older kanban-kit"), "{}", se(&o));
    assert!(!sb.user_settings().exists());
}

#[test]
fn the_installed_command_swallows_a_failing_binary() {
    let sb = Sb::new();
    install(&sb);
    let v: Value = serde_json::from_str(&sb.read(&sb.user_settings())).unwrap();
    let cmd = v["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    assert!(cmd.ends_with("hook agent-limit || true"), "{cmd}");
}

#[test]
fn plugin_agents_count_in_the_total_only() {
    let sb = sb_with("{\"models\":{\"opus\":0},\"total\":2}");
    let call = |id: &str| {
        json!({"hook_event_name":"PreToolUse","session_id":"s","tool_name":"Agent",
               "tool_use_id":id,"tool_input":{"subagent_type":"someplugin:reviewer"},"model":"opus"})
    };
    assert_eq!(hook(&sb, call("t1")).1, "");
    assert_eq!(hook(&sb, call("t2")).1, "");
    assert!(denied(&hook(&sb, call("t3")).1));
}

#[test]
fn a_refusal_only_suggests_cheaper_models() {
    let sb = sb_with("{\"models\":{\"haiku\":1,\"sonnet\":1,\"opus\":1}}");
    hook(&sb, pre("s", "t1", "haiku"));
    hook(&sb, pre("s", "t2", "sonnet"));
    hook(&sb, pre("s", "t3", "opus"));
    let (_, h) = hook(&sb, pre("s", "t4", "haiku"));
    assert!(
        denied(&h) && !h.contains("opus (") && !h.contains("\"sonnet\"") && !h.contains("\"opus\""),
        "{h}"
    );
    let (_, o) = hook(&sb, pre("s", "t5", "opus"));
    assert!(!o.contains("\"fable\""), "{o}");
}

#[test]
fn a_stop_that_arrives_before_the_bind_does_not_leave_a_slot_behind() {
    let sb = sb_with("{\"total\":1}");
    hook(&sb, pre("s", "t1", "opus"));
    hook(
        &sb,
        json!({"hook_event_name":"SubagentStop","session_id":"s","agent_id":"a9"}),
    );
    hook(
        &sb,
        json!({"hook_event_name":"PostToolUse","session_id":"s","tool_name":"Agent",
        "tool_use_id":"t1","tool_response":{"status":"async_launched","agentId":"a9"}}),
    );
    assert_eq!(
        hook(&sb, pre("s", "t2", "opus")).1,
        "",
        "the finished agent still holds a slot"
    );
}

#[cfg(unix)]
#[test]
fn a_limits_file_that_is_a_fifo_does_not_hang_the_hook() {
    let sb = Sb::new();
    let p = sb.home().join(".claude/kanban-kit/limits.json");
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    let c = std::ffi::CString::new(p.to_str().unwrap()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
    let start = std::time::Instant::now();
    assert_eq!(hook(&sb, pre("s", "t", "opus")), (0, String::new()));
    assert!(start.elapsed().as_secs() < 3);
}

#[test]
fn uninstall_with_json_still_removes_the_session_state() {
    let sb = Sb::new();
    install(&sb);
    sb.ok(&["limits", "--total", "3"]);
    hook(&sb, pre("sess9", "t", "opus"));
    assert!(state(&sb, "sess9").is_some());
    let v = sb.json(&["uninstall", "limit-agents", "--scope", "user", "--json"]);
    assert_eq!(v["action"], "uninstall");
    assert!(state(&sb, "sess9").is_none());
}

#[test]
fn the_limits_tab_ignores_filter_sort_and_toggle_keys_and_refuses_to_edit_a_broken_file() {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use kit_cli::tui::{App, Mode};
    use kit_core::{Engine, Env, Scope};
    let sb = Sb::new();
    let mut a = App::new(Engine::new(Env::new(sb.home(), &sb.proj())), Scope::User);
    let k = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
    a.on_key(KeyEvent::new(KeyCode::BackTab, KeyModifiers::NONE));
    a.on_key(KeyEvent::new(KeyCode::BackTab, KeyModifiers::NONE));
    a.on_key(KeyEvent::new(KeyCode::BackTab, KeyModifiers::NONE));
    a.on_key(KeyEvent::new(KeyCode::BackTab, KeyModifiers::NONE));
    for c in ['/', 's', ' '] {
        a.on_key(k(c));
        assert!(matches!(a.mode, Mode::List), "{c}");
    }
    sb.write(&sb.home().join(".claude/kanban-kit/limits.json"), "{bad");
    a.on_key(k('+'));
    assert!(matches!(a.mode, Mode::Message(_)));
    assert_eq!(a.pending_count(), 0);
    a.on_key(k('x')); // closes the message
    a.on_key(k('r')); // the way out: replace it
    assert_eq!(a.pending_count(), 1);
}

// ---- limits of one project ---------------------------------------------------------------

fn pre_in(cwd: &std::path::Path, sid: &str, id: &str, model: &str) -> Value {
    let mut v = pre(sid, id, model);
    v["cwd"] = json!(cwd.to_string_lossy());
    v
}

fn project_limits(sb: &Sb, text: &str) {
    sb.write(&sb.proj().join(".claude/kanban-kit/limits.json"), text);
}

#[test]
fn a_project_with_its_own_limits_file_uses_it_instead_of_the_users() {
    let sb = sb_with("{\"total\":1}");
    project_limits(&sb, "{\"total\":3}");
    let proj = sb.proj();
    // inside the project the project's file rules: three fit, the fourth is refused
    for i in 1..=3 {
        let (c, o) = hook(&sb, pre_in(&proj, "s", &format!("t{i}"), "sonnet"));
        assert_eq!((c, o.as_str()), (0, ""), "spawn {i}");
    }
    let (_, out) = hook(&sb, pre_in(&proj, "s", "t4", "sonnet"));
    assert!(denied(&out) && out.contains("3 of 3"), "{out}");
    // a session elsewhere (no project file above it) still gets the user's limit of 1
    let other = sb.home().join("elsewhere");
    std::fs::create_dir_all(&other).unwrap();
    assert_eq!(hook(&sb, pre_in(&other, "o", "u1", "sonnet")).1, "");
    let (_, out) = hook(&sb, pre_in(&other, "o", "u2", "sonnet"));
    assert!(denied(&out) && out.contains("1 of 1"), "{out}");
}

#[test]
fn the_nearest_project_limits_file_above_the_working_folder_is_used() {
    let sb = sb_with("{\"total\":1}");
    project_limits(&sb, "{\"total\":2}");
    let deep = sb.proj().join("a/b");
    std::fs::create_dir_all(&deep).unwrap();
    assert_eq!(hook(&sb, pre_in(&deep, "s", "t1", "haiku")).1, "");
    assert_eq!(hook(&sb, pre_in(&deep, "s", "t2", "haiku")).1, "");
    let (_, out) = hook(&sb, pre_in(&deep, "s", "t3", "haiku"));
    assert!(denied(&out) && out.contains("2 of 2"), "{out}");
}

#[test]
fn an_empty_project_file_means_no_limit_there_even_when_the_user_has_one() {
    let sb = sb_with("{\"total\":1}");
    project_limits(&sb, "{\"version\":1}\n");
    let proj = sb.proj();
    for i in 1..=3 {
        assert_eq!(
            hook(&sb, pre_in(&proj, "s", &format!("t{i}"), "opus")).1,
            "",
            "spawn {i}"
        );
    }
}

#[test]
fn a_broken_project_file_limits_nothing_and_does_not_fall_back_to_the_users() {
    let sb = sb_with("{\"total\":1}");
    project_limits(&sb, "{bad");
    let proj = sb.proj();
    assert_eq!(hook(&sb, pre_in(&proj, "s", "t1", "sonnet")).1, "");
    assert_eq!(hook(&sb, pre_in(&proj, "s", "t2", "sonnet")).1, "");
}

#[test]
fn limits_project_writes_the_projects_own_file_starting_from_the_users_values() {
    let sb = Sb::new();
    sb.ok(&["limits", "--total", "5"]);
    let user = sb.home().join(".claude/kanban-kit/limits.json");
    let user_before = sb.read(&user);
    let o = sb.ok(&["limits", "--project", "--opus", "1"]);
    assert!(o.contains("commit it to share"), "{o}");
    let proj_file = sb.proj().join(".claude/kanban-kit/limits.json");
    let p: Value = serde_json::from_str(&sb.read(&proj_file)).unwrap();
    assert_eq!(p["total"], 5, "started from the user's total");
    assert_eq!(p["models"]["opus"], 1);
    assert_eq!(sb.read(&user), user_before, "the user's file is untouched");
    // showing says which one applies
    let shown = sb.ok(&["limits", "--project"]);
    assert!(
        shown.contains("this project") && shown.contains("opus 1"),
        "{shown}"
    );
    let j = sb.json(&["limits", "--project", "--json"]);
    assert_eq!(j["scope"], "project");
    assert_eq!(j["own_file"], true);
}

#[test]
fn limits_without_project_still_changes_only_the_users_file() {
    let sb = Sb::new();
    sb.ok(&["limits", "--opus", "2"]);
    assert!(sb.home().join(".claude/kanban-kit/limits.json").is_file());
    assert!(!sb.proj().join(".claude/kanban-kit/limits.json").exists());
    // a project without its own file says that the user's apply
    let shown = sb.ok(&["limits", "--project"]);
    assert!(
        shown.contains("none of its own") && shown.contains("opus 2"),
        "{shown}"
    );
}

#[test]
fn limits_project_off_deletes_only_the_projects_file() {
    let sb = Sb::new();
    sb.ok(&["limits", "--total", "5"]);
    sb.ok(&["limits", "--project", "--total", "2"]);
    let proj_file = sb.proj().join(".claude/kanban-kit/limits.json");
    assert!(proj_file.is_file());
    sb.ok(&["limits", "--project", "--off"]);
    assert!(!proj_file.exists());
    assert!(sb.home().join(".claude/kanban-kit/limits.json").is_file());
    let shown = sb.ok(&["limits", "--project"]);
    assert!(
        shown.contains("none of its own") && shown.contains("total 5"),
        "{shown}"
    );
}

#[test]
fn the_limits_tab_in_project_scope_edits_the_projects_file_and_x_drops_it() {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use kit_cli::tui::App;
    use kit_core::{Engine, Env, Scope};
    let sb = Sb::new();
    sb.ok(&["limits", "--total", "5"]);
    let user = sb.home().join(".claude/kanban-kit/limits.json");
    let user_before = sb.read(&user);
    let mut a = App::new(Engine::new(Env::new(sb.home(), &sb.proj())), Scope::Project);
    let k = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
    let tab = || KeyEvent::new(KeyCode::BackTab, KeyModifiers::NONE);
    a.on_key(tab());
    a.on_key(tab());
    a.on_key(tab());
    a.on_key(tab()); // Inbox is last, then Jobs, Bundles, Limits
    assert_eq!(a.tab, 6);
    a.on_key(k('+')); // opus: no limit -> 1
    assert_eq!(a.pending_count(), 1);
    a.on_key(k('w'));
    a.on_key(k('y'));
    a.on_key(k('x')); // dismiss the "saved" message
    let proj_file = sb.proj().join(".claude/kanban-kit/limits.json");
    let p: Value = serde_json::from_str(&sb.read(&proj_file)).unwrap();
    assert_eq!(
        (p["total"].as_u64(), p["models"]["opus"].as_u64()),
        (Some(5), Some(1))
    );
    assert_eq!(sb.read(&user), user_before, "the user's file is untouched");
    // X stages the removal of the project's file; w, y writes it
    a.on_key(k('X'));
    assert_eq!(a.pending_count(), 1);
    a.on_key(k('w'));
    a.on_key(k('y'));
    assert!(!proj_file.exists());
    assert_eq!(sb.read(&user), user_before);
}

fn post_agent(sid: &str, tool_use: &str, agent: &str) -> Value {
    json!({"hook_event_name":"PostToolUse","session_id":sid,"tool_name":"Agent",
    "tool_use_id":tool_use,"tool_response":{"status":"async_launched","agentId":agent,"resolvedModel":"claude-sonnet-5-5"}})
}

fn task_stop(sid: &str, task: &str, kind: &str) -> Value {
    json!({"hook_event_name":"PostToolUse","session_id":sid,"tool_name":"TaskStop",
    "tool_use_id":"stop1","tool_input":{"task_id":task},
    "tool_response":{"message":"Successfully stopped task","task_id":task,"task_type":kind}})
}

fn full_of_sonnet(sb: &Sb) {
    for (t, a) in [("t1", "a1"), ("t2", "a2"), ("t3", "a3")] {
        assert!(!denied(&hook(sb, pre("s", t, "sonnet")).1));
        hook(sb, post_agent("s", t, a));
    }
    assert!(denied(&hook(sb, pre("s", "t4", "sonnet")).1));
}

/// KAK-40: TaskStop on a background agent fires PostToolUse(TaskStop) and no SubagentStop.
#[test]
fn stopping_a_background_agent_with_taskstop_frees_its_slot() {
    let sb = sb_with("{\"models\":{\"sonnet\":3}}");
    full_of_sonnet(&sb);
    hook(&sb, task_stop("s", "a1", "local_agent"));
    assert!(!denied(&hook(&sb, pre("s", "t5", "sonnet")).1));
    // only that one slot went: the limit holds again at 3
    hook(&sb, post_agent("s", "t5", "a5"));
    assert!(denied(&hook(&sb, pre("s", "t6", "sonnet")).1));
    // the real SubagentStop of an agent already freed by TaskStop is harmless
    hook(
        &sb,
        json!({"hook_event_name":"SubagentStop","session_id":"s","agent_id":"a1"}),
    );
    assert_eq!(
        state(&sb, "s").unwrap()["slots"].as_object().unwrap().len(),
        3
    );
}

#[test]
fn taskstop_of_something_else_or_an_unknown_id_frees_nothing() {
    let sb = sb_with("{\"models\":{\"sonnet\":3}}");
    full_of_sonnet(&sb);
    hook(&sb, task_stop("s", "a1", "local_bash"));
    hook(&sb, task_stop("s", "nope", "local_agent"));
    hook(
        &sb,
        json!({"hook_event_name":"PostToolUse","session_id":"s","tool_name":"TaskStop",
        "tool_use_id":"x","tool_response":"garbage"}),
    );
    assert!(denied(&hook(&sb, pre("s", "t7", "sonnet")).1));
    assert_eq!(
        state(&sb, "s").unwrap()["slots"].as_object().unwrap().len(),
        3
    );
}

#[test]
fn a_taskstop_in_another_session_frees_nothing_here() {
    let sb = sb_with("{\"models\":{\"sonnet\":3}}");
    full_of_sonnet(&sb);
    hook(&sb, task_stop("other", "a1", "local_agent"));
    assert!(denied(&hook(&sb, pre("s", "t8", "sonnet")).1));
}

#[test]
fn the_installed_post_hook_also_watches_taskstop() {
    let sb = Sb::new();
    install(&sb);
    let v: Value = serde_json::from_str(&sb.read(&sb.user_settings())).unwrap();
    let post = &v["hooks"]["PostToolUse"][0];
    assert_eq!(post["matcher"], "Agent|TaskStop");
}

/// An install made before TaskStop was watched (record and settings say `Agent`) is upgraded by
/// installing again.
#[test]
fn installing_again_upgrades_an_older_post_matcher_to_watch_taskstop() {
    let sb = Sb::new();
    install(&sb);
    let mp = sb.home().join(".claude/kanban-kit/manifest.json");
    let mut m: Value = serde_json::from_str(&sb.read(&mp)).unwrap();
    for r in m["installs"].as_array_mut().unwrap() {
        r["version"] = json!("1.0.0");
        for h in r["hooks"].as_array_mut().unwrap() {
            if h["event"] == "PostToolUse" {
                h["matcher"] = json!("Agent");
            }
        }
    }
    sb.write(&mp, &serde_json::to_string_pretty(&m).unwrap());
    let mut s: Value = serde_json::from_str(&sb.read(&sb.user_settings())).unwrap();
    s["hooks"]["PostToolUse"][0]["matcher"] = json!("Agent");
    sb.write(
        &sb.user_settings(),
        &serde_json::to_string_pretty(&s).unwrap(),
    );
    install(&sb);
    let v: Value = serde_json::from_str(&sb.read(&sb.user_settings())).unwrap();
    assert_eq!(v["hooks"]["PostToolUse"][0]["matcher"], "Agent|TaskStop");
}
