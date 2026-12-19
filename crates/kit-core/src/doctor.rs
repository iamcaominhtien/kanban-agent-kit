//! `kanban-kit doctor`: what the install manifest says, set against the disk. Read-only here;
//! the one repair (`Op::ForgetOrphans`) lives in `install.rs`.

use crate::install;
use crate::plan::Docs;
use crate::{bundles, Env, Result, Target};
use std::path::{Path, PathBuf};

/// One install record from the manifest, checked against the files on disk.
pub struct RecordInfo {
    /// The name of the bundle that was installed.
    pub bundle: String,
    /// The bundle version the record was written with.
    pub version: String,
    /// The install scope, as text (see `target_str`).
    pub target: String,
    /// Empty for a user-scope record.
    pub project: String,
    /// The project folder is gone for sure (the system says "not found" for it and for every
    /// file the record names), so the record can only be forgotten.
    pub orphan: bool,
    /// The project folder cannot be seen but is not proved gone: no permission, a drive that
    /// is not connected, or files of the record that are still there. The record is kept.
    pub unreachable: bool,
    /// How many files the record lists.
    pub files: usize,
    /// How many of those files are not on disk.
    pub files_missing: usize,
}

/// Files of a built-in bundle that are on disk exactly as shipped, with no record of the
/// install: typically an install that was interrupted before the manifest was written.
pub struct Unrecorded {
    /// The name of the bundle whose files are on disk.
    pub bundle: String,
    /// The scope the files are installed at, as text.
    pub target: &'static str,
    /// How many of its files are on disk as shipped, plus its hooks found in the settings.
    pub present: usize,
    /// How many files and hooks the bundle has in this scope.
    pub total: usize,
}

/// The backup folder and how much it holds.
pub struct Backups {
    /// The folder where backups of edited settings files are kept.
    pub dir: PathBuf,
    /// How many backup files it holds.
    pub count: usize,
    /// The total size of those backup files, in bytes.
    pub bytes: u64,
}

/// A setup (see `setup.rs`) and what no longer matches its record.
pub struct SetupInfo {
    /// The setup's id.
    pub id: String,
    /// The setup's version, as recorded.
    pub version: String,
    /// What no longer matches the setup's record; empty when all matches.
    pub problems: Vec<String>,
}

/// Everything `kanban-kit doctor` checked, as gathered by `report`.
pub struct Report {
    /// The path of the install manifest file.
    pub manifest: PathBuf,
    /// Every install record in the manifest.
    pub records: Vec<RecordInfo>,
    /// Bundles whose files are on disk but have no manifest record.
    pub unrecorded: Vec<Unrecorded>,
    /// The backup folder and what it holds.
    pub backups: Backups,
    /// The setups recorded, and what has drifted from each.
    pub setups: Vec<SetupInfo>,
    /// Installs that started and did not finish: `(setup id, when it started)`.
    pub unfinished: Vec<(String, String)>,
    /// Jobs that cannot run as they are: unreadable file, converter missing, state in a repo.
    pub job_problems: Vec<String>,
    /// Kit regions in files the kit writes into that no manifest record owns.
    pub stray_regions: Vec<String>,
}

/// Reads the setup records and checks each one for drift.
fn setup_info(env: &Env) -> Result<Vec<SetupInfo>> {
    Ok(crate::setup::read_records(env)?
        .iter()
        .map(|r| SetupInfo {
            id: r["id"].as_str().unwrap_or("?").to_string(),
            version: r["version"].as_str().unwrap_or("").to_string(),
            problems: crate::setup::drift(r),
        })
        .collect())
}

/// Lists job problems: bad job files, no converter, unwritable or unignored state, bad run lines.
fn job_problems(env: &Env) -> Vec<String> {
    use crate::jobs::{self, Work};
    let mut out = Vec::new();
    let (list, bad) = jobs::load_all(env);
    for b in bad {
        out.push(format!("unreadable job file: {b}"));
    }
    for j in list {
        if let Work::Docs(d) = &j.work {
            let prog = crate::docsjob::split_command(&d.command)
                .ok()
                .and_then(|w| w.into_iter().next())
                .unwrap_or_default();
            if !prog.is_empty() && !crate::setup::on_path(&prog) {
                out.push(format!(
                    "job {}: the converter {prog:?} is not on PATH, so every run will fail until it is installed",
                    j.id
                ));
            }
        }
    }
    // a state folder the kit cannot write to makes every run vanish without a trace
    let root = jobs::state_root(env);
    for state in [root.clone(), root.join("state")] {
        if !state.exists() {
            continue;
        }
        let probe = state.join(format!(".probe-{}", std::process::id()));
        match std::fs::write(&probe, b"") {
            Ok(()) => {
                let _ = std::fs::remove_file(&probe);
            }
            Err(e) => out.push(format!(
                "{} cannot be written ({e}): runs leave no history there and a documents job cannot keep its checkpoint. Fix its permissions",
                state.display()
            )),
        }
    }
    let bad = crate::jobrun::unreadable_lines(env);
    if bad > 0 {
        out.push(format!(
            "{} has {bad} unreadable line(s): they are skipped, so the cost counted for today may be too low. Remove the bad lines (or the file) by hand",
            jobs::runs_path(env).display()
        ));
    }
    // the kit's own state must not sit in a git repository where `git status` would show it
    let root = jobs::state_root(env);
    let probe = if root.exists() {
        root.clone()
    } else {
        env.home.clone()
    };
    if crate::gitx::git(&probe, &["rev-parse", "--show-toplevel"]).is_some()
        && root.exists()
        && !crate::gitx::is_ignored(&probe, &root)
    {
        out.push(format!(
            "{} is inside a git repository and not ignored: git status will list the kit's state files",
            root.display()
        ));
    }
    out
}

impl Report {
    /// How many records have a project folder that is gone for sure.
    pub fn orphans(&self) -> usize {
        self.records.iter().filter(|r| r.orphan).count()
    }
}

/// Checks the install records, the disk and the kit's state, and returns the report.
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
        if b.supports_harness(env.harness).is_err() {
            continue;
        }
        for t in &targets {
            let mut present = 0;
            let mut total = 0;
            // skills, agents and rules have no git-ignored project folder: not at local scope
            if *t != Target::Local {
                for f in &b.files {
                    total += 1;
                    let (path, expected) = if env.harness == crate::paths::Harness::Antigravity {
                        let base = match *t {
                            Target::User => env.agy_user_plugins(),
                            Target::Shared => env.agy_project_plugins(),
                            Target::Local => unreachable!(),
                        };
                        let p = base.join(&b.name).join(f.dest.as_str()).join(&f.path);
                        let c = if f.dest == install::Dest::Agents {
                            crate::antigravity::adapt_agent_md(&f.content)
                        } else {
                            f.content.clone()
                        };
                        (p, c)
                    } else {
                        let root = install::root_for(&docs, *t, f.dest)?;
                        (root.join(&f.path), f.content.clone())
                    };
                    if std::fs::read_to_string(path).is_ok_and(|c| c == expected) {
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
        setups: setup_info(env)?,
        unfinished: crate::setup::unfinished(env),
        job_problems: job_problems(env),
        stray_regions: crate::setup::stray_regions(env),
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
