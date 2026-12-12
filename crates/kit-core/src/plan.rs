use crate::changes::{self, Change};
use crate::error::{KitError, Result};
use crate::items::{self, Item, Scope};
use crate::jsondoc::Doc;
use crate::paths::Env;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Lazily loaded config files, shared by one planning pass.
pub struct Docs<'a> {
    pub env: &'a Env,
    pub reformat: bool,
    pub map: BTreeMap<PathBuf, Doc>,
}

impl<'a> Docs<'a> {
    pub fn new(env: &'a Env, reformat: bool) -> Self {
        Docs {
            env,
            reformat,
            map: BTreeMap::new(),
        }
    }
    pub fn get(&mut self, path: &Path, backup: bool) -> Result<&mut Doc> {
        if !self.map.contains_key(path) {
            let d = Doc::load(path, backup, self.reformat)?;
            self.map.insert(path.to_path_buf(), d);
        }
        Ok(self.map.get_mut(path).expect("just inserted"))
    }
}

pub struct FilePlan {
    pub path: PathBuf,
    pub write_path: PathBuf,
    pub old: Option<String>,
    pub new: String,
    pub diff: String,
    pub backup: bool,
}

pub struct Plan {
    pub files: Vec<FilePlan>,
    pub notes: Vec<String>,
}

impl Plan {
    pub fn changed(&self) -> bool {
        !self.files.is_empty()
    }
}

pub struct Written {
    pub path: PathBuf,
    pub backup: Option<PathBuf>,
}

pub fn unified_diff(path: &Path, old: &str, new: &str) -> String {
    let p = path.display().to_string();
    similar::TextDiff::from_lines(old, new)
        .unified_diff()
        .context_radius(3)
        .header(&format!("a/{p}"), &format!("b/{p}"))
        .to_string()
}

pub struct Engine {
    pub env: Env,
    pub reformat: bool,
    /// Test hook: fail after the temp file is written, before the rename.
    pub fail_after_tmp: bool,
    /// Test hook: runs between planning and committing.
    pub before_commit: Option<Box<dyn Fn()>>,
}

impl Engine {
    pub fn new(env: Env) -> Self {
        Engine {
            env,
            reformat: false,
            fail_after_tmp: false,
            before_commit: None,
        }
    }

    pub fn items(&self, scope: Scope) -> Result<Vec<Item>> {
        items::load(self, scope)
    }

    pub fn plan(&self, changes_: &[Change]) -> Result<Plan> {
        let mut docs = Docs::new(&self.env, self.reformat);
        let mut notes = Vec::new();
        for c in changes_ {
            changes::apply(&mut docs, c, &mut notes)?;
        }
        let mut files = Vec::new();
        for d in docs.map.values() {
            if let Some(new) = d.finish()? {
                let diff = unified_diff(&d.path, d.orig.as_deref().unwrap_or(""), &new);
                files.push(FilePlan {
                    path: d.path.clone(),
                    write_path: d.write_path.clone(),
                    old: d.orig.clone(),
                    new,
                    diff,
                    backup: d.backup,
                });
            }
        }
        Ok(Plan { files, notes })
    }

    /// Plan and write. If a file changed on disk in between, plan again on the
    /// fresh content (our edits are small and pure), up to 3 times.
    pub fn apply(&self, changes_: &[Change]) -> Result<(Plan, Vec<Written>)> {
        for _ in 0..3 {
            let plan = self.plan(changes_)?;
            if !plan.changed() {
                return Ok((plan, Vec::new()));
            }
            if let Some(h) = &self.before_commit {
                h();
            }
            match self.commit(&plan) {
                Ok(w) => return Ok((plan, w)),
                Err(KitError::Conflict(_)) => continue,
                Err(e) => return Err(e),
            }
        }
        Err(KitError::Conflict(
            "a config file keeps changing on disk (is Claude Code writing it?); nothing was written, retry".into(),
        ))
    }

    pub fn commit(&self, plan: &Plan) -> Result<Vec<Written>> {
        for f in &plan.files {
            check_unchanged(f)?;
        }
        for f in &plan.files {
            self.preflight(f)?;
        }
        // The ownership manifest goes last: it must never claim a rule whose
        // settings file was not written.
        let manifest = self.env.manifest();
        let mut order: Vec<&FilePlan> = plan.files.iter().collect();
        order.sort_by_key(|f| f.path == manifest);
        let mut out: Vec<Written> = Vec::new();
        for f in order {
            match self.write_one(f) {
                Ok(w) => out.push(w),
                Err(e) if out.is_empty() => return Err(e),
                Err(e) => {
                    let done: Vec<String> =
                        out.iter().map(|w| w.path.display().to_string()).collect();
                    let tail =
                        format!(". Already written before this failure: {}", done.join(", "));
                    return Err(match e {
                        KitError::User(m) => KitError::User(m + &tail),
                        KitError::Conflict(m) => KitError::Conflict(m + &tail),
                        KitError::Io(m) => KitError::Io(m + &tail),
                        KitError::Interrupted => KitError::Interrupted,
                    });
                }
            }
        }
        Ok(out)
    }

    /// Fail before the first rename if any file of the batch cannot be written.
    fn preflight(&self, f: &FilePlan) -> Result<()> {
        if f.old.is_some() {
            let md = fs::metadata(&f.write_path).map_err(|e| KitError::io(&f.path, e))?;
            if md.permissions().readonly() {
                return Err(KitError::User(format!(
                    "permission denied: {}",
                    f.path.display()
                )));
            }
        }
        let dir = f.write_path.parent().unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(dir).map_err(|e| KitError::io(dir, e))?;
        let probe = dir.join(format!(
            ".kanban-kit-probe-{}-{}.tmp",
            std::process::id(),
            stamp()
        ));
        open_new(&probe, 0o600).map_err(|e| KitError::io(dir, e))?;
        let _ = fs::remove_file(&probe);
        if f.backup && f.old.is_some() {
            let bdir = self.env.backup_dir();
            fs::create_dir_all(&bdir).map_err(|e| KitError::io(&bdir, e))?;
        }
        Ok(())
    }

    fn write_one(&self, f: &FilePlan) -> Result<Written> {
        let target = &f.write_path;
        let dir = target.parent().unwrap_or_else(|| Path::new("."));
        let existing = f.old.as_ref().and_then(|_| fs::metadata(target).ok());
        let mode = existing.as_ref().map(file_mode).unwrap_or(0o644);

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
            if let Some(md) = &existing {
                let _ = fs::set_permissions(&tmp, md.permissions());
            }
            if self.fail_after_tmp {
                return Err(KitError::Io("injected failure after temp write".into()));
            }
            check_unchanged(f)?;
            fs::rename(&tmp, target).map_err(|e| KitError::io(target, e))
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

/// Newest backups kept per config file.
pub const MAX_BACKUPS_PER_FILE: usize = 20;

#[cfg(unix)]
fn file_mode(md: &fs::Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    md.permissions().mode() & 0o7777
}
#[cfg(not(unix))]
fn file_mode(_: &fs::Metadata) -> u32 {
    0o644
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
#[cfg(not(unix))]
fn open_new(path: &Path, _mode: u32) -> std::io::Result<fs::File> {
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
}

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

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn stamp() -> String {
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{n:020}")
}
