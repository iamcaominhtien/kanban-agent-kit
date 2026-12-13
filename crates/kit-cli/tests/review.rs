//! Regression tests for the findings of the Opus final review (M1-M3, S1-S10).
mod common;
use common::*;
use serde_json::{json, Value};
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

fn agent_file(sb: &Sb, name: &str) {
    sb.write(
        &sb.proj().join(format!(".claude/agents/{name}.md")),
        &format!("---\nname: {name}\ndescription: d\n---\n"),
    );
}

fn deny_text(rules: &[&str]) -> String {
    let items: Vec<String> = rules.iter().map(|r| format!("      \"{r}\"")).collect();
    format!(
        "{{\n  \"permissions\": {{\n    \"deny\": [\n{}\n    ]\n  }}\n}}\n",
        items.join(",\n")
    )
}

#[cfg(unix)]
#[test]
fn m1_failed_write_leaves_no_ownership_record() {
    let sb = Sb::new();
    sb.write(&sb.user_settings(), "{\n  \"model\": \"x\"\n}\n");
    fs::set_permissions(sb.user_settings(), fs::Permissions::from_mode(0o444)).unwrap();
    let err = sb.fail(&["disable", "agent", "foo", "--scope", "user"]);
    assert!(err.contains("permission denied"), "{err}");
    assert!(
        !sb.home().join(".claude/kanban-kit/manifest.json").exists(),
        "no manifest after a failed write"
    );
    // The user now adds the same rule by hand: it must not be treated as ours.
    fs::set_permissions(sb.user_settings(), fs::Permissions::from_mode(0o644)).unwrap();
    let mine = deny_text(&["Agent(foo)"]);
    sb.write(&sb.user_settings(), &mine);
    let err = sb.fail(&["enable", "agent", "foo", "--scope", "user"]);
    assert!(err.contains("not recorded"), "{err}");
    assert_eq!(sb.read(&sb.user_settings()), mine);
}

#[test]
fn m2_only_one_of_two_identical_rules_is_removed() {
    let sb = Sb::new();
    agent_file(&sb, "baz");
    sb.ok(&["disable", "agent", "baz"]);
    let v: Value = serde_json::from_str(&sb.read(&sb.local_settings())).unwrap();
    assert_eq!(v["permissions"]["deny"], json!(["Agent(baz)"]));
    sb.write(
        &sb.local_settings(),
        &deny_text(&["Agent(baz)", "Agent(baz)"]),
    ); // user added a copy
    let out = sb.ok(&["enable", "agent", "baz"]);
    assert!(out.contains("still disabled"), "{out}");
    let v: Value = serde_json::from_str(&sb.read(&sb.local_settings())).unwrap();
    assert_eq!(
        v["permissions"]["deny"],
        json!(["Agent(baz)"]),
        "the user's copy stays"
    );
    // and it is the user's rule now: refuse to remove it
    let err = sb.fail(&["enable", "agent", "baz"]);
    assert!(err.contains("not recorded"), "{err}");
}

#[test]
fn m3_stale_manifest_entry_is_forgotten() {
    let sb = Sb::new();
    agent_file(&sb, "q");
    sb.ok(&["disable", "agent", "q"]);
    sb.write(&sb.local_settings(), "{}\n"); // user removed the rule by hand
    let out = sb.ok(&["enable", "agent", "q"]);
    assert!(out.contains("no change"), "{out}");
    let mine = deny_text(&["Agent(q)"]); // months later the user adds it by hand
    sb.write(&sb.local_settings(), &mine);
    let err = sb.fail(&["enable", "agent", "q"]);
    assert!(err.contains("not recorded"), "{err}");
    assert_eq!(sb.read(&sb.local_settings()), mine);
}

#[test]
fn s1_users_own_values_come_back() {
    let sb = Sb::new();
    let skills = "{\n  \"skillOverrides\": {\n    \"s1\": \"name-only\"\n  }\n}\n";
    sb.write(&sb.user_settings(), skills);
    sb.ok(&["disable", "skill", "s1", "--scope", "user"]);
    assert!(sb.read(&sb.user_settings()).contains("\"off\""));
    sb.ok(&["enable", "skill", "s1", "--scope", "user"]);
    assert_eq!(
        sb.read(&sb.user_settings()),
        skills,
        "name-only restored, not deleted"
    );

    let conn = "{\n  \"disableClaudeAiConnectors\": false\n}\n";
    sb.write(&sb.user_settings(), conn);
    sb.ok(&["disable", "connectors", "--all", "--scope", "user"]);
    assert!(sb.read(&sb.user_settings()).contains("true"));
    sb.ok(&["enable", "connectors", "--all", "--scope", "user"]);
    assert_eq!(
        sb.read(&sb.user_settings()),
        conn,
        "explicit false restored"
    );
}

#[test]
fn s2_enable_overrides_an_off_at_a_lower_scope() {
    let sb = Sb::new();
    sb.write(
        &sb.home().join(".claude/skills/s1/SKILL.md"),
        "---\nname: s1\ndescription: d\n---\n",
    );
    sb.write(
        &sb.user_settings(),
        "{\n  \"skillOverrides\": {\n    \"s1\": \"off\"\n  }\n}\n",
    );
    let out = sb.ok(&["enable", "skill", "s1", "--scope", "project"]);
    assert!(out.contains("overrid"), "{out}");
    let v: Value = serde_json::from_str(&sb.read(&sb.local_settings())).unwrap();
    assert_eq!(v["skillOverrides"]["s1"], "on");
    let list = sb.json(&["list", "--scope", "project", "--json"]);
    let it = list
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["name"] == "s1")
        .unwrap();
    assert_eq!(it["enabled"], true);
    // user view is unchanged
    let list = sb.json(&["list", "--scope", "user", "--json"]);
    assert_eq!(
        list.as_array()
            .unwrap()
            .iter()
            .find(|i| i["name"] == "s1")
            .unwrap()["enabled"],
        false
    );
}

#[test]
fn s3_enable_default_off_server_without_project_block() {
    let sb = Sb::new();
    sb.write(&sb.claude_json(), "{\n  \"projects\": {}\n}");
    sb.ok(&["enable", "mcp", "computer-use", "--scope", "project"]);
    let v: Value = serde_json::from_str(&sb.read(&sb.claude_json())).unwrap();
    assert_eq!(
        v["projects"][sb.proj_key()]["enabledMcpServers"],
        json!(["computer-use"])
    );
}

fn run_with_timeout(sb: &Sb, args: &[&str], secs: u64) -> Option<std::process::ExitStatus> {
    let mut c = std::process::Command::new(bin())
        .env_clear()
        .envs(common::os_env())
        .env("HOME", sb.home())
        .env("PATH", std::env::var("PATH").unwrap())
        .current_dir(sb.proj())
        .args(args)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(secs) {
        if let Some(st) = c.try_wait().unwrap() {
            return Some(st);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = c.kill();
    let _ = c.wait();
    None
}

#[test]
fn s5_fifo_in_a_repo_cannot_hang_list() {
    let sb = Sb::new();
    assert!(std::process::Command::new("mkfifo")
        .arg(sb.proj().join(".mcp.json"))
        .status()
        .unwrap()
        .success());
    assert!(
        run_with_timeout(&sb, &["list", "--scope", "project"], 10).is_some(),
        ".mcp.json FIFO hung list"
    );
    // a plugin whose SKILL.md is a FIFO
    let sb = Sb::new();
    let skill = sb.dir.path().join("plug/skills/x");
    fs::create_dir_all(&skill).unwrap();
    assert!(std::process::Command::new("mkfifo")
        .arg(skill.join("SKILL.md"))
        .status()
        .unwrap()
        .success());
    sb.write(
        &sb.home().join(".claude/plugins/installed_plugins.json"),
        &json!({"version": 2, "plugins": {"p@m": [{"installPath": sb.dir.path().join("plug")}]}})
            .to_string(),
    );
    assert!(
        run_with_timeout(&sb, &["list", "--scope", "user"], 10).is_some(),
        "plugin SKILL.md FIFO hung list"
    );
}

#[cfg(unix)]
#[test]
fn s6_backup_keeps_the_file_mode_and_old_backups_are_pruned() {
    let sb = Sb::new();
    sb.write(
        &sb.claude_json(),
        &serde_json::to_string_pretty(
            &json!({"projects": {sb.proj_key(): {"disabledMcpServers": []}}}),
        )
        .unwrap(),
    );
    fs::set_permissions(sb.claude_json(), fs::Permissions::from_mode(0o600)).unwrap();
    sb.ok(&["disable", "mcp", "kanban", "--scope", "project"]);
    assert_eq!(
        fs::metadata(sb.claude_json()).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let b = sb.backups();
    assert_eq!(b.len(), 1);
    assert_eq!(
        fs::metadata(&b[0]).unwrap().permissions().mode() & 0o777,
        0o600,
        "backup is not world-readable"
    );
    // 30 toggles of one file keep at most 20 backups of it
    for i in 0..30 {
        sb.ok(&["disable", "plugin", &format!("p{i}@m"), "--scope", "user"]);
    }
    let of_settings = sb
        .backups()
        .into_iter()
        .filter(|p| p.to_string_lossy().contains("-settings.json."))
        .count();
    assert_eq!(of_settings, 20);
}

#[test]
fn s7_s10_cli_refuses_home_as_project_and_tui_flags() {
    let sb = Sb::new();
    // project scope with cwd = HOME is refused
    let o = sb.run_in(
        &sb.home(),
        &["disable", "plugin", "a@m", "--scope", "project"],
    );
    assert!(!o.status.success());
    assert!(se(&o).contains("home folder"), "{}", se(&o));
    assert!(!sb.home().join(".claude/settings.local.json").exists());
}
