//! Jobs: the part that decides when something runs, and what is remembered about it.
//!
//! Two kinds:
//! - a *deterministic* job: an event (a git commit) runs a command template the user approved
//!   word for word; no model, never blocks the commit;
//! - a *model* job: reads local data, asks a model that has no tools, and puts proposals in the
//!   inbox. The built-in preset is `learner` (system A).
//!
//! Files (all under `~/.claude/kanban-kit/`, next to the install manifest):
//! - `jobs/<id>.json`: the job (`JobSpec`), written by a setup, enabled or disabled by the user;
//! - `state/<id>.json`: counters and the last checkpoint of one job;
//! - `runs.jsonl`: one line per finished run, the history shown by `jobs history`.
use crate::error::{KitError, Result};
use crate::paths::Env;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// How a job does its work: a fixed command, or a model call.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum JobKind {
    /// A command the user approved word for word; no model runs.
    Deterministic,
    /// A model with no tools; its proposals go to the inbox.
    Model,
}

/// What starts a job.
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Trigger {
    /// Only when the user runs it (`jobs run`).
    Manual,
    /// A git event in `repo` (`post-commit`, `post-merge`, `post-checkout`, `pre-push`).
    // The fields are named in the variant's doc; a doc line on each would force a line break.
    #[allow(missing_docs)]
    Git { event: String, repo: PathBuf },
    /// When a Claude Code session opens (the SessionStart hook runs `jobs tick`), at most
    /// once a day. Off until the user turns the tick on.
    SessionStart,
}

/// Spending limits of one job, in US dollars.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Budget {
    /// Highest cost, in US dollars, one run may reach (each model call gets what is left).
    pub per_run_usd: f64,
    /// Highest total of one calendar day; the kit refuses to start a call past it.
    pub per_day_usd: f64,
}

impl Default for Budget {
    fn default() -> Self {
        Budget {
            per_run_usd: 0.05,
            per_day_usd: 0.25,
        }
    }
}

/// The documents job: files changed since a checkpoint commit are converted by an external
/// tool whose command line the user approved.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DocsSpec {
    /// The git repository the job reads its changed files from.
    pub repo: PathBuf,
    /// Only paths under one of these folders (relative to `repo`) are converted; empty = all.
    #[serde(default)]
    pub folders: Vec<String>,
    /// Only files with one of these extensions (no dot, lower case); empty = all.
    #[serde(default)]
    pub extensions: Vec<String>,
    /// The approved command, one line. `{input}` and `{output}` stand for the two paths.
    pub command: String,
    /// Where converted files go (relative to `repo`, normally outside tracked folders).
    pub output_dir: String,
}

impl DocsSpec {
    /// Everything the user approves for a documents job: what runs, and where it reads and
    /// writes. A change to any of it after the approval stops the job.
    pub fn approval_text(&self) -> String {
        format!(
            "command: {}\noutput_dir: {}\nfolders: {:?}\nextensions: {:?}\nrepo: {}",
            self.command,
            self.output_dir,
            self.folders,
            self.extensions,
            self.repo.display()
        )
    }

    /// The folders must be plain relative paths, and the output folder must not be one of them,
    /// inside one, or the repository itself: the job writes and deletes files there.
    pub fn validate_paths(&self, id: &str) -> Result<()> {
        use std::path::Component;
        let plain = |what: &str, p: &str| -> Result<()> {
            let path = Path::new(p);
            let ok = !p.is_empty()
                && !p.contains('\\')
                && path.components().all(|c| matches!(c, Component::Normal(_)))
                && path.components().next().map(|c| c.as_os_str()) != Some(".git".as_ref());
            if ok {
                Ok(())
            } else {
                Err(KitError::User(format!(
                    "job {id}: {what} {p:?} must be a plain folder path inside the repository (relative, no '..', not '.', not .git)"
                )))
            }
        };
        plain("output_dir", &self.output_dir)?;
        let out = Path::new(self.output_dir.trim_end_matches('/'));
        for f in &self.folders {
            plain("folder", f)?;
            let fp = Path::new(f.trim_end_matches('/'));
            if out.starts_with(fp) || fp.starts_with(out) {
                return Err(KitError::User(format!(
                    "job {id}: output_dir {:?} overlaps the folder {f:?} it reads from: the job would convert its own output or overwrite your files",
                    self.output_dir
                )));
            }
        }
        Ok(())
    }
}

/// The built-in model job.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct LearnerSpec {
    /// Model for stage 1 (one session per call) and stage 2 (merge).
    pub stage1_model: String,
    /// Model for stage 2, the merge of the stage 1 results.
    pub stage2_model: String,
    /// Sessions older than this many days are skipped on the first run.
    pub window_days: u32,
    /// A session counts as finished when its transcript has not changed for this many hours.
    pub finished_hours: u32,
    /// Proposals kept per run.
    pub max_proposals: u32,
}

impl Default for LearnerSpec {
    fn default() -> Self {
        LearnerSpec {
            stage1_model: "haiku".into(),
            stage2_model: "sonnet".into(),
            window_days: 7,
            finished_hours: 6,
            max_proposals: 5,
        }
    }
}

/// What a job does, chosen by its preset: documents or the learner.
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(tag = "preset", rename_all = "kebab-case")]
pub enum Work {
    /// The documents preset: converts changed files with the approved command.
    Docs(DocsSpec),
    /// The learner preset: reads local sessions and proposes inbox items.
    Learner(LearnerSpec),
}

// serde_json is built with `arbitrary_precision` here, and that breaks numbers inside enums
// that carry an internal tag (serde buffers them as maps). So these two enums are read by
// hand from a `Value`; writing them uses the derive.
impl<'de> Deserialize<'de> for Trigger {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        use serde::de::Error;
        let v = serde_json::Value::deserialize(d)?;
        match v.get("type").and_then(|t| t.as_str()) {
            Some("manual") => Ok(Trigger::Manual),
            Some("session-start") => Ok(Trigger::SessionStart),
            Some("git") => {
                let event = v
                    .get("event")
                    .and_then(|x| x.as_str())
                    .ok_or_else(|| D::Error::custom("trigger git: missing \"event\""))?;
                let repo = v
                    .get("repo")
                    .and_then(|x| x.as_str())
                    .ok_or_else(|| D::Error::custom("trigger git: missing \"repo\""))?;
                Ok(Trigger::Git {
                    event: event.to_string(),
                    repo: PathBuf::from(repo),
                })
            }
            other => Err(D::Error::custom(format!(
                "unknown trigger type {other:?}: expected manual, git or session-start"
            ))),
        }
    }
}

impl<'de> Deserialize<'de> for Work {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        use serde::de::Error;
        let v = serde_json::Value::deserialize(d)?;
        match v.get("preset").and_then(|t| t.as_str()) {
            Some("docs") => serde_json::from_value::<DocsSpec>(v)
                .map(Work::Docs)
                .map_err(D::Error::custom),
            Some("learner") => serde_json::from_value::<LearnerSpec>(v)
                .map(Work::Learner)
                .map_err(D::Error::custom),
            other => Err(D::Error::custom(format!(
                "unknown work preset {other:?}: expected docs or learner"
            ))),
        }
    }
}

/// One installed job: what starts it, what it does and its limits.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct JobSpec {
    /// Short id, also the job file name; see `valid_id`.
    pub id: String,
    /// Short text saying what the job is for.
    #[serde(default)]
    pub description: String,
    /// Whether its trigger (git event or session start) starts it; a run by hand works either way.
    pub enabled: bool,
    /// What starts the job: a git event, a session start or a manual run.
    pub trigger: Trigger,
    /// What the job does, with its own settings.
    pub work: Work,
    /// The setup that installed it, if any.
    #[serde(default)]
    pub setup: Option<String>,
    /// Spending limits for each run and for each day.
    #[serde(default)]
    pub budget: Budget,
    /// Documents jobs: run even though the repository has a git remote (the user said so).
    #[serde(default)]
    pub allow_remote: bool,
}

impl JobSpec {
    /// The job's kind, from its work: a documents job is Deterministic, a learner job is Model.
    pub fn kind(&self) -> JobKind {
        match self.work {
            Work::Docs(_) => JobKind::Deterministic,
            Work::Learner(_) => JobKind::Model,
        }
    }

    /// Check a spec before anything is written.
    pub fn validate(&self) -> Result<()> {
        valid_id("job id", &self.id)?;
        if let Trigger::Git { event, .. } = &self.trigger {
            if !GIT_EVENTS.contains(&event.as_str()) {
                return Err(KitError::User(format!(
                    "job {}: git event {event:?}: expected one of {}",
                    self.id,
                    GIT_EVENTS.join(", ")
                )));
            }
        }
        if let Work::Docs(d) = &self.work {
            if !d.command.contains("{input}") || !d.command.contains("{output}") {
                return Err(KitError::User(format!(
                    "job {}: the command must contain {{input}} and {{output}}",
                    self.id
                )));
            }
            if d.command.contains('\n') {
                return Err(KitError::User(format!(
                    "job {}: the command must be one line",
                    self.id
                )));
            }
            d.validate_paths(&self.id)?;
        }
        let sane = self.budget.per_run_usd > 0.0
            && self.budget.per_run_usd.is_finite()
            && self.budget.per_day_usd >= self.budget.per_run_usd
            && self.budget.per_day_usd.is_finite();
        if !sane {
            return Err(KitError::User(format!(
                "job {}: budget: per-run must be above 0 and per-day at least per-run",
                self.id
            )));
        }
        Ok(())
    }

    /// The job as pretty-printed JSON, ending with a newline.
    pub fn to_json(&self) -> String {
        let mut s = serde_json::to_string_pretty(self).expect("job spec is plain data");
        s.push('\n');
        s
    }
}

/// The git hooks a git trigger may name.
pub const GIT_EVENTS: [&str; 4] = ["post-commit", "post-merge", "post-checkout", "pre-push"];

/// A short id usable in file names and commands: lower case letters, digits and `-`.
pub fn valid_id(what: &str, id: &str) -> Result<()> {
    let ok = !id.is_empty()
        && id.len() <= 40
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !id.starts_with('-')
        && !id.ends_with('-');
    if ok {
        Ok(())
    } else {
        Err(KitError::User(format!(
            "{what} {id:?}: use 1 to 40 characters: lower-case letters, digits and '-', not starting or ending with '-'"
        )))
    }
}

/// Harness-specific state folder (`~/.claude/kanban-kit/` or `~/.gemini/config/kanban-kit/`).
pub fn state_root(env: &Env) -> PathBuf {
    env.kit_state_dir()
}
/// Folder holding one JSON file per job.
pub fn jobs_dir(env: &Env) -> PathBuf {
    state_root(env).join("jobs")
}
/// File that stores the job with this id.
pub fn job_path(env: &Env, id: &str) -> PathBuf {
    jobs_dir(env).join(format!("{id}.json"))
}
/// The run history file: one JSON line per finished run.
pub fn runs_path(env: &Env) -> PathBuf {
    state_root(env).join("runs.jsonl")
}

/// Read and check one installed job by its id.
pub fn load(env: &Env, id: &str) -> Result<JobSpec> {
    valid_id("job id", id)?;
    let p = job_path(env, id);
    let text = fs::read_to_string(&p).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            KitError::User(format!(
                "no job named {id:?}: `kanban-kit jobs list` shows the installed ones"
            ))
        } else {
            KitError::io(&p, e)
        }
    })?;
    let spec: JobSpec = serde_json::from_str(&text)
        .map_err(|e| KitError::User(format!("{}: not a valid job file: {e}", p.display())))?;
    spec.validate()?;
    Ok(spec)
}

/// Every installed job, sorted by id. A file that cannot be read is skipped and named in
/// the second list.
pub fn load_all(env: &Env) -> (Vec<JobSpec>, Vec<String>) {
    let mut specs = Vec::new();
    let mut bad = Vec::new();
    let Ok(rd) = fs::read_dir(jobs_dir(env)) else {
        return (specs, bad);
    };
    let mut paths: Vec<PathBuf> = rd
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().map(|x| x == "json").unwrap_or(false))
        .collect();
    paths.sort();
    for p in paths {
        let name = p
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        match fs::read_to_string(&p)
            .map_err(|e| e.to_string())
            .and_then(|t| serde_json::from_str::<JobSpec>(&t).map_err(|e| e.to_string()))
        {
            Ok(s) => specs.push(s),
            Err(e) => bad.push(format!("{name}: {e}")),
        }
    }
    (specs, bad)
}

/// Write a job file atomically (temp file in the same folder, then rename).
pub fn write_spec(path: &Path, spec: &JobSpec) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| KitError::io(dir, e))?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, spec.to_json()).map_err(|e| KitError::io(&tmp, e))?;
    fs::rename(&tmp, path).map_err(|e| KitError::io(path, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn docs_job() -> JobSpec {
        JobSpec {
            id: "docs-sync".into(),
            description: "convert changed docs".into(),
            enabled: true,
            trigger: Trigger::Git {
                event: "post-commit".into(),
                repo: PathBuf::from("/r"),
            },
            work: Work::Docs(DocsSpec {
                repo: PathBuf::from("/r"),
                folders: vec![],
                extensions: vec!["pdf".into()],
                command: "kakemono convert {input} -o {output}".into(),
                output_dir: ".kk/converted".into(),
            }),
            setup: None,
            budget: Budget::default(),
            allow_remote: false,
        }
    }

    #[test]
    fn a_job_round_trips_through_json() {
        let j = docs_job();
        let back: JobSpec = serde_json::from_str(&j.to_json()).unwrap();
        assert_eq!(j, back);
        assert_eq!(j.kind(), JobKind::Deterministic);
    }

    #[test]
    fn bad_ids_and_commands_are_refused() {
        assert!(valid_id("x", "Bad").is_err());
        assert!(valid_id("x", "").is_err());
        assert!(valid_id("x", "a/b").is_err());
        assert!(valid_id("x", "ok-1").is_ok());
        let mut j = docs_job();
        j.work = Work::Docs(DocsSpec {
            repo: "/r".into(),
            folders: vec![],
            extensions: vec![],
            command: "kakemono {input}".into(),
            output_dir: "o".into(),
        });
        assert!(j.validate().is_err());
        let mut j = docs_job();
        j.trigger = Trigger::Git {
            event: "pre-rebase".into(),
            repo: "/r".into(),
        };
        assert!(j.validate().is_err());
    }
}
