//! Running one job: the lock, the rules about when it may run, the work, the history line.
use crate::docsjob;
use crate::error::{KitError, Result};
use crate::jobrun::{self, RunRecord};
use crate::jobs::{self, JobSpec, Work};
use crate::learner;
use crate::paths::Env;
use crate::runner;
use crate::timeutil;
use serde_json::json;
use std::path::PathBuf;

pub struct RunOpts {
    /// `manual`, `git` or `tick`
    pub trigger: String,
    pub since: Option<String>,
    pub all: bool,
    pub binary: PathBuf,
    pub now: i64,
}

impl RunOpts {
    pub fn manual() -> RunOpts {
        RunOpts {
            trigger: "manual".into(),
            since: None,
            all: false,
            binary: runner::claude_binary(),
            now: timeutil::now_secs(),
        }
    }
}

pub enum Outcome {
    /// The job ran (or was refused by a rule); this is its history line.
    Ran(Box<RunRecord>),
    /// Another run holds the lock; this trigger was queued for it.
    Queued,
    /// The job is off and the trigger is not manual: nothing was done, nothing is logged.
    Off,
}

/// Has this job had a run started by hand that got as far as reading? Scheduled runs wait for it.
fn had_manual_run(env: &Env, job: &str) -> bool {
    jobrun::read_runs(env).iter().any(|r| {
        r.job == job
            && r.trigger == "manual"
            && matches!(r.status.as_str(), "ok" | "skipped" | "stopped")
    })
}

pub fn execute(env: &Env, id: &str, opts: &RunOpts) -> Result<Outcome> {
    let spec: JobSpec = jobs::load(env, id)?;
    if opts.trigger != "manual" && !spec.enabled {
        return Ok(Outcome::Off);
    }
    let Some(_lock) = jobrun::try_lock(env, id)? else {
        // keep the trigger: the run that holds the lock looks again before it ends
        let p = jobrun::pending_path(env, id);
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(&p, b"1");
        return Ok(Outcome::Queued);
    };
    let mut rec = RunRecord::begin(id, &opts.trigger);
    match &spec.work {
        Work::Docs(d) => {
            match docsjob::run(env, &spec, d, opts.since.as_deref(), opts.all, &mut rec) {
                Ok(c) => {
                    rec.details = json!({
                        "converted": c.converted, "renamed": c.renamed, "deleted": c.deleted,
                        "unchanged": c.unchanged, "failed": c.failed, "skipped": c.skipped,
                    });
                    let msg = format!(
                        "{} converted, {} renamed, {} deleted, {} unchanged, {} failed",
                        c.converted, c.renamed, c.deleted, c.unchanged, c.failed
                    );
                    if c.failed > 0 {
                        rec.finish("failed", msg);
                    } else if c.converted + c.renamed + c.deleted == 0 {
                        rec.finish("skipped", msg);
                    } else {
                        rec.finish("ok", msg);
                    }
                }
                Err(e) => rec.finish("failed", e.to_string()),
            }
        }
        Work::Learner(l) => {
            if opts.trigger != "manual" && !had_manual_run(env, id) {
                rec.finish(
                    "skipped",
                    "the first run must be started by hand (`kanban-kit jobs run`), so you see what it reads and what it costs",
                );
            } else {
                let ctx = learner::Ctx {
                    binary: opts.binary.clone(),
                    now: opts.now,
                };
                if let Err(e) = learner::run(env, &spec, l, &ctx, &mut rec) {
                    rec.finish("failed", e.to_string());
                }
            }
        }
    }
    if rec.ended.is_empty() {
        rec.finish("failed", "the run ended without a result");
    }
    jobrun::append_run(env, &rec)?;
    Ok(Outcome::Ran(Box::new(rec)))
}

/// Set the `enabled` switch of a job file (used by `Op::JobEnable`).
pub fn with_enabled(text: &str, enabled: bool) -> Result<String> {
    let mut spec: JobSpec = serde_json::from_str(text)
        .map_err(|e| KitError::User(format!("not a valid job file: {e}")))?;
    spec.enabled = enabled;
    Ok(spec.to_json())
}
