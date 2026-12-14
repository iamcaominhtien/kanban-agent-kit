//! `kanban-kit setups`, `jobs` and `inbox`: the commands of the automation part (setups, jobs,
//! the inbox of proposals). The TUI offers the same things (tabs Jobs and Inbox, setups in the
//! Bundles tab) through the same functions of `kit-core`.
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
use kit_core::{timeutil, Env, KitError};
use serde_json::{json, Value};
use std::path::PathBuf;

type R = Result<(), KitError>;

#[derive(Subcommand)]
pub enum SetupsCmd {
    /// Install a setup from a JSON file: marked text blocks, exclude lines, git hooks, jobs
    Install {
        file: PathBuf,
        /// Allow appending to a git hook in a folder the team tracks (`.githooks`, `.husky`)
        #[arg(long)]
        allow_tracked_hook: bool,
        /// The kanban-kit binary the hook lines run (default: the one on PATH)
        #[arg(long, value_name = "PATH")]
        hook_command: Option<PathBuf>,
    },
    /// Install a newer version of a setup that is already installed
    Update {
        file: PathBuf,
        #[arg(long)]
        allow_tracked_hook: bool,
        #[arg(long, value_name = "PATH")]
        hook_command: Option<PathBuf>,
    },
    /// List the installed setups
    List,
    /// Show what one setup put where
    Show { id: String },
    /// Remove a setup (text you changed is kept). Approved lessons stay unless --lessons
    Remove {
        id: String,
        /// Also take out the lessons you approved from this setup's inbox
        #[arg(long)]
        lessons: bool,
    },
    /// Delete kanban-kit's own state: job files, run history, inbox, backups. Refused while a setup or lesson is installed
    Purge {
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Subcommand)]
pub enum JobsCmd {
    /// List the jobs with their state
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
    Enable { id: String },
    /// Turn a job off
    Disable { id: String },
    /// What happened in earlier runs
    History {
        id: Option<String>,
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Delete a job file (the setup that made it keeps its record)
    Rm { id: String },
    /// Run the jobs bound to a git event in the background (what the git hook calls; always exits 0)
    #[command(hide = true)]
    Fire {
        #[arg(long)]
        event: String,
        #[arg(long)]
        repo: PathBuf,
    },
    /// Start the jobs that are due when a session opens, in the background (always exits 0)
    Tick,
}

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
    Apply { id: u64 },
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
    Forget { id: u64 },
}

fn env() -> Result<Env, KitError> {
    Env::detect()
}

fn print_json(v: &Value) {
    println!("{}", serde_json::to_string_pretty(v).expect("json"));
}

fn hook_binary(given: &Option<PathBuf>) -> Result<PathBuf, KitError> {
    crate::cli::resolve_hook_binary(given)
}

// ---- setups -------------------------------------------------------------------

pub fn run_setups(cli: &Cli, c: &SetupsCmd) -> R {
    match c {
        SetupsCmd::Install {
            file,
            allow_tracked_hook,
            hook_command,
        } => install_file(cli, file, *allow_tracked_hook, hook_command, false),
        SetupsCmd::Update {
            file,
            allow_tracked_hook,
            hook_command,
        } => install_file(cli, file, *allow_tracked_hook, hook_command, true),
        SetupsCmd::List => {
            let env = env()?;
            let recs = setup::read_records(&env)?;
            if cli.json {
                print_json(&json!({"setups": recs}));
                return Ok(());
            }
            if recs.is_empty() {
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
            }
            for (id, f) in setup::unrecorded(&env) {
                println!("unfinished: {id} left marked text in {} (no record): `kanban-kit setups remove {id}` cleans it, or install it again to finish", f.display());
            }
            Ok(())
        }
        SetupsCmd::Show { id } => {
            let env = env()?;
            let recs = setup::read_records(&env)?;
            let r = recs
                .iter()
                .find(|r| r["id"] == id.as_str())
                .ok_or_else(|| {
                    KitError::User(format!(
                        "no setup named {id:?}: `kanban-kit setups list` shows the installed ones"
                    ))
                })?;
            if cli.json {
                print_json(r);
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
                "kit state (kept after remove): {}",
                jobs::state_root(&env).display()
            );
            for a in r["artifacts"].as_array().cloned().unwrap_or_default() {
                let k = a["kind"].as_str().unwrap_or("");
                let what = match k {
                    "block" => format!(
                        "block {} in {}",
                        a["block"].as_str().unwrap_or(""),
                        a["file"].as_str().unwrap_or("")
                    ),
                    "exclude" => format!(
                        "exclude line {} in {}",
                        a["line"].as_str().unwrap_or(""),
                        a["file"].as_str().unwrap_or("")
                    ),
                    "git-hook" => format!(
                        "git hook {} in {}",
                        a["event"].as_str().unwrap_or(""),
                        a["file"].as_str().unwrap_or("")
                    ),
                    "job" => format!(
                        "job {} ({})",
                        a["job"].as_str().unwrap_or(""),
                        a["file"].as_str().unwrap_or("")
                    ),
                    "schedule-record" => format!(
                        "scheduled task record {:?} (lives in the Claude Desktop app)",
                        a["name"].as_str().unwrap_or("")
                    ),
                    _ => k.to_string(),
                };
                println!("  {what}");
            }
            Ok(())
        }
        SetupsCmd::Remove { id, lessons } => {
            let eng = engine(cli)?;
            let recorded = setup::read_records(&eng.env)?
                .iter()
                .any(|r| r["id"] == id.as_str());
            let mut ops: Vec<Op> = Vec::new();
            if recorded {
                ops.push(Op::SetupRemove(SetupRemove { id: id.clone() }));
            } else if setup::unrecorded(&eng.env).iter().any(|(i, _)| i == id) {
                ops.push(Op::SetupClean(id.clone()));
            } else {
                return Err(KitError::User(format!(
                    "no setup named {id:?}: `kanban-kit setups list` shows the installed ones"
                )));
            }
            if *lessons {
                for it in inbox::list(&eng.env)?
                    .into_iter()
                    .filter(|i| i.job == *id && i.status == "applied")
                {
                    ops.push(Op::LessonRemove(kit_core::lesson::LessonRemove {
                        item: it.id,
                    }));
                }
            }
            run_ops(cli, &eng, &ops, "setup-remove", id, "")?;
            if !cli.dry_run && !cli.json {
                let n = inbox::list(&eng.env)?
                    .iter()
                    .filter(|i| i.job == *id && i.status == "applied")
                    .count();
                if n > 0 && !*lessons {
                    println!("{n} approved lesson(s) stay in your files; `kanban-kit setups remove {id} --lessons` or `kanban-kit inbox forget N` takes them out");
                }
            }
            Ok(())
        }
        SetupsCmd::Purge { yes } => {
            let env = env()?;
            if !setup::read_records(&env)?.is_empty()
                || !kit_core::lesson::read_records(&env).is_empty()
            {
                return Err(KitError::User("a setup or an approved lesson is still installed: remove them first (`setups list`, `setups remove ID --lessons`)".into()));
            }
            let dirs = [jobs::jobs_dir(&env), jobs::state_root(&env).join("state")];
            let files = [
                jobs::runs_path(&env),
                inbox::path(&env),
                jobs::state_root(&env).join("inbox.lock"),
            ];
            if cli.dry_run || !*yes {
                for d in &dirs {
                    println!("would delete folder {}", d.display());
                }
                for f in &files {
                    println!("would delete {}", f.display());
                }
                println!(
                    "{}",
                    if cli.dry_run {
                        "(dry run: nothing was deleted)"
                    } else {
                        "add --yes to delete them"
                    }
                );
                return Ok(());
            }
            for d in &dirs {
                let _ = std::fs::remove_dir_all(d);
            }
            for f in &files {
                let _ = std::fs::remove_file(f);
            }
            println!("deleted kanban-kit's job, history and inbox files; backups in {} are kept (delete them by hand if you want)", env.backup_dir().display());
            Ok(())
        }
    }
}

fn install_file(
    cli: &Cli,
    file: &PathBuf,
    allow_tracked_hook: bool,
    hook_command: &Option<PathBuf>,
    replace: bool,
) -> R {
    let text = std::fs::read_to_string(file).map_err(|e| KitError::io(file, e))?;
    let def = SetupDef::parse(&text)?;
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
    run_ops(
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
    )
}

// ---- jobs ---------------------------------------------------------------------

fn trigger_text(t: &Trigger) -> String {
    match t {
        Trigger::Manual => "manual".into(),
        Trigger::Git { event, repo } => format!("git {event} in {}", repo.display()),
        Trigger::SessionStart => "when a session opens (once a day)".into(),
    }
}

fn last_run(env: &Env, id: &str) -> Option<RunRecord> {
    jobrun::read_runs(env)
        .into_iter()
        .rev()
        .find(|r| r.job == id)
}

pub fn run_jobs(cli: &Cli, c: &JobsCmd) -> R {
    let env = env()?;
    match c {
        JobsCmd::List => {
            let (list, bad) = jobs::load_all(&env);
            let today = timeutil::day(timeutil::now_secs());
            if cli.json {
                print_json(&json!({
                    "jobs": list.iter().map(|j| {
                        let last = last_run(&env, &j.id);
                        json!({"id": j.id, "kind": j.kind(), "enabled": j.enabled, "trigger": j.trigger,
                               "setup": j.setup, "budget": j.budget, "last_run": last})
                    }).collect::<Vec<_>>(),
                    "unreadable": bad,
                    "spent_today_usd": jobrun::day_cost(&env, &today),
                }));
                return Ok(());
            }
            if list.is_empty() {
                println!("no jobs installed");
            }
            for j in &list {
                let last = last_run(&env, &j.id)
                    .map(|r| format!("{} {} ${:.4}", r.started, r.status, r.cost_usd))
                    .unwrap_or_else(|| "never run".into());
                println!(
                    "{:<20} {:<13} {:<4} {}  | last: {}",
                    j.id,
                    format!("{:?}", j.kind()).to_lowercase(),
                    if j.enabled { "on" } else { "off" },
                    trigger_text(&j.trigger),
                    last
                );
            }
            for b in bad {
                println!("unreadable job file: {b}");
            }
            println!("spent today: ${:.4}", jobrun::day_cost(&env, &today));
            Ok(())
        }
        JobsCmd::Show { id } => {
            let j = jobs::load(&env, id)?;
            if cli.json {
                let mut v = serde_json::to_value(&j).expect("json");
                v["last_runs"] = json!(jobrun::read_runs(&env)
                    .into_iter()
                    .rev()
                    .filter(|r| r.job == *id)
                    .take(5)
                    .collect::<Vec<_>>());
                v["spent_today_usd"] =
                    json!(jobrun::day_cost(&env, &timeutil::day(timeutil::now_secs())));
                print_json(&v);
                return Ok(());
            }
            println!("{}  {}", j.id, j.description);
            println!("state: {}", if j.enabled { "on" } else { "off" });
            println!("starts: {}", trigger_text(&j.trigger));
            println!(
                "budget: ${:.4} per run, ${:.4} per day (the kit enforces both)",
                j.budget.per_run_usd, j.budget.per_day_usd
            );
            match &j.work {
                Work::Docs(d) => {
                    println!(
                        "does: convert changed documents in {} with the approved command:",
                        d.repo.display()
                    );
                    println!("  {}", d.command);
                    println!(
                        "  output: {}/  (folders: {:?}, extensions: {:?})",
                        d.output_dir, d.folders, d.extensions
                    );
                }
                Work::Learner(l) => {
                    println!("does: read finished sessions of this project (model {} per session, {} to merge), propose lessons into the inbox", l.stage1_model, l.stage2_model);
                    println!("  window: last {} days on the first run; a session is finished after {} h without change; at most {} proposals per run", l.window_days, l.finished_hours, l.max_proposals);
                    println!("  model calls have no tools, no MCP, no saved session; they cannot write anything");
                }
            }
            println!(
                "spent today (all jobs): ${:.4}",
                jobrun::day_cost(&env, &timeutil::day(timeutil::now_secs()))
            );
            for r in jobrun::read_runs(&env)
                .into_iter()
                .rev()
                .filter(|r| r.job == *id)
                .take(5)
            {
                println!(
                    "  {} {} {} ${:.4} {}",
                    r.started, r.trigger, r.status, r.cost_usd, r.message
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
        JobsCmd::Enable { id } => toggle(cli, id, true),
        JobsCmd::Disable { id } => toggle(cli, id, false),
        JobsCmd::History { id, limit } => {
            let mut runs = jobrun::read_runs(&env);
            if let Some(i) = id {
                runs.retain(|r| r.job == *i);
            }
            runs.reverse();
            runs.truncate(*limit);
            if cli.json {
                print_json(&json!({"runs": runs}));
                return Ok(());
            }
            if runs.is_empty() {
                println!("no runs yet");
            }
            for r in &runs {
                println!(
                    "{}  {:<18} {:<6} {:<8} ${:.4}  {}",
                    r.started, r.job, r.trigger, r.status, r.cost_usd, r.message
                );
                for w in &r.warnings {
                    println!("    warning: {w}");
                }
            }
            Ok(())
        }
        JobsCmd::Rm { id } => {
            let eng = engine(cli)?;
            run_ops(
                cli,
                &eng,
                &[Op::JobRemove(id.clone())],
                "job-remove",
                id,
                "",
            )
        }
        JobsCmd::Fire { event, repo } => {
            // never fail, never wait: a git hook calls this
            let repo = repo.canonicalize().unwrap_or_else(|_| repo.clone());
            let (list, _) = jobs::load_all(&env);
            for j in list {
                if let Trigger::Git { event: e, repo: r } = &j.trigger {
                    let r = r.canonicalize().unwrap_or_else(|_| r.clone());
                    if e == event && r == repo && j.enabled {
                        spawn_detached(&["jobs", "run", &j.id, "--trigger", "git", "--yes"]);
                    }
                }
            }
            Ok(())
        }
        JobsCmd::Tick => {
            let now = timeutil::now_secs();
            let today = timeutil::day(now);
            let (list, _) = jobs::load_all(&env);
            let runs = jobrun::read_runs(&env);
            for j in list {
                if j.enabled
                    && j.trigger == Trigger::SessionStart
                    && !runs.iter().any(|r| {
                        r.job == j.id && r.trigger == "tick" && r.started.starts_with(&today)
                    })
                {
                    spawn_detached(&["jobs", "run", &j.id, "--trigger", "tick", "--yes"]);
                }
            }
            Ok(())
        }
    }
}

fn toggle(cli: &Cli, id: &str, on: bool) -> R {
    let eng = engine(cli)?;
    run_ops(
        cli,
        &eng,
        &[Op::JobEnable(id.to_string(), on)],
        if on { "job-enable" } else { "job-disable" },
        id,
        "",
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

fn run_job(
    cli: &Cli,
    env: &Env,
    id: &str,
    yes: bool,
    since: Option<String>,
    all: bool,
    trigger: &str,
) -> R {
    let spec: JobSpec = jobs::load(env, id)?;
    if !matches!(trigger, "manual" | "git" | "tick") {
        return Err(KitError::User(format!(
            "--trigger {trigger:?}: expected manual, git or tick"
        )));
    }
    let now = timeutil::now_secs();
    if let Work::Learner(l) = &spec.work {
        if trigger == "manual" {
            let est = learner::preview(env, &spec, l, now)?;
            println!(
                "{}: would read {} finished session(s) in {} call(s) (about {} characters); rough price ${:.4} (a guess: the real cost is measured and logged); caps: ${:.4} per run, ${:.4} per day",
                id, est.sessions, est.calls, est.input_chars, est.cost_usd, spec.budget.per_run_usd, spec.budget.per_day_usd
            );
            if est.cost_usd > spec.budget.per_run_usd {
                println!("the estimate is above the per-run cap: the run will stop at the cap and pick up the rest next time");
            }
            if !yes {
                use std::io::IsTerminal;
                if !std::io::stdin().is_terminal() {
                    return Err(KitError::User(
                        "a first run needs your go-ahead: add --yes to run it".into(),
                    ));
                }
                eprint!("run it now? [y/N] ");
                let mut line = String::new();
                let _ = std::io::stdin().read_line(&mut line);
                if !matches!(line.trim().to_lowercase().as_str(), "y" | "yes") {
                    println!("not run");
                    return Ok(());
                }
            }
        }
    }
    let mut o = RunOpts::manual();
    o.trigger = trigger.to_string();
    o.since = since;
    o.all = all;
    match jobexec::execute(env, id, &o)? {
        Outcome::Off => {
            if !cli.json && trigger != "git" {
                println!("{id} is off: nothing was done");
            }
            Ok(())
        }
        Outcome::Queued => {
            if !cli.json {
                println!("{id} is already running: this trigger was queued for it");
            }
            Ok(())
        }
        Outcome::Ran(r) => {
            if cli.json {
                print_json(&serde_json::to_value(&*r).expect("json"));
            } else {
                println!(
                    "{}: {} ({}) cost ${:.4}",
                    r.job, r.status, r.message, r.cost_usd
                );
                for w in &r.warnings {
                    println!("warning: {w}");
                }
            }
            // a failed manual run is an I/O-type failure for scripts; a hook-started run never is
            if r.status == "failed" && trigger == "manual" {
                return Err(KitError::Io(format!("the run failed: {}", r.message)));
            }
            Ok(())
        }
    }
}

// ---- inbox --------------------------------------------------------------------

fn destination(env: &Env, it: &inbox::Item) -> String {
    match Category::parse(&it.category).and_then(|c| router::route(env, c)) {
        Ok(r) => r.label(),
        Err(e) => format!("not available: {e}"),
    }
}

fn print_item(env: &Env, it: &inbox::Item) {
    println!(
        "#{} [{}] {} {}  (job {})",
        it.id, it.status, it.kind, it.category, it.job
    );
    println!("destination: {}", destination(env, it));
    if let Some(b) = &it.block {
        println!("acts on block: {b}");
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

pub fn run_inbox(cli: &Cli, c: &InboxCmd) -> R {
    let env = env()?;
    match c {
        InboxCmd::List { all } => {
            let mut items = inbox::list(&env)?;
            if !all {
                items.retain(|i| i.status == "pending");
            }
            if cli.json {
                print_json(&json!({"items": items, "pending": inbox::pending_count(&env)}));
                return Ok(());
            }
            if items.is_empty() {
                println!("the inbox is empty");
            }
            for it in &items {
                let first = it.text.lines().next().unwrap_or("");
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
                print_json(&v);
            } else {
                print_item(&env, &it);
            }
            Ok(())
        }
        InboxCmd::Apply { id } => {
            let eng = engine(cli)?;
            let it = inbox::get(&eng.env, *id)?;
            let op = Op::LessonApply(kit_core::lesson::LessonApply { item: it.clone() });
            match run_ops(cli, &eng, &[op], "inbox-apply", &id.to_string(), "") {
                Ok(()) => {
                    if !cli.dry_run {
                        inbox::update(&eng.env, *id, |i| {
                            i.status = "applied".into();
                            i.decided = Some(timeutil::iso(timeutil::now_secs()));
                            if i.kind == "add" {
                                i.applied_block = Some(kit_core::lesson::block_id(i.id));
                            } else {
                                i.applied_block = i.block.clone();
                            }
                            Ok(())
                        })?;
                    }
                    Ok(())
                }
                Err(e) => {
                    if e.to_string().contains("is outdated") && !cli.dry_run {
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
            let it = inbox::set_text(&env, *id, &new)?;
            if !cli.json {
                println!("proposal {} updated", it.id);
            }
            Ok(())
        }
        InboxCmd::Reject { id, reason } => {
            let it = inbox::reject(&env, *id, reason)?;
            if !cli.json {
                println!(
                    "proposal {} rejected; the next run will not propose it again",
                    it.id
                );
            }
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
            println!("proposal {id} marked done");
            Ok(())
        }
        InboxCmd::Forget { id } => {
            let eng = engine(cli)?;
            run_ops(
                cli,
                &eng,
                &[Op::LessonRemove(kit_core::lesson::LessonRemove {
                    item: *id,
                })],
                "inbox-forget",
                &id.to_string(),
                "",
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
    let words = kit_core::docsjob::split_command(&editor)?;
    let status = std::process::Command::new(&words[0])
        .args(&words[1..])
        .arg(&file)
        .status()
        .map_err(|e| KitError::User(format!("could not start the editor {editor:?}: {e}")))?;
    let out = std::fs::read_to_string(&file).map_err(|e| KitError::io(&file, e));
    let _ = std::fs::remove_dir_all(&dir);
    if !status.success() {
        return Err(KitError::User(format!(
            "the editor exited with {status}: the text was not changed"
        )));
    }
    out
}
