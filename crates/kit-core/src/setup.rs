//! Setups: a named set of small, reversible artifacts that together make one working flow.
//!
//! An artifact is one of:
//! - `block`: a marked block of text in a personal Markdown file chosen by the router;
//! - `exclude`: one line in git's `info/exclude` (so a file stays out of `git status`);
//! - `git-hook`: a marked region appended to an existing git hook (never replacing it) that
//!   starts the jobs bound to that git event;
//! - `job`: a job file under `~/.claude/kanban-kit/jobs/`;
//! - `schedule-record`: a note that a scheduled task exists somewhere the kit cannot reach
//!   (the Claude Desktop app); only recorded, never created.
//!
//! Everything goes through the engine (`Op::SetupInstall`, `Op::SetupRemove`): previewed,
//! backed up, written together, and recorded in the manifest (`setups`), which is written last.
//! Removal works from the record and the bytes on disk: only what still matches is removed, and
//! text the user changed inside a block is kept and reported.
use crate::error::{KitError, Result};
use crate::gitx;
use crate::install::sha_hex;
use crate::jobs::{self, JobSpec, Work};
use crate::paths::Env;
use crate::plan::{Docs, Kept};
use crate::router::{self, Category, Destination};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

/// Version of the setup record format this kit writes into the manifest.
pub const RECORD_V: u64 = 1;

/// One piece of a setup; each kind is written, and later removed, in its own way.
#[derive(Clone, Debug)]
pub enum Artifact {
    /// A marked block of text in a personal Markdown file, placed by the router.
    Block {
        /// A router category: `personal-project`, `personal-all` or `exploratory`.
        dest: String,
        /// The block's id, used to find the block again when it is updated or removed.
        id: String,
        /// The text inside the block, without the markers.
        text: String,
    },
    /// One line added to git's exclude file, so a file stays out of `git status`.
    Exclude {
        /// The pattern to add; must be one non-empty line.
        line: String,
    },
    /// A new file inside the project (relative path), made by the kit and removed with it.
    File {
        /// Where the file goes, relative to the project folder.
        path: String,
        /// The whole text of the file.
        text: String,
    },
    /// A marked region appended to a git hook, which starts the jobs bound to one git event.
    GitHook {
        /// The git event whose hook gets the region, e.g. `post-commit` or `pre-push`.
        event: String,
    },
    /// A job file that the setup writes under the jobs folder.
    Job {
        /// The job to write, as read from the setup file.
        job: Box<JobSpec>,
    },
    /// A note that a scheduled task exists where the kit cannot reach it; recorded, never created.
    ScheduleRecord {
        /// The name of the scheduled task; must be a valid id.
        name: String,
        /// Free text saying where the scheduled task lives; may be empty.
        note: String,
    },
}

/// A parsed setup file: its id, version, description and artifacts.
#[derive(Clone, Debug)]
pub struct SetupDef {
    /// The setup's id, checked as a valid id.
    pub id: String,
    /// Dotted numbers such as `1` or `1.2`.
    pub version: String,
    /// One line saying what the setup does; empty if the file has none.
    pub description: String,
    /// The pieces the setup installs, in the order of the file.
    pub artifacts: Vec<Artifact>,
}

/// Read a text field from a JSON object; the error names the artifact and the missing key.
fn str_field(v: &Value, k: &str, what: &str) -> Result<String> {
    v.get(k)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| {
            KitError::User(format!(
                "invalid setup file: {what}: missing text field {k:?}"
            ))
        })
}

/// Read one artifact from its JSON object, choosing the kind from its `kind` field.
fn artifact_from(v: &Value) -> Result<Artifact> {
    let kind = str_field(v, "kind", "an artifact")?;
    match kind.as_str() {
        "block" => Ok(Artifact::Block {
            dest: str_field(v, "dest", "block")?,
            id: str_field(v, "id", "block")?,
            text: str_field(v, "text", "block")?,
        }),
        "exclude" => Ok(Artifact::Exclude { line: str_field(v, "line", "exclude")? }),
        "file" => Ok(Artifact::File {
            path: str_field(v, "path", "file")?,
            text: str_field(v, "text", "file")?,
        }),
        "git-hook" => Ok(Artifact::GitHook { event: str_field(v, "event", "git-hook")? }),
        "job" => {
            let j = v.get("job").ok_or_else(|| KitError::User("invalid setup file: job artifact: missing \"job\"".into()))?;
            let spec: JobSpec = serde_json::from_value(j.clone())
                .map_err(|e| KitError::User(format!("invalid setup file: job artifact: {e}")))?;
            Ok(Artifact::Job { job: Box::new(spec) })
        }
        "schedule-record" => Ok(Artifact::ScheduleRecord {
            name: str_field(v, "name", "schedule-record")?,
            note: v.get("note").and_then(Value::as_str).unwrap_or("").to_string(),
        }),
        other => Err(KitError::User(format!(
            "invalid setup file: unknown artifact kind {other:?}: expected block, exclude, file, git-hook, job or schedule-record"
        ))),
    }
}

/// The setups that come with the kit: (name, setup file text). `setups install daily-learn` and
/// the `I` key of the TUI take the name where a file path goes.
pub const BUILTIN_SETUPS: &[(&str, &str)] = &[(
    "daily-learn",
    r#"{"id":"daily-learn","version":"1","description":"learn from my Claude sessions: propose lessons into the inbox","artifacts":[
 {"kind":"job","job":{"id":"daily-learn","enabled":false,"trigger":{"type":"manual"},
  "work":{"preset":"learner","stage1_model":"haiku","stage2_model":"sonnet","window_days":7,"finished_hours":6,"max_proposals":5}}}]}"#,
)];

/// The setups that come with the kit for Antigravity: (name, setup file text).
const AGY_BUILTIN_SETUPS: &[(&str, &str)] = &[(
    "daily-learn",
    r#"{"id":"daily-learn","version":"1","description":"learn from my Antigravity sessions: propose lessons into the inbox","artifacts":[
 {"kind":"job","job":{"id":"daily-learn","enabled":false,"trigger":{"type":"manual"},
  "work":{"preset":"learner","stage1_model":"flash_lite","stage2_model":"flash","window_days":7,"finished_hours":6,"max_proposals":5}}}]}"#,
)];

/// The text of a setup file: the file at `arg` when there is one, else the built-in setup of
/// that name.
pub fn read_setup_text(arg: &str) -> Result<String> {
    read_setup_text_for(arg, crate::paths::Harness::Claude)
}

/// The text of a setup file for a specific `harness`: the file at `arg` when there is one, else
/// the harness's built-in setup of that name.
pub fn read_setup_text_for(arg: &str, harness: crate::paths::Harness) -> Result<String> {
    let path = Path::new(arg.trim());
    if path.exists() {
        return std::fs::read_to_string(path).map_err(|e| KitError::io(path, e));
    }
    let builtins = match harness {
        crate::paths::Harness::Claude => BUILTIN_SETUPS,
        crate::paths::Harness::Antigravity => AGY_BUILTIN_SETUPS,
    };
    if let Some((_, text)) = builtins.iter().find(|(n, _)| *n == arg.trim()) {
        return Ok((*text).to_string());
    }
    Err(KitError::User(format!(
        "{}: no such file, and no built-in setup of that name (built in: {})",
        path.display(),
        builtins
            .iter()
            .map(|(n, _)| *n)
            .collect::<Vec<_>>()
            .join(", ")
    )))
}

impl SetupDef {
    /// Parse setup text into a `SetupDef` and check it; a file never grants remote permission.
    pub fn parse(text: &str) -> Result<SetupDef> {
        let v: Value = serde_json::from_str(text)
            .map_err(|e| KitError::User(format!("invalid setup file: {e}")))?;
        let arts = v
            .get("artifacts")
            .and_then(Value::as_array)
            .ok_or_else(|| {
                KitError::User("invalid setup file: missing \"artifacts\" list".into())
            })?;
        let mut d = SetupDef {
            id: str_field(&v, "id", "the setup")?,
            version: str_field(&v, "version", "the setup")?,
            description: v
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            artifacts: arts.iter().map(artifact_from).collect::<Result<Vec<_>>>()?,
        };
        // the permission to run in a repository with a remote is given at install time
        // (`--allow-remote`), never by the file
        for a in &mut d.artifacts {
            if let Artifact::Job { job } = a {
                job.allow_remote = false;
            }
        }
        d.validate()?;
        Ok(d)
    }

    /// Check the whole setup: ids, version, categories, markers, paths and hook events.
    pub fn validate(&self) -> Result<()> {
        jobs::valid_id("setup id", &self.id)?;
        if self.version.is_empty()
            || self
                .version
                .split('.')
                .any(|p| p.is_empty() || !p.chars().all(|c| c.is_ascii_digit()))
        {
            return Err(KitError::User(format!(
                "setup {}: version {:?} must be dotted numbers such as 1 or 1.2",
                self.id, self.version
            )));
        }
        if self.artifacts.is_empty() {
            return Err(KitError::User(format!(
                "setup {} has no artifacts",
                self.id
            )));
        }
        let mut block_ids: Vec<&str> = Vec::new();
        for a in &self.artifacts {
            match a {
                Artifact::Block { dest, id, text } => {
                    jobs::valid_id("block id", id)?;
                    if block_ids.contains(&id.as_str()) {
                        return Err(KitError::User(format!(
                            "setup {}: block id {id:?} is used twice",
                            self.id
                        )));
                    }
                    block_ids.push(id);
                    let c = Category::parse(dest)?;
                    if !matches!(
                        c,
                        Category::PersonalProject | Category::PersonalAll | Category::Exploratory
                    ) {
                        return Err(KitError::User(format!(
                            "setup {}: block {id}: category {dest:?} is not written by the kit; use personal-project, personal-all or exploratory",
                            self.id
                        )));
                    }
                    if text.contains("kanban-kit:begin") || text.contains("kanban-kit:end") {
                        return Err(KitError::User(format!(
                            "setup {}: block {id}: the text must not contain the kit's own markers",
                            self.id
                        )));
                    }
                }
                Artifact::Exclude { line } => {
                    if line.trim().is_empty() || line.contains('\n') {
                        return Err(KitError::User(format!(
                            "setup {}: an exclude line must be one non-empty line",
                            self.id
                        )));
                    }
                }
                Artifact::File { path, .. } => {
                    if !rel_ok(path) {
                        return Err(KitError::User(format!(
                            "setup {}: file {path:?}: use a path inside the project (relative, no '..', not under .git)",
                            self.id
                        )));
                    }
                }
                Artifact::GitHook { event } => {
                    if !jobs::GIT_EVENTS.contains(&event.as_str()) {
                        return Err(KitError::User(format!(
                            "setup {}: git hook {event:?}: expected one of {}",
                            self.id,
                            jobs::GIT_EVENTS.join(", ")
                        )));
                    }
                }
                Artifact::Job { job } => job.validate()?,
                Artifact::ScheduleRecord { name, .. } => {
                    jobs::valid_id("schedule record name", name)?;
                }
            }
        }
        Ok(())
    }
}

/// What an install needs: the setup, the kit binary the hook lines run, and the options.
#[derive(Clone, Debug)]
pub struct SetupInstall {
    /// The setup to install.
    pub def: SetupDef,
    /// Absolute path of the kanban-kit binary the hook lines run.
    pub binary: PathBuf,
    /// Allow appending to a git hook that lives in a folder the team tracks.
    pub allow_tracked_hook: bool,
    /// Replace an installed setup of the same id (an update).
    pub replace: bool,
}

/// What a removal needs: the id of the setup to remove.
#[derive(Clone, Debug)]
pub struct SetupRemove {
    /// The id of the installed setup to remove.
    pub id: String,
}

// ---- marked regions -------------------------------------------------------

/// How the marker lines of a region look.
#[derive(Clone, Copy)]
pub(crate) enum Style {
    /// Markers as `<!-- ... -->` comments, for Markdown files.
    Html,
    /// Markers as `# ...` lines, for shell scripts such as git hooks.
    Hash,
}

/// The begin or end marker line of a region, in the given style.
pub(crate) fn marker(style: Style, edge: &str, setup: &str, what: &str, id: &str) -> String {
    match style {
        Style::Html => format!("<!-- kanban-kit:{edge} setup={setup} {what}={id} -->"),
        Style::Hash => format!("# kanban-kit:{edge} setup={setup} {what}={id}"),
    }
}

/// The line ending that most of a text uses: CRLF or LF.
pub(crate) fn eol_of(text: &str) -> &'static str {
    let crlf = text.matches("\r\n").count();
    let lf = text.matches('\n').count() - crlf;
    if crlf > lf {
        "\r\n"
    } else {
        "\n"
    }
}

/// Byte range of the region that starts at the begin marker line and ends after the end marker
/// line (and its line break), plus the range of the body between them.
pub(crate) struct Found {
    /// Byte offset where the region starts, at its begin marker line.
    pub start: usize,
    /// Byte offset just after the region's end marker line and its line break.
    pub end: usize,
    /// Byte range of the text between the two marker lines.
    pub body: std::ops::Range<usize>,
}

/// What `find_region` found in a text.
pub(crate) enum Look {
    /// No region with these markers.
    None,
    /// Exactly one region, with its position in the text.
    One(Found),
    /// Markers are not balanced or appear more than once: do not guess.
    Broken,
}

/// Find the one region with these begin and end markers; Broken when the markers are damaged.
pub(crate) fn find_region(text: &str, begin: &str, end: &str) -> Look {
    let nb = text.matches(begin).count();
    let ne = text.matches(end).count();
    if nb == 0 && ne == 0 {
        return Look::None;
    }
    if nb != 1 || ne != 1 {
        return Look::Broken;
    }
    let bpos = text.find(begin).expect("counted");
    let epos = text.find(end).expect("counted");
    if epos < bpos {
        return Look::Broken;
    }
    // begin line start (the marker must start its line)
    let start = text[..bpos].rfind('\n').map(|i| i + 1).unwrap_or(0);
    if !text[start..bpos].trim().is_empty() {
        return Look::Broken;
    }
    let body_start = text[bpos..]
        .find('\n')
        .map(|i| bpos + i + 1)
        .unwrap_or(text.len());
    let end_line_start = text[..epos].rfind('\n').map(|i| i + 1).unwrap_or(0);
    if end_line_start < body_start || !text[end_line_start..epos].trim().is_empty() {
        return Look::Broken;
    }
    let after = epos + end.len();
    let finish = text[after..]
        .find('\n')
        .map(|i| after + i + 1)
        .unwrap_or(text.len());
    Look::One(Found {
        start,
        end: finish,
        body: body_start..end_line_start,
    })
}

/// A file that holds nothing but regions the kit wrote (and, for a shell hook, its `#!/bin/sh`
/// first line): it exists only because a setup made it.
pub(crate) fn only_kit_regions(text: &str, hash: bool) -> bool {
    if text.is_empty() {
        return false;
    }
    let mut inside = false;
    for line in text.lines() {
        let t = line.trim();
        if t.contains("kanban-kit:begin setup=") {
            inside = true;
            continue;
        }
        if t.contains("kanban-kit:end setup=") {
            inside = false;
            continue;
        }
        if inside || t.is_empty() || (hash && t == "#!/bin/sh") {
            continue;
        }
        return false;
    }
    !inside
}

/// The text with Windows line endings changed to `\n`.
pub(crate) fn norm(s: &str) -> String {
    s.replace("\r\n", "\n")
}

/// Build a region (markers plus body) with the file's line break.
fn region_text(style: Style, setup: &str, what: &str, id: &str, body: &str, eol: &str) -> String {
    let mut out = String::new();
    out.push_str(&marker(style, "begin", setup, what, id));
    out.push_str(eol);
    for l in norm(body).trim_end_matches('\n').split('\n') {
        out.push_str(l);
        out.push_str(eol);
    }
    out.push_str(&marker(style, "end", setup, what, id));
    out.push_str(eol);
    out
}

/// What a region edit did, kept so that removal can undo exactly it.
pub(crate) struct Added {
    /// The whole file text after the edit.
    pub text: String,
    /// The text put before the region (a line break the file lacked, a blank line).
    pub prefix: String,
    /// Hash of the region body as written, to detect a later edit by the user.
    pub body_sha: String,
}

/// Put a marked region into a text: replace an earlier one, or add it at the end or before `exit`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn add_region(
    text: &str,
    style: Style,
    setup: &str,
    what: &str,
    id: &str,
    body: &str,
    blank_line: bool,
    before_exit: bool,
) -> Result<Added> {
    let begin = marker(style, "begin", setup, what, id);
    let end = marker(style, "end", setup, what, id);
    let eol = eol_of(text);
    let region = region_text(style, setup, what, id, body, eol);
    let body_sha = sha_hex(norm(body).trim_end_matches('\n'));
    match find_region(text, &begin, &end) {
        Look::Broken => {
            return Err(KitError::User(format!(
                "the markers of {setup}/{id} in the target file are damaged (missing, doubled or out of order): fix or delete them by hand, then run the same command again"
            )))
        }
        Look::One(f) => {
            // an unfinished earlier install: take the region over, keeping what surrounds it
            let mut t = String::new();
            t.push_str(&text[..f.start]);
            t.push_str(&region);
            t.push_str(&text[f.end..]);
            return Ok(Added {
                text: t,
                prefix: String::new(),
                body_sha,
            });
        }
        Look::None => {}
    }
    // where: before a top-level `exit`/`exec` line of a shell script, else at the end
    let mut at = text.len();
    if before_exit {
        let mut off = 0usize;
        for line in text.split_inclusive('\n') {
            let t = line.trim_end_matches(['\r', '\n']);
            if t.starts_with("exit")
                && t[4..]
                    .chars()
                    .next()
                    .map(|c| !c.is_alphanumeric())
                    .unwrap_or(true)
                || t.starts_with("exec ")
            {
                at = off;
                break;
            }
            off += line.len();
        }
    }
    let head = &text[..at];
    let mut prefix = String::new();
    if !head.is_empty() && !head.ends_with('\n') {
        prefix.push_str(eol);
    }
    if blank_line && !head.is_empty() && !head.trim_end_matches(['\r', '\n']).is_empty() {
        prefix.push_str(eol);
    }
    let mut t = String::new();
    t.push_str(head);
    t.push_str(&prefix);
    t.push_str(&region);
    t.push_str(&text[at..]);
    Ok(Added {
        text: t,
        prefix,
        body_sha,
    })
}

/// The result of removing a region from a text.
pub(crate) enum Removed {
    /// The region is gone; carries the new text of the file.
    Done(String),
    /// The text between the markers is not what the kit wrote.
    Edited,
    /// No region with these markers: nothing to remove.
    Missing,
    /// The markers are damaged, so nothing was removed.
    Broken,
}

/// Remove a region only if its body still matches the hash the kit recorded.
pub(crate) fn remove_region(
    text: &str,
    style: Style,
    setup: &str,
    what: &str,
    id: &str,
    body_sha: &str,
    prefix: &str,
) -> Removed {
    let begin = marker(style, "begin", setup, what, id);
    let end = marker(style, "end", setup, what, id);
    match find_region(text, &begin, &end) {
        Look::None => Removed::Missing,
        Look::Broken => Removed::Broken,
        Look::One(f) => {
            let body = norm(&text[f.body.clone()]);
            if sha_hex(body.trim_end_matches('\n')) != body_sha {
                return Removed::Edited;
            }
            let mut start = f.start;
            if !prefix.is_empty() && text[..start].ends_with(prefix) {
                start -= prefix.len();
            }
            let mut t = String::with_capacity(text.len());
            t.push_str(&text[..start]);
            t.push_str(&text[f.end..]);
            Removed::Done(t)
        }
    }
}

// ---- manifest records ----------------------------------------------------------

/// The manifest's JSON value, loaded for editing and backed up before any write.
pub(crate) fn manifest_value<'a, 'b>(docs: &'b mut Docs<'a>) -> Result<&'b mut Value> {
    let mp = docs.env.manifest();
    // backed up like any file the kit changes: the error messages send the user there
    let d = docs.get(&mp, true)?;
    Ok(&mut d.value)
}

/// The setup records in the manifest; an error if the manifest was written by a newer kit.
pub fn records(docs: &mut Docs) -> Result<Vec<Value>> {
    let env = docs.env;
    let mp = env.manifest();
    let v = manifest_value(docs)?;
    match v.get("setups") {
        None => Ok(Vec::new()),
        Some(Value::Array(a)) => {
            if let Some(n) = a
                .iter()
                .filter_map(|r| r.get("v").and_then(Value::as_u64))
                .find(|n| *n > RECORD_V)
            {
                return Err(KitError::User(format!(
                    "{}: written by a newer kanban-kit (setup record version {n}); upgrade kanban-kit first",
                    mp.display()
                )));
            }
            check_shape(&mp, env, a)?;
            Ok(a.clone())
        }
        Some(_) => Err(KitError::User(format!(
            "{}: \"setups\" must be an array",
            mp.display()
        ))),
    }
}

/// Replace the setup records in the manifest; an empty list removes the key.
pub(crate) fn set_records(docs: &mut Docs, list: Vec<Value>) -> Result<()> {
    let v = manifest_value(docs)?;
    let obj = v.as_object_mut().expect("manifest is an object");
    if list.is_empty() {
        obj.shift_remove("setups");
    } else {
        obj.insert("setups".into(), Value::Array(list));
    }
    Ok(())
}

/// Read the recorded setups without planning anything (for `setups list`, `doctor`, the TUI).
pub fn read_records(env: &Env) -> Result<Vec<Value>> {
    let mp = env.manifest();
    match std::fs::read_to_string(&mp) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(KitError::io(&mp, e)),
        Ok(t) => {
            let v: Value = serde_json::from_str(&t).map_err(|e| {
                KitError::User(format!(
                    "{}: not valid JSON ({e}). Restore it from {} (the newest copy), or delete it: kanban-kit then forgets what it installed",
                    mp.display(),
                    env.backup_dir().display()
                ))
            })?;
            if !v.is_object() || v.get("setups").is_some_and(|s| !s.is_array()) {
                return Err(KitError::User(format!(
                    "{}: valid JSON but not a kanban-kit manifest (an object with a \"setups\" list). Restore it from {} (the newest copy), or delete it: kanban-kit then forgets what it installed",
                    mp.display(),
                    env.backup_dir().display()
                )));
            }
            let list = v
                .get("setups")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            check_shape(&mp, env, &list)?;
            Ok(list)
        }
    }
}

/// Every setup record names itself and lists its artifacts; an entry that does not is junk
/// that would be listed with a blank id and could never be removed.
fn check_shape(mp: &Path, env: &Env, list: &[Value]) -> Result<()> {
    let ok =
        |r: &Value| r["id"].as_str().is_some_and(|i| !i.is_empty()) && r["artifacts"].is_array();
    match list.iter().position(|r| !ok(r)) {
        None => Ok(()),
        Some(n) => Err(KitError::User(format!(
            "{}: setup record {} has no \"id\" or no \"artifacts\" list, so it is not one the kit wrote. Restore the manifest from {} (the newest copy), or delete it: kanban-kit then forgets what it installed",
            mp.display(),
            n + 1,
            env.backup_dir().display()
        ))),
    }
}

// ---- journal ------------------------------------------------------------------

/// A journal is written before an install touches anything and deleted when the install is
/// complete. A journal with no matching record means the install was interrupted.
pub fn journal_dir(env: &Env) -> PathBuf {
    jobs::state_root(env).join("journal")
}

/// The journal file of setup `id`, in the kit's state folder.
pub fn journal_path(env: &Env, id: &str) -> PathBuf {
    journal_dir(env).join(format!("{id}.json"))
}

/// A setup's journal, or None when there is no readable one.
fn read_journal(env: &Env, id: &str) -> Option<Value> {
    let t = std::fs::read_to_string(journal_path(env, id)).ok()?;
    serde_json::from_str(&t).ok()
}

/// Regions with the kit's markers in the files the kit writes into (the project's
/// CLAUDE.local.md, `~/.claude/CLAUDE.md`, the git hooks) that no record in the manifest owns:
/// what is left when the manifest was deleted or a record forgotten.
pub fn stray_regions(env: &Env) -> Vec<String> {
    let setups = read_records(env).unwrap_or_default();
    let lessons = crate::lesson::read_records(env);
    let mut files = match env.harness {
        crate::paths::Harness::Claude => vec![
            env.project_main.join("CLAUDE.local.md"),
            env.home.join(".claude").join("CLAUDE.md"),
        ],
        crate::paths::Harness::Antigravity => vec![
            env.project_main
                .join(".agents")
                .join("rules")
                .join("kanban-kit-local.md"),
            env.agy_user_gemini_md(),
        ],
    };
    if let Ok(rd) = std::fs::read_dir(env.project_top.join(".git").join("hooks")) {
        files.extend(rd.flatten().map(|e| e.path()));
    }
    let mut out = Vec::new();
    for f in files {
        let Ok(text) = std::fs::read_to_string(&f) else {
            continue;
        };
        for line in text.lines() {
            let Some(rest) = line.split("kanban-kit:begin setup=").nth(1) else {
                continue;
            };
            let id = rest.split_whitespace().next().unwrap_or("");
            let key = |k: &str| {
                rest.split_whitespace()
                    .find_map(|w| w.strip_prefix(k))
                    .unwrap_or("")
                    .trim_end_matches("-->")
                    .to_string()
            };
            let owned = if id == crate::lesson::OWNER {
                let b = key("block=");
                lessons.iter().any(|l| l["block"] == b.as_str())
            } else {
                setups.iter().any(|r| r["id"] == id)
            };
            if !owned {
                out.push(format!(
                    "{} has a kanban-kit region of setup {id} that no record owns (the manifest was deleted or lost the record, or you edited the region and the setup was removed, which keeps it): remove the region by hand, or restore the manifest from {}",
                    f.display(),
                    env.backup_dir().display()
                ));
                break;
            }
        }
    }
    out
}

/// Installs that were started and not finished: (setup id, when it started).
pub fn unfinished(env: &Env) -> Vec<(String, String)> {
    let recorded: Vec<(String, String)> = read_records(env)
        .unwrap_or_default()
        .iter()
        .filter_map(|r| {
            Some((
                r["id"].as_str()?.to_string(),
                r["version"].as_str().unwrap_or("").to_string(),
            ))
        })
        .collect();
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(journal_dir(env)) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().map(|x| x != "json").unwrap_or(true) {
                continue;
            }
            let id = p
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let journal = read_journal(env, &id);
            // a record with the same version is a finished install whose journal was left
            // behind; another version is an update that did not finish
            if let Some((_, v)) = recorded.iter().find(|(i, _)| *i == id) {
                if journal.as_ref().is_none_or(|j| j["version"] == v.as_str()) {
                    continue;
                }
            }
            let started = journal
                .and_then(|j| j["started"].as_str().map(str::to_string))
                .unwrap_or_default();
            out.push((id, started));
        }
    }
    out.sort();
    out
}

// ---- install ------------------------------------------------------------------

/// Quote a path for a shell command line, unless it needs no quotes.
fn shell_arg(p: &Path) -> String {
    let s = crate::paths::for_shell(p);
    if !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+:@".contains(c))
    {
        s
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// The shebang line's interpreter is a shell the kit can write lines for (or there is none).
fn shell_hook(text: &str) -> bool {
    match text.lines().next() {
        Some(l) if l.starts_with("#!") => {
            let words: Vec<&str> = l[2..].split_whitespace().collect();
            let prog = words.first().copied().unwrap_or("");
            let name = prog.rsplit('/').next().unwrap_or(prog);
            let name = if name == "env" {
                words.get(1).copied().unwrap_or("")
            } else {
                name
            };
            matches!(name, "sh" | "bash" | "dash" | "zsh" | "ksh")
        }
        _ => true,
    }
}

/// Is `prog` an executable on PATH (or an existing path)?
pub fn on_path(prog: &str) -> bool {
    let p = Path::new(prog);
    if p.components().count() > 1 {
        return p.is_file();
    }
    std::env::var_os("PATH")
        .map(|v| std::env::split_paths(&v).any(|d| d.join(prog).is_file()))
        .unwrap_or(false)
}

/// A folder on the way to the file that is a symlink would send the write somewhere else.
fn refuse_symlinked_folders(top: &Path, full: &Path) -> Result<()> {
    let mut cur = top.to_path_buf();
    if let Ok(rel) = full.strip_prefix(top) {
        for c in rel.components() {
            cur.push(c);
            if std::fs::symlink_metadata(&cur).is_ok_and(|m| m.file_type().is_symlink()) {
                return Err(KitError::User(format!(
                    "{} is a symlink: a file written through it would land outside the project. Nothing was written",
                    cur.display()
                )));
            }
        }
    }
    Ok(())
}

/// True for a relative path inside the project that does not go up or into `.git`.
fn rel_ok(rel: &str) -> bool {
    let p = Path::new(rel);
    !rel.is_empty()
        && !p.is_absolute()
        && p.components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
        && p.components()
            .next()
            .map(|c| c.as_os_str() != ".git")
            .unwrap_or(false)
}

/// Blocks and hook regions of an installed setup that the user changed.
fn edited_regions(docs: &mut Docs, rec: &Value, journal: Option<&Value>) -> Vec<String> {
    let id = rec["id"].as_str().unwrap_or("");
    let mut out = Vec::new();
    for a in rec["artifacts"].as_array().cloned().unwrap_or_default() {
        let kind = a["kind"].as_str().unwrap_or("");
        let (style, what, bid) = match kind {
            "block" => (Style::Html, "block", a["block"].as_str().unwrap_or("")),
            "git-hook" => (Style::Hash, "hook", a["event"].as_str().unwrap_or("")),
            _ => continue,
        };
        let file = PathBuf::from(a["file"].as_str().unwrap_or(""));
        let Ok(td) = docs.text(&file) else { continue };
        let Some(cur) = td.new.clone() else { continue };
        let begin = marker(style, "begin", id, what, bid);
        let end = marker(style, "end", id, what, bid);
        if let Look::One(f) = find_region(&cur, &begin, &end) {
            let body = norm(&cur[f.body.clone()]);
            let have = sha_hex(body.trim_end_matches('\n'));
            // text the interrupted update itself had already written is not an edit of yours
            let from_journal =
                journal
                    .and_then(|j| j["artifacts"].as_array())
                    .is_some_and(|arts| {
                        arts.iter().any(|x| {
                            x["kind"] == kind
                                && x["file"] == a["file"]
                                && x["sha"].as_str() == Some(have.as_str())
                                && (x["block"] == a["block"] || x["event"] == a["event"])
                        })
                    });
            if have != a["sha"].as_str().unwrap_or("") && !from_journal {
                out.push(format!("{kind} {bid} in {}", file.display()));
            }
        }
    }
    out
}

/// Plan the install of a setup: write its artifacts, record it; an update replaces the old one.
pub fn install(
    docs: &mut Docs,
    i: &SetupInstall,
    notes: &mut Vec<String>,
    kept: &mut Vec<Kept>,
) -> Result<()> {
    let def = &i.def;
    def.validate()?;
    let env = docs.env;
    let mut recs = records(docs)?;
    // the record this install replaces: what it made is the kit's own, so an update may
    // write it again
    let mut old_rec: Option<Value> = None;
    if let Some(pos) = recs.iter().position(|r| r["id"] == def.id.as_str()) {
        let same = recs[pos]["version"] == def.version.as_str();
        if same && !i.replace {
            notes.push(format!(
                "setup {} is already installed (version {}): nothing changed",
                def.id, def.version
            ));
            return Ok(());
        }
        if !i.replace {
            return Err(KitError::User(format!(
                "setup {} is installed at version {}; use `setups update` to install version {}",
                def.id,
                recs[pos]["version"].as_str().unwrap_or("?"),
                def.version
            )));
        }
        let old = recs[pos].clone();
        old_rec = Some(old.clone());
        let edited = edited_regions(docs, &old, read_journal(env, &def.id).as_ref());
        if !edited.is_empty() {
            return Err(KitError::Conflict(format!(
                "update refused: you changed {} since it was installed, and an update would overwrite it. Nothing was written. Put the old text back, or remove the setup first (your edits are kept then)",
                edited.join(", ")
            )));
        }
        // the old artifacts are taken out of the plan and the new ones written over them: the
        // "removes ..." lines would promise a removal that does not happen
        let mut scratch = Vec::new();
        remove_one(docs, &mut recs, &def.id, &mut scratch, kept, true)?;
        notes.push(format!(
            "updates setup {} from version {} to {}: its artifacts are written again",
            def.id,
            old["version"].as_str().unwrap_or("?"),
            def.version
        ));
        notes.extend(scratch.into_iter().filter(|n| !n.starts_with("removes ")));
    } else if i.replace {
        notes.push(format!("setup {} was not installed: installing it", def.id));
    }
    // an install that was interrupted before: its journal says what the kit made then
    let prior = read_journal(env, &def.id);
    let prior_made = |kind: &str, key: &str, val: &str| -> bool {
        prior
            .as_ref()
            .and_then(|p| p["artifacts"].as_array())
            .map(|a| {
                a.iter().any(|x| {
                    x["kind"] == kind
                        && x[key] == val
                        && !x["already_present"].as_bool().unwrap_or(false)
                        && !x["file_existed"].as_bool().unwrap_or(true)
                })
            })
            .unwrap_or(false)
    };

    let old_made = |kind: &str, key: &str, val: &str| -> bool {
        old_rec
            .as_ref()
            .and_then(|p| p["artifacts"].as_array())
            .map(|a| {
                a.iter().any(|x| {
                    x["kind"] == kind
                        && x[key] == val
                        && !x["file_existed"].as_bool().unwrap_or(true)
                })
            })
            .unwrap_or(false)
    };

    let mut art_recs: Vec<Value> = Vec::new();
    for a in &def.artifacts {
        match a {
            Artifact::Block { dest, id, text } => {
                let cat = Category::parse(dest)?;
                let route = router::route(env, cat)?;
                let (file, exclude) = match route.destination {
                    Destination::Block { file, exclude } => (file, exclude),
                    Destination::Unsupported { why } => return Err(KitError::User(why)),
                    Destination::Suggestion { place } => {
                        return Err(KitError::User(format!(
                            "{dest} lessons are suggestions ({place}): the kit does not write them"
                        )))
                    }
                };
                router::guard_write(env, &file)?;
                if let Some((ex_file, line)) = exclude {
                    let adopt = prior_made("exclude", "line", &line);
                    add_exclude(docs, &def.id, &ex_file, &line, notes, &mut art_recs, adopt)?;
                }
                let td = docs.text(&file)?;
                let cur = td.new.clone().unwrap_or_default();
                let existed = td.orig.is_some() && !only_kit_regions(&cur, false);
                if old_rec.is_none() && prior.is_none() {
                    refuse_left_region(&cur, Style::Html, &def.id, "block", id, &file)?;
                }
                let added = add_region(&cur, Style::Html, &def.id, "block", id, text, true, false)?;
                td.new = Some(added.text);
                art_recs.push(json!({
                    "kind": "block", "file": file.to_string_lossy(), "block": id,
                    "sha": added.body_sha, "prefix": added.prefix, "file_existed": existed,
                    "dest": dest,
                }));
            }
            Artifact::Exclude { line } => {
                let ex = gitx::exclude_file(&env.project_main).ok_or_else(|| {
                    KitError::User(
                        "this folder is not inside a git repository: there is no exclude file to add a line to".into(),
                    )
                })?;
                let adopt = prior_made("exclude", "line", line);
                add_exclude(docs, &def.id, &ex, line, notes, &mut art_recs, adopt)?;
            }
            Artifact::File { path, text } => {
                if !rel_ok(path) {
                    return Err(KitError::User(format!(
                        "file {path:?}: use a path inside the project (relative, no '..', not under .git)"
                    )));
                }
                let full = env.project_top.join(path);
                refuse_symlinked_folders(&env.project_top, &full)?;
                router::guard_write(env, &full)?;
                if gitx::is_tracked(&env.project_top, &full) {
                    return Err(KitError::User(format!(
                        "{} is tracked by git: kanban-kit will not write it",
                        full.display()
                    )));
                }
                // the topmost folder that does not exist yet is the kit's to remove again
                let top_created = full
                    .parent()
                    .into_iter()
                    .flat_map(Path::ancestors)
                    .take_while(|a| !a.exists())
                    .last()
                    .map(Path::to_path_buf);
                let td = docs.text(&full)?;
                let adopt = prior_made("file", "file", &full.to_string_lossy());
                let ours = old_made("file", "file", &full.to_string_lossy());
                if let Some(orig) = &td.orig {
                    if orig != text && !adopt && !ours {
                        return Err(KitError::Conflict(format!(
                            "{} already exists and is not this setup's file; nothing was written",
                            full.display()
                        )));
                    }
                }
                let existed = td.orig.is_some() && !adopt && !ours;
                td.new = Some(text.clone());
                art_recs.push(json!({
                    "kind": "file", "file": full.to_string_lossy(), "sha": sha_hex(text),
                    "file_existed": existed,
                    "top_created": top_created.map(|p| p.to_string_lossy().into_owned()),
                }));
            }
            Artifact::GitHook { event } => {
                let hd = gitx::hooks_dir(&env.project_top).ok_or_else(|| {
                    KitError::User(
                        "this folder is not inside a git repository: there is no hook to add"
                            .into(),
                    )
                })?;
                // husky keeps generated hooks in `.husky/_` and the user's own one level up:
                // the kit's lines go where regeneration does not wipe them
                let mut file = hd.dir.join(event);
                if hd.dir.file_name().map(|n| n == "_").unwrap_or(false) {
                    if let Some(user_file) = hd.dir.parent().map(|p| p.join(event)) {
                        if user_file.is_file() {
                            notes.push(format!(
                                "git reads hooks from {} (generated by husky); the kit's lines go into {}, which regeneration does not touch",
                                hd.dir.display(),
                                user_file.display()
                            ));
                            file = user_file;
                        }
                    }
                }
                let tracked = hd.tracked || gitx::is_tracked(&env.project_top, &file);
                if tracked && !i.allow_tracked_hook {
                    return Err(KitError::User(format!(
                        "git hooks are read from {}, a file or folder the team tracks: appending would change a shared file. Nothing was written. Add --allow-tracked-hook to do it anyway",
                        file.display()
                    )));
                }
                if tracked {
                    notes.push(format!(
                        "warning: {} is tracked by git: the change will show in `git status`; remove the setup to restore it",
                        file.display()
                    ));
                }
                if hd.redirected
                    && !file.starts_with(&env.project_main)
                    && !file.starts_with(&env.project_top)
                {
                    notes.push(format!(
                        "warning: {} is shared by every repository that uses this hooks folder; the kit's lines act only for jobs of {}",
                        file.display(),
                        env.project_top.display()
                    ));
                }
                let td = docs.text(&file)?;
                let cur = td.new.clone().unwrap_or_default();
                let existed = td.orig.is_some() && !only_kit_regions(&cur, true);
                let agent_flag = match env.harness {
                    crate::paths::Harness::Claude => "",
                    crate::paths::Harness::Antigravity => " --agent antigravity",
                };
                if !shell_hook(&cur) {
                    return Err(KitError::User(format!(
                        "the {event} hook {} is not a shell script: kanban-kit cannot append to it. Nothing was written. Add the call to it by hand: {}{agent_flag} jobs fire --event {event} --repo \"$(git rev-parse --show-toplevel)\"",
                        file.display(),
                        shell_arg(&i.binary)
                    )));
                }
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    if td.orig.is_some() {
                        if let Ok(md) = std::fs::metadata(&file) {
                            if md.permissions().mode() & 0o111 == 0 {
                                notes.push(format!(
                                    "warning: {} is not executable, so git will not run it and the job will not start: run `chmod +x` on it",
                                    file.display()
                                ));
                            }
                        }
                    }
                }
                // the repository of the commit that fires the hook, not the one that was
                // installed from: a hook folder shared by several repositories must only start
                // the jobs of the repository the commit is in
                let line = format!(
                    "{}{agent_flag} jobs fire --event {event} --repo \"$(git rev-parse --show-toplevel 2>/dev/null)\" >/dev/null 2>&1 || true",
                    shell_arg(&i.binary)
                );
                let (base, shebang_added) = if cur.is_empty() {
                    ("#!/bin/sh\n".to_string(), true)
                } else {
                    (cur.clone(), false)
                };
                if old_rec.is_none() && prior.is_none() {
                    refuse_left_region(&cur, Style::Hash, &def.id, "hook", event, &file)?;
                }
                let added = add_region(
                    &base,
                    Style::Hash,
                    &def.id,
                    "hook",
                    event,
                    &line,
                    false,
                    true,
                )?;
                td.new = Some(added.text);
                if td.orig.is_none() {
                    td.mode = Some(0o755);
                }
                art_recs.push(json!({
                    "kind": "git-hook", "file": file.to_string_lossy(), "event": event,
                    "sha": added.body_sha, "prefix": added.prefix, "file_existed": existed,
                    "dir_existed": file.parent().map(|d| d.exists()).unwrap_or(true),
                    "shebang_added": shebang_added,
                }));
            }
            Artifact::Job { job } => {
                let mut spec = (**job).clone();
                spec.setup = Some(def.id.clone());
                if let Work::Docs(d) = &spec.work {
                    if let Ok(words) = crate::docsjob::split_command(&d.command) {
                        notes.push(format!(
                            "job {}: the command you approve, word for word: {}",
                            spec.id, d.command
                        ));
                        if !on_path(&words[0]) {
                            notes.push(format!(
                                "warning: the converter {:?} is not on PATH: runs will fail ({:?}) until it is installed",
                                words[0], "converter not found"
                            ));
                        }
                    }
                    if !gitx::remotes(&d.repo).is_empty() && !spec.allow_remote {
                        notes.push(format!(
                            "warning: {} has a git remote: documents could be pushed from it. The job will not run until you allow it (--allow-remote at install)",
                            d.repo.display()
                        ));
                    }
                }
                spec.validate()?;
                let path = jobs::job_path(env, &spec.id);
                let ours = old_made("job", "job", &spec.id);
                let td = docs.text(&path)?;
                if td.orig.is_some() && !ours {
                    let same = td.orig.as_deref() == Some(spec.to_json().as_str());
                    if !same {
                        return Err(KitError::Conflict(format!(
                            "{} already exists and is not this setup's job file",
                            path.display()
                        )));
                    }
                }
                let existed = td.orig.is_some() && !ours;
                if ours {
                    // an update keeps what you set since: on or off, and the budget
                    if let Some(cur) = td
                        .orig
                        .as_deref()
                        .and_then(|t| serde_json::from_str::<JobSpec>(t).ok())
                    {
                        spec.enabled = cur.enabled;
                        spec.budget = cur.budget.clone();
                        notes.push(format!(
                            "job {}: kept your switch ({}) and your budget (${:.4} per run, ${:.4} per day)",
                            spec.id,
                            if cur.enabled { "on" } else { "off" },
                            cur.budget.per_run_usd,
                            cur.budget.per_day_usd
                        ));
                    }
                }
                let json = spec.to_json();
                td.new = Some(json.clone());
                td.prune_to = Some(jobs::state_root(env));
                let mut rec = json!({
                    "kind": "job", "file": path.to_string_lossy(), "job": spec.id,
                    "sha": sha_hex(&json), "file_existed": existed,
                    "spec": serde_json::to_value(&spec).expect("plain data"),
                });
                if let Work::Docs(d) = &spec.work {
                    rec["approved_command_sha"] = json!(sha_hex(&d.approval_text()));
                    rec["approved_scope"] = json!(d.approval_text());
                    rec["approved_command"] = json!(d.command);
                }
                art_recs.push(rec);
            }
            Artifact::ScheduleRecord { name, note } => {
                art_recs.push(json!({
                    "kind": "schedule-record", "name": name, "note": note,
                    "where": "claude-desktop",
                }));
            }
        }
    }
    if let Some(o) = &old_rec {
        inherit_old(o, &mut art_recs);
        keep_old_excludes(docs, o, &mut recs, &mut art_recs, notes, kept)?;
    }
    if let Some(p) = &prior {
        inherit_flags(p, &mut art_recs);
        leftovers_of(docs, p, false, notes);
    }
    let mut rec = Map::new();
    rec.insert("v".into(), json!(RECORD_V));
    rec.insert("id".into(), json!(def.id));
    rec.insert("version".into(), json!(def.version));
    rec.insert("description".into(), json!(def.description));
    rec.insert("project".into(), json!(env.project_key()));
    rec.insert("artifacts".into(), Value::Array(art_recs));
    // the journal: everything the record will say, written before the first artifact
    let mut journal = rec.clone();
    journal.insert(
        "started".into(),
        json!(crate::timeutil::iso(crate::timeutil::now_secs())),
    );
    journal.insert("pid".into(), json!(std::process::id()));
    {
        let jp = journal_path(env, &def.id);
        let td = docs.text(&jp)?;
        let mut text = serde_json::to_string_pretty(&Value::Object(journal)).expect("plain data");
        text.push('\n');
        td.new = Some(text);
        td.ephemeral = true;
        td.prune_to = Some(jobs::state_root(env));
    }
    recs.push(Value::Object(rec));
    set_records(docs, recs)?;
    Ok(())
}

/// What a killed install left next to its artifacts: temp and probe files of the engine, and
/// (with `dirs`) folders the install made that are empty again. Both go into the plan, so the
/// preview names them and `--dry-run` removes nothing.
fn leftovers_of(docs: &mut Docs, rec: &Value, dirs: bool, notes: &mut Vec<String>) {
    let mut found: Vec<PathBuf> = Vec::new();
    let mut folders: Vec<PathBuf> = Vec::new();
    for a in rec["artifacts"].as_array().cloned().unwrap_or_default() {
        let Some(file) = a["file"].as_str().map(PathBuf::from) else {
            continue;
        };
        if let Some(dir) = file.parent() {
            if let Ok(rd) = std::fs::read_dir(dir) {
                for e in rd.flatten() {
                    let n = e.file_name().to_string_lossy().into_owned();
                    if n.starts_with(".kanban-kit-") && n.ends_with(".tmp") {
                        found.push(e.path());
                    }
                }
            }
        }
        if !dirs {
            continue;
        }
        match a["kind"].as_str().unwrap_or("") {
            "git-hook" if !a["dir_existed"].as_bool().unwrap_or(true) => {
                if let Some(d) = file.parent() {
                    folders.push(d.to_path_buf());
                }
            }
            "exclude" if !a["info_existed"].as_bool().unwrap_or(true) => {
                if let Some(d) = file.parent() {
                    folders.push(d.to_path_buf());
                }
            }
            "file" => {
                if let Some(top) = a["top_created"].as_str() {
                    let top = PathBuf::from(top);
                    let mut d = file.parent().map(Path::to_path_buf);
                    while let Some(cur) = d {
                        if !cur.starts_with(&top) {
                            break;
                        }
                        folders.push(cur.clone());
                        if cur == top {
                            break;
                        }
                        d = cur.parent().map(Path::to_path_buf);
                    }
                }
            }
            _ => {}
        }
    }
    found.sort();
    found.dedup();
    let mut seen = std::collections::BTreeSet::new();
    folders.retain(|f| seen.insert(f.clone()));
    // deepest first, so a parent is tried after its children
    folders.sort_by_key(|f| std::cmp::Reverse(f.components().count()));
    folders.retain(|f| f.is_dir());
    for p in found.iter().chain(folders.iter()) {
        if !docs.leftovers.contains(p) {
            docs.leftovers.push(p.clone());
        }
    }
    if !found.is_empty() || !folders.is_empty() {
        notes.push(format!(
            "removes what the interrupted install left behind: {}",
            found
                .iter()
                .chain(folders.iter())
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
}

/// A region of this setup that is still in the file (it was kept when the setup was removed,
/// because you had edited it): installing again would write over your edit, so it is refused.
fn refuse_left_region(
    cur: &str,
    style: Style,
    id: &str,
    what: &str,
    bid: &str,
    file: &Path,
) -> Result<()> {
    let begin = marker(style, "begin", id, what, bid);
    let end = marker(style, "end", id, what, bid);
    if matches!(find_region(cur, &begin, &end), Look::One(_)) {
        return Err(KitError::Conflict(format!(
            "{} still has the {what} {bid} of setup {id}: it was kept when the setup was removed because you had edited it. Installing again would write over your edit. Delete the region (from its begin to its end line) by hand, or copy your edit somewhere first, then install again. Nothing was written",
            file.display()
        )));
    }
    Ok(())
}

/// An update leaves the exclude lines of the old record in place. The new record owns each line
/// it still needs (it declares it, or writes into what it hides); the others go.
fn keep_old_excludes(
    docs: &mut Docs,
    old: &Value,
    recs: &mut [Value],
    art_recs: &mut Vec<Value>,
    notes: &mut Vec<String>,
    kept: &[Kept],
) -> Result<()> {
    for o in old["artifacts"].as_array().cloned().unwrap_or_default() {
        if o["kind"] != "exclude" || o["already_present"].as_bool().unwrap_or(false) {
            continue;
        }
        let same =
            |x: &Value| x["kind"] == "exclude" && x["file"] == o["file"] && x["line"] == o["line"];
        if let Some(pos) = art_recs.iter().position(same) {
            art_recs[pos] = o.clone();
            continue;
        }
        let line = o["line"].as_str().unwrap_or("");
        let file = o["file"].as_str().unwrap_or("");
        let needed = art_recs.iter().any(|x| {
            (x["kind"] == "block" || x["kind"] == "file")
                && x["file"]
                    .as_str()
                    .is_some_and(|p| line_hides(line, file, p))
        });
        if needed {
            art_recs.push(o.clone());
        } else {
            let mut lessons = crate::lesson::records(docs)?;
            let (others, _, lessons_changed) = exclude_handover(&o, recs, &mut lessons);
            if lessons_changed {
                crate::lesson::set_records(docs, lessons)?;
            }
            drop_exclude(docs, &o, others, notes, kept);
        }
    }
    Ok(())
}

/// An update removes the old artifacts in the plan and writes the new ones over them, so the
/// files look as if they had always been there. What the old record says the kit created
/// (a file, the folders in front of it) stays the kit's, so a later removal takes it away.
fn inherit_old(old: &Value, art_recs: &mut [Value]) {
    let old_arts = old["artifacts"].as_array().cloned().unwrap_or_default();
    for a in art_recs.iter_mut() {
        let Some(file) = a["file"].as_str().map(str::to_owned) else {
            continue;
        };
        let made = old_arts
            .iter()
            .find(|o| o["file"] == file.as_str() && o["file_existed"] == Value::Bool(false));
        let Some(o) = made else {
            // a new file in a folder the old record created: the folder is still the kit's
            if a["top_created"].is_null() {
                let top = old_arts
                    .iter()
                    .filter_map(|o| o["top_created"].as_str())
                    .find(|t| Path::new(&file).starts_with(t));
                if let Some(t) = top {
                    a["top_created"] = json!(t);
                }
            }
            continue;
        };
        a["file_existed"] = Value::Bool(false);
        for k in ["dir_existed", "info_existed", "top_created"] {
            if let Some(v) = o.get(k) {
                a[k] = v.clone();
            }
        }
    }
}

/// An install that finishes an interrupted one keeps what the first run recorded about the
/// folders it made, so a later removal still takes them away.
fn inherit_flags(prior: &Value, art_recs: &mut [Value]) {
    let same = |a: &Value, b: &Value| {
        ["kind", "file", "block", "event", "line", "job"]
            .iter()
            .all(|k| a[*k] == b[*k])
    };
    let prior_arts = prior["artifacts"].as_array().cloned().unwrap_or_default();
    for a in art_recs.iter_mut() {
        if let Some(pa) = prior_arts.iter().find(|pa| same(pa, a)) {
            for k in ["dir_existed", "info_existed", "top_created"] {
                if let Some(v) = pa.get(k) {
                    a[k] = v.clone();
                }
            }
        }
    }
}

/// Add one line to a git exclude file unless it is already there, and record what was added.
pub(crate) fn add_exclude(
    docs: &mut Docs,
    setup: &str,
    file: &Path,
    line: &str,
    notes: &mut Vec<String>,
    art_recs: &mut Vec<Value>,
    adopt: bool,
) -> Result<()> {
    let info_existed = file.parent().map(|d| d.exists()).unwrap_or(true);
    let td = docs.text(file)?;
    let existed = td.orig.is_some();
    let cur = td.new.clone().unwrap_or_default();
    if cur.lines().any(|l| l.trim_end_matches('\r') == line) {
        if adopt {
            // our own line from an install that was interrupted
            art_recs.push(json!({
                "kind": "exclude", "file": file.to_string_lossy(), "line": line, "prefix": "",
                "already_present": false, "file_existed": existed, "info_existed": info_existed,
            }));
            return Ok(());
        }
        notes.push(format!(
            "{} already has the line {line}: the kit leaves it alone and will not remove it",
            file.display()
        ));
        art_recs.push(json!({
            "kind": "exclude", "file": file.to_string_lossy(), "line": line,
            "already_present": true, "file_existed": existed, "info_existed": info_existed,
        }));
        return Ok(());
    }
    let eol = eol_of(&cur);
    let mut prefix = String::new();
    let mut t = cur.clone();
    if !t.is_empty() && !t.ends_with('\n') {
        prefix.push_str(eol);
        t.push_str(eol);
    }
    t.push_str(line);
    t.push_str(eol);
    td.new = Some(t);
    let _ = setup;
    art_recs.push(json!({
        "kind": "exclude", "file": file.to_string_lossy(), "line": line, "prefix": prefix,
        "already_present": false, "file_existed": existed, "info_existed": info_existed,
    }));
    Ok(())
}

// ---- remove -------------------------------------------------------------------

/// Plan the removal of an installed setup, or of an install that was never finished.
pub fn uninstall(
    docs: &mut Docs,
    r: &SetupRemove,
    notes: &mut Vec<String>,
    kept: &mut Vec<Kept>,
) -> Result<()> {
    let env = docs.env;
    let mut recs = records(docs)?;
    if !recs.iter().any(|x| x["id"] == r.id.as_str()) {
        // an install that was interrupted left a journal: it says what to take away
        let Some(j) = read_journal(env, &r.id) else {
            return Err(KitError::User(format!(
                "no setup named {:?} is recorded in {}. `kanban-kit setups list` shows the installed ones; if that file was deleted, restore it from {}",
                r.id,
                env.manifest().display(),
                env.backup_dir().display()
            )));
        };
        notes.push(format!(
            "setup {} was never finished: removing what the interrupted install wrote",
            r.id
        ));
        leftovers_of(docs, &j, true, notes);
        recs.push(j);
        let jp = journal_path(env, &r.id);
        let td = docs.text(&jp)?;
        td.new = None;
        td.prune_to = Some(jobs::state_root(env));
    }
    let job_ids: Vec<String> = recs
        .iter()
        .find(|x| x["id"] == r.id.as_str())
        .and_then(|x| x["artifacts"].as_array())
        .map(|a| {
            a.iter()
                .filter(|x| x["kind"] == "job")
                .filter_map(|x| x["job"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    for id in &job_ids {
        if let Some((pid, since)) = crate::jobexec::running(env, id) {
            return Err(KitError::User(format!(
                "job {id} is running now (process {pid} since {since}): wait for it to finish, then remove the setup. Nothing was written"
            )));
        }
    }
    remove_one(docs, &mut recs, &r.id, notes, kept, false)?;
    for id in job_ids {
        drop_job_state(docs, &id, notes);
    }
    Ok(())
}

/// A job that is gone leaves no checkpoint, queue mark or lock behind: a job installed again
/// under the same id starts from scratch, not from the commit the old one stopped at.
pub(crate) fn drop_job_state(docs: &mut Docs, id: &str, notes: &mut Vec<String>) {
    let env = docs.env;
    let mut gone = Vec::new();
    for p in [
        crate::jobrun::state_path(env, id),
        crate::jobrun::pending_path(env, id),
        crate::jobrun::lock_path(env, id),
    ] {
        if !p.exists() {
            continue;
        }
        if let Ok(td) = docs.text(&p) {
            td.new = None;
            td.prune_to = Some(jobs::state_root(env));
            gone.push(p.display().to_string());
        }
    }
    if !gone.is_empty() {
        notes.push(format!(
            "removes the checkpoint of job {id}: {}",
            gone.join(", ")
        ));
    }
}

/// Note a path that a removal left in place, with the reason.
fn keep(kept: &mut Vec<Kept>, path: &str, why: String) {
    kept.push(Kept {
        path: PathBuf::from(path),
        reason: why,
    });
}

/// Would the exclude `line` of `exclude_file` hide `path`? Only the simple forms the kit writes:
/// `/name`, `/dir/` (anchored at the repository root).
fn line_hides(line: &str, exclude_file: &str, path: &str) -> bool {
    let rel = line.trim_start_matches('/');
    let root = exclude_file.strip_suffix("/.git/info/exclude");
    !rel.is_empty()
        && root.is_none_or(|r| path.starts_with(r))
        && if rel.ends_with('/') {
            path.contains(&format!("/{rel}"))
        } else {
            path.ends_with(&format!("/{rel}"))
        }
}

/// Does another record (a setup or an approved lesson) still need the exclude line `a`, which
/// the kit added? A record that found the line already there (because this one had put it
/// there) takes the ownership over, so the line goes with the last record that needs it.
/// Returns (still needed, a setup record changed, a lesson record changed); the records are
/// changed in place and the caller writes them.
pub(crate) fn exclude_handover(
    a: &Value,
    setups: &mut [Value],
    lessons: &mut [Value],
) -> (bool, bool, bool) {
    if a["already_present"].as_bool().unwrap_or(false) {
        return (false, false, false);
    }
    let same = |o: &Value| o["line"] == a["line"] && o["file"] == a["file"];
    let present = |o: &Value| o["already_present"].as_bool().unwrap_or(false);
    let mut heir: Option<(bool, usize, usize)> = None;
    for (ri, r) in setups.iter().enumerate() {
        for (ai, o) in r["artifacts"].as_array().into_iter().flatten().enumerate() {
            if o["kind"] == "exclude" && same(o) {
                if !present(o) {
                    return (true, false, false);
                }
                heir.get_or_insert((true, ri, ai));
            }
        }
    }
    for (ri, r) in lessons.iter().enumerate() {
        for (ai, o) in r["exclude"].as_array().into_iter().flatten().enumerate() {
            if same(o) {
                if !present(o) {
                    return (true, false, false);
                }
                heir.get_or_insert((false, ri, ai));
            }
        }
    }
    match heir {
        Some((true, ri, ai)) => {
            setups[ri]["artifacts"][ai]["already_present"] = Value::Bool(false);
            return (true, true, false);
        }
        Some((false, ri, ai)) => {
            lessons[ri]["exclude"][ai]["already_present"] = Value::Bool(false);
            return (true, false, true);
        }
        None => {}
    }
    // A record that wrote into the file this line hides depends on it even though the router
    // found the line already there and recorded none: it takes the line over.
    let hides = |p: &str| {
        line_hides(
            a["line"].as_str().unwrap_or(""),
            a["file"].as_str().unwrap_or(""),
            p,
        )
    };
    let taken = || {
        json!({"kind": "exclude", "file": a["file"], "line": a["line"], "prefix": "",
               "already_present": false, "file_existed": true, "info_existed": true})
    };
    for r in setups.iter_mut() {
        let depends = r["artifacts"].as_array().is_some_and(|x| {
            x.iter().any(|o| {
                (o["kind"] == "block" || o["kind"] == "file")
                    && o["file"].as_str().is_some_and(hides)
            })
        });
        if depends {
            if let Some(list) = r["artifacts"].as_array_mut() {
                list.push(taken());
            }
            return (true, true, false);
        }
    }
    for r in lessons.iter_mut() {
        if r["file"].as_str().is_some_and(hides) {
            let mut list = r["exclude"].as_array().cloned().unwrap_or_default();
            list.push(taken());
            r["exclude"] = Value::Array(list);
            return (true, false, true);
        }
    }
    (false, false, false)
}

/// Is there a file under `dir` that the plan does not delete? (Looks at most 500 entries deep
/// and wide: a folder that large is not a few converted documents.)
fn files_left(docs: &Docs, dir: &Path, depth: usize) -> bool {
    if depth > 8 {
        return true;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return false;
    };
    for e in rd.flatten().take(500) {
        let p = e.path();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            if files_left(docs, &p, depth + 1) {
                return true;
            }
        } else if docs.leftovers.contains(&p)
            || e.file_name().to_string_lossy().starts_with(".kanban-kit-")
        {
            // the temp or probe file of an interrupted install: it goes in this plan
            continue;
        } else if docs.texts.get(&p).is_none_or(|t| t.new.is_some()) {
            return true;
        }
    }
    false
}

/// Take the exclude line this record added out of its file, unless something still needs it
/// or text of the user's stays in the file it hides.
pub(crate) fn drop_exclude(
    docs: &mut Docs,
    a: &Value,
    others_use: bool,
    notes: &mut Vec<String>,
    kept: &[Kept],
) {
    if a["already_present"].as_bool().unwrap_or(false) {
        return;
    }
    let file = PathBuf::from(a["file"].as_str().unwrap_or(""));
    let line = a["line"].as_str().unwrap_or("");
    if others_use {
        return;
    }
    // a block of yours stays in the file this line hides from git: keep hiding it
    let rel = line.trim_start_matches('/').trim_end_matches('/');
    if !rel.is_empty() && kept.iter().any(|k| k.path.to_string_lossy().ends_with(rel)) {
        notes.push(format!(
            "keeps the exclude line {line} in {}: text of yours is still in that file",
            file.display()
        ));
        return;
    }
    // a folder the line hides still holds files after the removal (the output of a job, for
    // one): keep hiding it, or `git status` would suddenly list it
    if line.ends_with('/') {
        if let Some(root) = file.to_string_lossy().strip_suffix("/.git/info/exclude") {
            let dir = Path::new(root).join(rel);
            if files_left(docs, &dir, 0) {
                notes.push(format!(
                    "keeps the exclude line {line} in {}: files are still in {}",
                    file.display(),
                    dir.display()
                ));
                return;
            }
        }
    }
    let td = match docs.text(&file) {
        Ok(t) => t,
        Err(_) => return,
    };
    let Some(cur) = td.new.clone() else { return };
    let eol = eol_of(&cur);
    let mut lines: Vec<&str> = cur.split_inclusive('\n').collect();
    if let Some(idx) = lines
        .iter()
        .rposition(|l| l.trim_end_matches(['\r', '\n']) == line)
    {
        lines.remove(idx);
        let mut t: String = lines.concat();
        let prefix = a["prefix"].as_str().unwrap_or("");
        if !prefix.is_empty() && t.ends_with(eol) && idx == lines.len() {
            t.truncate(t.len() - eol.len());
        }
        notes.push(format!(
            "removes the exclude line {line} from {}",
            file.display()
        ));
        let created = !a["file_existed"].as_bool().unwrap_or(true);
        if created && t.trim().is_empty() {
            td.new = None;
            if !a["info_existed"].as_bool().unwrap_or(true) {
                td.prune_to = file
                    .parent()
                    .and_then(|p| p.parent())
                    .map(Path::to_path_buf);
            }
        } else {
            td.new = Some(t);
        }
    } else {
        notes.push(format!(
            "the line {line} is no longer in {}",
            file.display()
        ));
    }
}

/// Undo one installed setup, last artifact first; what no longer matches is kept and reported.
fn remove_one(
    docs: &mut Docs,
    recs: &mut Vec<Value>,
    id: &str,
    notes: &mut Vec<String>,
    kept: &mut Vec<Kept>,
    keep_excludes: bool,
) -> Result<()> {
    let pos = recs
        .iter()
        .position(|x| x["id"] == id)
        .expect("checked by the caller");
    let rec = recs.remove(pos);
    let env = docs.env;
    let arts = rec["artifacts"].as_array().cloned().unwrap_or_default();
    // Undo in reverse order of installation.
    for a in arts.iter().rev() {
        let kind = a["kind"].as_str().unwrap_or("");
        match kind {
            "block" | "git-hook" => {
                let (style, what, bid) = if kind == "block" {
                    (Style::Html, "block", a["block"].as_str().unwrap_or(""))
                } else {
                    (Style::Hash, "hook", a["event"].as_str().unwrap_or(""))
                };
                let file = PathBuf::from(a["file"].as_str().unwrap_or(""));
                let td = match docs.text(&file) {
                    Ok(t) => t,
                    Err(e) => {
                        keep(
                            kept,
                            a["file"].as_str().unwrap_or(""),
                            format!("could not be read ({e}); the {kind} of {id} was not removed"),
                        );
                        continue;
                    }
                };
                let Some(cur) = td.new.clone() else {
                    notes.push(format!(
                        "{} is already gone: nothing to remove for {kind} {bid}",
                        file.display()
                    ));
                    continue;
                };
                let what_text = if kind == "git-hook" {
                    format!("git hook lines for {bid} in {}", file.display())
                } else {
                    format!("block {bid} in {}", file.display())
                };
                match remove_region(
                    &cur,
                    style,
                    id,
                    what,
                    bid,
                    a["sha"].as_str().unwrap_or(""),
                    a["prefix"].as_str().unwrap_or(""),
                ) {
                    Removed::Done(t) => {
                        notes.push(format!("removes {what_text}"));
                        let created = !a["file_existed"].as_bool().unwrap_or(true);
                        let empty = t.trim().is_empty()
                            || (kind == "git-hook" && t.trim() == "#!/bin/sh");
                        if created && empty {
                            td.new = None;
                            if !a["dir_existed"].as_bool().unwrap_or(true) {
                                td.prune_to = file
                                    .parent()
                                    .and_then(|p| p.parent())
                                    .map(Path::to_path_buf);
                            }
                        } else {
                            td.new = Some(t);
                        }
                    }
                    Removed::Edited => keep(
                        kept,
                        a["file"].as_str().unwrap_or(""),
                        format!("kept (edited by you): the {kind} {bid} of setup {id} stays as it is, with its markers"),
                    ),
                    Removed::Missing => notes.push(format!(
                        "the {kind} {bid} of setup {id} is no longer in {} (removed by hand): nothing to do",
                        file.display()
                    )),
                    Removed::Broken => keep(
                        kept,
                        a["file"].as_str().unwrap_or(""),
                        format!("the markers of the {kind} {bid} of setup {id} are damaged: nothing was removed; fix them by hand"),
                    ),
                }
            }
            "exclude" => {
                // an update writes the artifacts again over the old ones: the lines stay
                // where they are and the new record takes them over
                if keep_excludes {
                    continue;
                }
                let mut lessons = crate::lesson::records(docs)?;
                let (others, _, lessons_changed) =
                    exclude_handover(a, recs.as_mut_slice(), &mut lessons);
                if lessons_changed {
                    crate::lesson::set_records(docs, lessons)?;
                }
                drop_exclude(docs, a, others, notes, kept);
            }
            "file" => {
                let file = PathBuf::from(a["file"].as_str().unwrap_or(""));
                // a file that was there before the install (with the same text) was adopted, not
                // made: it stays
                if a["file_existed"].as_bool().unwrap_or(false) {
                    notes.push(format!(
                        "keeps {}: it was there before the setup was installed",
                        file.display()
                    ));
                    continue;
                }
                let td = match docs.text(&file) {
                    Ok(t) => t,
                    Err(_) => continue,
                };
                match &td.new {
                    None => notes.push(format!("{} is already gone", file.display())),
                    Some(cur) => {
                        if sha_hex(cur) == a["sha"].as_str().unwrap_or("") {
                            td.new = None;
                            if let Some(top) = a["top_created"].as_str() {
                                td.prune_to = Path::new(top).parent().map(Path::to_path_buf);
                            }
                            notes.push(format!("removes the file {}", file.display()));
                        } else {
                            keep(
                                kept,
                                a["file"].as_str().unwrap_or(""),
                                format!("kept (edited by you): the file of setup {id} stays"),
                            );
                        }
                    }
                }
            }
            "job" => {
                let file = PathBuf::from(a["file"].as_str().unwrap_or(""));
                let td = match docs.text(&file) {
                    Ok(t) => t,
                    Err(_) => continue,
                };
                match &td.new {
                    None => {}
                    Some(cur) => {
                        // `enabled` is the user's switch: compare with it normalised
                        if job_unchanged(cur, &a["spec"], a["sha"].as_str().unwrap_or("")) {
                            td.new = None;
                            td.prune_to = Some(jobs::state_root(env));
                            notes.push(format!(
                                "removes the job file {} (its run history stays in {})",
                                file.display(),
                                jobs::state_root(env).display()
                            ));
                        } else {
                            keep(
                                kept,
                                a["file"].as_str().unwrap_or(""),
                                format!("kept (edited by you): the job file of setup {id} stays"),
                            );
                        }
                    }
                }
            }
            "schedule-record" => {}
            other => notes.push(format!(
                "the record of setup {id} lists an artifact of kind {other:?} that this kanban-kit does not know: nothing was removed for it"
            )),
        }
    }
    for a in &arts {
        if a["kind"] == "schedule-record" {
            notes.push(format!(
                "setup {id} recorded a scheduled task {:?} in the Claude Desktop app: the kit cannot delete it, remove it there",
                a["name"].as_str().unwrap_or("")
            ));
        }
    }
    let lessons = crate::lesson::read_records(env)
        .iter()
        .filter(|l| {
            l["job"]
                .as_str()
                .map(|j| {
                    rec["artifacts"]
                        .as_array()
                        .map(|a| a.iter().any(|x| x["job"] == j))
                        .unwrap_or(false)
                })
                .unwrap_or(false)
        })
        .count();
    if lessons > 0 {
        notes.push(format!(
            "kept: {lessons} approved lesson(s) stay in your files; `kanban-kit setups remove {id} --lessons` or `kanban-kit inbox forget N` takes them out"
        ));
    }
    set_records(docs, recs.clone())?;
    Ok(())
}

/// A job file is the kit's when it equals what was installed, apart from the switches that
/// are the user's: `enabled` and the budget.
fn job_unchanged(cur: &str, installed: &Value, sha: &str) -> bool {
    if sha_hex(cur) == sha {
        return true;
    }
    let Ok(mut c) = serde_json::from_str::<Value>(cur) else {
        return false;
    };
    for k in ["enabled", "budget"] {
        c[k] = installed[k].clone();
    }
    &c == installed
}

// ---- reading ----------------------------------------------------------------

/// What no longer matches the record: a block, hook line, exclude line, job or file that is
/// gone or was changed by hand. One sentence each.
pub fn drift(rec: &Value) -> Vec<String> {
    let id = rec["id"].as_str().unwrap_or("");
    let mut out = Vec::new();
    for a in rec["artifacts"].as_array().cloned().unwrap_or_default() {
        let kind = a["kind"].as_str().unwrap_or("");
        let file = a["file"].as_str().unwrap_or("");
        let text = std::fs::read_to_string(file).ok();
        match kind {
            "block" | "git-hook" => {
                let (style, what, bid) = if kind == "block" {
                    (Style::Html, "block", a["block"].as_str().unwrap_or(""))
                } else {
                    (Style::Hash, "hook", a["event"].as_str().unwrap_or(""))
                };
                let Some(t) = text else {
                    out.push(format!("{kind} {bid}: {file} is missing"));
                    continue;
                };
                let b = marker(style, "begin", id, what, bid);
                let e = marker(style, "end", id, what, bid);
                match find_region(&t, &b, &e) {
                    Look::None => out.push(format!("{kind} {bid}: gone from {file}")),
                    Look::Broken => {
                        out.push(format!("{kind} {bid}: its markers in {file} are damaged"))
                    }
                    Look::One(f) => {
                        let body = norm(&t[f.body.clone()]);
                        if sha_hex(body.trim_end_matches('\n')) != a["sha"].as_str().unwrap_or("") {
                            out.push(format!("{kind} {bid}: changed by you in {file}"));
                        }
                    }
                }
            }
            "exclude" => {
                if a["already_present"].as_bool().unwrap_or(false) {
                    continue;
                }
                let line = a["line"].as_str().unwrap_or("");
                if !text
                    .map(|t| t.lines().any(|l| l.trim_end_matches('\r') == line))
                    .unwrap_or(false)
                {
                    out.push(format!("exclude line {line}: gone from {file}"));
                }
            }
            "job" | "file" if text.is_none() => {
                out.push(format!(
                    "{kind} {}: {file} is missing",
                    a["job"].as_str().unwrap_or("")
                ));
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_is_added_and_removed_byte_for_byte() {
        for orig in [
            "",
            "line one\nline two\n",
            "no newline at end",
            "a\r\nb\r\n",
        ] {
            let a = add_region(
                orig,
                Style::Html,
                "s",
                "block",
                "b",
                "hello\nworld",
                true,
                false,
            )
            .unwrap();
            assert!(
                a.text.contains("kanban-kit:begin setup=s block=b"),
                "{orig:?}"
            );
            let Removed::Done(back) = remove_region(
                &a.text,
                Style::Html,
                "s",
                "block",
                "b",
                &a.body_sha,
                &a.prefix,
            ) else {
                panic!("not removed for {orig:?}")
            };
            assert_eq!(back, orig, "round trip of {orig:?}");
        }
    }

    #[test]
    fn crlf_file_gets_crlf_region() {
        let a = add_region(
            "a\r\nb\r\n",
            Style::Html,
            "s",
            "block",
            "b",
            "x\ny",
            false,
            false,
        )
        .unwrap();
        assert!(a.text.contains("x\r\ny\r\n"));
        assert!(!a.text.replace("\r\n", "").contains('\n'));
    }

    #[test]
    fn edited_block_is_kept() {
        let a = add_region(
            "top\n",
            Style::Html,
            "s",
            "block",
            "b",
            "hello",
            true,
            false,
        )
        .unwrap();
        let edited = a.text.replace("hello", "hello there");
        assert!(matches!(
            remove_region(
                &edited,
                Style::Html,
                "s",
                "block",
                "b",
                &a.body_sha,
                &a.prefix
            ),
            Removed::Edited
        ));
    }

    #[test]
    fn user_text_after_the_block_survives_removal() {
        let a = add_region(
            "top\n",
            Style::Html,
            "s",
            "block",
            "b",
            "hello",
            true,
            false,
        )
        .unwrap();
        let with_user = format!("{}my own line\n", a.text);
        let Removed::Done(t) = remove_region(
            &with_user,
            Style::Html,
            "s",
            "block",
            "b",
            &a.body_sha,
            &a.prefix,
        ) else {
            panic!()
        };
        assert_eq!(t, "top\nmy own line\n");
    }

    #[test]
    fn unbalanced_markers_are_not_guessed() {
        let a = add_region(
            "top\n",
            Style::Html,
            "s",
            "block",
            "b",
            "hello",
            true,
            false,
        )
        .unwrap();
        let broken = a
            .text
            .replace("<!-- kanban-kit:end setup=s block=b -->", "");
        assert!(matches!(
            remove_region(
                &broken,
                Style::Html,
                "s",
                "block",
                "b",
                &a.body_sha,
                &a.prefix
            ),
            Removed::Broken
        ));
        assert!(add_region(&broken, Style::Html, "s", "block", "b", "x", true, false).is_err());
    }

    #[test]
    fn adding_twice_keeps_one_region() {
        let a = add_region(
            "top\n",
            Style::Html,
            "s",
            "block",
            "b",
            "hello",
            true,
            false,
        )
        .unwrap();
        let b = add_region(
            &a.text,
            Style::Html,
            "s",
            "block",
            "b",
            "hello",
            true,
            false,
        )
        .unwrap();
        assert_eq!(a.text, b.text);
        assert_eq!(b.text.matches("kanban-kit:begin").count(), 1);
    }

    #[test]
    fn hook_region_goes_before_a_top_level_exit() {
        let orig = "#!/bin/sh\necho one\nexit 0\n";
        let a = add_region(
            orig,
            Style::Hash,
            "s",
            "hook",
            "post-commit",
            "kit run",
            false,
            true,
        )
        .unwrap();
        let begin = a.text.find("kanban-kit:begin").unwrap();
        let exit = a.text.find("exit 0").unwrap();
        assert!(begin < exit);
        let Removed::Done(back) = remove_region(
            &a.text,
            Style::Hash,
            "s",
            "hook",
            "post-commit",
            &a.body_sha,
            &a.prefix,
        ) else {
            panic!()
        };
        assert_eq!(back, orig);
    }

    #[test]
    fn hook_region_is_appended_when_there_is_no_exit() {
        let orig = "#!/bin/sh\necho one\n";
        let a = add_region(
            orig,
            Style::Hash,
            "s",
            "hook",
            "post-commit",
            "kit run",
            false,
            true,
        )
        .unwrap();
        assert!(a.text.starts_with(orig));
    }

    #[test]
    fn python_hook_is_not_a_shell_hook() {
        assert!(!shell_hook("#!/usr/bin/env python3\nprint(1)\n"));
        assert!(shell_hook("#!/bin/sh\n"));
        assert!(shell_hook("#!/usr/bin/env bash\n"));
        assert!(shell_hook("no shebang\n"));
    }

    #[test]
    fn setup_file_is_validated() {
        let ok = r#"{"id":"s1","version":"1","artifacts":[{"kind":"exclude","line":"/.kk/"}]}"#;
        assert!(SetupDef::parse(ok).is_ok());
        for bad in [
            r#"{"id":"S 1","version":"1","artifacts":[{"kind":"exclude","line":"x"}]}"#,
            r#"{"id":"s1","version":"x","artifacts":[{"kind":"exclude","line":"x"}]}"#,
            r#"{"id":"s1","version":"1","artifacts":[]}"#,
            r#"{"id":"s1","version":"1","artifacts":[{"kind":"block","dest":"team-wide","id":"b","text":"t"}]}"#,
            r#"{"id":"s1","version":"1","artifacts":[{"kind":"block","dest":"personal-project","id":"b","text":"<!-- kanban-kit:begin x -->"}]}"#,
            r#"{"id":"s1","version":"1","artifacts":[{"kind":"git-hook","event":"pre-rebase"}]}"#,
        ] {
            assert!(SetupDef::parse(bad).is_err(), "{bad}");
        }
    }
}
