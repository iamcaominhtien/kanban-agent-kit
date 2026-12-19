//! `kanban-kit setups`, `jobs` and `inbox`: the commands of the automation part (setups, jobs,
//! the inbox of proposals). The TUI offers the same things (tabs Jobs and Inbox, setups in the
//! Bundles tab) through the same functions of `kit-core`.
//!
//! Every command that writes follows one rule: it shows what it will change, and goes ahead only
//! when you said so: `--yes`, or `y` at the prompt in a terminal. `--dry-run` shows and stops.
//! With `--json` the only thing on stdout is JSON; messages go to stderr.
use crate::cli::{engine, run_ops, Cli};
use clap::Subcommand;
use kit_core::inbox;
use kit_core::install::Op;
use kit_core::jobexec::{self, Outcome, RunOpts};
use kit_core::jobrun::{self, RunRecord};
use kit_core::jobs::{self, JobSpec, Trigger, Work};
use kit_core::learner;
use kit_core::router::{self, Category};
use kit_core::setup::{self, SetupDef, SetupInstall, SetupRemove};
use kit_core::{timeutil, Engine, Env, KitError};
use serde_json::{json, Value};
use std::io::IsTerminal;
use std::path::PathBuf;

/// The result of a command: nothing on success, or the error to report.
type R = Result<(), KitError>;

// A doc comment here would become --help text, so the lint is allowed instead.
#[allow(missing_docs, clippy::missing_docs_in_private_items)]
#[derive(Subcommand)]
pub enum SetupsCmd {
    /// Install a setup from a JSON file, or a built-in one by name (`daily-learn`): marked text blocks, exclude lines, git hooks, jobs
    Install {
        file: PathBuf,
        /// Go ahead without asking
        #[arg(long)]
        yes: bool,
        /// Allow appending to a git hook in a folder the team tracks (`.githooks`, `.husky`)
        #[arg(long)]
        allow_tracked_hook: bool,
        /// Let the documents jobs run in a repository that has a git remote
        #[arg(long)]
        allow_remote: bool,
        /// The kanban-kit binary the hook lines run (default: the one on PATH)
        #[arg(long, value_name = "PATH")]
        hook_command: Option<PathBuf>,
    },
    /// Install a newer version of a setup that is already installed
    Update {
        file: PathBuf,
        #[arg(long)]
        yes: bool,
        #[arg(long)]
        allow_tracked_hook: bool,
        #[arg(long)]
        allow_remote: bool,
        #[arg(long, value_name = "PATH")]
        hook_command: Option<PathBuf>,
    },
    /// List the installed setups, and what no longer matches them
    List,
    /// Show what one setup put where
    Show { id: String },
    /// Remove a setup (text you changed is kept). Approved lessons stay unless --lessons
    Remove {
        id: String,
        #[arg(long)]
        yes: bool,
        /// Also take out the lessons you approved from this setup's inbox
        #[arg(long)]
        lessons: bool,
    },
    /// Delete kanban-kit's own state: job files, run history, inbox. Refused while a setup or lesson is installed
    Purge {
        #[arg(long)]
        yes: bool,
    },
}

// A doc comment here would become --help text, so the lint is allowed instead.
#[allow(missing_docs, clippy::missing_docs_in_private_items)]
#[derive(Subcommand)]
pub enum JobsCmd {
    /// List the jobs with their state, next run, last run and cost
    List,
    /// Show one job: what starts it, what it does, what it may spend
    Show { id: String },
    /// Run a job now. The first run of a model job is by hand and shows what it will read and cost
    Run {
        id: String,
        /// Go ahead without asking (the estimate is still printed)
        #[arg(long)]
        yes: bool,
        /// Documents job: compare with this commit instead of the saved checkpoint
        #[arg(long)]
        since: Option<String>,
        /// Documents job: convert every file, not only what changed
        #[arg(long)]
        all: bool,
        /// Who started it: manual (default), git or tick
        #[arg(long, default_value = "manual", hide = true)]
        trigger: String,
    },
    /// Turn a job on
    Enable {
        id: String,
        #[arg(long)]
        yes: bool,
    },
    /// Turn a job off
    Disable {
        id: String,
        #[arg(long)]
        yes: bool,
    },
    /// Change the most a job may spend (US dollars): per run and per day
    Budget {
        id: String,
        #[arg(long)]
        per_run: Option<f64>,
        #[arg(long)]
        per_day: Option<f64>,
        #[arg(long)]
        yes: bool,
    },
    /// What happened in earlier runs
    History {
        id: Option<String>,
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Remove a job and the setup pieces that only it needs (its run history stays)
    Rm {
        id: String,
        #[arg(long)]
        yes: bool,
    },
    /// Run the jobs bound to a git event in the background (what the git hook calls; always exits 0)
    #[command(hide = true)]
    Fire {
        #[arg(long)]
        event: String,
        #[arg(long)]
        repo: PathBuf,
    },
    /// Start the jobs that are due when a session opens, in the background (always exits 0)
    Tick {
        /// Print only how many proposals wait in the inbox (what a session-start hook wants)
        #[arg(long)]
        quiet: bool,
    },
}

// A doc comment here would become --help text, so the lint is allowed instead.
#[allow(missing_docs, clippy::missing_docs_in_private_items)]
#[derive(Subcommand)]
pub enum InboxCmd {
    /// List proposals (pending ones; --all shows every state)
    List {
        #[arg(long)]
        all: bool,
    },
    /// Show one proposal: the words you said, where it would go, what it would write
    Show { id: u64 },
    /// Write an approved proposal into its file (shows the diff with --dry-run)
    Apply {
        id: u64,
        #[arg(long)]
        yes: bool,
    },
    /// Change the text of a pending proposal (opens $EDITOR unless --text is given)
    Edit {
        id: u64,
        #[arg(long)]
        text: Option<String>,
    },
    /// Say no to a proposal; the next run is told not to propose it again
    Reject {
        id: u64,
        #[arg(long, default_value = "")]
        reason: String,
    },
    /// Mark a suggestion as done after you put it in place yourself
    Done { id: u64 },
    /// Take an approved lesson out of its file again
    Forget {
        id: u64,
        #[arg(long)]
        yes: bool,
    },
}

/// The kanban-kit environment (home folder, project, harness), detected now.
fn env(cli: &Cli) -> Result<Env, KitError> {
    Env::detect_for(cli.harness())
}

/// Prints a JSON value, pretty-printed, on stdout.
fn print_json(v: &Value) {
    println!("{}", serde_json::to_string_pretty(v).expect("json"));
}

/// A line for the user: stdout, or stderr when stdout carries JSON.
fn say(cli: &Cli, line: &str) {
    if cli.json {
        eprintln!("{line}");
    } else {
        println!("{line}");
    }
}

/// The kanban-kit binary a hook line runs: the given path, else the npm one, else the one on PATH.
fn hook_binary(given: &Option<PathBuf>) -> Result<PathBuf, KitError> {
    crate::cli::resolve_hook_binary(given)
}

/// Show what will change and go ahead only when told to: `--yes`, or `y` in a terminal.
fn confirm_and_run(
    cli: &Cli,
    eng: &Engine,
    ops: &[Op],
    action: &str,
    id: &str,
    version: &str,
    yes: bool,
) -> R {
    if cli.dry_run {
        return run_ops(cli, eng, ops, action, id, version);
    }
    let plan = eng.plan_ops(ops)?;
    if plan.changed() && !yes {
        if !std::io::stdin().is_terminal() {
            return Err(KitError::User(
                "this writes files: add --yes to go ahead, or --dry-run to see the diff first"
                    .into(),
            ));
        }
        for n in &plan.notes {
            eprintln!("{n}");
        }
        for f in plan.visible() {
            eprintln!("{}", f.diff);
        }
        for k in &plan.kept {
            eprintln!("kept {}: {}", k.path.display(), k.reason);
        }
        eprint!("write this? [y/N] ");
        let mut line = String::new();
        let _ = std::io::stdin().read_line(&mut line);
        if !matches!(line.trim().to_lowercase().as_str(), "y" | "yes") {
            say(cli, "not written");
            return Ok(());
        }
    }
    run_ops(cli, eng, ops, action, id, version)
}

/// A sentence that lists the installed job ids, for error messages.
fn job_names(env: &Env) -> String {
    let (list, _) = jobs::load_all(env);
    if list.is_empty() {
        "there are no jobs installed".to_string()
    } else {
        format!(
            "the jobs are: {}",
            list.iter()
                .map(|j| j.id.clone())
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
}

/// Loads one job by id, or fails with the names of the jobs that exist.
fn load_job(env: &Env, id: &str) -> Result<JobSpec, KitError> {
    if jobs::valid_id("job id", id).is_err() || !jobs::job_path(env, id).exists() {
        return Err(KitError::User(format!(
            "no job named {id:?}: {}",
            job_names(env)
        )));
    }
    jobs::load(env, id)
}

// ---- setups -------------------------------------------------------------------

/// Runs one `setups` command: install, update, list, show, remove or purge.
pub fn run_setups(cli: &Cli, c: &SetupsCmd) -> R {
    match c {
        SetupsCmd::Install {
            file,
            yes,
            allow_tracked_hook,
            allow_remote,
            hook_command,
        }
        | SetupsCmd::Update {
            file,
            yes,
            allow_tracked_hook,
            allow_remote,
            hook_command,
        } => install_file(
            cli,
            file,
            *yes,
            *allow_tracked_hook,
            *allow_remote,
            hook_command,
            matches!(c, SetupsCmd::Update { .. }),
        ),
        SetupsCmd::List => {
            let env = env(cli)?;
            let recs = setup::read_records(&env)?;
            let unfinished = setup::unfinished(&env);
            if cli.json {
                let mut v: Vec<Value> = recs
                    .iter()
                    .map(|r| {
                        let mut r = r.clone();
                        r["problems"] = json!(setup::drift(&r));
                        r
                    })
                    .collect();
                for (id, started) in &unfinished {
                    v.push(json!({"id": id, "unfinished": true, "started": started}));
                }
                print_json(&Value::Array(v));
                return Ok(());
            }
            if recs.is_empty() && unfinished.is_empty() {
                println!("no setups installed");
            }
            for r in &recs {
                println!(
                    "{}  v{}  {}  ({} artifacts)",
                    r["id"].as_str().unwrap_or(""),
                    r["version"].as_str().unwrap_or(""),
                    r["project"].as_str().unwrap_or("-"),
                    r["artifacts"].as_array().map(|a| a.len()).unwrap_or(0)
                );
                for p in setup::drift(r) {
                    println!("  drift: {p}");
                }
            }
            for (id, started) in &unfinished {
                println!("{id}  UNFINISHED install (started {started}): `kanban-kit setups install FILE` finishes it, `kanban-kit setups remove {id}` takes back what it wrote");
            }
            Ok(())
        }
        SetupsCmd::Show { id } => {
            let env = env(cli)?;
            let recs = setup::read_records(&env)?;
            let r = recs.iter().find(|r| r["id"] == id.as_str()).cloned().ok_or_else(|| {
                KitError::User(format!(
                    "no setup named {id:?} is recorded in {}: `kanban-kit setups list` shows the installed ones",
                    env.manifest().display()
                ))
            })?;
            let problems = setup::drift(&r);
            if cli.json {
                let mut v = r.clone();
                v["problems"] = json!(problems);
                v["state_dir"] = json!(jobs::state_root(&env).to_string_lossy());
                print_json(&v);
                return Ok(());
            }
            println!(
                "{} v{}  {}",
                id,
                r["version"].as_str().unwrap_or(""),
                r["description"].as_str().unwrap_or("")
            );
            println!("project: {}", r["project"].as_str().unwrap_or("-"));
            println!(
                "kit state (kept after remove): {}; backups: {}",
                jobs::state_root(&env).display(),
                env.backup_dir().display()
            );
            for a in r["artifacts"].as_array().cloned().unwrap_or_default() {
                let k = a["kind"].as_str().unwrap_or("");
                let what = match k {
                    "block" => format!(
                        "block {} in {}  sha256 {}",
                        a["block"].as_str().unwrap_or(""),
                        a["file"].as_str().unwrap_or(""),
                        a["sha"].as_str().unwrap_or("")
                    ),
                    "exclude" => format!(
                        "exclude line {} in {}",
                        a["line"].as_str().unwrap_or(""),
                        a["file"].as_str().unwrap_or("")
                    ),
                    "git-hook" => format!(
                        "git hook {} in {}  sha256 {}",
                        a["event"].as_str().unwrap_or(""),
                        a["file"].as_str().unwrap_or(""),
                        a["sha"].as_str().unwrap_or("")
                    ),
                    "job" => format!(
                        "job {} ({})  sha256 {}",
                        a["job"].as_str().unwrap_or(""),
                        a["file"].as_str().unwrap_or(""),
                        a["sha"].as_str().unwrap_or("")
                    ),
                    "file" => format!(
                        "file {}  sha256 {}",
                        a["file"].as_str().unwrap_or(""),
                        a["sha"].as_str().unwrap_or("")
                    ),
                    "schedule-record" => format!(
                        "scheduled task record {:?} (lives in the Claude Desktop app)",
                        a["name"].as_str().unwrap_or("")
                    ),
                    _ => k.to_string(),
                };
                println!("  {what}");
            }
            for p in problems {
                println!("  drift: {p}");
            }
            let lessons: Vec<Value> = kit_core::lesson::read_records(&env)
                .into_iter()
                .filter(|l| {
                    r["artifacts"]
                        .as_array()
                        .map(|a| a.iter().any(|x| x["job"] == l["job"]))
                        .unwrap_or(false)
                })
                .collect();
            for l in lessons {
                println!(
                    "  lesson {} in {} ({})",
                    l["block"].as_str().unwrap_or(""),
                    l["file"].as_str().unwrap_or(""),
                    l["applied_at"].as_str().unwrap_or("")
                );
            }
            Ok(())
        }
        SetupsCmd::Remove { id, yes, lessons } => {
            let eng = engine(cli)?;
            let rec = setup::read_records(&eng.env)?
                .into_iter()
                .find(|r| r["id"] == id.as_str());
            // lessons come from this setup's jobs, or carry the setup's id themselves
            let lesson_items: Vec<u64> = if *lessons {
                let job_ids: Vec<String> = rec
                    .as_ref()
                    .and_then(|r| r["artifacts"].as_array().cloned())
                    .unwrap_or_default()
                    .iter()
                    .filter(|a| a["kind"] == "job")
                    .filter_map(|a| a["job"].as_str().map(str::to_string))
                    .collect();
                kit_core::lesson::read_records(&eng.env)
                    .into_iter()
                    .filter(|l| {
                        l["setup"] == id.as_str()
                            || l["job"]
                                .as_str()
                                .is_some_and(|j| job_ids.iter().any(|x| x == j))
                    })
                    .filter_map(|l| l["item"].as_u64())
                    .collect()
            } else {
                Vec::new()
            };
            let mut ops: Vec<Op> = Vec::new();
            if rec.is_some() {
                ops.push(Op::SetupRemove(SetupRemove { id: id.clone() }));
            } else if lesson_items.is_empty() {
                // the same error as before: nothing by that name
                ops.push(Op::SetupRemove(SetupRemove { id: id.clone() }));
            }
            for item in &lesson_items {
                ops.push(Op::LessonRemove(kit_core::lesson::LessonRemove {
                    item: *item,
                }));
            }
            confirm_and_run(cli, &eng, &ops, "setup-remove", id, "", *yes)?;
            if !cli.dry_run {
                let still = kit_core::lesson::read_records(&eng.env);
                for item in lesson_items
                    .into_iter()
                    .filter(|n| !still.iter().any(|l| l["item"] == *n))
                {
                    let _ = inbox::update(&eng.env, item, |i| {
                        if i.status == "applied" {
                            i.status = "removed".into();
                            i.note = "taken out of its file with its setup".into();
                        }
                        Ok(())
                    });
                }
            }
            Ok(())
        }
        SetupsCmd::Purge { yes } => {
            let env = env(cli)?;
            if !setup::read_records(&env)?.is_empty()
                || !kit_core::lesson::read_records(&env).is_empty()
            {
                return Err(KitError::User("a setup or an approved lesson is still installed: remove them first (`setups list`, `setups remove ID --lessons`)".into()));
            }
            let dirs = [
                jobs::jobs_dir(&env),
                jobs::state_root(&env).join("state"),
                setup::journal_dir(&env),
            ];
            let files = [
                jobs::runs_path(&env),
                inbox::path(&env),
                jobs::state_root(&env).join("inbox.lock"),
            ];
            if cli.dry_run || !*yes {
                for d in &dirs {
                    say(cli, &format!("would delete folder {}", d.display()));
                }
                for f in &files {
                    say(cli, &format!("would delete {}", f.display()));
                }
                if !cli.dry_run {
                    return Err(KitError::User(
                        "this deletes files: add --yes to go ahead".into(),
                    ));
                }
                say(cli, "(dry run: nothing was deleted)");
                return Ok(());
            }
            for d in &dirs {
                let _ = std::fs::remove_dir_all(d);
            }
            for f in &files {
                let _ = std::fs::remove_file(f);
            }
            say(cli, &format!("deleted kanban-kit's job, history and inbox files; backups in {} are kept (delete them by hand if you want)", env.backup_dir().display()));
            Ok(())
        }
    }
}

/// Installs a setup from a file, or updates an installed one when `replace` is set.
fn install_file(
    cli: &Cli,
    file: &std::path::Path,
    yes: bool,
    allow_tracked_hook: bool,
    allow_remote: bool,
    hook_command: &Option<PathBuf>,
    replace: bool,
) -> R {
    let text = setup::read_setup_text_for(&file.to_string_lossy(), cli.harness())?;
    let mut def = SetupDef::parse(&text)?;
    if allow_remote {
        for a in &mut def.artifacts {
            if let setup::Artifact::Job { job } = a {
                job.allow_remote = true;
            }
        }
    }
    let eng = engine(cli)?;
    let needs_binary = def
        .artifacts
        .iter()
        .any(|a| matches!(a, setup::Artifact::GitHook { .. }));
    let binary = if needs_binary {
        hook_binary(hook_command)?
    } else {
        PathBuf::new()
    };
    let (id, version) = (def.id.clone(), def.version.clone());
    let op = Op::SetupInstall(SetupInstall {
        def,
        binary,
        allow_tracked_hook,
        replace,
    });
    confirm_and_run(
        cli,
        &eng,
        &[op],
        if replace {
            "setup-update"
        } else {
            "setup-install"
        },
        &id,
        &version,
        yes,
    )
}

// ---- jobs ---------------------------------------------------------------------

/// A job's trigger as text: by hand, on a git event, or when a session opens.
fn trigger_text(t: &Trigger) -> String {
    match t {
        Trigger::Manual => "by hand".into(),
        Trigger::Git { event, repo } => format!("git {event} in {}", repo.display()),
        Trigger::SessionStart => "when a session opens (once a day)".into(),
    }
}

/// The most recent run record of a job, or None if it never ran.
fn last_run(env: &Env, id: &str) -> Option<RunRecord> {
    jobrun::read_runs(env)
        .into_iter()
        .rev()
        .find(|r| r.job == id)
}

/// Say on stderr when the run history has lines that could not be read (they are skipped).
fn note_unreadable_history(env: &Env) {
    let n = jobrun::unreadable_lines(env);
    if n > 0 {
        eprintln!(
            "note: {n} line(s) of {} could not be read and are skipped (the file is left as it is; new runs are added after them)",
            jobs::runs_path(env).display()
        );
    }
}

/// A run's cost in US dollars, marked as an estimate when the model gave no cost.
fn cost_text(r: &RunRecord) -> String {
    if r.cost_estimated {
        format!(
            "${:.4} (estimate: the model program gave no cost)",
            r.cost_usd
        )
    } else {
        format!("${:.4}", r.cost_usd)
    }
}

/// Runs one `jobs` command: list, show, run, enable, disable, budget, history, rm, fire or tick.
pub fn run_jobs(cli: &Cli, c: &JobsCmd) -> R {
    let env = env(cli)?;
    match c {
        JobsCmd::List => {
            note_unreadable_history(&env);
            let (list, bad) = jobs::load_all(&env);
            let today = timeutil::day(timeutil::now_secs());
            let total = jobrun::day_cost(&env, &today);
            let unknown = jobrun::read_runs(&env)
                .iter()
                .any(|r| r.started.starts_with(&today) && r.cost_estimated);
            if cli.json {
                let v: Vec<Value> = list
                    .iter()
                    .map(|j| {
                        json!({"id": j.id, "kind": j.kind(), "enabled": j.enabled, "trigger": j.trigger,
                               "next_run": jobexec::next_run_text(&env, j), "setup": j.setup, "budget": j.budget,
                               "last_run": last_run(&env, &j.id), "spent_today_usd": total,
                               "today_includes_estimates": unknown})
                    })
                    .collect();
                print_json(&Value::Array(v));
                for b in bad {
                    eprintln!("unreadable job file: {b}");
                }
                return Ok(());
            }
            if list.is_empty() {
                println!("no jobs installed");
            }
            for j in &list {
                let last = last_run(&env, &j.id)
                    .map(|r| format!("{} {} {}", r.started, r.status, cost_text(&r)))
                    .unwrap_or_else(|| "never run".into());
                println!(
                    "{:<20} {:<13} {:<4} starts: {}  | next: {} | last: {}",
                    j.id,
                    format!("{:?}", j.kind()).to_lowercase(),
                    if j.enabled { "on" } else { "off" },
                    trigger_text(&j.trigger),
                    jobexec::next_run_text(&env, j),
                    last
                );
            }
            for b in bad {
                println!("unreadable job file: {b}");
            }
            println!(
                "today: ${:.4}{}",
                total,
                if unknown { " (includes estimates)" } else { "" }
            );
            Ok(())
        }
        JobsCmd::Show { id } => {
            let j = load_job(&env, id)?;
            let today = timeutil::day(timeutil::now_secs());
            if cli.json {
                let mut v = serde_json::to_value(&j).expect("json");
                v["kind"] = json!(j.kind());
                v["next_run"] = json!(jobexec::next_run_text(&env, &j));
                v["last_runs"] = json!(jobrun::read_runs(&env)
                    .into_iter()
                    .rev()
                    .filter(|r| r.job == *id)
                    .take(5)
                    .collect::<Vec<_>>());
                v["spent_today_usd"] = json!(jobrun::day_cost(&env, &today));
                v["state_dir"] = json!(jobs::state_root(&env).to_string_lossy());
                print_json(&v);
                return Ok(());
            }
            println!("{}  {}", j.id, j.description);
            println!("state: {}", if j.enabled { "on" } else { "off" });
            println!("starts: {}", trigger_text(&j.trigger));
            println!("next: {}", jobexec::next_run_text(&env, &j));
            println!("budget: ${:.4} per run, ${:.4} per day (the kit enforces both; `kanban-kit jobs budget {id}` changes them)", j.budget.per_run_usd, j.budget.per_day_usd);
            println!(
                "kit state (job file, history, inbox, lock): {}",
                jobs::state_root(&env).display()
            );
            match &j.work {
                Work::Docs(d) => {
                    println!("kind: deterministic (no model)");
                    println!("does: convert changed documents in {} with the command you approved, word for word:", d.repo.display());
                    println!("  {}", d.command);
                    println!(
                        "  output: {}/  folders: {:?}  extensions: {:?}  remote allowed: {}",
                        d.output_dir, d.folders, d.extensions, j.allow_remote
                    );
                }
                Work::Learner(l) => {
                    println!(
                        "kind: model (stage 1 {}, stage 2 {})",
                        l.stage1_model, l.stage2_model
                    );
                    println!("does: read finished sessions of this project, propose lessons into the inbox");
                    println!("  window: last {} days on the first run; a session is finished after {} h without change; at most {} proposals per run", l.window_days, l.finished_hours, l.max_proposals);
                    println!("  model calls have no tools, no MCP, no saved session; they cannot write anything");
                }
            }
            println!(
                "spent today (all jobs): ${:.4}{}",
                jobrun::day_cost(&env, &today),
                if jobrun::read_runs(&env)
                    .iter()
                    .any(|r| r.started.starts_with(&today) && r.cost_estimated)
                {
                    " (includes estimates)"
                } else {
                    ""
                }
            );
            if let Some((pid, since)) = jobexec::running(&env, id) {
                println!("running now: process {pid} since {since}");
            }
            for r in jobrun::read_runs(&env)
                .into_iter()
                .rev()
                .filter(|r| r.job == *id)
                .take(5)
            {
                println!(
                    "  {} {} {} {} {}",
                    r.started,
                    r.trigger,
                    r.status,
                    cost_text(&r),
                    r.message
                );
            }
            Ok(())
        }
        JobsCmd::Run {
            id,
            yes,
            since,
            all,
            trigger,
        } => run_job(cli, &env, id, *yes, since.clone(), *all, trigger),
        JobsCmd::Enable { id, yes } => toggle(cli, &env, id, true, *yes),
        JobsCmd::Disable { id, yes } => toggle(cli, &env, id, false, *yes),
        JobsCmd::Budget {
            id,
            per_run,
            per_day,
            yes,
        } => {
            let j = load_job(&env, id)?;
            if per_run.is_none() && per_day.is_none() {
                println!(
                    "{}: ${:.4} per run, ${:.4} per day",
                    id, j.budget.per_run_usd, j.budget.per_day_usd
                );
                return Ok(());
            }
            let eng = engine(cli)?;
            confirm_and_run(
                cli,
                &eng,
                &[Op::JobBudget(id.clone(), *per_run, *per_day)],
                "job-budget",
                id,
                "",
                *yes,
            )
        }
        JobsCmd::History { id, limit } => {
            note_unreadable_history(&env);
            let mut runs = jobrun::read_runs(&env);
            if let Some(i) = id {
                if !jobs::job_path(&env, i).exists() && !runs.iter().any(|r| r.job == *i) {
                    return Err(KitError::User(format!(
                        "no job named {i:?}: {}",
                        job_names(&env)
                    )));
                }
                runs.retain(|r| r.job == *i);
            }
            runs.reverse();
            runs.truncate(*limit);
            if cli.json {
                print_json(&json!(runs));
                return Ok(());
            }
            if runs.is_empty() {
                println!("no runs yet");
            }
            for r in &runs {
                println!(
                    "{}  {:<18} {:<6} {:<11} {}  {}",
                    r.started,
                    r.job,
                    r.trigger,
                    r.status,
                    cost_text(r),
                    r.message
                );
                for w in &r.warnings {
                    println!("    warning: {w}");
                }
            }
            Ok(())
        }
        JobsCmd::Rm { id, yes } => {
            let j = load_job(&env, id)?;
            let eng = engine(cli)?;
            // a job that came from a setup goes with the setup pieces that exist for it alone
            let ops = match &j.setup {
                Some(sid)
                    if setup::read_records(&env)?.iter().any(|r| {
                        r["id"] == sid.as_str()
                            && r["artifacts"]
                                .as_array()
                                .map(|a| a.iter().filter(|x| x["kind"] == "job").count() == 1)
                                .unwrap_or(false)
                    }) =>
                {
                    vec![Op::SetupRemove(SetupRemove { id: sid.clone() })]
                }
                Some(sid) => {
                    say(cli, &format!("note: setup {sid} holds other jobs too, so only the job file of {id} goes; `kanban-kit setups remove {sid}` removes the rest"));
                    vec![Op::JobRemove(id.clone())]
                }
                None => vec![Op::JobRemove(id.clone())],
            };
            confirm_and_run(cli, &eng, &ops, "job-remove", id, "", *yes)?;
            if !cli.dry_run {
                say(cli, &format!("the run history of {id} stays in {}; `kanban-kit setups purge` deletes it when nothing is installed", jobs::runs_path(&env).display()));
            }
            Ok(())
        }
        JobsCmd::Fire { event, repo } => {
            // never fail, never wait: a git hook calls this
            let repo = repo.canonicalize().unwrap_or_else(|_| repo.clone());
            let (list, _) = jobs::load_all(&env);
            for j in list {
                if let Trigger::Git { event: e, repo: r } = &j.trigger {
                    let r = r.canonicalize().unwrap_or_else(|_| r.clone());
                    if e == event && r == repo && j.enabled {
                        if let Work::Docs(d) = &j.work {
                            kit_core::docsjob::note_baseline(&env, &j, d);
                        }
                        spawn_detached(&["jobs", "run", &j.id, "--trigger", "git", "--yes"]);
                    }
                }
            }
            Ok(())
        }
        JobsCmd::Tick { quiet } => {
            let quiet = *quiet;
            let now = timeutil::now_secs();
            let today = timeutil::day(now);
            let (list, _) = jobs::load_all(&env);
            let runs = jobrun::read_runs(&env);
            for j in list {
                if !j.enabled || j.trigger != Trigger::SessionStart {
                    continue;
                }
                if matches!(j.work, Work::Learner(_)) && !jobexec::had_manual_run(&env, &j.id) {
                    if !quiet {
                        println!(
                            "{}: first run must be started by hand: kanban-kit jobs run {}",
                            j.id, j.id
                        );
                    }
                    continue;
                }
                if let Some(r) = runs
                    .iter()
                    .find(|r| r.job == j.id && r.trigger == "tick" && r.started.starts_with(&today))
                {
                    if !quiet {
                        println!("{}: already ran today (at {})", j.id, r.started);
                    }
                    continue;
                }
                spawn_detached(&["jobs", "run", &j.id, "--trigger", "tick", "--yes"]);
            }
            // what a session sees at its start: how many proposals wait for an answer
            let waiting = inbox::pending_count(&env);
            if waiting > 0 {
                println!(
                    "kanban-kit: {waiting} proposal(s) wait in the inbox (`kanban-kit inbox list`, or the Inbox tab of `kanban-kit tui`)"
                );
            }
            Ok(())
        }
    }
}

/// Turns a job on or off, asking first unless `yes`; does nothing if it is already that way.
fn toggle(cli: &Cli, env: &Env, id: &str, on: bool, yes: bool) -> R {
    let j = load_job(env, id)?;
    if j.enabled == on {
        say(
            cli,
            &format!(
                "{id} is already {}",
                if on { "enabled" } else { "disabled" }
            ),
        );
        return Ok(());
    }
    let eng = engine(cli)?;
    confirm_and_run(
        cli,
        &eng,
        &[Op::JobEnable(id.to_string(), on)],
        if on { "job-enable" } else { "job-disable" },
        id,
        "",
        yes,
    )
}

/// Start `kanban-kit <args>` in the background, detached from this process.
pub fn spawn_detached(args: &[&str]) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let mut c = std::process::Command::new(exe);
    c.args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        c.process_group(0);
    }
    let _ = c.spawn();
}

/// Runs a job; a learner job started by hand first shows its cost estimate and asks unless `yes`.
fn run_job(
    cli: &Cli,
    env: &Env,
    id: &str,
    yes: bool,
    since: Option<String>,
    all: bool,
    trigger: &str,
) -> R {
    let spec: JobSpec = load_job(env, id)?;
    if !matches!(trigger, "manual" | "git" | "tick") {
        return Err(KitError::User(format!(
            "--trigger {trigger:?}: expected manual, git or tick"
        )));
    }
    let now = timeutil::now_secs();
    if let Work::Learner(l) = &spec.work {
        if trigger == "manual" {
            let est = learner::preview(env, &spec, l, now)?;
            say(
                cli,
                &format!(
                    "{}: would read {} finished session(s) in {} call(s) (about {} characters); rough price ${:.4} (a guess: the real cost is measured and logged); caps: ${:.4} per run, ${:.4} per day",
                    id, est.sessions, est.calls, est.input_chars, est.cost_usd, spec.budget.per_run_usd, spec.budget.per_day_usd
                ),
            );
            if est.cost_usd > spec.budget.per_run_usd {
                say(cli, "the estimate is above the per-run cap: the run will stop at the cap and pick up the rest next time");
            }
            if !yes {
                if !std::io::stdin().is_terminal() {
                    return Err(KitError::User(
                        "this reads your sessions and calls a model: add --yes to run it".into(),
                    ));
                }
                eprint!("run it now? [y/N] ");
                let mut line = String::new();
                let _ = std::io::stdin().read_line(&mut line);
                if !matches!(line.trim().to_lowercase().as_str(), "y" | "yes") {
                    say(cli, "not run");
                    return Ok(());
                }
            }
        }
    }
    let mut o = RunOpts::manual_for(cli.harness());
    o.trigger = trigger.to_string();
    o.since = since;
    o.all = all;
    match jobexec::execute(env, id, &o)? {
        Outcome::Off => {
            if trigger != "git" {
                say(cli, &format!("{id} is off: nothing was done"));
            }
            Ok(())
        }
        Outcome::Queued(r) => {
            say(cli, &format!("{id}: {}", r.message));
            Ok(())
        }
        Outcome::Ran(r) => {
            if cli.json {
                print_json(&serde_json::to_value(&*r).expect("json"));
            } else {
                println!(
                    "{}: {} ({}) cost {}",
                    r.job,
                    r.status,
                    r.message,
                    cost_text(&r)
                );
                for w in &r.warnings {
                    println!("warning: {w}");
                }
            }
            // a failed manual run tells scripts so; a run started by a hook never does
            if r.status == "failed" && trigger == "manual" {
                return Err(KitError::Io(format!("the run failed: {}", r.message)));
            }
            Ok(())
        }
    }
}

// ---- inbox --------------------------------------------------------------------

/// Where an inbox item would be written, or why that place is not available.
fn destination(env: &Env, it: &inbox::Item) -> String {
    match Category::parse(&it.category).and_then(|c| router::route_area(env, c, it.area.as_deref()))
    {
        Ok(r) => r.label(),
        Err(e) => format!("not available: {e}"),
    }
}

/// Prints one inbox item: header, destination, area, block, text, why, evidence, note.
fn print_item(env: &Env, it: &inbox::Item) {
    println!(
        "#{} [{}] {} {}  (job {})",
        it.id, it.status, it.kind, it.category, it.job
    );
    println!("destination: {}", destination(env, it));
    if let Some(a) = &it.area {
        println!("area: {a}");
    }
    if let Some(b) = &it.block {
        println!("acts on block: {b}");
        if let Some(old) = kit_core::lesson::owned_block_text(env, b) {
            println!("old text of that block:");
            for l in old.lines() {
                println!("  {l}");
            }
        }
    }
    println!("text:");
    for l in it.text.lines() {
        println!("  {l}");
    }
    if !it.why.is_empty() {
        println!("why: {}", it.why);
    }
    println!("what you said:");
    for e in &it.evidence {
        println!("  session {}, turn {}: {:?}", e.session, e.turn, e.quote);
    }
    println!(
        "proposed {}{}",
        it.created,
        it.decided
            .as_ref()
            .map(|d| format!(", decided {d}"))
            .unwrap_or_default()
    );
    if !it.note.is_empty() {
        println!("note: {}", it.note);
    }
}

/// Runs one `inbox` command: list, show, apply, edit, reject, done or forget.
pub fn run_inbox(cli: &Cli, c: &InboxCmd) -> R {
    let env = env(cli)?;
    match c {
        InboxCmd::List { all } => {
            let mut items = inbox::list(&env)?;
            if !all {
                items.retain(|i| i.status == "pending");
            }
            if cli.json {
                print_json(&json!(items));
                return Ok(());
            }
            if items.is_empty() {
                println!("inbox is empty");
            }
            for it in &items {
                let first = it.headline();
                println!(
                    "#{:<3} {:<8} {:<7} {:<16} {}",
                    it.id, it.status, it.kind, it.category, first
                );
            }
            Ok(())
        }
        InboxCmd::Show { id } => {
            let it = inbox::get(&env, *id)?;
            if cli.json {
                let mut v = serde_json::to_value(&it).expect("json");
                v["destination"] = json!(destination(&env, &it));
                if let Some(b) = &it.block {
                    v["old_text"] = json!(kit_core::lesson::owned_block_text(&env, b));
                }
                print_json(&v);
            } else {
                print_item(&env, &it);
            }
            Ok(())
        }
        InboxCmd::Apply { id, yes } => {
            let eng = engine(cli)?;
            let it = inbox::get(&eng.env, *id)?;
            let op = Op::LessonApply(kit_core::lesson::LessonApply {
                item: it.clone(),
                at: None,
            });
            match confirm_and_run(cli, &eng, &[op], "inbox-apply", &id.to_string(), "", *yes) {
                Ok(()) => {
                    if !cli.dry_run && it.status == "pending" {
                        inbox::update(&eng.env, *id, |i| {
                            if i.status == "pending" {
                                i.status = "applied".into();
                                i.decided = Some(timeutil::iso(timeutil::now_secs()));
                                i.applied_block = if i.kind == "add" {
                                    Some(kit_core::lesson::block_id(i.id))
                                } else {
                                    i.block.clone()
                                };
                            }
                            Ok(())
                        })?;
                    }
                    Ok(())
                }
                Err(e) => {
                    let pending = inbox::get(&eng.env, *id)
                        .map(|i| i.status == "pending")
                        .unwrap_or(false);
                    if e.to_string().contains("is outdated") && !cli.dry_run && pending {
                        let msg = e.to_string();
                        let _ = inbox::update(&eng.env, *id, |i| {
                            i.status = "outdated".into();
                            i.decided = Some(timeutil::iso(timeutil::now_secs()));
                            i.note = msg.clone();
                            Ok(())
                        });
                    }
                    Err(e)
                }
            }
        }
        InboxCmd::Edit { id, text } => {
            let it = inbox::get(&env, *id)?;
            let new = match text {
                Some(t) => t.clone(),
                None => edit_in_editor(&it.text)?,
            };
            if new.trim().is_empty() {
                return Err(KitError::User(
                    "empty text: the proposal was not changed".into(),
                ));
            }
            let it = inbox::set_text(&env, *id, &new)?;
            say(cli, &format!("proposal {} updated", it.id));
            Ok(())
        }
        InboxCmd::Reject { id, reason } => {
            let it = inbox::get(&env, *id)?;
            match it.status.as_str() {
                "rejected" => {
                    say(cli, &format!("proposal {id} is already rejected"));
                    return Ok(());
                }
                "applied" => {
                    return Err(KitError::User(format!(
                        "proposal {id} is applied, so it is in your file: `kanban-kit inbox forget {id}` takes it out"
                    )))
                }
                _ => {}
            }
            let it = inbox::reject(&env, *id, reason)?;
            say(
                cli,
                &format!(
                    "proposal {} rejected; the next run will not propose it again",
                    it.id
                ),
            );
            Ok(())
        }
        InboxCmd::Done { id } => {
            inbox::update(&env, *id, |i| {
                if i.status != "pending" {
                    return Err(KitError::User(format!("proposal {} is {}", i.id, i.status)));
                }
                i.status = "done".into();
                i.decided = Some(timeutil::iso(timeutil::now_secs()));
                i.note = "done by hand".into();
                Ok(())
            })?;
            say(cli, &format!("proposal {id} marked done"));
            Ok(())
        }
        InboxCmd::Forget { id, yes } => {
            let eng = engine(cli)?;
            confirm_and_run(
                cli,
                &eng,
                &[Op::LessonRemove(kit_core::lesson::LessonRemove {
                    item: *id,
                })],
                "inbox-forget",
                &id.to_string(),
                "",
                *yes,
            )?;
            if !cli.dry_run {
                inbox::update(&eng.env, *id, |i| {
                    i.status = "removed".into();
                    i.note = "taken out of its file by you".into();
                    Ok(())
                })?;
            }
            Ok(())
        }
    }
}

/// Edit a text in `$VISUAL` or `$EDITOR` on a temporary file outside any project.
pub fn edit_in_editor(text: &str) -> Result<String, KitError> {
    let editor = std::env::var("VISUAL")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var("EDITOR").ok().filter(|s| !s.is_empty()))
        .ok_or_else(|| {
            KitError::User("set $EDITOR (or $VISUAL) to edit in an editor, or pass --text".into())
        })?;
    let dir = std::env::temp_dir().join(format!("kanban-kit-edit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| KitError::io(&dir, e))?;
    let file = dir.join("proposal.txt");
    std::fs::write(&file, text).map_err(|e| KitError::io(&file, e))?;
    // a path with a space works when it names an existing file; otherwise split like a shell
    let words = if std::path::Path::new(&editor).is_file() {
        vec![editor.clone()]
    } else {
        kit_core::docsjob::split_command(&editor)?
    };
    let status = std::process::Command::new(&words[0])
        .args(&words[1..])
        .arg(&file)
        .status();
    let out = std::fs::read_to_string(&file).map_err(|e| KitError::io(&file, e));
    let _ = std::fs::remove_dir_all(&dir);
    let status =
        status.map_err(|e| KitError::Io(format!("could not start the editor {editor:?}: {e}")))?;
    if !status.success() {
        return Err(KitError::Io(format!(
            "the editor exited with {status}: the text was not changed"
        )));
    }
    out
}
