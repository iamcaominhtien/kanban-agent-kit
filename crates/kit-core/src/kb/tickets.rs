//! Tickets: find, read, create, change, move, delete.

use super::args::Args;
use super::cli;
use super::ctx::{key, one_text, Cx};
use super::fields;
use super::render::cut;
use super::words::{Priority, RunResult, Status, TicketType, Word};
use super::Outcome;
use crate::error::{KitError, Result};
use serde_json::{json, Map, Value};
use std::io::Read;

/// The word the user typed for `--flag`, as the board spells it; an error that lists the choices
/// when it is not one of them.
fn one_of<W: Word>(flag: &str, v: &str) -> Result<String> {
    match W::parse(v) {
        Some(w) => Ok(w.as_str().to_string()),
        None => Err(KitError::User(format!(
            "--{flag} is one of: {} (not {v:?})",
            W::names().join(", ")
        ))),
    }
}

/// A text that replaces something must not be empty (an empty `--desc`, or standard input that
/// had nothing, would wipe it out); `--clear` is for emptying a field on purpose.
pub(crate) fn non_empty(t: String, what: &str) -> Result<String> {
    if t.trim().is_empty() {
        Err(KitError::User(format!(
            "{what} is empty, so nothing was sent (an empty text would wipe the old one; to empty a field on purpose use `kb edit KEY --clear FIELD`)"
        )))
    } else {
        Ok(t)
    }
}

/// Refuses a flag the command does not take, and names the ones it takes.
fn check_flags(a: &Args, known: &[&str]) -> Result<()> {
    if let Some(f) = a.unknown(known) {
        return Err(KitError::User(format!(
            "unknown flag --{f} (this command takes: {})",
            known.join(", ")
        )));
    }
    Ok(())
}

/// `projects [PROJECT]`: every project, or one with its members.
pub fn projects(cx: &Cx, a: &Args) -> Result<Outcome> {
    check_flags(a, &["json", "full"])?;
    if a.pos.len() > 2 {
        return Err(KitError::User(
            "projects takes at most one project: `kb projects [PREFIX]`".into(),
        ));
    }
    let one = match a.pos.get(1) {
        Some(w) => Some(cx.project(Some(w))?),
        None => None,
    };
    let v = match &one {
        Some(p) => cx.call_json("get_projects", json!({fields::PROJECT_ID: p.id}))?,
        None => cx.call_json("get_projects", json!({}))?,
    };
    if a.has("json") || a.has("full") {
        return Ok(Outcome::text(
            serde_json::to_string(&super::render::compact(&v)).unwrap_or_default(),
        ));
    }
    let list = match v.as_array() {
        Some(l) => l.clone(),
        None => vec![v.clone()],
    };
    let mut lines = Vec::new();
    for p in &list {
        lines.push(format!(
            "{}  {}  ({} tickets)  id {}",
            p.get("prefix").and_then(Value::as_str).unwrap_or("?"),
            flat(p.get("name").and_then(Value::as_str).unwrap_or("")),
            p.get("ticket_counter").and_then(Value::as_u64).unwrap_or(0),
            p.get("id").and_then(Value::as_str).unwrap_or("")
        ));
        if one.is_some() {
            for m in p
                .get("members")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
            {
                lines.push(format!(
                    "  member {} ({}, {}) id {}",
                    flat(str_of(&m, "name")),
                    str_of(&m, "kind"),
                    str_of(&m, "role"),
                    str_of(&m, "id")
                ));
            }
        }
    }
    if lines.is_empty() {
        lines.push("no projects: create one with `kb project new NAME PREFIX`".into());
    }
    Ok(Outcome::lines(lines))
}

/// `list [PROJECT] [--status --type --priority --parent --q --limit --offset --pending --reopened --all]`
pub fn list(cx: &Cx, a: &Args) -> Result<Outcome> {
    check_flags(
        a,
        &[
            cli::STATUS,
            cli::TYPE,
            cli::PRIORITY,
            "parent",
            "q",
            "limit",
            "offset",
            "pending",
            "reopened",
            "all",
            "json",
            "full",
        ],
    )?;
    let p = cx.project(a.pos.get(1).map(String::as_str))?;
    let mut m = Map::new();
    m.insert(fields::PROJECT_ID.into(), json!(p.id));
    if let Some(s) = a.get(cli::STATUS) {
        m.insert(
            fields::STATUS.into(),
            json!(one_of::<Status>(cli::STATUS, s)?),
        );
    }
    if let Some(s) = a.get(cli::TYPE) {
        m.insert(
            fields::TYPE.into(),
            json!(one_of::<TicketType>(cli::TYPE, s)?),
        );
    }
    if let Some(s) = a.get(cli::PRIORITY) {
        m.insert(
            fields::PRIORITY.into(),
            json!(one_of::<Priority>(cli::PRIORITY, s)?),
        );
    }
    if let Some(s) = a.get("parent") {
        m.insert(fields::PARENT_ID.into(), json!(key(Some(&s.to_string()))?));
    }
    if let Some(s) = a.get("q") {
        m.insert("q".into(), json!(s));
    }
    let limit = a.number("limit")?.unwrap_or(50);
    if limit == 0 || limit > 500 {
        return Err(KitError::User("--limit is from 1 to 500".into()));
    }
    m.insert("limit".into(), json!(limit));
    let offset = a.number("offset")?.unwrap_or(0);
    m.insert("offset".into(), json!(offset));
    if a.has("pending") {
        m.insert("pending".into(), json!(true));
    }
    if a.has("reopened") {
        m.insert("reopened".into(), json!(true));
    }
    if !a.has("all") {
        m.insert("include_wont_do".into(), json!(false));
    }
    let text = cx.call("list_tickets", Value::Object(m))?;
    if a.has("full") {
        return Ok(Outcome::text(text.trim().to_string()));
    }
    let v: Value = serde_json::from_str(&text)
        .map_err(|_| KitError::Io("the board's list was not JSON".into()))?;
    if a.has("json") {
        return Ok(Outcome::text(
            serde_json::to_string(&super::render::compact(&v)).unwrap_or_default(),
        ));
    }
    let mut lines = Vec::new();
    for t in v
        .get("tickets")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let s = |k: &str| t.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        lines.push(format!(
            "{} {} {} {}",
            s("id"),
            s(fields::STATUS),
            s(fields::PRIORITY),
            cut(&flat(&s(fields::TITLE)), 120)
        ));
    }
    let total = v.get("total").and_then(Value::as_u64).unwrap_or(0);
    let count = v.get("count").and_then(Value::as_u64).unwrap_or(0);
    let start = v.get("offset").and_then(Value::as_u64).unwrap_or(offset);
    if lines.is_empty() {
        lines.push("no tickets match".into());
    } else if total > start + count {
        lines.push(format!(
            "{} more: --offset {}",
            total - start - count,
            start + count
        ));
    }
    Ok(Outcome::lines(lines))
}

/// The parts --only can pick for show (default desc, ac, tasks, tests), with their board field.
const PARTS: [(&str, &str); 7] = [
    ("desc", fields::DESCRIPTION),
    ("ac", "acceptance_criteria"),
    ("tasks", "sub_tasks"),
    ("tests", "test_cases"),
    ("comments", "comments"),
    ("log", "work_log"),
    ("links", "links"),
];

/// `show KEY [--only desc,ac,tasks,tests,comments,log,links] [--fields k,..] [--all] [--cut N] [--full]`
pub fn show(cx: &Cx, a: &Args) -> Result<Outcome> {
    check_flags(a, &["only", "fields", "all", "cut", "full", "json"])?;
    let k = key(a.pos.get(1))?;
    if a.has("full") {
        return Ok(Outcome::text(
            cx.call("get_ticket", json!({fields::TICKET_ID: k}))?
                .trim()
                .to_string(),
        ));
    }
    if let Some(f) = a.get("fields") {
        let fields: Vec<&str> = f
            .split(',')
            .map(str::trim)
            .filter(|x| !x.is_empty())
            .collect();
        let v = cx.call_json(
            "get_ticket",
            json!({fields::TICKET_ID: k, "fields": fields}),
        )?;
        return Ok(Outcome::text(
            serde_json::to_string(&super::render::compact(&v)).unwrap_or_default(),
        ));
    }
    let wanted: Vec<String> = match a.get("only") {
        Some(o) => {
            let mut w = Vec::new();
            for p in o.split(',').map(str::trim).filter(|x| !x.is_empty()) {
                if !PARTS.iter().any(|(n, _)| *n == p) {
                    return Err(KitError::User(format!(
                        "--only takes: {} (not {p:?})",
                        PARTS.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")
                    )));
                }
                w.push(p.to_string());
            }
            w
        }
        None => ["desc", "ac", "tasks", "tests"]
            .iter()
            .map(|s| s.to_string())
            .collect(),
    };
    let mut fields: Vec<&str> = vec![
        fields::TYPE,
        fields::PRIORITY,
        "assignee",
        fields::PARENT_ID,
        "tags",
        "blocked_by",
        "pending",
    ];
    for (n, f) in PARTS {
        if wanted.iter().any(|w| w == n) {
            fields.push(f);
            if n == "links" {
                fields.push("blocks");
                fields.push("docs");
            }
        }
    }
    let v = cx.call_json(
        "get_ticket",
        json!({fields::TICKET_ID: k, "fields": fields, "activity_limit": 0}),
    )?;
    if a.has("json") {
        return Ok(Outcome::text(
            serde_json::to_string(&super::render::compact(&v)).unwrap_or_default(),
        ));
    }
    let width = a.number("cut")?.unwrap_or(300) as usize;
    Ok(Outcome::lines(render_ticket(
        &k,
        &v,
        &wanted,
        width,
        a.has("all"),
    )))
}

/// A ticket reference as the board gives it: a key, or an object that holds one.
fn ref_of(v: &Value) -> String {
    if let Some(s) = v.as_str() {
        return s.to_string();
    }
    for k in ["id", fields::TICKET_ID, fields::TARGET_ID, "key"] {
        if let Some(s) = v.get(k).and_then(Value::as_str) {
            return s.to_string();
        }
    }
    v.to_string()
}

/// Lines joined with ` / `, empty lines dropped.
fn flat(t: &str) -> String {
    t.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" / ")
}

/// A text field of a JSON object, or empty when it is missing or not text.
fn str_of<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// The compact view of a ticket.
pub fn render_ticket(
    k: &str,
    v: &Value,
    wanted: &[String],
    width: usize,
    all: bool,
) -> Vec<String> {
    let has = |p: &str| wanted.iter().any(|w| w == p);
    let mut out = Vec::new();
    let mut head = format!(
        "{k} [{}] {} {}: {}",
        str_of(v, fields::STATUS),
        str_of(v, fields::PRIORITY),
        str_of(v, fields::TYPE),
        flat(str_of(v, fields::TITLE))
    );
    if let Some(p) = v.get(fields::PARENT_ID).and_then(Value::as_str) {
        head.push_str(&format!(" (in {p})"));
    }
    out.push(head);
    if let Some(t) = v
        .get("tags")
        .and_then(Value::as_array)
        .filter(|t| !t.is_empty())
    {
        out.push(format!(
            "tags: {}",
            t.iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if has("desc") {
        let d = str_of(v, fields::DESCRIPTION).trim();
        if !d.is_empty() {
            out.push(format!("desc: {}", cut(&flat(d), width)));
        }
    }
    for (part, field, label) in [
        ("ac", "acceptance_criteria", "ac"),
        ("tasks", "sub_tasks", "task"),
    ] {
        if has(part) {
            let items = v
                .get(field)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            for (i, it) in items.iter().enumerate() {
                let mark = if it.get("done").and_then(Value::as_bool).unwrap_or(false) {
                    "x"
                } else {
                    " "
                };
                out.push(format!(
                    "{label} {} [{mark}] {}",
                    i + 1,
                    cut(str_of(it, "text"), 160)
                ));
            }
        }
    }
    if has("tests") {
        let tcs = v
            .get("test_cases")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if !tcs.is_empty() {
            let mut counts: Vec<(String, usize)> = Vec::new();
            for t in &tcs {
                let s = str_of(t, fields::STATUS).to_string();
                match counts.iter_mut().find(|(n, _)| *n == s) {
                    Some(c) => c.1 += 1,
                    None => counts.push((s, 1)),
                }
            }
            out.push(format!(
                "tests: {} ({})",
                tcs.len(),
                counts
                    .iter()
                    .map(|(s, n)| format!("{n} {s}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
            let bad: Vec<&Value> = tcs
                .iter()
                .filter(|t| str_of(t, fields::STATUS) != RunResult::Pass.as_str())
                .collect();
            let cap = if all { bad.len() } else { 10 };
            for t in bad.iter().take(cap) {
                out.push(format!(
                    "test {} {}: {}",
                    str_of(t, "code"),
                    str_of(t, fields::STATUS),
                    cut(&flat(str_of(t, fields::TITLE)), 100)
                ));
            }
            if bad.len() > cap {
                out.push(format!("... {} more not passing: --all", bad.len() - cap));
            }
            // evidence files kept on a case, passing or not
            for t in &tcs {
                let parts: Vec<String> = [
                    ("notes", "notes_files"),
                    ("data", "test_data_files"),
                    ("expected", "expected_files"),
                ]
                .iter()
                .filter_map(|(label, key)| {
                    let names: Vec<String> = t
                        .get(*key)
                        .and_then(Value::as_array)
                        .map(|l| l.iter().map(|f| str_of(f, "name").to_string()).collect())
                        .unwrap_or_default();
                    (!names.is_empty()).then(|| format!("{label}: {}", names.join(", ")))
                })
                .collect();
                if !parts.is_empty() {
                    out.push(format!(
                        "test {} files {}",
                        str_of(t, "code"),
                        cut(&parts.join(" | "), 200)
                    ));
                }
            }
        }
    }
    for (part, field, label, text_key) in [
        ("comments", "comments", "comment", "text"),
        ("log", "work_log", "log", "note"),
    ] {
        if has(part) {
            let items = v
                .get(field)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let keep = if all { items.len() } else { 5 };
            let skip = items.len().saturating_sub(keep);
            if skip > 0 {
                out.push(format!("({skip} earlier {label} entries: --all)"));
            }
            for (i, it) in items.iter().enumerate().skip(skip) {
                let kind = it
                    .get("kind")
                    .and_then(Value::as_str)
                    .map(|k| format!(" [{k}]"))
                    .unwrap_or_default();
                out.push(format!(
                    "{label} {}{kind} {}: {}",
                    i + 1,
                    str_of(it, "author"),
                    cut(&flat(str_of(it, text_key)), width)
                ));
            }
        }
    }
    if has("links") {
        for rel in ["blocks", "blocked_by"] {
            if let Some(a) = v
                .get(rel)
                .and_then(Value::as_array)
                .filter(|a| !a.is_empty())
            {
                out.push(format!(
                    "{rel}: {}",
                    a.iter().map(ref_of).collect::<Vec<_>>().join(", ")
                ));
            }
        }
        if let Some(a) = v.get("links").and_then(Value::as_array) {
            for l in a {
                out.push(format!(
                    "link {} {}",
                    str_of(l, "relation_type"),
                    str_of(l, fields::TARGET_ID)
                ));
            }
        }
        if let Some(a) = v.get("docs").and_then(Value::as_array) {
            for d in a {
                out.push(format!(
                    "doc {} {}",
                    str_of(d, fields::PAGE_ID),
                    cut(str_of(d, fields::TITLE), width)
                ));
            }
        }
    }
    let hidden: Vec<&str> = ["comments", "log", "links"]
        .into_iter()
        .filter(|p| !has(p))
        .collect();
    if !hidden.is_empty() {
        out.push(format!(
            "(not shown: {}; `kb show {k} --only {}`)",
            hidden.join(", "),
            hidden.join(",")
        ));
    }
    out
}

/// `new PROJECT "title" [--type --priority --desc TEXT|--file F --parent KEY --status --estimate --due --start --tag T.. --assignee ID --ac TEXT..]`
pub fn new(cx: &Cx, a: &Args, stdin: &mut dyn Read) -> Result<Outcome> {
    check_flags(
        a,
        &[
            cli::TYPE,
            cli::PRIORITY,
            "desc",
            "file",
            "parent",
            cli::STATUS,
            "estimate",
            "due",
            "start",
            "tag",
            "assignee",
            "ac",
            "dry-run",
            "json",
            "full",
        ],
    )?;
    let p = cx.project(a.pos.get(1).map(String::as_str))?;
    let title =
        a.pos.get(2).cloned().ok_or_else(|| {
            KitError::User("new needs a title: `kb new PROJECT \"title\"`".into())
        })?;
    if a.pos.len() > 3 {
        return Err(KitError::User(
            "new takes one title: put it in quotes".into(),
        ));
    }
    let mut m = Map::new();
    m.insert(fields::ACTION.into(), json!("create"));
    m.insert(fields::PROJECT_ID.into(), json!(p.id));
    m.insert(fields::TITLE.into(), json!(title));
    if let Some(t) = a.get(cli::TYPE) {
        m.insert(
            fields::TYPE.into(),
            json!(one_of::<TicketType>(cli::TYPE, t)?),
        );
    }
    if let Some(t) = a.get(cli::PRIORITY) {
        m.insert(
            fields::PRIORITY.into(),
            json!(one_of::<Priority>(cli::PRIORITY, t)?),
        );
    }
    if let Some(t) = a.get(cli::STATUS) {
        m.insert(
            fields::STATUS.into(),
            json!(one_of::<Status>(cli::STATUS, t)?),
        );
    }
    if a.has("file") && a.has("desc") {
        return Err(KitError::User(
            "give the description with --desc or with --file, not both".into(),
        ));
    }
    if a.has("file") {
        m.insert(
            fields::DESCRIPTION.into(),
            json!(non_empty(
                one_text(a, 3, "new --file", stdin)?,
                "the description"
            )?),
        );
    } else if let Some(d) = a.get("desc") {
        m.insert(
            fields::DESCRIPTION.into(),
            json!(non_empty(d.to_string(), "--desc")?),
        );
    }
    if let Some(p) = a.get("parent") {
        m.insert(fields::PARENT_ID.into(), json!(key(Some(&p.to_string()))?));
    }
    if let Some(e) = a.get("estimate") {
        m.insert(
            "estimate".into(),
            json!(e
                .parse::<f64>()
                .map_err(|_| KitError::User("--estimate takes a number".into()))?),
        );
    }
    if let Some(d) = a.get("due") {
        m.insert("due_date".into(), json!(d));
    }
    if let Some(d) = a.get("start") {
        m.insert("start_date".into(), json!(d));
    }
    if let Some(d) = a.get("assignee") {
        m.insert("assignee".into(), json!(d));
    }
    let tags = a.all("tag");
    if !tags.is_empty() {
        m.insert("tags".into(), json!(tags));
    }
    let ac = a.all("ac");
    if ac.len() > 50 {
        return Err(KitError::User(
            "a ticket is created with at most 50 criteria".into(),
        ));
    }
    if !ac.is_empty() {
        m.insert("acceptance_criteria".into(), json!(ac));
    }
    m.insert("response".into(), json!("id"));
    if a.has("dry-run") {
        return Ok(Outcome::text(format!(
            "would call manage_ticket {}",
            Value::Object(m)
        )));
    }
    let line = cx
        .call("manage_ticket", Value::Object(m))?
        .trim()
        .to_string();
    let value = line.split_whitespace().nth(1).map(str::to_string);
    Ok(Outcome {
        lines: vec![line],
        value,
        failed: None,
    })
}

/// `edit KEY [--title --desc|--file|--append-desc --type --priority --status --tags a,b --assignee ID --estimate N --due D --start D --parent KEY --clear f,g --reason R]`
pub fn edit(cx: &Cx, a: &Args, stdin: &mut dyn Read) -> Result<Outcome> {
    check_flags(
        a,
        &[
            cli::TITLE,
            "desc",
            "file",
            "append-desc",
            cli::TYPE,
            cli::PRIORITY,
            cli::STATUS,
            "tags",
            "assignee",
            "estimate",
            "due",
            "start",
            "parent",
            "clear",
            "reason",
            "dry-run",
            "force",
        ],
    )?;
    let k = key(a.pos.get(1))?;
    let mut m = Map::new();
    m.insert(fields::ACTION.into(), json!("update"));
    m.insert(fields::TICKET_ID.into(), json!(k));
    if let Some(t) = a.get(cli::TITLE) {
        m.insert(fields::TITLE.into(), json!(t));
    }
    if ["file", "desc", "append-desc"]
        .iter()
        .filter(|f| a.has(f))
        .count()
        > 1
    {
        return Err(KitError::User(
            "give the description with one of --desc, --file or --append-desc (the others would be dropped)".into(),
        ));
    }
    if a.has("file") {
        m.insert(
            fields::DESCRIPTION.into(),
            json!(non_empty(
                one_text(a, 2, "edit --file", stdin)?,
                "the description"
            )?),
        );
    } else if let Some(d) = a.get("desc") {
        m.insert(
            fields::DESCRIPTION.into(),
            json!(non_empty(d.to_string(), "--desc")?),
        );
    } else if let Some(add) = a.get("append-desc") {
        let cur = cx.call_json(
            "get_ticket",
            json!({fields::TICKET_ID: k, "fields": [fields::DESCRIPTION]}),
        )?;
        let old = str_of(&cur, fields::DESCRIPTION).trim_end().to_string();
        m.insert(
            fields::DESCRIPTION.into(),
            json!(if old.is_empty() {
                add.to_string()
            } else {
                format!("{old}\n\n{add}")
            }),
        );
    }
    if let Some(t) = a.get(cli::TYPE) {
        m.insert(
            fields::TYPE.into(),
            json!(one_of::<TicketType>(cli::TYPE, t)?),
        );
    }
    if let Some(t) = a.get(cli::PRIORITY) {
        m.insert(
            fields::PRIORITY.into(),
            json!(one_of::<Priority>(cli::PRIORITY, t)?),
        );
    }
    if let Some(s) = a.get(cli::STATUS) {
        status_into(&mut m, s, a)?;
    }
    if let Some(t) = a.get("tags") {
        m.insert(
            "tags".into(),
            json!(t
                .split(',')
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .collect::<Vec<_>>()),
        );
    }
    for (flag, field) in [
        ("assignee", "assignee"),
        ("due", "due_date"),
        ("start", "start_date"),
        ("parent", fields::PARENT_ID),
    ] {
        if let Some(v) = a.get(flag) {
            let val = if flag == "parent" {
                key(Some(&v.to_string()))?
            } else {
                v.to_string()
            };
            m.insert(field.into(), json!(val));
        }
    }
    if let Some(e) = a.get("estimate") {
        m.insert(
            "estimate".into(),
            json!(e
                .parse::<f64>()
                .map_err(|_| KitError::User("--estimate takes a number".into()))?),
        );
    }
    if let Some(c) = a.get("clear") {
        let ok = [
            "estimate",
            "due_date",
            "start_date",
            fields::PARENT_ID,
            "assignee",
            "repo_path",
            "wont_do_reason",
        ];
        let names: Vec<String> = c
            .split(',')
            .map(|x| match x.trim() {
                "due" => "due_date".to_string(),
                "start" => "start_date".to_string(),
                "parent" => fields::PARENT_ID.to_string(),
                other => other.to_string(),
            })
            .collect();
        for n in &names {
            if !ok.contains(&n.as_str()) {
                return Err(KitError::User(format!("--clear takes: estimate, due, start_date, parent_id, assignee, repo_path, wont_do_reason (not {n:?})")));
            }
        }
        m.insert("clear_fields".into(), json!(names));
    }
    if m.len() == 2 {
        return Err(KitError::User("edit needs something to change: --title --desc --type --priority --status --tags --assignee --estimate --due --start --parent --clear".into()));
    }
    m.insert("response".into(), json!("id"));
    if a.has("dry-run") {
        return Ok(Outcome::text(format!(
            "would call manage_ticket {}",
            Value::Object(m)
        )));
    }
    Ok(Outcome::text(
        cx.call("manage_ticket", Value::Object(m))?
            .trim()
            .to_string(),
    ))
}

/// Sets the status in a change: done needs --force, and wont_do needs --reason.
fn status_into(m: &mut Map<String, Value>, s: &str, a: &Args) -> Result<()> {
    let s = one_of::<Status>(cli::STATUS, s)?;
    if s == Status::Done.as_str() && !a.has("force") {
        return Err(KitError::User(
            "the user closes tickets: use `finish` (review) and say what is left; `--force` if you are the user".into(),
        ));
    }
    if s == Status::WontDo.as_str() {
        let r = a
            .get("reason")
            .ok_or_else(|| KitError::User("wont_do needs --reason \"why\"".into()))?;
        m.insert("wont_do_reason".into(), json!(r));
    }
    m.insert(fields::STATUS.into(), json!(s));
    Ok(())
}

/// The status of a ticket now.
fn status_now(cx: &Cx, k: &str) -> Result<String> {
    let v = cx.call_json(
        "get_ticket",
        json!({fields::TICKET_ID: k, "fields": [], "activity_limit": 0}),
    )?;
    Ok(str_of(&v, fields::STATUS).to_string())
}

/// `status KEY S`, `start KEY`, `finish KEY`
pub fn status(cx: &Cx, a: &Args, cmd: &str) -> Result<Outcome> {
    check_flags(
        a,
        &[
            "reason", "force", "dry-run", "full", "json", "only", "all", "cut",
        ],
    )?;
    let k = key(a.pos.get(1))?;
    let target = match cmd {
        "start" => Status::InProgress.as_str().to_string(),
        "finish" => Status::Review.as_str().to_string(),
        _ => a.pos.get(2).cloned().ok_or_else(|| {
            KitError::User(format!(
                "status needs a value: {}",
                Status::names().join(", ")
            ))
        })?,
    };
    let mut m = Map::new();
    m.insert(fields::ACTION.into(), json!("update"));
    m.insert(fields::TICKET_ID.into(), json!(k));
    status_into(&mut m, &target, a)?;
    if a.has("dry-run") {
        m.insert("response".into(), json!("id"));
        return Ok(Outcome::text(format!(
            "would call manage_ticket {}",
            Value::Object(m)
        )));
    }
    let mut lines = Vec::new();
    if status_now(cx, &k)? == target {
        lines.push(format!("no change: {k} is already {target}"));
    } else {
        m.insert("response".into(), json!("id"));
        lines.push(
            cx.call("manage_ticket", Value::Object(m))?
                .trim()
                .to_string(),
        );
    }
    if cmd == "start" {
        let shown = show(
            cx,
            &Args {
                pos: vec!["show".into(), k],
                flags: vec![],
            },
        )?;
        lines.extend(shown.lines);
    }
    Ok(Outcome::lines(lines))
}

/// `rm KEY --yes`
pub fn rm(cx: &Cx, a: &Args) -> Result<Outcome> {
    check_flags(a, &["yes", "dry-run"])?;
    let k = key(a.pos.get(1))?;
    if !a.has("yes") {
        return Err(KitError::User(format!(
            "deleting {k} is permanent (its items, links and workspace go too): add --yes, or `kb status {k} wont_do --reason \"..\"` to keep the history"
        )));
    }
    let m = json!({fields::ACTION: "delete", fields::TICKET_ID: k, "response": "id"});
    if a.has("dry-run") {
        return Ok(Outcome::text(format!("would call manage_ticket {m}")));
    }
    Ok(Outcome::text(
        cx.call("manage_ticket", m)?.trim().to_string(),
    ))
}
