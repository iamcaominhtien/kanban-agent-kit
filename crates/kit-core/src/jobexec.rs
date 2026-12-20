//! Running one job: the lock, the rules about when it may run, the work, the history line.
use crate::docsjob;
use crate::error::{KitError, Result};
use crate::jobrun::{self, RunRecord};
use crate::jobs::{self, JobSpec, Work};
use crate::learner;
use crate::paths::Env;
use crate::runner;
use crate::timeutil;
use serde_json::{json, Value};
use std::path::PathBuf;

/// Options for one run: what started it, what to convert, and the time it counts from.
pub struct RunOpts {
    /// `manual`, `git` or `tick`
    pub trigger: String,
    /// A commit to convert from instead of the checkpoint; None uses the checkpoint.
    pub since: Option<String>,
    /// True to convert every file, not only the ones changed since the checkpoint.
    pub all: bool,
    /// The program the learner job calls to make model calls.
    pub binary: PathBuf,
    /// The time the run counts from, in Unix seconds.
    pub now: i64,
}

impl RunOpts {
    /// Options for a run started by hand: now, no commit to convert from, not all files.
    pub fn manual() -> RunOpts {
        Self::manual_for(crate::paths::Harness::Claude)
    }

    /// Options for a manual run targeting a specific harness (`claude` or `agy`).
    pub fn manual_for(harness: crate::paths::Harness) -> RunOpts {
        RunOpts {
            trigger: "manual".into(),
            since: None,
            all: false,
            binary: runner::binary_for(harness),
            now: timeutil::now_secs(),
        }
    }
}

/// What happened when a job was asked to run.
pub enum Outcome {
    /// The job ran (or was refused by a rule); this is its history line.
    Ran(Box<RunRecord>),
    /// Another run holds the lock; this trigger was queued for it (and logged as skipped).
    Queued(Box<RunRecord>),
    /// The job is off and the trigger is not manual: nothing was done, nothing is logged.
    Off,
}

/// The file that marks a job as running: its pid and start time.
fn running_path(env: &Env, job: &str) -> PathBuf {
    jobs::state_root(env)
        .join("state")
        .join(format!("{job}.running"))
}

/// Has this job had a run started by hand that got as far as reading? Scheduled runs wait for it.
pub fn had_manual_run(env: &Env, job: &str) -> bool {
    jobrun::read_runs(env).iter().any(|r| {
        r.job == job
            && r.trigger == "manual"
            && matches!(r.status.as_str(), "ok" | "skipped" | "stopped")
    })
}

/// When a job runs next, in a few words (the Jobs tab and `jobs list` show this).
pub fn next_run_text(env: &Env, j: &JobSpec) -> String {
    use jobs::Trigger;
    match &j.trigger {
        Trigger::Manual => "by hand".into(),
        Trigger::Git { event, .. } => {
            if j.enabled {
                format!("next {event}")
            } else {
                "off".into()
            }
        }
        Trigger::SessionStart => {
            if !j.enabled {
                return "off".into();
            }
            if matches!(j.work, Work::Learner(_)) && !had_manual_run(env, &j.id) {
                return "first run by hand".into();
            }
            let today = timeutil::day(timeutil::now_secs());
            if jobrun::read_runs(env)
                .iter()
                .any(|r| r.job == j.id && r.trigger == "tick" && r.started.starts_with(&today))
            {
                "tomorrow".into()
            } else {
                "next session".into()
            }
        }
    }
}

/// A run in progress, if one is: (pid, started).
pub fn running(env: &Env, job: &str) -> Option<(u64, String)> {
    let (pid, started) = running_mark(env, job)?;
    // a run that was killed leaves its mark behind: a dead process is not "running now"
    pid_alive(pid).then_some((pid, started))
}

/// Remember in the run's mark what it has spent so far: a run that is killed cannot write its
/// own history line, the next run does it and uses this figure.
pub(crate) fn note_spent(env: &Env, job: &str, spent: f64) {
    let p = running_path(env, job);
    let Ok(t) = std::fs::read_to_string(&p) else {
        return;
    };
    let Ok(mut v) = serde_json::from_str::<Value>(&t) else {
        return;
    };
    v["spent"] = json!(spent);
    let _ = std::fs::write(&p, v.to_string());
}

/// The mark a run leaves while it works, whether or not its process is still there.
fn running_mark(env: &Env, job: &str) -> Option<(u64, String)> {
    let t = std::fs::read_to_string(running_path(env, job)).ok()?;
    let v: Value = serde_json::from_str(&t).ok()?;
    Some((v["pid"].as_u64()?, v["started"].as_str()?.to_string()))
}

/// Whether a process with this id is still alive, by kill -0.
#[cfg(unix)]
fn pid_alive(pid: u64) -> bool {
    std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(true)
}

/// On other systems there is no kill -0: the mark is treated as a live run.
#[cfg(not(unix))]
fn pid_alive(_: u64) -> bool {
    true
}

/// The history and the inbox must be readable before a model is called: a run that cannot
/// record what it did must not spend money.
fn state_readable(env: &Env, spec: &JobSpec) -> Result<()> {
    let p = jobs::runs_path(env);
    if p.exists() {
        std::fs::read(&p).map_err(|e| KitError::io(&p, e))?;
    }
    crate::inbox::list(env)?;
    // the learner's list of sessions it has read lives in the state file: unreadable, it would
    // read them all again, and that costs money
    if matches!(spec.work, Work::Learner(_)) {
        let today = crate::timeutil::day(crate::timeutil::now_secs());
        if let Some(why) = jobrun::history_trouble(env, &today) {
            return Err(KitError::User(format!(
                "{} is damaged ({why}), so what was spent today cannot be counted and the budget would be blind. Fix or delete the bad lines (they are left as they are; this failed run is added after them), then run again",
                p.display()
            )));
        }
        let sp = jobrun::state_path(env, &spec.id);
        match std::fs::read(&sp) {
            Ok(b) => {
                let ok = serde_json::from_slice::<Value>(&b).is_ok_and(|v| v.is_object());
                if !ok {
                    return Err(KitError::User(format!(
                        "{} is damaged, so the job would read every session again and spend money on it. Restore it from a copy, or delete it to start over",
                        sp.display()
                    )));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(KitError::io(&sp, e)),
        }
    }
    Ok(())
}

/// Check the approval of a documents job: the command it will run is the one the user saw.
fn approved(env: &Env, spec: &JobSpec) -> std::result::Result<(), String> {
    let Work::Docs(d) = &spec.work else {
        return Ok(());
    };
    let want = crate::install::sha_hex(&d.approval_text());
    let recs = crate::setup::read_records(env).unwrap_or_default();
    for r in recs {
        for a in r["artifacts"].as_array().cloned().unwrap_or_default() {
            if a["kind"] == "job" && a["job"] == spec.id.as_str() {
                return match a["approved_command_sha"].as_str() {
                    Some(sha) if sha == want => Ok(()),
                    _ => Err(format!(
                        "the command of job {} changed since you approved it (approved: {:?}). It will not run. Put the approved command back, or update the setup (`kanban-kit setups update FILE`) to approve the new one",
                        spec.id,
                        a["approved_command"].as_str().unwrap_or("")
                    )),
                };
            }
        }
    }
    Err(format!(
        "job {} has no recorded approval of its command: install it through a setup (`kanban-kit setups install FILE`) so you see and approve the command",
        spec.id
    ))
}

/// Runs a job once and logs it; logs nothing for a disabled non-manual run or a busy manual one.
pub fn execute(env: &Env, id: &str, opts: &RunOpts) -> Result<Outcome> {
    let spec: JobSpec = jobs::load(env, id)?;
    if opts.trigger != "manual" && !spec.enabled {
        return Ok(Outcome::Off);
    }
    let Some(_lock) = jobrun::try_lock(env, id)? else {
        let who = running(env, id)
            .map(|(pid, since)| format!(" (process {pid}, since {since})"))
            .unwrap_or_default();
        if opts.trigger == "manual" {
            return Err(KitError::Conflict(format!(
                "job {id} is already running{who}: wait for it, or look at `kanban-kit jobs history {id}`"
            )));
        }
        // keep the trigger: the run that holds the lock looks again before it ends
        let p = jobrun::pending_path(env, id);
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(&p, b"1");
        let mut rec = RunRecord::begin(id, &opts.trigger);
        let queued = matches!(spec_work_is_docs(env, id), Some(true));
        rec.finish("skipped", if queued {
            format!("locked: another run of this job is in progress{who}; this trigger is queued for it")
        } else {
            format!("locked: another run of this job is in progress{who}; this trigger is dropped (the next run reads what is new)")
        });
        jobrun::append_run(env, &rec)?;
        return Ok(Outcome::Queued(Box::new(rec)));
    };
    // a marker left by a run that died (kill -9, power cut): say so in the history
    if let Some((pid, started)) = running_mark(env, id) {
        let mut dead = RunRecord::begin(id, "unknown");
        dead.started = started.clone();
        // what it had spent when it died (a call in flight is not counted: unknown)
        let spent = std::fs::read_to_string(running_path(env, id))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v["spent"].as_f64())
            .unwrap_or(0.0);
        dead.cost_usd = spent;
        dead.cost_estimated = true;
        dead.finish("interrupted", format!("the run of process {pid} that started {started} never finished (the process was killed or the machine stopped)"));
        let _ = jobrun::append_run(env, &dead);
        let _ = std::fs::remove_file(running_path(env, id));
    }
    let mut rec = RunRecord::begin(id, &opts.trigger);
    let marker = json!({"pid": std::process::id(), "started": rec.started, "run_id": rec.run_id});
    {
        let p = running_path(env, id);
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(&p, marker.to_string());
    }
    let finish = |env: &Env, rec: &mut RunRecord| -> Result<()> {
        if rec.ended.is_empty() {
            rec.finish("failed", "the run ended without a result");
        }
        let _ = std::fs::remove_file(running_path(env, id));
        jobrun::append_run(env, rec)
    };
    rec.details = json!({"kind": match spec.work { Work::Docs(_) => "deterministic", Work::Learner(_) => "model" }});
    if let Err(e) = state_readable(env, &spec) {
        rec.finish("failed", e.to_string());
        finish(env, &mut rec)?;
        return Ok(Outcome::Ran(Box::new(rec)));
    }
    match &spec.work {
        Work::Docs(d) => {
            if let Err(why) = approved(env, &spec) {
                rec.finish("failed", why);
            } else if !crate::gitx::remotes(
                &d.repo.canonicalize().unwrap_or_else(|_| d.repo.clone()),
            )
            .is_empty()
                && !spec.allow_remote
            {
                rec.finish(
                    "skipped",
                    "this repository has a remote (documents could be pushed). The job does not run until you allow it: update the setup with --allow-remote",
                );
            } else if let Some(w) = crate::docsjob::split_command(&d.command)
                .ok()
                .and_then(|w| w.first().cloned())
                .filter(|w| !crate::setup::on_path(w))
            {
                rec.finish("failed", format!("converter not found: {w:?} is not on PATH; install it, then run `kanban-kit jobs run {id}`"));
            } else {
                match docsjob::run(env, &spec, d, opts.since.as_deref(), opts.all, &mut rec) {
                    Ok(c) => {
                        let mut det = rec.details.as_object().cloned().unwrap_or_default();
                        for (k, v) in [
                            ("converted", c.converted),
                            ("renamed", c.renamed),
                            ("deleted", c.deleted),
                            ("unchanged", c.unchanged),
                            ("failed", c.failed),
                            ("skipped", c.skipped),
                        ] {
                            det.insert(k.into(), json!(v));
                        }
                        if spec.allow_remote {
                            det.insert("override".into(), json!("allow_remote"));
                        }
                        rec.details = Value::Object(det);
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
        }
        Work::Learner(l) => {
            if opts.trigger != "manual" && !had_manual_run(env, id) {
                rec.finish(
                    "skipped",
                    format!("first run must be started by hand: kanban-kit jobs run {id}"),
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
    finish(env, &mut rec)?;
    Ok(Outcome::Ran(Box::new(rec)))
}

/// Set the `enabled` switch of a job file (used by `Op::JobEnable`).
pub fn with_enabled(text: &str, enabled: bool) -> Result<String> {
    let mut spec: JobSpec = serde_json::from_str(text)
        .map_err(|e| KitError::User(format!("not a valid job file: {e}")))?;
    spec.enabled = enabled;
    Ok(spec.to_json())
}

/// Change the budget of a job file (used by `Op::JobBudget`).
pub fn with_budget(text: &str, per_run: Option<f64>, per_day: Option<f64>) -> Result<String> {
    let mut spec: JobSpec = serde_json::from_str(text)
        .map_err(|e| KitError::User(format!("not a valid job file: {e}")))?;
    if let Some(r) = per_run {
        spec.budget.per_run_usd = r;
    }
    if let Some(d) = per_day {
        spec.budget.per_day_usd = d;
    }
    spec.validate()?;
    Ok(spec.to_json())
}

/// Is the job a documents job (its runs look again at the end when a trigger came in meanwhile)?
fn spec_work_is_docs(env: &Env, id: &str) -> Option<bool> {
    jobs::load(env, id)
        .ok()
        .map(|j| matches!(j.work, Work::Docs(_)))
}
