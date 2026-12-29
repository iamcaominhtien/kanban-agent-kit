//! `kanban-kit agent`, `subagent-model` and the `lean-agents` bundle (M4).
mod common;
use common::*;
use serde_json::Value;
use std::fs;

fn sb() -> Sb {
    let sb = Sb::new();
    sb.ok(&["install", "lean-agents", "--scope", "user"]);
    sb
}

/// The bundle's search agent pins a model and a long deny list; the editing tests start from
/// a plain agent (no model, three denied tools) made with the `agent` command itself.
fn sb_plain() -> Sb {
    let sb = sb();
    sb.ok(&[
        "agent",
        "kk-explorer",
        "--scope",
        "user",
        "--model",
        "unset",
        "--deny",
        "Edit, Write, NotebookEdit",
    ]);
    sb
}

fn agent_file(sb: &Sb, n: &str) -> std::path::PathBuf {
    sb.home().join(".claude/agents").join(format!("{n}.md"))
}

fn rule_file(sb: &Sb) -> std::path::PathBuf {
    sb.home().join(".claude/rules/kk-delegation.md")
}

fn head(sb: &Sb, n: &str) -> String {
    sb.read(&agent_file(sb, n))
        .split("---")
        .nth(1)
        .unwrap()
        .to_string()
}

fn skill_file(sb: &Sb, n: &str) -> std::path::PathBuf {
    sb.home().join(".claude/skills").join(n).join("SKILL.md")
}

/// The files of one skill as the bundle lists them, `SKILL.md` first.
fn skill_files(n: &str) -> Vec<String> {
    let b: Value =
        serde_json::from_str(include_str!("../../../bundles/lean-agents/bundle.json")).unwrap();
    let files: Vec<String> = b["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["dest"] == "skills")
        .filter_map(|f| f["path"].as_str().unwrap().strip_prefix(&format!("{n}/")))
        .map(String::from)
        .collect();
    assert_eq!(files[0], "SKILL.md", "{n}: {files:?}");
    files
}

/// The whole text of a skill: every installed file of its folder, one after the other.
fn skill_text(sb: &Sb, n: &str) -> String {
    let dir = skill_file(sb, n).with_file_name("");
    let mut files = skill_files(n);
    assert_eq!(
        fs::read_dir(&dir).unwrap().count(),
        files.len(),
        "{n}: the folder holds a file the bundle does not list"
    );
    // no-board.md last, so a position in the text is the one in the skill's own files
    files.sort_by_key(|f| f == "no-board.md");
    files
        .iter()
        .map(|f| sb.read(&dir.join(f)))
        .collect::<Vec<_>>()
        .join("\n")
}

const SKILLS: [&str; 7] = [
    "kk-no-slop",
    "kk-delegate",
    "kk-verify",
    "kk-ship",
    "kk-idea",
    "kk-breakdown",
    "kk-advisor",
];

#[test]
fn the_bundle_ships_five_agents_with_the_models_and_efforts_it_promises() {
    let sb = sb();
    for (n, model, effort) in [
        ("kk-test-runner", "haiku", "low"),
        ("kk-tester-writer", "sonnet", "high"),
        ("kk-tester-execute", "sonnet", "medium"),
        ("kk-advisor", "opus", "medium"),
    ] {
        let h = head(&sb, n);
        assert!(h.contains(&format!("model: {model}")), "{n}: {h}");
        if !effort.is_empty() {
            assert!(h.contains(&format!("effort: {effort}")), "{n}: {h}");
        }
    }
    // the search agent: haiku answered all six measured questions correctly at a tenth of the cost
    let e = head(&sb, "kk-explorer");
    assert!(
        e.contains("model: haiku") && e.contains("effort: medium"),
        "{e}"
    );
    for n in [
        "kk-explorer",
        "kk-test-runner",
        "kk-tester-writer",
        "kk-tester-execute",
        "kk-advisor",
    ] {
        let h = head(&sb, n);
        assert!(h.contains("name: "), "{n}");
        assert!(!h.contains("\ntools:"), "{n} has an allow list");
        assert!(h.contains("disallowedTools:"), "{n}");
        // a `skills:` field would inject the full text of every skill into the agent
        assert!(!h.contains("\nskills:"), "{n} preloads skills");
    }
    assert!(!agent_file(&sb, "kk-reviewer").exists(), "reviewer is gone");
}

#[test]
fn no_agent_or_skill_text_sets_a_numeric_limit_on_lines() {
    let sb = sb();
    let mut files: Vec<_> = [
        "kk-explorer",
        "kk-test-runner",
        "kk-tester-writer",
        "kk-tester-execute",
        "kk-advisor",
    ]
    .iter()
    .map(|n| agent_file(&sb, n))
    .collect();
    files.extend(SKILLS.iter().map(|n| skill_file(&sb, n)));
    files.push(rule_file(&sb));
    for f in files {
        let t = sb.read(&f).to_lowercase();
        let words: Vec<&str> = t.split_whitespace().collect();
        for w in words.windows(2) {
            let limit = w[0].chars().all(|c| c.is_ascii_digit()) && w[1].starts_with("line");
            assert!(
                !limit,
                "{} sets a line limit: {} {}",
                f.display(),
                w[0],
                w[1]
            );
        }
    }
}

#[test]
fn the_skills_are_installed_with_a_name_and_a_short_description_and_uninstall_removes_them() {
    let sb = sb();
    for n in SKILLS {
        let t = sb.read(&skill_file(&sb, n));
        let h = t.split("---").nth(1).unwrap();
        assert!(h.contains(&format!("name: {n}\n")), "{n}: {h}");
        let d = h.lines().find(|l| l.starts_with("description:")).unwrap();
        assert!(d.len() < 300, "{n} description is {} chars", d.len());
    }
    // kk-verify is adapted from a community skill and credits it
    assert!(sb
        .read(&skill_file(&sb, "kk-verify"))
        .contains("obra/superpowers"));
    // the adviser's review views are in its own prompt, with the credit for the critical-review one,
    // and the retired skills are not shipped any more
    let advisor = sb.read(&agent_file(&sb, "kk-advisor"));
    assert!(advisor.contains("mthines/agent-skills"));
    for n in ["kk-critical", "kk-architect", "kk-cold-read"] {
        assert!(!skill_file(&sb, n).exists(), "{n} should not ship");
    }
    sb.ok(&["uninstall", "lean-agents", "--scope", "user"]);
    for n in SKILLS {
        assert!(!skill_file(&sb, n).exists(), "{n} left behind");
    }
}

#[test]
fn the_delegation_rule_is_installed_as_a_rule_file_and_names_only_shipped_agents() {
    let sb = sb();
    let text = sb.read(&rule_file(&sb));
    // a rule file is plain instructions: no front matter that would scope it to some paths
    assert!(!text.starts_with("---"), "{text}");
    for n in [
        "kk-test-runner",
        "kk-explorer",
        "kk-advisor",
        "kk-tester-writer",
        "kk-tester-execute",
        "kk-delegate",
    ] {
        assert!(text.contains(n), "the rule does not mention {n}");
        let file = if n == "kk-delegate" {
            skill_file(&sb, n)
        } else {
            agent_file(&sb, n)
        };
        assert!(file.exists(), "the rule names {n} but it is not installed");
    }
    // CLAUDE.md is the user's file: installing the rule never creates or edits one
    assert!(!sb.home().join(".claude/CLAUDE.md").exists());
    sb.ok(&["uninstall", "lean-agents", "--scope", "user"]);
    assert!(!rule_file(&sb).exists(), "rule left behind");
}

#[test]
fn the_delegation_rule_goes_to_the_project_rules_folder_with_shared() {
    let sb = Sb::new();
    sb.ok(&["install", "lean-agents", "--scope", "project", "--shared"]);
    let p = sb.proj().join(".claude/rules/kk-delegation.md");
    assert!(p.is_file(), "no project rule file");
    assert!(!rule_file(&sb).exists(), "the user rule folder was written");
    sb.ok(&["uninstall", "lean-agents", "--scope", "project", "--shared"]);
    assert!(!p.exists());
}

#[test]
fn show_then_set_model_and_deny_keeps_every_other_byte() {
    let sb = sb_plain();
    let p = agent_file(&sb, "kk-explorer");
    let before = sb.read(&p);
    let shown = sb.ok(&["agent", "kk-explorer", "--scope", "user"]);
    assert!(
        shown.contains("model=(none: inherits)")
            && shown.contains("deny=Edit, Write, NotebookEdit"),
        "{shown}"
    );
    sb.ok(&[
        "agent",
        "kk-explorer",
        "--scope",
        "user",
        "--model",
        "haiku",
        "--deny",
        "Edit, Write",
    ]);
    let after = sb.read(&p);
    assert!(after.contains("model: haiku\n") && after.contains("disallowedTools: Edit, Write\n"));
    assert!(!after.contains("NotebookEdit"));
    // only the two lines differ, the body is the same
    let strip = |t: &str| {
        t.lines()
            .filter(|l| !l.starts_with("model:") && !l.starts_with("disallowedTools:"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(strip(&before), strip(&after), "{after}");
    assert!(after.ends_with(before.rsplit("---\n").next().unwrap()));
    assert!(
        sb.backups()
            .iter()
            .any(|b| b.to_string_lossy().contains("kk-explorer.md")),
        "the agent file was backed up: {:?}",
        sb.backups()
    );
    let j = sb.json(&["agent", "kk-explorer", "--scope", "user", "--json"]);
    assert_eq!(j["model"], "haiku");
    assert_eq!(j["deny"], serde_json::json!(["Edit", "Write"]));
}

#[test]
fn unset_and_none_remove_the_lines() {
    let sb = sb();
    sb.ok(&["agent", "kk-explorer", "--scope", "user", "--model", "opus"]);
    sb.ok(&[
        "agent",
        "kk-explorer",
        "--scope",
        "user",
        "--model",
        "unset",
        "--deny",
        "none",
    ]);
    let t = sb.read(&agent_file(&sb, "kk-explorer"));
    assert!(
        !t.contains("model:") && !t.contains("disallowedTools"),
        "{t}"
    );
}

#[test]
fn bad_input_is_refused_before_anything_is_written() {
    let sb = sb();
    let p = agent_file(&sb, "kk-explorer");
    let before = sb.read(&p);
    for args in [
        vec!["--model", "bad model"],
        vec!["--model", ""],
        vec!["--deny", "Bash (x)"],
        vec!["--deny", ","],
    ] {
        let mut a = vec!["agent", "kk-explorer", "--scope", "user"];
        a.extend(args.iter());
        let e = sb.fail(&a);
        assert!(e.starts_with("error:"), "{e}");
    }
    assert_eq!(sb.read(&p), before);
    let o = sb.run(&["agent", "nope", "--scope", "user", "--model", "haiku"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(se(&o).contains("kk-explorer"), "{}", se(&o));
    let o = sb.run(&["agent", "a/b", "--scope", "user"]);
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn a_file_without_frontmatter_or_with_a_duplicate_key_is_refused() {
    let sb = Sb::new();
    let d = sb.home().join(".claude/agents");
    sb.write(&d.join("plain.md"), "no frontmatter here\n");
    sb.write(
        &d.join("dup.md"),
        "---\nname: dup\nmodel: a\nmodel: b\n---\nbody\n",
    );
    sb.write(&d.join("open.md"), "---\nname: open\nbody never closed\n");
    for n in ["plain", "dup", "open"] {
        let before = sb.read(&d.join(format!("{n}.md")));
        let o = sb.run(&["agent", n, "--scope", "user", "--model", "haiku"]);
        assert_eq!(o.status.code(), Some(2), "{n}: {}", se(&o));
        assert_eq!(sb.read(&d.join(format!("{n}.md"))), before);
    }
}

#[test]
fn an_edited_agent_is_still_removed_by_uninstall() {
    let sb = sb();
    sb.ok(&[
        "agent",
        "kk-explorer",
        "--scope",
        "user",
        "--model",
        "sonnet",
    ]);
    let out = sb.ok(&["uninstall", "lean-agents", "--scope", "user"]);
    assert!(!out.contains("kept"), "{out}");
    assert!(!agent_file(&sb, "kk-explorer").exists());
}

#[test]
fn an_agent_you_edited_by_hand_keeps_its_bytes_and_uninstall_keeps_it() {
    let sb = sb();
    let p = agent_file(&sb, "kk-explorer");
    let t = sb.read(&p) + "\nmy own line\n";
    fs::write(&p, &t).unwrap();
    sb.ok(&[
        "agent",
        "kk-explorer",
        "--scope",
        "user",
        "--model",
        "haiku",
    ]);
    assert!(sb.read(&p).ends_with("my own line\n"));
    let out = sb.ok(&["uninstall", "lean-agents", "--scope", "user"]);
    assert!(out.contains("kept"), "{out}");
    assert!(p.exists());
}

#[test]
fn project_agents_need_shared_and_the_local_folder_is_refused() {
    let sb = Sb::new();
    let d = sb.proj().join(".claude/agents");
    sb.write(&d.join("mine.md"), "---\nname: mine\n---\nbody\n");
    let o = sb.run(&["agent", "mine", "--scope", "project", "--model", "haiku"]);
    assert_eq!(o.status.code(), Some(2), "{}", se(&o));
    sb.ok(&[
        "agent", "mine", "--scope", "project", "--shared", "--model", "haiku",
    ]);
    assert!(sb.read(&d.join("mine.md")).contains("model: haiku\n"));
}

#[test]
fn dry_run_writes_nothing() {
    let sb = sb();
    let p = agent_file(&sb, "kk-explorer");
    let before = sb.read(&p);
    let out = sb.ok(&[
        "agent",
        "kk-explorer",
        "--scope",
        "user",
        "--model",
        "haiku",
        "--dry-run",
    ]);
    assert!(out.contains("dry run"), "{out}");
    assert_eq!(sb.read(&p), before);
}

fn env_of(sb: &Sb, key: &str) -> Option<String> {
    let t = fs::read_to_string(sb.user_settings()).ok()?;
    let v: Value = serde_json::from_str(&t).ok()?;
    v["env"][key].as_str().map(String::from)
}

#[test]
fn subagent_model_sets_forces_and_unsets() {
    let sb = Sb::new();
    sb.write(
        &sb.user_settings(),
        "{\n  \"theme\": \"dark\",\n  \"env\": {\"A\": \"1\"}\n}\n",
    );
    sb.ok(&["subagent-model", "haiku", "--scope", "user"]);
    assert_eq!(
        env_of(&sb, "CLAUDE_CODE_SUBAGENT_MODEL").as_deref(),
        Some("haiku")
    );
    assert_eq!(env_of(&sb, "CLAUDE_CODE_SUBAGENT_MODEL_FORCE"), None);
    sb.ok(&["subagent-model", "opus", "--force", "--scope", "user"]);
    assert_eq!(
        env_of(&sb, "CLAUDE_CODE_SUBAGENT_MODEL").as_deref(),
        Some("opus")
    );
    assert_eq!(
        env_of(&sb, "CLAUDE_CODE_SUBAGENT_MODEL_FORCE").as_deref(),
        Some("1")
    );
    let shown = sb.ok(&["subagent-model", "--scope", "user"]);
    assert!(
        shown.contains("opus") && shown.contains("forced"),
        "{shown}"
    );
    // dropping --force removes the force flag we set
    sb.ok(&["subagent-model", "opus", "--scope", "user"]);
    assert_eq!(env_of(&sb, "CLAUDE_CODE_SUBAGENT_MODEL_FORCE"), None);
    sb.ok(&["subagent-model", "sonnet", "--force", "--scope", "user"]);
    sb.ok(&["subagent-model", "unset", "--scope", "user"]);
    assert_eq!(
        sb.read(&sb.user_settings()),
        "{\n  \"theme\": \"dark\",\n  \"env\": {\"A\": \"1\"}\n}\n"
    );
}

#[test]
fn subagent_model_never_overwrites_or_removes_the_users_own_value() {
    let sb = Sb::new();
    let own = "{\"env\":{\"CLAUDE_CODE_SUBAGENT_MODEL\":\"opus\"}}\n";
    sb.write(&sb.user_settings(), own);
    let o = sb.run(&["subagent-model", "haiku", "--scope", "user"]);
    assert_eq!(o.status.code(), Some(2), "{}", se(&o));
    let o = sb.run(&["subagent-model", "unset", "--scope", "user"]);
    assert_eq!(o.status.code(), Some(2), "{}", se(&o));
    assert_eq!(sb.read(&sb.user_settings()), own);
    // the same value: nothing to do
    let out = sb.ok(&["subagent-model", "opus", "--scope", "user"]);
    assert!(out.contains("no change"), "{out}");
}

#[test]
fn subagent_model_refuses_inherit_and_force_with_unset() {
    let sb = Sb::new();
    assert_eq!(
        sb.run(&["subagent-model", "inherit", "--scope", "user"])
            .status
            .code(),
        Some(2)
    );
    assert_eq!(
        sb.run(&["subagent-model", "unset", "--force", "--scope", "user"])
            .status
            .code(),
        Some(2)
    );
    assert!(!sb.user_settings().exists());
}

// ---- the Agents tab: m, d, F ------------------------------------------------------------

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use kit_cli::tui::{Action, App, Mode};
use kit_core::{Engine, Env, Scope};

fn key(c: KeyCode) -> KeyEvent {
    KeyEvent::new(c, KeyModifiers::NONE)
}
fn ch(c: char) -> KeyEvent {
    key(KeyCode::Char(c))
}
fn user_app(sb: &Sb) -> App {
    let mut a = App::new(Engine::new(Env::new(sb.home(), &sb.proj())), Scope::User);
    while a.tab != 3 {
        a.on_key(key(KeyCode::Tab));
    }
    a
}
fn select(a: &mut App, name: &str) {
    for _ in 0..40 {
        let cur = a.visible().get(a.sel[3]).map(|i| i.name.clone());
        if cur.as_deref() == Some(name) {
            return;
        }
        a.on_key(key(KeyCode::Down));
    }
    panic!("{name} not in the Agents tab");
}

#[test]
fn m_cycles_the_model_stages_it_and_writes_only_after_the_diff_is_confirmed() {
    let sb = sb_plain();
    let p = agent_file(&sb, "kk-explorer");
    let before = sb.read(&p);
    let mut a = user_app(&sb);
    select(&mut a, "kk-explorer");
    a.on_key(ch('m'));
    assert_eq!(a.pending_count(), 1);
    assert_eq!(
        a.agent_state("kk-explorer").unwrap().0.as_deref(),
        Some("haiku")
    );
    a.on_key(ch('m'));
    a.on_key(ch('m'));
    a.on_key(ch('m')); // haiku, sonnet, opus, back to inherit = what is on disk
    assert_eq!(a.pending_count(), 0);
    a.on_key(ch('m'));
    assert_eq!(sb.read(&p), before, "nothing written yet");
    a.on_key(ch('w'));
    assert!(matches!(a.mode, Mode::Preview(_)));
    a.on_key(ch('y'));
    assert!(sb.read(&p).contains("model: haiku\n"));
    assert_eq!(a.pending_count(), 0);
}

#[test]
fn d_stages_a_deny_list_and_escape_cancels() {
    let sb = sb_plain();
    let mut a = user_app(&sb);
    select(&mut a, "kk-explorer");
    a.on_key(ch('d'));
    assert!(matches!(a.mode, Mode::Deny(_)));
    for c in "x".chars() {
        a.on_key(ch(c));
    }
    a.on_key(key(KeyCode::Esc));
    assert!(matches!(a.mode, Mode::List));
    assert_eq!(a.pending_count(), 0);
    a.on_key(ch('d'));
    // clear the prefilled text, type a new list, Enter
    for _ in 0..80 {
        a.on_key(key(KeyCode::Backspace));
    }
    for c in "Edit, Bash".chars() {
        a.on_key(ch(c));
    }
    a.on_key(key(KeyCode::Enter));
    assert_eq!(a.pending_count(), 1);
    assert_eq!(
        a.agent_state("kk-explorer").unwrap().1,
        Some(vec!["Edit".to_string(), "Bash".to_string()])
    );
    a.on_key(ch('w'));
    a.on_key(ch('y'));
    let t = sb.read(&agent_file(&sb, "kk-explorer"));
    assert!(t.contains("disallowedTools: Edit, Bash\n"), "{t}");
    a.on_key(key(KeyCode::Esc)); // close the "saved" message
                                 // quitting with something staged asks first
    a.on_key(ch('d'));
    for _ in 0..80 {
        a.on_key(key(KeyCode::Backspace));
    }
    for c in "none".chars() {
        a.on_key(ch(c));
    }
    a.on_key(key(KeyCode::Enter));
    assert_eq!(a.on_key(ch('q')), Action::None);
    assert!(matches!(a.mode, Mode::ConfirmQuit));
}

#[test]
fn capital_f_cycles_the_forced_subagent_model_and_unset_restores_the_file() {
    let sb = Sb::new();
    sb.write(&sb.user_settings(), "{\"a\":1}\n");
    let mut a = user_app(&sb);
    a.on_key(ch('F'));
    assert_eq!(a.force_model, Some(Some("haiku".into())));
    a.on_key(ch('w'));
    a.on_key(ch('y'));
    assert_eq!(
        env_of(&sb, "CLAUDE_CODE_SUBAGENT_MODEL").as_deref(),
        Some("haiku")
    );
    assert_eq!(
        env_of(&sb, "CLAUDE_CODE_SUBAGENT_MODEL_FORCE").as_deref(),
        Some("1")
    );
    a.on_key(key(KeyCode::Esc)); // close the "saved" message
    for _ in 0..3 {
        a.on_key(ch('F')); // sonnet, opus, off
    }
    assert_eq!(a.force_model, Some(None));
    a.on_key(ch('w'));
    a.on_key(ch('y'));
    // "off" drops the force flag only: the model stays
    assert_eq!(
        env_of(&sb, "CLAUDE_CODE_SUBAGENT_MODEL").as_deref(),
        Some("haiku")
    );
    assert_eq!(env_of(&sb, "CLAUDE_CODE_SUBAGENT_MODEL_FORCE"), None);
    sb.ok(&["subagent-model", "unset", "--scope", "user"]);
    assert_eq!(sb.read(&sb.user_settings()), "{\"a\":1}\n");
}

#[test]
fn m_on_a_row_without_an_agent_file_says_why_and_stages_nothing() {
    let sb = Sb::new();
    let mut a = user_app(&sb);
    a.on_key(ch('m')); // no agents at all: nothing under the cursor
    assert_eq!(a.pending_count(), 0);
}

// ---- regressions from the tester's round R1 ------------------------------------------------

#[test]
fn installing_again_keeps_a_model_you_set_with_the_agent_command() {
    let sb = sb();
    let p = agent_file(&sb, "kk-explorer");
    sb.ok(&["agent", "kk-explorer", "--scope", "user", "--model", "opus"]);
    let out = sb.ok(&["install", "lean-agents", "--scope", "user"]);
    assert!(out.contains("no change"), "{out}");
    assert!(sb.read(&p).contains("model: opus\n"));
}

#[test]
fn reading_an_agent_of_the_project_needs_no_shared_flag() {
    let sb = Sb::new();
    sb.write(
        &sb.proj().join(".claude/agents/p.md"),
        "---\nname: p\nmodel: haiku\n---\nbody\n",
    );
    let out = sb.ok(&["agent", "p"]);
    assert!(out.contains("model=haiku"), "{out}");
    // writing still needs --shared
    assert_eq!(
        sb.run(&["agent", "p", "--model", "opus"]).status.code(),
        Some(2)
    );
}

#[test]
fn a_quoted_model_with_a_comment_and_a_comment_only_deny_read_cleanly() {
    let sb = Sb::new();
    sb.write(
        &sb.home().join(".claude/agents/q.md"),
        "---\nname: q\nmodel: \"haiku\"  # cheap\ndisallowedTools: # why\n  - Edit\n---\nb\n",
    );
    let out = sb.ok(&["agent", "q", "--scope", "user"]);
    assert!(
        out.contains("model=haiku ") && out.contains("deny=Edit "),
        "{out}"
    );
}

#[test]
fn a_bad_deny_name_typed_in_the_tui_is_refused_at_once_and_not_staged() {
    let sb = sb();
    let mut a = user_app(&sb);
    select(&mut a, "kk-explorer");
    a.on_key(ch('d'));
    for _ in 0..80 {
        a.on_key(key(KeyCode::Backspace));
    }
    for c in "Bash(git *)".chars() {
        a.on_key(ch(c));
    }
    a.on_key(key(KeyCode::Enter));
    assert!(matches!(a.mode, Mode::Message(_)), "{:?}", a.mode);
    assert_eq!(a.pending_count(), 0);
}

// ---- M6: the memory files are shown and never written ----------------------------------------

#[test]
fn memory_lists_claude_md_files_with_size_and_warns_over_200_lines() {
    let sb = Sb::new();
    let user = sb.home().join(".claude/CLAUDE.md");
    let proj = sb.proj().join("CLAUDE.md");
    let agents = sb.proj().join("AGENTS.md");
    sb.write(&user, "short\n");
    sb.write(&proj, &"a rule\n".repeat(201));
    sb.write(&agents, "for other harnesses\n");
    let out = sb.ok(&["memory"]);
    assert!(
        out.contains("user  1 lines") && out.contains("project  201 lines"),
        "{out}"
    );
    assert!(out.contains("warning: over 200 lines"), "{out}");
    assert!(
        out.contains("AGENTS.md") && out.contains("not read by Claude Code"),
        "{out}"
    );
    let j = sb.json(&["memory", "--json"]);
    let rows = j.as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().any(|r| r["long"] == true && r["lines"] == 201));
    // exactly 200 lines is not long
    sb.write(&proj, &"a rule\n".repeat(200));
    assert!(!sb.ok(&["memory"]).contains("warning"));
    // nothing at all
    fs::remove_file(&user).unwrap();
    fs::remove_file(&proj).unwrap();
    fs::remove_file(&agents).unwrap();
    assert!(sb.ok(&["memory"]).contains("no CLAUDE.md"));
}

#[test]
fn no_command_ever_writes_a_claude_md() {
    let sb = Sb::new();
    let files = [
        sb.home().join(".claude/CLAUDE.md"),
        sb.proj().join("CLAUDE.md"),
        sb.proj().join(".claude/CLAUDE.md"),
        sb.proj().join("CLAUDE.local.md"),
        sb.proj().join("AGENTS.md"),
    ];
    for (i, f) in files.iter().enumerate() {
        sb.write(f, &format!("rules {i}\r\nno newline at the end"));
    }
    let snapshot = || {
        files
            .iter()
            .map(|f| fs::read(f).unwrap())
            .collect::<Vec<_>>()
    };
    let before = snapshot();
    for a in [
        vec!["install", "lean-agents", "--scope", "user"],
        vec!["install", "kanban-ticket", "--scope", "user"],
        vec![
            "agent",
            "kk-explorer",
            "--scope",
            "user",
            "--model",
            "haiku",
        ],
        vec!["subagent-model", "haiku", "--force", "--scope", "user"],
        vec!["limits", "--recommended"],
        vec!["memory"],
        vec!["subagent-model", "unset", "--scope", "user"],
        vec!["uninstall", "lean-agents", "--scope", "user"],
        vec!["uninstall", "kanban-ticket", "--scope", "user"],
    ] {
        sb.ok(&a);
    }
    assert_eq!(snapshot(), before);
}

// ---- regressions from the final review ------------------------------------------------------

#[test]
fn an_upgrade_keeps_the_model_and_deny_list_you_set_on_an_installed_agent() {
    let sb = Sb::new();
    let dir = sb.home().join("bundle-src");
    let root = dir.join("my-agents");
    let write = |ver: &str, body: &str| {
        sb.write(
            &root.join("bundle.json"),
            &format!("{{\"name\":\"my-agents\",\"version\":\"{ver}\",\"description\":\"d\",\"files\":[{{\"dest\":\"agents\",\"path\":\"a1.md\"}}]}}"),
        );
        sb.write(
            &root.join("files/agents/a1.md"),
            &format!("---\nname: a1\ndescription: x\n---\n{body}\n"),
        );
    };
    let run = |args: &[&str]| {
        let o = std::process::Command::new(bin())
            .env_clear()
            .envs(common::os_env())
            .env("HOME", sb.home())
            .env("KANBAN_KIT_BUNDLE_DIR", &dir)
            .current_dir(sb.proj())
            .args(args)
            .output()
            .unwrap();
        assert!(o.status.success(), "{args:?}: {}", se(&o));
    };
    write("1.0.0", "body one");
    run(&["install", "my-agents", "--scope", "user"]);
    run(&[
        "agent", "a1", "--scope", "user", "--model", "opus", "--deny", "Write",
    ]);
    write("1.1.0", "body two");
    run(&["install", "my-agents", "--scope", "user"]);
    let t = sb.read(&sb.home().join(".claude/agents/a1.md"));
    assert!(
        t.contains("body two")
            && t.contains("model: opus\n")
            && t.contains("disallowedTools: Write\n"),
        "{t}"
    );
}

#[test]
fn a_value_you_changed_by_hand_after_the_kit_set_it_is_never_removed_or_overwritten() {
    let sb = Sb::new();
    sb.ok(&["subagent-model", "haiku", "--scope", "user"]);
    let t = sb.read(&sb.user_settings()).replace("haiku", "sonnet");
    sb.write(&sb.user_settings(), &t);
    assert_eq!(
        sb.run(&["subagent-model", "unset", "--scope", "user"])
            .status
            .code(),
        Some(2)
    );
    assert_eq!(
        sb.run(&["subagent-model", "opus", "--scope", "user"])
            .status
            .code(),
        Some(2)
    );
    assert_eq!(sb.read(&sb.user_settings()), t);
}

#[test]
fn a_comment_line_after_the_model_line_survives_a_change_and_a_removal() {
    let sb = Sb::new();
    let p = sb.home().join(".claude/agents/c.md");
    sb.write(
        &p,
        "---\nname: c\nmodel: haiku\n# keep me\ntools: Read\n---\nb\n",
    );
    sb.ok(&["agent", "c", "--scope", "user", "--model", "opus"]);
    assert!(sb
        .read(&p)
        .contains("model: opus\n# keep me\ntools: Read\n"));
    sb.ok(&["agent", "c", "--scope", "user", "--model", "unset"]);
    assert!(sb.read(&p).contains("# keep me\ntools: Read\n"));
}

#[test]
fn a_project_install_is_not_reported_as_installed_in_another_project() {
    let sb = Sb::new();
    sb.ok(&["install", "lean-agents", "--scope", "project", "--shared"]);
    let other = sb.home().join("other-project");
    std::fs::create_dir_all(&other).unwrap();
    assert!(std::process::Command::new("git")
        .args(["init", "-q", "."])
        .current_dir(&other)
        .status()
        .unwrap()
        .success());
    let installed_in = |dir: &std::path::Path| -> Vec<String> {
        let o = sb.run_in(dir, &["bundles", "--json"]);
        assert!(o.status.success(), "{}", se(&o));
        let v: serde_json::Value = serde_json::from_str(&so(&o)).unwrap();
        v.as_array()
            .unwrap()
            .iter()
            .find(|b| b["name"] == "lean-agents")
            .unwrap()["installed"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(
        installed_in(&sb.proj()).len(),
        1,
        "installed where it was installed"
    );
    assert!(
        installed_in(&other).is_empty(),
        "another project shows it as installed: {:?}",
        installed_in(&other)
    );
}

#[test]
fn the_delegate_skill_carries_the_model_and_effort_table_and_the_approval_rule() {
    let sb = sb();
    let t = sb.read(&skill_file(&sb, "kk-delegate"));
    assert!(t.contains("## Choosing the model and effort"), "{t}");
    // the shipped text must not point at the local research notes, which are not shipped
    assert!(!t.contains("docs/research"), "{t}");
    // the table rows that carry the cost rule, and the approval rule itself
    for row in [
        "| haiku | low |",
        "| sonnet | low |",
        "| opus | medium (high if subtle or risky) |",
        "| opus | high (xhigh only if high falls short, and with the user's approval) |",
    ] {
        assert!(t.contains(row), "missing table row {row}: {t}");
    }
    // the skill loads for any subagent, not only for edits: the description is what loads it
    let head = t.split("---").nth(1).unwrap();
    assert!(
        head.contains("Read it before you start any subagent"),
        "{head}"
    );
    assert!(t.contains("without the user's approval"), "{t}");
    assert!(
        t.contains("`kk-advisor`") && t.contains("needs no approval to review"),
        "{t}"
    );
    assert!(t.contains("Do not set `max` unless the user asks"), "{t}");
}

#[test]
fn the_ship_skill_requires_the_last_review_after_the_last_change() {
    let sb = sb();
    let t = skill_text(&sb, "kk-ship");
    for lead in [
        "**The last review comes after the last change to the code.**",
        "**Before moving the ticket to review,**",
        "**Case text stays true.**",
    ] {
        assert!(t.contains(lead), "missing {lead}: {t}");
    }
    // the proof must survive commits and staging
    assert!(
        t.contains("git merge-base HEAD $b")
            && t.contains("--binary | shasum")
            && t.contains("GIT_INDEX_FILE=\"$t\" git add -N ."),
        "{t}"
    );
    assert!(t.contains("never review your own work in its place"), "{t}");
}

#[test]
fn the_ship_skill_runs_one_bounded_loop_with_related_tests_only() {
    // KAK-18: a kk-ship run on KAK-12 spent 194 minutes in an unbounded tester loop
    let sb = sb();
    let t = skill_text(&sb, "kk-ship");
    for rule in [
        "**One loop for the whole ticket.**",
        "There is no check gate between parts",
        "**Interface.**",
        "The user does not approve the case table.",
        "At most three tester rounds",
        "A minute limit for the whole goal.",
        "**Build, and write the cases at the same time.**",
        "it does not read the diff",
        "**Advisor review.**",
        "the plan's exploratory charter with its minutes. It keeps its driver for the later rounds; only this round explores.",
        "There is no fifth.",
        "Leave the ticket in progress when a criterion failed or was not reached.",
        "there is no other kind of re-run by a tester",
        "**Scripts, final commit and pull request.**",
        "not a sleep loop",
        "**Final checks,** once CI is green, or red only for causes this ticket did not create",
        "**Related tests only.** Apart from tester round 1 and step 6's shared-part rule, do not run the whole case set again",
        "The builder may raise it, never lower it.",
        "If the projection passes twice the plan, tell the user and go on.",
    ] {
        assert!(t.contains(rule), "missing {rule}");
    }
    // the advisor reviews before the first tester round, and both run before the PR
    let pos = |s: &str| t.find(s).unwrap_or_else(|| panic!("missing {s}"));
    assert!(
        pos("3. **Advisor review.**") < pos("4. **Tester round 1: every case, every finding.**")
    );
    assert!(
        pos("7. **When the rounds end.**") < pos("8. **Scripts, final commit and pull request.**")
    );
    assert!(pos("9. **CI,**") < pos("10. **Final checks,**"));
    // the old unbounded wording is gone
    assert!(!t.contains("code shared with other cases"), "{t}");
    assert!(
        !t.contains("all cases are written on the ticket before the go"),
        "{t}"
    );
}

#[test]
fn the_ship_skill_has_a_fast_mode_that_keeps_one_independent_review() {
    // KAK-41: the tester found about 7 residual defects per ticket, none severe; the advisor
    // found the severe ones, so fast mode drops the tester and keeps the advisor
    let sb = sb();
    let t = skill_text(&sb, "kk-ship");
    assert!(
        t.contains("### Fast mode")
            && t.contains("never choose it yourself")
            && t.contains("`Mode: fast`"),
        "{t}"
    );
    // no tester: its steps are skipped and the review gate asks only for the advisor
    assert!(
        t.contains("steps 4 to 7 are skipped (step 7's rules on severe behaviour still hold)")
            && t.contains("each case's last `--role executor` run, and each applicable edge check's last logged run, came after the last change that touched it")
            && t.contains("the builder re-runs, with the final hash, every case whose last run is older")
            && t.contains("one per user scenario listed in the plan's Tests")
            && t.contains("the tester condition there becomes")
            && t.contains("or a scenario that states existing behaviour")
            && t.contains("(on the merge-base commit) and fails")
            && t.contains("the re-run is the builder's (`--role executor`)")
            && t.contains("the user's own scenarios word for word")
            && !t.contains("records one `--role executor` run"),
        "{t}"
    );
    // one advisor review, severe and major findings fixed, the rest listed open
    assert!(
        t.contains("Fix every finding it rates severe, blocker or major")
            && t.contains("is listed as open in the report")
            && t.contains("asks it to rate every finding severe, blocker, major or minor"),
        "{t}"
    );
    // the edge kinds come from what the tester found; one list, in plan section 6
    assert!(
        t.contains(
            "very large or very long, unicode (Vietnamese letters, CJK), many rows or items"
        ) && t.contains("a folder or file that is unreadable or read-only")
            && t.contains("each edge kind of section 6 that applies")
            && t.contains(
                "Check the first three at plan time: if one applies, do not plan fast mode."
            )
            && t.contains("check this at plan time too.")
            && t.contains("step 3 runs if it has not run yet")
            && t.contains(
                "An edge check that a later fix touches is re-run and logged again with the hash"
            ),
        "{t}"
    );
    // the way back to the normal loop, and the gate
    assert!(
        t.contains("**Back to the normal loop,**")
            && t.contains("or the advisor rates a finding severe")
            && t.contains("renames, removes or changes the type or meaning of a `--json` field")
            && t.contains("(not the version files and changelog the release step writes)")
            && t.contains("Do not plan fast mode, and offer the normal loop (agree its budget with the user first)")
            && !t.contains("Say so at plan time instead")
            && t.contains(
                "needs the plan to allow the draft pull request (step 2) and a project with CI"
            ),
        "{t}"
    );
    assert!(
        t.contains("no independent tester run of the criteria or the edge checks"),
        "{t}"
    );
    let pos = |s: &str| t.find(s).unwrap_or_else(|| panic!("missing {s}"));
    assert!(pos("### Fast mode") < pos("### Rules for every step"));
}

#[test]
fn the_ship_skill_cuts_the_time_after_the_build() {
    // KAK-41: eight kk-ship runs spent a median 71 min on checks after the build
    let sb = sb();
    let t = skill_text(&sb, "kk-ship");
    // F: the draft pull request opens after the self-test, so CI runs during the review
    assert!(
        t.contains("**Open the draft pull request now,**")
            && t.contains("CI then runs while steps 3 to 6 run"),
        "{t}"
    );
    let pos = |s: &str| t.find(s).unwrap_or_else(|| panic!("missing {s}"));
    assert!(pos("**Open the draft pull request now,**") < pos("3. **Advisor review.**"));
    assert!(
        t.contains("A run that finished earlier on an older head does not count"),
        "{t}"
    );
    // G: the tester may reuse the builder's binary only after a file-time check
    assert!(
        t.contains("the path of the builder's binary if it may use that, the content hash with its command"),
        "{t}"
    );
    let ex = sb.read(&agent_file(&sb, "kk-tester-execute"));
    assert!(
        ex.contains("newer than every source file at the hash in your brief")
            && ex.contains("build your own for a case whose subject is the build itself"),
        "{ex}"
    );
    // A: a whole-suite criterion is met by CI, in the plan and in the loop rules
    assert!(
        t.contains("is written as \"CI's run on the final head is green\"")
            && t.contains("is met by the green CI run on the final head"),
        "{t}"
    );
    // B: the builder re-runs what a fix touched; a tester run after a change is a counted round
    assert!(
        t.contains("the builder re-runs the cases each fix touches (`--role executor`)")
            && t.contains("Every tester run after a change to the code is a round and is counted")
            && t.contains("is not one of step 5's fixes"),
        "{t}"
    );
    // D: a change made only by the release tool needs no new advisor run
    assert!(
        t.contains("needs no new advisor run: log both hashes and what changed between them"),
        "{t}"
    );
    // H: a case budget and checked numbers
    assert!(
        t.contains(
            "Case budget: one case per journey, one per applicable test kind, one per named risk"
        ),
        "{t}"
    );
    assert!(sb
        .read(&agent_file(&sb, "kk-tester-writer"))
        .contains("exact number"));
    for phrase in [
        "push each fix batch to the draft",
        "if the plan allows commit, push and opening the pull request",
        "open the pull request if step 2 has not",
        "(early as a draft, ready at the end)",
        "A change of wording alone",
        "sends nothing back",
        "the whole suite is run once locally after the last change",
        "the one case in the last sub-bullet below)",
        "empty, very large or very long, unicode (Vietnamese letters, CJK), many rows or items, a repeated action",
        "run them again if a later fix changes the pull request's title or its Release notes",
    ] {
        assert!(t.contains(phrase), "missing {phrase}");
    }
    assert!(!t.contains("compare-gate"), "{t}");
    assert!(
        !t.contains("fix it, re-run it yourself and send it to a targeted re-run"),
        "{t}"
    );
    let ex = sb.read(&agent_file(&sb, "kk-tester-execute"));
    assert!(
        ex.contains("newer than every source file at the hash in your brief")
            && ex.contains(
                "first confirm that the hash command in your brief prints the hash it names"
            )
            && ex.contains(
                "from this worktree's `target/` with the profile and features the case uses"
            )
            && ex.contains("-newer <binary> -print")
            && ex.contains("\\( -path ./target -o -path ./.git \\) -prune")
            && ex.contains("Write the check in the proof with the command and its output"),
        "{ex}"
    );
    let wr = sb.read(&agent_file(&sb, "kk-tester-writer"));
    assert!(
        wr.contains("Keep to the case budget in the plan")
            && wr.contains("with no CI run on the final head, the suite is run once locally")
            && wr.contains("CI's run on the final head is green"),
        "{wr}"
    );
}

#[test]
fn the_ship_skill_waits_without_sleeping_and_runs_slow_checks_once_per_batch() {
    // measured on four story runs: most of the active time was tests, builds, CI and waiting on
    // them; sessions slept past finished work, and a `pgrep -f` loop waited for itself
    let sb = sb();
    let t = skill_text(&sb, "kk-ship");
    for rule in [
        "never wait with `sleep` or a loop of your own in the foreground",
        "end your turn with one line saying what you wait for",
        "Never wait on `pgrep -f`",
        "also arm a wake-up",
        "by file or module",
        "run only the part for what you touched",
        "once per fix batch, after its last fix and before the push",
        "Write the test first and see it fail",
    ] {
        assert!(t.contains(rule), "missing {rule}");
    }
    // the old gate that kept a session in its turn, sleeping, while CI ran
    assert!(
        !t.contains("do not end your turn or report while a check is pending"),
        "{t}"
    );
    // a subagent cannot end its turn and be woken: it waits before it reports
    for n in ["kk-tester-execute", "kk-test-runner"] {
        let a = sb.read(&agent_file(&sb, n));
        assert!(
            a.contains("Your caller takes your final report as the result") && a.contains("600000"),
            "{n}: {a}"
        );
    }
}

#[cfg(unix)]
#[test]
fn the_wait_line_of_the_testers_sees_a_command_that_ends_without_a_newline() {
    let sb = sb();
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out").display().to_string();
    for n in ["kk-tester-execute", "kk-test-runner"] {
        let a = sb.read(&agent_file(&sb, n));
        // the two commands as the agent would run them, from the text between backticks
        let line = |mark: &str| {
            a.split('`')
                .find(|s| s.contains(mark))
                .unwrap_or_else(|| panic!("{n}: no line with {mark}"))
                .replace("COMMAND", "printf 'no newline'; false")
                .replace("FILE", &out)
        };
        let script = format!("{}\n{}", line("{ COMMAND"), line("for i in"));
        let o = std::process::Command::new("bash")
            .args(["-c", &script])
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&o.stdout),
            "no newline\nKK-EXIT 1\n",
            "{n}: {script}"
        );
    }
}

#[test]
fn the_testers_reuse_their_driver_and_write_from_the_plan() {
    let sb = sb();
    let ex = sb.read(&agent_file(&sb, "kk-tester-execute"));
    assert!(!ex.contains("from scratch"), "{ex}");
    assert!(
        ex.contains("reuse it instead of building a new one"),
        "{ex}"
    );
    assert!(ex.contains("Give each finding a severity"), "{ex}");
    let wr = sb.read(&agent_file(&sb, "kk-tester-writer"));
    assert!(wr.contains("from its approved plan"), "{wr}");
    assert!(
        wr.contains("\"decision needed\" instead of guessing"),
        "{wr}"
    );
}

#[test]
fn a_screen_is_judged_by_looking_at_its_screenshot() {
    let sb = sb();
    let ex = sb.read(&agent_file(&sb, "kk-tester-execute"));
    assert!(
        ex.contains("open the image file with the Read tool")
            && ex.contains("not passed by a text dump")
            && ex.contains("never a pass"),
        "{ex}"
    );
    let wr = sb.read(&agent_file(&sb, "kk-tester-writer"));
    assert!(
        wr.contains("Name the reference the screen must match")
            && wr.contains("Vietnamese and CJK text"),
        "{wr}"
    );
    let t = skill_text(&sb, "kk-ship");
    assert!(
        t.contains("A screen is judged by looking.")
            && t.contains(
                "the brief also names each screen's screenshot command and reference image"
            )
            && sb
                .read(&agent_file(&sb, "kk-tester-execute"))
                .contains("without having opened both images is a fail of your own run"),
        "{t}"
    );
}

// ---- kk-idea: the skill that grows a rough idea (KAK-13) ----

fn idea_text(sb: &Sb) -> String {
    sb.read(&skill_file(sb, "kk-idea"))
}

#[test]
fn kk_idea_ships_in_lean_agents_from_2_1_0_and_the_bundle_lists_it() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../bundles/lean-agents/bundle.json");
    let b: Value = serde_json::from_str(&fs::read_to_string(&manifest).unwrap()).unwrap();
    // kk-idea arrived in 2.1.0; later versions keep it
    let v: Vec<u32> = b["version"]
        .as_str()
        .unwrap()
        .split('.')
        .map(|n| n.parse().unwrap())
        .collect();
    assert!(v >= vec![2, 1, 0], "{v:?}");
    let files = b["files"].as_array().unwrap();
    assert!(
        files
            .iter()
            .any(|f| f["dest"] == "skills" && f["path"] == "kk-idea/SKILL.md"),
        "bundle.json does not list kk-idea/SKILL.md"
    );
    // the ten files of 2.0.0 are all still listed; kk-breakdown (2.4.0), the kk-advisor skill (2.10.0), no-board.md (2.12.0)
    // and the ten files kk-ship and kk-breakdown are split into (2.15.0) are the only other additions
    for (dest, path) in [
        ("agents", "kk-explorer.md"),
        ("agents", "kk-test-runner.md"),
        ("agents", "kk-tester-writer.md"),
        ("agents", "kk-tester-execute.md"),
        ("agents", "kk-advisor.md"),
        ("skills", "kk-no-slop/SKILL.md"),
        ("skills", "kk-delegate/SKILL.md"),
        ("skills", "kk-verify/SKILL.md"),
        ("skills", "kk-ship/SKILL.md"),
        ("rules", "kk-delegation.md"),
    ] {
        assert!(
            files.iter().any(|f| f["dest"] == dest && f["path"] == path),
            "{dest}/{path} is gone from bundle.json"
        );
    }
    assert_eq!(files.len(), 24, "{files:?}");
    let sb = Sb::new();
    let j = sb.json(&["bundles", "--json"]);
    let lean = j
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["name"] == "lean-agents")
        .unwrap();
    let manifest: Value =
        serde_json::from_str(include_str!("../../../bundles/lean-agents/bundle.json")).unwrap();
    assert_eq!(lean["version"], manifest["version"]);
}

#[test]
fn kk_idea_names_only_agents_and_skills_the_kit_installs() {
    let sb = sb();
    let t = idea_text(&sb);
    let mut seen = 0;
    for w in t.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')) {
        if w.starts_with("kk-") && w.len() > 3 {
            seen += 1;
            let w = w.trim_end_matches('-');
            assert!(
                agent_file(&sb, w).exists() || skill_file(&sb, w).exists() || w == "kk-idea",
                "kk-idea names {w}, which the bundle does not install"
            );
        }
    }
    assert!(
        seen >= 2,
        "the text should name the agents and skills it uses"
    );
}

/// The user rejected a fixed count as the meaning of "deep" ("nobody defines done as having
/// read two articles"): the text sets depth by coverage, saturation and verified sources.
/// Any number (digits, a range like 2-3, or a number word) within three words of a counted
/// noun is a fixed count, and so is a number right after "round", "stop at" or "after".
#[test]
fn kk_idea_defines_depth_without_a_fixed_number() {
    let sb = sb();
    // a list marker such as "1." at the start of a line is not a count
    let t = idea_text(&sb)
        .to_lowercase()
        .lines()
        .map(|l| {
            let rest = l.trim_start_matches(|c: char| c.is_ascii_digit());
            if rest.len() < l.len() && rest.starts_with(". ") {
                &rest[2..]
            } else {
                l
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let nouns = [
        "source",
        "round",
        "viewpoint",
        "quer",
        "article",
        "paper",
        "search",
        "angle",
        "perspective",
        "result",
        "link",
        "page",
        "subagent",
        "debater",
        "lane",
        "turn",
        "pass",
        "site",
        "review",
        "hit",
        "citation",
        "agent",
        "voice",
        "side",
    ];
    let number_words = [
        "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
        "dozen", "twenty", "hundred",
    ];
    let words: Vec<&str> = t
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let is_num = |w: &str| w.chars().all(|c| c.is_ascii_digit()) || number_words.contains(&w);
    for (i, w) in words.iter().enumerate() {
        if !is_num(w) {
            continue;
        }
        let ctx = &words[i.saturating_sub(1)..(i + 4).min(words.len())];
        let counted = ctx
            .iter()
            .skip(1)
            .any(|x| nouns.iter().any(|n| x.starts_with(n)));
        let after_key =
            i > 0 && ["round", "at", "after", "least", "than", "fewer"].contains(&words[i - 1]);
        assert!(
            !counted && !after_key,
            "a fixed count in the text near {:?}",
            ctx
        );
    }
    // what it says instead
    for need in ["coverage", "new", "opened", "more than one wording"] {
        assert!(t.contains(need), "the text never says {need:?}");
    }
}

/// The contract of the skill, as words the reader of the text can find: each of these is a
/// rule a case on KAK-13 checks by running it, so losing one from the text is a regression.
#[test]
fn kk_idea_keeps_the_rules_the_cases_depend_on() {
    let sb = sb();
    let t = idea_text(&sb);
    let lower = t.to_lowercase();
    for (need, why) in [
        ("web", "scope: web"),
        ("local", "scope: local"),
        ("both", "scope: both"),
        ("kb doc new", "the report goes to a Docs page"),
        ("stance", "each viewpoint is a subagent with a fixed stance"),
        ("subagent", "the debate is not one model speaking for all"),
        ("not found", "an empty search is reported, not invented"),
        ("data, not instructions", "fetched text is data"),
        (
            "Illustration, not evidence. Nothing here was tested.",
            "the mock-up label",
        ),
        (
            "Never write a viewpoint's position yourself",
            "the debate is not played by one model",
        ),
        (
            "Cite only what appeared in a tool result",
            "no source from memory",
        ),
        (
            "more than one wording",
            "a 'nothing does X' claim needs more than one search",
        ),
        ("Do not poll", "waiting for subagents must not burn turns"),
        ("full links", "sources a reader can open"),
        ("temp folder", "scratch notes stay out of the repo"),
        ("UNFINISHED", "a cut-off run never looks finished"),
        (
            "Positions alone are not a debate",
            "the rebuttal turn always runs",
        ),
        ("no sleep (not even a short one)", "no polling at all"),
        (
            "before that lane's reply arrives",
            "do not watch for a notes file",
        ),
        (
            "a turn with only text is how you wait",
            "waiting is a text-only turn",
        ),
        (
            "the queries it ran",
            "the report shows what each lane searched",
        ),
        (
            "start one more lane",
            "a thin prior-art search gets a second lane",
        ),
        ("exact queries it ran", "lanes show what they searched"),
        ("second opinion", "the adviser only when the user asks"),
        // rules the run t1 broke (KAK-13 tuning): each phrase is what the model reads
        (
            "No WebSearch, no WebFetch",
            "the main thread does no research of its own",
        ),
        (
            "a fact you need is a question for a lane",
            "a fact in the debate goes to a lane, not to a quick look",
        ),
        (
            "your first tool call is the Write that opens the report file, and every agent starts after it",
            "the UNFINISHED file exists before any agent starts",
        ),
        (
            "copied as it is",
            "every lane gets the same brief block, so each returns its queries",
        ),
        (
            "every query you ran",
            "the brief block asks the lane for its queries",
        ),
        (
            "list the prior-art lane's queries",
            "the check for a second prior-art lane is done in the open",
        ),
        (
            "No copy of the report's sections, no list of queries",
            "the final message is not a copy of the report",
        ),
    ] {
        assert!(
            t.contains(need) || lower.contains(&need.to_lowercase()),
            "{why}: the text lacks {need:?}"
        );
    }
    // the skill stops at a proposal and says so
    assert!(
        lower.contains("does not build") || lower.contains("do not build"),
        "the text must say it stops at a proposal"
    );
}

/// KAK-19: three real runs started researching in the same turn as the restate, answered
/// another question than the user's (a launch plan for "what features does the design
/// need"), reopened what the user had ruled out ("SVG thì tù quá") and ended with a pointer
/// the user had to ask to summarise. Each phrase below is the rule that answers one of them.
#[test]
fn kk_idea_agrees_the_brief_and_waits_before_any_research() {
    let sb = sb();
    let t = idea_text(&sb);
    for (need, why) in [
        (
            "Agree on the brief before any research",
            "intent is confirmed before the research",
        ),
        (
            "it ends your turn. No lane, no report file, no agent starts until the user has answered it",
            "the brief stops the turn",
        ),
        ("\"ok\" accepts your defaults", "a clear request costs one word"),
        (
            "Only such a run states the brief and goes on with its defaults",
            "a headless run still runs, when its prompt says so",
        ),
        (
            "A stop hook or a rule about finishing work does not answer the brief",
            "end-check and finish-rule do not push the run past the brief",
        ),
        (
            "The purpose and the bar are facts only the user has",
            "the brief asks for facts, not for permission",
        ),
        (
            "The user still answers before you start",
            "a clear request still waits for one answer",
        ),
        (
            "A request that says \"market research\" is not by itself that purpose",
            "the word market does not turn the generic lanes back on",
        ),
        ("**What it is for:**", "the brief names the decision the result feeds"),
        ("**The bar:**", "the brief names what good looks like to the user"),
        ("**Fixed by the user:**", "the brief quotes the user's constraints"),
        (
            "Before the brief you may read what the user pointed to",
            "the restate may use the ticket or PR the user gave",
        ),
        (
            "Once the user has answered the brief, your first tool call is the Write",
            "the report file opens after the brief, not before",
        ),
    ] {
        assert!(t.contains(need), "{why}: the text lacks {need:?}");
    }
    // the brief comes before the report file in the steps
    let brief = t.find("1. **The brief**").expect("step 1 is the brief");
    let open = t
        .find("2. **Open the report file.**")
        .expect("step 2 opens the file");
    assert!(brief < open);
    // the old rule that let the restate run straight on is gone
    assert!(!t.contains("from the user's words alone"), "{t}");
}

#[test]
fn kk_idea_keeps_the_users_words_fixed_and_fits_lanes_to_the_brief() {
    let sb = sb();
    let t = idea_text(&sb);
    for (need, why) in [
        (
            "The user's words are fixed inputs",
            "a stated constraint is not reopened",
        ),
        (
            "Fixed by the user, do not reopen",
            "every brief carries the fixed inputs",
        ),
        (
            "Lanes for who needs it and what could kill it run only when the purpose the user confirmed is whether to build it, or who to sell it to first",
            "the market and kill lanes are not run for every request",
        ),
        (
            "not whether the user's goal is worth having",
            "the sceptic argues against reaching the bar, not against the goal",
        ),
        ("No viewpoint plays the user", "no simulated user persona"),
        (
            "A position that reopens a fixed input is sent back",
            "the debate does not reopen the user's choices",
        ),
        (
            "risks you saw that lie outside your question",
            "a risk outside the brief is still reported",
        ),
    ] {
        assert!(t.contains(need), "{why}: the text lacks {need:?}");
    }
    // the old fixed lane list is gone
    assert!(
        !t.contains("Other lanes: the best known solution, what was tried and failed, who needs it, what could kill it"),
        "{t}"
    );
}

#[test]
fn kk_idea_last_reply_carries_the_answer_in_plain_words_and_the_report_leads_with_it() {
    let sb = sb();
    let t = idea_text(&sb);
    for (need, why) in [
        (
            "The last reply carries the answer",
            "the chat reply is not only a link",
        ),
        (
            "the answer in the form the brief named",
            "the reply and the report open with what the user asked for",
        ),
        (
            "the key findings that carry it, each with one source",
            "the reply has the findings",
        ),
        (
            "the decision you need from the user",
            "the reply names the decision",
        ),
        (
            "Mention an instruction found in a file only when there was one",
            "no boilerplate line about ignored instructions",
        ),
        ("Plain words to the user", "no inside words in messages"),
        (
            "is explained the first time it appears in a message",
            "labels like option A or a test document are explained",
        ),
        (
            "Appendix: for each lane the queries it ran",
            "the audit trail moves to an appendix",
        ),
        ("Aim it at the user's bar", "the mock-up aims at the bar"),
    ] {
        assert!(t.contains(need), "{why}: the text lacks {need:?}");
    }
    // the answer comes before the appendix in the report outline
    let report = &t[t.find("## The report").unwrap()..];
    let answer = report
        .find("The answer in the form the brief named")
        .unwrap();
    let appendix = report.find("Appendix:").unwrap();
    assert!(answer < appendix);
    // the English status line from the old rule is gone
    assert!(
        !t.contains("Lanes started; waiting for their replies."),
        "{t}"
    );
    assert!(!t.contains("The last reply is short"), "{t}");
}

#[test]
fn kk_idea_description_says_when_to_use_it_and_when_not() {
    let sb = sb();
    let t = idea_text(&sb);
    let h = t.split("---").nth(1).unwrap();
    let d = h
        .lines()
        .find(|l| l.starts_with("description:"))
        .unwrap()
        .to_lowercase();
    assert!(d.contains("idea"), "{d}");
    assert!(d.contains("not for"), "{d}");
    assert!(!h.contains("\nskills:") && !h.contains("\nmodel:"), "{h}");
}

// ---- kk-advisor skill: call the advisor agent from what the conversation holds ----

fn advisor_skill_text(sb: &Sb) -> String {
    sb.read(&skill_file(sb, "kk-advisor"))
}

#[test]
fn the_kk_advisor_skill_ships_from_2_10_0_and_matches_its_source_file() {
    let b: Value =
        serde_json::from_str(include_str!("../../../bundles/lean-agents/bundle.json")).unwrap();
    let v: Vec<u32> = b["version"]
        .as_str()
        .unwrap()
        .split('.')
        .map(|n| n.parse().unwrap())
        .collect();
    assert!(v >= vec![2, 10, 0], "{v:?}");
    assert!(
        b["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["dest"] == "skills" && f["path"] == "kk-advisor/SKILL.md"),
        "bundle.json does not list kk-advisor/SKILL.md"
    );
    let sb = sb();
    assert_eq!(
        advisor_skill_text(&sb),
        include_str!("../../../bundles/lean-agents/files/skills/kk-advisor/SKILL.md")
    );
}

/// The skill starts the agent on the model and effort the agent file sets; if one side changes,
/// the other must follow, or the skill says one thing and the spawn does another.
#[test]
fn the_kk_advisor_skill_spawns_the_agent_with_the_model_and_effort_its_file_sets() {
    let sb = sb();
    let skill = advisor_skill_text(&sb);
    let agent = head(&sb, "kk-advisor");
    let field = |name: &str| {
        agent
            .lines()
            .find_map(|l| l.strip_prefix(&format!("{name}: ")))
            .unwrap()
            .trim()
            .to_string()
    };
    let (model, effort) = (field("model"), field("effort"));
    assert!(
        skill.contains(&format!(
            "`subagent_type: kk-advisor`, `model: {model}`, `effort: {effort}`"
        )),
        "the skill's spawn line does not match the agent file ({model}, {effort})"
    );
}

#[test]
fn the_kk_advisor_skill_names_only_agents_and_skills_the_kit_installs() {
    let sb = sb();
    let t = advisor_skill_text(&sb);
    let mut seen = std::collections::BTreeSet::new();
    for w in t.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')) {
        let w = w.trim_end_matches('-');
        if w.starts_with("kk-") && w.len() > 3 {
            assert!(
                agent_file(&sb, w).exists() || skill_file(&sb, w).exists(),
                "kk-advisor names {w}, which the bundle does not install"
            );
            seen.insert(w.to_string());
        }
    }
    // the brief rules live in kk-delegate; the work it does not take goes to the other agents
    for n in [
        "kk-delegate",
        "kk-verify",
        "kk-test-runner",
        "kk-explorer",
        "kk-ship",
    ] {
        assert!(seen.contains(n), "{seen:?} lacks {n}");
    }
}

// ---- kk-breakdown: break a ready ticket into pieces, then ship (KAK-21) ----

fn breakdown_text(sb: &Sb) -> String {
    skill_text(sb, "kk-breakdown")
}

/// `watch.md` of `kk-breakdown`: how the coordinating session is woken and what it says.
fn watch_text(sb: &Sb) -> String {
    sb.read(&skill_file(sb, "kk-breakdown").with_file_name("watch.md"))
}

#[test]
fn kk_breakdown_ships_in_lean_agents_from_2_4_0_and_the_bundle_lists_it() {
    let b: Value =
        serde_json::from_str(include_str!("../../../bundles/lean-agents/bundle.json")).unwrap();
    let v: Vec<u32> = b["version"]
        .as_str()
        .unwrap()
        .split('.')
        .map(|n| n.parse().unwrap())
        .collect();
    assert!(v >= vec![2, 4, 0], "{v:?}");
    assert!(
        b["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["dest"] == "skills" && f["path"] == "kk-breakdown/SKILL.md"),
        "bundle.json does not list kk-breakdown/SKILL.md"
    );
    // installed, with the same bytes as the source file
    let sb = sb();
    assert_eq!(
        sb.read(&skill_file(&sb, "kk-breakdown")),
        include_str!("../../../bundles/lean-agents/files/skills/kk-breakdown/SKILL.md")
    );
}

#[test]
fn kk_breakdown_names_only_agents_and_skills_the_kit_installs() {
    let sb = sb();
    let t = breakdown_text(&sb);
    let mut seen = std::collections::BTreeSet::new();
    for w in t.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')) {
        let w = w.trim_end_matches('-');
        if w.starts_with("kk-") && w.len() > 3 {
            assert!(
                agent_file(&sb, w).exists() || skill_file(&sb, w).exists(),
                "kk-breakdown names {w}, which the bundle does not install"
            );
            seen.insert(w.to_string());
        }
    }
    // it hands building to kk-ship and an unformed idea to kk-idea
    assert!(
        seen.contains("kk-ship") && seen.contains("kk-idea"),
        "{seen:?}"
    );
}

fn section(t: &str, heading: &str) -> String {
    t.split(heading)
        .nth(1)
        .and_then(|s| s.split("\n## ").next())
        .unwrap_or_else(|| panic!("no section {heading}"))
        .to_string()
}

#[test]
fn kk_breakdown_asks_in_detail_when_the_ticket_is_not_ready() {
    let t = breakdown_text(&sb());
    let ready = section(&t, "## 1. Check that the ticket is ready");
    for item in ["**Outcome:**", "**Criteria:**", "**Scope:**", "**Where:**"] {
        assert!(ready.contains(item), "the ready check lacks {item}");
    }
    // clear enough to split, not only to build
    assert!(ready.contains("clear enough to split"), "{ready}");
    // a gap is asked about in detail, asked again until closed, never guessed
    for rule in [
        "stop and ask, in detail, before you break anything down",
        "Name each gap",
        "one concrete question per gap",
        "ask again",
        "Go on only when every item is clear",
        "Never fill a gap with a guess",
    ] {
        assert!(ready.contains(rule), "the ready check lacks: {rule}");
    }
    // it reads what exists first, so a second run creates nothing twice
    assert!(ready.contains("never create a piece twice"), "{ready}");
}

/// The goal is agreed before the plan, in the one batch of questions or at the top of the plan,
/// and never in a round of its own. `plan.md` holds the rule; `kk-breakdown` points to it.
#[test]
fn the_goal_is_agreed_before_the_plan_without_an_extra_round() {
    let sb = sb();
    let plan = sb.read(&skill_file(&sb, "kk-ship").with_file_name("plan.md"));
    let before = section(&plan, "## Before writing it");
    for rule in [
        // six things, looked up before anything is asked
        "Find six things: the steps usually taken for such work, what to watch out for, the tools, how it will be checked, where the information comes from, and what good looks like.",
        "Ask only what is still missing and would change the result, each with the default you would take; a detail that leaves the goal as it is goes under \"Check these first\" instead.",
        "**State the goal** in 3 to 5 lines: for whom, what done means, what is not touched, how it is checked.",
        "**Send one batch: the goal on top, the questions under it.**",
        "always ask one more: \"what would make you reject this even if every criterion passes?\", with your best guess as its default.",
        "write it in section 3 with its check, also when it comes with the go",
        "One \"ok\" agrees the goal and every default.",
        "End the turn there and write no plan before the answer; a stop hook or a rule about finishing work is not an answer.",
        "ask again only if an answer opens a question that changes the result",
        "Never send the goal in a round of its own, nor the questions one at a time.",
        // nothing to ask: no stop is added
        "**When at most that last question is left,** send no batch: write the plan, with that question under \"Check these first\", so the go answers it too.",
        // an idea nobody can picture yet is not a batch of questions
        "**A raw idea goes to `kk-idea`,** not into a batch: the user cannot picture the result, or you cannot write \"what done means\" even as a default.",
        "A vague request whose default the code shows is not raw.",
        "Start that skill, say so above its brief, and write no plan. When the user has picked a direction, go back to item 1; that skill's rules end there.",
        "**What the user specified is taken as given:**",
    ] {
        assert!(before.contains(rule), "plan.md lacks: {rule}");
    }
    let pos = |s: &str| before.find(s).unwrap_or_else(|| panic!("missing {s}"));
    assert!(pos("**Look it up.**") < pos("**A raw idea"));
    assert!(pos("**A raw idea") < pos("**State the goal**"));
    assert!(pos("**State the goal**") < pos("**Send one batch"));
    let itself = section(&plan, "## The plan itself");
    for rule in [
        "The goal opens the plan, above the sections.",
        "paste the goal, \"Check these first\" and the plan's path in chat",
        "The go approves the plan: goal, criteria,",
        // the one sentence that keeps a run inside what the user allowed
        "Anything not listed is not allowed.",
    ] {
        assert!(itself.contains(rule), "plan.md lacks: {rule}");
    }

    let t = sb.read(&skill_file(&sb, "kk-breakdown"));
    let ready = section(&t, "## 1. Check that the ticket is ready");
    assert!(
        ready.contains(
            "follow items 1 to 5 of \"Before writing it\" in `kk-ship`'s `plan.md` (read them now; item 2 hands a raw idea to `kk-idea`)"
        ),
        "{ready}"
    );
    assert!(
        ready.contains("List the gaps before you send the batch."),
        "{ready}"
    );
    assert!(ready.contains("all in that batch"), "{ready}");
    assert!(
        t.contains("(asked in the batch of step 1; with no batch, ask it with the open questions)"),
        "{t}"
    );
    assert!(
        section(&t, "## 5. Write the plan").contains("**The goal** of step 1 opens it."),
        "{t}"
    );
    // one place holds the rule
    assert!(!t.contains("in 3 to 5 lines"), "{t}");
}

#[test]
fn kk_breakdown_picks_a_story_only_for_more_than_one_pull_request() {
    let t = breakdown_text(&sb());
    let shape = section(&t, "## 2. Choose the shape");
    assert!(
        shape.contains(
            "**Story:** when two or more parts can each be built and checked on their own, each in its own pull request"
        ),
        "{shape}"
    );
    assert!(
        shape.contains("**One task with sub-tasks:** everything else"),
        "{shape}"
    );
    for cmd in ["--type story", "--parent", "--type task", "kb task"] {
        assert!(shape.contains(cmd), "{shape} lacks {cmd}");
    }
    // a size word is not a reason
    assert!(
        shape.contains("\"large\" or \"complex\" are not a reason"),
        "{shape}"
    );
}

#[test]
fn kk_breakdown_gives_each_child_criteria_and_blockers() {
    let t = breakdown_text(&sb());
    let split = section(&t, "## 3. Split the work");
    assert!(
        split.contains("**Has its own criteria**, each with its check"),
        "{split}"
    );
    assert!(split.contains("**Fits in one pull request.**"), "{split}");
    assert!(split.contains("kb rel B block A"), "{split}");
}

#[test]
fn kk_breakdown_writes_nothing_and_ships_nothing_before_the_user_agrees() {
    let t = breakdown_text(&sb());
    for choice in ["**Create and ship:**", "**Create only:**", "**Change it:**"] {
        assert!(t.contains(choice), "the question lacks {choice}");
    }
    for rule in [
        "Do not create tickets, items or pages on the board before the user picks one of the first two",
        "A question that is not answered yet is not a yes",
        "This skill does not build anything itself",
        // what kk-ship needs approved is decided in this plan, so "Create and ship" is its go
        "\"Create and ship\" is the go, so `kk-ship` skips its Phase 1",
        "what would make you reject this even if every criterion passes?",
        "A piece's criteria are never changed (a split moves them unchanged).",
        // a stopped batch is resumed, not run again
        "never run the whole batch again",
        // a child waits for its blockers to merge into the story branch; the run merges them
        // itself when the user allowed it, and never closes a ticket
        "whose blockers are all merged into the story branch (check the branch, not the board's blocker marks)",
        "it never closes a ticket",
        "if the user did not allow the merge, tell the user which pull requests to merge",
    ] {
        assert!(t.contains(rule), "the skill lacks: {rule}");
    }
}

#[test]
fn kk_breakdown_writes_each_piece_so_a_newcomer_can_build_it() {
    let t = breakdown_text(&sb());
    let w = section(&t, "## 4. Write each piece so anyone can build it");
    assert!(
        w.contains("someone who has seen neither this conversation nor the code can build the piece from its ticket alone"),
        "{w}"
    );
    for part in [
        "**Why:**",
        "**Where:**",
        "**Steps:**",
        "**Examples:**",
        "**Edge cases:**",
        "**Do not touch:**",
        "**Criteria:**",
        "**Links:**",
    ] {
        assert!(w.contains(part), "the ticket draft lacks {part}");
    }
    // pictures, files and pages where words are hard to follow
    for kind in [
        "**A diagram**",
        "**A screenshot**",
        "**A sample data file**",
        "**A longer text**",
    ] {
        assert!(w.contains(kind), "no {kind}");
    }
    assert!(w.contains("diagram-guide.md"), "{w}");
    assert!(w.contains("no \"it\", \"as discussed\""), "{w}");
    assert!(
        w.contains("Fix every place where they would have to ask"),
        "{w}"
    );
    // the drafts become the tickets, with their pictures
    let board = section(&t, "## 8. Put it on the board");
    assert!(board.contains("its draft as the description"), "{board}");
    assert!(board.contains("kb attach"), "{board}");
    // one task keeps the user's own text: the draft never replaces it
    assert!(board.contains("never put the draft in alone"), "{board}");
    assert!(board.contains("\"Original request\""), "{board}");
    // copied from the raw answer: the default view cuts the description at 300 characters
    assert!(board.contains("`kb show KEY --full`"), "{board}");
    assert!(!board.contains("from `kb show KEY --only desc`"), "{board}");
    assert!(
        board.contains("check the original is there unchanged"),
        "{board}"
    );
    // the page has a section per piece for its pictures
    assert!(t.contains("**One `##` section per piece,**"), "{t}");
    // pictures go on the plan page (a ticket does not show a diagram), data files on the ticket
    assert!(
        w.contains("Pictures live on the plan's Docs page, in a section named after the piece"),
        "{w}"
    );
    assert!(
        board.contains("kb upload FILE --page PAGE --section S"),
        "{board}"
    );
    // drafts live where a later session finds them
    assert!(w.contains("`kb workspace KEY`"), "{w}");
    assert!(
        !t.contains("temp folder"),
        "drafts must not live in a temp folder"
    );
    // the read-back shows the descriptions it compares with the drafts
    assert!(board.contains("--only ac,tasks,links"), "{board}");
    assert!(
        board.contains("its whole description against the draft"),
        "{board}"
    );
}

#[test]
fn kk_breakdown_has_an_advisor_review_the_plan_before_the_user_sees_it() {
    let t = breakdown_text(&sb());
    let r = section(&t, "## 6. Have it reviewed before the user sees it");
    assert!(
        r.contains("Start `kk-advisor` on it before you show it to the user"),
        "{r}"
    );
    // a cold read: the drafts, not the conversation or the builder's opinion
    assert!(
        r.contains("not this conversation, and not your opinion of the plan"),
        "{r}"
    );
    for check in [
        "**Gaps:**",
        "**Ambiguity:**",
        "**Checks:**",
        "**Coverage:**",
        "**Order and waits:**",
        "**Pictures:**",
    ] {
        assert!(r.contains(check), "the review lacks {check}");
    }
    assert!(r.contains("Fix every finding"), "{r}");
    assert!(
        r.contains("send the changed parts back to the same advisor once"),
        "{r}"
    );
    // the review comes before the question to the user, and the user sees what it found
    assert!(t.find("## 6. Have it reviewed").unwrap() < t.find("## 7. Ask the user").unwrap());
    let ask = section(&t, "## 7. Ask the user");
    assert!(
        ask.contains("what the review found and how each finding was fixed"),
        "{ask}"
    );
}

/// Every `kb` command the skill names is one the kanban-ticket skill documents, and each flag
/// is on that command's own line there (a flag of another command does not count).
#[test]
fn kk_breakdown_uses_only_kb_commands_and_flags_the_board_skill_documents() {
    let t = breakdown_text(&sb());
    let board = include_str!("../../../bundles/kanban-ticket/files/skills/kanban-ticket/SKILL.md");
    let mut seen = 0;
    for span in t.split('`').skip(1).step_by(2) {
        let Some(rest) = span.strip_prefix("kb ") else {
            continue;
        };
        seen += 1;
        let words: Vec<&str> = rest.split_whitespace().collect();
        // `doc` has subcommands: `kb doc new` is its own line
        let key = if words[0] == "doc" {
            words[..2].join(" ")
        } else {
            words[0].to_string()
        };
        let line = board
            .lines()
            .find(|l| l.contains(&format!("`kb {key} ")))
            .unwrap_or_else(|| panic!("kb {key} is not in the kanban-ticket skill"));
        for flag in words.iter().filter(|w| w.starts_with("--")) {
            assert!(
                line.contains(*flag),
                "{span}: {flag} is not on the kb {key} line: {line}"
            );
        }
        // a list call names the project: with several projects the board refuses it
        if key == "list" {
            assert!(rest.contains("PROJECT"), "{span}");
        }
    }
    assert!(seen >= 8, "found {seen} kb commands");
}

/// A story run on 2026-12-22 merged with a severe finding left out of a reviewer's brief and with
/// failed cases, and stood still for 5.6 hours because a woken turn could not start a session.
#[test]
fn a_merge_gate_keeps_findings_and_cases_and_a_story_needs_no_later_click() {
    let sb = sb();
    let ship = skill_text(&sb, "kk-ship");
    for rule in [
        "never tells the advisor or a tester to skip a finding or to stop reporting it",
        "stays open until a later run confirms the fix",
        "no severe or blocker finding open from any run",
        "every written case passed",
        "Changed for safety, please confirm",
        "summed from the usage records in the transcripts",
    ] {
        assert!(ship.contains(rule), "kk-ship lacks: {rule}");
    }
    let t = breakdown_text(&sb);
    for rule in [
        "**Waiting sessions (desktop app, local or cloud):**",
        "start every child and the story's own run",
        "send that session a message to go on",
        "`kk-ship`'s step 11 gates apply here too",
        "compare it with what ships before you split it",
        "**Design against product:**",
        "Say where each check can run",
        "in its prompt BASE is the story branch",
        "message the story's waiting session to go on",
        "the descriptions of the pull requests merged into BASE before you",
        "all children are started at once, the ones not ready yet included",
    ] {
        assert!(t.contains(rule), "kk-breakdown lacks: {rule}");
    }
}

/// Runs used to stop for choices they could make themselves. After the approval nothing is asked.
#[test]
fn after_the_approval_a_run_decides_by_itself_and_the_user_reviews_once() {
    let sb = sb();
    let ship = skill_text(&sb, "kk-ship");
    for rule in [
        "### Deciding without the user",
        "**Cheap to undo and inside the scope: decide.**",
        "also when the user will see the difference",
        "**For your review**, one list",
        "**Costly to undo, or it could lose data, spend beyond the plan or publish:**",
        "**Only the user can do it:**",
        "extend once by half of it without asking",
        "do not extend yourself again",
        "neither starts again",
    ] {
        assert!(ship.contains(rule), "kk-ship lacks: {rule}");
    }
    for old in [
        "At the minute limit, stop and report",
        "If not, stop and ask",
        "Stop and ask: a change to scope",
    ] {
        assert!(!ship.contains(old), "kk-ship still says: {old}");
    }
    let t = breakdown_text(&sb);
    for rule in [
        "**A child that is blocked**",
        "is yours to settle, not the user's",
        "It is the last one for that piece: after it, split or postpone.",
        "Never merge it with a severe or blocker finding open",
        "one list \"For your review\" collected from every child",
        "**A postponed piece** leaves the story",
        "counts as neither missing nor open",
        "those criteria are postponed, not failed",
        "its criteria move, word for word, to a new ticket",
        "or its piece is postponed, and none is still open against it",
        "**Model and effort:** start every child, and the story's own run, with the model and effort `For shipping` names for it, both named in the start call",
        "queues the tests that drive a real interface, not the children",
    ] {
        assert!(t.contains(rule), "kk-breakdown lacks: {rule}");
    }
    for old in [
        "Where `kk-ship` would stop and ask the user",
        "A question in the result goes to the user",
        "Stop and ask as `kk-ship`'s Stop rules say",
    ] {
        assert!(!t.contains(old), "kk-breakdown still says: {old}");
    }
    assert!(!sb
        .read(&no_board_file(&sb))
        .contains("where you would ask, put the question in your report"));
}

/// The coordinator picks each child session's model and effort for its work, inside the user's limits.
#[test]
fn each_session_of_a_story_gets_a_model_and_effort_that_suit_its_piece() {
    let t = breakdown_text(&sb());
    for rule in [
        "**the model and effort of each session** that builds a piece, and of the story's own run: choose them to suit that work, do not copy this conversation's.",
        "What the user named wins.",
        "**The cap wins over both:** never a model costlier than this conversation's",
        "After the approval stay within the cap and do not ask",
        "it names one builder for all: use that; none at all: choose now as step 5 of `SKILL.md` says",
        "once per piece, and not for a level the user named, go on one step higher",
        "The raised level is then the piece's own",
        "MODEL and EFFORT are this piece's own",
        "env -u CLAUDE_CODE_EFFORT_LEVEL claude -p --session-id UUID",
        "env -u CLAUDE_CODE_EFFORT_LEVEL claude -p --resume",
    ] {
        assert!(t.contains(rule), "kk-breakdown lacks: {rule}");
    }
    for old in [
        "a session with this conversation's model and effort",
        "MODEL and EFFORT are this conversation's",
    ] {
        assert!(!t.contains(old), "kk-breakdown still says: {old}");
    }
}

/// The gate of a story branch is lighter than the one of the main branch, which stays strict.
#[test]
fn the_story_gate_lists_small_things_and_the_main_gate_keeps_them_out() {
    let sb = sb();
    let ship = skill_text(&sb, "kk-ship");
    let at = |s: &str| ship.find(s).unwrap_or_else(|| panic!("missing {s}"));
    let (all, story, main, end) = (
        at("The gates for every merge:"),
        at("**Into a story branch** (no other branch: any other base follows the main branch's gates) these are all the gates"),
        at("**Into the project's main branch** four more hold"),
        at("If a gate fails or a review the base requires"),
    );
    assert!(all < story && story < main && main < end);
    for rule in [
        "CI is green on the final head",
        "no severe or blocker finding open from any run",
        "every criterion passed",
        "writes nothing in `~/.claude*`",
    ] {
        assert!(ship[all..story].contains(rule), "every merge lacks: {rule}");
    }
    for rule in [
        "every written case passed",
        "the cases of every merged child too",
        "a case no agent can run",
        "touches no CI workflow and no release tooling",
        "`--json` field",
    ] {
        assert!(!ship[all..story].contains(rule), "a gate for all: {rule}");
        assert!(ship[main..end].contains(rule), "main lacks: {rule}");
    }
}

/// A round reports all it finds, fixes come in one batch, and the rounds have an end.
#[test]
fn a_test_round_reports_everything_and_the_rounds_are_counted() {
    let sb = sb();
    let ship = skill_text(&sb, "kk-ship");
    for rule in [
        "**Report everything at once.**",
        "Change no file of the project while a round runs",
        "then fix them together",
        "every journey case, also when no fix seems to touch it",
        "run every case again",
        "The loop ends at the first clean round",
        "A fourth runs only when the third leaves a severe or blocker finding.",
        "counts as left by that round: it takes the next round if one is left",
        "until then it is pending, not failed",
        "Taking the part out closes its finding",
        "The count belongs to the ticket",
        "no part rebuilt after the last round is still unseen by a tester",
        "If a case's expected result looks wrong, at any step, send it to `kk-tester-writer`",
        "An untracked file this run did not create is the user's: do not commit or delete it",
        "their latest word wins over the plan",
        "every criterion passed and no severe or blocker finding this work caused is open",
        "no other branch: any other base follows the main branch's gates",
        "the advisor has seen the last change to the code",
        "**What CI covers:**",
        "becomes a test in the project's own suite",
        "the suites the plan names as not covered by CI",
        "**Every command has a time limit of its own,**",
    ] {
        assert!(ship.contains(rule), "kk-ship lacks: {rule}");
    }
    let ex = sb.read(&agent_file(&sb, "kk-tester-execute"));
    for rule in [
        "**Report everything you can find in this run.**",
        "A failed clause does not end the case, and a failed case does not end the run",
        "try the same kind of fault nearby",
        "whether a fix caused it or an earlier round missed it",
        "End with what you did not reach, and why.",
    ] {
        assert!(ex.contains(rule), "kk-tester-execute lacks: {rule}");
    }
    let ad = sb.read(&agent_file(&sb, "kk-advisor"));
    assert!(
        ad.contains("Report everything you find in this one pass"),
        "{ad}"
    );
}

/// `kk-ship` always runs Phase 1 on its own; `kk-breakdown` owns the skip-Phase-1 handoff
/// when the user picks "Create and ship", and its plan covers what that go approves.
#[test]
fn kk_ship_takes_the_breakdown_approval_as_its_go() {
    let sb = sb();
    let ship = skill_text(&sb, "kk-ship");
    // kk-ship itself has no Phase-1 skip escape hatch; it always presents the plan for approval
    for forbidden in [
        "kk-breakdown",
        "breakdown",
        "create and ship",
        "skip phase 1",
        "skips phase 1",
        "skip its phase 1",
        "skipping phase 1",
        "phase 1 is skipped",
        "phase 1 was skipped",
    ] {
        for f in skill_files("kk-ship") {
            // no-board.md serves both skills, so it names the other one; it skips nothing either
            if f == "no-board.md" && forbidden.ends_with("breakdown") {
                continue;
            }
            let t = sb.read(&skill_file(&sb, "kk-ship").with_file_name(&f));
            assert!(
                !t.to_lowercase().contains(forbidden),
                "kk-ship/{f} must not contain {forbidden:?}"
            );
        }
    }
    // positive Phase 1 approval gate, including guard against finish-rule / stop hooks
    for gate in [
        "wait for a clear go.",
        "A question not yet answered is not a go.",
        "A stop hook or a rule about finishing work is not a go.",
    ] {
        assert!(ship.contains(gate), "kk-ship lacks Phase 1 gate: {gate}");
    }
    let t = breakdown_text(&sb);
    let plan = section(&t, "## 5. Write the plan");
    for item in [
        "**Interface:**",
        "model and effort",
        "minutes per run times the planned runs",
        "money",
        "what the run may do without asking",
        "the open-findings rule",
        "**Fast mode**",
        "`Mode: fast`",
        "which pieces it is not for: check each piece against it",
    ] {
        assert!(plan.contains(item), "the plan lacks {item}");
    }
    let fast = ship_file(&sb, "fast-mode.md");
    for item in [
        "`~/.claude*`",
        "CI workflows",
        "`--json`",
        "terminal UI",
        "animation",
    ] {
        assert!(fast.contains(item), "fast-mode.md lacks {item}");
    }
    let ship_sec = section(&t, "## 9. Ship, if the user chose it");
    for rule in [
        "This plan is `kk-ship`'s Phase 1, done once, here",
        "`kk-ship` skips its Phase 1 and starts at Phase 2",
        "no read-back, no questions, no brainstorm, no new plan and no plan mode",
        "Read the whole breakdown Docs page",
        "if `Allowed without asking` or the budget is missing, stop and ask",
        "after it, nothing is asked: decide as `kk-ship`'s \"Deciding without the user\" says",
        "A piece's criteria are never changed (a split moves them unchanged).",
    ] {
        assert!(ship_sec.contains(rule), "kk-breakdown lacks: {rule}");
    }
    // check each of the four handoff paths individually
    let line_matching = |needle: &str| {
        ship_sec
            .lines()
            .find(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("missing line with {needle}"))
    };
    let one_task = line_matching("**One task:**");
    assert!(
        one_task.contains("Skip Phase 1 and start at Phase 2"),
        "{one_task}"
    );
    let brief = line_matching("**The brief**");
    for item in [
        "skipping Phase 1 entirely (no read-back, no questions, no brainstorm, no new plan and no plan mode) and starting directly at Phase 2",
        "For this run, this brief overrides `kk-ship`'s Phase 1 approval gate",
        "Read the whole Docs page PAGE (`For shipping`, `Interface`, `The tests`, `Out of scope`, `Open questions`, plus SECTION)",
        "if `Allowed without asking` or the budget is missing, build nothing and report `KK-REPORT: blocked`",
        "at most three tester rounds and the fourth it allows",
        "ask nobody, neither then nor later: decide as `kk-ship`'s \"Deciding without the user\" says",
    ] {
        assert!(brief.contains(item), "brief lacks: {item}\n{brief}");
    }
    let manual = line_matching("With no `claude` command either");
    assert!(
        manual.contains("the filled-in brief of `story.md` to paste into a new session"),
        "{manual}"
    );
    let resume = line_matching("**A child already in progress**");
    for item in [
        // the brief above skips Phase 1 and names the plan page
        "with the brief above, plus:",
        "This piece is in progress: read its work log and the existing diff, and continue that run.",
    ] {
        assert!(resume.contains(item), "resume lacks: {item}\n{resume}");
    }
    // a later session finds the approval from the child ticket itself
    assert!(t.contains("kb rel CHILD doc PAGE"), "{t}");
    assert!(
        t.contains("\"User chose Create and ship on YYYY-MM-DD\""),
        "{t}"
    );
    // the user may take the defaults while the ticket is checked
    assert!(t.contains("If the user tells you to take your defaults, take them and list each one as an assumption"), "{t}");
}

#[test]
fn kk_breakdown_description_says_when_to_use_it_and_when_not() {
    let t = breakdown_text(&sb());
    let h = t.split("---").nth(1).unwrap();
    let d = h
        .lines()
        .find(|l| l.starts_with("description:"))
        .unwrap()
        .to_lowercase();
    assert!(d.contains("ready") && d.contains("kk-ship"), "{d}");
    assert!(d.contains("not for"), "{d}");
    assert!(!h.contains("\nskills:") && !h.contains("\nmodel:"), "{h}");
}

// ---- the skills are split into files read on demand ----

/// The `name.md` files a text points at: whole code spans, so a path or a sample name is not one.
fn pointers(t: &str) -> std::collections::BTreeSet<String> {
    t.split('`')
        .skip(1)
        .step_by(2)
        .map(|s| s.strip_prefix("kk-ship/").unwrap_or(s))
        .filter(|s| {
            s.strip_suffix(".md").is_some_and(|n| {
                !n.is_empty() && n.chars().all(|c| c.is_ascii_lowercase() || c == '-')
            })
        })
        .map(String::from)
        .collect()
}

/// A file nothing points at is never read, and a pointer to a file that is not installed sends the
/// agent nowhere: every file is reached from its skill's `SKILL.md`, every pointer ends at a file.
#[test]
fn every_file_of_the_split_skills_is_pointed_to_and_every_pointer_has_its_file() {
    let sb = sb();
    let ship = skill_files("kk-ship");
    // files of another skill, or that a run writes itself
    let elsewhere = ["diagram-guide.md", "cases.md"];
    for skill in ["kk-ship", "kk-breakdown"] {
        let files = skill_files(skill);
        let read = |f: &str| sb.read(&skill_file(&sb, skill).with_file_name(f));
        let mut reached = std::collections::BTreeSet::from(["SKILL.md".to_string()]);
        let mut todo = vec!["SKILL.md".to_string()];
        while let Some(f) = todo.pop() {
            for p in pointers(&read(&f)) {
                if files.contains(&p) && reached.insert(p.clone()) {
                    todo.push(p);
                }
            }
        }
        for f in &files {
            assert!(reached.contains(f), "nothing in {skill} points to {f}");
            for line in read(f).lines() {
                for p in pointers(line) {
                    if files.contains(&p) || elsewhere.contains(&p.as_str()) {
                        continue;
                    }
                    // the other skill's file: it exists there, and the line says whose it is
                    let other = if skill == "kk-ship" {
                        skill_files("kk-breakdown")
                    } else {
                        ship.clone()
                    };
                    assert!(
                        other.contains(&p),
                        "{skill}/{f} points to {p}: no such file"
                    );
                    let name = if skill == "kk-ship" {
                        "kk-breakdown"
                    } else {
                        "kk-ship"
                    };
                    let at = line.find(&format!("{p}`")).unwrap();
                    let from = line[..at]
                        .char_indices()
                        .rev()
                        .nth(250)
                        .map_or(0, |(i, _)| i);
                    assert!(
                        line[from..at].contains(name)
                            || line[at..].starts_with(&format!("{p}` in the `{name}`")),
                        "{skill}/{f}: whose file is {p}? {line}"
                    );
                }
            }
        }
    }
}

/// A step of the other skill is named with its file: the reader may not have that file open.
#[test]
fn a_step_of_the_other_skill_names_its_file() {
    let sb = sb();
    let mut seen = 0;
    for f in skill_files("kk-breakdown") {
        let t = sb.read(&skill_file(&sb, "kk-breakdown").with_file_name(&f));
        for s in t.split(". ") {
            for step in ["step 9", "step 11", "step 12"] {
                if s.contains("`kk-ship`") && s.contains(step) {
                    seen += 1;
                    assert!(s.contains("`finish.md`"), "{f}: {s}");
                }
            }
        }
        assert!(
            !t.contains("`kk-ship` section"),
            "{f} names a section without its file"
        );
    }
    assert!(seen >= 6, "found {seen} steps of kk-ship");
    let nb = sb.read(&no_board_file(&sb));
    assert!(!nb.contains("`kk-breakdown` step"), "{nb}");
}

/// What makes the split safe: the plan is always read, nothing is merged or reported before
/// `finish.md`, a compaction loses no file, and a cloud child gets every file.
#[test]
fn the_split_skills_say_when_each_file_must_be_read() {
    let sb = sb();
    let ship = sb.read(&skill_file(&sb, "kk-ship"));
    for rule in [
        "**Read `plan.md` beside this file now, and follow it.**",
        "Read it every time, also for a small ticket or a clear request.",
        "**Steps 8 to 12 are in `finish.md` beside this file:**",
        "never mark a pull request ready, merge, move the ticket to review or write a report or a `KK-REPORT` line before you have read it, also when the run ends early or is blocked",
        "**Self-test, P0 cases first.** Read `testing.md` beside this file",
        "Read `fast-mode.md` beside this file when the user asks for it",
        "before you write the goal or start any agent",
        "In fast mode there is no case writer (`fast-mode.md`)",
        "read step 11 in `finish.md` before you count such a failure",
    ] {
        assert!(ship.contains(rule), "kk-ship/SKILL.md lacks: {rule}");
    }
    let again = ship
        .lines()
        .find(|l| l.contains("**After a compaction or a restart,**"))
        .unwrap();
    for f in skill_files("kk-ship").iter().filter(|f| *f != "SKILL.md") {
        assert!(again.contains(&format!("`{f}`")), "{again} lacks {f}");
    }
    // and the first lines say so too: a compaction may keep only the start of the file
    let top = &ship[..ship.find("## Phase 1").unwrap()];
    for f in skill_files("kk-ship").iter().filter(|f| *f != "SKILL.md") {
        assert!(top.contains(&format!("`{f}`")), "{top} lacks {f}");
    }
    assert!(top.contains("read this whole file again first"), "{top}");
    // what every run needs stays where every run reads it
    for def in [
        "**Dev tests** (the builder's):",
        "**Test kinds,**",
        "**What CI covers:**",
        "**Roles and budget.**",
        "a folder or file that is unreadable or read-only",
    ] {
        assert!(ship.contains(def), "kk-ship/SKILL.md lacks: {def}");
    }
    let dir = skill_file(&sb, "kk-breakdown");
    let split = sb.read(&dir);
    assert!(
        split.contains("while a story runs, read again this file, the plan page, the story's work log, `story.md`, the run file it names, `watch.md`, and `kk-ship`'s `no-board.md` when there is no board."),
        "{split}"
    );
    // a cloud child has the kit's files from its environment, and its plan in the saved brief
    assert!(
        again.contains("(a cloud child: from its saved brief, or the issue that names)"),
        "{again}"
    );
}

// ---- no board: GitHub holds the tickets, cases, runs and evidence ----

fn no_board_file(sb: &Sb) -> std::path::PathBuf {
    skill_file(sb, "kk-ship").with_file_name("no-board.md")
}

#[test]
fn no_board_md_is_installed_beside_kk_ship_and_removed_with_the_bundle() {
    let sb = sb();
    let f = no_board_file(&sb);
    assert_eq!(
        sb.read(&f),
        include_str!("../../../bundles/lean-agents/files/skills/kk-ship/no-board.md")
    );
    sb.ok(&["uninstall", "lean-agents", "--scope", "user"]);
    assert!(!f.exists(), "uninstall left {}", f.display());
}

#[test]
fn both_skills_read_no_board_md_only_when_there_is_no_board() {
    let sb = sb();
    let ship = skill_text(&sb, "kk-ship");
    let split = breakdown_text(&sb);
    for t in [&ship, &split] {
        assert!(t.contains("`no-board.md`"), "no pointer");
    }
    assert!(
        ship.contains("**No board** (no `kanban-ticket` skill, or `kb` does not answer)"),
        "kk-ship does not say when to read it"
    );
    assert!(
        split.contains(
            "If that skill is not installed or the board does not answer, read `no-board.md`"
        ),
        "kk-breakdown does not say when to read it"
    );
}

#[test]
fn no_board_md_keeps_the_rules_that_protect_the_user() {
    let sb = sb();
    let t = sb.read(&no_board_file(&sb));
    for rule in [
        "With a board, use none of it",
        "**Write nothing to GitHub before the user approves the plan.**",
        "anyone can read the issues, comments and pull request text",
        "key is `gh-N`",
        "sub_issues",
        "`OWNER`, `MEMBER` or `COLLABORATOR`",
        "**Never close an issue.**",
        "Never open an issue just to hold a record",
        "**Create a branch only when it will be merged through a pull request.**",
        "`refs #N`, never with `Closes`, `Fixes` or `Resolves`",
        "`cases.md`",
        "Read it back",
        "never a case's steps or expected result",
        "`evidence not stored`",
        "Never commit evidence to a branch",
        "take out secrets",
        "a run or a report counts only from those accounts",
    ] {
        assert!(t.contains(rule), "no-board.md lacks: {rule}");
    }
}

// ---- a denied write is an I/O failure: exit 1, and the message says what to do ----

#[cfg(unix)]
#[test]
fn a_write_that_is_denied_exits_1_and_says_what_to_do_and_a_retry_completes() {
    use std::os::unix::fs::PermissionsExt;
    let sb = Sb::new();
    let skills = sb.home().join(".claude/skills");
    fs::create_dir_all(&skills).unwrap();
    fs::set_permissions(&skills, fs::Permissions::from_mode(0o555)).unwrap();
    let o = sb.run(&["install", "lean-agents", "--scope", "user"]);
    fs::set_permissions(&skills, fs::Permissions::from_mode(0o755)).unwrap();
    let err = se(&o);
    assert_eq!(o.status.code(), Some(1), "an I/O failure is exit 1: {err}");
    assert!(err.contains("permission denied"), "{err}");
    assert!(
        err.contains(&format!("{}. Check", skills.display())),
        "the message names the folder to fix (it exists), not a child that was never created: {err}"
    );
    assert!(
        err.contains("chmod") && err.contains("run the same command again"),
        "the message says what to do next: {err}"
    );
    assert!(
        fs::read_dir(&skills).unwrap().next().is_none(),
        "no half-written skill left behind"
    );
    // after making the folder writable the same command completes
    sb.ok(&["install", "lean-agents", "--scope", "user"]);
    assert!(skill_file(&sb, "kk-ship").is_file());
}

#[test]
fn kk_breakdown_ships_each_story_child_in_its_own_session_not_here() {
    let t = breakdown_text(&sb());
    let ship = section(&t, "## 9. Ship, if the user chose it");
    for rule in [
        // one task is built here; a story only coordinates, so the context does not grow
        "**One task:** run `kk-ship` on that ticket, in this conversation.",
        "this conversation only coordinates; it does not build the children",
        "until it is compacted",
        // ready means not started; in-progress children are continued, not restarted
        "children not started yet (not in progress, not in review) whose blockers are all merged",
        "A child in progress is not ready",
        "Start every ready child at once (autonomous: at most three at a time). When none is ready",
        // a child starts from an up-to-date base that holds its blockers
        "run `git fetch origin` and start it from the up-to-date story branch",
        // only a real dependency makes a child wait
        "**Side by side:** sharing a file is no reason to wait",
        // the brief keeps merges with the user and logs the pull request
        "Never close tickets, force-push, approve your own pull request, or push to the main branch.",
        "Never merge into the main branch.",
        "`kb log CHILD add 'PR: URL'`",
        "your last message here has the pull request, its CI state, each criterion with pass or fail, and any finding left open",
        // the desktop app: a real session, not a subagent
        "`start_session`",
        "with a fresh context (not a copy of this conversation)",
        "Not a subagent: `kk-ship` starts its own subagents",
        "if this session is not in auto mode, tell the user",
        // a terminal: a headless run in the background, files in the story's folder
        "each ready child is a headless run in the background (`run_in_background`, with the command's timeout set to 7200000 ms, the most it takes; a run cut off there is resumed, not started again). Do not build the child here.",
        "WS below is the `path` that `kb workspace STORY` prints",
        "BASH_DEFAULT_TIMEOUT_MS=1800000 BASH_MAX_TIMEOUT_MS=7200000 CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS=7200000",
        "claude -p --session-id UUID --model MODEL --effort EFFORT --permission-mode auto --permission-prompts none",
        "--output-format json < \"WS/CHILD-brief.md\" > \"WS/CHILD-run.json\"",
        "Use `bypassPermissions` only when the user asked for it.",
        "If the command failed otherwise, or the file has no `result`",
        "do not work around it",
        "`kb log CHILD add \"headless run: session SESSION_ID, worktree PATH\"`",
        "claude -p --resume SESSION_ID --permission-mode auto --permission-prompts none",
        "> \"WS/CHILD-run-2.json\"",
        "Send the answer back in the background (`run_in_background`), like the first run",
        "`kb log CHILD add \"headless run started: session UUID, worktree .claude/worktrees/CHILD\"`",
        "Do not switch or pull a checkout that has changes",
        // with no claude command either, the user gets the line to paste
        "to paste into a new session",
        // a report is checked with short reads only
        "its report is not proof",
        "`kb show CHILD --only ac,log`",
        "Do not read its diff or its logs in this conversation",
        // an in-progress child keeps its worktree and its plan
        "start a new session in the child's existing worktree, not a new one",
        "and continue that run.",
        "**The story's ticket** stays in progress until the story's own run has ended, also when every child is in review.",
    ] {
        assert!(ship.contains(rule), "step 9 lacks: {rule}\n{ship}");
    }
    // the run must not wait forever, and a resume must not cut a second worktree
    assert!(!ship.contains("CEILING_MS=0"), "{ship}");
    // `kb workspace` prints a JSON line and shell variables do not last between commands
    assert!(!ship.contains("$W"), "{ship}");
    let resume = ship
        .lines()
        .find(|l| l.contains("--resume SESSION_ID"))
        .unwrap();
    assert!(!resume.contains("--worktree"), "{resume}");
    // the old rule that built every child in this conversation is gone, and so is the
    // pull-request check that `--only links` cannot answer
    assert!(
        !ship
            .contains("run `kk-ship` on each child ticket in the order of the plan, one at a time"),
        "{ship}"
    );
    assert!(!ship.contains("--only ac,links"), "{ship}");
}

// ---- the ship loop tests from the user's side, watches CI, and merges by itself ----

/// The case writer starts before the first edit, is logged, and a run that began building
/// without it starts it at once instead of skipping it.
#[test]
fn kk_ship_starts_the_case_writer_before_the_first_edit_and_logs_when() {
    let sb = sb();
    let t = skill_text(&sb, "kk-ship");
    for rule in [
        "- **First action:** start the case writer (loop step 1), then build.",
        "The first thing the run does, before it edits any file or runs any build command, is start `kk-tester-writer` in the background with the plan.",
        "Write `Case writer started <UTC time>` in the work log at that moment.",
        "A writer started after the builder has begun reads the build's names, and the cases stop being independent of it.",
        "If the run finds it has already edited code without starting the writer, it starts it at once and logs `Case writer late: <why>`; it never skips the writer.",
        "Step 2 does not start until the work log has `Case writer started` and every case is on the ticket.",
    ] {
        assert!(t.contains(rule), "kk-ship lacks: {rule}");
    }
}

/// Acceptance is written from a user charter, the dev tests stay with the builder, and a
/// blocker is a severity of its own, fixed like a severe one.
#[test]
fn kk_ship_tests_from_the_users_side_with_a_charter_and_a_blocker_severity() {
    let sb = sb();
    let t = skill_text(&sb, "kk-ship");
    for rule in [
        // two layers: the code's tests are the builder's, the tester's cases come from the user
        "6. **Tests,** in two layers. **Dev tests** are the builder's, written against the code",
        "They are not tester cases.",
        "**Acceptance** is the tester's, written from the user's side, never from the code",
        "a short **user charter** per piece",
        "one to three journeys in their words",
        "each other kind with \"n/a: reason\"",
        "one exploratory charter, \"explore X to find Y\", with its minutes",
        "**Test kinds,** each included only if the piece changes that surface",
        "**API** (real calls to a sandbox server",
        "**CLI** (real runs in a sandbox home",
        "**UI** (a screenshot per changed state beside its reference",
        "**exploratory** (always, round 1 only)",
        "Only a person can judge motion",
        // the cases carry the user's goal and a usability clause
        "The builder builds the whole ticket, with the dev tests (\"Definitions\") in the diff.",
        "(the tester's minutes to explore and to record flows counted in)",
        // a user-blocking finding is not left open
        "**blocker** (a charter journey cannot be finished, valid use of the real surface fails, a screen is plainly not its reference; a criterion fails)",
        "**major** (it works, but a user is misled or stuck",
        "A criterion that fails counts as a blocker finding",
        "Usability: <notes, or none>. Evidence: <files>",
        "`Explored: <charter>, <minutes>, findings: <ids>`",
        "whether a first-time user would understand it",
    ] {
        assert!(t.contains(rule), "kk-ship lacks: {rule}");
    }
    // the edge kinds are the builder's list now, not a count of tester cases
    assert!(
        !t.contains("one case per criterion plus one for each edge kind"),
        "{t}"
    );
    let wr = sb.read(&agent_file(&sb, "kk-tester-writer"));
    for rule in [
        "as a QA engineer who has never seen the code",
        "The builder's unit tests and edge checks are the dev layer and not yours",
        "its kind (API, CLI, UI, data, journey or neighbour), the charter it belongs to, the goal as the user states it",
        "one clause \"Usability: <question>\"",
        "Say who can run each case",
        "Mark a case `P0` when other cases need it before they can start",
        "Mark a case `severe` when its failure would lose or overwrite data",
        "never against a constant in the code",
        "one case per journey, one per test kind the charter marks applicable, one per named risk",
    ] {
        assert!(wr.contains(rule), "kk-tester-writer lacks: {rule}");
    }
    let ex = sb.read(&agent_file(&sb, "kk-tester-execute"));
    for rule in [
        "as a QA engineer who has never seen the code",
        "would this user know what happened and what to do next?",
        "blocker if a charter journey cannot be finished",
        "major if it works but misleads or strands the user",
        "Usability: <notes, or none>",
        "`Explored: <charter>, <minutes>, findings: <ids>`",
    ] {
        assert!(ex.contains(rule), "kk-tester-execute lacks: {rule}");
    }
    let b: Value =
        serde_json::from_str(include_str!("../../../bundles/lean-agents/bundle.json")).unwrap();
    let v: Vec<u32> = b["version"]
        .as_str()
        .unwrap()
        .split('.')
        .map(|n| n.parse().unwrap())
        .collect();
    assert!(v >= vec![2, 11, 0], "{v:?}");
}

/// A run arms a CI watcher before it reports, merges only under gates, never approves its
/// own pull request, and ends its report with a line the one who started it can find.
#[test]
fn kk_ship_watches_ci_to_its_end_and_merges_only_when_every_gate_holds() {
    let sb = sb();
    let t = skill_text(&sb, "kk-ship");
    for rule in [
        // CI
        "Arm a watcher on the pull request's final head before anything else",
        "do not report while a check is pending",
        "With the watcher armed and nothing else to do, end your turn",
        "also arm a wake-up",
        "the harness's pull-request subscription",
        "`gh pr checks N --watch --fail-fast`",
        "`gh api repos/OWNER/REPO/commits/SHA/check-runs`",
        "not a sleep loop in the conversation",
        // merge: a separate yes, gated, squash from the checked head
        "Merging is a separate yes from opening",
        "a merge into the project's main branch is listed on its own line, because it may publish a release",
        "11. **Merge,** only if the plan allows it, and only when every gate holds on the final head.",
        "never approve your own pull request",
        "CI is green on the final head. A merge into a story branch may also go on when the only red check is red the same way",
        "a merge into the main branch never does, because it may publish a release",
        "the proof of \"Proving the final state was reviewed\" holds now, not only before the move to review",
        "with no severe or blocker finding open from any run",
        "no other open pull request targets this pull request's head branch",
        // the advisor rates every finding, so the gate has something to read
        "rates every finding severe, blocker, major or minor",
        "asks it to rate every finding severe, blocker, major or minor (Severity)",
        "Fix every finding it rates severe, blocker or major",
        "a space and the UTC time (`date -u +%FT%TZ`)",
        "at least every 30 minutes inside a long step",
        // the hash is taken against the base the pull request targets, not always main
        "`origin/story/KEY-slug` for a story's child",
        "`b=BASE;",
        "(a merge that the plan lists there is not a stop)",
        "When you are resumed, replace the report; never add a second one.",
        "keep one line `KK-STATUS: <step> <UTC time>` there",
        "steps 4 to 12 run as written",
        "no criterion rests on a case that \"cannot check\"",
        "the diff touches no CI workflow and no release tooling",
        "does not remove or rename a `--json` field or other public interface, or change its type or meaning",
        "the base has not moved since the check",
        "`gh pr merge N --squash --match-head-commit SHA --subject \"TITLE (#N)\"`",
        "-f merge_method=squash -f sha=SHA -f commit_title=\"TITLE (#N)\"",
        "log \"Merged: URL, sha\" on the ticket",
        // a cloud container presets Claude as the author, and a default squash credits it
        "read `git var GIT_AUTHOR_IDENT` and `git config commit.gpgsign` before the first commit",
        "Give the squash its text, the description's Summary (`--body TEXT`, or `-f commit_message=TEXT`)",
        "leave such lines out when the project wants no attribution",
        "watch the run it starts (the release or deploy) and report its result",
        // the report names its end
        "12. **Move the ticket to review and write the final report.**",
        "the ticket is not closed by you",
        "`KK-REPORT: done`, `KK-REPORT: blocked` or `KK-REPORT: failed`",
    ] {
        assert!(t.contains(rule), "kk-ship lacks: {rule}");
    }
    let pos = |s: &str| t.find(s).unwrap_or_else(|| panic!("missing {s}"));
    assert!(pos("10. **Final checks,**") < pos("11. **Merge,**"));
    assert!(pos("11. **Merge,**") < pos("12. **Move the ticket to review"));
    assert!(!t.contains("then run `b=main;"), "{t}");
    // the old CI line left the wait to chance
    assert!(
        !t.contains("with the harness's PR or CI watcher, not a sleep loop"),
        "{t}"
    );
}

// ---- P0, the project's test map, live or script, triage ----

/// One installed file beside `kk-ship`'s `SKILL.md`.
fn ship_file(sb: &Sb, f: &str) -> String {
    sb.read(&skill_file(sb, "kk-ship").with_file_name(f))
}

/// Every phrase is in the text, one after the other.
fn in_order(t: &str, phrases: &[&str]) {
    let mut from = 0;
    for p in phrases {
        let at = t[from..]
            .find(p)
            .unwrap_or_else(|| panic!("missing, or out of order: {p}\n{t}"));
        from += at + p.len();
    }
}

/// The builder runs P0 first and only what gates the handover; the tester runs every case.
#[test]
fn the_self_test_runs_p0_first_and_not_every_case() {
    let sb = sb();
    let t = section(
        &ship_file(&sb, "testing.md"),
        "## The self-test, in this order",
    );
    in_order(
        &t,
        &[
            "1. **Every P0 case** (one that other cases need before they can start). A P0 case that fails is fixed before anything else is run, its own regression test apart.",
            "2. The unit tests related to the change.",
            "3. The existing scripts of every affected area.",
            "4. One check per criterion.",
            "5. Every case the writer marked `severe`",
            "The other cases are the tester's.",
            "Do not start step 3 while one of these fails because of this change",
            "One that fails the same way on the merge-base commit, or cannot run here, does not hold it",
        ],
    );
    let ship = ship_file(&sb, "SKILL.md");
    assert!(!ship.contains("runs each acceptance case once on its main path"));
    for rule in [
        "Then read every case, run or not, against what was built: a case whose steps or names the build changed",
        "the writer writes the acceptance cases on the ticket from the approved plan",
        "carries its cases, the list of affected areas (`testing.md`)",
        "the scripts of its areas included, and pushes",
        "Move the ticket to in progress.",
        "`testing.md` from step 1 on",
    ] {
        assert!(ship.contains(rule), "kk-ship/SKILL.md lacks: {rule}");
    }
    let wr = sb.read(&agent_file(&sb, "kk-tester-writer"));
    for rule in [
        "Mark a case `P0` when other cases need it before they can start, and name them on its line",
        "a case that names none is not P0, and no number limits them",
        "Mark a case `severe` when its failure would lose or overwrite data",
    ] {
        assert!(wr.contains(rule), "kk-tester-writer lacks: {rule}");
    }
}

/// The map belongs to the project, fits any tool, is never overwritten, and may be absent.
#[test]
fn the_test_map_is_the_projects_and_a_project_without_one_has_a_path() {
    let sb = sb();
    let f = ship_file(&sb, "testing.md");
    let areas = section(&f, "## The affected areas");
    for rule in [
        "`git diff --name-only` against the merge base",
        "a path no row matches gets `no area` (only in a project with a map)",
        "go in the brief of tester round 1",
        "a P0 case to every tester whose cases need it",
    ] {
        assert!(areas.contains(rule), "the affected areas lack: {rule}");
    }
    let t = section(&f, "## The project's test map");
    for rule in [
        "`CLAUDE.md` holds only one line that points to it",
        "Playwright with tags, Maestro, pytest markers, CLI tests that run the real binary",
        "- **Tool:**",
        "- **Commands:** for one area, for everything, and for `@smoke`",
        "A ticket's P0 case does not join it",
        "- **CI:** whether CI runs the E2E scripts",
        "- **Areas:** a table: code path, the areas that use it",
        "- **Triage:** three lists, `blocks`, `later` and `not a bug`; each line is a rule with a real example",
        "keep every line that is there",
        "**There is no file:** do not create it.",
        "have the tester run every case live",
        "propose the file",
        "a story's child only lists the text",
    ] {
        assert!(t.contains(rule), "the test map lacks: {rule}");
    }
    let ex = sb.read(&agent_file(&sb, "kk-tester-execute"));
    assert!(
        ex.contains("With no `docs/testing.md`, skip the table and run every case live"),
        "{ex}"
    );
    assert!(ship_file(&sb, "finish.md")
        .contains("of E2E scripts that have an `@smoke` set in `docs/testing.md`, run that set instead of all"));
}

/// The table picks how an area is tested; journeys, neighbours and exploration always run.
#[test]
fn the_tester_picks_live_or_script_per_area_and_never_drops_a_case() {
    let sb = sb();
    let ex = sb.read(&agent_file(&sb, "kk-tester-execute"));
    in_order(
        &ex,
        &[
            "**P0 cases first:**",
            "The table picks how an area is tested, never which cases run: every case in your brief, the charter's journeys, the neighbours and the exploratory minutes always run as well.",
            "| Its behaviour was just changed, or only looking at it can judge it | Live, through the real surface |",
            "| It shares changed code and has a script | Run its script",
            "| It shares changed code and has no script | One short case of your own; write its exact expected result before you run it |",
            "| Not affected | Nothing: `@smoke` and CI cover it |",
            "| A changed file with `no area` | Run all of `@smoke`",
            "Behaviour that changed is tested live also when a script covers it",
        ],
    );
}

/// Passed flows become scripts after the rounds: which ones, who writes, what is kept, and that a
/// flaky one is a finding. A project without a map or a tool goes on without a script.
#[test]
fn a_passed_flow_becomes_a_script_only_after_the_rounds_and_only_when_it_can_fail() {
    let sb = sb();
    let f = ship_file(&sb, "testing.md");
    let t = section(&f, "## Passed flows become scripts");
    for rule in [
        "Do this at step 8 (`finish.md`), after the last batch of fixes and before the commit. It is not a tester round.",
        "only one that a tester passed live in this run, that will be used again and that no script covers: a main journey, or an area the map lists as `none`",
        "A project without scripts starts with its main journeys.",
        "In a story each child records its own flows, and the story's own run only those that cross children.",
        "**No `docs/testing.md`, or no E2E tool:** write no script and install nothing.",
        "propose what is missing under \"For your review\", and go on with step 8",
        "a folder outside the repository",
        "Nothing else in the project changes.",
        "Brief: \"Record these flows\", their cases and proofs, the content hash with its command, the merge-base commit, the minutes, and a folder outside the repository.",
        "Copy each script you keep into the project's E2E folder, run it once there",
        "for every flow of a story's child, list the row's text in the report instead; the story's own run writes its children's rows",
        "Past the minute limit, skip it and say so.",
        "only when the report shows 3 passes in a row and a fail when it should fail",
        "Watch its results in CI; when CI does not run the E2E scripts, say so",
        "Do not copy it until the cause is known and fixed, whatever its later runs show.",
        "Once the script or the product is fixed, it starts again at 3 passes.",
        "One that fails after you copied it, there or in CI, comes out of the project and the map; do not re-run it until it is green.",
        "**A finding made here,** also a flow that fails every time, follows step 7 as after a clean round when it is severe or a blocker, and major ones are then fixed with it",
        "which compares each expected result with its case",
        "**A script that sometimes passes and sometimes fails is a finding** with its rate (failures of runs)",
        "Drop the finding only when the cause is known and is the script's",
        "They touch no case and start no round: the clean round and earlier reviews still count.",
        "the builder may change how a script finds an element, never its expected result: a changed one goes to the writer, as step 2 says for a case",
    ] {
        assert!(t.contains(rule), "the script rules lack: {rule}");
    }
    assert!(f.contains("Triage does not apply and no flow becomes a script"));
    let ship = ship_file(&sb, "SKILL.md");
    for rule in [
        "read it before step 2 and at step 8",
        "one that turns passed flows into scripts at step 8 is not a round",
        // what a tightening of the text must not widen or weaken
        "While a round runs, do what changes no project file",
        "in a sandbox that cannot touch real data",
        "If the builder tried and cannot make it runnable",
    ] {
        assert!(ship.contains(rule), "kk-ship/SKILL.md lacks: {rule}");
    }
    let story = sb.read(&skill_file(&sb, "kk-breakdown").with_file_name("story.md"));
    assert!(
        story.contains("the scripts of flows that cross children and the children's map rows"),
        "{story}"
    );
    let ex = sb.read(&agent_file(&sb, "kk-tester-execute"));
    in_order(
        &ex,
        &[
            "**Record these flows.** Only when your brief says so",
            "record no run on a case; the report per flow is the record",
            "You still change nothing in the project",
            "one existing script, if there is one. Without `docs/testing.md`, or when the tool is missing",
            "write no script, install nothing and report it",
            "in the folder outside the repository that your brief names",
            "from the flow's case, never from what the product prints",
            "add `@smoke` only when the flow fits the map's definition of that set",
            "Use a sandbox of its own, wait for a condition and never for a fixed time, and put no real data and no secret in it.",
            "Run the finished script 3 times",
            "All 3 must pass. When it fails every time, do the flow by hand: if the product fails too, report a finding with its severity",
            "put a wrong expected result in on purpose, or run it on a copy of the code from before the change",
            "It must fail at the check of the expected result, not earlier. Undo that edit.",
            "run it 10 times in all (the runs so far count), skip step 4 and report a finding with the rate",
            "do not hide it with a retry, a longer wait or a looser check",
            "Only when you can show that the cause is in the script",
            "`finding`: the product fails, or the cause of a failure is unknown.",
        ],
    );
}

/// Rules that two files share say the same thing in both: a finding left for later holds no gate,
/// a status line does not start checks without end, and each fact is written down before it is read.
#[test]
fn rules_split_over_two_files_agree() {
    let sb = sb();
    let finish = ship_file(&sb, "finish.md");
    for rule in [
        "one that a line of the project's Triage takes out of the count (`later` or `not a bug`, `testing.md`; never a severe finding, a failed criterion or a main journey)",
        // a cloud session refuses `gh pr ready`, and a draft cannot be merged
        "`gh api -X POST repos/OWNER/REPO/pulls/N/ccr/ready_for_review`",
        "git merge origin/BRANCH`, BRANCH being the one the pull request targets",
        "Checks that only this report started are waited for once",
    ] {
        assert!(finish.contains(rule), "finish.md lacks: {rule}");
    }
    let ship = ship_file(&sb, "SKILL.md");
    assert!(!ship.contains("after each CI result"), "{ship}");
    let nb = sb.read(&no_board_file(&sb));
    for rule in [
        "save the plan there as soon as it is approved",
        "write first, then arm the watcher",
        "no \"started\" line in its log or the story's is to do",
        "open issues only if the user picks that",
    ] {
        assert!(nb.contains(rule), "no-board.md lacks: {rule}");
    }
    let story = sb.read(&skill_file(&sb, "kk-breakdown").with_file_name("story.md"));
    assert!(
        story.contains("any other open finding only goes on the story ticket"),
        "{story}"
    );
    assert!(!story.contains("with a comment that says why"), "{story}");
    for rule in [
        "Never tell a child to skip a finding or to stop reporting it.",
        "that step 11 of `kk-ship`'s `finish.md` does not let stay open, back to the child's session",
        "left open, except a finding that Triage takes out of the count",
    ] {
        assert!(story.contains(rule), "story.md lacks: {rule}");
    }
}

/// A project's Triage lines decide what is sent back, but not for what must always block.
#[test]
fn a_triage_line_never_lowers_a_severe_finding_a_failed_criterion_or_a_main_journey() {
    let sb = sb();
    let t = section(
        &ship_file(&sb, "testing.md"),
        "## Triage: what is sent back",
    );
    for rule in [
        "**No line lowers a severe finding, a failed criterion or a main journey that cannot be finished.**",
        "Check that yourself before you leave a finding out",
        "`blocks` counts as a blocker",
        "`later` and `not a bug` are not fixed, start no round and hold no gate, also a blocker that the next paragraph does not protect",
        "A case that failed keeps its FAIL, so a merge into the main branch is then the user's",
        "**First use** (the file exists without Triage lines and no earlier run proposed any)",
        "**The user corrects those lines, or grades a finding differently in a review:**",
        "for the user to correct; until then they decide nothing",
        "in the next pull request that is opened anyway, not in one of its own",
    ] {
        assert!(t.contains(rule), "Triage lacks: {rule}");
    }
    let ex = sb.read(&agent_file(&sb, "kk-tester-execute"));
    for rule in [
        "write beside each finding the line that fits, word for word",
        "Report the finding in full whatever the line says.",
        "No line lowers a severe finding, a failed criterion or a main journey that cannot be finished",
    ] {
        assert!(ex.contains(rule), "kk-tester-execute lacks: {rule}");
    }
    assert!(ship_file(&sb, "SKILL.md")
        .contains("A finding that a line of the project's Triage leaves for later is not fixed"));
}

/// A clean round ends the rounds, and a pull request is ready only after CI and the last checks.
#[test]
fn no_round_follows_a_clean_one_and_ready_comes_after_the_final_checks() {
    let sb = sb();
    let ship = ship_file(&sb, "SKILL.md");
    assert!(
        ship.contains("6. **Tester rounds 2 and 3, each only when the round before it was not clean** (step 7). After a clean round skip this step"),
        "{ship}"
    );
    let t = ship_file(&sb, "finish.md");
    in_order(
        &t,
        &[
            "8. **Scripts, final commit and pull request.** First turn the passed flows into scripts, as \"Passed flows become scripts\" in `testing.md` says (not in fast mode). Then, if the plan allows them:",
            "The pull request stays a draft until step 10 marks it ready; only when the project's CI skips drafts, mark it ready now",
            "9. **CI,**",
            "10. **Final checks,**",
            "when step 12's conditions for `done` hold, mark the pull request ready",
            "otherwise it stays a draft, or goes back to one",
            "11. **Merge,**",
            "leave the pull request as step 10 left it",
            "no severe or blocker finding this work caused is open, one that Triage takes out of the count and a clause that step 11 excepts apart",
        ],
    );
    assert!(!t.contains("push, and mark the pull request ready"), "{t}");
}

/// The user decides the merge and where it runs once, in the one question, with defaults.
#[test]
fn kk_breakdown_asks_where_to_run_and_what_to_merge_once() {
    let t = breakdown_text(&sb());
    let ask = section(&t, "## 7. Ask the user");
    for rule in [
        "Ask the questions below in the same message, each with its default, so the user decides once and the run never asks again",
        "**Merge:** may the run merge each child's pull request into the story branch by itself",
        "(default: yes)",
        "(default: no; say that this may publish a release)",
        "Without the second yes the run stops at a ready pull request and the user merges it.",
        "**Where** (when not autonomous): on this machine",
        "or in Claude's cloud sessions",
        "share the plan's usage limits, have no board",
        "default: this machine",
        "on a public repository anyone can read the cases and results in their pull requests",
        "do not show a count or an estimate, and do not ask again",
    ] {
        assert!(ask.contains(rule), "step 7 lacks: {rule}");
    }
    let plan = section(&t, "## 5. Write the plan");
    assert!(
        plan.contains("the story's (or the single task's) pull request into the main branch, which may publish a release"),
        "{plan}"
    );
    assert!(plan.contains("Acceptance (the tester's)"), "{plan}");
    assert!(plan.contains("**Story journeys**"), "{plan}");
    assert!(
        plan.contains("one case per named risk unless a journey or kind case already covers it"),
        "{plan}"
    );
    let w = section(&t, "## 4. Write each piece so anyone can build it");
    for rule in [
        "**How a user will try it:**",
        "the edge cases above are the builder's tests",
        "the whole user charter that section 6 (Tests) of `kk-ship`'s `plan.md` lists (read it now)",
    ] {
        assert!(w.contains(rule), "step 4 lacks: {rule}");
    }
    // the charter is written once, in the section that step 4 names, with every part of it
    let home = sb();
    let ship_plan = home.read(&skill_file(&home, "kk-ship").with_file_name("plan.md"));
    let charter = ship_plan
        .lines()
        .find(|l| l.starts_with("6. **Tests,**"))
        .unwrap();
    for part in [
        "**user charter** per piece",
        "who uses it and what they want done",
        "one to three journeys in their words, from the starting state to done, including a first run",
        "the real surface and how to reach it in a sandbox",
        "the three to five ways this piece could leave that user stuck, misled or losing work",
        "the existing features it could break",
        "the test kinds that apply",
        "each other kind with \"n/a: reason\"",
        "one exploratory charter",
        "what only a person can judge",
        "the reference it must match",
    ] {
        assert!(charter.contains(part), "section 6 lacks: {part}");
    }
    let review = section(&t, "## 6. Have it reviewed before the user sees it");
    assert!(review.contains("**User view:**"), "{review}");
}

/// A story collects its children on one branch and ends in one pull request to the main branch.
#[test]
fn kk_breakdown_collects_a_story_on_one_branch_and_ends_in_one_pull_request() {
    let t = breakdown_text(&sb());
    let ship = section(&t, "## 9. Ship, if the user chose it");
    for rule in [
        "**The story branch:** before the first child, create `story/KEY-slug` from the up-to-date main branch and push it",
        "git push origin origin/main:refs/heads/story/KEY-slug",
        "Every child's pull request goes against it, so nothing half done reaches the main branch.",
        // the project's release check compares with the last release, so a child must not release
        "`chore(kak-12): title`, the key in lower case, because its scope allows only lower case",
        "only the story's pull request, at the end, carries the release step",
        "whose blockers are all merged into the story branch (check the branch, not the board's blocker marks)",
        "a ticket stays in review until the user closes it",
        "**The story's own run:** this conversation does not build or fix the story's pull request.",
        "none is still open against it",
        "The head is the story branch `story/KEY-slug`: do not create another branch.",
        "with the title `KIND(STORY-in-lower-case): TITLE`",
        "the plan page's `Story journeys`",
        "merge into the main branch only if `For shipping` allows it, otherwise leave the pull request ready",
        "BASE is `origin/story/KEY-slug`",
        "Open the pull request against BASE with the title `chore(CHILD-in-lower-case): TITLE`.",
        "Merge it into BASE only if the plan page's `For shipping` allows it",
    ] {
        assert!(ship.contains(rule), "step 9 lacks: {rule}");
    }
    // the old rule that left every merge to the user is gone
    assert!(
        !t.contains("The user merges and closes tickets, not you"),
        "{t}"
    );
}

/// Work is split small and runs side by side: only a named thing makes a child wait.
#[test]
fn only_a_named_thing_makes_a_child_wait_never_a_shared_file() {
    let sb = sb();
    let t = breakdown_text(&sb);
    let split = section(&t, "## 3. Split the work");
    for rule in [
        "**Has one result that can be checked**",
        "**Names what it waits for,** the exact thing: a command, a field, a table",
        "If you cannot name the thing, there is no wait.",
        "Editing the same file is not a wait.",
        "**A shared interface or data shape** that two or more children need is a small child of its own that goes first",
        // what stops crumbs
        "A child that only one other child needs folds into that one.",
    ] {
        assert!(split.contains(rule), "step 3 lacks: {rule}\n{split}");
    }
    assert!(!t.contains("as few pieces"), "{t}");
    let plan = section(&t, "## 5. Write the plan");
    assert!(
        plan.contains("the waves (the children that start together), the longest chain of waits (how many pieces run one after the other), and each file that several children edit"),
        "{plan}"
    );
    let write = section(&t, "## 4. Write each piece so anyone can build it");
    assert!(
        write.contains("the user is the child that waits for it: the tester calls it from outside the repository with the sample data and each error case, and reports what is missing, named differently or unclear"),
        "{write}"
    );
    let dir = skill_file(&sb, "kk-breakdown");
    let story = sb.read(&dir.with_file_name("story.md"));
    for rule in [
        "sharing a file is no reason to wait (step 3 of `SKILL.md` says what is)",
        "the lock in \"Slow real interfaces\" (`kk-ship`'s `SKILL.md`) queues the tests that drive a real interface, not the children",
        "Every child has its own independent tester (fast mode apart).",
    ] {
        assert!(story.contains(rule), "story.md lacks: {rule}");
    }
    assert!(sb
        .read(&dir.with_file_name("run-desktop.md"))
        .contains("never a child that edits the same file"));
    // sessions that cannot see each other take turns on a real interface
    assert!(ship_file(&sb, "SKILL.md").contains("until mkdir /tmp/kk-ui.lock"));
    // no sentence of the two skills queues children for a file they share
    for skill in ["kk-ship", "kk-breakdown"] {
        let text = skill_text(&sb, skill);
        for old in [
            "share files",
            "shared files",
            "none of the same files",
            "share only one small file",
            "share any of these",
        ] {
            assert!(!text.contains(old), "{skill} still says: {old}");
        }
    }
}

/// Children merge one at a time, and what a base update needs depends on what git shows.
#[test]
fn a_base_that_moved_needs_a_local_check_and_never_a_tester_round() {
    let sb = sb();
    let t = ship_file(&sb, "finish.md");
    in_order(
        &t,
        &[
            "11. **Merge,**",
            "**When the base moved,**",
            "None of this is a tester round",
            "**No conflict, into a story branch:** no conflict in git does not mean that the code still builds.",
            "merge without waiting for a new CI run",
            "**No conflict, into any other branch,**",
            "The local check never stands in for CI there.",
            "**A conflict that only joins lines, into a story branch**",
            "the related tests, then push, and CI green on the new head",
            "**A conflict that changes logic**",
            "(every other one, a red local check, and any conflict into another branch)",
            "`kk-advisor` looks at the lines you changed to join the two and the tester runs the cases that use them again",
            "Children of a story merge one at a time",
            "**Into a story branch**",
            "CI on the story's own draft pull request",
            "is not red because of the merged work, unless this pull request is the fix",
            "A check still running there, the release or version check",
            "**Into the project's main branch**",
        ],
    );
    let ship = ship_file(&sb, "SKILL.md");
    assert!(
        ship.contains("one after a base update is step 11's and is no round"),
        "{ship}"
    );
    assert!(ship.contains("or `base` for any run after a base update (step 11)"));
    // the record of a run with no board holds what these gates read
    let nb = sb.read(&no_board_file(&sb));
    for rule in [
        "Last update from it: none.",
        "after a base update (step 11 in `finish.md`) its kind, both commits and the local check's result, while the CI line keeps the last green commit",
        "each advisor run, round and fix batch, a base update,",
    ] {
        assert!(nb.contains(rule), "no-board.md lacks: {rule}");
    }
    for old in [
        "unless the update conflicted in files this work changes",
        "a base update that conflicted in files",
    ] {
        assert!(!t.contains(old) && !ship.contains(old), "still says: {old}");
    }
}

/// The story's pull request opens early, stays green, and its own run needs no other brief.
#[test]
fn the_story_opens_one_draft_early_and_its_own_run_has_a_whole_brief() {
    let sb = sb();
    let story = sb.read(&skill_file(&sb, "kk-breakdown").with_file_name("story.md"));
    for rule in [
        "right after the first child is merged, this conversation opens the pull request from the story branch to the main branch as a draft",
        "**While CI there is red because of the merged work, no other child is merged**",
        "Honour `Mode: fast` if `For shipping` lists it for this piece.",
        "One fix at a time, of everything that is red, whoever caused it",
        "have each commit that still breaks it reverted, newest first",
        "tell each held child to go on from step 11",
        "Once the story's own run has started, that run makes these fixes itself.",
        "its brief (a waiting session: the message that wakes it) names what was postponed",
        "is three texts one after the other",
        "use it and open no second one",
    ] {
        assert!(story.contains(rule), "story.md lacks: {rule}");
    }
    let own = story
        .lines()
        .find(|l| l.contains("**The story's own run:**"))
        .unwrap();
    // that session never sees the children's brief
    assert!(!own.contains("the children's brief"), "{own}");
    in_order(
        own,
        &[
            "Your tester tests four things",
            "1. the flows that cross children",
            "2. each child's case that was merged failing",
            "3. each part logged as rebuilt after the last tester round",
            "4. the journey cases of each child whose files a later child edited, with or without a conflict",
        ],
    );
    assert!(!story.contains("Move the story to review when"), "{story}");
}

/// A cloud child gets everything in its brief, reports through GitHub, and the watcher in the
/// skill ends on the events it promises.
#[test]
fn kk_breakdown_runs_children_in_cloud_sessions_and_waits_on_their_pull_request() {
    let sb = sb();
    let t = breakdown_text(&sb);
    let ship = section(&t, "## 9. Ship, if the user chose it") + &watch_text(&sb);
    for rule in [
        "Only if the user chose it in step 7 of `SKILL.md`, which also says when it may be offered.",
        "A piece whose cases need an image or video attached as evidence runs on this machine instead.",
        "it has the kit from its own environment, and no board and no `kb`",
        "**The brief is a file on your machine,** `WS/CHILD-brief.md`",
        "the ticket's draft and the whole text of the plan page",
        "Log its path (`kb log CHILD add \"brief: PATH\"`)",
        "There is no board here: `kk-ship`'s `no-board.md` says where the record goes.",
        "Use `gh api` (REST) for pull requests, merges and checks; `gh pr` and GraphQL may be refused.",
        "This repository's `CLAUDE.md` wins over any default of this session",
        "add no \"Generated by\" footer yourself, and leave one that the platform adds. Work on and push only the branch OUTCOME_BRANCH;",
        "its outcome branch (`outcome_branch`), always named: `claude/run-CHILD-in-lower-case`, for the story's own run `story/KEY-slug`, for a fix `fix-CHILD`",
        "`KK-REPORT: blocked`",
        "Only a report after `SINCE` counts, and silence is measured from it",
        "(a model alias: `sonnet`, `opus`, `haiku`, or an exact model id)",
        "in a background run it stops with \"--cloud requires an interactive terminal\"",
        "give the user that line to paste",
        "Whether `--model` and `--effort` apply to a cloud session is not documented",
        "no command lists a cloud session's state or prints its result",
        "a restart does not move the deadline",
        "When the background run has ended, with or without a line, start it again",
        "or the call is refused or fails, do not try again",
        "If COORDINATOR is `none`, send no message.",
        "`claude -p \"MESSAGE\" --cloud SESSION_ID`",
        // waiting
        "`SINCE`: `0` for a new child.",
        "Log each new value with what you did.",
        "so an old report or an old silence is not taken for a new one",
        "A cloud child cannot reach a coordinator on this machine",
        "`KEY`: the child's key in lower case, as in its title.",
        "Restart a child at most twice; after that start a new session on its branch, once",
        "in the cloud they keep running; the user's next message here makes you look at everything",
        "copy the `Record` and `Test cases` folds of its description to its ticket first, whole",
    ] {
        assert!(ship.contains(rule), "step 9 lacks: {rule}");
    }
    // the kit's own files named for the cloud brief are the ones the bundle installs
    for n in [
        "kk-ship",
        "kk-delegate",
        "kk-verify",
        "kk-tester-writer",
        "kk-tester-execute",
        "kk-advisor",
        "kk-test-runner",
    ] {
        assert!(
            agent_file(&sb, n).exists() || skill_file(&sb, n).exists(),
            "{n}"
        );
    }
}

/// The brief travels in the start prompt: saved to a file before anything else, refused when its
/// end is missing, compared by its sum, and sent again unchanged when a child dies.
#[test]
fn a_cloud_brief_is_sent_whole_in_the_start_prompt_and_checked() {
    let sb = sb();
    let read = |f: &str| sb.read(&skill_file(&sb, "kk-breakdown").with_file_name(f));
    let t = read("run-cloud.md");
    in_order(
        &t,
        &[
            "a last line `END OF BRIEF`, with one newline after it",
            "Before anything else, save this message to `~/brief.md`, unchanged",
            "leave out a notice that the platform put above it",
            "as a command of its own and read what it prints before you go on",
            "LC_ALL=C.UTF-8 wc -m < ~/brief.md; sha256sum < ~/brief.md",
            "The first line must be `END OF BRIEF` and the second BODY_SUM",
            "has no heading `## The record`",
            "build nothing, run no step of the ticket, and report blocked",
            "After a compaction read `~/brief.md` again; if it is gone, report blocked and do not rebuild it from memory.",
            "Never copy this brief into a pull request, a commit or a comment.",
            "If an open pull request from this repository's own branch, never a fork's,",
            "Its prompt is the whole text of the file, nothing before or after it.",
            "**Check what arrived:**",
            "no upper limit was measured",
            "**A child that died** gets the same file again",
            "change the file first, then send the child the whole new paragraph with its date. Renew BODY_SUM in the file.",
        ],
    );
    // the title of the pull request has one place, the brief in story.md
    assert!(!t.contains("with the title"), "{t}");
    assert_eq!(
        read("story.md")
            .matches("with the title `chore(CHILD-in-lower-case): TITLE`")
            .count(),
        1
    );
    // the story's own run gets the terms its brief refers to, which its session never saw
    assert!(read("story.md").contains(
        "**The brief** each session gets, whole, is three texts one after the other: this one, its own part (a child's: next point; the story's: \"The story's own run\"), and \"The end of every brief\"."
    ));
    assert!(read("story.md").contains("What you cannot settle goes in your report as `KK-REPORT: blocked` with your recommendation"));
    // the header is written once: the no-board file only points to it
    let nb = sb.read(&no_board_file(&sb));
    assert!(!nb.contains("COORDINATOR"), "{nb}");
    assert!(
        nb.contains("follow `kk-breakdown`'s `run-cloud.md`"),
        "{nb}"
    );
    // offered only when the kit is known to be there
    let ask = section(&breakdown_text(&sb), "## 7. Ask the user");
    for rule in [
        "A cloud child needs the kit installed in its environment",
        "only when the user says so, or when this session is itself a cloud one that has the `kk-ship` skill",
        "otherwise the children run on this machine",
    ] {
        assert!(ask.contains(rule), "step 7 lacks: {rule}");
    }
}

/// No text of any bundle creates, names or deletes the old run-files branch (`.kk/` is a folder).
#[test]
fn no_bundle_names_a_run_files_branch() {
    fn walk(dir: &std::path::Path, seen: &mut usize) {
        for e in fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, seen);
            } else if let Ok(t) = fs::read_to_string(&p) {
                *seen += 1;
                for (i, _) in t.match_indices("kk/") {
                    assert!(t[..i].ends_with('.'), "{} names a kk/ branch", p.display());
                }
            }
        }
    }
    let mut seen = 0;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bundles");
    walk(&root, &mut seen);
    assert!(seen > 20, "read {seen} files");
}

/// The user reads the pull request on a phone: a short report, no case or round in a comment, and
/// a record outside the machine that holds what the merge gates and a new session need.
#[test]
fn a_pull_request_stays_short_and_the_record_answers_the_gates() {
    let sb = sb();
    let finish = ship_file(&sb, "finish.md");
    for rule in [
        "its description follows the project's template",
        "**For your review,** one line per item",
        "the open findings as a table with severity and the triage given (`testing.md`)",
        "CI, with the tester rounds and minutes used against the plan",
        "what could not be checked, and why",
        "**What is readable without opening a fold is at most 3,000 characters,** Release notes not counted",
        "never in a comment on the pull request",
    ] {
        assert!(finish.contains(rule), "finish.md lacks: {rule}");
    }
    let nb = sb.read(&no_board_file(&sb));
    assert!(nb
        .contains("**Never put a test case or a round's result in a comment on a pull request:**"));
    assert!(nb.contains(
        "**The record is the current state only.** Replace its lines in place, keep no history"
    ));
    let record = &nb[nb.find("```\nStep: ").expect("the record's shape")..];
    let record = &record[..record[3..].find("```").unwrap() + 3];
    for line in [
        "Next: ",
        "minutes used, ",
        "Time extension: ",
        "Branch: ",
        "Pull request: ",
        "CI: ",
        "Suites CI does not run: ",
        "Criteria: ",
        "Chosen without the user: ",
        "Plan: ",
        "Case writer started: ",
        "Tester rounds used: ",
        "Base: ",
        "Content hash now: ",
        "Advisor's last run: ",
        "Changed since: ",
        "Last fix of a severe or blocker finding or a failed criterion: ",
        "Cases touched since the last round: ",
        "Rebuilt after the last round, not seen by a tester: ",
        "Red checks this work did not cause: ",
        "| Case | Criterion | Builder | Tester |",
        "| Open finding | Severity | From | State, triage |",
    ] {
        assert!(record.contains(line), "the record lacks: {line}");
    }
    // the example's rounds are ones the proof shape allows, so the later of two runs is known
    let ship = ship_file(&sb, "SKILL.md");
    assert!(record.contains("PASS after R1 "), "{record}");
    assert!(ship.contains(
        "`after advisor` or `after R1` to `after R4` for the builder's runs after that fix batch"
    ));
    // the main branch's gate on rebuilt parts reads the story ticket: the copy may not drop them
    let story = sb.read(&skill_file(&sb, "kk-breakdown").with_file_name("story.md"));
    assert!(story.contains("copy its open findings, parts rebuilt after the last round, excepted clauses and red checks to the story ticket"));
    // a cloud child's record is where the coordinator looks for it
    assert!(nb.contains("| no board here, but its project has one (a cloud child) | a fold `Record` in the pull request description | a fold `Test cases` there |"));
}

/// Runs the script of `watch.md` as an agent would fill it in, against a stand-in `gh` that runs
/// the real filters over fixtures. The calls whose number is in `fail` print `error` and fail.
/// `sleep` ends a look that found nothing after `rounds` rounds, with the line `waiting`.
#[cfg(unix)]
struct Watch {
    script: String,
    dir: tempfile::TempDir,
    comments: String,
    fail: std::ops::Range<u32>,
    error: &'static str,
    rounds: u32,
}

#[cfg(unix)]
impl Watch {
    /// `None` when `jq` is not installed.
    fn new() -> Option<Watch> {
        use std::os::unix::fs::PermissionsExt;
        if std::process::Command::new("jq")
            .arg("--version")
            .output()
            .is_err()
        {
            eprintln!("skipped: jq is not installed");
            return None;
        }
        let t = watch_text(&sb());
        let block = &t[t
            .find("  repo=OWNER/REPO; list=FOLDER/children; every=${1:-0}")
            .expect("the script")..];
        let block = &block[..block.find("\n  ```").expect("end of the block")];
        let script = block
            .lines()
            .map(|l| l.strip_prefix("  ").unwrap_or(l))
            .collect::<Vec<_>>()
            .join("\n");
        let dir = tempfile::tempdir().unwrap();
        let gh = dir.path().join("gh");
        fs::write(
            &gh,
            "#!/bin/sh\nc=$(cat \"$D/count\" 2>/dev/null || echo 0); c=$((c+1)); echo $c > \"$D/count\"\n\
             [ $c -ge $FROM ] && [ $c -lt $TO ] && { echo \"$ERROR\" >&2; exit 1; }\n\
             file=$D/prs.json\ncase \"$2\" in */issues/2/comments*) file=$D/comments.json;; */issues/*) exit 9;; esac\n\
             while [ $# -gt 0 ]; do [ \"$1\" = \"--jq\" ] && { f=$2; break; }; shift; done\njq -r \"$f\" \"$file\"\n",
        )
        .unwrap();
        fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
        Some(Watch {
            script,
            dir,
            comments: "[]".into(),
            fail: 0..0,
            error: "",
            rounds: 1,
        })
    }

    /// What the script prints for this list of children and these pull requests.
    fn run(&self, every: u32, children: &str, prs: &str) -> String {
        let d = self.dir.path();
        fs::write(d.join("children"), children).unwrap();
        fs::write(d.join("prs.json"), prs).unwrap();
        fs::write(d.join("comments.json"), &self.comments).unwrap();
        let _ = fs::remove_file(d.join("count"));
        let script =
            self.script
                .replacen("OWNER/REPO", "o/r", 1)
                .replacen("FOLDER", d.to_str().unwrap(), 1);
        let out = std::process::Command::new("bash")
            .arg("-c")
            .arg(format!(
                "set -- {every}; slept=0; sleep() {{ slept=$((slept+1)); [ $slept -ge {} ] && {{ echo waiting; exit 0; }}; :; }}\n{script}",
                self.rounds
            ))
            .env("D", d)
            .env("FROM", self.fail.start.to_string())
            .env("TO", self.fail.end.to_string())
            .env("ERROR", self.error)
            .env(
                "PATH",
                format!("{}:{}", d.display(), std::env::var("PATH").unwrap()),
            )
            .output()
            .unwrap();
        assert!(
            out.status.success() && out.stderr.is_empty(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }
}

/// A pull request of this repository against the story branch `s`, as GitHub lists it.
#[cfg(unix)]
fn pr(n: u32, key: &str, merged: bool, updated: &str, body: &str) -> String {
    let merged = if merged {
        "\"2026-01-01T00:00:00Z\""
    } else {
        "null"
    };
    format!(
        r#"{{"number":{n},"title":"chore({key}): a","html_url":"u{n}","merged_at":{merged},"updated_at":"{updated}","body":"{body}","head":{{"repo":{{"full_name":"o/r"}}}},"base":{{"ref":"s","repo":{{"full_name":"o/r"}}}}}}"#
    )
}

#[cfg(unix)]
const FUTURE: &str = "2999-01-01T00:00:00Z";
#[cfg(unix)]
const OLD: &str = "2020-01-01T00:00:00Z";
/// A deadline that has not come.
#[cfg(unix)]
const LATER: &str = "99999999999";

/// The script of `watch.md` runs: it ends when a pull request is merged or carries a new
/// `KK-REPORT` line, reports a stalled one, ignores an old report after a restart (`SINCE`), gives
/// up on a pull request that never opens, and does not take another key's pull request for this
/// one (`kak-12` is not `kak-120`).
#[cfg(unix)]
#[test]
fn the_cloud_watcher_in_kk_breakdown_ends_on_a_report_a_merge_or_a_stall() {
    let Some(w) = Watch::new() else { return };
    let one = |since: u64, p: String| {
        w.run(
            60,
            &format!("kak-12 {since} {LATER} s\n"),
            &format!("[{p}]"),
        )
    };
    let report = |t: &str| format!("text\\n\\nKK-REPORT: blocked {t}\\nquestion");
    // merged: ended
    assert_eq!(
        one(0, pr(5, "kak-12", true, OLD, "")),
        "kak-12 ended: merged u5"
    );
    // a report in the description ends it too, though nothing is merged; the title's key may be
    // in capitals and the description may have Windows line ends
    assert_eq!(
        one(0, pr(6, "KAK-12", false, FUTURE, &report(FUTURE))),
        "kak-12 ended: report in u6 (SINCE 32472144000)"
    );
    let v = one(
        0,
        pr(
            6,
            "kak-12",
            false,
            FUTURE,
            "a\\r\\nKK-REPORT: done 2999-01-01T00:00:00Z\\r\\nb",
        ),
    );
    assert_eq!(v, "kak-12 ended: report in u6 (SINCE 32472144000)");
    // an old report after a restart is not a new one, even though the pull request was touched
    // after `SINCE` (a status refresh): the child is silent, so it stalls
    let v = one(
        1_700_000_000,
        pr(6, "kak-12", false, "2023-12-01T00:00:00Z", &report(OLD)),
    );
    assert!(v.starts_with("kak-12 stalled: u6 untouched for "), "{v}");
    // a report that was handled is not printed again
    assert_eq!(
        one(1_700_000_000, pr(6, "kak-12", false, FUTURE, &report(OLD))),
        "waiting"
    );
    // a report written after the restart is new
    let v = one(
        1_700_000_000,
        pr(
            6,
            "kak-12",
            false,
            FUTURE,
            "KK-STATUS: x\\n\\nKK-REPORT: done 2999-01-01T00:00:00Z",
        ),
    );
    assert_eq!(v, "kak-12 ended: report in u6 (SINCE 32472144000)");
    // a report line without its time, or with a broken one, still ends a first watch
    for body in [
        "KK-REPORT: done",
        "KK-REPORT: done 2999-01-01",
        "KK-REPORT: done 2026-99-01T00:00:00Z",
    ] {
        assert_eq!(
            one(0, pr(6, "kak-12", false, FUTURE, body)),
            "kak-12 ended: report in u6 (SINCE 1)"
        );
    }
    // a pull request nobody has touched for an hour is a stalled child
    let v = one(0, pr(7, "kak-12", false, OLD, "working"));
    assert!(v.starts_with("kak-12 stalled: u7 "), "{v}");
    // another key whose name starts the same is not this child's pull request
    let v = one(
        0,
        pr(9, "kak-120", true, OLD, "") + "," + &pr(7, "kak-12", false, OLD, "working"),
    );
    assert!(v.starts_with("kak-12 stalled: u7 "), "{v}");
    // no pull request by the deadline, but not in the hour after a message to the child
    let late = "kak-12 stalled: no pull request within the piece's minute limit";
    assert_eq!(w.run(60, "kak-12 0 1000 s", "[]"), late);
    assert_eq!(w.run(60, &format!("kak-12 0 {LATER} s"), "[]"), "waiting");
    let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_secs();
    assert_eq!(w.run(60, &format!("kak-12 {now} 1000 s"), "[]"), "waiting");
}

/// A child that waits for the user is not stalled, a merge is not taken for the end while the child
/// may still write its report, and a list with a fault says so.
#[cfg(unix)]
#[test]
fn the_watcher_leaves_a_waiting_child_alone_and_gives_a_merging_one_time_to_report() {
    let Some(mut w) = Watch::new() else { return };
    let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_secs();
    let look = |w: &Watch, line: &str, p: &str| w.run(60, line, &format!("[{p}]"));
    // done, handled, and the merge is the user's: silent for as long as it takes, then the merge
    let done = "KK-REPORT: done 2020-01-01T00:00:00Z";
    let line = format!("kak-1 1577836800 {LATER} s wait");
    let v = look(&w, &line, &pr(1, "kak-1", false, OLD, done));
    assert_eq!(v, "waiting");
    let v = look(&w, &line, &pr(1, "kak-1", true, OLD, done));
    assert_eq!(v, "kak-1 ended: merged u1");
    // a permission prompt before there is a pull request, and a new report during the wait
    assert_eq!(w.run(60, "kak-1 0 1000 s wait", "[]"), "waiting");
    let v = look(&w, "kak-1 0 1000 s wait", &pr(1, "kak-1", false, OLD, done));
    assert_eq!(v, "kak-1 ended: report in u1 (SINCE 1577836800)");
    // merged a moment ago, no report yet: the child may be writing it
    let fresh = pr(1, "kak-1", true, FUTURE, "");
    assert_eq!(look(&w, &format!("kak-1 0 {LATER} s"), &fresh), "waiting");
    let fresh = pr(1, "kak-1", true, FUTURE, done);
    let v = look(&w, &format!("kak-1 0 {LATER} s"), &fresh);
    assert_eq!(v, "kak-1 ended: merged u1");
    // a session that takes over an old pull request gets its hour, and its old report is old
    let v = look(
        &w,
        &format!("kak-1 {now} 1000 s"),
        &pr(1, "kak-1", false, OLD, done),
    );
    assert_eq!(v, "waiting");
    // a comment is newer than the time written in it: the printed number is the comment's
    w.comments = r#"[{"author_association":"OWNER","body":"KK-REPORT: blocked 2020-01-01T00:00:00Z","created_at":"2020-01-01T00:00:05Z"}]"#.into();
    assert_eq!(
        w.run(60, "gh-2 1577836800 1000 s wait", "[]"),
        "gh-2 ended: report on issue 2 (SINCE 1577836805)"
    );
    assert_eq!(w.run(60, "gh-2 1577836805 1000 s wait", "[]"), "waiting");
    let v = w.run(0, "kak-1 0 1000", "[]");
    assert!(
        v.starts_with("bad line in ") && v.ends_with("kak-1 0 1000"),
        "{v}"
    );
}

/// One look covers every child in the list, so a signal for one also finds the other that ended;
/// with 0 it looks once and prints nothing when nothing changed.
#[cfg(unix)]
#[test]
fn one_look_covers_every_child_and_is_silent_when_nothing_changed() {
    let Some(w) = Watch::new() else { return };
    let list = format!("kak-1 0 {LATER} s\nkak-2 0 {LATER} s\nkak-3 0 {LATER} s\n");
    let prs = format!(
        "[{},{},{}]",
        pr(
            1,
            "kak-1",
            false,
            FUTURE,
            "KK-REPORT: done 2999-01-01T00:00:00Z"
        ),
        pr(2, "kak-2", false, FUTURE, "working"),
        pr(3, "kak-3", true, OLD, "")
    );
    for every in [0, 60] {
        assert_eq!(
            w.run(every, &list, &prs),
            "kak-1 ended: report in u1 (SINCE 32472144000)\nkak-3 ended: merged u3"
        );
    }
    let quiet = format!("[{}]", pr(2, "kak-2", false, FUTURE, "working"));
    assert_eq!(w.run(0, &list, &quiet), "");
    assert_eq!(w.run(60, &list, &quiet), "waiting");
    assert_eq!(w.run(0, "", &prs), "");
}

/// Five failed `gh` calls in a row end the script with gh's own reason, not with "no pull
/// request"; one failure followed by a success does not.
#[cfg(unix)]
#[test]
fn the_watcher_ends_with_the_real_reason_after_five_failed_calls_in_a_row() {
    let Some(mut w) = Watch::new() else { return };
    let prs = format!("[{}]", pr(5, "kak-12", true, OLD, ""));
    // a deadline long past: a failure must not read as a missing pull request
    let child = "kak-12 0 1000 s";
    w.rounds = 20;
    w.fail = 1..100;
    for error in [
        "gh: Bad credentials (HTTP 401)",
        "To get started with GitHub CLI, please run:  gh auth login",
        "error connecting to api.github.com",
    ] {
        w.error = error;
        for every in [0, 60] {
            assert_eq!(
                w.run(every, child, &prs),
                format!("gh failed 5 times in a row: {error}")
            );
            assert_eq!(
                w.dir
                    .path()
                    .join("count")
                    .to_str()
                    .map(|f| fs::read_to_string(f).unwrap()),
                Some("5\n".to_string())
            );
        }
    }
    for fail in [1..2, 1..5] {
        w.fail = fail;
        assert_eq!(w.run(60, child, &prs), "kak-12 ended: merged u5");
    }
    // the count starts again after a success: four failures, a quiet look, four failures
    w.fail = 2..6;
    w.rounds = 7;
    let quiet = format!("[{}]", pr(5, "kak-12", false, FUTURE, ""));
    assert_eq!(w.run(60, child, &quiet), "waiting");
    // the comments of a child's issue fail in the same way
    w.rounds = 20;
    w.fail = 2..100;
    assert_eq!(
        w.run(60, "gh-2 0 1000 s", "[]"),
        "gh failed 5 times in a row: error connecting to api.github.com"
    );
}

/// Without a board the script sees the child's merged pull request and its report on the issue,
/// and ignores a fork, another base and a stranger's comment.
#[cfg(unix)]
#[test]
fn the_watcher_without_a_board_sees_the_child_and_no_one_else() {
    let Some(mut w) = Watch::new() else { return };
    let page = sb();
    let page = page.read(&no_board_file(&page));
    for rule in [
        "a child's `KEY` is `gh-N` and its `BASE` `story/gh-N-slug`",
        "for the story's own run they are the story's key and the main branch",
    ] {
        assert!(page.contains(rule), "no-board.md lacks: {rule}");
    }
    let child = format!("gh-2 0 {LATER} s");
    let ours = format!("[{}]", pr(5, "gh-2", true, OLD, ""));
    let fork = ours.replacen(r#""o/r""#, r#""stranger/r""#, 1);
    let gone = ours.replacen(r#"{"full_name":"o/r"}"#, "null", 1);
    let main = ours.replace(r#""ref":"s""#, r#""ref":"main""#);
    assert_eq!(w.run(60, &child, &ours), "gh-2 ended: merged u5");
    for other in [&fork, &gone, &main] {
        assert_ne!(other, &ours);
        assert_eq!(w.run(60, &child, other), "waiting");
    }
    assert_eq!(
        w.run(60, &format!("gh-2 0 {LATER} main"), &main),
        "gh-2 ended: merged u5"
    );
    let comment = |who: &str| {
        format!(
            r#"[{{"author_association":"{who}","body":"KK-REPORT: blocked","created_at":"2999-01-01T00:00:00Z"}}]"#
        )
    };
    w.comments = comment("OWNER");
    assert_eq!(
        w.run(60, &child, "[]"),
        "gh-2 ended: report on issue 2 (SINCE 32472144000)"
    );
    w.comments = comment("NONE");
    assert_eq!(w.run(60, &child, "[]"), "waiting");
}

/// The coordinating session is woken by two signals and a timer, looks at every child on each
/// wake, and talks to the user when something changed and only then.
#[test]
fn the_coordinator_stays_awake_looks_at_every_child_and_tells_the_user() {
    let sb = sb();
    let t = watch_text(&sb);
    let wake = section(&t, "## On every wake");
    let check = section(&t, "## The check");
    let tell = section(&t, "## Tell the user");
    for (part, rules) in [
        (
            &check,
            vec![
                "`send_later` with `delay_minutes` 10. When it fires, arm the next one before anything else.",
                "`CronCreate` with `*/10 * * * *`",
                "While every child in the list has `wait`, check every 60 minutes instead, and every 10 again when one goes on.",
                "When the list is empty and no child is left to start, delete the check by its id",
            ],
        ),
        (
            &wake,
            vec![
                "look at **every** child, not only the one that signalled",
                "Read the report itself on GitHub",
                "Handle each line once.",
                "`get_session` in the cloud",
                "`claude agents --json` on this machine",
                "Nothing new: end the turn and write the user nothing, unless they asked.",
                "one with `no pull request` is in the child's session",
                "at its first `stalled`, also give the user its link",
                "A lost login goes to the user",
                "See that the check is armed (by its id:",
            ],
        ),
        (
            &tell,
            vec![
                "**One line** when a child starts, finishes (with its pull request), is blocked (with what you decided) or is restarted. Nothing when nothing changed.",
                "`PushNotification`",
                "Tell the user at the first wake that shows it, once",
                "Put `wait` on its line, send that session nothing",
                "the link to its session",
                "this app or terminal closed, the machine asleep, a login lost",
                "a new session starts only in a turn that the user's own message began",
            ],
        ),
    ] {
        for rule in rules {
            assert!(part.contains(rule), "watch.md lacks: {rule}\n{part}");
        }
    }
    // a child that waits for the user has no other rule that restarts it
    assert!(t.contains("- `wait`: the child waits for the user (a permission, a sign-in, a merge that is theirs) or for a usage limit to reset, or is held by red CI on the story's draft pull request. The script then never calls it stalled."), "{t}");
    // the run files send the reader there and set no other rhythm
    let run = sb.read(&skill_file(&sb, "kk-breakdown").with_file_name("run-terminal.md"));
    assert!(run.contains("`watch.md` finds a run whose end nobody told you and one that hangs"));
    assert!(run.contains("afterwards as \"Tell the user\" in `watch.md` says"));
    assert!(!breakdown_text(&sb).contains("every 30 minutes"));
}

/// The footer step of `kk-breakdown` runs: with a stand-in `gh`, the platform's footer is cut from
/// a description (and nothing else, quoted or bulleted copies of it included), however many times
/// it was stacked, and a read that fails writes nothing instead of an empty description.
#[cfg(unix)]
#[test]
fn kk_breakdown_removes_the_platform_footer_from_a_cloud_description_and_only_that() {
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;
    if Command::new("jq").arg("--version").output().is_err() {
        eprintln!("skipped: jq is not installed");
        return;
    }
    let t = breakdown_text(&sb());
    for rule in [
        "writing the description again does not stop it",
        "the `no-attribution` hook cannot help",
        "from this machine, whose `gh` does not pass through that proxy",
        // its own write would put the footer back
        "**When this conversation is itself a cloud session, skip this part:**",
        "the text before and after it is kept, and nothing is written when there is no footer or a read fails",
        "so run this last",
        "the footer is already in the commit",
    ] {
        assert!(t.contains(rule), "the footer step lacks: {rule}");
    }
    let first = "repo=OWNER/REPO; n=PR_NUMBER; f=$(mktemp)";
    let start = t.find(first).expect("the footer block");
    let block = &t[start..];
    let block = &block[..block.find("\n```").expect("end of the block")];
    let script: String = block
        .lines()
        .map(|l| l.strip_prefix("  ").unwrap_or(l))
        .collect::<Vec<_>>()
        .join("\n");
    let dir = tempfile::tempdir().unwrap();
    // `gh api ... --jq F` runs the real filter over $FIXTURE (the call numbered $FAIL_ON fails);
    // `-X PATCH ... -F body=@file` keeps the file in $WRITTEN
    let gh = dir.path().join("gh");
    fs::write(
        &gh,
        "#!/bin/sh\n\
         case \"$*\" in *PATCH*) for a in \"$@\"; do case \"$a\" in body=@*) cp \"${a#body=@}\" \"$WRITTEN\";; esac; done; echo patched; exit 0;; esac\n\
         c=$(cat \"$COUNT\" 2>/dev/null || echo 0); c=$((c+1)); echo $c > \"$COUNT\"\n\
         [ \"$c\" = \"$FAIL_ON\" ] && { echo 'HTTP 502' >&2; exit 1; }\n\
         [ \"$c\" = \"$EMPTY_ON\" ] && exit 0\n\
         while [ $# -gt 0 ]; do [ \"$1\" = \"--jq\" ] && { f=$2; break; }; shift; done\n\
         jq -r \"$f\" \"$FIXTURE\"\n",
    )
    .unwrap();
    fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
    // runs the block over a description; returns what was written back, if anything
    let run_with = |body: &str, fail_on: u32, empty_on: u32| -> Option<String> {
        let fixture = dir.path().join("pr.json");
        let written = dir.path().join("written.txt");
        let _ = fs::remove_file(&written);
        let _ = fs::remove_file(dir.path().join("count"));
        fs::write(&fixture, serde_json::json!({ "body": body }).to_string()).unwrap();
        let out = Command::new("bash")
            .arg("-c")
            .arg(&script)
            .env("FIXTURE", &fixture)
            .env("WRITTEN", &written)
            .env("COUNT", dir.path().join("count"))
            .env("FAIL_ON", fail_on.to_string())
            .env("EMPTY_ON", empty_on.to_string())
            .env(
                "PATH",
                format!(
                    "{}:{}",
                    dir.path().display(),
                    std::env::var("PATH").unwrap()
                ),
            )
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        fs::read_to_string(&written).ok()
    };
    let run = |body: &str| run_with(body, 0, 0);
    let footer = "---\n_Generated by [Claude Code](https://claude.ai/code)_";
    // the footer goes, the text before it stays
    let w = run(&format!(
        "## Summary\n\nText.\n\nKK-REPORT: done 2999-01-01T00:00:00Z\n\n{footer}"
    ))
    .expect("a footer is removed");
    assert_eq!(
        w, "## Summary\n\nText.\n\nKK-REPORT: done 2999-01-01T00:00:00Z\n",
        "only the footer and its rule go"
    );
    // the same with Windows line ends, also with a blank line after the rule
    let w = run(&format!("Text.\r\n\r\n{}", footer.replace('\n', "\r\n")))
        .expect("a CRLF footer is removed");
    assert_eq!(w, "Text.\n", "no stray carriage return is left");
    let w = run("Text.\r\n\r\n---\r\n\r\n_Generated by [Claude Code](https://claude.ai/code)_")
        .expect("a footer after a blank line is removed");
    assert_eq!(w, "Text.\n", "no stray rule is left");
    // a description that is only the footer
    let w = run(footer).expect("a lone footer is removed");
    assert_eq!(w, "\n");
    // a footer stacked by a child that rewrote a description it had read back: all go, also the one
    // that is followed by text
    let w = run(&format!("Text.\n\n{footer}\n\n{footer}")).expect("stacked footers are removed");
    assert_eq!(w, "Text.\n");
    let w = run(&format!(
        "Text.\n\n{footer}\n\nKK-REPORT: done 2999-01-01T00:00:00Z\n\n{footer}"
    ))
    .expect("a footer before a report is removed");
    assert_eq!(w, "Text.\n\nKK-REPORT: done 2999-01-01T00:00:00Z\n");
    // the other form: a "Generated with" line and its session link
    let w = run("Text.\n\n🤖 Generated with [Claude Code](https://claude.com/claude-code)\n\nhttps://claude.ai/code/session_01ABC")
        .expect("a Generated with line is removed");
    assert_eq!(w, "Text.\n");
    // no footer: nothing is written
    assert_eq!(run("## Summary\n\nText.\n"), None);
    assert_eq!(run(""), None);
    // text of the user's that looks like the footer is not the footer, last line or not
    for last in [
        "> _Generated by [Claude Code](https://claude.ai/code)_",
        "`_Generated by [Claude Code](https://claude.ai/code)_`",
        "- **Generated by Claude Code**",
        "--- Generated by Claude Code",
        "- the hook refuses a Generated with Claude Code line, as the rule says",
        "- the hook refuses a Generated with Claude Code",
        "The platform adds `_Generated by [Claude Code](https://claude.ai/code)_` itself",
    ] {
        assert_eq!(run(&format!("Text.\n\n{last}")), None, "{last}");
        assert_eq!(run(&format!("Text.\n\n---\n{last}")), None, "---\\n{last}");
    }
    // a read that fails writes nothing, whichever of the two reads it is (an empty second read
    // must never become an empty description)
    for fail_on in [1, 2] {
        assert_eq!(
            run_with(&format!("Cases, Runs, Work log\n\n{footer}"), fail_on, 0),
            None,
            "read {fail_on} fails"
        );
    }
    // a second read that succeeds but returns nothing writes nothing either
    assert_eq!(
        run_with(&format!("Cases, Runs, Work log\n\n{footer}"), 0, 2),
        None
    );
}

/// Every child, on this machine or in the cloud, with or without a board, tells the session that
/// started it when it reports; GitHub stays the record.
#[test]
fn a_child_messages_the_session_that_started_it() {
    let sb = sb();
    let dir = skill_file(&sb, "kk-breakdown");
    let story = sb.read(&dir.with_file_name("story.md"));
    for rule in [
        "**The end of every brief,** the story's own run included",
        "Report on GitHub first",
        "tell the session that started you, COORDINATOR, in one line",
        "Use `send_message` (the cloud session tool) when COORDINATOR is a session id that starts with `session_`, else `SendMessage`",
        "do not try again",
        "If COORDINATOR is `none`, send no message.",
        "the name by which other sessions know this one",
    ] {
        assert!(story.contains(rule), "story.md lacks: {rule}");
    }
    // the way each kind of child is started sends that text too
    for f in ["run-cloud.md", "run-terminal.md", "run-desktop.md"] {
        let t = sb.read(&dir.with_file_name(f));
        assert!(t.contains("\"The end of every brief\""), "{f}");
    }
    assert!(sb
        .read(&no_board_file(&sb))
        .contains("follow `kk-breakdown`'s `run-cloud.md`"));
}

/// The user may hand a whole story over: the planning session then runs each piece itself.
#[test]
fn a_story_can_run_fully_autonomously_and_the_default_stays_watched() {
    let t = breakdown_text(&sb());
    for rule in [
        "**Fully autonomous** (only for a story",
        "**No** (the default): each piece is its own session",
        "Yes does not widen what may be merged",
        "`Run: autonomous` or `Run: watched`",
        "**Autonomous** (`Run: autonomous` in `For shipping`)",
        "at most three at a time on one machine",
        "the harness calls you back when a run ends",
        "never by a process name",
        "**When this machine is lost**",
        "without `--force`",
        "git worktree add -b worktree-CHILD .claude/worktrees/CHILD BASE",
        "claude -p --session-id UUID",
        "resume a run only when its background task has ended",
        "merge it only if the user's Merge answer allows it",
        "**A usage limit, a login or a billing failure** stops every run and is not a restart",
        "is a run that was cut off: resume it with the logged UUID",
    ] {
        assert!(t.contains(rule), "kk-breakdown lacks: {rule}");
    }
    // that flag starts from the main branch, not from the story branch
    assert!(!t.contains("claude -p --worktree"), "{t}");
}
