//! `kanban-kit usage`: the data layer of the monitor app, as text or `--json`.

use kit_core::KitError;
use kit_usage::index::Index;
use kit_usage::report;
use serde_json::json;
use std::path::PathBuf;

/// Options of the `usage` command: what to show and where the transcripts are.
#[derive(clap::Args)]
pub struct UsageArgs {
    /// The usage report to show.
    #[command(subcommand)]
    pub what: UsageCmd,
    /// Folder of transcripts (default ~/.claude/projects)
    #[arg(long, global = true)]
    pub projects: Option<PathBuf>,
    /// Where the index is kept (default ~/.claude/kanban-kit/usage-index.json)
    #[arg(long, global = true)]
    pub index: Option<PathBuf>,
    /// Read the transcripts and keep nothing on disk
    #[arg(long, global = true)]
    pub no_index: bool,
    /// Also list sessions that ran in a temp or scratch folder
    #[arg(long, global = true)]
    pub include_sandbox: bool,
}

// A doc comment here would become --help text, so the lint is allowed instead.
#[allow(missing_docs, clippy::missing_docs_in_private_items)]
#[derive(clap::Subcommand)]
pub enum UsageCmd {
    /// One row per session
    Sessions,
    /// Loaded items (skills, MCP servers, plugins, ...) against what the transcripts called
    Loaded,
    /// Automation, friction and hook rates computed from the transcripts
    Insights,
    /// Start context per run: `context`, `context --save LABEL`, `context --compare A B`, `context --limit N`
    Context {
        /// Store the current start context as a run with this label
        #[arg(long)]
        save: Option<String>,
        /// Compare two stored runs by id
        #[arg(long, num_args = 2, value_names = ["A", "B"])]
        compare: Option<Vec<u32>>,
        /// Set the start-context limit in tokens
        #[arg(long)]
        limit: Option<u64>,
    },
    /// AI estimates of satisfaction and outcome: opt-in, cost shown first, only labels stored
    Ai {
        #[command(subcommand)]
        what: AiCmd,
    },
    /// Totals grouped by project, model, day or agent
    Report {
        #[arg(long, value_enum, default_value = "model")]
        by: By,
    },
}

// A doc comment here would become --help text, so the lint is allowed instead.
#[allow(missing_docs, clippy::missing_docs_in_private_items)]
#[derive(clap::Subcommand)]
pub enum AiCmd {
    /// What a run on N unlabelled sessions would cost; runs nothing
    Quote {
        #[arg(long, default_value_t = 20)]
        n: usize,
        #[arg(long, default_value = "haiku")]
        model: String,
    },
    /// Label up to N sessions with `claude -p`. Needs the opt-in in Settings and --yes; spends money.
    Run {
        #[arg(long, default_value_t = 20)]
        n: usize,
        #[arg(long, default_value = "haiku")]
        model: String,
        #[arg(long)]
        yes: bool,
    },
    /// Compare the AI labels with a hand-labelled file ({"<session id>": {"satisfaction": "...", "outcome": "..."}})
    Agree { hand: PathBuf },
}

// A doc comment here would become --help text, so the lint is allowed instead.
#[allow(missing_docs, clippy::missing_docs_in_private_items)]
#[derive(Clone, clap::ValueEnum)]
pub enum By {
    Project,
    Model,
    Day,
    Agent,
}

/// A path as one shell word: quoted only when it needs it.
fn shell_quote(s: &str) -> String {
    if !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+:@%=,".contains(c))
    {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// Turns an I/O error into a kit error, keeping its message.
fn io(e: std::io::Error) -> KitError {
    KitError::Io(e.to_string())
}

/// Runs the `usage` command: its report or list, read from the transcripts or the index.
pub fn run(cli: &crate::cli::Cli, a: &UsageArgs, json_out: bool) -> Result<(), KitError> {
    let harness = cli.harness();
    let home =
        kit_core::paths::home_dir().ok_or_else(|| KitError::User("HOME is not set".into()))?;
    let default_root = match harness {
        kit_core::Harness::Claude => home.join(".claude/projects"),
        kit_core::Harness::Antigravity => home.join(".gemini/antigravity/brain"),
    };
    let state_dir = match harness {
        kit_core::Harness::Claude => home.join(".claude/kanban-kit"),
        kit_core::Harness::Antigravity => home.join(".gemini/config/kanban-kit"),
    };
    let root = a.projects.clone().unwrap_or_else(|| default_root.clone());
    // One index per projects folder: the default folder keeps the well-known name, any other folder
    // gets its own file, so reading one never touches the history kept for another.
    let idx_path = a.index.clone().unwrap_or_else(|| {
        let key = Index::root_key(&root);
        if key == Index::root_key(&default_root) {
            state_dir.join("usage-index.json")
        } else {
            let h = key.bytes().fold(0xcbf29ce484222325u64, |h, b| {
                (h ^ b as u64).wrapping_mul(0x100000001b3)
            });
            state_dir.join(format!("usage-index-{h:016x}.json"))
        }
    });
    if root.is_file() {
        return Err(KitError::User(format!(
            "{} is a file, not a folder of transcripts. Pass the folder with --projects.",
            root.display()
        )));
    }
    if std::fs::symlink_metadata(&root).is_ok_and(|m| m.file_type().is_symlink()) && !root.exists()
    {
        return Err(KitError::User(format!(
            "{} is a link to a folder that does not exist. Fix the link, or pass the folder that holds the transcripts with --projects.",
            root.display()
        )));
    }
    if let Err(e) = std::fs::read_dir(&root) {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            return Err(KitError::Io(format!(
                "cannot read {}: {e}. Give yourself read access to it (chmod u+rx), or pass another folder with --projects.",
                root.display()
            )));
        }
    }
    // how many project folders there are; 0 for a missing default folder or an empty one
    let projects_found = std::fs::read_dir(&root)
        .map(|d| d.flatten().filter(|e| e.path().is_dir()).count())
        .unwrap_or(0);
    let mut idx = if a.no_index {
        Index {
            version: kit_usage::index::INDEX_VERSION,
            ..Default::default()
        }
    } else {
        match kit_usage::index::inspect(&idx_path) {
            kit_usage::index::IndexFile::Newer(v) => {
                return Err(KitError::User(format!(
                    "the index {} was made by a newer kanban-kit (index format {v}, this one reads {}). Update kanban-kit, or use --no-index or another --index file; the file is left as it is.",
                    idx_path.display(),
                    kit_usage::index::INDEX_VERSION
                )));
            }
            kit_usage::index::IndexFile::Unreadable if std::fs::read(&idx_path).is_err() => {
                // it is there but we may not read it: replacing it would destroy what it holds
                return Err(KitError::Io(format!(
                    "cannot read the index {}: {}. Fix its permissions, or use --no-index or another --index file; the file is left as it is.",
                    idx_path.display(),
                    std::fs::read(&idx_path).err().map(|e| e.to_string()).unwrap_or_default()
                )));
            }
            kit_usage::index::IndexFile::Unreadable => eprintln!(
                "warning: the index {0} could not be read. A copy was kept next to it ({0}.bad, or .bad1, ...) and it is rebuilt from the transcripts; what it knew of transcripts {1} has since deleted cannot be rebuilt.",
                idx_path.display(),
                harness.display_name(),
            ),
            _ => {}
        }
        Index::load(&idx_path)
    };
    let key = Index::root_key(&root);
    // a folder that is gone may still be named, to read the history an index kept of it
    let names_its_index = !idx.files.is_empty() && idx.root == key;
    if a.projects.is_some() && !root.exists() && !names_its_index {
        let example = match harness {
            kit_core::Harness::Claude => "~/.claude/projects",
            kit_core::Harness::Antigravity => "~/.gemini/antigravity/brain",
        };
        return Err(KitError::User(format!(
            "{} does not exist. Pass the folder that holds the transcripts (for example {example}) with --projects.",
            root.display()
        )));
    }
    if !idx.files.is_empty() && !idx.root.is_empty() && idx.root != key {
        return Err(KitError::User(format!(
            "the index {} holds the history of {}, not of {key}. It is kept so that nothing is lost: to read that history run again with `--projects {} --index {}`; or use --no-index, or point --index at another file; or move the index file away to start over (the history of transcripts {} has deleted is only in that file).",
            idx_path.display(),
            idx.root,
            shell_quote(&idx.root),
            shell_quote(&idx_path.display().to_string()),
            harness.display_name(),
        )));
    }
    let stats = idx.refresh(&root).map_err(io)?;
    if !a.no_index {
        if let Err(e) = idx.save(&idx_path) {
            // the index is a cache: a folder that cannot be written is no reason to refuse the report
            eprintln!(
                "warning: could not save the index at {}: {e}. The report is complete but the next run starts again from the transcripts. Make the folder writable, or pass --index FILE for a writable place, or --no-index to stop saving.",
                idx_path.display()
            );
        }
    }
    for p in &stats.unreadable_paths {
        let q = shell_quote(p);
        eprintln!("warning: cannot read {p}: it is not counted. Give yourself read access (chmod u+rX {q}) to count it.");
    }
    let skipped_files: Vec<(String, u64, Option<u64>)> = idx
        .files
        .iter()
        .filter(|(_, e)| e.agg.skipped_lines > 0 && !e.deleted)
        .map(|(k, e)| (k.clone(), e.agg.skipped_lines, e.agg.first_skipped_line))
        .collect();
    for (f, n, first) in skipped_files.iter().take(10) {
        let at = first.map_or(String::new(), |l| format!(" (the first is line {l})"));
        eprintln!("warning: {n} line(s) of {f} could not be read as records and were skipped{at}");
    }
    if skipped_files.len() > 10 {
        eprintln!(
            "warning: and {} more files with skipped lines",
            skipped_files.len() - 10
        );
    }
    match &a.what {
        UsageCmd::Sessions => {
            let now = now_iso();
            let all = report::sessions(&idx, &now, 120);
            let total = all.len();
            let rows: Vec<_> = all
                .into_iter()
                .filter(|r| a.include_sandbox || !r.sandbox)
                .collect();
            let rows_skipped: u64 = rows.iter().map(|r| r.skipped_lines).sum();
            if total == 0 && projects_found == 0 {
                eprintln!("no transcripts found at {}", root.display());
            }

            if json_out {
                let v = json!({ "schema": 1, "projects_path": root.display().to_string(), "projects_found": projects_found, "shown": rows.len(), "total": total, "hidden_sandbox": total - rows.len(), "orphan_subagents": report::orphan_subagents(&idx), "unreadable_files": stats.files_unreadable, "unreadable_paths": stats.unreadable_paths, "skipped_lines": rows_skipped, "warnings": skipped_files.iter().map(|(f, n, first)| json!({"file": f, "kind": "skipped_lines", "lines": n, "first_line": first})).collect::<Vec<_>>(), "refresh": {"files": stats.files_seen, "bytes_read": stats.bytes_read}, "sessions": rows });
                println!("{}", serde_json::to_string_pretty(&v).unwrap());
            } else {
                println!(
                    "{} of {} sessions ({} sandbox hidden)",
                    rows.len(),
                    total,
                    total - rows.len()
                );
                if stats.files_unreadable > 0 {
                    println!(
                        "{} transcript file(s) could not be read and are not counted",
                        stats.files_unreadable
                    );
                }
                for r in rows.iter().take(50) {
                    let cost = match (r.cost.usd, r.cost.source) {
                        (Some(u), "estimate") => format!("est. ${u:.2}"),
                        (Some(u), _) => format!("${u:.2}"),
                        (None, "pending") => "pending".into(),
                        (None, "unknown") if r.orphan => "main transcript deleted".into(),
                        (None, "unknown") => kit_usage::NOT_PRICED.into(),
                        (None, "no-usage") => "no usage".into(),
                        _ => "not recorded".into(),
                    };
                    let cost = match r.cost.note {
                        Some(n) if r.cost.source == "cost-state" => format!("{cost} ({n})"),
                        _ => cost,
                    };
                    println!(
                        "{}  {:>12} tokens  {:>12}  {}",
                        r.session_id,
                        r.tokens.total(),
                        cost,
                        r.models.join(",")
                    );
                }
            }
        }
        UsageCmd::Loaded => {
            let items = crate::cli::engine(cli)?.items(cli.scope())?;
            let rows = kit_usage::loaded::loaded_vs_used(&items, &idx);
            if json_out {
                println!("{}", serde_json::to_string_pretty(&json!({ "schema": 1, "loaded": rows.len(), "unused": rows.iter().filter(|r| r.used == 0).count(), "items": rows })).unwrap());
            } else {
                for r in &rows {
                    println!(
                        "{:<8} {:<40} loaded ~{:>6} tokens, called {}",
                        r.kind, r.name, r.est_tokens, r.used
                    );
                }
            }
        }
        UsageCmd::Insights => {
            let i = kit_usage::insights::compute_at(&idx, a.include_sandbox, &now_iso(), 120);
            if json_out {
                let ai_state = if ai_enabled(&home) {
                    "no_labels"
                } else {
                    "ai_off"
                };
                let mut v = serde_json::to_value(&i).unwrap();
                v["schema"] = json!(1);
                v["satisfaction"] = serde_json::Value::Null;
                v["outcome"] = serde_json::Value::Null;
                v["ai"] = json!(ai_state);
                println!("{}", serde_json::to_string_pretty(&v).unwrap());
            } else {
                let f =
                    |v: Option<f64>| v.map_or("not recorded".to_string(), |x| format!("{x:.1}"));
                println!("automation: {} tool calls per prompt", f(i.automation));
                println!(
                    "friction: {} errors and failed hooks per 100 tool calls",
                    f(i.friction_per_100)
                );
                println!("hooks: {} ok, {} failed", i.hooks_ok, i.hooks_failed);
                println!(
                    "ended cleanly: {} of {} finished sessions ({})",
                    i.ended_cleanly,
                    i.finished_sessions,
                    f(i.ended_cleanly_rate.map(|r| r * 100.0)) + "%"
                );
            }
        }
        UsageCmd::Context {
            save,
            compare,
            limit,
        } => {
            let path = state_dir.join("start-context-runs.json");
            let mut store = kit_usage::runs::RunStore::load(&path);
            if let Some(l) = limit {
                store.set_limit(*l).map_err(KitError::User)?;
            }
            if let Some(label) = save {
                let r =
                    kit_core::context::report(&crate::cli::engine(cli)?, cli.scope(), &[], None)?;
                let pieces = r
                    .pieces
                    .iter()
                    .filter(|p| p.enabled)
                    .map(|p| kit_usage::runs::Piece {
                        kind: p.kind.clone(),
                        name: p.name.clone(),
                        tokens: p.tokens,
                    })
                    .collect();
                let id = store.add(&now_iso(), label, r.now.tokens, &r.method, pieces);
                println!("saved run {id}");
            }
            if save.is_some() || limit.is_some() {
                store.save(&path).map_err(io)?;
            }
            let out = match compare {
                Some(ab) => {
                    json!({ "schema": 1, "limit": store.limit, "comparison": store.compare(ab[0], ab[1]).ok_or_else(|| KitError::User(format!("no run {} or {}: list the saved runs with `usage context` (comparing needs two saved runs; save one with `usage context --save LABEL`)", ab[0], ab[1])))? })
                }
                None => {
                    json!({ "schema": 1, "limit": store.limit, "runs": store.runs.iter().map(|r| json!({"id": r.id, "at": r.at, "label": r.label, "tokens": r.tokens, "over_limit": store.limit_state(r.tokens).over})).collect::<Vec<_>>() })
                }
            };
            println!("{}", serde_json::to_string_pretty(&out).unwrap());
        }
        UsageCmd::Ai { what } => ai(harness, &state_dir, &root, &idx, what)?,
        UsageCmd::Report { by } => {
            let now = now_iso();
            let t = report::totals_at(&idx, a.include_sandbox, &now, 120);
            let c = report::cost_totals(&idx, &now, 120, a.include_sandbox);
            let excluded = report::running_excluded(&idx, a.include_sandbox, &now, 120);
            let (name, m, cm) = match by {
                By::Project => ("project", &t.by_project, &c.by_project),
                By::Model => ("model", &t.by_model, &c.by_model),
                By::Day => ("day", &t.by_day, &c.by_day),
                By::Agent => ("agent", &t.by_agent, &c.by_agent),
            };
            if json_out {
                // every group of the cost split also has tokens, and the other way round
                let mut groups = serde_json::Map::new();
                for (k, v) in m {
                    let mut g = serde_json::to_value(v).unwrap();
                    if let Some(cost) = cm.get(k) {
                        g["cost_usd"] = json!(cost.cost_usd);
                        g["cost_source"] = json!(cost.cost_source);
                        g["unpriced"] = json!(cost.unpriced);
                    } else {
                        g["cost_usd"] = json!(null);
                        g["cost_source"] = json!("unknown");
                        g["unpriced"] = json!(0);
                    }
                    groups.insert(k.clone(), g);
                }
                for (k, cost) in cm.iter().filter(|(k, _)| !m.contains_key(*k)) {
                    let mut g = serde_json::to_value(kit_usage::ModelTotals::default()).unwrap();
                    g["cost_usd"] = json!(cost.cost_usd);
                    g["cost_source"] = json!(cost.cost_source);
                    g["unpriced"] = json!(cost.unpriced);
                    groups.insert(k.clone(), g);
                }
                println!(
                    "{}",
                    serde_json::to_string_pretty(
                        &json!({ "schema": 1, "by": name, "timezone": timezone_info(), "running_excluded": excluded, "groups": groups })
                    )
                    .unwrap()
                );
            } else {
                if m.is_empty() {
                    eprintln!("no transcripts found at {}", root.display());
                }
                if excluded > 0 {
                    println!(
                        "{excluded} running session(s) are not included: their usage is not final"
                    );
                }
                for (k, v) in m {
                    let cost = match cm.get(k).and_then(|c| c.cost_usd) {
                        Some(u) => format!("${u:.2}"),
                        None => kit_usage::NOT_PRICED.to_string(),
                    };
                    println!(
                        "{k}: {} tokens, {cost} (in {} out {} cache read {} cache write {})",
                        v.total(),
                        v.input,
                        v.output,
                        v.cache_read,
                        v.cache_write()
                    );
                }
            }
        }
    }
    Ok(())
}

/// The zone name the system clock is set to (`/etc/localtime` points into a zoneinfo folder), when it says.
fn system_zone_name() -> Option<String> {
    let l = std::fs::read_link("/etc/localtime").ok()?;
    let s = l.to_string_lossy().to_string();
    s.split_once("zoneinfo/").map(|(_, z)| z.to_string())
}

/// The time zone the days of a report are cut in: its name (`TZ`, else the system zone) and its UTC
/// offset now (daylight saving moves it for dates in the other half of the year).
fn timezone_info() -> serde_json::Value {
    let offset = chrono::Local::now().offset().local_minus_utc() / 60;
    json!({
        "name": std::env::var("TZ").ok().filter(|z| !z.is_empty()).or_else(system_zone_name).unwrap_or_else(|| "local".into()),
        "utc_offset_minutes": offset,
    })
}

/// The current time as an ISO 8601 UTC string, such as 2026-01-02T03:04:05Z.
fn now_iso() -> String {
    let s = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (days, rem) = (s.div_euclid(86400), s.rem_euclid(86400));
    // civil from days (Howard Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// File name of the monitor window binary.
pub const APP_BIN: &str = if cfg!(windows) {
    "kanban-kit-app.exe"
} else {
    "kanban-kit-app"
};

/// Where the window binary is: next to this program, else on PATH.
pub fn find_app() -> Option<PathBuf> {
    // the real file, so a symlinked `kanban-kit` still finds the app that sits next to the real one
    let beside = std::env::current_exe()
        .ok()
        .map(|e| e.canonicalize().unwrap_or(e))
        .and_then(|e| e.parent().map(|d| d.join(APP_BIN)))
        .filter(|p| p.is_file());
    beside.or_else(|| {
        std::env::var_os("PATH").and_then(|paths| {
            std::env::split_paths(&paths)
                .map(|d| d.join(APP_BIN))
                .find(|p| p.is_file())
        })
    })
}

/// Start the monitor window and return at once. `extra` is passed on (for example `--sample`).
pub fn open_app(extra: &[String]) -> Result<u32, KitError> {
    let bin = find_app().ok_or_else(|| {
        KitError::User(format!("{APP_BIN} was not found next to kanban-kit or on PATH. It is a separate program: install it, or put it in the folder where kanban-kit is."))
    })?;
    let child = std::process::Command::new(&bin)
        .args(extra)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| KitError::Io(format!("could not start {}: {e}", bin.display())))?;
    Ok(child.id())
}

/// Options passed on to the usage window.
#[derive(clap::Args)]
pub struct AppArgs {
    /// Passed on to the window, for example `--sample` or `--projects DIR`
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    pub args: Vec<String>,
}

/// Starts the usage monitor window and prints its process id.
pub fn run_app(cli: &crate::cli::Cli, a: &AppArgs, json_out: bool) -> Result<(), KitError> {
    let mut args = a.args.clone();
    if cli.harness() == kit_core::Harness::Antigravity && !args.iter().any(|x| x == "--agent") {
        args.push("--agent".into());
        args.push("antigravity".into());
    }
    let pid = open_app(&args)?;
    if json_out {
        println!("{}", serde_json::json!({ "started": true, "pid": pid }));
    } else {
        println!("started the usage monitor (pid {pid})");
    }
    Ok(())
}

/// Whether AI labels were switched on in the usage settings; false if unreadable.
fn ai_enabled(state_dir: &std::path::Path) -> bool {
    std::fs::read(state_dir.join("usage-settings.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| v.get("ai_enabled").and_then(|x| x.as_bool()))
        .unwrap_or(false)
}

/// Runs an `ai` subcommand: quote the cost, run the labelling, or compare with a hand file.
fn ai(
    harness: kit_core::Harness,
    state_dir: &std::path::Path,
    root: &std::path::Path,
    idx: &Index,
    what: &AiCmd,
) -> Result<(), KitError> {
    use kit_usage::ai::{self, Labels};
    let labels_path = state_dir.join("ai-labels.json");
    kit_usage::keep_unreadable(&labels_path, |b| {
        serde_json::from_slice::<Labels>(b).is_ok()
    });
    let mut labels: Labels = std::fs::read(&labels_path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let today = &now_iso()[..10];
    let todo = |n: usize| -> Vec<(String, std::path::PathBuf)> {
        idx.files
            .iter()
            .filter(|(_, e)| {
                !e.agg.is_subagent
                    && !e.deleted
                    && !e.agg.session_id.is_empty()
                    && !labels.by_session.contains_key(&e.agg.session_id)
                    && !report::is_sandbox(e.agg.cwd.as_deref())
            })
            .take(n)
            .map(|(k, e)| (e.agg.session_id.clone(), root.join(k)))
            .collect()
    };
    match what {
        AiCmd::Quote { n, model } => {
            let t = todo(*n);
            let full = if model == "haiku" {
                "claude-haiku-5-5"
            } else {
                model.as_str()
            };
            let q = ai::quote(t.len(), ai::TOKENS_PER_SESSION, full, today);
            println!("{}", serde_json::to_string_pretty(&json!({ "schema": 1, "opt_in": ai_enabled(state_dir), "model": full, "quote": q, "sends": ai::WHAT_IS_SENT, "note": "estimate; nothing was run" })).unwrap());
        }
        AiCmd::Run { n, model, yes } => {
            ai::require_opt_in(&ai::AiSettings {
                enabled: ai_enabled(state_dir),
            })
            .map_err(KitError::User)?;
            if !yes {
                return Err(KitError::User(
                    "This spends money. Run `usage ai quote` first, then add --yes.".into(),
                ));
            }
            let backend = |prompt: &str| -> Result<String, String> {
                let (bin, args): (&str, Vec<&str>) = match harness {
                    kit_core::Harness::Claude => ("claude", vec!["-p", "--model", model, prompt]),
                    kit_core::Harness::Antigravity => {
                        let m = match model.as_str() {
                            "haiku" => "flash_lite",
                            "sonnet" => "flash",
                            "opus" => "pro",
                            other => other,
                        };
                        ("agy", vec!["-p", "--model", m, prompt])
                    }
                };
                let out = std::process::Command::new(bin)
                    .args(&args)
                    .stdin(std::process::Stdio::null())
                    .output()
                    .map_err(|e| format!("could not start `{bin}`: {e}"))?;
                if out.status.success() {
                    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
                } else {
                    Err(format!(
                        "`{bin} -p` failed (billing or login?): {}",
                        String::from_utf8_lossy(&out.stderr).trim()
                    ))
                }
            };
            let (mut done, mut failed, mut unreadable) = (0, 0, 0);
            for (sid, path) in todo(*n) {
                // a transcript that cannot be read (or vanished since the scan) is skipped, never fatal
                let Ok(bytes) = std::fs::read(&path) else {
                    unreadable += 1;
                    continue;
                };
                match ai::label_one(&backend, &bytes, model, today) {
                    Ok(l) => {
                        labels.by_session.insert(sid, l);
                        done += 1;
                    }
                    Err(e) if e.contains("failed (billing or login") => {
                        // labels already paid for in this run are saved before the run stops
                        if done > 0 {
                            kit_usage::write_keeping_backup(
                                &labels_path,
                                &serde_json::to_vec_pretty(&labels).unwrap(),
                            )
                            .map_err(io)?;
                        }
                        return Err(KitError::Io(e));
                    }
                    Err(_) => failed += 1,
                }
            }
            kit_usage::write_keeping_backup(
                &labels_path,
                &serde_json::to_vec_pretty(&labels).unwrap(),
            )
            .map_err(io)?;
            println!(
                "{}",
                json!({ "labelled": done, "unreadable_answers": failed, "unreadable_transcripts": unreadable })
            );
        }
        AiCmd::Agree { hand } => {
            let h: Labels = serde_json::from_slice(&std::fs::read(hand).map_err(io)?)
                .map_err(|e| KitError::User(format!("{}: {e}", hand.display())))?;
            let r = ai::agreement(&labels, &h);
            println!(
                "{}",
                json!({ "agreement": r.map(|x| x.0), "sessions_compared": r.map(|x| x.1) })
            );
        }
    }
    Ok(())
}
