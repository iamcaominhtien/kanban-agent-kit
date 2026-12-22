//! The rest of the board's tools as named commands, each a thin, checked wrapper over one tool
//! action: drawings (diagram, sketch, canvas), uploads and attachments, AI schedules, the
//! knowledge base, and the comment threads of a Docs page. One table says what each command
//! takes; nothing here decides anything the board decides.

use super::args::Args;
use super::cli;
use super::ctx::{key, Cx};
use super::fields;
use super::render::compact;
use super::{Outcome, Who};
use crate::error::{KitError, Result};
use serde_json::{json, Map, Value};

/// How a command argument's text is checked and sent to the board.
#[derive(Clone, Copy)]
enum K {
    /// Text, sent as it is written.
    Str,
    /// A whole number, checked before it is sent.
    Int,
    /// A file or folder: sent as an absolute path, because the board reads it itself.
    Abs,
    /// A file or folder the board will write: made absolute, need not exist yet.
    Out,
    /// A project prefix, name or id: sent as the project's UUID.
    Project,
    /// A ticket key.
    Key,
    /// A JSON object.
    Json,
}

/// One argument of a command: a word or a flag, and how its text is read.
struct P {
    /// The flag name (without `--`), or for a positional the word shown in the usage line.
    name: &'static str,
    /// The field name the board's tool expects for this value.
    param: &'static str,
    /// How the text is checked and turned into a value, see `K`.
    kind: K,
    /// Whether the command fails without it.
    required: bool,
}

/// Describes one argument for the table.
const fn p(name: &'static str, param: &'static str, kind: K, required: bool) -> P {
    P {
        name,
        param,
        kind,
        required,
    }
}

/// One command of the table: its words, the tool and action it calls, and its arguments.
struct C {
    /// One or two words: `diagram new`, `upload`.
    words: &'static str,
    /// The board's MCP tool the command calls, such as `docs_read`.
    tool: &'static str,
    /// The action sent to that tool, such as `diagrams`.
    action: &'static str,
    /// Positional arguments, in the order they are written.
    pos: &'static [P],
    /// Flags, written as `--name VALUE`.
    flags: &'static [P],
    /// Destructive: needs `--yes`.
    yes: bool,
    /// The author and role the tool wants (attachments post a comment).
    who: bool,
}

use K::*;

/// Every command of this module, with what each one takes.
const TABLE: &[C] = &[
    C {
        words: "diagrams",
        tool: "docs_read",
        action: "diagrams",
        pos: &[p("PROJECT", fields::PROJECT_ID, Project, false)],
        flags: &[],
        yes: false,
        who: false,
    },
    C {
        words: "diagram show",
        tool: "docs_read",
        action: "diagram",
        pos: &[p("ID", "diagram_id", Str, true)],
        flags: &[
            p("path", "path", Out, false),
            p("version", "version", Int, false),
        ],
        yes: false,
        who: false,
    },
    C {
        words: "diagram new",
        tool: "docs_write",
        action: "diagram_create",
        pos: &[
            p("PROJECT", fields::PROJECT_ID, Project, true),
            p("FILE.drawio", "path", Abs, true),
        ],
        // Each flag is `p(the word typed after --, the key the board takes, kind, required)`.
        flags: &[
            p(cli::TITLE, fields::TITLE, Str, true),
            p("summary", "summary", Str, false),
            p("svg", "svg_path", Abs, false),
        ],
        yes: false,
        who: false,
    },
    C {
        words: "diagram save",
        tool: "docs_write",
        action: "diagram_save",
        pos: &[
            p("ID", "diagram_id", Str, true),
            p("FILE.drawio", "path", Abs, true),
        ],
        flags: &[
            p("base", "base_version", Int, true),
            p("svg", "svg_path", Abs, false),
        ],
        yes: false,
        who: false,
    },
    C {
        words: "diagram rm",
        tool: "docs_write",
        action: "diagram_delete",
        pos: &[p("ID", "diagram_id", Str, true)],
        flags: &[],
        yes: true,
        who: false,
    },
    C {
        words: "diagram restore",
        tool: "docs_write",
        action: "diagram_restore",
        pos: &[p("ID", "diagram_id", Str, true)],
        flags: &[],
        yes: false,
        who: false,
    },
    C {
        words: "sketches",
        tool: "docs_read",
        action: "sketches",
        pos: &[p("PROJECT", fields::PROJECT_ID, Project, false)],
        flags: &[],
        yes: false,
        who: false,
    },
    C {
        words: "sketch show",
        tool: "docs_read",
        action: "sketch",
        pos: &[p("ID", "sketch_id", Str, true)],
        flags: &[p("path", "path", Out, true)],
        yes: false,
        who: false,
    },
    C {
        words: "sketch new",
        tool: "docs_write",
        action: "sketch_create",
        pos: &[p("FILE.png", "path", Abs, true)],
        flags: &[
            p(cli::TITLE, fields::TITLE, Str, true),
            p("owner-kind", "owner_kind", Str, true),
            p("owner", "owner_id", Str, true),
            p("source", "source_path", Abs, false),
        ],
        yes: false,
        who: false,
    },
    C {
        words: "sketch save",
        tool: "docs_write",
        action: "sketch_save",
        pos: &[p("ID", "sketch_id", Str, true)],
        flags: &[
            p("base", "base_version", Int, true),
            p("source", "source_path", Abs, false),
            p("png", "path", Abs, false),
        ],
        yes: false,
        who: false,
    },
    C {
        words: "canvases",
        tool: "docs_read",
        action: "canvases",
        pos: &[p("PROJECT", fields::PROJECT_ID, Project, false)],
        flags: &[],
        yes: false,
        who: false,
    },
    C {
        words: "canvas show",
        tool: "docs_read",
        action: "canvas",
        pos: &[p("ID", "canvas_id", Str, true)],
        flags: &[
            p("frame", "board_id", Str, false),
            p("path", "path", Out, false),
        ],
        yes: false,
        who: false,
    },
    C {
        words: "canvas design-system",
        tool: "docs_read",
        action: "canvas_design_system",
        pos: &[p("ID", "canvas_id", Str, true)],
        flags: &[p("section", "section", Str, false)],
        yes: false,
        who: false,
    },
    C {
        words: "canvas design-system-set",
        tool: "docs_write",
        action: "canvas_design_system",
        pos: &[
            p("ID", "canvas_id", Str, true),
            p("JSON", "data", Json, true),
        ],
        flags: &[],
        yes: false,
        who: false,
    },
    C {
        words: "canvas new",
        tool: "docs_write",
        action: "canvas_create",
        pos: &[p("FOLDER", "path", Abs, true)],
        flags: &[
            p("owner-kind", "owner_kind", Str, true),
            p("owner", "owner_id", Str, true),
            p("canvas", "canvas_id", Str, false),
        ],
        yes: false,
        who: false,
    },
    C {
        words: "canvas update",
        tool: "docs_write",
        action: "canvas_update",
        pos: &[p("ID", "canvas_id", Str, true)],
        flags: &[
            p("frame", "board_id", Str, true),
            p("path", "path", Abs, false),
            p("note", "note", Str, false),
        ],
        yes: false,
        who: false,
    },
    C {
        words: "canvas comment",
        tool: "docs_write",
        action: "canvas_comment",
        pos: &[
            p("ID", "canvas_id", Str, true),
            p("TEXT", "body", Str, true),
        ],
        flags: &[
            p("thread", "thread_id", Str, false),
            p("frame", "board_id", Str, false),
            p("at", "at", Str, false),
            p("as", "author", Str, false),
        ],
        yes: false,
        who: false,
    },
    C {
        words: "canvas rm",
        tool: "docs_write",
        action: "canvas_delete",
        pos: &[p("ID", "canvas_id", Str, true)],
        flags: &[],
        yes: true,
        who: false,
    },
    C {
        words: "canvas restore",
        tool: "docs_write",
        action: "canvas_restore",
        pos: &[p("ID", "canvas_id", Str, true)],
        flags: &[],
        yes: false,
        who: false,
    },
    C {
        words: "upload",
        tool: "docs_write",
        action: "upload",
        pos: &[p("FILE", "path", Abs, true)],
        flags: &[
            p("page", fields::PAGE_ID, Str, false),
            p("ticket", fields::TICKET_ID, Key, false),
            p("alt", "alt", Str, false),
            p("body", "body", Str, false),
            p("section", "section", Str, false),
            p("find", "find", Str, false),
            p("block", "block_id", Str, false),
            p("as", "author", Str, false),
        ],
        yes: false,
        who: false,
    },
    C {
        words: "attach",
        tool: "ticket_items",
        action: "add",
        pos: &[
            p("KEY", fields::TICKET_ID, Key, true),
            p("FILE", "path", Abs, true),
        ],
        flags: &[],
        yes: false,
        who: true,
    },
    C {
        words: "schedule list",
        tool: "ai_schedules",
        action: "list",
        pos: &[p("PROJECT", fields::PROJECT_ID, Project, false)],
        flags: &[p("ticket", fields::TICKET_ID, Key, false)],
        yes: false,
        who: false,
    },
    C {
        words: "schedule get",
        tool: "ai_schedules",
        action: "get",
        pos: &[p("ID", "schedule_id", Str, true)],
        flags: &[],
        yes: false,
        who: false,
    },
    C {
        words: "schedule new",
        tool: "ai_schedules",
        action: "create",
        pos: &[p("KEY", fields::TICKET_ID, Key, true)],
        flags: &[
            p("fields", "fields", Json, true),
            p("project", fields::PROJECT_ID, Project, false),
        ],
        yes: false,
        who: false,
    },
    C {
        words: "schedule edit",
        tool: "ai_schedules",
        action: "update",
        pos: &[p("ID", "schedule_id", Str, true)],
        flags: &[p("fields", "fields", Json, true)],
        yes: false,
        who: false,
    },
    C {
        words: "schedule preview",
        tool: "ai_schedules",
        action: "preview",
        pos: &[],
        flags: &[
            p("fields", "fields", Json, true),
            p("ticket", fields::TICKET_ID, Key, false),
            p("project", fields::PROJECT_ID, Project, false),
        ],
        yes: false,
        who: false,
    },
    C {
        words: "schedule pause",
        tool: "ai_schedules",
        action: "pause",
        pos: &[p("ID", "schedule_id", Str, true)],
        flags: &[],
        yes: false,
        who: false,
    },
    C {
        words: "schedule resume",
        tool: "ai_schedules",
        action: "resume",
        pos: &[p("ID", "schedule_id", Str, true)],
        flags: &[],
        yes: false,
        who: false,
    },
    C {
        words: "schedule rm",
        tool: "ai_schedules",
        action: "delete",
        pos: &[p("ID", "schedule_id", Str, true)],
        flags: &[],
        yes: true,
        who: false,
    },
    C {
        words: "schedule run",
        tool: "ai_schedules",
        action: "run_now",
        pos: &[p("ID", "schedule_id", Str, true)],
        flags: &[],
        yes: true,
        who: false,
    },
    C {
        words: "knowledge index",
        tool: "knowledge",
        action: "index",
        pos: &[],
        flags: &[p("project", fields::PROJECT_ID, Project, false)],
        yes: false,
        who: false,
    },
    C {
        words: "knowledge search",
        tool: "knowledge",
        action: "search",
        pos: &[p("WORDS", "query", Str, true)],
        flags: &[p("project", fields::PROJECT_ID, Project, false)],
        yes: false,
        who: false,
    },
    C {
        words: "knowledge read",
        tool: "knowledge",
        action: "read",
        pos: &[p("DOC", "doc_id", Str, true)],
        flags: &[
            p("start", "start", Int, false),
            p("project", fields::PROJECT_ID, Project, false),
        ],
        yes: false,
        who: false,
    },
    C {
        words: "knowledge memory",
        tool: "knowledge",
        action: "memory",
        pos: &[],
        flags: &[
            p("project", fields::PROJECT_ID, Project, false),
            p("scope", "scope", Str, false),
            p("ticket", fields::TICKET_ID, Key, false),
        ],
        yes: false,
        who: false,
    },
    C {
        words: "knowledge remember",
        tool: "knowledge",
        action: "remember",
        pos: &[p("TEXT", "text", Str, true)],
        flags: &[
            p("project", fields::PROJECT_ID, Project, false),
            p("scope", "scope", Str, false),
            p("kind", "kind", Str, false),
            p("note", "note_id", Str, false),
            p("ticket", fields::TICKET_ID, Key, false),
        ],
        yes: false,
        who: false,
    },
    C {
        words: "knowledge forget",
        tool: "knowledge",
        action: "forget",
        pos: &[p("NOTE", "note_id", Str, true)],
        flags: &[p("project", fields::PROJECT_ID, Project, false)],
        yes: true,
        who: false,
    },
    C {
        words: "doc comments",
        tool: "docs_read",
        action: "comments",
        pos: &[p("PAGE", fields::PAGE_ID, Str, true)],
        flags: &[p("state", "state", Str, false)],
        yes: false,
        who: false,
    },
    C {
        words: "doc comment-edit",
        tool: "docs_write",
        action: "edit_comment",
        pos: &[
            p("COMMENT", "comment_id", Str, true),
            p("TEXT", "body", Str, true),
        ],
        flags: &[],
        yes: false,
        who: false,
    },
    C {
        words: "doc comment-rm",
        tool: "docs_write",
        action: "delete_comment",
        pos: &[p("COMMENT", "comment_id", Str, true)],
        flags: &[],
        yes: true,
        who: false,
    },
];

/// The table row for these words (`diagram new ...`, `upload ...`), if there is one.
fn find(a: &Args) -> Option<(&'static C, usize)> {
    let w0 = a.pos.first()?.as_str();
    let w1 = a.pos.get(1).map(String::as_str).unwrap_or("");
    TABLE
        .iter()
        .find(|c| c.words == format!("{w0} {w1}"))
        .map(|c| (c, 2))
        .or_else(|| TABLE.iter().find(|c| c.words == w0).map(|c| (c, 1)))
}

/// The first word of every command of this module.
pub fn first_words() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = TABLE
        .iter()
        .map(|c| c.words.split(' ').next().unwrap_or(""))
        .collect();
    v.sort();
    v.dedup();
    v
}

/// The verbs of a group (`knowledge`: index, search, ...), for an error about a wrong one.
pub fn verbs_of(word: &str) -> Vec<&'static str> {
    TABLE
        .iter()
        .filter_map(|c| c.words.split_once(' '))
        .filter(|(w, _)| *w == word)
        .map(|(_, v)| v)
        .collect()
}

/// Is `a` one of the commands of this module?
pub fn handles(a: &Args) -> bool {
    find(a).is_some()
}

/// The usage line of a command, shown in error messages.
fn usage(c: &C) -> String {
    let mut s = format!("kb {}", c.words);
    for x in c.pos {
        s.push_str(&format!(" {}", x.name));
    }
    for x in c.flags {
        if x.required {
            s.push_str(&format!(" --{} X", x.name));
        }
    }
    s
}

/// A text or JSON argument written as `-` is read from standard input (once).
fn dash(x: &P, raw: &str, used: &mut bool, stdin: &mut dyn std::io::Read) -> Result<String> {
    if raw != "-" || !matches!(x.kind, Str | Json) {
        return Ok(raw.to_string());
    }
    if *used {
        return Err(KitError::User(
            "standard input can be used for one text only".into(),
        ));
    }
    *used = true;
    Ok(super::meta::read_all(stdin)?
        .trim_end_matches('\n')
        .to_string())
}

/// `~` and `~/x` are the home folder, as a shell would have made them (a quoted `~` is not).
pub(crate) fn home_expand(raw: &str) -> String {
    let home = crate::paths::home_dir().map(|h| h.to_string_lossy().into_owned());
    match (raw, home) {
        ("~", Some(h)) => h,
        (r, Some(h)) if r.starts_with("~/") => format!("{h}{}", &r[1..]),
        _ => raw.to_string(),
    }
}

/// Turns the text of one argument into the JSON value the board expects.
fn value(cx: &Cx, x: &P, raw: &str, is_flag: bool) -> Result<Value> {
    let label = || {
        if is_flag {
            format!("--{}", x.name)
        } else {
            x.name.to_string()
        }
    };
    Ok(match x.kind {
        Str => json!(raw),
        Int => json!(raw.parse::<u64>().map_err(|_| {
            KitError::User(format!("{} is a whole number, got {raw:?}", label()))
        })?),
        Abs => {
            let raw = &home_expand(raw);
            let p = std::fs::canonicalize(raw).map_err(|e| {
                KitError::User(format!(
                    "cannot find {raw}: {e} (the board reads the file itself, so it must exist here)"
                ))
            })?;
            json!(p.to_string_lossy())
        }
        Out => {
            let raw = &home_expand(raw);
            let p = std::path::Path::new(raw);
            let abs = if p.is_absolute() {
                p.to_path_buf()
            } else {
                std::env::current_dir()
                    .map_err(|e| KitError::Io(e.to_string()))?
                    .join(p)
            };
            json!(abs.to_string_lossy())
        }
        Project => json!(cx.project(Some(raw))?.id),
        Key => json!(key(Some(&raw.to_string()))?),
        Json => {
            let v: Value = serde_json::from_str(raw)
                .map_err(|e| KitError::User(format!("{} must be a JSON object ({e})", label())))?;
            if !v.is_object() {
                return Err(KitError::User(format!("{} must be a JSON object", label())));
            }
            v
        }
    })
}

/// Runs one command of this module and returns its outcome.
pub fn run(cx: &Cx, a: &Args, stdin: &mut dyn std::io::Read) -> Result<Outcome> {
    let (c, skip) = find(a).ok_or_else(|| KitError::User("unknown command".into()))?;
    let mut known: Vec<&str> = c.flags.iter().map(|f| f.name).collect();
    known.extend(["dry-run", "json", "full", "project"]);
    if c.who {
        known.extend(["as"]);
    }
    if c.flags.iter().any(|f| matches!(f.kind, Out)) {
        known.push("force");
    }
    if c.pos.iter().any(|x| matches!(x.name, "TEXT" | "JSON")) {
        known.push("file");
    }
    if c.yes {
        known.push("yes");
    }
    if c.words == "canvases" {
        known.push("all");
    }
    if c.who {
        known.push("no-post");
    }
    if let Some(f) = a.unknown(&known) {
        return Err(KitError::User(format!(
            "unknown flag --{f}; usage: {}",
            usage(c)
        )));
    }
    let given = a.pos.len().saturating_sub(skip);
    if given > c.pos.len() {
        return Err(KitError::User(format!(
            "too many words; usage: {} (put text with spaces in quotes)",
            usage(c)
        )));
    }
    if c.words == "canvases" && a.has("all") && (a.pos.get(skip).is_some() || a.has("project")) {
        return Err(KitError::User(
            "canvases --all lists every project: leave PROJECT and --project out".into(),
        ));
    }
    let mut m = Map::new();
    let mut stdin_used = false;
    if c.tool == "ticket_items" {
        m.insert("item".into(), json!("attachment"));
    }
    m.insert(fields::ACTION.into(), json!(c.action));
    for (i, x) in c.pos.iter().enumerate() {
        match a.pos.get(skip + i) {
            Some(_) if matches!(x.name, "TEXT" | "JSON") && a.has("file") => {
                return Err(KitError::User(format!(
                    "give {} or --file F, not both",
                    x.name
                )));
            }
            Some(raw) => {
                let raw = dash(x, raw, &mut stdin_used, stdin)?;
                m.insert(x.param.into(), value(cx, x, &raw, false)?);
            }
            None if matches!(x.name, "TEXT" | "JSON") && a.has("file") => {
                let f = a.get("file").unwrap_or("");
                let t = std::fs::read_to_string(f)
                    .map_err(|e| KitError::User(format!("cannot read {f}: {e}")))?;
                m.insert(
                    x.param.into(),
                    value(cx, x, t.trim_end_matches('\n'), false)?,
                );
            }
            None if x.required && !(matches!(x.kind, Project) && a.has("project")) => {
                return Err(KitError::User(format!(
                    "{} is missing; usage: {}",
                    x.name,
                    usage(c)
                )));
            }
            None => {}
        }
    }
    for x in c.flags {
        match a.get(x.name) {
            Some(raw) => {
                let raw = dash(x, raw, &mut stdin_used, stdin)?;
                m.insert(x.param.into(), value(cx, x, &raw, true)?);
            }
            None if x.required => {
                return Err(KitError::User(format!(
                    "--{} is missing; usage: {}",
                    x.name,
                    usage(c)
                )));
            }
            None => {}
        }
    }
    for x in c.flags {
        if matches!(x.kind, Out) && !a.has("force") {
            if let Some(Value::String(p)) = m.get(x.param) {
                if std::path::Path::new(p).exists() {
                    return Err(KitError::User(format!(
                        "{p} exists: the board would overwrite it; add --force, or give another --{}",
                        x.name
                    )));
                }
            }
        }
    }
    if c.words == "canvas design-system" {
        if let Some(sec) = m.get("section").and_then(Value::as_str).map(str::to_string) {
            let norm = sec.trim().to_ascii_lowercase();
            if !matches!(norm.as_str(), "all" | "tokens" | "components" | "catalog") {
                return Err(KitError::User(format!(
                    "--section must be one of: all, tokens, components, catalog (got {sec:?})"
                )));
            }
            m.insert("section".into(), json!(norm));
        }
    }
    if c.words == "canvas new" {
        if let Some(Value::String(p)) = m.get("path") {
            check_canvas_folder(std::path::Path::new(p))?;
        }
    }
    // A project word: `--project` also works where it is a positional; with neither, the only
    // project (or KB_PROJECT) is used, and several projects give the usual "which one" error.
    let has_project_param = c
        .pos
        .iter()
        .chain(c.flags.iter())
        .any(|x| matches!(x.kind, Project));
    let uses_project = c.pos.iter().any(|x| matches!(x.kind, Project))
        || c.tool == "knowledge"
        || c.words == "schedule list"
        || c.words == "schedule new";
    let skip_all_canvases = c.words == "canvases" && a.has("all");
    if !skip_all_canvases
        && !m.contains_key(fields::PROJECT_ID)
        && has_project_param
        && uses_project
    {
        m.insert(
            fields::PROJECT_ID.into(),
            json!(cx.project(a.get("project"))?.id),
        );
    }
    if c.who {
        let w = Who::from(a)?;
        m.insert("author".into(), json!(w.author));
        if a.has("no-post") {
            m.insert("post".into(), json!(false));
        }
        m.insert("response".into(), json!("id"));
    }
    if c.yes && !a.has("yes") {
        return Err(KitError::User(format!(
            "{} deletes something: add --yes ({})",
            c.words,
            usage(c)
        )));
    }
    if a.has("dry-run") {
        return Ok(Outcome::text(format!(
            "would call {} {}",
            c.tool,
            Value::Object(m)
        )));
    }
    let text = cx.call(c.tool, Value::Object(m))?;
    Ok(render(&text, a))
}

/// One line for the answer; a `markdown` line the board returns is printed on its own line, so it
/// can be pasted into a page as it is.
pub(super) fn render(text: &str, a: &Args) -> Outcome {
    let Ok(v) = serde_json::from_str::<Value>(text) else {
        return Outcome::text(text.trim().to_string());
    };
    if a.has("full") {
        return Outcome::text(serde_json::to_string(&v).unwrap_or_default());
    }
    let mut lines = Vec::new();
    // --json keeps one line of JSON; else the `watch` field becomes a line that says what to run
    let listen = (!a.has("json"))
        .then(|| super::stream::watch_line(&v, a))
        .flatten();
    let mut v = compact(&v);
    if let Some(o) = v.as_object_mut() {
        if listen.is_some() {
            o.remove("watch");
        }
        if let Some(Value::String(md)) = o.remove("markdown") {
            lines.push(format!(
                "ok {}",
                serde_json::to_string(&Value::Object(o.clone())).unwrap_or_default()
            ));
            lines.push(md);
            lines.extend(listen);
            return Outcome::lines(lines);
        }
    }
    lines.push(serde_json::to_string(&v).unwrap_or_default());
    lines.extend(listen);
    Outcome::lines(lines)
}

/// A canvas folder is one frame (an `index.html` in it) or a folder of frame folders, each with its
/// own `index.html`; the board drops a frame without one without saying so.
fn check_canvas_folder(dir: &std::path::Path) -> Result<()> {
    if dir.join("index.html").is_file() {
        return Ok(());
    }
    let mut frames: Vec<std::path::PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| KitError::User(format!("cannot read {}: {e}", dir.display())))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.is_dir()
                && !p
                    .file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with('.'))
        })
        .collect();
    frames.sort();
    if frames.is_empty() {
        return Err(KitError::User(format!(
            "{} has no index.html and no frame folders: a canvas frame is a folder with an index.html",
            dir.display()
        )));
    }
    let missing: Vec<String> = frames
        .iter()
        .filter(|f| !f.join("index.html").is_file())
        .map(|f| {
            format!(
                "{}/index.html",
                f.file_name().unwrap_or_default().to_string_lossy()
            )
        })
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(KitError::User(format!(
            "nothing was created: {} missing in {} (the board would drop those frames without saying so)",
            missing.join(", "),
            dir.display()
        )))
    }
}
