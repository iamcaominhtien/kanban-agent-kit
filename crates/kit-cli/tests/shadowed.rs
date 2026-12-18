//! KAK-40: the same skill or agent at user and project scope is loaded once by Claude Code
//! (measured with `claude -p`: skills, the user copy wins; agents, the project copy wins), so the
//! other copy must cost nothing in the list and the totals.
mod common;
use common::*;
use serde_json::Value;

fn row<'a>(items: &'a Value, kind: &str, scope: &str, name: &str) -> &'a Value {
    items
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["kind"] == kind && i["scope"] == scope && i["name"] == name)
        .unwrap_or_else(|| panic!("no {kind} {name} at {scope}"))
}

fn skill(sb: &Sb, dir: &std::path::Path, name: &str) {
    sb.write(
        &dir.join(format!("{name}/SKILL.md")),
        &format!(
            "---\nname: {name}\ndescription: does the {name} thing in the project\n---\nbody\n"
        ),
    );
}

fn agent(sb: &Sb, dir: &std::path::Path, name: &str) {
    sb.write(
        &dir.join(format!("{name}.md")),
        &format!("---\nname: {name}\ndescription: the {name} agent, long enough to count\ntools: Read\n---\nbody\n"),
    );
}

fn total_of(sb: &Sb) -> u64 {
    let l = sb.json(&["list", "--json"]);
    l.as_array()
        .unwrap()
        .iter()
        .filter(|i| i["enabled"] == true && (i["kind"] == "skill" || i["kind"] == "agent"))
        .map(|i| i["est_tokens"].as_u64().unwrap())
        .sum()
}

#[test]
fn a_project_skill_with_a_user_skills_name_is_shadowed_and_costs_nothing() {
    let sb = Sb::new();
    skill(&sb, &sb.home().join(".claude/skills"), "dup");
    skill(&sb, &sb.proj().join(".claude/skills"), "dup");
    skill(&sb, &sb.proj().join(".claude/skills"), "only-here");
    let l = sb.json(&["list", "--json"]);
    let user = row(&l, "skill", "user", "dup");
    let proj = row(&l, "skill", "project", "dup");
    assert!(user["est_tokens"].as_u64().unwrap() > 0);
    assert_eq!(user["note"], Value::Null);
    assert_eq!(proj["est_tokens"], 0);
    assert!(
        proj["note"]
            .as_str()
            .unwrap()
            .starts_with("shadowed by user copy"),
        "{proj}"
    );
    assert_eq!(proj["enabled"], true, "its state is not changed");
    assert!(
        row(&l, "skill", "project", "only-here")["est_tokens"]
            .as_u64()
            .unwrap()
            > 0
    );
    // the total is what it is without the second copy
    let with_dup = total_of(&sb);
    std::fs::remove_dir_all(sb.proj().join(".claude/skills/dup")).unwrap();
    assert_eq!(with_dup, total_of(&sb));
}

#[test]
fn a_user_agent_with_a_project_agents_name_is_shadowed_and_costs_nothing() {
    let sb = Sb::new();
    agent(&sb, &sb.home().join(".claude/agents"), "dupagent");
    agent(&sb, &sb.proj().join(".claude/agents"), "dupagent");
    let l = sb.json(&["list", "--json"]);
    let user = row(&l, "agent", "user", "dupagent");
    let proj = row(&l, "agent", "project", "dupagent");
    assert!(proj["est_tokens"].as_u64().unwrap() > 0);
    assert_eq!(user["est_tokens"], 0);
    assert!(
        user["note"]
            .as_str()
            .unwrap()
            .starts_with("shadowed by project copy"),
        "{user}"
    );
    let with_dup = total_of(&sb);
    std::fs::remove_file(sb.home().join(".claude/agents/dupagent.md")).unwrap();
    assert_eq!(with_dup, total_of(&sb));
}

#[test]
fn nothing_is_shadowed_when_the_winner_is_off_and_the_copy_is_on() {
    let sb = Sb::new();
    // different folders, the same name; the override is keyed by the user copy's folder, so the
    // winner is off and the project copy is on: not measured what Claude Code loads, keep both
    skill(&sb, &sb.home().join(".claude/skills"), "fa");
    skill(&sb, &sb.proj().join(".claude/skills"), "fb");
    for (dir, folder) in [(sb.home(), "fa"), (sb.proj(), "fb")] {
        sb.write(
            &dir.join(format!(".claude/skills/{folder}/SKILL.md")),
            "---\nname: same\ndescription: the same skill under two folders\n---\nbody\n",
        );
    }
    sb.write(
        &sb.user_settings(),
        "{\n  \"skillOverrides\": {\"fa\": \"off\"}\n}\n",
    );
    let l = sb.json(&["list", "--json"]);
    let user = row(&l, "skill", "user", "same");
    let proj = row(&l, "skill", "project", "same");
    assert_eq!(user["enabled"], false);
    assert_eq!(proj["enabled"], true);
    assert!(proj["est_tokens"].as_u64().unwrap() > 0);
    assert_eq!(proj["note"], Value::Null);
}

#[test]
fn different_names_are_never_shadowed() {
    let sb = Sb::new();
    skill(&sb, &sb.home().join(".claude/skills"), "one");
    skill(&sb, &sb.proj().join(".claude/skills"), "two");
    agent(&sb, &sb.home().join(".claude/agents"), "ag-one");
    agent(&sb, &sb.proj().join(".claude/agents"), "ag-two");
    let l = sb.json(&["list", "--json"]);
    assert!(l.as_array().unwrap().iter().all(|i| i["note"]
        .as_str()
        .is_none_or(|n| !n.starts_with("shadowed"))));
}

fn delta(sb: &Sb, flag: &str, what: &str) -> i64 {
    sb.json(&["context", flag, what, "--json"])["delta"]
        .as_i64()
        .unwrap()
}

/// `context --disable` on a name present at both scopes: the saving is what Claude Code loads,
/// not the shadowed copy's 0.
#[test]
fn what_if_on_a_duplicated_agent_or_skill_counts_the_copy_that_is_loaded() {
    let sb = Sb::new();
    agent(&sb, &sb.home().join(".claude/agents"), "dupagent");
    agent(&sb, &sb.proj().join(".claude/agents"), "dupagent");
    skill(&sb, &sb.home().join(".claude/skills"), "dup");
    skill(&sb, &sb.proj().join(".claude/skills"), "dup");
    let l = sb.json(&["list", "--json"]);
    let ag = row(&l, "agent", "project", "dupagent")["est_tokens"]
        .as_i64()
        .unwrap();
    let sk = row(&l, "skill", "user", "dup")["est_tokens"]
        .as_i64()
        .unwrap();
    assert!(ag > 0 && sk > 0);
    assert_eq!(delta(&sb, "--disable", "agent:dupagent"), -ag);
    assert_eq!(delta(&sb, "--disable", "skill:dup"), -sk);
}

/// The text list says why a row costs nothing.
#[test]
fn the_text_list_gives_the_reason_for_a_shadowed_row() {
    let sb = Sb::new();
    skill(&sb, &sb.home().join(".claude/skills"), "dup");
    skill(&sb, &sb.proj().join(".claude/skills"), "dup");
    let out = sb.ok(&["list"]);
    assert!(
        out.contains("shadowed by user copy"),
        "the reason is printed: {out}"
    );
}

#[test]
fn the_user_scope_view_has_no_project_copy_to_shadow() {
    let sb = Sb::new();
    skill(&sb, &sb.home().join(".claude/skills"), "dup");
    skill(&sb, &sb.proj().join(".claude/skills"), "dup");
    let l = sb.json(&["list", "--json", "--scope", "user"]);
    assert!(
        row(&l, "skill", "user", "dup")["est_tokens"]
            .as_u64()
            .unwrap()
            > 0
    );
    assert!(l
        .as_array()
        .unwrap()
        .iter()
        .all(|i| i["scope"] != "project"));
}

/// Both copies of an agent are off together (a deny rule works on the name), so neither is
/// marked; `--enable` must still count the copy Claude Code would load (the project's).
#[test]
fn enabling_a_duplicated_agent_counts_the_project_copy_not_the_first_one_listed() {
    let sb = Sb::new();
    sb.write(
        &sb.home().join(".claude/agents/x.md"),
        "---\nname: x\ndescription: short\ntools: Read\n---\nbody\n",
    );
    sb.write(
        &sb.proj().join(".claude/agents/x.md"),
        &format!(
            "---\nname: x\ndescription: {}\ntools: Read\n---\nbody\n",
            "a much longer description for the project copy ".repeat(4)
        ),
    );
    sb.write(
        &sb.user_settings(),
        "{\n  \"permissions\": {\"deny\": [\"Agent(x)\"]}\n}\n",
    );
    let l = sb.json(&["list", "--json"]);
    let user = row(&l, "agent", "user", "x")["est_tokens"]
        .as_i64()
        .unwrap();
    let proj = row(&l, "agent", "project", "x")["est_tokens"]
        .as_i64()
        .unwrap();
    assert!(proj > user && user > 0, "{user} {proj}");
    assert_eq!(delta(&sb, "--enable", "agent:x"), proj);
}
