//! Docs pages: list, read, create, edit, move, comment, versions, search.
//!
//! The board edits a page by its blocks, so an edit by section, text or block id keeps every other
//! block's id and format. Nothing here goes through a path that rewrites the whole page, except
//! `doc update`, which the board checks against a `base_version`.

use super::args::Args;
use super::cli;
use super::ctx::{one_text, Cx};
use super::fields;
use super::render::cut;
use super::Outcome;
use crate::error::{KitError, Result};
use serde_json::{json, Map, Value};
use std::io::Read;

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

/// Whether a word has the shape of a board id: 36 characters with four dashes.
fn looks_like_id(w: &str) -> bool {
    w.len() == 36 && w.chars().filter(|c| *c == '-').count() == 4
}

/// A page by id, or by exact title (case-insensitive) inside `--project` (or the only project).
pub(crate) fn page_id(cx: &Cx, a: &Args, word: Option<&String>) -> Result<String> {
    let w = word.ok_or_else(|| {
        KitError::User("which page? give its id, or its title with --project".into())
    })?;
    if looks_like_id(w) {
        return Ok(w.clone());
    }
    let p = cx.project(a.get("project"))?;
    let list = cx.call_json(
        "docs_read",
        json!({fields::ACTION: "list", fields::PROJECT_ID: p.id}),
    )?;
    let hits: Vec<&Value> = list
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|x| {
                    x.get(fields::TITLE)
                        .and_then(Value::as_str)
                        .is_some_and(|t| t.eq_ignore_ascii_case(w))
                })
                .collect()
        })
        .unwrap_or_default();
    match hits.len() {
        1 => Ok(hits[0]
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()),
        0 => Err(KitError::User(format!(
            "no page titled {w:?} in {}: `kb docs {}` lists the pages",
            p.prefix, p.prefix
        ))),
        n => Err(KitError::User(format!(
            "{n} pages are titled {w:?}: use the id from `kb docs {}`",
            p.prefix
        ))),
    }
}

/// `docs [PROJECT]`: the page tree, one line per page.
pub fn tree(cx: &Cx, a: &Args) -> Result<Outcome> {
    check(a, &["json", "full"])?;
    let p = cx.project(a.pos.get(1).map(String::as_str))?;
    let v = cx.call_json(
        "docs_read",
        json!({fields::ACTION: "list", fields::PROJECT_ID: p.id}),
    )?;
    let pages = v.as_array().cloned().unwrap_or_default();
    if a.has("json") || a.has("full") {
        return Ok(Outcome::text(
            serde_json::to_string(&super::render::compact(&v)).unwrap_or_default(),
        ));
    }
    let depth = |first: Option<&str>| {
        let mut d = 0;
        let mut id: Option<String> = first.map(str::to_string);
        while let Some(pid) = id {
            d += 1;
            id = pages
                .iter()
                .find(|x| x.get("id").and_then(Value::as_str) == Some(pid.as_str()))
                .and_then(|x| x.get(fields::PARENT_ID).and_then(Value::as_str))
                .map(str::to_string);
            if d > 12 {
                break;
            }
        }
        d
    };
    let mut lines: Vec<String> = pages
        .iter()
        .map(|x| {
            let s = |k: &str| x.get(k).and_then(Value::as_str).unwrap_or("");
            format!(
                "{}{}  {}  [{}]",
                "  ".repeat(depth(x.get(fields::PARENT_ID).and_then(Value::as_str))),
                s(fields::TITLE),
                s("id"),
                s(fields::STATUS)
            )
        })
        .collect();
    if lines.is_empty() {
        lines.push("no pages".into());
    }
    Ok(Outcome::lines(lines))
}

/// `doc PAGE [--section S | --block ID] [--blocks] [--outline] [--cut N] [--full]`
pub fn read(cx: &Cx, a: &Args) -> Result<Outcome> {
    check(
        a,
        &[
            "project", "section", "block", "blocks", "outline", "cut", "full", "json",
        ],
    )?;
    let id = page_id(cx, a, a.pos.get(1))?;
    if let Some(b) = a.get("block") {
        let v = cx.call_json(
            "docs_read",
            json!({fields::ACTION: "block", fields::PAGE_ID: id, "block_id": b}),
        )?;
        return Ok(Outcome::text(
            v.get("markdown")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| v.to_string()),
        ));
    }
    let mut m = Map::new();
    m.insert(fields::ACTION.into(), json!("get"));
    m.insert(fields::PAGE_ID.into(), json!(id));
    if let Some(s) = a.get("section") {
        m.insert("section".into(), json!(s));
    }
    if !a.has("blocks") {
        m.insert("plain".into(), json!(true));
    }
    let v = cx.call_json("docs_read", Value::Object(m))?;
    let title = v.get(fields::TITLE).and_then(Value::as_str).unwrap_or("");
    let ver = v.get("version").and_then(Value::as_u64).unwrap_or(0);
    let md = v.get("markdown").and_then(Value::as_str).unwrap_or("");
    let mut lines = vec![format!(
        "{title} (v{ver}, {}) {id}",
        v.get(fields::STATUS).and_then(Value::as_str).unwrap_or("?")
    )];
    if a.has("outline") {
        lines.extend(
            md.lines()
                .filter(|l| l.starts_with('#'))
                .map(str::to_string),
        );
        return Ok(Outcome::lines(lines));
    }
    if a.has("full") {
        lines.push(md.to_string());
    } else {
        let width = a.number("cut")?.unwrap_or(4000) as usize;
        lines.push(
            cut(md, width).replace("use --full", "use --full, or --section TITLE, or --outline"),
        );
    }
    Ok(Outcome::lines(lines))
}

/// The one-line answer for a page that was written: its id, version, title and changes.
fn page_line(v: &Value, what: &str, a: &Args) -> Outcome {
    let id = v
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let ver = v
        .get("version")
        .and_then(Value::as_u64)
        .map(|n| format!(" v{n}"))
        .unwrap_or_default();
    let ch = v
        .get("changed")
        .and_then(Value::as_array)
        .map(|a| {
            format!(
                " changed: {}",
                a.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join("; ")
            )
        })
        .unwrap_or_default();
    let title = v
        .get(fields::TITLE)
        .and_then(Value::as_str)
        .map(|t| format!(" \"{t}\""))
        .unwrap_or_default();
    let mut lines = vec![format!("ok doc {what} {id}{ver}{title}{ch}")];
    lines.extend(super::stream::watch_line(v, a));
    Outcome {
        lines,
        value: Some(id),
        failed: None,
    }
}

/// Sends a docs_write call, or says what it would send with --dry-run.
fn call(cx: &Cx, m: Map<String, Value>, a: &Args, what: &str) -> Result<Outcome> {
    if a.has("dry-run") {
        return Ok(Outcome::text(format!(
            "would call docs_write {}",
            Value::Object(m)
        )));
    }
    let v = cx.call_json("docs_write", Value::Object(m))?;
    Ok(page_line(&v, what, a))
}

/// The text of a command: --text or --body, else the words after the verb or a --file.
fn body(a: &Args, from: usize, what: &str, stdin: &mut dyn Read) -> Result<String> {
    if let Some(t) = a.get("text").or_else(|| a.get("body")) {
        return Ok(t.to_string());
    }
    one_text(a, from, what, stdin)
}

/// An exclusive lock on one page for the time of an edit: `kb` processes on this computer that edit
/// the same page take turns, so none of them overwrites another (the board itself reads the page,
/// changes one block and writes it back without a lock).
fn lock_page(id: &str) -> Result<std::fs::File> {
    let safe: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    let path = std::env::temp_dir().join(format!("kanban-kit-page-{safe}.lock"));
    let f = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .map_err(|e| KitError::Io(format!("cannot open {}: {e}", path.display())))?;
    f.lock()
        .map_err(|e| KitError::Io(format!("cannot lock {}: {e}", path.display())))?;
    Ok(f)
}

/// Only letters and digits, lower case: what is left of a text whatever markup the board gave it.
fn bare(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// After an edit: does the page hold what was written? A page that lost it to a writer that read
/// the same version is a conflict (exit 3), not a success.
fn verify_kept(cx: &Cx, id: &str, written: &str) -> Result<()> {
    let page = cx.call_json(
        "docs_read",
        json!({fields::ACTION: "get", fields::PAGE_ID: id, "plain": true}),
    )?;
    let have = bare(page.get("markdown").and_then(Value::as_str).unwrap_or(""));
    let lines: Vec<String> = written
        .lines()
        .map(bare)
        .filter(|l| l.len() >= 4)
        .take(3)
        .collect();
    if !lines.is_empty() && lines.iter().all(|l| !have.contains(l.as_str())) {
        return Err(KitError::Conflict(format!(
            "the board accepted the edit, but page {id} no longer holds your text: another writer changed the page at the same moment and overwrote it, or the board stored the text in another form. Read the page (`kb doc {id}`) before repeating the edit: a repeat of an append adds the text twice"
        )));
    }
    Ok(())
}

/// The flags every docs write command takes.
const COMMON: &[&str] = &["project", "dry-run", "json", "full"];

/// `doc VERB ...` where VERB writes; the verbs of reading are in [`read`].
pub fn write(cx: &Cx, a: &Args, stdin: &mut dyn Read) -> Result<Outcome> {
    let verb = a.pos.get(1).map(String::as_str).unwrap_or("");
    let mut known: Vec<&str> = COMMON.to_vec();
    match verb {
        "new" => {
            known.extend(["parent", "template", "text", "file"]);
            check(a, &known)?;
            let p = cx.project(a.pos.get(2).map(String::as_str))?;
            let title = a.pos.get(3).ok_or_else(|| KitError::User("doc new needs a title: `kb doc new PROJECT \"title\" --file F`".into()))?;
            let mut m = Map::new();
            m.insert(fields::ACTION.into(), json!("create"));
            m.insert(fields::PROJECT_ID.into(), json!(p.id));
            m.insert(fields::TITLE.into(), json!(title));
            if let Some(t) = a.get("template") {
                m.insert("template".into(), json!(t));
            } else if a.has("text") || a.has("file") || a.pos.len() > 4 {
                m.insert("markdown".into(), json!(body(a, 4, "doc new", stdin)?));
            }
            if let Some(pa) = a.get("parent") {
                m.insert(fields::PARENT_ID.into(), json!(page_id(cx, a, Some(&pa.to_string()))?));
            }
            call(cx, m, a, "created")
        }
        "edit" => {
            known.extend(["section", "find", "block", "mode", "text", "file", "base", "note", "draft", "attrs"]);
            check(a, &known)?;
            let id = page_id(cx, a, a.pos.get(2))?;
            let targets = ["section", "find", "block"].iter().filter(|t| a.has(t)).count();
            if targets > 1 {
                return Err(KitError::User("name one target: --section TITLE, --find EXACT TEXT, or --block ID".into()));
            }
            let mode = a.get("mode");
            let modes: &[&str] = if a.has("block") { &["replace", "after", "delete", "attrs"] } else { &["replace", "append", "prepend", "before", "after"] };
            if let Some(md) = mode {
                if !modes.contains(&md) {
                    return Err(KitError::User(format!("--mode is one of: {}", modes.join(", "))));
                }
            }
            if targets == 0 && mode != Some("append") {
                return Err(KitError::User("doc edit needs a target (--section, --find or --block), or --mode append to add at the end of the page".into()));
            }
            let mut m = Map::new();
            m.insert(fields::ACTION.into(), json!("edit"));
            m.insert(fields::PAGE_ID.into(), json!(id));
            for (f, k) in [("section", "section"), ("find", "find"), ("block", "block_id")] {
                if let Some(v) = a.get(f) {
                    m.insert(k.into(), json!(v));
                }
            }
            if let Some(md) = mode {
                m.insert("mode".into(), json!(md));
            }
            if mode == Some("attrs") {
                // The attributes of a block are not Markdown: `--attrs '{"align":"center"}'`.
                let raw = a.get("attrs").ok_or_else(|| {
                    KitError::User("--mode attrs needs --attrs '{\"name\": \"value\"}' (the attributes by the names of their markers)".into())
                })?;
                let v: Value = serde_json::from_str(raw)
                    .ok()
                    .filter(Value::is_object)
                    .ok_or_else(|| KitError::User("--attrs must be a JSON object".into()))?;
                m.insert("attrs".into(), v);
            } else {
                if a.has("attrs") {
                    return Err(KitError::User("--attrs goes with --mode attrs".into()));
                }
                if mode != Some("delete") {
                    let text = body(a, 3, "doc edit", stdin)?;
                    if text.trim().is_empty() {
                        return Err(KitError::User(
                            "the new text is empty, so nothing was sent (use --mode delete to remove a block or section)".into(),
                        ));
                    }
                    m.insert("markdown".into(), json!(text));
                }
            }
            if let Some(b) = a.number("base")? {
                m.insert("base_version".into(), json!(b));
            }
            if let Some(n) = a.get("note") {
                m.insert("note".into(), json!(n));
            }
            if a.has("draft") {
                m.insert("publish".into(), json!(false));
            }
            let sent = m
                .get("markdown")
                .and_then(Value::as_str)
                .map(str::to_string);
            let _page_lock = if a.has("dry-run") { None } else { Some(lock_page(&id)?) };
            let out = call(cx, m, a, "edited")?;
            // Two writers that read the same version can overwrite each other even though the
            // board answers ok to both: look at the page once and say so if our text is gone.
            if let (Some(text), false, false) = (sent, a.has("dry-run"), a.has("draft")) {
                verify_kept(cx, &id, &text)?;
            }
            Ok(out)
        }
        "update" => {
            known.extend(["text", "file", "base", "note", cli::TITLE, "draft"]);
            check(a, &known)?;
            let id = page_id(cx, a, a.pos.get(2))?;
            let base = a.number("base")?.ok_or_else(|| {
                KitError::User("doc update replaces the whole page: give --base N, the version you read (`kb doc PAGE` prints it)".into())
            })?;
            let mut m = Map::new();
            m.insert(fields::ACTION.into(), json!("update"));
            m.insert(fields::PAGE_ID.into(), json!(id));
            let text = body(a, 3, "doc update", stdin)?;
            if text.trim().is_empty() {
                return Err(KitError::User(
                    "the new text is empty: doc update would publish an empty page. To remove the page use `kb doc rm PAGE --yes`".into(),
                ));
            }
            m.insert("markdown".into(), json!(text));
            m.insert("base_version".into(), json!(base));
            if let Some(n) = a.get("note") {
                m.insert("note".into(), json!(n));
            }
            if let Some(t) = a.get(cli::TITLE) {
                m.insert(fields::TITLE.into(), json!(t));
            }
            if a.has("draft") {
                m.insert("publish".into(), json!(false));
            }
            call(cx, m, a, "updated")
        }
        "move" => {
            known.extend(["parent", "after", "before"]);
            check(a, &known)?;
            let id = page_id(cx, a, a.pos.get(2))?;
            let mut m = Map::new();
            m.insert(fields::ACTION.into(), json!("move"));
            m.insert(fields::PAGE_ID.into(), json!(id));
            for (f, k) in [("parent", fields::PARENT_ID), ("after", "after_id"), ("before", "before_id")] {
                if let Some(v) = a.get(f) {
                    m.insert(k.into(), json!(page_id(cx, a, Some(&v.to_string()))?));
                }
            }
            call(cx, m, a, "moved")
        }
        "copy" => {
            known.extend([cli::TITLE, "children"]);
            check(a, &known)?;
            let id = page_id(cx, a, a.pos.get(2))?;
            let mut m = obj(&[(fields::ACTION, json!("duplicate")), (fields::PAGE_ID, json!(id))]);
            if let Some(t) = a.get(cli::TITLE) {
                m.insert(fields::TITLE.into(), json!(t));
            }
            if a.has("children") {
                m.insert("include_children".into(), json!(true));
            }
            call(cx, m, a, "copied")
        }
        "rm" | "restore" => {
            known.extend(["yes"]);
            check(a, &known)?;
            let id = page_id(cx, a, a.pos.get(2))?;
            if verb == "rm" && !a.has("yes") {
                return Err(KitError::User("deleting a page moves it to the recycle bin for 30 days: add --yes (`doc restore PAGE` brings it back)".into()));
            }
            call(cx, obj(&[(fields::ACTION, json!(if verb == "rm" { "delete" } else { "restore" })), (fields::PAGE_ID, json!(id))]), a, if verb == "rm" { "deleted" } else { "restored" })
        }
        "restore-version" => {
            check(a, &known)?;
            let id = page_id(cx, a, a.pos.get(2))?;
            let n: u64 = a.pos.get(3).and_then(|x| x.parse().ok()).ok_or_else(|| KitError::User("doc restore-version PAGE N".into()))?;
            call(cx, obj(&[(fields::ACTION, json!("restore_version")), (fields::PAGE_ID, json!(id)), ("version", json!(n))]), a, "restored")
        }
        "comment" => {
            known.extend(["quote", "text", "body", "file"]);
            check(a, &known)?;
            let id = page_id(cx, a, a.pos.get(2))?;
            let mut m = obj(&[(fields::ACTION, json!("comment")), (fields::PAGE_ID, json!(id)), ("body", json!(body(a, 3, "doc comment", stdin)?))]);
            if let Some(q) = a.get("quote") {
                m.insert("quote".into(), json!(q));
            }
            call(cx, m, a, "commented")
        }
        "reply" => {
            known.extend(["text", "body", "file", "as"]);
            check(a, &known)?;
            let t = a.pos.get(2).ok_or_else(|| KitError::User("doc reply THREAD TEXT".into()))?;
            let mut m = obj(&[(fields::ACTION, json!("reply")), ("thread_id", json!(t)), ("body", json!(body(a, 3, "doc reply", stdin)?))]);
            if a.has("as") {
                m.insert("author".into(), json!(super::Who::from(a)?.author));
            }
            call(cx, m, a, "replied")
        }
        "resolve" | "reopen" => {
            check(a, &known)?;
            let t = a.pos.get(2).ok_or_else(|| KitError::User(format!("doc {verb} THREAD")))?;
            call(cx, obj(&[(fields::ACTION, json!(verb)), ("thread_id", json!(t))]), a, verb)
        }
        "import" => {
            known.extend(["parent", "draft"]);
            check(a, &known)?;
            let p = cx.project(a.pos.get(2).map(String::as_str))?;
            let path = a.pos.get(3).ok_or_else(|| KitError::User("doc import PROJECT PATH (a .md file or a folder, read by the board)".into()))?;
            let abs = std::fs::canonicalize(path).map_err(|e| KitError::User(format!("cannot find {path}: {e}")))?;
            let mut m = obj(&[(fields::ACTION, json!("import")), (fields::PROJECT_ID, json!(p.id)), ("path", json!(abs.to_string_lossy()))]);
            if let Some(pa) = a.get("parent") {
                m.insert(fields::PARENT_ID.into(), json!(page_id(cx, a, Some(&pa.to_string()))?));
            }
            if a.has("draft") {
                m.insert("publish".into(), json!(false));
            }
            if a.has("dry-run") {
                return Ok(Outcome::text(format!("would call docs_write {}", Value::Object(m))));
            }
            let text = cx.call("docs_write", Value::Object(m))?;
            Ok(super::more::render(&text, a))
        }
        "versions" => {
            check(a, &["project", "limit"])?;
            let id = page_id(cx, a, a.pos.get(2))?;
            let v = cx.call_json("docs_read", json!({fields::ACTION: "versions", fields::PAGE_ID: id, "limit": a.number("limit")?.unwrap_or(10)}))?;
            let lines: Vec<String> = v
                .as_array()
                .map(|l| {
                    l.iter()
                        .map(|x| format!("v{} {} {}", x.get("version").and_then(Value::as_u64).unwrap_or(0), x.get("author").and_then(Value::as_str).unwrap_or(""), x.get("note").and_then(Value::as_str).unwrap_or("")))
                        .collect()
                })
                .unwrap_or_default();
            Ok(Outcome::lines(lines))
        }
        "" => Err(KitError::User("doc needs a page, or a verb: new, edit, update, move, copy, rm, restore, comment, reply, resolve, reopen, import, versions".into())),
        other => Err(KitError::User(format!("doc has no verb {other:?}: new, edit, update, move, copy, rm, restore, restore-version, comment, reply, resolve, reopen, import, versions"))),
    }
}

/// Builds a JSON object from key and value pairs.
fn obj(pairs: &[(&str, Value)]) -> Map<String, Value> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect()
}

/// `search WORDS [--project P] [--scope space|all|tickets] [--limit N]`
pub fn search(cx: &Cx, a: &Args) -> Result<Outcome> {
    check(a, &["project", "scope", "limit", "json"])?;
    let words: Vec<&str> = a.pos.iter().skip(1).map(String::as_str).collect();
    if words.is_empty() {
        return Err(KitError::User(
            "search needs words: `kb search \"login error\"`".into(),
        ));
    }
    let p = cx.project(a.get("project"))?;
    let mut m = obj(&[
        (fields::ACTION, json!("search")),
        (fields::PROJECT_ID, json!(p.id)),
        ("query", json!(words.join(" "))),
    ]);
    if let Some(s) = a.get("scope") {
        if !["space", "all", "tickets"].contains(&s) {
            return Err(KitError::User("--scope is space, all or tickets".into()));
        }
        m.insert("scope".into(), json!(s));
    }
    if let Some(l) = a.number("limit")? {
        m.insert("limit".into(), json!(l));
    }
    let v = cx.call_json("docs_read", Value::Object(m))?;
    if a.has("json") {
        return Ok(Outcome::text(
            serde_json::to_string(&super::render::compact(&v)).unwrap_or_default(),
        ));
    }
    let mut lines = Vec::new();
    for pg in v
        .get("pages")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let s = |k: &str| pg.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        lines.push(format!(
            "page {}  {}",
            s(fields::PAGE_ID),
            if s(fields::TITLE).is_empty() {
                s("path")
            } else {
                s(fields::TITLE)
            }
        ));
    }
    for t in v
        .get("tickets")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let s = |k: &str| t.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        lines.push(format!(
            "ticket {} {} {}",
            s("id"),
            s(fields::STATUS),
            cut(&s(fields::TITLE), 100)
        ));
    }
    if lines.is_empty() {
        lines.push("nothing found".into());
    }
    Ok(Outcome::lines(lines))
}
