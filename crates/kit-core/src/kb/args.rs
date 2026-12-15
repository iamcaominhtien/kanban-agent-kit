//! Argument handling shared by the command line and by `batch` lines.

use crate::error::{KitError, Result};

/// Flags that never take a value.
pub const BOOL_FLAGS: &[&str] = &[
    "yes",
    "json",
    "full",
    "dry-run",
    "keep-going",
    "again",
    "force",
    "stdin",
    "pending",
    "reopened",
    "all",
    "pin",
    "reset-ac",
    "reset-tests",
    "unassign",
    "reopen-parent",
    "comment",
    "git",
    "worktree-git",
    "adopt",
    "plain",
    "blocks",
    "outline",
    "children",
    "draft",
    "no-post",
    "snapshot",
];

/// A command's words and flags.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Args {
    /// Words that are not flags, in the order they were given.
    pub pos: Vec<String>,
    /// Each --name with its value, or None for a flag that takes no value.
    pub flags: Vec<(String, Option<String>)>,
}

impl Args {
    /// Split `argv` into positional words and `--flags`. `--name value`, `--name=value`, and `--`
    /// (everything after it is positional). A word that starts with a single `-` is positional.
    pub fn parse(argv: &[String]) -> Result<Args> {
        let mut a = Args::default();
        let mut i = 0;
        let mut only_pos = false;
        while i < argv.len() {
            let w = &argv[i];
            if only_pos || !w.starts_with("--") || w.len() == 2 {
                if !only_pos && w == "--" {
                    only_pos = true;
                } else {
                    a.pos.push(w.clone());
                }
                i += 1;
                continue;
            }
            let body = &w[2..];
            if let Some((k, v)) = body.split_once('=') {
                a.flags.push((k.to_string(), Some(v.to_string())));
                i += 1;
            } else if BOOL_FLAGS.contains(&body) {
                a.flags.push((body.to_string(), None));
                i += 1;
            } else {
                let v = argv.get(i + 1).ok_or_else(|| {
                    KitError::User(format!(
                        "--{body} needs a value (write --{body} VALUE, or --{body}=VALUE when the value starts with --); if --{body} is a typo, `kanban-kit kb help` lists the flags"
                    ))
                })?;
                a.flags.push((body.to_string(), Some(v.clone())));
                i += 2;
            }
        }
        Ok(a)
    }

    /// Whether the flag was given at all, with or without a value.
    pub fn has(&self, name: &str) -> bool {
        self.flags.iter().any(|(k, _)| k == name)
    }

    /// The last value given for `--name`.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.flags
            .iter()
            .rev()
            .find(|(k, _)| k == name)
            .and_then(|(_, v)| v.as_deref())
    }

    /// Every value given for `--name`, in order.
    pub fn all(&self, name: &str) -> Vec<&str> {
        self.flags
            .iter()
            .filter(|(k, _)| k == name)
            .filter_map(|(_, v)| v.as_deref())
            .collect()
    }

    /// The names of flags not in `known`, to refuse a typo instead of ignoring it.
    pub fn unknown(&self, known: &[&str]) -> Option<String> {
        self.flags
            .iter()
            .map(|(k, _)| k.as_str())
            .find(|k| !known.contains(k))
            .map(str::to_string)
    }

    /// A number flag.
    pub fn number(&self, name: &str) -> Result<Option<u64>> {
        match self.get(name) {
            None => Ok(None),
            Some(v) => {
                v.trim().parse::<u64>().map(Some).map_err(|_| {
                    KitError::User(format!("--{name} takes a whole number, not {v:?}"))
                })
            }
        }
    }
}

/// Split one line the way a shell would: spaces separate words, `'...'` is literal, `"..."` allows
/// `\"` and `\\`, a backslash outside quotes escapes the next character, and `#` at the start of a
/// word starts a comment.
pub fn split_line(line: &str) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut started = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => {
                if started {
                    out.push(std::mem::take(&mut cur));
                    started = false;
                }
            }
            '#' if !started => break,
            '\'' => {
                started = true;
                loop {
                    match chars.next() {
                        Some('\'') => break,
                        Some(ch) => cur.push(ch),
                        None => return Err(unclosed('\'')),
                    }
                }
            }
            '"' => {
                started = true;
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\\') => match chars.peek().copied() {
                            Some(n @ ('"' | '\\' | '$')) => {
                                cur.push(n);
                                chars.next();
                            }
                            _ => cur.push('\\'),
                        },
                        Some(ch) => cur.push(ch),
                        None => return Err(unclosed('"')),
                    }
                }
            }
            '\\' => {
                started = true;
                match chars.next() {
                    Some(n) => cur.push(n),
                    None => cur.push('\\'),
                }
            }
            other => {
                started = true;
                cur.push(other);
            }
        }
    }
    if started {
        out.push(cur);
    }
    Ok(out)
}

/// The error for a quote that is never closed in a line.
fn unclosed(q: char) -> KitError {
    KitError::User(format!(
        "a {q} was opened and never closed in this line (put long or odd text in a file and use --file)"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn flags_values_and_positionals() {
        let a = Args::parse(&v(&[
            "KAK-6", "--kind", "resolved", "--yes", "--ac=a b", "--ac", "c", "-x",
        ]))
        .unwrap();
        assert_eq!(a.pos, v(&["KAK-6", "-x"]));
        assert_eq!(a.get("kind"), Some("resolved"));
        assert!(a.has("yes"));
        assert_eq!(a.all("ac"), vec!["a b", "c"]);
    }

    #[test]
    fn a_flag_without_value_says_how_to_fix_it() {
        let e = Args::parse(&v(&["x", "--kind"])).unwrap_err();
        assert_eq!(e.exit_code(), 2);
        assert!(e.to_string().contains("--kind needs a value"), "{e}");
    }

    #[test]
    fn double_dash_ends_flags() {
        let a = Args::parse(&v(&["--", "--not-a-flag"])).unwrap();
        assert_eq!(a.pos, v(&["--not-a-flag"]));
    }

    #[test]
    fn numbers_are_checked() {
        let a = Args::parse(&v(&["--limit", "x"])).unwrap();
        assert!(a.number("limit").is_err());
        assert_eq!(
            Args::parse(&v(&["--limit", "7"]))
                .unwrap()
                .number("limit")
                .unwrap(),
            Some(7)
        );
    }

    #[test]
    fn splitter_handles_quotes_escapes_and_comments() {
        assert_eq!(
            split_line("log KAK-6 add \"it's \\\"ok\\\"\" 'a b' # tail").unwrap(),
            v(&["log", "KAK-6", "add", "it's \"ok\"", "a b"])
        );
        assert_eq!(split_line("a\\ b c#d").unwrap(), v(&["a b", "c#d"]));
        assert_eq!(split_line("  ").unwrap(), Vec::<String>::new());
        assert_eq!(split_line("x ''").unwrap(), v(&["x", ""]));
        assert!(split_line("x 'open").is_err());
    }
}
