//! `kanban-kit kb`: work the Kanban board through its own MCP endpoint, with short commands.
//!
//! The design is in `docs/research/09-kanban-kb-design.md`.

pub mod args;
mod batch;
pub mod cli;
pub mod client;
pub mod ctx;
mod docs;
pub mod fields;
mod items;
mod meta;
mod misc;
mod more;
pub mod render;
mod stream;
mod tickets;
mod usage;
pub mod words;

use crate::error::{KitError, Result};
use args::Args;
pub use client::{Board, ToolOutput, Transport};
use std::io::{Read, Write};

/// What a command printed, the value a batch line can keep in a variable, and whether some part
/// of it failed (the lines are printed, then the exit code is 3).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outcome {
    /// What the command printed: one entry per output line.
    pub lines: Vec<String>,
    /// The value a batch line can keep in a variable, or None.
    pub value: Option<String>,
    /// Set when part of the command failed: the exit code and the message.
    pub failed: Option<(i32, String)>,
}

impl Outcome {
    /// An outcome that prints one line, with no value for a batch variable and no failure.
    pub fn text(s: String) -> Outcome {
        Outcome {
            lines: vec![s],
            value: None,
            failed: None,
        }
    }
    /// An outcome that prints these lines.
    pub fn lines(lines: Vec<String>) -> Outcome {
        Outcome {
            lines,
            value: None,
            failed: None,
        }
    }
}

/// Who writes: every write over this door must name an author and a role.
#[derive(Debug, Clone)]
pub struct Who {
    /// The name written as author of a change (--as, Claude by default).
    pub author: String,
    /// The role written with a change (--role, Developer by default).
    pub role: String,
}

impl Who {
    /// The author and role of this command; an empty `--as` or `--role` is a mistake, not a name.
    pub fn from(a: &Args) -> Result<Who> {
        for f in ["as", "role"] {
            if a.get(f).is_some_and(|v| v.trim().is_empty()) {
                return Err(KitError::User(format!(
                    "--{f} is empty: give a name, or leave --{f} out (the default is {})",
                    if f == "as" { "Claude" } else { "Developer" }
                )));
            }
        }
        Ok(Who {
            author: a
                .get("as")
                .map(str::to_string)
                .unwrap_or_else(|| "Claude".into()),
            role: a
                .get("role")
                .map(str::to_string)
                .unwrap_or_else(|| "Developer".into()),
        })
    }
}

/// Flags whose value is a text: `--desc -` reads it from standard input (once).
const TEXT_FLAGS: &[&str] = &[
    "desc",
    "steps",
    "expected",
    "proof",
    "text",
    "body",
    "note",
    "notes",
    cli::TITLE,
];

/// Puts standard input into the one text flag given as -; more than one is refused.
fn dash_to_stdin(a: &mut Args, stdin: &mut dyn Read) -> Result<()> {
    let dashes: Vec<usize> = a
        .flags
        .iter()
        .enumerate()
        .filter(|(_, (k, v))| TEXT_FLAGS.contains(&k.as_str()) && v.as_deref() == Some("-"))
        .map(|(i, _)| i)
        .collect();
    if dashes.is_empty() {
        return Ok(());
    }
    if dashes.len() > 1 || a.pos.iter().skip(1).any(|w| w == "-") {
        return Err(KitError::User(
            "standard input can be used for one text only: use --file F for the others".into(),
        ));
    }
    let text = meta::read_all(stdin)?;
    if text.trim().is_empty() {
        return Err(KitError::User(
            "`-` reads standard input, and standard input was empty: nothing was sent".into(),
        ));
    }
    a.flags[dashes[0]].1 = Some(text.trim_end_matches('\n').to_string());
    Ok(())
}

/// The commands every part of `kb` knows (the rest are in `more`).
const COMMANDS: &[&str] = &[
    "help",
    "call",
    "tools",
    "tool",
    "projects",
    "list",
    "show",
    "new",
    "edit",
    cli::STATUS,
    "start",
    "finish",
    "rm",
    "batch",
    "rel",
    "reopen",
    "resume",
    "pend",
    "project",
    "member",
    "branch",
    "wait",
    "stream",
    "workspace",
    "docs",
    "search",
    "doc",
    "comment",
    "log",
    "ac",
    "task",
    "test",
];

/// Spellings `exec` also understands as a command, but never suggests.
const ALIASES: &[&str] = &["ac-add", "task-add", "test-add", "test-run"];

/// The words `exec` understands as a command.
pub(crate) fn is_known_command(w: &str) -> bool {
    COMMANDS.contains(&w) || ALIASES.contains(&w) || more::first_words().contains(&w)
}

/// The nearest known command to a mistyped one, when it is close enough to be a typo.
fn did_you_mean(w: &str) -> Option<String> {
    let mut best: Option<(usize, String)> = None;
    let mut words: Vec<&str> = COMMANDS.to_vec();
    words.push("doctor");
    words.extend(more::first_words());
    for c in words {
        let d = edit_distance(w, c);
        if d <= 2 && d < w.chars().count() && best.as_ref().is_none_or(|(b, _)| d < *b) {
            best = Some((d, c.to_string()));
        }
    }
    best.map(|(_, c)| c)
}

/// The number of single-character edits that turn one word into the other.
fn edit_distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i];
        for j in 1..=b.len() {
            let c = usize::from(a[i - 1] != b[j - 1]);
            cur.push((prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + c));
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Run one command line (`argv` without the program and the word `kb`) against `t`.
pub fn exec_with(t: &dyn Transport, argv: &[String], stdin: &mut dyn Read) -> Result<Outcome> {
    exec(&ctx::Cx::new(t), argv, stdin)
}

/// Runs one kb command line against the board, with the given context and stdin.
pub fn exec(cx: &ctx::Cx, argv: &[String], stdin: &mut dyn Read) -> Result<Outcome> {
    let mut a = Args::parse(argv)?;
    if let Some(b) = items::alias(a.pos.first().map(String::as_str).unwrap_or(""), &a) {
        a = b;
    }
    dash_to_stdin(&mut a, stdin)?;
    let cmd = a.pos.first().cloned().unwrap_or_else(|| "help".into());
    if more::handles(&a) {
        return more::run(cx, &a, stdin);
    }
    if let Some(noun) = items::Noun::from_word(&cmd) {
        return items::run(cx, noun, &a, stdin);
    }
    match cmd.as_str() {
        "help" => Ok(Outcome::text(meta::help_for(a.pos.get(1).map(String::as_str)))),
        "call" => meta::call(cx.t, &a, stdin),
        "tools" => meta::tools(cx.t, &a),
        "tool" => meta::tool(cx.t, &a),
        "projects" => tickets::projects(cx, &a),
        "list" => tickets::list(cx, &a),
        "show" => tickets::show(cx, &a),
        "new" => tickets::new(cx, &a, stdin),
        "edit" => tickets::edit(cx, &a, stdin),
        cli::STATUS | "start" | "finish" => tickets::status(cx, &a, &cmd),
        "rm" => tickets::rm(cx, &a),
        "batch" => batch::run(cx, &a, stdin),
        "rel" => misc::rel(cx, &a),
        "reopen" => misc::reopen(cx, &a),
        "resume" => misc::resume(cx, &a),
        "pend" => misc::pend(cx, &a),
        "project" => misc::project(cx, &a),
        "member" => misc::member(cx, &a),
        "branch" => misc::branch(cx, &a),
        "wait" => misc::wait(cx, &a),
        "stream" => stream::run(cx, &a),
        "workspace" => misc::workspace(cx, &a),
        "docs" => docs::tree(cx, &a),
        "search" => docs::search(cx, &a),
        "doc" => match a.pos.get(1).map(String::as_str) {
            Some(
                "new" | "edit" | "update" | "move" | "copy" | "rm" | "restore" | "restore-version" | "comment" | "reply" | "resolve" | "reopen"
                | "import" | "versions" | "",
            )
            | None => docs::write(cx, &a, stdin),
            Some(_) => docs::read(cx, &a),
        },
        other if more::first_words().contains(&other) => Err(KitError::User(format!(
            "{other} has no subcommand {:?}: it has {}",
            a.pos.get(1).cloned().unwrap_or_default(),
            {
                let v = more::verbs_of(other);
                if v.is_empty() { "no subcommands (it takes its arguments directly)".to_string() } else { v.join(", ") }
            }
        ))),
        other => Err(KitError::User(format!(
            "unknown command {other:?}{}: `kanban-kit kb help` lists them, and `kb call TOOL '{{json}}'` reaches any tool",
            did_you_mean(other)
                .map(|c| format!(" (did you mean `{c}`?)"))
                .unwrap_or_default()
        ))),
    }
}

/// `--timeout SECONDS` (or `--timeout=SECONDS`) is for every command: it is taken out of the words
/// before the command sees them.
fn take_timeout(argv: &[String]) -> Result<(Vec<String>, Option<u64>)> {
    // `wait` and `stream` have their own --timeout (0 = wait forever on stream): leave it alone.
    if matches!(
        argv.iter()
            .find(|w| !w.starts_with("--"))
            .map(String::as_str),
        Some("wait" | "stream")
    ) {
        return Ok((argv.to_vec(), None));
    }
    let mut out = Vec::new();
    let mut t = None;
    let mut i = 0;
    while i < argv.len() {
        let w = &argv[i];
        let v = if w == "--timeout" {
            i += 1;
            Some(argv.get(i).cloned().unwrap_or_default())
        } else {
            w.strip_prefix("--timeout=").map(str::to_string)
        };
        match v {
            Some(v) => {
                let n = v
                    .trim()
                    .parse::<u64>()
                    .ok()
                    .filter(|n| (1..=3600).contains(n));
                t = Some(n.ok_or_else(|| {
                    KitError::User(format!(
                        "--timeout is a number of seconds from 1 to 3600, not {v:?} (default 120)"
                    ))
                })?);
            }
            None => out.push(w.clone()),
        }
        i += 1;
    }
    Ok((out, t))
}

/// The entry point of the CLI: finds the board, runs, prints.
pub fn run(argv: &[String], stdin: &mut dyn Read, out: &mut dyn Write) -> Result<()> {
    // `kb doc new --help`, `kb ac -h`: the help of that command, never an error.
    if argv.iter().any(|w| w == "--help" || w == "-h") {
        let word = argv
            .iter()
            .find(|w| !w.starts_with('-'))
            .map(String::as_str);
        let text = meta::help_for(word);
        writeln!(out, "{}", render::clean(&text)).map_err(|e| KitError::Io(e.to_string()))?;
        return Ok(());
    }
    let (argv_taken, timeout) = take_timeout(argv)?;
    let argv: &[String] = &argv_taken;
    let first = argv
        .iter()
        .find(|w| !w.starts_with("--"))
        .map(String::as_str)
        .unwrap_or("help");
    let outcome = match first {
        "help" => {
            let word = argv.iter().filter(|w| !w.starts_with("--")).nth(1);
            Outcome::text(meta::help_for(word.map(String::as_str)))
        }
        "doctor" => meta::doctor(
            meta::board_for_doctor(),
            meta::port_source(),
            argv.iter().any(|w| w == "--json"),
        )?,
        _ => {
            let mut board = Board::discover()?;
            if let Some(t) = timeout {
                board = board.with_timeout(t);
            }
            exec_with(&board, argv, stdin)?
        }
    };
    for l in &outcome.lines {
        writeln!(out, "{}", render::clean(l)).map_err(|e| KitError::Io(e.to_string()))?;
    }
    match outcome.failed {
        Some((2, msg)) => Err(KitError::User(msg)),
        Some((1, msg)) => Err(KitError::Io(msg)),
        Some((_, msg)) => Err(KitError::Conflict(msg)),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests;
