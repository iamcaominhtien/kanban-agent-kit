//! `batch FILE|-`: several commands in one run.
//!
//! - Lines run in order. `NAME = command` keeps the command's value (a ticket key for `new`, an id
//!   for an item add, a TC code for `test add`) in `$NAME`; `$last` is the previous line's value;
//!   `\$` is a literal dollar. An undefined `$name` is an error before the line runs.
//! - `---` ends a group; `---parallel` starts a group whose lines run at once (`--parallel N`,
//!   default 4). A parallel group cannot define variables or use one defined in it, cannot read
//!   standard input, and cannot write twice to one ticket (its lists would be reordered).
//! - The first error stops the batch (`--keep-going` goes on; a line that needs a variable of a
//!   failed line is "not run"). What was not run is printed as a ready batch.
//! - There is no transaction: lines that ran stay written.

use super::args::{split_line, Args};
use super::cli;
use super::ctx::Cx;
use super::{exec, Outcome};
use crate::error::{KitError, Result};
use std::collections::{HashMap, HashSet};
use std::io::Read;

/// One line of a batch file: its number, its text and the words it runs.
#[derive(Debug, Clone)]
struct Line {
    /// The line number in the batch file, counted from 1.
    no: usize,
    /// The line as written, trimmed, printed again when the batch stops before it.
    raw: String,
    /// The variable this line sets, from a `NAME = command` line.
    def: Option<String>,
    /// The command's words after the split, without the `NAME =` part.
    words: Vec<String>,
}

/// Lines that run in order, or up to --parallel N (default 4) at once when the group is parallel.
#[derive(Debug)]
struct Group {
    /// Whether the lines of this group run side by side, up to --parallel N (default 4) at a time.
    parallel: bool,
    /// The lines of this group, in file order.
    lines: Vec<Line>,
}

/// Stands in for an escaped dollar sign while a line is split into words.
const SENTINEL: char = '\u{0}';

/// Reads batch text into groups, skipping blank lines and `#` comments.
fn parse(text: &str) -> Result<Vec<Group>> {
    let mut groups = vec![Group {
        parallel: false,
        lines: vec![],
    }];
    for (i, raw) in text.lines().enumerate() {
        let no = i + 1;
        let t = raw.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if t == "---" || t == "---parallel" {
            groups.push(Group {
                parallel: t == "---parallel",
                lines: vec![],
            });
            continue;
        }
        let words = split_line(&raw.replace("\\$", &SENTINEL.to_string()))
            .map_err(|e| KitError::User(format!("line {no}: {e}")))?;
        if words.is_empty() {
            continue;
        }
        let (def, words) = if words.len() >= 3 && words[1] == "=" && is_ident(&words[0]) {
            (Some(words[0].clone()), words[2..].to_vec())
        } else {
            (None, words)
        };
        groups.last_mut().unwrap().lines.push(Line {
            no,
            raw: raw.trim().to_string(),
            def,
            words,
        });
    }
    groups.retain(|g| !g.lines.is_empty());
    Ok(groups)
}

/// Whether a string is a valid variable name: a letter or _, then letters, digits or _.
fn is_ident(s: &str) -> bool {
    let mut c = s.chars();
    c.next()
        .is_some_and(|f| f.is_ascii_alphabetic() || f == '_')
        && c.all(|x| x.is_ascii_alphanumeric() || x == '_')
}

/// Variables a word refers to (`$name`, `${name}`); `$5` and a lone `$` are text.
fn refs(word: &str) -> Vec<String> {
    let cs: Vec<char> = word.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        if cs[i] == '$' {
            let (start, braced) = if cs.get(i + 1) == Some(&'{') {
                (i + 2, true)
            } else {
                (i + 1, false)
            };
            let mut j = start;
            while j < cs.len() && (cs[j].is_ascii_alphanumeric() || cs[j] == '_') {
                j += 1;
            }
            let name: String = cs[start..j].iter().collect();
            if is_ident(&name) && (!braced || cs.get(j) == Some(&'}')) {
                out.push(name);
            }
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

/// Replaces `$name` and `${name}` in a word with the variable's value.
fn substitute(word: &str, vars: &HashMap<String, String>) -> Result<String> {
    let cs: Vec<char> = word.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < cs.len() {
        if cs[i] == '$' {
            let braced = cs.get(i + 1) == Some(&'{');
            let start = if braced { i + 2 } else { i + 1 };
            let mut j = start;
            while j < cs.len() && (cs[j].is_ascii_alphanumeric() || cs[j] == '_') {
                j += 1;
            }
            let name: String = cs[start..j].iter().collect();
            if is_ident(&name) && (!braced || cs.get(j) == Some(&'}')) {
                let v = vars.get(&name).ok_or_else(|| {
                    if name == "last" {
                        return KitError::User(
                            "$last has no value: the line before gave none (a read, or a line that failed); name the value with `NAME = command` and use $NAME".into(),
                        );
                    }
                    KitError::User(format!(
                        "${name} is not defined here (write \\${name} for a literal dollar)"
                    ))
                })?;
                out.push_str(v);
                i = if braced { j + 1 } else { j };
                continue;
            }
        }
        out.push(cs[i]);
        i += 1;
    }
    Ok(out.replace(SENTINEL, "$"))
}

/// Commands that write; two of them on one ticket in one parallel group are refused.
const WRITERS: [&str; 14] = [
    "new",
    "edit",
    cli::STATUS,
    "start",
    "finish",
    "rm",
    "comment",
    "log",
    "ac",
    "task",
    "test",
    "ac-add",
    "task-add",
    "test-add",
];

/// Whether a command only reads; under --dry-run it runs as is, other lines get --dry-run added.
fn is_read(cmd: &str, w: &[String]) -> bool {
    matches!(
        cmd,
        "show" | "list" | "projects" | "docs" | "search" | "tools" | "tool" | "doctor" | "help"
    ) || (cmd == "doc" && w.get(2).is_none())
}

/// The batch's own `--as` / `--role` are the default of every line that takes them and does not
/// name its own.
fn with_defaults(mut v: Vec<String>, a: &Args) -> Vec<String> {
    let cmd = v.first().cloned().unwrap_or_default();
    let has = |v: &[String], f: &str| v.iter().any(|w| w == f || w.starts_with(&format!("{f}=")));
    if let Some(n) = a.get("as") {
        if matches!(
            cmd.as_str(),
            "comment" | "log" | "ac" | "task" | "test" | "attach"
        ) && !has(&v, "--as")
        {
            v.push(format!("--as={n}"));
        }
    }
    if let Some(r) = a.get("role") {
        if cmd == "log" && !has(&v, "--role") {
            v.push(format!("--role={r}"));
        }
    }
    v
}

/// The exit code of an error, as the batch reports it.
fn code_of(e: &KitError) -> i32 {
    e.exit_code()
}

/// Keeps the first of the `listen:` lines that say the same thing: one background run per page is enough, however
/// many lines changed it.
fn one_listen_each(lines: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    lines
        .into_iter()
        .filter(|line| {
            line.split_once("] listen: ")
                .is_none_or(|(_, command)| seen.insert(command.to_string()))
        })
        .collect()
}

/// Runs a batch: groups in order; a parallel group runs up to --parallel N (default 4) lines at once.
pub fn run(cx: &Cx, a: &Args, stdin: &mut dyn Read) -> Result<Outcome> {
    if let Some(f) = a.unknown(&["parallel", "keep-going", "dry-run", "json", "as", "role"]) {
        return Err(KitError::User(format!(
            "unknown flag --{f} for batch (flags: --parallel N, --keep-going, --dry-run, --as NAME, --role ROLE)"
        )));
    }
    let src = a.pos.get(1).ok_or_else(|| {
        KitError::User("batch needs a file, or - to read the lines from standard input (use `kb batch - <<'EOF'` with the delimiter quoted)".into())
    })?;
    let text = if src == "-" {
        super::meta::read_all(stdin)?
    } else {
        std::fs::read_to_string(src)
            .map_err(|e| KitError::User(format!("cannot read {src}: {e}")))?
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text).to_string();
    let width = a.number("parallel")?.unwrap_or(4);
    if !(1..=16).contains(&width) {
        return Err(KitError::User(
            "--parallel is from 1 to 16 (how many lines of a ---parallel group run at once)".into(),
        ));
    }
    let width = width as usize;
    let keep_going = a.has("keep-going");
    let dry = a.has("dry-run");
    let groups = parse(&text)?;
    if groups.is_empty() {
        return Ok(Outcome::text(
            "batch: no commands (the file has only blank lines and comments): nothing to do".into(),
        ));
    }
    // Checks before anything runs: every command is one the kit knows, every variable has a
    // definition before its use, and a batch does not start a batch.
    let mut defined: Vec<String> = Vec::new();
    let mut first_line = true;
    for g in &groups {
        for l in &g.lines {
            let cmd = l.words[0].as_str();
            if l.words.iter().any(|w| w == "-") {
                return Err(KitError::User(format!(
                    "line {}: a batch line cannot read standard input (the file itself may be on it); use --file F for a long text",
                    l.no
                )));
            }
            if cmd == "batch" {
                return Err(KitError::User(format!(
                    "line {}: a batch cannot start a batch; put the lines in one file",
                    l.no
                )));
            }
            if !super::is_known_command(cmd) {
                return Err(KitError::User(format!(
                    "line {}: unknown command {cmd:?}; nothing was run (`kb help` lists the commands)",
                    l.no
                )));
            }
            for w in &l.words {
                for r in refs(w) {
                    if r == "last" {
                        if g.parallel {
                            return Err(KitError::User(format!(
                                "line {}: $last is not allowed in a parallel group (the lines run at once); use a variable defined before it",
                                l.no
                            )));
                        }
                        if first_line {
                            return Err(KitError::User(format!(
                                "line {}: $last has no previous line to take a value from",
                                l.no
                            )));
                        }
                    } else if !defined.contains(&r) {
                        return Err(KitError::User(format!(
                            "line {}: ${r} is not defined before this line; nothing was run (write \\${r} for a literal dollar)",
                            l.no
                        )));
                    }
                }
            }
            if let Some(d) = &l.def {
                defined.push(d.clone());
            }
            first_line = false;
        }
    }
    // More checks before anything runs.
    for g in &groups {
        if !g.parallel {
            continue;
        }
        let defined: Vec<&String> = g.lines.iter().filter_map(|l| l.def.as_ref()).collect();
        if let Some(l) = g.lines.iter().find(|l| l.def.is_some()) {
            return Err(KitError::User(format!(
                "line {}: a parallel group cannot define a variable; define it in a group before",
                l.no
            )));
        }
        let _ = defined;
        let mut seen: Vec<(String, usize)> = Vec::new();
        for l in &g.lines {
            let cmd = l.words[0].as_str();
            if WRITERS.contains(&cmd) {
                if let Some(k) = l.words.get(1) {
                    let k = k.to_ascii_uppercase();
                    if let Some((_, first)) = seen.iter().find(|(s, _)| *s == k) {
                        return Err(KitError::User(format!(
                            "lines {first} and {} both write to {k} in one parallel group: their lists would be reordered; put them in a sequential group",
                            l.no
                        )));
                    }
                    seen.push((k, l.no));
                }
            }
        }
    }
    let mut vars: HashMap<String, String> = HashMap::new();
    let mut lines_out: Vec<String> = Vec::new();
    let mut first_fail: Option<(i32, String)> = None;
    let mut failed_defs: Vec<String> = Vec::new();
    let mut stopped_at: Option<usize> = None; // group index where we stopped
    let mut ran = 0usize;
    'groups: for (gi, g) in groups.iter().enumerate() {
        if g.parallel {
            let mut jobs: Vec<(usize, &Line, Result<Vec<String>>)> = Vec::new();
            for l in &g.lines {
                let argv: Result<Vec<String>> =
                    l.words.iter().map(|w| substitute(w, &vars)).collect();
                jobs.push((l.no, l, argv));
            }
            let results: Vec<(usize, Result<Outcome>)> = {
                let queue = std::sync::Mutex::new(jobs.iter().enumerate().collect::<Vec<_>>());
                let slots: std::sync::Mutex<Vec<Option<Result<Outcome>>>> =
                    std::sync::Mutex::new((0..jobs.len()).map(|_| None).collect());
                std::thread::scope(|s| {
                    for _ in 0..width.min(jobs.len()) {
                        s.spawn(|| loop {
                            let next = queue.lock().unwrap().pop();
                            let Some((idx, (_, l, argv))) = next else {
                                break;
                            };
                            let r = match argv {
                                Err(e) => Err(KitError::User(e.to_string())),
                                Ok(v) => {
                                    let mut v = with_defaults(v.clone(), a);
                                    if dry && !is_read(&l.words[0], &l.words) {
                                        v.push("--dry-run".into());
                                    }
                                    let cx2 = Cx::new(cx.t);
                                    exec(&cx2, &v, &mut std::io::empty())
                                }
                            };
                            slots.lock().unwrap()[idx] = Some(r);
                        });
                    }
                });
                let slots = slots.into_inner().unwrap();
                jobs.iter()
                    .zip(slots)
                    .map(|((no, _, _), r)| (*no, r.unwrap()))
                    .collect()
            };
            for (no, r) in results {
                ran += 1;
                match r {
                    Ok(o) => {
                        for l in o.lines {
                            lines_out.push(format!("[{no}] {l}"));
                        }
                        if let Some((c, m)) = o.failed {
                            first_fail.get_or_insert((c, format!("line {no}: {m}")));
                        }
                    }
                    Err(e) => {
                        lines_out.push(format!("[{no}] error: {e}"));
                        first_fail.get_or_insert((code_of(&e), format!("line {no}: {e}")));
                    }
                }
            }
            if first_fail.is_some() && !keep_going {
                stopped_at = Some(gi + 1);
                break 'groups;
            }
        } else {
            for (li, l) in g.lines.iter().enumerate() {
                // A line that needs a variable of a failed line is not run.
                let needs_failed = l
                    .words
                    .iter()
                    .flat_map(|w| refs(w))
                    .any(|n| failed_defs.contains(&n));
                if needs_failed {
                    lines_out.push(format!(
                        "[{}] not run: it uses the value of a line that failed",
                        l.no
                    ));
                    continue;
                }
                let argv: Result<Vec<String>> = l
                    .words
                    .iter()
                    .map(|w| substitute_with_last(w, &vars))
                    .collect();
                let res = argv.and_then(|v| {
                    let mut v = with_defaults(v, a);
                    if dry && !is_read(&l.words[0], &l.words) {
                        v.push("--dry-run".into());
                    }
                    exec(cx, &v, &mut std::io::empty())
                });
                ran += 1;
                match res {
                    Ok(o) => {
                        for t in &o.lines {
                            lines_out.push(format!("[{}] {t}", l.no));
                        }
                        let val = o.value.clone().or_else(|| {
                            if dry {
                                Some("DRY-1".to_string())
                            } else {
                                None
                            }
                        });
                        match &val {
                            Some(v) => {
                                vars.insert("last".into(), v.clone());
                            }
                            None => {
                                vars.remove("last");
                            }
                        }
                        if let Some(name) = &l.def {
                            match val {
                                Some(v) => {
                                    vars.insert(name.clone(), v);
                                }
                                None => {
                                    failed_defs.push(name.clone());
                                    let m = format!(
                                        "line {}: the command gave no value for ${name}",
                                        l.no
                                    );
                                    lines_out.push(format!("[{}] error: {m}", l.no));
                                    first_fail.get_or_insert((2, m));
                                }
                            }
                        }
                        if let Some((c, m)) = o.failed {
                            first_fail.get_or_insert((c, format!("line {}: {m}", l.no)));
                        }
                    }
                    Err(e) => {
                        vars.remove("last");
                        lines_out.push(format!("[{}] error: {e}", l.no));
                        first_fail.get_or_insert((code_of(&e), format!("line {}: {e}", l.no)));
                        if let Some(name) = &l.def {
                            failed_defs.push(name.clone());
                        }
                    }
                }
                if first_fail.is_some() && !keep_going {
                    // Everything after this line is reported as not run.
                    let rest: Vec<&Line> = g
                        .lines
                        .iter()
                        .skip(li + 1)
                        .chain(groups.iter().skip(gi + 1).flat_map(|x| x.lines.iter()))
                        .collect();
                    if !rest.is_empty() {
                        lines_out.push("not run (the batch stopped; rerun these):".into());
                        for r in rest {
                            lines_out.push(format!("  {}", r.raw));
                        }
                    }
                    let mut o = Outcome::lines(one_listen_each(lines_out));
                    o.failed = first_fail;
                    return Ok(o);
                }
            }
        }
    }
    if let Some(gi) = stopped_at {
        let rest: Vec<&Line> = groups
            .iter()
            .skip(gi)
            .flat_map(|x| x.lines.iter())
            .collect();
        if !rest.is_empty() {
            lines_out.push("not run (the batch stopped; rerun these):".into());
            for r in rest {
                lines_out.push(format!("  {}", r.raw));
            }
        }
    }
    lines_out.push(format!(
        "batch: {ran} line(s) run{}",
        if first_fail.is_some() {
            ", some failed"
        } else {
            ""
        }
    ));
    let mut o = Outcome::lines(one_listen_each(lines_out));
    o.failed = first_fail;
    Ok(o)
}

/// Same as `substitute`: `$last` is an ordinary variable, set by the line before.
fn substitute_with_last(w: &str, vars: &HashMap<String, String>) -> Result<String> {
    substitute(w, vars)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_groups_definitions_and_comments() {
        let g = parse("# top\nt = new KAK \"a b\"\nac $t add x\n---parallel\nshow KAK-1\nshow KAK-2\n---\nlist KAK\n").unwrap();
        assert_eq!(g.len(), 3);
        assert!(!g[0].parallel && g[1].parallel && !g[2].parallel);
        assert_eq!(g[0].lines[0].def.as_deref(), Some("t"));
        assert_eq!(g[0].lines[0].words, vec!["new", "KAK", "a b"]);
        assert_eq!(g[0].lines[1].no, 3);
    }

    #[test]
    fn variables_substitute_and_escape() {
        let mut v = HashMap::new();
        v.insert("t".to_string(), "KAK-9".to_string());
        assert_eq!(substitute("$t", &v).unwrap(), "KAK-9");
        assert_eq!(substitute("${t}x", &v).unwrap(), "KAK-9x");
        assert_eq!(
            substitute("cost $5 and \u{0}t", &v).unwrap(),
            "cost $5 and $t"
        );
        let e = substitute("$nope", &v).unwrap_err();
        assert!(e.to_string().contains("$nope is not defined"), "{e}");
        assert_eq!(refs("a $x and ${y} and $5 and $"), vec!["x", "y"]);
    }

    #[test]
    fn an_escaped_dollar_in_a_line_stays_literal() {
        let g = parse("log KAK-1 add \"price \\$t\"\n").unwrap();
        let mut v = HashMap::new();
        v.insert("t".to_string(), "X".to_string());
        assert_eq!(substitute(&g[0].lines[0].words[3], &v).unwrap(), "price $t");
    }
}
