//! What a run leaves behind: the history line, the lock, the per-job state.
use crate::error::{KitError, Result};
use crate::jobs;
use crate::paths::Env;
use crate::timeutil;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::PathBuf;

/// One line of the run history: what ran, when, how it ended and what it cost.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RunRecord {
    /// Unique id of the run: time, nanoseconds and process id.
    pub run_id: String,
    /// Id of the job that ran.
    pub job: String,
    /// `manual`, `git`, `tick`
    pub trigger: String,
    /// When the run started, as an ISO time.
    pub started: String,
    /// When the run ended, as an ISO time; empty while it runs.
    pub ended: String,
    /// `ok`, `failed`, `skipped` (nothing to do or a rule said no), `stopped` (a budget stopped it)
    pub status: String,
    /// What the model calls of the run cost, in US dollars.
    #[serde(default)]
    pub cost_usd: f64,
    /// The cost is the kit's estimate: the model program did not report a usable figure.
    #[serde(default)]
    pub cost_estimated: bool,
    /// How many model calls the run made.
    #[serde(default)]
    pub calls: u32,
    /// One line saying what the run did or why it stopped.
    pub message: String,
    /// Problems that did not stop the run, one per line.
    #[serde(default)]
    pub warnings: Vec<String>,
    /// Extra data about the run, as free-form JSON.
    #[serde(default)]
    pub details: Value,
}

impl RunRecord {
    /// A new record for `job`, started now and not yet finished.
    pub fn begin(job: &str, trigger: &str) -> RunRecord {
        let now = timeutil::now_secs();
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0);
        RunRecord {
            run_id: format!("{now}-{nanos:09}-{}", std::process::id()),
            job: job.to_string(),
            trigger: trigger.to_string(),
            started: timeutil::iso(now),
            ended: String::new(),
            status: "running".into(),
            cost_usd: 0.0,
            cost_estimated: false,
            calls: 0,
            message: String::new(),
            warnings: Vec::new(),
            details: json!({}),
        }
    }

    /// Set the end time, status and message of the run.
    pub fn finish(&mut self, status: &str, message: impl Into<String>) {
        self.ended = timeutil::iso(timeutil::now_secs());
        self.status = status.to_string();
        self.message = message.into();
    }
}

/// The state file of a job: its counters and last checkpoint.
pub fn state_path(env: &Env, job: &str) -> PathBuf {
    jobs::state_root(env)
        .join("state")
        .join(format!("{job}.json"))
}

/// The lock file of a job, held while one of its runs goes on.
pub fn lock_path(env: &Env, job: &str) -> PathBuf {
    jobs::state_root(env)
        .join("state")
        .join(format!("{job}.lock"))
}

/// Path of the mark a locked-out trigger writes; a running docs job sees it and does one more pass.
pub fn pending_path(env: &Env, job: &str) -> PathBuf {
    jobs::state_root(env)
        .join("state")
        .join(format!("{job}.pending"))
}

/// The state of a job, or an empty object when it is missing or unreadable.
pub fn load_state(env: &Env, job: &str) -> Value {
    fs::read_to_string(state_path(env, job))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}))
}

/// Write the state of a job atomically (temp file, then rename).
pub fn save_state(env: &Env, job: &str, v: &Value) -> Result<()> {
    let p = state_path(env, job);
    if let Some(d) = p.parent() {
        fs::create_dir_all(d).map_err(|e| KitError::io(d, e))?;
    }
    let tmp = p.with_extension("json.tmp");
    let mut s = serde_json::to_string_pretty(v).unwrap_or_default();
    s.push('\n');
    fs::write(&tmp, s).map_err(|e| KitError::io(&tmp, e))?;
    fs::rename(&tmp, &p).map_err(|e| KitError::io(&p, e))
}

/// Holds the lock of one job until dropped. The OS gives the lock back if the process dies.
pub struct JobLock {
    /// The open lock file; the lock is held for as long as it stays open.
    _f: fs::File,
}

/// Take the job's lock without waiting. `Ok(None)` = another run holds it.
pub fn try_lock(env: &Env, job: &str) -> Result<Option<JobLock>> {
    let p = lock_path(env, job);
    if let Some(d) = p.parent() {
        fs::create_dir_all(d).map_err(|e| KitError::io(d, e))?;
    }
    let f = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&p)
        .map_err(|e| KitError::io(&p, e))?;
    match f.try_lock() {
        Ok(()) => Ok(Some(JobLock { _f: f })),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(KitError::io(&p, e)),
    }
}

/// Append one run record as a line to the run history.
pub fn append_run(env: &Env, r: &RunRecord) -> Result<()> {
    let p = jobs::runs_path(env);
    if let Some(d) = p.parent() {
        fs::create_dir_all(d).map_err(|e| KitError::io(d, e))?;
    }
    let mut line = serde_json::to_string(r).expect("run record is plain data");
    line.push('\n');
    // one write call in append mode: lines from two processes do not interleave
    // a last line that was cut off (no newline) must not swallow this record: start a new line,
    // and leave every earlier byte as it is
    if fs::read(&p).is_ok_and(|b| !b.is_empty() && !b.ends_with(b"\n")) {
        line.insert(0, '\n');
    }
    let mut f = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&p)
        .map_err(|e| KitError::io(&p, e))?;
    f.write_all(line.as_bytes())
        .map_err(|e| KitError::io(&p, e))
}

/// All history lines, oldest first; a line that does not parse is skipped.
pub fn read_runs(env: &Env) -> Vec<RunRecord> {
    let Ok(t) = fs::read_to_string(jobs::runs_path(env)) else {
        return Vec::new();
    };
    t.lines()
        .filter_map(|l| serde_json::from_str::<RunRecord>(l).ok())
        .collect()
}

/// How many non-empty lines of the history cannot be read (cut off, or edited by hand).
pub fn unreadable_lines(env: &Env) -> usize {
    let Ok(t) = fs::read_to_string(jobs::runs_path(env)) else {
        return 0;
    };
    t.lines()
        .filter(|l| !l.trim().is_empty() && serde_json::from_str::<RunRecord>(l).is_err())
        .count()
}

/// Is the history too damaged to count today's spending? A file with lines but none that can be
/// read, or a damaged line that mentions today, hides money already spent: a model run must not
/// start on top of it. Damaged lines from other days do not matter.
pub fn history_trouble(env: &Env, today: &str) -> Option<String> {
    let bytes = fs::read(jobs::runs_path(env)).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let mut lines = 0usize;
    let mut good = 0usize;
    let mut bad_today = false;
    for l in text.lines().filter(|l| !l.trim().is_empty()) {
        lines += 1;
        if serde_json::from_str::<RunRecord>(l).is_ok() {
            good += 1;
        } else if l.contains(today) {
            bad_today = true;
        }
    }
    if lines > 0 && good == 0 {
        Some("no line of it can be read".into())
    } else if bad_today {
        Some("a damaged line of it is from today".into())
    } else {
        None
    }
}

/// Money spent by runs that started on the UTC day `day` (all jobs).
pub fn day_cost(env: &Env, day: &str) -> f64 {
    read_runs(env)
        .iter()
        .filter(|r| r.started.starts_with(day))
        .map(|r| r.cost_usd)
        .sum::<f64>()
        // an empty sum is -0.0, which prints as "-0.0000"
        + 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env() -> (tempfile::TempDir, Env) {
        let d = tempfile::tempdir().unwrap();
        let env = Env::new(d.path().join("home"), d.path());
        fs::create_dir_all(env.home.join(".claude")).unwrap();
        (d, env)
    }

    #[test]
    fn history_round_trips_and_sums_a_day() {
        let (_d, env) = env();
        let mut a = RunRecord::begin("j", "manual");
        a.cost_usd = 0.01;
        a.finish("ok", "done");
        let mut b = RunRecord::begin("j", "tick");
        b.cost_usd = 0.02;
        b.finish("ok", "done");
        append_run(&env, &a).unwrap();
        append_run(&env, &b).unwrap();
        let runs = read_runs(&env);
        assert_eq!(runs.len(), 2);
        let day = &a.started[..10];
        assert!((day_cost(&env, day) - 0.03).abs() < 1e-9);
        assert_eq!(day_cost(&env, "1999-01-01"), 0.0);
    }

    #[test]
    fn a_garbage_history_line_is_skipped() {
        let (_d, env) = env();
        let mut a = RunRecord::begin("j", "manual");
        a.finish("ok", "x");
        append_run(&env, &a).unwrap();
        let p = jobs::runs_path(&env);
        let mut t = fs::read_to_string(&p).unwrap();
        t.push_str("not json\n");
        fs::write(&p, t).unwrap();
        assert_eq!(read_runs(&env).len(), 1);
    }

    #[test]
    fn second_lock_is_refused_until_the_first_is_dropped() {
        let (_d, env) = env();
        let a = try_lock(&env, "j").unwrap().expect("first");
        assert!(try_lock(&env, "j").unwrap().is_none());
        drop(a);
        // another test thread may be inside fork/exec and hold a copy of the descriptor for a
        // moment: give the lock a short time to come free
        let mut got = false;
        for _ in 0..100 {
            if try_lock(&env, "j").unwrap().is_some() {
                got = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(got, "the lock is free after the first holder is dropped");
    }

    #[test]
    fn a_new_run_never_joins_a_cut_off_last_line() {
        let (_d, env) = env();
        let p = jobs::runs_path(&env);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, "{\"run_id\":\"cut").unwrap();
        let mut r = RunRecord::begin("j", "manual");
        r.finish("ok", "m");
        append_run(&env, &r).unwrap();
        let t = fs::read_to_string(&p).unwrap();
        assert!(
            t.starts_with("{\"run_id\":\"cut\n"),
            "earlier bytes untouched: {t}"
        );
        assert_eq!(read_runs(&env).len(), 1);
        assert_eq!(unreadable_lines(&env), 1);
    }
}
