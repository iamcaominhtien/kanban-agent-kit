//! The lists inside a ticket: comments, work log, criteria, sub-tasks, test cases.
//!
//! One grammar: `NOUN KEY add TEXT..`, `NOUN KEY N done|open`, `NOUN KEY N rm [--is TEXT]`,
//! `NOUN KEY N edit TEXT`. `N` is the number `show` prints. Test cases are addressed by their code
//! (`TC-5`). The board has no edit for criteria and sub-tasks, and no repeat check for anything.

use super::args::Args;
use super::cli;
use super::ctx::{key, norm, one_text, texts, Cx};
use super::fields;
use super::words::{RunResult, Word};
use super::{Outcome, Who};
use crate::error::{KitError, Result};
use serde_json::{json, Map, Value};
use std::io::Read;

/// A kind of ticket item: comment, work log, criterion, sub-task or test case.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Noun {
    /// A comment on the ticket.
    Comment,
    /// A work log entry.
    Log,
    /// An acceptance criterion.
    Ac,
    /// A sub-task.
    Task,
    /// A test case.
    Test,
}

impl Noun {
    /// The noun a command word names, such as `log` or `ac`; None when unknown.
    pub fn from_word(w: &str) -> Option<Noun> {
        Some(match w {
            "comment" => Noun::Comment,
            "log" => Noun::Log,
            "ac" => Noun::Ac,
            "task" => Noun::Task,
            "test" => Noun::Test,
            _ => return None,
        })
    }
    /// The item type name the board uses for this noun.
    fn item(self) -> &'static str {
        match self {
            Noun::Comment => "comment",
            Noun::Log => "work_log",
            Noun::Ac => "criterion",
            Noun::Task => "sub_task",
            Noun::Test => "test_case",
        }
    }
    /// The field of a ticket that holds this noun's list.
    fn list_key(self) -> &'static str {
        match self {
            Noun::Comment => "comments",
            Noun::Log => "work_log",
            Noun::Ac => "acceptance_criteria",
            Noun::Task => "sub_tasks",
            Noun::Test => "test_cases",
        }
    }
    /// The field of an item that holds its text.
    fn text_key(self) -> &'static str {
        match self {
            Noun::Log => "note",
            Noun::Test => fields::TITLE,
            _ => "text",
        }
    }
    /// The command word for this noun, as the user types it.
    fn word(self) -> &'static str {
        match self {
            Noun::Comment => "comment",
            Noun::Log => "log",
            Noun::Ac => "ac",
            Noun::Task => "task",
            Noun::Test => "test",
        }
    }
}

/// The kinds a work log entry may have, as `--kind` accepts them.
pub const LOG_KINDS: [&str; 5] = [
    "investigation",
    "fix_attempt",
    "root_cause",
    "blocked",
    "resolved",
];
/// The roles --role accepts for a work log entry; a comment's --role is passed on unchecked.
pub const ROLES: [&str; 6] = ["PM", "Developer", "BA", "Tester", "Designer", "Other"];

/// The values the item commands accept as flags.
const FLAGS: &[&str] = &[
    "as",
    "role",
    "kind",
    "pin",
    "is",
    "file",
    "json",
    "full",
    "yes",
    "again",
    "dry-run",
    "proof",
    "steps",
    "expected",
    cli::STATUS,
    "notes",
    cli::TITLE,
    "attach",
    "data-file",
    "expected-file",
];

/// Where the items of a ticket are, as the board gives them.
pub fn items_of(cx: &Cx, key: &str, noun: Noun) -> Result<Vec<Value>> {
    let v = cx.call_json(
        "get_ticket",
        json!({fields::TICKET_ID: key, "fields": [noun.list_key()]}),
    )?;
    Ok(v.get(noun.list_key())
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default())
}

/// The text of an item: note for a log entry, title for a test case, text otherwise; empty if absent.
fn text_of(noun: Noun, it: &Value) -> String {
    it.get(noun.text_key())
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// One line of text, cut to 60 characters with ... when it is longer.
fn short(s: &str) -> String {
    let one: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > 60 {
        format!("{}...", one.chars().take(60).collect::<String>())
    } else {
        one
    }
}

/// Take item `n` (1-based) of a ticket's list, checking `--is` against its text from the same read.
fn pick(cx: &Cx, key: &str, noun: Noun, n: usize, a: &Args) -> Result<Value> {
    let list = items_of(cx, key, noun)?;
    let it = list.get(n.wrapping_sub(1)).cloned().ok_or_else(|| {
        KitError::User(format!(
            "{key} has {} {}, there is no number {n}: `kb show {key}` prints the numbers",
            list.len(),
            noun.word()
        ))
    })?;
    if let Some(want) = a.get("is") {
        let have = text_of(noun, &it);
        if !norm(&have).starts_with(&norm(want)) {
            return Err(KitError::Conflict(format!(
                "{} {n} of {key} is now \"{}\", not \"{want}\": the list changed, run `kb show {key}` again",
                noun.word(),
                short(&have)
            )));
        }
    }
    Ok(it)
}

/// The id of an item in the board's answer; an error when the answer has none.
fn id_of(it: &Value) -> Result<String> {
    it.get("id")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| KitError::Io("the board gave an item without an id".into()))
}

/// The first `ok ...` line of a write, as the kit's one-line answer, and the value a batch line keeps.
fn value_of(line: &str) -> Option<String> {
    let t: Vec<&str> = line.split_whitespace().collect();
    if t.first() != Some(&"ok") {
        return None;
    }
    t.iter()
        .find(|w| w.starts_with("TC-"))
        .or_else(|| t.get(4))
        .or_else(|| t.get(1))
        .map(|s| s.to_string())
}

/// Run the answer of a write: one line, or the rows of an `items` answer.
fn written(text: &str) -> Outcome {
    let line = text.trim().to_string();
    Outcome {
        value: value_of(&line),
        lines: vec![line],
        failed: None,
    }
}

/// The rows of an `items` answer: every row on its own line, failures named, exit 3 when any.
fn rows(text: &str) -> Result<Outcome> {
    let v: Value = serde_json::from_str(text.trim()).map_err(|_| {
        KitError::Io(format!(
            "the board's answer was not JSON: {}",
            super::render::cut(text, 120)
        ))
    })?;
    let mut lines = Vec::new();
    let mut first: Option<String> = None;
    for r in v
        .get("results")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let i = r.get("index").and_then(Value::as_u64).unwrap_or(0) + 1;
        if r.get("ok").and_then(Value::as_bool).unwrap_or(false) {
            let t = r
                .get("result")
                .and_then(Value::as_str)
                .unwrap_or("ok")
                .to_string();
            if first.is_none() {
                first = value_of(&t);
            }
            lines.push(t);
        } else {
            lines.push(format!(
                "FAILED item {i}: {}",
                r.get("error").and_then(Value::as_str).unwrap_or("?")
            ));
        }
    }
    let failed = v.get("failed").and_then(Value::as_u64).unwrap_or(0);
    let done = v.get("done").and_then(Value::as_u64).unwrap_or(0);
    Ok(Outcome {
        lines,
        value: first,
        failed: (failed > 0).then(|| {
            (
                3,
                format!(
                    "{failed} of {} items failed; the others were written",
                    failed + done
                ),
            )
        }),
    })
}

/// Author, role, kind and pin fields of an add call for this noun; errors on a bad --role or --kind.
fn author_args(noun: Noun, a: &Args, who: &Who) -> Result<Map<String, Value>> {
    let mut m = Map::new();
    match noun {
        Noun::Comment => {
            m.insert("author".into(), json!(who.author));
            if let Some(r) = a.get("role") {
                m.insert("role".into(), json!(r));
            }
        }
        Noun::Log => {
            m.insert("author".into(), json!(who.author));
            let role = a.get("role").unwrap_or("Developer");
            if !ROLES.contains(&role) {
                return Err(KitError::User(format!(
                    "--role for a work log is one of: {} (case matters)",
                    ROLES.join(", ")
                )));
            }
            m.insert("role".into(), json!(role));
            if let Some(k) = a.get("kind") {
                if !LOG_KINDS.contains(&k) {
                    return Err(KitError::User(format!(
                        "--kind is one of: {}",
                        LOG_KINDS.join(", ")
                    )));
                }
                m.insert("log_kind".into(), json!(k));
            }
            if a.has("pin") {
                m.insert("pinned".into(), json!(true));
            }
        }
        _ => {}
    }
    if a.has("role") && !matches!(noun, Noun::Log | Noun::Test | Noun::Comment) {
        return Err(KitError::User(format!(
            "--role does not apply to a {} (it is for a work log, a comment and `test TC-n run`); leave it out",
            noun.word()
        )));
    }
    Ok(m)
}

/// Refuse a flag this command does not know, naming the ones it takes.
fn require_known(a: &Args) -> Result<()> {
    if let Some(f) = a.unknown(FLAGS) {
        return Err(KitError::User(format!(
            "unknown flag --{f} for this command (flags: {})",
            FLAGS.join(", ")
        )));
    }
    Ok(())
}

/// `NOUN KEY VERB ...` and the old forms.
pub fn run(cx: &Cx, noun: Noun, a: &Args, stdin: &mut dyn Read) -> Result<Outcome> {
    require_known(a)?;
    let who = Who::from(a)?;
    let k = key(a.pos.get(1))?;
    let verb_pos = 2;
    let third = a.pos.get(verb_pos).map(String::as_str);
    // The id that `add` printed works where N does.
    let id_verb = a.pos.get(3).map(String::as_str);
    if let (Some(w), Some(verb)) = (third, id_verb) {
        let uuidish = w.len() == 36
            && w.chars().filter(|c| *c == '-').count() == 4
            && w.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
        if uuidish && matches!(verb, "done" | "open" | "rm" | "edit") && noun != Noun::Test {
            let list = items_of(cx, &k, noun)?;
            let n = list
                .iter()
                .position(|it| it.get("id").and_then(Value::as_str) == Some(w))
                .ok_or_else(|| {
                    KitError::User(format!(
                        "{k} has no {} with id {w}: `kb show {k}` prints the numbers",
                        noun.word()
                    ))
                })?;
            return numbered(cx, noun, &k, n + 1, verb, a, &who, stdin);
        }
    }
    // `N done|open|rm|edit` or `add` or (old form) the text itself.
    if let Some(n) = third.and_then(|w| w.parse::<usize>().ok()) {
        let verb = a.pos.get(3).map(String::as_str).unwrap_or("");
        return numbered(cx, noun, &k, n, verb, a, &who, stdin);
    }
    if noun == Noun::Test {
        if let Some(code) = third.filter(|w| w.to_ascii_uppercase().starts_with("TC-")) {
            let verb = a.pos.get(3).map(String::as_str).unwrap_or("");
            return test_code(cx, &k, &code.to_ascii_uppercase(), verb, a, &who, stdin);
        }
    }
    match third {
        Some("add") => add(cx, noun, &k, a, &who, 3, stdin),
        Some(w) if matches!(w, "edit" | "rm" | "done" | "open" | "run") => {
            Err(KitError::User(format!(
            "{} {w} needs the item's number: `kb {} {k} N {w}` (`kb show {k}` prints the numbers)",
            noun.word(),
            noun.word()
        )))
        }
        Some(_) => {
            // `log KEY "text"`, the old form. A mistyped number or verb is not a text to add.
            let words: Vec<&str> = a.pos.iter().skip(2).map(String::as_str).collect();
            let verbs = ["add", "edit", "rm", "done", "open", "run"];
            let numberish = |w: &str| {
                let t = w.strip_prefix('-').unwrap_or(w);
                !t.is_empty() && t.chars().all(|c| c.is_ascii_digit())
            };
            let uuidish = |w: &str| {
                w.len() == 36
                    && w.chars().filter(|c| *c == '-').count() == 4
                    && w.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
            };
            if words.first().is_some_and(|w| numberish(w) || uuidish(w))
                || words.len() > 1
                || words.iter().any(|w| verbs.contains(w))
            {
                return Err(KitError::User(format!(
                    "{} {k} {}: that looks like a mistyped command, not a text (several texts, a number or an id need their verb). The forms are `kb {} {k} add TEXT` and `kb {} {k} N done|open|rm|edit` (N is the number `kb show {k}` prints); put a text that really contains these words in quotes",
                    noun.word(),
                    words.join(" "),
                    noun.word(),
                    noun.word()
                )));
            }
            add(cx, noun, &k, a, &who, 2, stdin)
        }
        None => Err(KitError::User(format!(
            "{} {k} needs a verb: add TEXT | N done|open|rm|edit{}",
            noun.word(),
            if noun == Noun::Test {
                " | TC-n run pass|fail"
            } else {
                ""
            }
        ))),
    }
}

/// The request body every item call starts from: ticket, item type, action, response=id.
fn base(noun: Noun, k: &str, action: &str) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert(fields::TICKET_ID.into(), json!(k));
    m.insert("item".into(), json!(noun.item()));
    m.insert(fields::ACTION.into(), json!(action));
    m.insert("response".into(), json!("id"));
    m
}

/// Add the given texts as new items; criteria, sub-tasks and tests skip repeats.
fn add(
    cx: &Cx,
    noun: Noun,
    k: &str,
    a: &Args,
    who: &Who,
    from: usize,
    stdin: &mut dyn Read,
) -> Result<Outcome> {
    let mut ts = texts(a, from, stdin)?;
    if ts.is_empty() || ts.iter().any(|t| t.trim().is_empty()) {
        return Err(KitError::User(format!(
            "{} add needs a text (or --file F, or - for standard input)",
            noun.word()
        )));
    }
    if matches!(noun, Noun::Comment | Noun::Log) && ts.len() > 1 {
        return Err(KitError::User(format!(
            "{} add takes one text: put it in quotes, or use --file F (a repeated {} is never merged)",
            noun.word(),
            noun.word()
        )));
    }
    let extra = author_args(noun, a, who)?;
    // A criterion, sub-task or test title that is already there is not added twice.
    let mut skipped = Vec::new();
    if matches!(noun, Noun::Ac | Noun::Task | Noun::Test) && !a.has("again") {
        let mut seen: Vec<String> = Vec::new();
        ts.retain(|t| {
            let n = norm(t);
            if seen.contains(&n) {
                skipped.push(format!(
                    "same text twice in this call: {} \"{}\" added once (add --again to add both)",
                    noun.word(),
                    short(t)
                ));
                false
            } else {
                seen.push(n);
                true
            }
        });
        // A dry run does not read the board (the ticket may be a placeholder of a batch).
        let have: Vec<String> = if a.has("dry-run") {
            Vec::new()
        } else {
            items_of(cx, k, noun)?
                .iter()
                .map(|i| norm(&text_of(noun, i)))
                .collect()
        };
        ts.retain(|t| {
            if have.contains(&norm(t)) {
                skipped.push(format!(
                    "already there: {} \"{}\" (add --again to add it anyway)",
                    noun.word(),
                    short(t)
                ));
                false
            } else {
                true
            }
        });
    }
    if ts.is_empty() {
        return Ok(Outcome {
            lines: skipped,
            value: None,
            failed: None,
        });
    }
    let mut lines = skipped;
    let mut value = None;
    let mut failed = None;
    for chunk in ts.chunks(25) {
        let mut m = base(noun, k, "add");
        if chunk.len() == 1 && ts.len() == 1 {
            m.insert(noun.text_key().into(), json!(chunk[0]));
            for (key, v) in &extra {
                m.insert(key.clone(), v.clone());
            }
            if noun == Noun::Test {
                test_fields(&mut m, a);
            }
            if a.has("dry-run") {
                lines.push(format!("would call ticket_items {}", Value::Object(m)));
                continue;
            }
            let o = written(&cx.call("ticket_items", Value::Object(m))?);
            lines.extend(o.lines);
            value = value.or(o.value);
        } else {
            let items: Vec<Value> = chunk
                .iter()
                .map(|t| {
                    let mut it = Map::new();
                    it.insert(noun.text_key().into(), json!(t));
                    for (key, v) in &extra {
                        it.insert(key.clone(), v.clone());
                    }
                    if noun == Noun::Test {
                        test_fields(&mut it, a);
                    }
                    Value::Object(it)
                })
                .collect();
            m.insert("items".into(), Value::Array(items));
            if a.has("dry-run") {
                lines.push(format!("would call ticket_items {}", Value::Object(m)));
                continue;
            }
            let o = rows(&cx.call("ticket_items", Value::Object(m))?)?;
            lines.extend(o.lines);
            value = value.or(o.value);
            if o.failed.is_some() {
                failed = o.failed;
            }
        }
    }
    Ok(Outcome {
        lines,
        value,
        failed,
    })
}

/// Copy the test case flags (steps, expected, notes, proof, status) into a body.
fn test_fields(m: &mut Map<String, Value>, a: &Args) {
    if let Some(s) = a.get("steps") {
        m.insert(fields::DESCRIPTION.into(), json!(s));
    }
    if let Some(s) = a.get("expected") {
        m.insert("expected_result".into(), json!(s));
    }
    if let Some(s) = a.get("notes") {
        m.insert("notes".into(), json!(s));
    }
    if let Some(s) = a.get("proof") {
        m.insert("proof".into(), json!(s));
    }
    if let Some(s) = a.get(cli::STATUS) {
        m.insert(fields::STATUS.into(), json!(s));
    }
}

/// Edit, tick or remove item number N of a ticket's list.
#[allow(clippy::too_many_arguments)]
fn numbered(
    cx: &Cx,
    noun: Noun,
    k: &str,
    n: usize,
    verb: &str,
    a: &Args,
    who: &Who,
    stdin: &mut dyn Read,
) -> Result<Outcome> {
    if noun == Noun::Test {
        return Err(KitError::User(format!(
            "test cases are addressed by code: `kb test {k} TC-{n} {verb}`"
        )));
    }
    if n == 0 {
        return Err(KitError::User("numbers start at 1".into()));
    }
    match verb {
        "done" | "open" => {
            if !matches!(noun, Noun::Ac | Noun::Task) {
                return Err(KitError::User(format!(
                    "only criteria and sub-tasks are done or open, not {}s",
                    noun.word()
                )));
            }
            let it = pick(cx, k, noun, n, a)?;
            let want = verb == "done";
            if it.get("done").and_then(Value::as_bool).unwrap_or(false) == want {
                return Ok(Outcome::text(format!(
                    "no change: {} {n} of {k} is already {verb}",
                    noun.word()
                )));
            }
            let mut m = base(noun, k, "toggle");
            m.insert("item_id".into(), json!(id_of(&it)?));
            if a.has("dry-run") {
                return Ok(Outcome::text(format!(
                    "would call ticket_items {}",
                    Value::Object(m)
                )));
            }
            let label = format!(" ({} {n}: \"{}\")", noun.word(), short(&text_of(noun, &it)));
            let named = |mut o: Outcome| {
                if let Some(l) = o.lines.first_mut() {
                    l.push_str(&label);
                }
                o
            };
            let first = named(written(&cx.call("ticket_items", Value::Object(m.clone()))?));
            // The board only flips the state: if someone else flipped it at the same time, look and flip back once.
            let now = items_of(cx, k, noun)?;
            let state = now
                .iter()
                .find(|x| x.get("id") == it.get("id"))
                .and_then(|x| x.get("done"))
                .and_then(Value::as_bool);
            if state == Some(!want) {
                return Ok(named(written(&cx.call("ticket_items", Value::Object(m))?)));
            }
            Ok(first)
        }
        "rm" => {
            let it = pick(cx, k, noun, n, a)?;
            if noun == Noun::Log && !a.has("yes") {
                return Err(KitError::User(
                    "removing a work log entry is permanent: add --yes".into(),
                ));
            }
            let mut m = base(noun, k, "delete");
            m.insert("item_id".into(), json!(id_of(&it)?));
            if a.has("dry-run") {
                return Ok(Outcome::text(format!(
                    "would call ticket_items {}",
                    Value::Object(m)
                )));
            }
            Ok(written(&cx.call("ticket_items", Value::Object(m))?))
        }
        "edit" => {
            if matches!(noun, Noun::Ac | Noun::Task) {
                return Err(KitError::User(format!(
                    "the board cannot edit a {}: `kb {} {k} {n} rm` and `kb {} {k} add \"new text\"` (the new one goes last and starts open)",
                    noun.word(),
                    noun.word(),
                    noun.word()
                )));
            }
            let text = one_text(a, 4, &format!("{} edit", noun.word()), stdin)?;
            let it = pick(cx, k, noun, n, a)?;
            let mut m = base(noun, k, "update");
            m.insert("item_id".into(), json!(id_of(&it)?));
            m.insert(noun.text_key().into(), json!(text));
            if noun == Noun::Log {
                if let Some(kd) = a.get("kind") {
                    if !LOG_KINDS.contains(&kd) {
                        return Err(KitError::User(format!(
                            "--kind is one of: {}",
                            LOG_KINDS.join(", ")
                        )));
                    }
                    m.insert("log_kind".into(), json!(kd));
                }
            }
            if a.has("dry-run") {
                return Ok(Outcome::text(format!(
                    "would call ticket_items {}",
                    Value::Object(m)
                )));
            }
            let _ = who;
            Ok(written(&cx.call("ticket_items", Value::Object(m))?))
        }
        "" => Err(KitError::User(format!(
            "{} {k} {n} needs a verb: done|open|rm|edit TEXT",
            noun.word()
        ))),
        other => Err(KitError::User(format!(
            "unknown verb {other:?} after the number: done, open, rm or edit"
        ))),
    }
}

/// The proof of a test run: `--proof T`, or the content of `--file F`. A file that is given is
/// never dropped: it is read, or the command fails.
fn run_proof(a: &Args) -> Result<Option<String>> {
    match (a.get("proof"), a.get("file")) {
        (Some(_), Some(_)) => Err(KitError::User(
            "give the proof with --proof or with --file, not both".into(),
        )),
        (Some(p), None) if p.trim().is_empty() => Err(KitError::User(
            "--proof is empty: give the evidence, or leave --proof out".into(),
        )),
        (Some(p), None) => Ok(Some(p.to_string())),
        (None, Some("")) => Err(KitError::User(
            "--file needs the path of the proof file (it was empty)".into(),
        )),
        (None, Some("-")) => Err(KitError::User(
            "--file - would read a file named -: use --proof - to read the proof from standard input".into(),
        )),
        (None, Some(f)) => {
            let s = std::fs::read_to_string(f)
                .map_err(|e| KitError::User(format!("cannot read the proof file {f}: {e}")))?;
            let s = s.trim_end_matches(['\n', '\r']).to_string();
            if s.trim().is_empty() {
                return Err(KitError::User(format!(
                    "the proof file {f} is empty: nothing was recorded"
                )));
            }
            Ok(Some(s))
        }
        (None, None) => Ok(None),
    }
}

/// Read the case back after a run is recorded and say what the board kept, so a lost proof
/// shows at once instead of in a later review.
fn stored_run(
    cx: &Cx,
    k: &str,
    code: &str,
    role: &str,
    st: &str,
    proof: Option<&str>,
    with_files: bool,
) -> Result<String> {
    let check =
        format!("check it with `kb show {k} --only tests --full` before you record it again");
    let cases = items_of(cx, k, Noun::Test).map_err(|e| {
        KitError::Io(format!(
            "the run was recorded, but reading it back failed ({e}): {check}"
        ))
    })?;
    let case = cases
        .iter()
        .find(|t| t.get("code").and_then(Value::as_str) == Some(code));
    let Some(runs) = case.and_then(|t| t.get("runs")).and_then(Value::as_array) else {
        return Ok(format!(
            "(the board does not list the runs of {code}: what it kept was not checked)"
        ));
    };
    let last = runs
        .iter()
        .filter(|r| r.get("role").and_then(Value::as_str) == Some(role))
        .max_by(|x, y| {
            let at = |r: &Value| {
                r.get("at")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string()
            };
            at(x).cmp(&at(y))
        });
    let kept = last.and_then(|r| r.get("proof")).and_then(Value::as_str);
    let same = last
        .and_then(|r| r.get(fields::STATUS))
        .and_then(Value::as_str)
        == Some(st)
        && match proof {
            // the board writes a link to each attached file after the proof
            Some(p) if with_files => kept.is_some_and(|k| k.trim().starts_with(p.trim())),
            Some(p) => kept.map(str::trim) == Some(p.trim()),
            None => true,
        };
    if !same {
        let shows = match last {
            None => format!("no {role} run"),
            Some(r) => format!(
                "{role} {} with {}",
                r.get(fields::STATUS).and_then(Value::as_str).unwrap_or("?"),
                match kept {
                    Some(p) if !p.is_empty() => format!("a proof of {} chars", p.chars().count()),
                    _ => "no proof".to_string(),
                }
            ),
        };
        return Err(KitError::Io(format!(
            "the run was recorded, but the board now shows {shows} as the last {role} run of {k} {code}: {check}"
        )));
    }
    Ok(format!(
        "board has: {code} {role} {st}, {}",
        match kept {
            Some(p) if !p.is_empty() => format!("proof {} chars", p.chars().count()),
            _ => "no proof".to_string(),
        }
    ))
}

/// The files named by every `--NAME F` as absolute paths (a relative one is read from the folder the command runs
/// in): the board reads them from this computer, so each must exist now. Nothing is sent for a file that is missing.
fn attach_paths(a: &Args, flag: &str) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for raw in a.all(flag) {
        if raw.trim().is_empty() {
            return Err(KitError::User(format!(
                "--{flag} needs the path of a file (it was empty)"
            )));
        }
        let path = std::path::absolute(raw)
            .map_err(|e| KitError::User(format!("cannot attach {raw}: {e}")))?;
        if !path.is_file() {
            return Err(KitError::User(format!(
                "cannot attach {raw}: no such file (--{flag} takes the path of a file on this computer)"
            )));
        }
        out.push(path.to_string_lossy().into_owned());
    }
    Ok(out)
}

/// Run a verb (run, rm or edit) on one test case, refusing flags the verb does not use.
fn test_code(
    cx: &Cx,
    k: &str,
    code: &str,
    verb: &str,
    a: &Args,
    who: &Who,
    _stdin: &mut dyn Read,
) -> Result<Outcome> {
    // A flag the verb does not use is refused, never dropped (KAK-20: dropped flags lost proofs).
    let takes: &[&str] = match verb {
        "run" => &["role", "proof", "file", "attach", "as", "dry-run", "json"],
        "rm" => &["as", "dry-run", "json"],
        "edit" => &[
            cli::TITLE,
            "steps",
            "expected",
            "notes",
            "proof",
            cli::STATUS,
            "file",
            "attach",
            "data-file",
            "expected-file",
            "as",
            "dry-run",
            "json",
        ],
        _ => &[],
    };
    if !takes.is_empty() {
        if let Some(f) = a.unknown(takes) {
            return Err(KitError::User(format!(
                "`kb test {k} {code} {verb}` does not take --{f}{}",
                if verb == "run" {
                    format!(" (it takes --proof T or --file F, --attach F for evidence files, and --role; a result is `run pass|fail`, while `kb test {k} {code} edit` changes the notes and the case text and records no run)")
                } else {
                    String::new()
                }
            )));
        }
    }
    // The board answers `ok` for a code that does not exist and changes nothing: look first.
    let mut have: Vec<Value> = Vec::new();
    if matches!(verb, "run" | "edit" | "rm") {
        have = items_of(cx, k, Noun::Test)?;
        if !have
            .iter()
            .any(|t| t.get("code").and_then(Value::as_str) == Some(code))
        {
            return Err(KitError::User(format!(
                "{k} has no test case {code}: it has {}",
                if have.is_empty() {
                    "none".to_string()
                } else {
                    have.iter()
                        .filter_map(|t| t.get("code").and_then(Value::as_str))
                        .take(8)
                        .collect::<Vec<_>>()
                        .join(", ")
                }
            )));
        }
    }
    match verb {
        "run" => {
            let st = a.pos.get(4).map(String::as_str).unwrap_or("");
            if !RunResult::names().contains(&st) {
                return Err(KitError::User(format!(
                    "`kb test {k} {code} run` needs pass or fail"
                )));
            }
            if let Some(extra) = a.pos.get(5) {
                return Err(KitError::User(format!(
                    "`kb test {k} {code} run {st}` takes no more words, got {extra:?}: put the proof in --proof \"...\" or --file F"
                )));
            }
            let role = a.get("role").unwrap_or("executor");
            if role != "executor" && role != "tester" {
                return Err(KitError::User(
                    "--role for a test run is executor or tester".into(),
                ));
            }
            let mut m = base(Noun::Test, k, "record_run");
            m.insert("item_id".into(), json!(code));
            m.insert(fields::STATUS.into(), json!(st));
            m.insert("role".into(), json!(role));
            m.insert("author".into(), json!(who.author));
            let proof = run_proof(a)?;
            if let Some(p) = &proof {
                m.insert("proof".into(), json!(p));
            }
            let attached = attach_paths(a, "attach")?;
            if !attached.is_empty() {
                m.insert("files".into(), json!(attached));
            }
            if a.has("dry-run") {
                return Ok(Outcome::text(format!(
                    "would call ticket_items {}",
                    Value::Object(m)
                )));
            }
            let mut out = written(&cx.call("ticket_items", Value::Object(m))?);
            match stored_run(
                cx,
                k,
                code,
                role,
                st,
                proof.as_deref(),
                !attached.is_empty(),
            ) {
                Ok(line) => {
                    out.lines.push(line);
                    Ok(out)
                }
                Err(e) => Err(KitError::Io(format!("{}\n{e}", out.lines.join("\n")))),
            }
        }
        "edit" => {
            if a.has("file") {
                return Err(KitError::User(
                    "test edit does not take --file: give each text with its flag (--proof, --notes, --steps, --expected, --title); one of them may be - to read standard input".into(),
                ));
            }
            let mut m = base(Noun::Test, k, "update");
            m.insert("item_id".into(), json!(code));
            test_fields(&mut m, a);
            if let Some(t) = a.get(cli::TITLE) {
                m.insert(fields::TITLE.into(), json!(t));
            }
            // `append_files`: the board adds the files to the lists the case has, in one write, so two edits at
            // once lose nothing (sending the whole list back would let the later one overwrite the earlier).
            let mine = have
                .iter()
                .find(|t| t.get("code").and_then(Value::as_str) == Some(code));
            let mut expect: Vec<(&str, usize, Vec<String>)> = Vec::new();
            for (flag, key) in [
                ("attach", "notes_files"),
                ("data-file", "test_data_files"),
                ("expected-file", "expected_files"),
            ] {
                let files = attach_paths(a, flag)?;
                if !files.is_empty() {
                    let had = mine
                        .and_then(|t| t.get(key))
                        .and_then(Value::as_array)
                        .map_or(0, Vec::len);
                    let names = files
                        .iter()
                        .map(|f| {
                            std::path::Path::new(f)
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_default()
                        })
                        .collect();
                    expect.push((key, had + files.len(), names));
                    m.insert(key.into(), json!(files));
                }
            }
            if !expect.is_empty() {
                m.insert("append_files".into(), json!(true));
            }
            if m.len() == 5 {
                return Err(KitError::User("test edit needs something to change: --title --status --proof --notes --steps --expected --attach --data-file --expected-file".into()));
            }
            if a.has("dry-run") {
                return Ok(Outcome::text(format!(
                    "would call ticket_items {}",
                    Value::Object(m)
                )));
            }
            let out = written(&cx.call("ticket_items", Value::Object(m))?);
            if expect.is_empty() {
                return Ok(out);
            }
            // say what the board kept: a list that is shorter than it was sent lost a file
            let now = items_of(cx, k, Noun::Test)?;
            let case = now
                .iter()
                .find(|t| t.get("code").and_then(Value::as_str) == Some(code));
            for (key, want, names) in &expect {
                let list: Vec<Value> = case
                    .and_then(|t| t.get(*key))
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                // a file missing from the list shows a write that overwrote this one (two edits at once)
                let lost: Vec<&String> = names
                    .iter()
                    .filter(|n| {
                        !list
                            .iter()
                            .any(|f| f.get("name").and_then(Value::as_str) == Some(n.as_str()))
                    })
                    .collect();
                if list.len() < *want || !lost.is_empty() {
                    return Err(KitError::Io(format!(
                        "{}\nthe change was sent, but the board shows {} file(s) in {key} of {code} instead of {want}{}: check it with `kb show {k} --only tests --full`; run the edit again, one at a time",
                        out.lines.join("\n"),
                        list.len(),
                        if lost.is_empty() {
                            String::new()
                        } else {
                            format!(" and not {}", lost.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "))
                        }
                    )));
                }
            }
            Ok(out)
        }
        "rm" => {
            let mut m = base(Noun::Test, k, "delete");
            m.insert("item_id".into(), json!(code));
            if a.has("dry-run") {
                return Ok(Outcome::text(format!(
                    "would call ticket_items {}",
                    Value::Object(m)
                )));
            }
            Ok(written(&cx.call("ticket_items", Value::Object(m))?))
        }
        _ => Err(KitError::User(format!(
            "test {k} {code} needs a verb: run pass|fail | edit | rm"
        ))),
    }
}

/// The old names: `ac-add KEY TEXT`, `task-add`, `test-add`, `test-run KEY TC-n pass|fail`.
pub fn alias(word: &str, a: &Args) -> Option<Args> {
    let (noun, rest) = match word {
        "ac-add" => ("ac", vec!["add"]),
        "task-add" => ("task", vec!["add"]),
        "test-add" => ("test", vec!["add"]),
        "test-run" => ("test", vec![]),
        _ => return None,
    };
    let mut b = a.clone();
    let key = b.pos.get(1).cloned().unwrap_or_default();
    let tail: Vec<String> = b.pos.iter().skip(2).cloned().collect();
    let mut pos = vec![noun.to_string(), key];
    if word == "test-run" {
        // test-run KEY TC-n pass|fail  ->  test KEY TC-n run pass|fail
        let code = tail.first().cloned().unwrap_or_default();
        pos.push(code);
        pos.push("run".into());
        pos.extend(tail.into_iter().skip(1));
    } else {
        pos.extend(rest.iter().map(|s| s.to_string()));
        pos.extend(tail);
    }
    b.pos = pos;
    Some(b)
}
