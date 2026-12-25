//! `bundles --installed` (KIT-2), run against the bundles built into the binary.
mod common;
use common::{se, so, Sb};
use serde_json::Value;
use std::process::Command;

/// The lines of plain `bundles` that are marked as installed, with their line ends.
fn installed_lines(sb: &Sb, extra: &[&str]) -> String {
    let mut args = vec!["bundles"];
    args.extend_from_slice(extra);
    sb.ok(&args)
        .lines()
        .filter(|l| l.contains(" [installed: "))
        .map(|l| format!("{l}\n"))
        .collect()
}

/// The entries of `bundles --json` with a non-empty `installed` list.
fn installed_entries(sb: &Sb) -> Vec<Value> {
    sb.json(&["bundles", "--json"])
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| !b["installed"].as_array().unwrap().is_empty())
        .cloned()
        .collect()
}

/// The one line printed when nothing is installed.
fn assert_empty_answer(sb: &Sb, args: &[&str], command: &str) {
    let o = sb.run(args);
    assert_eq!(o.status.code(), Some(0), "{}", se(&o));
    let out = so(&o);
    assert_eq!(out.lines().count(), 1, "{out}");
    assert!(out.contains("No bundle"), "{out}");
    assert!(out.contains(&format!("`{command}`")), "{out}");
    assert_eq!(se(&o), "");
}

#[test]
fn nothing_installed_says_so_and_names_the_command() {
    let sb = Sb::new();
    assert_empty_answer(&sb, &["bundles", "--installed"], "kanban-kit bundles");
    assert_empty_answer(
        &sb,
        &["--agent", "antigravity", "bundles", "--installed"],
        "kanban-kit bundles --agent antigravity",
    );
    assert_eq!(
        sb.json(&["bundles", "--installed", "--json"]),
        serde_json::json!([])
    );
}

#[test]
fn both_scopes_are_listed_with_the_lines_of_the_plain_list() {
    let sb = Sb::new();
    sb.ok(&["install", "finish-rule", "--scope", "user"]);
    sb.ok(&["install", "test-scope", "--scope", "project", "--shared"]);

    let out = sb.ok(&["bundles", "--installed"]);
    assert_eq!(out.lines().count(), 2, "{out}");
    assert!(out.starts_with("finish-rule "), "{out}");
    assert!(out.contains("\ntest-scope "), "{out}");
    assert_eq!(out, installed_lines(&sb, &[]));
    assert_eq!(
        sb.json(&["bundles", "--installed", "--json"]),
        Value::Array(installed_entries(&sb))
    );

    sb.ok(&["uninstall", "test-scope", "--scope", "project", "--shared"]);
    let out = sb.ok(&["bundles", "--installed"]);
    assert_eq!(out.lines().count(), 1, "{out}");
    assert!(out.starts_with("finish-rule "), "{out}");
}

#[test]
fn one_bundle_at_both_scopes_is_one_line_that_names_both() {
    let sb = Sb::new();
    sb.ok(&["install", "finish-rule", "--scope", "user"]);
    sb.ok(&["install", "finish-rule", "--scope", "project", "--shared"]);

    let out = sb.ok(&["bundles", "--installed"]);
    assert_eq!(out.lines().count(), 1, "{out}");
    assert!(out.contains("user (") && out.contains("shared ("), "{out}");
    assert_eq!(out, installed_lines(&sb, &[]));
}

#[test]
fn antigravity_lists_its_own_installs() {
    let sb = Sb::new();
    let agent = ["--agent", "antigravity"];
    sb.ok(&[
        "--agent",
        "antigravity",
        "install",
        "ownership",
        "--scope",
        "user",
    ]);

    let out = sb.ok(&["bundles", "--installed", "--agent", "antigravity"]);
    assert_eq!(out.lines().count(), 1, "{out}");
    assert!(out.starts_with("ownership "), "{out}");
    assert_eq!(out, installed_lines(&sb, &agent));
}

#[test]
fn the_hint_keeps_an_explicit_claude_over_the_environment() {
    let sb = Sb::new();
    let o = Command::new(common::bin())
        .env_clear()
        .envs(common::os_env())
        .env("HOME", sb.home())
        .env("KANBAN_KIT_AGENT", "antigravity")
        .current_dir(sb.proj())
        .args(["--agent", "claude", "bundles", "--installed"])
        .output()
        .unwrap();
    assert!(
        so(&o).contains("`kanban-kit bundles --agent claude`"),
        "{}",
        so(&o)
    );
}

#[test]
fn a_damaged_manifest_fails_the_same_with_and_without_the_flag() {
    let sb = Sb::new();
    sb.write(
        &sb.home().join(".claude/kanban-kit/manifest.json"),
        "{broken",
    );
    let plain = sb.run(&["bundles"]);
    let flag = sb.run(&["bundles", "--installed"]);
    assert_ne!(plain.status.code(), Some(0));
    assert_eq!(flag.status.code(), plain.status.code());
    assert_eq!(so(&flag), so(&plain));
    assert_eq!(se(&flag), se(&plain));
}
