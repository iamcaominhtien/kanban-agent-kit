//! The `no-attribution` bundle: its hook entry, and the hook as Claude Code runs it.
mod common;
use common::*;
use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};

fn install(sb: &Sb) {
    sb.ok(&[
        "install",
        "no-attribution",
        "--scope",
        "user",
        "--hook-command",
        bin(),
    ]);
}

fn settings(sb: &Sb) -> Value {
    serde_json::from_str(&sb.read(&sb.user_settings())).unwrap()
}

/// Run the command string that the install wrote into settings.json, as the harness does.
fn run_installed(sb: &Sb, stdin: &str) -> (i32, String) {
    let cmd = settings(sb)["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap()
        .to_string();
    let mut ch = Command::new("sh")
        .args(["-c", &cmd])
        .env_clear()
        .envs(common::os_env())
        .env("HOME", sb.home())
        .env("PATH", std::env::var("PATH").unwrap())
        .current_dir(sb.proj())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut si = ch.stdin.take().unwrap();
    let data = stdin.to_string();
    let w = std::thread::spawn(move || {
        let _ = si.write_all(data.as_bytes());
    });
    let out = ch.wait_with_output().unwrap();
    let _ = w.join();
    (out.status.code().unwrap(), so(&out))
}

fn bash(cmd: &str) -> String {
    json!({"hook_event_name":"PreToolUse","session_id":"s1","cwd":"/tmp",
           "tool_name":"Bash","tool_input":{"command":cmd}})
    .to_string()
}

#[test]
fn the_bundle_is_listed_installs_one_bash_pre_tool_hook_and_uninstalls_cleanly() {
    let sb = Sb::new();
    let rows = sb.json(&["bundles", "--json"]);
    let b = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["name"] == "no-attribution")
        .expect("no-attribution is not built in");
    assert_eq!(
        (b["hooks"].as_i64(), b["files"].as_i64()),
        (Some(1), Some(0))
    );
    assert_eq!(b["supported"], true);

    install(&sb);
    let s = settings(&sb);
    let pre = &s["hooks"]["PreToolUse"];
    assert_eq!(pre.as_array().unwrap().len(), 1, "{s}");
    assert_eq!(pre[0]["matcher"], "Bash");
    let h = &pre[0]["hooks"][0];
    assert_eq!(h["type"], "command");
    assert!(
        h["command"]
            .as_str()
            .unwrap()
            .ends_with(" hook no-attribution || true"),
        "{h}"
    );

    sb.ok(&["uninstall", "no-attribution", "--scope", "user"]);
    // nothing else was in the file, so it goes with the entry
    let left = std::fs::read_to_string(sb.user_settings()).unwrap_or_default();
    assert!(!left.contains("no-attribution"), "{left}");
}

#[test]
fn it_is_not_offered_on_antigravity_which_has_no_adapter_for_it() {
    let sb = Sb::new();
    let rows = sb.json(&["--agent", "antigravity", "bundles", "--json"]);
    let b = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["name"] == "no-attribution")
        .unwrap();
    assert_eq!(b["supported"], false);
}

#[test]
fn the_installed_command_refuses_a_signed_or_credited_commit_and_exits_0() {
    let sb = Sb::new();
    install(&sb);
    for cmd in [
        "git commit -m 'feat: x' -m 'Co-Authored-By: Claude <noreply@anthropic.com>'",
        "git commit -S -m x",
        "gh pr create --title t --body 'Generated with Claude Code'",
    ] {
        let (code, out) = run_installed(&sb, &bash(cmd));
        assert_eq!(code, 0, "{cmd}");
        let v: Value = serde_json::from_str(out.trim()).unwrap_or_else(|_| panic!("{cmd}: {out}"));
        assert_eq!(
            v["hookSpecificOutput"]["permissionDecision"], "deny",
            "{cmd}"
        );
    }
}

#[test]
fn the_installed_command_says_nothing_for_a_plain_commit_other_tools_and_garbage() {
    let sb = Sb::new();
    install(&sb);
    let other = json!({"tool_name":"Agent","tool_input":{"command":"git commit -S"}}).to_string();
    for input in [
        bash("git commit -m 'feat: x'"),
        bash("cargo test"),
        other,
        "not json".to_string(),
        String::new(),
    ] {
        assert_eq!(run_installed(&sb, &input), (0, String::new()), "{input}");
    }
}
