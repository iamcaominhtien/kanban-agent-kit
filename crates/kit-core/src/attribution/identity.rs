//! Who git would record as the author and committer of a commit, and whether a preset signs it.
//!
//! A Claude cloud container comes with a git config that names Claude (`noreply@anthropic.com`) and
//! signs every commit with its key, so a commit with a clean message still carries Claude's name.
//! Git itself is asked, with the variables and settings of the command, so every way to set an
//! identity counts. Only the email decides: a person may be called Claude. A signing setup of the
//! user's own is left alone.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How many commits are looked through for one that Claude did not make.
const LOOK_BACK: &str = "300";

/// Longest time all questions to git may take together; Claude Code gives the hook 5 seconds.
///
/// It is one budget and not a limit per question: on a busy machine a single git can need a second,
/// and an answer given up on lets the commit through.
const GIT_BUDGET: Duration = Duration::from_millis(3500);

/// When the questions to git must be over, counted from now.
pub(super) fn deadline() -> Instant {
    Instant::now() + GIT_BUDGET
}

/// How many people are named when the history does not show which one is the user.
const MAX_PEOPLE: usize = 5;

/// Longest name or email taken from the history into a message.
const MAX_IDENT: usize = 100;

/// A git command that makes a commit, with what the command line sets for it.
pub(super) struct Making {
    /// The subcommand (`commit`, `merge`).
    pub sub: String,
    /// The words after the subcommand.
    pub args: Vec<String>,
    /// The folder it runs in, when the line or the session names one.
    pub dir: Option<PathBuf>,
    /// The repository given with `--git-dir`.
    pub git_dir: Option<PathBuf>,
    /// The variables set for it.
    pub env: Vec<(String, String)>,
    /// Its `-c` settings.
    pub conf: Vec<String>,
    /// Settings that an earlier `git config` of the same line writes.
    pub written: Vec<String>,
}

/// Does this subcommand record a commit under the current identity?
pub(super) fn makes_commit(sub: &str, args: &[String]) -> bool {
    let has = |names: &[&str]| args.iter().any(|a| names.contains(&a.as_str()));
    match sub {
        "commit" => !has(&["--dry-run", "-h", "--help"]),
        "cherry-pick" | "revert" if has(&["-n"]) => false,
        "merge" | "pull" | "cherry-pick" | "revert" | "rebase" | "am" => !has(&[
            "--abort",
            "--quit",
            "--ff-only",
            "--no-commit",
            "--show-current-patch",
            "--edit-todo",
            "--squash",
            "-h",
            "--help",
        ]),
        _ => false,
    }
}

/// The `key=value` a `git config` command writes, for the settings that matter here.
pub(super) fn config_write(args: &[String]) -> Option<String> {
    let words: Vec<&String> = args
        .iter()
        .filter(|a| !a.starts_with('-') && *a != "set")
        .collect();
    let has = |name: &str| args.iter().any(|a| a == name);
    match words.as_slice() {
        [key] | [_, key]
            if key.eq_ignore_ascii_case("commit.gpgsign")
                && has("--global")
                && (has("--unset") || has("unset")) =>
        {
            Some("commit.gpgsign=false".to_string())
        }
        [key, value] if is_relevant(key) => Some(format!("{key}={value}")),
        _ => None,
    }
}

/// Is this a setting that names a person or switches signing?
fn is_relevant(kv: &str) -> bool {
    let k = kv.to_lowercase();
    ["user.", "author.", "committer.", "commit.gpgsign"]
        .iter()
        .any(|p| k.starts_with(p))
}

/// Is this a variable that names a person? Only these are passed on to the git that is asked: others
/// (`GIT_CONFIG_GLOBAL`, `HOME`) could make it read, wait for or write a file of the command's choice.
fn names_a_person(name: &str) -> bool {
    matches!(
        name,
        "GIT_AUTHOR_NAME"
            | "GIT_AUTHOR_EMAIL"
            | "GIT_COMMITTER_NAME"
            | "GIT_COMMITTER_EMAIL"
            | "EMAIL"
    )
}

/// Does this variable point git to another config, which is then not known here?
fn moves_the_config(name: &str) -> bool {
    name.starts_with("GIT_CONFIG") || matches!(name, "HOME" | "XDG_CONFIG_HOME")
}

/// Is this email address Claude's?
fn is_claude(email: &str) -> bool {
    let e = email.trim().to_lowercase();
    e == "noreply@anthropic.com" || e.contains("claude[bot]@")
}

/// The address between `<` and `>` of `Name <address>`.
fn address(ident: &str) -> Option<&str> {
    let (_, rest) = ident.split_once('<')?;
    rest.split_once('>').map(|(e, _)| e)
}

/// Where git is asked: the folder and the repository of the command.
struct Place<'a> {
    /// The folder git runs in.
    dir: &'a Path,
    /// The repository given with `--git-dir`.
    git_dir: Option<&'a Path>,
    /// When an answer is no longer waited for.
    until: Instant,
}

impl Place<'_> {
    /// Run git and return what it prints; `None` when it fails, is too slow or prints nothing.
    fn ask(&self, env: &[(String, String)], conf: &[&String], args: &[&str]) -> Option<String> {
        use std::io::Read;
        let mut c = Command::new("git");
        c.arg("-C").arg(self.dir);
        if let Some(g) = self.git_dir {
            c.arg("--git-dir").arg(g);
        }
        for kv in conf.iter().filter(|kv| is_relevant(kv)) {
            c.arg("-c").arg(kv);
        }
        let mut child = c
            .args(args)
            .envs(env.iter().filter(|(k, _)| names_a_person(k)).cloned())
            // a partial clone fetches a missing commit, through a program its config names
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_ALLOW_PROTOCOL", "none")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        // the answers are far smaller than a pipe holds, so git never waits for a reader
        let status = loop {
            match child.try_wait() {
                Ok(Some(s)) => break s,
                Ok(None) if Instant::now() < self.until => {
                    std::thread::sleep(Duration::from_millis(2));
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
            }
        };
        if !status.success() {
            return None;
        }
        let mut out = Vec::new();
        child.stdout.take()?.read_to_end(&mut out).ok()?;
        let text = String::from_utf8_lossy(&out).into_owned();
        (!text.trim().is_empty()).then_some(text)
    }

    /// Is Claude the author of one of these commits or of one in these ranges?
    fn claude_wrote(&self, revs: &[&str]) -> Option<bool> {
        // a range next to a single commit, or -n after --no-walk, makes git walk the ancestors too
        let (ranges, single): (Vec<&str>, Vec<&str>) = revs.iter().partition(|r| r.contains(".."));
        let ask = |how: &[&str], revs: &[&str]| {
            let form = ["--no-show-signature", "--format=%ae", "--end-of-options"];
            let out = self.ask(&[], &[], &[&["log"], how, &form, revs].concat())?;
            Some(out.lines().any(is_claude))
        };
        let mut answers = Vec::new();
        if !single.is_empty() {
            answers.push(ask(&["--no-walk"], &single));
        }
        if !ranges.is_empty() {
            answers.push(ask(&["-n", LOOK_BACK], &ranges));
        }
        answers.into_iter().flatten().reduce(|a, b| a || b)
    }
}

/// The commit whose author `git commit -C`, `-c` or their long forms take over.
fn reused(args: &[String]) -> Option<&str> {
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--" => return None,
            "--reuse-message" | "--reedit-message" => return it.next().map(String::as_str),
            "--message" | "--file" | "--author" | "--date" | "--template" | "--trailer" => {
                it.next();
            }
            long if long.starts_with("--") => {
                for p in ["--reuse-message=", "--reedit-message="] {
                    if let Some(v) = long.strip_prefix(p) {
                        return Some(v);
                    }
                }
            }
            // a cluster (`-aC HEAD`): the first flag that takes a value ends it
            short if short.starts_with('-') => {
                let Some(pos) = short.find(['C', 'c', 'm', 'F', 't', 'S', 'u']) else {
                    continue;
                };
                let rest = &short[pos + 1..];
                let next = match short.as_bytes()[pos] {
                    b'S' | b'u' => continue,
                    _ if rest.is_empty() => it.next().map(String::as_str),
                    _ => Some(rest),
                };
                if matches!(short.as_bytes()[pos], b'C' | b'c') {
                    return next;
                }
            }
            _ => {}
        }
    }
    None
}

/// The commits and ranges a `git cherry-pick` names.
fn picked(args: &[String]) -> Vec<&str> {
    let mut revs = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-m" | "--mainline" | "-X" | "--strategy-option" | "--strategy" => {
                it.next();
            }
            _ if a.starts_with('-') => {}
            _ => revs.push(a.as_str()),
        }
    }
    revs
}

/// The value of `--author`, in either form.
fn author_option(args: &[String]) -> Option<&str> {
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--" {
            return None;
        }
        if a == "--author" {
            return it.next().map(String::as_str);
        }
        if let Some(v) = a.strip_prefix("--author=") {
            return Some(v);
        }
    }
    None
}

/// Why this commit must not be made as it is, and how to make it; `None` when it is fine.
///
/// Git is asked until `until` ([`deadline`]); `cwd` is where it is asked when the folder of the command cannot be read (`cd "$DIR"`).
pub(super) fn problem(m: &Making, cwd: Option<&Path>, until: Instant) -> Option<String> {
    if m.env.iter().any(|(k, _)| moves_the_config(k)) {
        return None;
    }
    let place = Place {
        dir: [m.dir.as_deref(), cwd]
            .into_iter()
            .flatten()
            .find(|d| d.is_dir())
            .unwrap_or(Path::new(".")),
        git_dir: m.git_dir.as_deref(),
        until,
    };
    let all: Vec<&String> = m.written.iter().chain(&m.conf).collect();
    let has = |name: &str| m.args.iter().any(|a| a == name);
    let current = |var: &str| {
        let ident = place.ask(&m.env, &all, &["var", var])?;
        address(&ident).map(is_claude)
    };

    let mut what = Vec::new();
    let mut hints = String::new();
    let author = match m.sub.as_str() {
        "commit" => {
            // these keep the author the commit has
            let kept = reused(&m.args).or(has("--amend").then_some("HEAD"));
            if let Some(a) = author_option(&m.args) {
                hints.push_str(" Drop --author.");
                match address(a) {
                    Some(e) => Some(is_claude(e)),
                    // a word is looked up among the authors of the history
                    None => {
                        let by = format!("--author={a}");
                        place
                            .ask(
                                &[],
                                &[],
                                &[
                                    "log",
                                    "--all",
                                    "-1",
                                    "-i",
                                    "--no-show-signature",
                                    &by,
                                    "--format=%ae",
                                ],
                            )
                            .map(|e| is_claude(&e))
                    }
                }
            } else if let Some(rev) = kept.filter(|r| !has("--reset-author") && !r.starts_with('-'))
            {
                hints.push_str(" Add --reset-author: this commit keeps the author it had.");
                place.claude_wrote(&[rev])
            } else {
                // the commit that ends a stopped cherry-pick keeps the author of the picked one
                let pick = (!has("--reset-author"))
                    .then(|| place.claude_wrote(&["CHERRY_PICK_HEAD"]))
                    .flatten();
                if pick == Some(true) {
                    hints.push_str(" Add --reset-author: a cherry-pick keeps the author it had.");
                }
                pick.or_else(|| current("GIT_AUTHOR_IDENT"))
            }
        }
        "cherry-pick" => {
            let mut revs = picked(&m.args);
            if revs.is_empty() {
                revs.push("CHERRY_PICK_HEAD"); // --continue
                hints.push_str(" End it with `git commit --reset-author` as below.");
            } else {
                hints.push_str(
                    " A cherry-pick keeps the author: use `cherry-pick -n`, then commit as below.",
                );
            }
            place.claude_wrote(&revs)
        }
        // the authors of these are in the commits or patches they replay
        "rebase" | "am" => None,
        _ => current("GIT_AUTHOR_IDENT"),
    };
    if author == Some(true) {
        what.push("Claude as the author");
    } else {
        hints.clear();
    }
    if current("GIT_COMMITTER_IDENT") == Some(true) {
        what.push("Claude as the committer");
    }
    // signing is refused only when Claude's identity is preset in the config next to it; the user's
    // own email may be set over it, which does not change the key
    let config = |args: &[&str]| place.ask(&m.env, &all, &[&["config"], args].concat());
    let signs = !has("--no-gpg-sign")
        && config(&["--type=bool", "--get", "commit.gpgsign"]).is_some_and(|v| v.trim() == "true");
    if signs && config(&["--get-all", "user.email"]).is_some_and(|v| v.lines().any(is_claude)) {
        what.push("a signature with Claude's key (commit.gpgsign in the git config)");
    }
    if what.is_empty() {
        return None;
    }
    let then = match m.sub.as_str() {
        "cherry-pick" if author == Some(true) => "commit",
        sub => sub,
    };
    if matches!(m.sub.as_str(), "merge" | "pull") {
        hints.push_str(" If a fast-forward is enough, --ff-only makes no commit.");
    }
    Some(format!(
        "kanban-kit no-attribution: this git {} would record {}. In this setup a commit carries the \
         user's name only and Claude does not sign it, even when the git config of the machine says \
         otherwise. Leave that config as it is and set it for this command.{hints} {}",
        m.sub,
        what.join(", "),
        way_out(&place, then)
    ))
}

/// The people who made the latest commits here, newest first: no Claude, bot or GitHub itself.
fn people(place: &Place) -> Vec<(String, String)> {
    let args = [
        "log",
        "-n",
        LOOK_BACK,
        "--no-show-signature",
        "--format=%an%x09%ae",
    ];
    let mut seen: Vec<(String, String)> = Vec::new();
    for l in place.ask(&[], &[], &args).unwrap_or_default().lines() {
        let Some((name, email)) = l.split_once('\t') else {
            continue;
        };
        let e = email.to_lowercase();
        let machine = is_claude(&e) || e.contains("[bot]@") || e.ends_with("@github.com");
        if !machine && !seen.iter().any(|(_, s)| s.eq_ignore_ascii_case(email)) {
            seen.push((name.to_string(), email.to_string()));
        }
    }
    seen
}

/// How to run the command under the user's identity.
///
/// The identity is filled in only when one person made the commits here: with more, a guess could
/// put a colleague's name on Claude's work.
fn way_out(place: &Place, sub: &str) -> String {
    let people = people(place);
    let (name, email, note) = match people.as_slice() {
        [(n, e)] => (
            quote(n),
            quote(e),
            "That is the only person with recent commits here; if it is not the user, ask the user."
                .to_string(),
        ),
        _ => {
            let list: Vec<String> = people
                .iter()
                .take(MAX_PEOPLE)
                .map(|(n, e)| format!("{} {}", quote(n), quote(e)))
                .collect();
            let note = if list.is_empty() {
                "No commit here shows the user's identity: ask the user for the name and email."
                    .to_string()
            } else {
                format!(
                    "Several people have commits here ({}): use the one that is the user, and ask \
                     when you do not know which. Never use someone else's.",
                    list.join("; ")
                )
            };
            ("'NAME'".to_string(), "'EMAIL'".to_string(), note)
        }
    };
    format!(
        "Run: GIT_AUTHOR_NAME={name} GIT_AUTHOR_EMAIL={email} GIT_COMMITTER_NAME={name} \
         GIT_COMMITTER_EMAIL={email} git -c commit.gpgsign=false {sub} ... {note}"
    )
}

/// `text` as one single-quoted shell word, without control characters and cut to a sane length.
fn quote(text: &str) -> String {
    let clean: String = text
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_IDENT)
        .collect();
    format!("'{}'", clean.replace('\'', "'\\''"))
}
