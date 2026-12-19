//! Planning and writing: turns a change into file edits, writes them all, and undoes them if one fails.
use crate::changes::{self, Change};
use crate::error::{KitError, Result};
use crate::install::{self, Op};
use crate::items::{self, Item, Scope};
use crate::jsondoc::Doc;
use crate::paths::Env;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// A plain (non-JSON) file an install creates, replaces or removes: a skill, an agent
/// definition, a script. `orig` is the text on disk when planning started.
pub struct TextDoc {
    /// Path of the plain file to create, replace or remove; also its key in `Docs::texts`.
    pub path: PathBuf,
    /// The text on disk when planning started; None if the file did not exist.
    pub orig: Option<String>,
    /// `None` = the file will not exist afterwards.
    pub new: Option<String>,
    /// Permission bits for the file; None keeps the existing ones, or 0644 for a new file.
    pub mode: Option<u32>,
    /// Remove empty parent folders up to (not including) this one after a removal.
    pub prune_to: Option<PathBuf>,
    /// A journal: written first, deleted when the whole commit succeeded, never shown. It is
    /// how an install that was killed half-way is recognised afterwards.
    pub ephemeral: bool,
}

/// What is on disk at a path that is meant to hold a plain text file.
pub enum Disk {
    /// Nothing is at the path.
    Missing,
    /// A regular file, read as UTF-8 text.
    Text(String),
    /// A directory, a symlink, or bytes that are not UTF-8.
    Other(String),
}

/// A planned directory move (used for safely stashing/restoring standalone Antigravity skills).
#[derive(Clone, Debug)]
pub struct DirMove {
    /// Current path of the directory to move.
    pub from: PathBuf,
    /// Destination path for the moved directory.
    pub to: PathBuf,
}

/// Lazily loaded config files, shared by one planning pass.
pub struct Docs<'a> {
    /// The paths of the home and project this planning pass works on.
    pub env: &'a Env,
    /// Whether JSON files may be rewritten in a uniform style when an edit fails.
    pub reformat: bool,
    /// JSON documents loaded so far in this pass, by path.
    pub map: BTreeMap<PathBuf, Doc>,
    /// Plain text files loaded so far in this pass, by path.
    pub texts: BTreeMap<PathBuf, TextDoc>,
    /// Planned directory moves (e.g. stashing or restoring standalone user skills).
    pub moves: Vec<DirMove>,
    /// Temp files and empty folders an interrupted install left: removed after the commit.
    pub leftovers: Vec<PathBuf>,
}

impl<'a> Docs<'a> {
    /// An empty planning pass with nothing loaded yet.
    pub fn new(env: &'a Env, reformat: bool) -> Self {
        Docs {
            env,
            reformat,
            map: BTreeMap::new(),
            texts: BTreeMap::new(),
            moves: Vec::new(),
            leftovers: Vec::new(),
        }
    }

    /// Look at a path without following a final symlink.
    pub fn disk(path: &Path) -> Disk {
        match fs::symlink_metadata(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Disk::Missing,
            Err(e) => Disk::Other(e.to_string()),
            Ok(md) if md.file_type().is_symlink() => Disk::Other("it is a symlink".into()),
            Ok(md) if !md.is_file() => Disk::Other("it is not a regular file".into()),
            Ok(_) => match fs::read_to_string(path) {
                Ok(t) => Disk::Text(t),
                Err(e) => Disk::Other(e.to_string()),
            },
        }
    }

    /// Start editing a plain text file. A symlink, a directory or a non-UTF-8 file is refused.
    pub fn text(&mut self, path: &Path) -> Result<&mut TextDoc> {
        if !self.texts.contains_key(path) {
            let orig = match Docs::disk(path) {
                Disk::Missing => None,
                Disk::Text(t) => Some(t),
                Disk::Other(why) => {
                    return Err(KitError::User(format!(
                        "{}: kanban-kit will not touch it ({why})",
                        path.display()
                    )))
                }
            };
            self.texts.insert(
                path.to_path_buf(),
                TextDoc {
                    path: path.to_path_buf(),
                    new: orig.clone(),
                    orig,
                    mode: None,
                    prune_to: None,
                    ephemeral: false,
                },
            );
        }
        Ok(self.texts.get_mut(path).expect("just inserted"))
    }
    /// The JSON document at this path, loaded on first use and kept for the pass.
    pub fn get(&mut self, path: &Path, backup: bool) -> Result<&mut Doc> {
        if !self.map.contains_key(path) {
            let d = Doc::load(path, backup, self.reformat)?;
            self.map.insert(path.to_path_buf(), d);
        }
        Ok(self.map.get_mut(path).expect("just inserted"))
    }
}

/// One file that a plan changes: its old and new text, its diff and how to write it.
pub struct FilePlan {
    /// The file as the user knows it.
    pub path: PathBuf,
    /// Where the bytes are written: the real file behind a symlink.
    pub write_path: PathBuf,
    /// The text on disk now; None if the file does not exist yet.
    pub old: Option<String>,
    /// The text to write; empty when the file is removed.
    pub new: String,
    /// A unified diff from the old text to the new, for the user to read.
    pub diff: String,
    /// Whether the old text is saved in the backup folder before writing.
    pub backup: bool,
    /// A plain text file (skill, agent, script), not a JSON config.
    pub text: bool,
    /// Delete the file (`new` is empty).
    pub remove: bool,
    /// Permission bits for the written file; None keeps the existing ones, or 0644 for a new file.
    pub mode: Option<u32>,
    /// After a removal, empty parent folders are removed up to this folder.
    pub prune_to: Option<PathBuf>,
    /// See `TextDoc::ephemeral`: not part of what the user sees or approves.
    pub ephemeral: bool,
}

/// Something an uninstall left on purpose, and why.
pub struct Kept {
    /// Path the uninstall left in place; `reason` says why it was kept.
    pub path: PathBuf,
    /// Why it was left in place, shown to the user.
    pub reason: String,
}

/// What a planning pass would do: the file changes, directory moves, notes and kept paths.
pub struct Plan {
    /// One entry per file the pass writes or removes, including any install journal (`ephemeral`).
    pub files: Vec<FilePlan>,
    /// Directory moves executed before file writes (and rolled back on write failure).
    pub moves: Vec<DirMove>,
    /// Messages for the user about what the plan does.
    pub notes: Vec<String>,
    /// Paths an uninstall left on purpose, with the reasons.
    pub kept: Vec<Kept>,
    /// Temp files (`.kanban-kit-*.tmp`) and folders an interrupted install left behind. A file
    /// is removed only by that name pattern, a folder only when it is empty.
    pub leftovers: Vec<PathBuf>,
}

impl Plan {
    /// True when a file the user would see changes (the install journal does not count).
    pub fn changed(&self) -> bool {
        self.files.iter().any(|f| !f.ephemeral)
            || !self.moves.is_empty()
            || !self.leftovers.is_empty()
    }

    /// The files the user sees and approves: everything but the install journal.
    pub fn visible(&self) -> impl Iterator<Item = &FilePlan> {
        self.files.iter().filter(|f| !f.ephemeral)
    }
}

/// A file that was written, and the backup copy taken before it, if any.
pub struct Written {
    /// The user-facing path (`FilePlan::path`), not the symlink target the bytes went to.
    pub path: PathBuf,
    /// The backup copy of the old text, if one was made.
    pub backup: Option<PathBuf>,
}

/// A unified diff from `old` to `new`, with `a/` and `b/` headers for `path`.
pub fn unified_diff(path: &Path, old: &str, new: &str) -> String {
    let p = path.display().to_string();
    similar::TextDiff::from_lines(old, new)
        .unified_diff()
        .context_radius(3)
        .header(&format!("a/{p}"), &format!("b/{p}"))
        .to_string()
}

/// Plans changes for one kanban-kit home and writes them, undoing earlier writes when one fails.
pub struct Engine {
    /// The paths the engine works on: home, project and backups.
    pub env: Env,
    /// Whether JSON files may be rewritten in a uniform style when an edit fails.
    pub reformat: bool,
    /// Test hook: fail after the temp file is written, before the rename.
    pub fail_after_tmp: bool,
    /// Test hook: runs between planning and committing.
    pub before_commit: Option<Box<dyn Fn()>>,
    /// Test hook: the n-th file write of a commit (0-based) fails, after the earlier ones
    /// were written; the commit must undo them.
    pub fail_at_write: Option<usize>,
}

impl Engine {
    /// An engine for `env`, with no test hooks set.
    pub fn new(env: Env) -> Self {
        Engine {
            env,
            reformat: false,
            fail_after_tmp: false,
            before_commit: None,
            fail_at_write: None,
        }
    }

    /// List the items in `scope` that the user can switch on or off.
    pub fn items(&self, scope: Scope) -> Result<Vec<Item>> {
        items::load(self, scope)
    }

    /// Plan a set of toggles without writing anything.
    pub fn plan(&self, changes_: &[Change]) -> Result<Plan> {
        let ops: Vec<Op> = changes_.iter().cloned().map(Op::Toggle).collect();
        self.plan_ops(&ops)
    }

    /// Plan operations without writing anything: the file changes, notes and kept paths.
    pub fn plan_ops(&self, ops: &[Op]) -> Result<Plan> {
        let mut docs = Docs::new(&self.env, self.reformat);
        let mut notes = Vec::new();
        let mut kept = Vec::new();
        for op in ops {
            match op {
                Op::Toggle(c) => changes::apply(&mut docs, c, &mut notes)?,
                Op::McpOffByKit(c) => changes::mcp_off_by_kit(&mut docs, c, &mut notes)?,
                Op::McpOnByKit(c) => changes::mcp_on_by_kit(&mut docs, c, &mut notes)?,
                Op::McpForgetOff(n) => changes::mcp_forget_off(&mut docs, n)?,
                Op::Install(i) => install::install(&mut docs, i, &mut notes)?,
                Op::Uninstall(u) => install::uninstall(&mut docs, u, &mut notes, &mut kept)?,
                Op::Agent(a) => crate::agents::edit(&mut docs, a, &mut notes)?,
                Op::SubagentModel(m) => {
                    crate::agents::set_subagent_model(&mut docs, m, &mut notes)?
                }
                Op::ForgetOrphans => {
                    install::forget_orphans(&mut docs, &mut notes)?;
                }
                Op::SetupInstall(i) => crate::setup::install(&mut docs, i, &mut notes, &mut kept)?,
                Op::SetupRemove(r) => crate::setup::uninstall(&mut docs, r, &mut notes, &mut kept)?,
                Op::JobEnable(id, on) => {
                    crate::jobs::valid_id("job id", id)?;
                    let path = crate::jobs::job_path(docs.env, id);
                    let td = docs.text(&path)?;
                    let cur = td.new.clone().ok_or_else(|| {
                        KitError::User(format!(
                            "no job named {id:?}: `kanban-kit jobs list` shows the installed ones"
                        ))
                    })?;
                    td.new = Some(crate::jobexec::with_enabled(&cur, *on)?);
                }
                Op::JobBudget(id, per_run, per_day) => {
                    crate::jobs::valid_id("job id", id)?;
                    let path = crate::jobs::job_path(docs.env, id);
                    let td = docs.text(&path)?;
                    let cur = td.new.clone().ok_or_else(|| {
                        KitError::User(format!(
                            "no job named {id:?}: `kanban-kit jobs list` shows the installed ones"
                        ))
                    })?;
                    td.new = Some(crate::jobexec::with_budget(&cur, *per_run, *per_day)?);
                }
                Op::JobRemove(id) => {
                    crate::jobs::valid_id("job id", id)?;
                    let path = crate::jobs::job_path(docs.env, id);
                    let root = crate::jobs::state_root(docs.env);
                    let td = docs.text(&path)?;
                    if td.new.is_none() {
                        return Err(KitError::User(format!("no job named {id:?}")));
                    }
                    td.new = None;
                    td.prune_to = Some(root);
                    crate::setup::drop_job_state(&mut docs, id, &mut notes);
                    notes.push(format!("job {id} removed; the setup that made it still lists it, `kanban-kit doctor` will say so"));
                }
                Op::LessonApply(a) => {
                    crate::lesson::apply(&mut docs, a, &mut notes)?;
                }
                Op::LessonRemove(r) => crate::lesson::remove(&mut docs, r, &mut notes, &mut kept)?,
                Op::ProjectLimits(l) => {
                    if docs.env.harness == crate::paths::Harness::Antigravity {
                        return Err(KitError::User(
                            "`limits` is Claude Code only (Antigravity lacks SubagentStop/SessionEnd hook events)".into(),
                        ));
                    }
                    let path = crate::limits::project_limits_path(&docs.env.project_top);
                    let td = docs.text(&path)?;
                    td.new = l.as_ref().map(|l| l.to_json());
                }
                Op::Limits(l) => {
                    if docs.env.harness == crate::paths::Harness::Antigravity {
                        return Err(KitError::User(
                            "`limits` is Claude Code only (Antigravity lacks SubagentStop/SessionEnd hook events)".into(),
                        ));
                    }
                    let path = crate::limits::limits_path(&docs.env.home);
                    let td = docs.text(&path)?;
                    td.new = l.as_ref().map(|l| l.to_json());
                    if td.orig.is_none() {
                        td.mode = Some(0o600);
                    }
                }
            }
        }
        let mut files = Vec::new();
        for d in docs.texts.values() {
            if d.orig == d.new {
                continue;
            }
            let new = d.new.clone().unwrap_or_default();
            let diff = unified_diff(&d.path, d.orig.as_deref().unwrap_or(""), &new);
            files.push(FilePlan {
                path: d.path.clone(),
                write_path: d.path.clone(),
                old: d.orig.clone(),
                new,
                diff,
                backup: true,
                text: true,
                remove: d.new.is_none(),
                mode: d.mode,
                prune_to: d.prune_to.clone(),
                ephemeral: d.ephemeral,
            });
        }
        for d in docs.map.values() {
            // A settings file the kit created and nothing else lives in any more: remove it,
            // keeping a backup, so the user's folder is as it was.
            if d.delete_if_empty
                && d.orig.is_some()
                && d.value.as_object().is_some_and(|m| m.is_empty())
                && fs::symlink_metadata(&d.path).is_ok_and(|m| !m.file_type().is_symlink())
            {
                files.push(FilePlan {
                    path: d.path.clone(),
                    write_path: d.write_path.clone(),
                    old: d.orig.clone(),
                    new: String::new(),
                    diff: unified_diff(&d.path, d.orig.as_deref().unwrap_or(""), ""),
                    backup: true,
                    text: false,
                    remove: true,
                    mode: None,
                    prune_to: None,
                    ephemeral: false,
                });
                continue;
            }
            if let Some(new) = d.finish()? {
                let diff = unified_diff(&d.path, d.orig.as_deref().unwrap_or(""), &new);
                files.push(FilePlan {
                    path: d.path.clone(),
                    write_path: d.write_path.clone(),
                    old: d.orig.clone(),
                    new,
                    diff,
                    backup: d.backup,
                    text: false,
                    remove: false,
                    mode: None,
                    prune_to: None,
                    ephemeral: false,
                });
            }
        }
        Ok(Plan {
            files,
            moves: docs.moves,
            notes,
            kept,
            leftovers: docs.leftovers.clone(),
        })
    }

    /// Plan and write. If a file changed on disk in between, plan again on the
    /// fresh content (our edits are small and pure), up to 3 times.
    pub fn apply(&self, changes_: &[Change]) -> Result<(Plan, Vec<Written>)> {
        let ops: Vec<Op> = changes_.iter().cloned().map(Op::Toggle).collect();
        self.apply_ops(&ops)
    }

    /// Plan and write these operations under the home lock; plans again if a file changed.
    pub fn apply_ops(&self, ops: &[Op]) -> Result<(Plan, Vec<Written>)> {
        // Two kanban-kit processes at once must take turns: one could write its settings
        // change and lose the manifest race. The lock is on the HOME folder itself (no lock
        // file is left behind) and is held until this function returns. Where locking is not
        // supported we go on without it; `check_unchanged` still catches most races.
        let _lock = lock_home(&self.env.home);
        for _ in 0..3 {
            let plan = self.plan_ops(ops)?;
            if !plan.changed() {
                return Ok((plan, Vec::new()));
            }
            if let Some(h) = &self.before_commit {
                h();
            }
            match self.commit_inner(&plan) {
                Ok(w) => return Ok((plan, w)),
                // Only a conflict that left nothing behind is worth planning again.
                Err((KitError::Conflict(_), false)) => continue,
                Err((e, _)) => return Err(e),
            }
        }
        Err(KitError::Conflict(format!(
            "a config file keeps changing on disk (is {} writing it?); nothing was written, retry",
            self.env.harness.display_name()
        )))
    }

    /// Write a plan that was already made, under the same home lock as `apply_ops`.
    pub fn commit(&self, plan: &Plan) -> Result<Vec<Written>> {
        // Same turn-taking as `apply_ops` (the TUI writes through here).
        let _lock = lock_home(&self.env.home);
        self.commit_inner(plan).map_err(|(e, _)| e)
    }

    /// The error says whether something stayed written (a failed undo): then planning
    /// again would see unrecorded files, so the caller must not retry.
    fn commit_inner(&self, plan: &Plan) -> std::result::Result<Vec<Written>, (KitError, bool)> {
        for f in &plan.files {
            check_unchanged(f).map_err(|e| (e, false))?;
        }
        // Preflight creates folders for new files; if a later file fails, take them back
        // so a refused install leaves nothing behind.
        let mut made: Vec<PathBuf> = Vec::new();
        let undo_dirs = |made: &[PathBuf]| {
            for d in made.iter().rev() {
                let _ = fs::remove_dir(d);
            }
        };
        // The journal goes first, before any folder is made or probed: whatever happens after
        // that point (a kill, a crash) leaves a journal that `doctor` names and that says how
        // to finish or take back the install.
        let mut out: Vec<Written> = Vec::new();
        let mut done: Vec<&FilePlan> = Vec::new();
        for f in plan.files.iter().filter(|f| f.ephemeral) {
            let res = self
                .preflight(f, &mut made)
                .and_then(|_| self.write_one(f).map(|_| ()));
            if let Err(e) = res {
                let _ = rollback(&done);
                undo_dirs(&made);
                return Err((e, false));
            }
            done.push(f);
        }
        for f in plan.files.iter().filter(|f| !f.ephemeral) {
            if let Err(e) = self.preflight(f, &mut made) {
                let _ = rollback(&done);
                for f in plan.files.iter().filter(|f| f.ephemeral) {
                    let _ = fs::remove_file(&f.write_path);
                }
                undo_dirs(&made);
                return Err((e, false));
            }
        }
        // Preflight directory moves (stash/restore): source must be a real dir, destination absent.
        for m in &plan.moves {
            match fs::symlink_metadata(&m.from) {
                Ok(md) if md.file_type().is_symlink() => {
                    let _ = rollback(&done);
                    undo_dirs(&made);
                    return Err((
                        KitError::User(format!(
                            "{} is a symlink; kanban-kit will not move it",
                            m.from.display()
                        )),
                        false,
                    ));
                }
                Ok(md) if md.is_dir() => {}
                _ => {
                    let _ = rollback(&done);
                    undo_dirs(&made);
                    return Err((
                        KitError::Conflict(format!(
                            "{} is no longer a folder on disk; nothing was moved",
                            m.from.display()
                        )),
                        false,
                    ));
                }
            }
            if fs::symlink_metadata(&m.to).is_ok() {
                let _ = rollback(&done);
                undo_dirs(&made);
                return Err((
                    KitError::Conflict(format!(
                        "{} already exists on disk; nothing was overwritten",
                        m.to.display()
                    )),
                    false,
                ));
            }
            if let Some(parent) = m.to.parent() {
                let mut missing: Vec<PathBuf> = parent
                    .ancestors()
                    .take_while(|a| !a.exists())
                    .map(Path::to_path_buf)
                    .collect();
                if let Err(e) = fs::create_dir_all(parent) {
                    let _ = rollback(&done);
                    undo_dirs(&made);
                    return Err((KitError::io(parent, e), false));
                }
                missing.reverse();
                made.extend(missing);
            }
        }
        let mut moved: Vec<&DirMove> = Vec::new();
        for m in &plan.moves {
            if let Err(e) = fs::rename(&m.from, &m.to) {
                for prev in moved.iter().rev() {
                    let _ = fs::rename(&prev.to, &prev.from);
                }
                let _ = rollback(&done);
                undo_dirs(&made);
                return Err((KitError::io(&m.from, e), false));
            }
            moved.push(m);
        }
        // Plain files first, then settings files, the manifest last: a crash leaves files
        // that are not recorded (`install --adopt` recovers them), never a record of
        // something that was not written.
        let manifest = self.env.manifest();
        let mut order: Vec<&FilePlan> = plan.files.iter().filter(|f| !f.ephemeral).collect();
        order.sort_by_key(|f| {
            if f.ephemeral {
                -1
            } else if f.path == manifest {
                2
            } else if f.text {
                0
            } else {
                1
            }
        });
        for f in order {
            let res = if self.fail_at_write == Some(done.len()) {
                Err(KitError::Io("injected failure before a write".into()))
            } else {
                self.write_one(f)
            };
            match res {
                Ok(w) => {
                    out.push(w);
                    done.push(f);
                }
                Err(e) => {
                    // Undo what this commit already wrote, so the failure leaves nothing half
                    // done. Only a file that still holds exactly what we wrote is touched.
                    let stuck = rollback(&done);
                    for prev in moved.iter().rev() {
                        let _ = fs::rename(&prev.to, &prev.from);
                    }
                    if stuck.is_empty() {
                        undo_dirs(&made);
                        return Err((e, false));
                    }
                    let tail = format!(
                        ". Written before this failure and not undone: {}",
                        stuck.join(", ")
                    );
                    return Err((
                        match e {
                            KitError::User(m) => KitError::User(m + &tail),
                            KitError::Conflict(m) => KitError::Conflict(m + &tail),
                            KitError::Io(m) => KitError::Io(m + &tail),
                            KitError::Interrupted => KitError::Interrupted,
                        },
                        true,
                    ));
                }
            }
        }
        // the journal has done its job: the manifest names the install now
        for f in plan.files.iter().filter(|f| f.ephemeral) {
            let _ = fs::remove_file(&f.write_path);
            if let Some(stop) = &f.prune_to {
                let mut d = f.write_path.parent().map(Path::to_path_buf);
                while let Some(cur) = d {
                    if cur == *stop || !cur.starts_with(stop) || fs::remove_dir(&cur).is_err() {
                        break;
                    }
                    d = cur.parent().map(Path::to_path_buf);
                }
            }
        }
        for p in &plan.leftovers {
            if p.is_dir() {
                let _ = fs::remove_dir(p);
            } else if p
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(".kanban-kit-") && n.ends_with(".tmp"))
            {
                let _ = fs::remove_file(p);
            }
        }
        Ok(out)
    }

    /// Fail before the first rename if any file of the batch cannot be written.
    fn preflight(&self, f: &FilePlan, made: &mut Vec<PathBuf>) -> Result<()> {
        if f.remove {
            let dir = f.write_path.parent().unwrap_or_else(|| Path::new("."));
            let probe = dir.join(format!(
                ".kanban-kit-probe-{}-{}.tmp",
                std::process::id(),
                stamp()
            ));
            open_new(&probe, 0o600).map_err(|e| KitError::io(dir, e))?;
            let _ = fs::remove_file(&probe);
            make_dirs(&self.env.backup_dir(), made)?;
            return Ok(());
        }
        if f.old.is_some() {
            let md = fs::metadata(&f.write_path).map_err(|e| KitError::io(&f.path, e))?;
            if md.permissions().readonly() {
                return Err(KitError::denied(&f.path));
            }
        }
        let dir = f.write_path.parent().unwrap_or_else(|| Path::new("."));
        make_dirs(dir, made)?;
        let probe = dir.join(format!(
            ".kanban-kit-probe-{}-{}.tmp",
            std::process::id(),
            stamp()
        ));
        open_new(&probe, 0o600).map_err(|e| KitError::io(dir, e))?;
        let _ = fs::remove_file(&probe);
        if f.backup && f.old.is_some() {
            make_dirs(&self.env.backup_dir(), made)?;
        }
        Ok(())
    }

    /// Write, replace or remove one file: a temp file then a rename, after a backup if needed.
    fn write_one(&self, f: &FilePlan) -> Result<Written> {
        let target = &f.write_path;
        let dir = target.parent().unwrap_or_else(|| Path::new("."));
        let existing = f.old.as_ref().and_then(|_| fs::metadata(target).ok());
        let mode = f
            .mode
            .or_else(|| existing.as_ref().map(file_mode))
            .unwrap_or(0o644);

        if f.remove {
            check_unchanged(f)?;
            let backup = match &f.old {
                Some(old) => Some(self.write_backup(f, old, mode)?),
                None => None,
            };
            check_unchanged(f)?;
            fs::remove_file(target).map_err(|e| KitError::io(target, e))?;
            if let Some(stop) = &f.prune_to {
                let mut d = target.parent().map(Path::to_path_buf);
                while let Some(cur) = d {
                    if cur == *stop || !cur.starts_with(stop) || fs::remove_dir(&cur).is_err() {
                        break; // not empty (the user keeps their own files) or reached the top
                    }
                    d = cur.parent().map(Path::to_path_buf);
                }
            }
            return Ok(Written {
                path: f.path.clone(),
                backup,
            });
        }

        let tmp = dir.join(format!(
            ".kanban-kit-{}-{}.tmp",
            std::process::id(),
            stamp()
        ));
        let mut backup = None;
        let res = (|| -> Result<()> {
            // Verify, then back up, then write: the backup is older than the new file.
            check_unchanged(f)?;
            if let (true, Some(old)) = (f.backup, &f.old) {
                backup = Some(self.write_backup(f, old, mode)?);
            }
            let mut file = open_new(&tmp, mode).map_err(|e| KitError::io(&tmp, e))?;
            file.write_all(f.new.as_bytes())
                .map_err(|e| KitError::io(&tmp, e))?;
            file.sync_all().map_err(|e| KitError::io(&tmp, e))?;
            if f.mode.is_none() {
                if let Some(md) = &existing {
                    let _ = fs::set_permissions(&tmp, md.permissions());
                }
            }
            if self.fail_after_tmp {
                return Err(KitError::Io("injected failure after temp write".into()));
            }
            check_unchanged(f)?;
            if f.old.is_none() {
                // A new file is linked into place: unlike rename this fails if the path
                // appeared since the check, so another program's file is never replaced.
                match fs::hard_link(&tmp, target) {
                    Ok(()) => {
                        let _ = fs::remove_file(&tmp);
                        Ok(())
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                        Err(KitError::Conflict(format!(
                            "{} appeared on disk while kanban-kit was working; nothing was overwritten",
                            f.path.display()
                        )))
                    }
                    // No hard links here (some network or exotic filesystems): fall back to a
                    // rename, which the check just before makes nearly as safe.
                    Err(e)
                        if matches!(
                            e.kind(),
                            std::io::ErrorKind::Unsupported | std::io::ErrorKind::PermissionDenied
                        ) =>
                    {
                        fs::rename(&tmp, target).map_err(|e| KitError::io(target, e))
                    }
                    Err(e) => Err(KitError::io(target, e)),
                }
            } else {
                fs::rename(&tmp, target).map_err(|e| KitError::io(target, e))
            }
        })();
        if res.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        res?;
        Ok(Written {
            path: f.path.clone(),
            backup,
        })
    }

    /// Copy the old text of a file into the backup folder, keeping the newest 20 copies of that file.
    fn write_backup(&self, f: &FilePlan, old: &str, mode: u32) -> Result<PathBuf> {
        let bdir = self.env.backup_dir();
        fs::create_dir_all(&bdir).map_err(|e| KitError::io(&bdir, e))?;
        let name = f
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let h = hex(&Sha256::digest(f.path.to_string_lossy().as_bytes()))[..8].to_string();
        let prefix = format!("{h}-{name}.");
        let bp = bdir.join(format!("{prefix}{}", stamp()));
        let mut file = open_new(&bp, mode).map_err(|e| KitError::io(&bp, e))?;
        file.write_all(old.as_bytes())
            .map_err(|e| KitError::io(&bp, e))?;
        // Keep the newest backups of this file only.
        let mut all: Vec<PathBuf> = fs::read_dir(&bdir)
            .map(|r| r.filter_map(|e| e.ok().map(|e| e.path())).collect())
            .unwrap_or_default();
        all.retain(|p| {
            p.file_name()
                .map(|n| n.to_string_lossy().starts_with(&prefix))
                .unwrap_or(false)
        });
        all.sort();
        let excess = all.len().saturating_sub(MAX_BACKUPS_PER_FILE);
        for old_backup in all.into_iter().take(excess) {
            let _ = fs::remove_file(old_backup);
        }
        Ok(bp)
    }
}

/// Put back what a failed commit already wrote, newest first. Returns the paths that could
/// not be restored (a file the user changed since is left alone and reported).
fn rollback(done: &[&FilePlan]) -> Vec<String> {
    let mut stuck = Vec::new();
    for f in done.iter().rev() {
        let cur = fs::read_to_string(&f.write_path).ok();
        let ok = if f.remove {
            match (&f.old, &cur) {
                (Some(old), None) => write_atomic(&f.write_path, old, f.mode.unwrap_or(0o644)),
                _ => false,
            }
        } else if let Some(old) = &f.old {
            if cur.as_deref() == Some(f.new.as_str()) {
                let mode = fs::metadata(&f.write_path)
                    .map(|m| file_mode(&m))
                    .unwrap_or(0o644);
                write_atomic(&f.write_path, old, mode)
            } else {
                false
            }
        } else if cur.as_deref() == Some(f.new.as_str()) {
            fs::remove_file(&f.write_path).is_ok()
        } else {
            cur.is_none()
        };
        if !ok {
            stuck.push(f.path.display().to_string());
        }
    }
    stuck
}

/// Write text to a path through a temp file and a rename; true when it worked.
fn write_atomic(path: &Path, text: &str, mode: u32) -> bool {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    if fs::create_dir_all(dir).is_err() {
        return false;
    }
    let tmp = dir.join(format!(
        ".kanban-kit-undo-{}-{}.tmp",
        std::process::id(),
        stamp()
    ));
    let res = (|| -> std::io::Result<()> {
        let mut f = open_new(&tmp, mode)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    res.is_ok()
}

/// Newest backups kept per config file.
pub const MAX_BACKUPS_PER_FILE: usize = 20;

/// The Unix permission bits of a file.
#[cfg(unix)]
fn file_mode(md: &fs::Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    md.permissions().mode() & 0o7777
}
/// Permission bits on systems without Unix modes: always 0644.
#[cfg(not(unix))]
fn file_mode(_: &fs::Metadata) -> u32 {
    0o644
}

/// Create a folder and every missing parent, remembering which ones this call made so a refused
/// commit can take them back.
fn make_dirs(dir: &Path, made: &mut Vec<PathBuf>) -> Result<()> {
    let mut missing: Vec<PathBuf> = dir
        .ancestors()
        .take_while(|a| !a.exists())
        .map(Path::to_path_buf)
        .collect();
    fs::create_dir_all(dir).map_err(|e| KitError::io(dir, e))?;
    missing.reverse();
    made.extend(missing);
    Ok(())
}

/// Create a new file with this mode, so a 0600 file never has a 0644 copy.
#[cfg(unix)]
fn open_new(path: &Path, mode: u32) -> std::io::Result<fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(path)
}
/// Create a file that must not exist yet, with the given Unix mode.
#[cfg(not(unix))]
fn open_new(path: &Path, _mode: u32) -> std::io::Result<fs::File> {
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
}

/// An error if the file on disk no longer matches the text the plan read.
fn check_unchanged(f: &FilePlan) -> Result<()> {
    let conflict = || {
        KitError::Conflict(format!(
            "{} changed on disk while kanban-kit was working; nothing was overwritten",
            f.path.display()
        ))
    };
    match (&f.old, fs::read_to_string(&f.write_path)) {
        (Some(old), Ok(now)) if *old == now => Ok(()),
        (None, Err(e)) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        _ => Err(conflict()),
    }
}

/// Lower-case hex text of some bytes.
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// A nanosecond timestamp used to make temp and backup file names unique.
fn stamp() -> String {
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{n:020}")
}

/// Take turns with another kanban-kit process: an exclusive lock on the HOME folder itself on
/// Unix (no lock file is left behind). A folder cannot be opened as a file on Windows, so there
/// a lock file inside `~/.claude` is used, when that folder exists (nothing else is created
/// for it), and it is removed again when the lock is let go.
struct HomeLock {
    // held only to keep the lock: it is let go when this is dropped
    /// The open file that holds the lock (the home folder on Unix); the lock ends when this is dropped.
    #[cfg_attr(unix, allow(dead_code))]
    file: Option<fs::File>,
    /// The lock file to delete when the lock is released (non-Unix only).
    #[cfg(not(unix))]
    path: PathBuf,
}

#[cfg(not(unix))]
impl Drop for HomeLock {
    fn drop(&mut self) {
        // an open file cannot be deleted on Windows: close it (which unlocks it) first
        drop(self.file.take());
        let _ = fs::remove_file(&self.path);
    }
}

/// Take an exclusive lock on the home folder; None when locking is not available.
fn lock_home(home: &Path) -> Option<HomeLock> {
    #[cfg(unix)]
    {
        let f = fs::File::open(home).ok()?;
        f.lock().ok()?;
        Some(HomeLock { file: Some(f) })
    }
    #[cfg(not(unix))]
    {
        let dir = home.join(".claude");
        if !dir.is_dir() {
            return None;
        }
        let path = dir.join(".kanban-kit.lock");
        let f = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .ok()?;
        f.lock().ok()?;
        Some(HomeLock {
            file: Some(f),
            path,
        })
    }
}
