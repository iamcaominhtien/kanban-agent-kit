//! The `no-attribution` hook: refuse a `git commit` or `gh pr` command that signs the commit or
//! credits Claude (`Co-Authored-By`, "Generated with Claude Code", `Signed-off-by`, `-S`, `-s`),
//! and a git command whose commit git would record under Claude's identity ([`identity`]).
//!
//! It only reads: the command line Claude Code is about to run, the message file it names and what
//! `git var`, `git config --get` and `git log` print. When something is found it answers with a
//! deny decision. Input it cannot read is allowed. It is not a shell: a command built in a script,
//! an alias or a variable is not seen. Known gaps: `~` in a `cd`, a subshell's `cd` is not undone,
//! `((...))` read as a here-document, the message of a `git merge`, `git tag`, `gh pr comment`, a
//! message made by `$(printf ...)`, a commit inside `$(...)`, the authors a `rebase` or `am` replays, a
//! command that moves git's config (`HOME=`, `GIT_CONFIG_GLOBAL=`), and the co-author GitHub adds when it squashes a pull request
//! that holds commits already made by Claude.
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod identity;
use identity::Making;

/// Most bytes read from a message file named by `-F` or `--body-file`.
const MAX_FILE: u64 = 64 * 1024;

/// How many `sh -c '...'` levels are looked into.
const MAX_DEPTH: u8 = 3;

/// How many `$(` may nest before the rest of the line is taken as one word (stack safety).
const MAX_NESTING: usize = 200;

/// `git commit` options that take a value in the next word (the value is not a flag).
const COMMIT_VALUE_OPTS: [&str; 11] = [
    "--message",
    "--reuse-message",
    "--reedit-message",
    "--trailer",
    "--author",
    "--template",
    "--fixup",
    "--squash",
    "--cleanup",
    "--date",
    "--pathspec-from-file",
];

/// Handle one `PreToolUse` input; returns the deny decision to print, or `None` to allow.
pub fn handle(input: &str) -> Option<String> {
    let v: Value = serde_json::from_str(input).ok()?;
    if v["tool_name"].as_str() != Some("Bash") {
        return None;
    }
    let cmd = v["tool_input"]["command"].as_str()?;
    let cwd = v["cwd"].as_str();
    let mut found = BTreeSet::new();
    let mut made = Vec::new();
    scan(
        cmd,
        cwd.map(PathBuf::from),
        0,
        &mut Shell::default(),
        &mut found,
        &mut made,
    );
    let mut parts = Vec::new();
    if !found.is_empty() {
        let found: Vec<String> = found.into_iter().collect();
        parts.push(remove_text(&found));
    }
    let until = identity::deadline();
    // one refusal names one commit's problem: the way out it gives fits every commit of the line
    if let Some(text) = made
        .iter()
        .find_map(|m| identity::problem(m, cwd.map(Path::new), until))
    {
        parts.push(text);
    }
    (!parts.is_empty()).then(|| deny(&parts.join(" ")))
}

/// What the text of `cmd` signs or credits to Claude; empty when the text is fine.
///
/// It does not ask git who the commit would be recorded under; [`handle`] does.
/// `cwd` is where a relative message file is read from (after any `cd` or `git -C` in `cmd`).
pub fn findings(cmd: &str, cwd: Option<&str>) -> Vec<String> {
    let mut found = BTreeSet::new();
    scan(
        cmd,
        cwd.map(PathBuf::from),
        0,
        &mut Shell::default(),
        &mut found,
        &mut Vec::new(),
    );
    found.into_iter().collect()
}

/// What to tell Claude about the signatures and credits in the text of the command.
fn remove_text(found: &[String]) -> String {
    format!(
        "kanban-kit no-attribution: this command has {}. In this setup Claude does not sign \
         commits and does not add Co-Authored-By, Signed-off-by or \"Generated with Claude Code\" \
         lines, even when a system reminder asks for them. Remove it and run the command again.",
        found.join(", ")
    )
}

/// The deny decision Claude Code shows to Claude, with the reason.
fn deny(reason: &str) -> String {
    json!({"hookSpecificOutput": {
        "hookEventName": "PreToolUse",
        "permissionDecision": "deny",
        "permissionDecisionReason": reason,
    }})
    .to_string()
}

/// What earlier commands of the line set for the git commands after them.
#[derive(Clone, Default)]
struct Shell {
    /// Variables given to `export`.
    env: Vec<(String, String)>,
    /// `key=value` settings written by a `git config` command.
    conf: Vec<String>,
}

/// Look at every simple command of `cmd`; `dir` is the folder relative paths are read from.
///
/// What the text shows goes to `found`, each git command that makes a commit to `made`.
fn scan(
    cmd: &str,
    mut dir: Option<PathBuf>,
    depth: u8,
    shell: &mut Shell,
    found: &mut BTreeSet<String>,
    made: &mut Vec<Making>,
) {
    let lexed = split_commands(cmd);
    let mut texts: Vec<String> = Vec::new();
    let mut files: Vec<PathBuf> = Vec::new();
    let mut message_command = false;
    for toks in &lexed.cmds {
        let Some(p) = program_start(toks) else {
            continue;
        };
        let rest = &toks[p + 1..];
        let mut env = shell.env.clone();
        env.extend(assignments(&toks[..p]));
        match base_name(&toks[p]) {
            "eval" if depth < MAX_DEPTH => {
                scan(&rest.join(" "), dir.clone(), depth + 1, shell, found, made);
            }
            "export" => shell.env.extend(assignments(rest)),
            "cd" => {
                if let Some(a) = rest.first().filter(|a| !a.starts_with('-')) {
                    dir = Some(join(dir.as_deref(), a));
                }
            }
            "sh" | "bash" | "zsh" | "dash" if depth < MAX_DEPTH => {
                if let Some(k) = rest
                    .iter()
                    .position(|t| t.starts_with('-') && !t.starts_with("--") && t.contains('c'))
                {
                    if let Some(inner) = rest.get(k + 1) {
                        let mut sub = Shell {
                            env,
                            conf: shell.conf.clone(),
                        };
                        scan(inner, dir.clone(), depth + 1, &mut sub, found, made);
                    }
                }
            }
            "git" => {
                let Some(git) = git_command(rest, found) else {
                    continue;
                };
                let d = git
                    .dir
                    .map(|g| join(dir.as_deref(), &g))
                    .or_else(|| dir.clone());
                if git.sub == "commit" {
                    message_command = true;
                    let mut names = Vec::new();
                    commit_flags(&git.args, found, &mut names);
                    files.extend(names.iter().map(|n| join(d.as_deref(), n)));
                    push_texts(&git.args, &mut texts);
                }
                if git.sub == "config" {
                    shell.conf.extend(identity::config_write(&git.args));
                } else if identity::makes_commit(&git.sub, &git.args) {
                    made.push(Making {
                        sub: git.sub,
                        args: git.args,
                        git_dir: git.git_dir.map(|g| join(d.as_deref(), &g)),
                        dir: d,
                        env,
                        conf: git.conf,
                        written: shell.conf.clone(),
                    });
                }
            }
            "gh" => {
                if let Some(args) = gh_pr_args(rest) {
                    message_command = true;
                    let mut names = Vec::new();
                    body_files(&args, &mut names);
                    files.extend(names.iter().map(|n| join(dir.as_deref(), n)));
                    push_texts(&args, &mut texts);
                } else if let Some((api_texts, api_files)) = gh_api(rest) {
                    message_command = true;
                    texts.extend(api_texts);
                    files.extend(api_files.iter().map(|f| join(dir.as_deref(), f)));
                }
            }
            _ => {}
        }
    }
    if message_command {
        // a message written by `cat > f <<EOF` in the same line is in a here-document body
        texts.extend(lexed.heredocs);
        scan_text(&texts.join("\n"), found);
        for f in files {
            if let Some(t) = read_message_file(&f) {
                scan_text(&t, found);
            }
        }
    }
}

/// Add what `text` says on a line of its own: a trailer or the "Generated with" line.
///
/// A line that only talks about them ("the hook refuses a Co-Authored-By: trailer") is no match.
fn scan_text(text: &str, found: &mut BTreeSet<String>) {
    for line in text.lines() {
        let l = line.trim_start().to_lowercase();
        if l.starts_with("co-authored-by:") {
            found.insert("a Co-Authored-By trailer".to_string());
        }
        if l.starts_with("signed-off-by:") {
            found.insert("a Signed-off-by trailer".to_string());
        }
        // only spaces, emoji and bold marks may come before it, and only a link or marks after it:
        // `- "Generated with Claude Code" lines are refused` is a sentence about it
        let g: String = l
            .trim_start_matches(|c: char| {
                c.is_whitespace() || c == '*' || c == '_' || !c.is_ascii()
            })
            .chars()
            .filter(|c| !matches!(c, '[' | ']'))
            .collect();
        if let Some(after) = g.strip_prefix("generated with claude code") {
            let after =
                after.trim_start_matches(|c: char| c.is_whitespace() || c == '*' || c == '_');
            if after.is_empty() || after.starts_with('(') {
                found.insert("a \"Generated with Claude Code\" line".to_string());
            }
        }
    }
}

/// Words that are text a message can hold; `--body=x` also gives `x`.
fn push_texts(args: &[String], texts: &mut Vec<String>) {
    for a in args {
        texts.push(a.clone());
        if a.starts_with('-') {
            if let Some((_, v)) = a.split_once('=') {
                texts.push(v.to_string());
            }
        }
    }
}

/// Read a message file (at most [`MAX_FILE`] bytes); `-` and unreadable files give `None`.
fn read_message_file(path: &Path) -> Option<String> {
    use std::io::Read;
    if path.as_os_str().is_empty() || path == Path::new("-") {
        return None;
    }
    let mut buf = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(MAX_FILE)
        .read_to_end(&mut buf)
        .ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

/// `p` below `base` (or `p` alone when it is absolute or there is no base).
fn join(base: Option<&Path>, p: &str) -> PathBuf {
    match base {
        Some(b) => b.join(p),
        None => PathBuf::from(p),
    }
}

/// The last path part of a program word (`/usr/bin/git` gives `git`).
fn base_name(t: &str) -> &str {
    t.rsplit('/').next().unwrap_or(t)
}

/// Is `t` a `NAME=value` word that sets a variable for the command after it?
fn is_assignment(t: &str) -> bool {
    match t.split_once('=') {
        Some((k, _)) => {
            !k.is_empty()
                && !k.starts_with(|c: char| c.is_ascii_digit())
                && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        }
        None => false,
    }
}

/// The `NAME=value` words of `toks`.
fn assignments(toks: &[String]) -> impl Iterator<Item = (String, String)> + '_ {
    toks.iter()
        .filter(|t| is_assignment(t))
        .filter_map(|t| t.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
}

/// The index of the program word, after `FOO=1`, `env`, `command`, `sudo` and the like.
fn program_start(toks: &[String]) -> Option<usize> {
    let mut i = 0;
    while i < toks.len() {
        let t = toks[i].as_str();
        if is_assignment(t)
            || matches!(
                t,
                "if" | "then" | "elif" | "else" | "do" | "while" | "until" | "!" | "{"
            )
        {
            i += 1;
        } else if matches!(
            t,
            "command" | "builtin" | "exec" | "time" | "nohup" | "sudo" | "env" | "nice" | "xargs"
        ) {
            i += 1;
            while i < toks.len() && toks[i].starts_with('-') {
                // an option that takes a value (`sudo -u me`, `env -u NAME`)
                let takes = matches!(t, "sudo" | "env")
                    && matches!(
                        toks[i].as_str(),
                        "-u" | "-g" | "-h" | "-p" | "-C" | "-D" | "-R"
                    );
                i += if takes { 2 } else { 1 };
            }
        } else if t == "timeout" {
            i += 1;
            while i < toks.len() && toks[i].starts_with('-') {
                i += if matches!(toks[i].as_str(), "-k" | "-s") {
                    2
                } else {
                    1
                };
            }
            i += 1; // the duration
        } else {
            return Some(i);
        }
    }
    None
}

/// A `git [options] <subcommand> ...` command, taken apart.
struct GitCommand {
    /// The subcommand (`commit`).
    sub: String,
    /// The words after the subcommand.
    args: Vec<String>,
    /// The folder given with `-C`.
    dir: Option<String>,
    /// The repository given with `--git-dir`.
    git_dir: Option<String>,
    /// The `key=value` settings given with `-c`.
    conf: Vec<String>,
}

/// Take a git command apart (`rest` is what follows `git`); notes `commit.gpgsign=true` for a commit.
fn git_command(rest: &[String], found: &mut BTreeSet<String>) -> Option<GitCommand> {
    let mut dir: Option<String> = None;
    let mut git_dir: Option<String> = None;
    let mut conf: Vec<String> = Vec::new();
    let mut i = 0;
    while i < rest.len() {
        let t = rest[i].as_str();
        match t {
            "-C" => {
                if let Some(d) = rest.get(i + 1) {
                    dir = Some(match dir {
                        Some(prev) => join(Some(Path::new(&prev)), d).to_string_lossy().into(),
                        None => d.clone(),
                    });
                }
                i += 2;
            }
            "--git-dir" => {
                git_dir = rest.get(i + 1).cloned();
                i += 2;
            }
            "--work-tree" | "--namespace" | "--exec-path" => i += 2,
            "-c" => {
                conf.extend(rest.get(i + 1).cloned());
                i += 2;
            }
            _ if t.starts_with('-') => {
                if let Some(g) = t.strip_prefix("--git-dir=") {
                    git_dir = Some(g.to_string());
                }
                i += 1;
            }
            sub => {
                if sub == "commit" && conf.iter().any(|kv| turns_signing_on(kv)) {
                    found.insert("commit.gpgsign turned on".to_string());
                }
                return Some(GitCommand {
                    sub: sub.to_string(),
                    args: rest[i + 1..].to_vec(),
                    dir,
                    git_dir,
                    conf,
                });
            }
        }
    }
    None
}

/// Does this `-c` setting switch commit signing on?
fn turns_signing_on(kv: &str) -> bool {
    let kv = kv.to_lowercase();
    match kv.strip_prefix("commit.gpgsign") {
        Some("") => true, // a key with no value means true
        Some(v) => v
            .strip_prefix('=')
            .is_some_and(|v| matches!(v, "true" | "1" | "yes" | "on")),
        None => false,
    }
}

/// The arguments after `pr create`, `pr edit` or `pr merge` (`rest` is what follows `gh`).
fn gh_pr_args(rest: &[String]) -> Option<Vec<String>> {
    let (words, i) = gh_words(rest, 2);
    match words.as_slice() {
        ["pr", "create" | "edit" | "merge"] => Some(rest[i..].to_vec()),
        _ => None,
    }
}

/// Take the text or the `@file` of a `key=value` field of `gh api` when `key` is a message field.
fn api_field(kv: &str, texts: &mut Vec<String>, files: &mut Vec<String>) {
    if let Some((k, v)) = kv.split_once('=') {
        if matches!(
            k,
            "body" | "title" | "message" | "description" | "commit_title" | "commit_message"
        ) {
            match v.strip_prefix('@') {
                Some(f) => files.push(f.to_string()),
                None => texts.push(v.to_string()),
            }
        }
    }
}

/// For `gh api <path>` on a pull request or issue endpoint: the text of its `body`, `title` and
/// `message` fields, and the files named by `body=@file` or `--input`.
fn gh_api(rest: &[String]) -> Option<(Vec<String>, Vec<String>)> {
    let mut i = 0;
    let mut words: Vec<&str> = Vec::new();
    let mut texts = Vec::new();
    let mut files = Vec::new();
    while i < rest.len() {
        let t = rest[i].as_str();
        i += 1;
        match t {
            "-f" | "-F" | "--field" | "--raw-field" => {
                if let Some(kv) = rest.get(i) {
                    api_field(kv, &mut texts, &mut files);
                }
                i += 1;
            }
            "-R" | "--repo" | "--hostname" | "-X" | "--method" | "-H" | "--header" | "--jq"
            | "-q" | "-t" | "--template" | "--cache" | "-p" | "--preview" => i += 1,
            "--input" => {
                files.extend(rest.get(i).cloned());
                i += 1;
            }
            _ if t.starts_with('-') => {
                if let Some(kv) = t
                    .strip_prefix("--field=")
                    .or_else(|| t.strip_prefix("--raw-field="))
                {
                    api_field(kv, &mut texts, &mut files);
                }
            }
            _ => words.push(t),
        }
    }
    match words.as_slice() {
        ["api", path, ..] if path.contains("/pulls") || path.contains("/issues") => {
            Some((texts, files))
        }
        _ => None,
    }
}

/// The first `n` words of a `gh` command that are not options, and the index after them.
fn gh_words(rest: &[String], n: usize) -> (Vec<&str>, usize) {
    let mut i = 0;
    let mut words = Vec::new();
    while i < rest.len() && words.len() < n {
        let t = rest[i].as_str();
        if matches!(
            t,
            "-R" | "--repo" | "--hostname" | "-X" | "--method" | "-H" | "--header"
        ) {
            i += 2;
        } else if t.starts_with('-') {
            i += 1;
        } else {
            words.push(t);
            i += 1;
        }
    }
    (words, i.min(rest.len()))
}

/// Read the flags of a `git commit`: signing and sign-off flags; message file names go to `files`.
fn commit_flags(args: &[String], found: &mut BTreeSet<String>, files: &mut Vec<String>) {
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        i += 1;
        if a == "--" {
            break;
        }
        if a == "--gpg-sign" || a.starts_with("--gpg-sign=") {
            found.insert("a signed commit (--gpg-sign)".to_string());
        } else if a == "--signoff" {
            found.insert("a sign-off (--signoff)".to_string());
        } else if a == "--file" {
            files.extend(args.get(i).cloned());
            i += 1;
        } else if let Some(p) = a.strip_prefix("--file=") {
            files.push(p.to_string());
        } else if COMMIT_VALUE_OPTS.contains(&a) {
            i += 1;
        } else if a.starts_with('-') && !a.starts_with("--") {
            i += short_cluster(&a[1..], args.get(i), found, files);
        }
    }
}

/// Read a cluster of short flags (`-am`, `-sS`); returns how many following words it used.
fn short_cluster(
    flags: &str,
    next: Option<&String>,
    found: &mut BTreeSet<String>,
    files: &mut Vec<String>,
) -> usize {
    for (pos, c) in flags.char_indices() {
        match c {
            'S' => {
                found.insert("a signed commit (-S)".to_string());
                return 0; // the rest is the key id
            }
            's' => {
                found.insert("a sign-off (-s)".to_string());
            }
            'u' => return 0, // the rest is the optional mode
            'm' | 'F' | 'C' | 'c' | 't' => {
                let rest = &flags[pos + c.len_utf8()..];
                if c == 'F' {
                    if rest.is_empty() {
                        files.extend(next.cloned());
                    } else {
                        files.push(rest.to_string());
                    }
                }
                return usize::from(rest.is_empty());
            }
            _ => {}
        }
    }
    0
}

/// Read the message files a `gh pr` command names (`--body-file`, `-F`).
fn body_files(args: &[String], files: &mut Vec<String>) {
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        i += 1;
        if a == "--body-file" || a == "-F" {
            files.extend(args.get(i).cloned());
            i += 1;
        } else if let Some(p) = a.strip_prefix("--body-file=") {
            files.push(p.to_string());
        }
    }
}

/// A command line cut into simple commands of words, and the here-document bodies it holds.
struct Lexed {
    /// The simple commands, each a list of words with quotes removed.
    cmds: Vec<Vec<String>>,
    /// The text of each here-document at the top level of the line.
    heredocs: Vec<String>,
}

/// Split a shell command line into simple commands of words, quotes removed.
///
/// It is not a full shell: it knows quotes, backslashes, `$( )` and backticks (kept whole inside
/// a word), `;` `&` `|` `(` `)` and newlines as separators, comments and here-documents.
/// That is enough to tell which words are the flags of a `git` or `gh` command.
fn split_commands(cmd: &str) -> Lexed {
    let chars: Vec<char> = cmd.chars().collect();
    let mut out = Lexed {
        cmds: Vec::new(),
        heredocs: Vec::new(),
    };
    let mut toks: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut has = false;
    let mut heredoc: Option<String> = None;
    let mut i = 0;
    let end_tok = |cur: &mut String, has: &mut bool, toks: &mut Vec<String>| {
        if *has {
            toks.push(std::mem::take(cur));
            *has = false;
        }
    };
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\'' => {
                has = true;
                i += 1;
                while i < chars.len() && chars[i] != '\'' {
                    cur.push(chars[i]);
                    i += 1;
                }
                i += 1;
            }
            '"' => {
                has = true;
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    if chars[i] == '\\' && i + 1 < chars.len() {
                        let n = chars[i + 1];
                        if matches!(n, '"' | '\\' | '$' | '`') {
                            cur.push(n);
                            i += 2;
                            continue;
                        }
                    }
                    if let Some(j) = substitution_end(&chars, i, 0) {
                        cur.extend(&chars[i..j]);
                        i = j;
                        continue;
                    }
                    cur.push(chars[i]);
                    i += 1;
                }
                i += 1;
            }
            '$' | '`' if substitution_end(&chars, i, 0).is_some() => {
                let j = substitution_end(&chars, i, 0).unwrap_or(i + 1);
                has = true;
                cur.extend(&chars[i..j]);
                i = j;
            }
            '\\' => {
                if i + 1 < chars.len() {
                    if chars[i + 1] != '\n' {
                        has = true;
                        cur.push(chars[i + 1]);
                    }
                    i += 2;
                } else {
                    i += 1;
                }
            }
            ' ' | '\t' => {
                end_tok(&mut cur, &mut has, &mut toks);
                i += 1;
            }
            '#' if !has => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            '<' if chars.get(i + 1) == Some(&'<') && chars.get(i + 2) != Some(&'<') => {
                end_tok(&mut cur, &mut has, &mut toks);
                i += 2;
                heredoc = Some(read_delimiter(&chars, &mut i));
            }
            '\n' | ';' | '&' | '|' | '(' | ')' => {
                end_tok(&mut cur, &mut has, &mut toks);
                if !toks.is_empty() {
                    out.cmds.push(std::mem::take(&mut toks));
                }
                i += 1;
                if c == '\n' {
                    if let Some(d) = heredoc.take() {
                        let (end, body) = skip_heredoc(&chars, i, &d);
                        out.heredocs.push(body);
                        i = end;
                    }
                }
            }
            _ => {
                has = true;
                cur.push(c);
                i += 1;
            }
        }
    }
    end_tok(&mut cur, &mut has, &mut toks);
    if !toks.is_empty() {
        out.cmds.push(toks);
    }
    out
}

/// If a command substitution (`$(...)`, `$((...))` or backticks) starts at `i`, the index after it.
fn substitution_end(chars: &[char], i: usize, level: usize) -> Option<usize> {
    match chars[i] {
        '$' if chars.get(i + 1) == Some(&'(') => Some(skip_parens(chars, i + 2, level + 1)),
        '`' => {
            let mut j = i + 1;
            while j < chars.len() && chars[j] != '`' {
                j += if chars[j] == '\\' { 2 } else { 1 };
            }
            Some((j + 1).min(chars.len()))
        }
        _ => None,
    }
}

/// The index after the `)` that closes a `(` already read, skipping quotes and here-documents.
fn skip_parens(chars: &[char], from: usize, level: usize) -> usize {
    if level > MAX_NESTING {
        return chars.len(); // too deep to be a real command: treat the rest as one word
    }
    let mut i = from;
    let mut depth = 1usize;
    let mut heredoc: Option<String> = None;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 2,
            '\'' => {
                i += 1;
                while i < chars.len() && chars[i] != '\'' {
                    i += 1;
                }
                i += 1;
            }
            '"' => {
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    if chars[i] == '\\' {
                        i += 2;
                    } else if let Some(j) = substitution_end(chars, i, level) {
                        i = j;
                    } else {
                        i += 1;
                    }
                }
                i += 1;
            }
            '(' => {
                depth += 1;
                i += 1;
            }
            ')' => {
                depth -= 1;
                i += 1;
                if depth == 0 {
                    return i;
                }
            }
            '<' if chars.get(i + 1) == Some(&'<') && chars.get(i + 2) != Some(&'<') => {
                i += 2;
                heredoc = Some(read_delimiter(chars, &mut i));
            }
            '\n' => {
                i += 1;
                if let Some(d) = heredoc.take() {
                    i = skip_heredoc(chars, i, &d).0;
                }
            }
            _ => i += 1,
        }
    }
    chars.len()
}

/// Read the word after `<<` (and an optional `-`) with its quotes removed; moves `i` past it.
fn read_delimiter(chars: &[char], i: &mut usize) -> String {
    if chars.get(*i) == Some(&'-') {
        *i += 1;
    }
    while matches!(chars.get(*i), Some(' ' | '\t')) {
        *i += 1;
    }
    let mut delim = String::new();
    while *i < chars.len() && !chars[*i].is_whitespace() && !";&|()".contains(chars[*i]) {
        if !matches!(chars[*i], '\'' | '"' | '\\') {
            delim.push(chars[*i]);
        }
        *i += 1;
    }
    delim
}

/// The index after a here-document body that starts at `from` and ends at a line `delim`, and the body.
fn skip_heredoc(chars: &[char], from: usize, delim: &str) -> (usize, String) {
    let mut i = from;
    let mut body = String::new();
    while i < chars.len() {
        let mut j = i;
        while j < chars.len() && chars[j] != '\n' {
            j += 1;
        }
        let line: String = chars[i..j].iter().collect();
        i = (j + 1).min(chars.len());
        if line.trim() == delim {
            break;
        }
        body.push_str(&line);
        body.push('\n');
    }
    (i, body)
}
