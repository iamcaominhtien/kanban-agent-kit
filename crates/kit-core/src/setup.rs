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
use crate::jobs::{self, JobSpec};
use crate::paths::Env;
use crate::plan::{Docs, Kept};
use crate::router::{self, Category, Destination};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

pub const RECORD_V: u64 = 1;

#[derive(Clone, Debug)]
pub enum Artifact {
    Block {
        /// A router category: `personal-project`, `personal-all` or `exploratory`.
        dest: String,
        id: String,
        text: String,
    },
    Exclude {
        line: String,
    },
    GitHook {
        event: String,
    },
    Job {
        job: Box<JobSpec>,
    },
    ScheduleRecord {
        name: String,
        note: String,
    },
}

#[derive(Clone, Debug)]
pub struct SetupDef {
    pub id: String,
    pub version: String,
    pub description: String,
    pub artifacts: Vec<Artifact>,
}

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

fn artifact_from(v: &Value) -> Result<Artifact> {
    let kind = str_field(v, "kind", "an artifact")?;
    match kind.as_str() {
        "block" => Ok(Artifact::Block {
            dest: str_field(v, "dest", "block")?,
            id: str_field(v, "id", "block")?,
            text: str_field(v, "text", "block")?,
        }),
        "exclude" => Ok(Artifact::Exclude { line: str_field(v, "line", "exclude")? }),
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
            "invalid setup file: unknown artifact kind {other:?}: expected block, exclude, git-hook, job or schedule-record"
        ))),
    }
}

impl SetupDef {
    pub fn parse(text: &str) -> Result<SetupDef> {
        let v: Value = serde_json::from_str(text)
            .map_err(|e| KitError::User(format!("invalid setup file: {e}")))?;
        let arts = v
            .get("artifacts")
            .and_then(Value::as_array)
            .ok_or_else(|| {
                KitError::User("invalid setup file: missing \"artifacts\" list".into())
            })?;
        let d = SetupDef {
            id: str_field(&v, "id", "the setup")?,
            version: str_field(&v, "version", "the setup")?,
            description: v
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            artifacts: arts.iter().map(artifact_from).collect::<Result<Vec<_>>>()?,
        };
        d.validate()?;
        Ok(d)
    }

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

#[derive(Clone, Debug)]
pub struct SetupInstall {
    pub def: SetupDef,
    /// Absolute path of the kanban-kit binary the hook lines run.
    pub binary: PathBuf,
    /// Allow appending to a git hook that lives in a folder the team tracks.
    pub allow_tracked_hook: bool,
    /// Replace an installed setup of the same id (an update).
    pub replace: bool,
}

#[derive(Clone, Debug)]
pub struct SetupRemove {
    pub id: String,
}

// ---- marked regions -------------------------------------------------------

#[derive(Clone, Copy)]
pub(crate) enum Style {
    Html,
    Hash,
}

pub(crate) fn marker(style: Style, edge: &str, setup: &str, what: &str, id: &str) -> String {
    match style {
        Style::Html => format!("<!-- kanban-kit:{edge} setup={setup} {what}={id} -->"),
        Style::Hash => format!("# kanban-kit:{edge} setup={setup} {what}={id}"),
    }
}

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
    pub start: usize,
    pub end: usize,
    pub body: std::ops::Range<usize>,
}

pub(crate) enum Look {
    None,
    One(Found),
    /// Markers are not balanced or appear more than once: do not guess.
    Broken,
}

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
    pub text: String,
    /// The text put before the region (a line break the file lacked, a blank line).
    pub prefix: String,
    pub body_sha: String,
}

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

pub(crate) enum Removed {
    Done(String),
    /// The text between the markers is not what the kit wrote.
    Edited,
    Missing,
    Broken,
}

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

pub(crate) fn manifest_value<'a, 'b>(docs: &'b mut Docs<'a>) -> Result<&'b mut Value> {
    let mp = docs.env.manifest();
    let d = docs.get(&mp, false)?;
    Ok(&mut d.value)
}

pub fn records(docs: &mut Docs) -> Result<Vec<Value>> {
    let mp = docs.env.manifest();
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
            Ok(a.clone())
        }
        Some(_) => Err(KitError::User(format!(
            "{}: \"setups\" must be an array",
            mp.display()
        ))),
    }
}

fn set_records(docs: &mut Docs, list: Vec<Value>) -> Result<()> {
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
                    "{}: not valid JSON ({e}). Fix it by hand or delete it: kanban-kit then forgets what it installed",
                    mp.display()
                ))
            })?;
            Ok(v.get("setups")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default())
        }
    }
}

// ---- install ------------------------------------------------------------------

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

pub fn install(
    docs: &mut Docs,
    i: &SetupInstall,
    notes: &mut Vec<String>,
    kept: &mut Vec<Kept>,
) -> Result<()> {
    let def = &i.def;
    def.validate()?;
    let mut recs = records(docs)?;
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
        remove_one(docs, &mut recs, &def.id, notes, kept)?;
    } else if i.replace {
        notes.push(format!("setup {} was not installed: installing it", def.id));
    }

    let env = docs.env;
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
                    add_exclude(docs, &def.id, &ex_file, &line, notes, &mut art_recs)?;
                }
                let td = docs.text(&file)?;
                let cur = td.new.clone().unwrap_or_default();
                let existed = td.orig.is_some() && !only_kit_regions(&cur, false);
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
                add_exclude(docs, &def.id, &ex, line, notes, &mut art_recs)?;
            }
            Artifact::GitHook { event } => {
                let hd = gitx::hooks_dir(&env.project_top).ok_or_else(|| {
                    KitError::User(
                        "this folder is not inside a git repository: there is no hook to add"
                            .into(),
                    )
                })?;
                if hd.tracked && !i.allow_tracked_hook {
                    return Err(KitError::User(format!(
                        "git hooks are read from {}, a folder the team tracks: appending would change a shared file. Nothing was written. Add --allow-tracked-hook to do it anyway",
                        hd.dir.display()
                    )));
                }
                let file = hd.dir.join(event);
                let td = docs.text(&file)?;
                let cur = td.new.clone().unwrap_or_default();
                let existed = td.orig.is_some() && !only_kit_regions(&cur, true);
                if !shell_hook(&cur) {
                    return Err(KitError::User(format!(
                        "the {event} hook {} is not a shell script: kanban-kit cannot append to it. Nothing was written. Add the call to it by hand: {} jobs fire --event {event} --repo {}",
                        file.display(),
                        shell_arg(&i.binary),
                        shell_arg(&env.project_top)
                    )));
                }
                let line = format!(
                    "{} jobs fire --event {event} --repo {} >/dev/null 2>&1 || true",
                    shell_arg(&i.binary),
                    shell_arg(&env.project_top)
                );
                let (base, shebang_added) = if cur.is_empty() {
                    ("#!/bin/sh\n".to_string(), true)
                } else {
                    (cur.clone(), false)
                };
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
                if !existed {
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
                spec.validate()?;
                let path = jobs::job_path(env, &spec.id);
                let td = docs.text(&path)?;
                if td.orig.is_some() {
                    let same = td.orig.as_deref() == Some(spec.to_json().as_str());
                    if !same {
                        return Err(KitError::Conflict(format!(
                            "{} already exists and is not this setup's job file",
                            path.display()
                        )));
                    }
                }
                let existed = td.orig.is_some();
                let json = spec.to_json();
                td.new = Some(json.clone());
                td.prune_to = Some(jobs::state_root(env));
                art_recs.push(json!({
                    "kind": "job", "file": path.to_string_lossy(), "job": spec.id,
                    "sha": sha_hex(&json), "file_existed": existed,
                }));
            }
            Artifact::ScheduleRecord { name, note } => {
                art_recs.push(json!({
                    "kind": "schedule-record", "name": name, "note": note,
                    "where": "claude-desktop",
                }));
            }
        }
    }
    let mut rec = Map::new();
    rec.insert("v".into(), json!(RECORD_V));
    rec.insert("id".into(), json!(def.id));
    rec.insert("version".into(), json!(def.version));
    rec.insert("description".into(), json!(def.description));
    rec.insert("project".into(), json!(env.project_key()));
    rec.insert("artifacts".into(), Value::Array(art_recs));
    recs.push(Value::Object(rec));
    set_records(docs, recs)?;
    Ok(())
}

pub(crate) fn add_exclude(
    docs: &mut Docs,
    setup: &str,
    file: &Path,
    line: &str,
    notes: &mut Vec<String>,
    art_recs: &mut Vec<Value>,
) -> Result<()> {
    let info_existed = file.parent().map(|d| d.exists()).unwrap_or(true);
    let td = docs.text(file)?;
    let existed = td.orig.is_some();
    let cur = td.new.clone().unwrap_or_default();
    if cur.lines().any(|l| l.trim_end_matches('\r') == line) {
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

pub fn uninstall(
    docs: &mut Docs,
    r: &SetupRemove,
    notes: &mut Vec<String>,
    kept: &mut Vec<Kept>,
) -> Result<()> {
    let mut recs = records(docs)?;
    if !recs.iter().any(|x| x["id"] == r.id.as_str()) {
        return Err(KitError::User(format!(
            "no setup named {:?} is recorded; `kanban-kit setups list` shows the installed ones. If an install was interrupted, `kanban-kit doctor` names what it left",
            r.id
        )));
    }
    remove_one(docs, &mut recs, &r.id, notes, kept)
}

fn keep(kept: &mut Vec<Kept>, path: &str, why: String) {
    kept.push(Kept {
        path: PathBuf::from(path),
        reason: why,
    });
}

fn remove_one(
    docs: &mut Docs,
    recs: &mut Vec<Value>,
    id: &str,
    notes: &mut Vec<String>,
    kept: &mut Vec<Kept>,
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
                        let created = !a["file_existed"].as_bool().unwrap_or(true);
                        let empty = t.trim().is_empty() || (kind == "git-hook" && t.trim() == "#!/bin/sh");
                        if created && empty {
                            td.new = None;
                            if !a["dir_existed"].as_bool().unwrap_or(true) {
                                td.prune_to = file.parent().and_then(|p| p.parent()).map(Path::to_path_buf);
                            }
                        } else {
                            td.new = Some(t);
                        }
                    }
                    Removed::Edited => keep(
                        kept,
                        a["file"].as_str().unwrap_or(""),
                        format!("you changed the text of the {kind} {bid} of setup {id}: it stays as it is, with its markers"),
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
                if a["already_present"].as_bool().unwrap_or(false) {
                    continue;
                }
                let file = PathBuf::from(a["file"].as_str().unwrap_or(""));
                let line = a["line"].as_str().unwrap_or("");
                // another setup of ours may still need this line
                let others = recs.iter().any(|r| {
                    r["artifacts"]
                        .as_array()
                        .map(|x| {
                            x.iter().any(|o| {
                                o["kind"] == "exclude"
                                    && o["file"] == a["file"]
                                    && o["line"] == a["line"]
                                    && !o["already_present"].as_bool().unwrap_or(false)
                            })
                        })
                        .unwrap_or(false)
                });
                if others {
                    continue;
                }
                let td = match docs.text(&file) {
                    Ok(t) => t,
                    Err(_) => continue,
                };
                let Some(cur) = td.new.clone() else { continue };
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
                        if json_same_but_enabled(cur, a["sha"].as_str().unwrap_or("")) {
                            td.new = None;
                            td.prune_to = Some(jobs::state_root(env));
                        } else {
                            keep(
                                kept,
                                a["file"].as_str().unwrap_or(""),
                                format!("you changed the job file of setup {id}: it stays"),
                            );
                        }
                    }
                }
            }
            _ => {}
        }
        // a record of a scheduled task has nothing on disk to undo; the preview names it
    }
    for a in &arts {
        if a["kind"] == "schedule-record" {
            notes.push(format!(
                "setup {id} recorded a scheduled task {:?} in the Claude Desktop app: the kit cannot delete it, remove it there",
                a["name"].as_str().unwrap_or("")
            ));
        }
    }
    set_records(docs, recs.clone())?;
    Ok(())
}

/// A job file is the kit's when it equals what was installed, apart from the `enabled` switch.
fn json_same_but_enabled(cur: &str, installed_sha: &str) -> bool {
    if sha_hex(cur) == installed_sha {
        return true;
    }
    let Ok(mut v) = serde_json::from_str::<Value>(cur) else {
        return false;
    };
    for en in [true, false] {
        v["enabled"] = json!(en);
        let mut s = serde_json::to_string_pretty(&v).unwrap_or_default();
        s.push('\n');
        if sha_hex(&s) == installed_sha {
            return true;
        }
    }
    false
}

// ---- reading ----------------------------------------------------------------

/// Setup ids that left marked regions behind with no record (an install that was killed midway).
pub fn unrecorded(env: &Env) -> Vec<(String, PathBuf)> {
    let recorded: Vec<String> = read_records(env)
        .unwrap_or_default()
        .iter()
        .filter_map(|r| r["id"].as_str().map(str::to_string))
        .collect();
    let mut files: Vec<PathBuf> = vec![
        env.project_main.join("CLAUDE.local.md"),
        env.project_top.join("CLAUDE.local.md"),
        env.home.join(".claude/CLAUDE.md"),
    ];
    if let Some(hd) = gitx::hooks_dir(&env.project_top) {
        for e in jobs::GIT_EVENTS {
            files.push(hd.dir.join(e));
        }
    }
    files.sort();
    files.dedup();
    let mut out = Vec::new();
    for f in files {
        let Ok(text) = std::fs::read_to_string(&f) else {
            continue;
        };
        for line in text.lines() {
            if let Some(rest) = line.split("kanban-kit:begin setup=").nth(1) {
                let id = rest.split_whitespace().next().unwrap_or("").to_string();
                if !id.is_empty()
                    && !recorded.contains(&id)
                    && !out
                        .iter()
                        .any(|(i, p): &(String, PathBuf)| *i == id && *p == f)
                {
                    out.push((id, f.clone()));
                }
            }
        }
    }
    out
}

/// Remove the marked regions of an unrecorded setup (an install that was interrupted).
pub fn clean_unrecorded(docs: &mut Docs, id: &str, notes: &mut Vec<String>) -> Result<usize> {
    let found: Vec<PathBuf> = unrecorded(docs.env)
        .into_iter()
        .filter(|(i, _)| i == id)
        .map(|(_, p)| p)
        .collect();
    if found.is_empty() {
        return Err(KitError::User(format!(
            "no setup named {id:?} is recorded and no marked text of it was found"
        )));
    }
    let mut n = 0;
    for f in found {
        let td = docs.text(&f)?;
        let Some(cur) = td.new.clone() else { continue };
        let mut text = cur;
        while let Some(pos) = text.find(&format!("kanban-kit:begin setup={id} ")) {
            let line_end = text[pos..]
                .find('\n')
                .map(|i| pos + i)
                .unwrap_or(text.len());
            let begin_line = &text[pos..line_end];
            let style_hash = text[..pos]
                .rsplit('\n')
                .next()
                .map(|s| s.trim_start().starts_with('#'))
                .unwrap_or(false);
            let what_id = begin_line.split_whitespace().nth(2).unwrap_or("");
            let (what, bid) = what_id.split_once('=').unwrap_or(("block", ""));
            let style = if style_hash { Style::Hash } else { Style::Html };
            let b = marker(style, "begin", id, what, bid);
            let e = marker(style, "end", id, what, bid);
            match find_region(&text, &b, &e) {
                Look::One(fnd) => {
                    text.replace_range(fnd.start..fnd.end, "");
                    n += 1;
                }
                _ => {
                    notes.push(format!(
                        "{}: damaged markers of {id}: left as they are",
                        f.display()
                    ));
                    break;
                }
            }
        }
        td.new = if text.trim().is_empty() || text.trim() == "#!/bin/sh" {
            None
        } else {
            Some(text)
        };
    }
    Ok(n)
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
