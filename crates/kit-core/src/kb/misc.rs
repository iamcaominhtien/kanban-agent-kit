//! Relations, reopen/pend/resume, projects, members, branches, wait.

use super::args::Args;
use super::cli;
use super::ctx::{key, Cx};
use super::fields;
use super::words::{BranchStatus, Relation, Word};
use super::Outcome;
use crate::error::{KitError, Result};
use serde_json::{json, Map, Value};

/// Refuses a flag the command does not take, and names the ones it takes.
fn check(a: &Args, known: &[&str]) -> Result<()> {
    match a.unknown(known) {
        Some(f) => Err(KitError::User(format!(
            "unknown flag --{f} (this command takes: {})",
            known.join(", ")
        ))),
        None => Ok(()),
    }
}

/// Call a tool with `m`, or say what would be called.
fn go(cx: &Cx, tool: &str, mut m: Map<String, Value>, a: &Args) -> Result<Outcome> {
    if matches!(tool, "manage_ticket" | "ticket_items" | "ticket_branches") {
        m.insert("response".into(), json!("id"));
    }
    if a.has("dry-run") {
        return Ok(Outcome::text(format!(
            "would call {tool} {}",
            Value::Object(m)
        )));
    }
    let text = cx.call(tool, Value::Object(m))?;
    let mut t = text.trim().to_string();
    if tool == "manage_project" {
        if let Ok(v) = serde_json::from_str::<Value>(&t) {
            if let Some(prefix) = v.get("prefix").and_then(Value::as_str) {
                t = format!(
                    "ok {prefix} {} (id {})",
                    v.get("name").and_then(Value::as_str).unwrap_or(""),
                    v.get("id").and_then(Value::as_str).unwrap_or("")
                );
            }
        }
    }
    let value = if t.starts_with("ok ") {
        t.split_whitespace().nth(1).map(str::to_string)
    } else {
        None
    };
    Ok(Outcome {
        lines: vec![t],
        value,
        failed: None,
    })
}

/// Builds a JSON object from key and value pairs.
fn obj(pairs: &[(&str, Value)]) -> Map<String, Value> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect()
}

/// The positional word at index i, or an error naming what is missing.
fn need<'a>(a: &'a Args, i: usize, what: &str) -> Result<&'a String> {
    a.pos
        .get(i)
        .ok_or_else(|| KitError::User(format!("{what} is missing: see `kanban-kit kb help`")))
}

/// `rel KEY block|unblock|link|unlink TARGET [--type T]`
pub fn rel(cx: &Cx, a: &Args) -> Result<Outcome> {
    check(a, &[cli::TYPE, "dry-run", "project"])?;
    let k = key(a.pos.get(1))?;
    let verb = need(a, 2, "the verb (block, unblock, link, unlink, doc, undoc)")?.as_str();
    if verb == "doc" || verb == "undoc" {
        let page = super::docs::page_id(cx, a, a.pos.get(3))?;
        return go(
            cx,
            "manage_ticket",
            obj(&[
                (
                    fields::ACTION,
                    json!(if verb == "doc" {
                        "link_doc"
                    } else {
                        "unlink_doc"
                    }),
                ),
                (fields::TICKET_ID, json!(k)),
                (fields::PAGE_ID, json!(page)),
            ]),
            a,
        );
    }
    let target = key(a.pos.get(3))?;
    match verb {
        "block" | "unblock" => go(
            cx,
            "manage_ticket",
            obj(&[
                (fields::ACTION, json!(verb)),
                (fields::TICKET_ID, json!(k)),
                (fields::TARGET_ID, json!(target)),
            ]),
            a,
        ),
        "link" => {
            let t = a.get(cli::TYPE).unwrap_or(Relation::RelatesTo.as_str());
            let ok = Relation::names();
            if !ok.contains(&t) {
                return Err(KitError::User(format!(
                    "--type is one of: {}",
                    ok.join(", ")
                )));
            }
            go(
                cx,
                "manage_ticket",
                obj(&[
                    (fields::ACTION, json!("link")),
                    (fields::TICKET_ID, json!(k)),
                    (fields::TARGET_ID, json!(target)),
                    ("relation_type", json!(t)),
                ]),
                a,
            )
        }
        "unlink" => {
            let v = cx.call_json(
                "get_ticket",
                json!({fields::TICKET_ID: k, "fields": ["links"], "activity_limit": 0}),
            )?;
            let id = v
                .get("links")
                .and_then(Value::as_array)
                .and_then(|l| {
                    l.iter().find(|x| {
                        x.get(fields::TARGET_ID).and_then(Value::as_str) == Some(target.as_str())
                    })
                })
                .and_then(|x| x.get("id").and_then(Value::as_str))
                .map(str::to_string)
                .ok_or_else(|| {
                    KitError::User(format!(
                        "{k} has no link to {target}: `kb show {k} --only links`"
                    ))
                })?;
            go(
                cx,
                "manage_ticket",
                obj(&[
                    (fields::ACTION, json!("unlink")),
                    (fields::TICKET_ID, json!(k)),
                    ("link_id", json!(id)),
                ]),
                a,
            )
        }
        other => Err(KitError::User(format!(
            "rel has block, unblock, link, unlink, not {other:?}"
        ))),
    }
}

/// Reopens a closed ticket, with options to reset its checklist and tests or reopen its parent.
pub fn reopen(cx: &Cx, a: &Args) -> Result<Outcome> {
    check(
        a,
        &[
            "reason",
            "reset-ac",
            "reset-tests",
            "unassign",
            "reopen-parent",
            "dry-run",
        ],
    )?;
    let k = key(a.pos.get(1))?;
    let mut m = obj(&[
        (fields::ACTION, json!("reopen")),
        (fields::TICKET_ID, json!(k)),
    ]);
    if let Some(r) = a.get("reason") {
        m.insert("reason".into(), json!(r));
    }
    for (f, p) in [
        ("reset-ac", "reset_ac"),
        ("reset-tests", "reset_tests"),
        ("unassign", "unassign"),
        ("reopen-parent", "reopen_parent"),
    ] {
        if a.has(f) {
            m.insert(p.into(), json!(true));
        }
    }
    go(cx, "manage_ticket", m, a)
}

/// Takes a pended ticket back to work, optionally adding a comment.
pub fn resume(cx: &Cx, a: &Args) -> Result<Outcome> {
    check(a, &["reason", "comment", "dry-run"])?;
    let k = key(a.pos.get(1))?;
    let mut m = obj(&[
        (fields::ACTION, json!("resume")),
        (fields::TICKET_ID, json!(k)),
    ]);
    if let Some(r) = a.get("reason") {
        m.insert("reason".into(), json!(r));
    }
    if a.has("comment") {
        m.insert("add_comment".into(), json!(true));
    }
    go(cx, "manage_ticket", m, a)
}

/// `pend KEY (--ticket T | --person MEMBER | --party TEXT) [--note N] [--block]`
pub fn pend(cx: &Cx, a: &Args) -> Result<Outcome> {
    check(
        a,
        &["ticket", "person", "party", "note", "block", "dry-run"],
    )?;
    let k = key(a.pos.get(1))?;
    let mut m = obj(&[
        (fields::ACTION, json!("pend")),
        (fields::TICKET_ID, json!(k)),
    ]);
    match (a.get("ticket"), a.get("person"), a.get("party")) {
        (Some(t), None, None) => {
            m.insert("reason_type".into(), json!("ticket"));
            m.insert(fields::TARGET_ID.into(), json!(key(Some(&t.to_string()))?));
        }
        (None, Some(p), None) => {
            m.insert("reason_type".into(), json!("person"));
            m.insert("member_id".into(), json!(p));
        }
        (None, None, Some(p)) => {
            m.insert("reason_type".into(), json!("party"));
            m.insert("party".into(), json!(p));
        }
        _ => {
            return Err(KitError::User(
                "pend needs exactly one of --ticket KEY, --person MEMBER_ID, --party TEXT".into(),
            ))
        }
    }
    if let Some(n) = a.get("note") {
        m.insert("note".into(), json!(n));
    }
    if a.has("block") {
        m.insert("add_blocked_by".into(), json!(true));
    }
    go(cx, "manage_ticket", m, a)
}

/// A colour as the board wants it: `#rgb` or `#rrggbb`.
fn hex_color(c: &str) -> Result<String> {
    let h = c.strip_prefix('#').unwrap_or(c);
    if matches!(h.len(), 3 | 6) && h.chars().all(|x| x.is_ascii_hexdigit()) {
        Ok(format!("#{h}"))
    } else {
        Err(KitError::User(format!(
            "--color is a hex colour such as #6366f1, not {c:?}"
        )))
    }
}

/// `project new NAME PREFIX [--color C]`, `project edit PROJECT [--name --color --repo-path --worktree-template --worktree-default true|false]`
pub fn project(cx: &Cx, a: &Args) -> Result<Outcome> {
    check(
        a,
        &[
            "color",
            "name",
            "repo-path",
            "worktree-template",
            "worktree-default",
            "dry-run",
        ],
    )?;
    match need(a, 1, "the verb (new, edit)")?.as_str() {
        "new" => {
            let name = need(a, 2, "the project name")?;
            let prefix = need(a, 3, "the prefix (up to 6 capitals or digits)")?;
            let prefix = prefix.to_ascii_uppercase();
            if prefix.is_empty()
                || prefix.len() > 6
                || !prefix
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
            {
                return Err(KitError::User(format!(
                    "the prefix is 1 to 6 capital letters or digits (not {prefix:?}), e.g. KAK"
                )));
            }
            let mut m = obj(&[
                (fields::ACTION, json!("create")),
                ("name", json!(name)),
                ("prefix", json!(prefix)),
            ]);
            if let Some(c) = a.get("color") {
                m.insert("color".into(), json!(hex_color(c)?));
            }
            for f in ["repo-path", "worktree-template", "worktree-default", "name"] {
                if a.has(f) {
                    return Err(KitError::User(format!(
                        "project new takes --color only; the board ignores --{f} when it creates a project: create it, then `kb project edit PREFIX --{f} ...`"
                    )));
                }
            }
            go(cx, "manage_project", m, a)
        }
        "edit" => {
            let p = cx.project(a.pos.get(2).map(String::as_str))?;
            let mut m = obj(&[
                (fields::ACTION, json!("update")),
                (fields::PROJECT_ID, json!(p.id)),
            ]);
            for (f, k) in [
                ("name", "name"),
                ("repo-path", "repo_path"),
                ("worktree-template", "worktree_template"),
            ] {
                if let Some(v) = a.get(f) {
                    m.insert(k.into(), json!(v));
                }
            }
            if let Some(c) = a.get("color") {
                m.insert("color".into(), json!(hex_color(c)?));
            }
            if let Some(v) = a.get("worktree-default") {
                m.insert("worktree_by_default".into(), json!(v == "true"));
            }
            if m.len() == 2 {
                return Err(KitError::User("project edit needs something to change: --name --color --repo-path --worktree-template --worktree-default".into()));
            }
            go(cx, "manage_project", m, a)
        }
        other => Err(KitError::User(format!(
            "project has new and edit, not {other:?}"
        ))),
    }
}

/// `member add PROJECT NAME [--color C]`, `member rm PROJECT MEMBER --yes` (MEMBER is a name or id)
pub fn member(cx: &Cx, a: &Args) -> Result<Outcome> {
    check(a, &["color", "yes", "dry-run"])?;
    let p = cx.project(a.pos.get(2).map(String::as_str))?;
    match need(a, 1, "the verb (add, rm)")?.as_str() {
        "add" => {
            let name = need(a, 3, "the member's name")?;
            let v = cx.call_json("get_projects", json!({fields::PROJECT_ID: p.id}))?;
            let taken = v
                .get("members")
                .and_then(Value::as_array)
                .is_some_and(|ms| {
                    ms.iter().any(|m| {
                        m.get("name")
                            .and_then(Value::as_str)
                            .is_some_and(|n| n.eq_ignore_ascii_case(name))
                    })
                });
            if taken {
                return Err(KitError::User(format!(
                    "{name:?} is already a member of {}: `kb projects {}` lists the members",
                    p.prefix, p.prefix
                )));
            }
            let mut m = obj(&[
                (fields::ACTION, json!("add_member")),
                (fields::PROJECT_ID, json!(p.id)),
                ("name", json!(name)),
            ]);
            if let Some(c) = a.get("color") {
                m.insert("color".into(), json!(c));
            }
            go(cx, "manage_project", m, a)
        }
        "rm" => {
            let who = need(a, 3, "the member (name or id)")?;
            if !a.has("yes") {
                return Err(KitError::User(
                    "removing a member unassigns their closed tickets: add --yes".into(),
                ));
            }
            let v = cx.call_json("get_projects", json!({fields::PROJECT_ID: p.id}))?;
            let members = v
                .get("members")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let id = members
                .iter()
                .find(|m| {
                    m.get("id").and_then(Value::as_str) == Some(who.as_str())
                        || m.get("name").and_then(Value::as_str) == Some(who.as_str())
                })
                .and_then(|m| m.get("id").and_then(Value::as_str))
                .map(str::to_string)
                .ok_or_else(|| KitError::User(format!("no member {who:?} in {}", p.prefix)))?;
            go(
                cx,
                "manage_project",
                obj(&[
                    (fields::ACTION, json!("remove_member")),
                    (fields::PROJECT_ID, json!(p.id)),
                    ("member_id", json!(id)),
                ]),
                a,
            )
        }
        other => Err(KitError::User(format!(
            "member has add and rm, not {other:?}"
        ))),
    }
}

/// `branch KEY add NAME [--from B --status S --pr URL --worktree PATH --adopt]`, `update BRANCH [...]`, `rm BRANCH [--git --worktree-git --force] --yes`, `checkout BRANCH`
pub fn branch(cx: &Cx, a: &Args) -> Result<Outcome> {
    check(
        a,
        &[
            "from",
            cli::STATUS,
            "pr",
            "commit",
            "worktree",
            "adopt",
            "name",
            "git",
            "worktree-git",
            "force",
            "yes",
            "dry-run",
        ],
    )?;
    let k = key(a.pos.get(1))?;
    let verb = need(a, 2, "the verb (add, update, rm, checkout)")?.as_str();
    let name = need(a, 3, "the branch name")?;
    let mut m = obj(&[(fields::TICKET_ID, json!(k))]);
    let status_ok = BranchStatus::names();
    if let Some(s) = a.get(cli::STATUS) {
        if !status_ok.contains(&s) {
            return Err(KitError::User(format!(
                "--status is one of: {}",
                status_ok.join(", ")
            )));
        }
        m.insert(fields::STATUS.into(), json!(s));
    }
    if let Some(v) = a.get("from") {
        m.insert("branch_from".into(), json!(v));
    }
    if let Some(v) = a.get("pr") {
        m.insert("pr_url".into(), json!(v));
    }
    if let Some(v) = a.get("commit") {
        m.insert("commit_hash".into(), json!(v));
    }
    match verb {
        "add" => {
            m.insert(fields::ACTION.into(), json!("add"));
            m.insert("name".into(), json!(name));
            if let Some(w) = a.get("worktree") {
                m.insert("worktree_path".into(), json!(w));
            }
            if a.has("adopt") {
                m.insert("adopt".into(), json!(true));
            }
        }
        "update" => {
            m.insert(fields::ACTION.into(), json!("update"));
            m.insert("branch".into(), json!(name));
            if let Some(n) = a.get("name") {
                m.insert("name".into(), json!(n));
            }
        }
        "rm" => {
            if !a.has("yes") {
                return Err(KitError::User("removing a branch can delete the git branch and its worktree: add --yes (the board record only, unless --git or --worktree-git)".into()));
            }
            m.insert(fields::ACTION.into(), json!("delete"));
            m.insert("branch".into(), json!(name));
            if a.has("git") {
                m.insert("delete_git_branch".into(), json!(true));
            }
            if a.has("worktree-git") {
                m.insert("remove_worktree".into(), json!(true));
            }
            if a.has("force") {
                m.insert("force".into(), json!(true));
            }
        }
        "checkout" => {
            m.insert(fields::ACTION.into(), json!("checkout"));
            m.insert("branch".into(), json!(name));
        }
        other => {
            return Err(KitError::User(format!(
                "branch has add, update, rm, checkout, not {other:?}"
            )))
        }
    }
    go(cx, "ticket_branches", m, a)
}

/// `wait [PROJECT] [--since N] [--timeout S]`
pub fn wait(cx: &Cx, a: &Args) -> Result<Outcome> {
    check(a, &["since", "timeout", "json", "dry-run"])?;
    let mut m = Map::new();
    if let Some(p) = a.pos.get(1) {
        m.insert(fields::PROJECT_ID.into(), json!(cx.project(Some(p))?.id));
    }
    if let Some(s) = a.number("since")? {
        m.insert("since".into(), json!(s));
    }
    let t = a.number("timeout")?.unwrap_or(30);
    if !(1..=120).contains(&t) {
        return Err(KitError::User("--timeout is from 1 to 120 seconds".into()));
    }
    m.insert("timeout_s".into(), json!(t));
    if a.has("dry-run") {
        return Ok(Outcome::text(format!(
            "would call board_wait {}",
            Value::Object(m)
        )));
    }
    let text = cx.call("board_wait", Value::Object(m))?;
    Ok(Outcome::text(text.trim().to_string()))
}

/// `workspace KEY`: the folder the board keeps for this ticket's files.
pub fn workspace(cx: &Cx, a: &Args) -> Result<Outcome> {
    check(a, &["dry-run"])?;
    let k = key(a.pos.get(1))?;
    let o = go(
        cx,
        "manage_ticket",
        obj(&[
            (fields::ACTION, json!("workspace")),
            (fields::TICKET_ID, json!(k)),
        ]),
        a,
    )?;
    Ok(o)
}
