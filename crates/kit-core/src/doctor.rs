//! `kanban-kit doctor`: what the install manifest says, set against the disk. Read-only here;
//! the one repair (`Op::ForgetOrphans`) lives in `install.rs`.

use crate::install;
use crate::plan::Docs;
use crate::{bundles, Env, Result, Target};
use std::path::{Path, PathBuf};

pub struct RecordInfo {
    pub bundle: String,
    pub version: String,
    pub target: String,
    /// Empty for a user-scope record.
    pub project: String,
    /// The project folder is gone for sure (the system says "not found" for it and for every
    /// file the record names), so the record can only be forgotten.
    pub orphan: bool,
    /// The project folder cannot be seen but is not proved gone: no permission, a drive that
    /// is not connected, or files of the record that are still there. The record is kept.
    pub unreachable: bool,
    pub files: usize,
    pub files_missing: usize,
}

/// Files of a built-in bundle that are on disk exactly as shipped, with no record of the
/// install: typically an install that was interrupted before the manifest was written.
pub struct Unrecorded {
    pub bundle: String,
    pub target: &'static str,
    pub present: usize,
    pub total: usize,
}

pub struct Backups {
    pub dir: PathBuf,
    pub count: usize,
    pub bytes: u64,
}

pub struct Report {
    pub manifest: PathBuf,
    pub records: Vec<RecordInfo>,
    pub unrecorded: Vec<Unrecorded>,
    pub backups: Backups,
}

impl Report {
    pub fn orphans(&self) -> usize {
        self.records.iter().filter(|r| r.orphan).count()
    }
}

pub fn report(env: &Env) -> Result<Report> {
    let mut docs = Docs::new(env, false);
    let records = install::all_records(&mut docs)?
        .iter()
        .map(|r| {
            let files = r["files"].as_array().cloned().unwrap_or_default();
            let missing = files
                .iter()
                .filter(|f| !f["path"].as_str().is_some_and(|p| Path::new(p).exists()))
                .count();
            let project = r["project"].as_str().unwrap_or("");
            let orphan = install::is_orphan(r);
            RecordInfo {
                unreachable: !orphan && !project.is_empty() && !Path::new(project).exists(),
                bundle: r["bundle"].as_str().unwrap_or("?").to_string(),
                version: r["version"].as_str().unwrap_or("").to_string(),
                target: r["target"].as_str().unwrap_or("").to_string(),
                project: r["project"].as_str().unwrap_or("").to_string(),
                orphan,
                files: files.len(),
                files_missing: missing,
            }
        })
        .collect();

    let mut targets = vec![Target::User];
    if env.project_top != env.home {
        targets.push(Target::Shared);
        targets.push(Target::Local);
    }
    let mut unrecorded = Vec::new();
    for b in bundles::all()? {
        for t in &targets {
            let mut present = 0;
            let mut total = 0;
            // skills, agents and rules have no git-ignored project folder: not at local scope
            if *t != Target::Local {
                for f in &b.files {
                    total += 1;
                    let root = install::root_for(&docs, *t, f.dest)?;
                    if std::fs::read_to_string(root.join(&f.path)).is_ok_and(|c| c == f.content) {
                        present += 1;
                    }
                }
            }
            total += b.hooks.len();
            present += hooks_present(env, *t, &b.hooks);
            if present > 0 && !install::is_recorded(&mut docs, &b.name, *t)? {
                unrecorded.push(Unrecorded {
                    bundle: b.name.clone(),
                    target: install::target_str(*t),
                    present,
                    total,
                });
            }
        }
    }

    let dir = env.backup_dir();
    let (mut count, mut bytes) = (0, 0);
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            if let Ok(m) = e.metadata() {
                if m.is_file() {
                    count += 1;
                    bytes += m.len();
                }
            }
        }
    }
    Ok(Report {
        manifest: env.manifest(),
        records,
        unrecorded,
        backups: Backups { dir, count, bytes },
    })
}

/// How many of a bundle's hooks are in the settings file of this scope: a handler under the
/// same event whose command ends with the bundle's arguments (the binary path may differ).
fn hooks_present(env: &Env, t: Target, hooks: &[install::HookSpec]) -> usize {
    if hooks.is_empty() {
        return 0;
    }
    let path = crate::changes::target_path(env, t);
    let Some(v) = std::fs::read_to_string(path).ok().and_then(|t| {
        serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}')).ok()
    }) else {
        return 0;
    };
    hooks
        .iter()
        .filter(|h| {
            if h.kind == install::HookKind::Prompt {
                let want = h.prompt.as_deref();
                return v["hooks"][&h.event].as_array().is_some_and(|groups| {
                    groups.iter().any(|g| {
                        g["hooks"].as_array().is_some_and(|hs| {
                            hs.iter()
                                .any(|x| x["type"] == "prompt" && x["prompt"].as_str() == want)
                        })
                    })
                });
            }
            let tail = format!(" {}", h.args);
            v["hooks"][&h.event].as_array().is_some_and(|groups| {
                groups.iter().any(|g| {
                    g["hooks"].as_array().is_some_and(|hs| {
                        hs.iter()
                            .any(|x| x["command"].as_str().is_some_and(|c| c.ends_with(&tail)))
                    })
                })
            })
        })
        .count()
}
