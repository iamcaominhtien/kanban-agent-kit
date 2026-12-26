//! The command-line parser (clap) and the commands behind each subcommand.
use clap::{Args, Parser, Subcommand, ValueEnum};
use kit_core::changes::ALL_CONNECTORS;
use kit_core::context::{self, Report, WhatIf};
use kit_core::{Change, Engine, Env, Harness, Item, Kind, KitError, Op, Scope, Target};
use serde_json::json;
use std::collections::BTreeMap;

#[derive(Parser)]
#[command(
    name = "kanban-kit",
    version,
    about = "Turn Claude Code and Antigravity plugins, MCP servers, skills, agents, hooks and tools on or off, per user or per project"
)]
/// The `kanban-kit` program: its global options and the command to run.
pub struct Cli {
    /// Which AI agent config to inspect or edit (default: claude; or KANBAN_KIT_AGENT env var)
    #[arg(long = "agent", global = true, value_enum)]
    pub agent: Option<AgentArg>,
    /// user = ~/.claude/settings.json (or ~/.gemini/config/ for Antigravity); project = <repo>/.claude/settings.local.json (or .agents/)
    #[arg(long, global = true, value_enum, default_value = "project")]
    pub scope: ScopeArg,
    /// With --scope project: write the committed .claude/settings.json instead of the local file
    #[arg(long, global = true)]
    pub shared: bool,
    /// Machine-readable output on stdout
    #[arg(long, global = true)]
    pub json: bool,
    /// Show the diff and write nothing
    #[arg(long, global = true)]
    pub dry_run: bool,
    /// Allow rewriting a file whose formatting kanban-kit would change
    #[arg(long, global = true)]
    pub reformat: bool,
    /// The command to run; with none, the terminal UI opens.
    #[command(subcommand)]
    pub cmd: Option<Cmd>,
}

/// Every command of the program.
#[derive(Subcommand)]
pub enum Cmd {
    /// List every piece with its effective state and estimated tokens
    List,
    /// Summary: counts per kind and the estimated token total of what is on
    Status,
    /// Turn a piece on
    Enable(Toggle),
    /// Turn a piece off
    Disable(Toggle),
    /// How big the start-of-session context is, and what turning pieces on or off would change
    Context(ContextArgs),
    /// Interactive screen (default when run in a terminal)
    Tui(TuiArgs),
    /// List the bundles (skills, agents, hooks) kanban-kit can install, and where they are installed
    Bundles,
    /// Install a bundle: its skill and agent files and its hook entries
    Install(InstallArgs),
    /// Remove what an install added (files you changed are kept)
    Uninstall(UninstallArgs),
    /// Work the Kanban board through the `kanban-ticket` skill (short commands) or the Kanban MCP server, in this project
    Kanban(KanbanArgs),
    /// Show or change one subagent: its model and the tools it is not allowed to use
    Agent(AgentArgs),
    /// Set (or remove) the model every subagent uses, through the CLAUDE_CODE_SUBAGENT_MODEL setting
    SubagentModel(SubagentModelArgs),
    /// Show or set the percentage of the auto-compact window at which Claude Code compacts (CLAUDE_AUTOCOMPACT_PCT_OVERRIDE)
    Autocompact(AutocompactArgs),
    /// Show or set how many subagents may run at once in one session (needs the `limit-agents` bundle)
    Limits(LimitsArgs),
    /// Show your CLAUDE.md files (user, project, local) with their size and an estimate of their tokens; read-only
    Memory,
    /// Check what kanban-kit installed against the disk: records of projects that are gone, installs that were never recorded, the backup folder
    Doctor(DoctorArgs),
    /// Setups: named sets of small reversible pieces (a note block, a git hook, a job) that make one working flow
    Setups {
        /// The setups command to run.
        #[command(subcommand)]
        cmd: crate::auto::SetupsCmd,
    },
    /// Jobs: what runs by itself (a documents conversion after a commit, the daily learner), its history and cost
    Jobs {
        /// The jobs command to run.
        #[command(subcommand)]
        cmd: crate::auto::JobsCmd,
    },
    /// The inbox of proposals: what the learner suggests, for you to approve, edit or reject
    Inbox {
        /// The inbox command to run.
        #[command(subcommand)]
        cmd: crate::auto::InboxCmd,
    },
    /// A small knowledge base: a catalog of your documents, a search without diacritics, checked pages a model distills
    Wiki {
        /// The wiki command to run.
        #[command(subcommand)]
        cmd: crate::wiki::WikiCmd,
    },
    /// Work the Kanban board with short commands (needs the board running): `kanban-kit kb help`
    #[command(disable_help_flag = true)]
    Kb(KbArgs),
    /// Tokens and cost from your Claude Code transcripts: `usage sessions`, `usage report --by model|day|project|agent`
    Usage(crate::usage::UsageArgs),
    /// Open the usage monitor window (the `kanban-kit-app` binary)
    App(crate::usage::AppArgs),
}

/// Options of the `tui` command.
#[derive(Args)]
pub struct TuiArgs {
    /// Name of the Kanban MCP server that the K key switches
    #[arg(long, default_value = "kanban")]
    pub mcp_name: String,
}

/// The words after `kb`: a command and its arguments.
#[derive(Args)]
pub struct KbArgs {
    /// A command and its arguments; see `kanban-kit kb help`
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    pub args: Vec<String>,
}

/// Options of the `doctor` command.
#[derive(Args)]
pub struct DoctorArgs {
    /// Forget the install records of projects whose folder is gone (only the manifest changes; files of projects that still exist are never touched)
    #[arg(long)]
    pub fix: bool,
}

// A doc comment here would become --help text, so the lint is allowed instead.
#[allow(missing_docs, clippy::missing_docs_in_private_items)]
#[derive(Args)]
pub struct LimitsArgs {
    /// Most opus subagents at once (0 = none allowed, `none` = no limit for this model)
    #[arg(long)]
    pub opus: Option<String>,
    #[arg(long)]
    pub sonnet: Option<String>,
    #[arg(long)]
    pub haiku: Option<String>,
    #[arg(long)]
    pub fable: Option<String>,
    /// Most pro subagents at once (Antigravity; 0 = none allowed, `none` = no limit)
    #[arg(long)]
    pub pro: Option<String>,
    /// Most flash subagents at once (Antigravity; 0 = none allowed, `none` = no limit)
    #[arg(long)]
    pub flash: Option<String>,
    /// Most flash_lite subagents at once (Antigravity; 0 = none allowed, `none` = no limit)
    #[arg(long)]
    pub flash_lite: Option<String>,
    /// Most subagents at once, all models together (`none` = no limit)
    #[arg(long)]
    pub total: Option<String>,
    /// Ignore a running subagent after this many minutes (5 to 1440; default 60)
    #[arg(long)]
    pub stale_minutes: Option<u64>,
    /// Start from opus 2, sonnet 4, haiku 8, total 6
    #[arg(long)]
    pub recommended: bool,
    /// Remove every limit (deletes limits.json); with --project: delete this project's own file, so the user's limits apply again
    #[arg(long)]
    pub off: bool,
    /// Set or show this project's own limits (.claude/kanban-kit/limits.json) instead of the user's. A project that has its own file ignores the user's file; the first change starts from the user's values. (--scope does not apply to limits.)
    #[arg(long)]
    pub project: bool,
}

/// Options of the agent commands: which agent file to show or change.
#[derive(Args)]
pub struct AgentArgs {
    /// Agent name (a file in ~/.claude/agents, or .claude/agents with --scope project --shared)
    pub name: String,
    /// haiku, sonnet, opus, fable, a full model id, `inherit` (the caller's model) or `unset` (remove the line)
    #[arg(long)]
    pub model: Option<String>,
    /// Tools the agent may not use, comma separated plain tool names (e.g. `Edit, Write`); `none` removes the list
    #[arg(long)]
    pub deny: Option<String>,
}

/// Options of the `subagent-model` command.
#[derive(Args)]
pub struct SubagentModelArgs {
    /// haiku, sonnet, opus, fable or a full model id; `unset` removes what kanban-kit set; omit to show
    pub model: Option<String>,
    /// Also beat the model written in an agent file and the model Claude picks per call
    #[arg(long)]
    pub force: bool,
}

/// Options of the `autocompact` command.
#[derive(Args)]
pub struct AutocompactArgs {
    /// 1 to 100 (`68%` works too), `default` (68) or `unset` to remove what kanban-kit set; omit to show
    pub percent: Option<String>,
}

/// How the Kanban switch treats the skill and the MCP server.
#[derive(Clone, Copy, PartialEq, ValueEnum)]
pub enum KanbanMode {
    /// The skill is on in this project (installs it for you if needed); the MCP server is left as it is, or turned off with --mcp-off
    Skill,
    /// The skill is off in this project; the MCP server is turned back on only if kanban-kit turned it off (not if you turned it off, and a server of .mcp.json you never approved is not approved)
    Mcp,
}

// A doc comment here would become --help text, so the lint is allowed instead.
#[allow(missing_docs, clippy::missing_docs_in_private_items)]
#[derive(Args)]
pub struct KanbanArgs {
    #[arg(value_enum)]
    pub mode: KanbanMode,
    /// Name of the Kanban MCP server in Claude Code
    #[arg(long, default_value = "kanban")]
    pub mcp_name: String,
    /// With `skill`: also turn the MCP server off (its typed tool schemas are then not loaded; `kanban-kit kb tool NAME` shows them)
    #[arg(long)]
    pub mcp_off: bool,
}

/// Options of the `install` command.
#[derive(Args)]
pub struct InstallArgs {
    /// Bundle name (see `kanban-kit bundles`)
    pub bundle: String,
    /// Take over files and hook entries that are identical to the bundle's (repairs an interrupted install)
    #[arg(long)]
    pub adopt: bool,
    /// Binary the hook commands run (default: kanban-kit found on PATH)
    #[arg(long, value_name = "PATH")]
    pub hook_command: Option<std::path::PathBuf>,
}

/// Options of the `uninstall` command.
#[derive(Args)]
pub struct UninstallArgs {
    /// Bundle name
    pub bundle: String,
}

// A doc comment here would become --help text, so the lint is allowed instead.
#[allow(missing_docs, clippy::missing_docs_in_private_items)]
#[derive(Args)]
pub struct Toggle {
    #[arg(value_enum)]
    pub kind: KindArg,
    /// Name or id of the piece (not needed with --all)
    pub name: Option<String>,
    /// For connectors: the switch for all claude.ai connectors
    #[arg(long)]
    pub all: bool,
}

/// Options of the `context` command.
#[derive(Args)]
pub struct ContextArgs {
    /// What if this piece were on: KIND:NAME (repeatable), e.g. plugin:flow@flow
    #[arg(long = "enable", value_name = "KIND:NAME")]
    pub enable: Vec<String>,
    /// What if this piece were off: KIND:NAME (repeatable), e.g. mcp:kanban
    #[arg(long = "disable", value_name = "KIND:NAME")]
    pub disable: Vec<String>,
    /// Show the percentage for one more window size, in tokens
    #[arg(long, value_parser = clap::value_parser!(u64).range(1..))]
    pub window: Option<u64>,
}

// A doc comment here would become --help text, so the lint is allowed instead.
#[allow(missing_docs, clippy::missing_docs_in_private_items)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum AgentArg {
    #[default]
    Claude,
    Antigravity,
}

// A doc comment here would become --help text, so the lint is allowed instead.
#[allow(missing_docs, clippy::missing_docs_in_private_items)]
#[derive(Clone, Copy, ValueEnum)]
pub enum ScopeArg {
    User,
    Project,
}

// A doc comment here would become --help text, so the lint is allowed instead.
#[allow(missing_docs, clippy::missing_docs_in_private_items)]
#[derive(Clone, Copy, ValueEnum)]
pub enum KindArg {
    Plugin,
    Mcp,
    Skill,
    Agent,
    #[value(alias = "connectors")]
    Connector,
    Desktop,
    /// A Claude Code built-in tool such as Artifact or Workflow
    Tool,
    /// A named hook in Antigravity hooks.json
    Hook,
}

impl From<KindArg> for Kind {
    fn from(k: KindArg) -> Kind {
        match k {
            KindArg::Plugin => Kind::Plugin,
            KindArg::Mcp => Kind::Mcp,
            KindArg::Skill => Kind::Skill,
            KindArg::Agent => Kind::Agent,
            KindArg::Connector => Kind::Connector,
            KindArg::Desktop => Kind::Desktop,
            KindArg::Tool => Kind::Tool,
            KindArg::Hook => Kind::Hook,
        }
    }
}

impl Cli {
    /// The agent harness selected by `--agent` or `KANBAN_KIT_AGENT` (defaults to Claude Code).
    pub fn harness(&self) -> Harness {
        if let Some(a) = self.agent {
            return match a {
                AgentArg::Claude => Harness::Claude,
                AgentArg::Antigravity => Harness::Antigravity,
            };
        }
        match std::env::var("KANBAN_KIT_AGENT")
            .ok()
            .as_deref()
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("antigravity" | "agy") => Harness::Antigravity,
            _ => Harness::Claude,
        }
    }
    /// The scope selected by `--scope`, as the engine's Scope.
    pub fn scope(&self) -> Scope {
        match self.scope {
            ScopeArg::User => Scope::User,
            ScopeArg::Project => Scope::Project,
        }
    }
    /// The write target the flags select: user, the shared project file or the local one.
    pub fn target(&self) -> Result<Target, KitError> {
        match (self.scope, self.shared) {
            (ScopeArg::User, true) => Err(KitError::User(
                "--shared only applies with --scope project".into(),
            )),
            (ScopeArg::User, false) => Ok(Target::User),
            (ScopeArg::Project, true) => Ok(Target::Shared),
            (ScopeArg::Project, false) => Ok(Target::Local),
        }
    }
}

/// The engine for this run, with the home, project and harness found now and `--reformat` applied.
pub fn engine(cli: &Cli) -> Result<Engine, KitError> {
    let mut e = Engine::new(Env::detect_for(cli.harness())?);
    e.reformat = cli.reformat;
    Ok(e)
}

/// An item's estimated token count as text, marked as an estimate.
pub fn tok(item: &Item) -> String {
    format!("~{} tokens (estimate)", item.est_tokens)
}

/// The sum of the estimated tokens of the enabled items.
pub fn total(items: &[Item]) -> u64 {
    items
        .iter()
        .filter(|i| i.enabled)
        .map(|i| i.est_tokens)
        .sum()
}

/// Prints every piece with its kind, scope, state and estimated tokens, or the list as JSON.
pub fn run_list(cli: &Cli) -> Result<(), KitError> {
    let items = engine(cli)?.items(cli.scope())?;
    if cli.json {
        println!("{}", serde_json::to_string_pretty(&items).expect("json"));
        return Ok(());
    }
    println!(
        "{:<10} {:<40} {:<8} {:<4} EST. TOKENS (estimate)",
        "KIND", "NAME", "SCOPE", "ON"
    );
    for i in &items {
        let k = serde_json::to_value(i.kind)
            .ok()
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_default();
        let tag = if i.controllable == "yes" {
            String::new()
        } else {
            format!("  [{}]", i.controllable)
        };
        println!(
            "{:<10} {:<40} {:<8} {:<4} {}{}",
            k,
            i.name,
            i.scope,
            if i.enabled { "yes" } else { "no" },
            tok(i),
            tag
        );
        println!("{:<10} source: {}", "", i.source);
        if i.is_shadowed() {
            println!("{:<10} {}", "", i.note.as_deref().unwrap_or_default());
        }
    }
    println!(
        "\nTotal of what is enabled: ~{} tokens (estimate)",
        total(&items)
    );
    Ok(())
}

/// Prints counts per kind, the files read, the start context and the enabled total.
pub fn run_status(cli: &Cli) -> Result<(), KitError> {
    let eng = engine(cli)?;
    let items = eng.items(cli.scope())?;
    let mut counts: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    for i in &items {
        let k = serde_json::to_value(i.kind)
            .ok()
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_default();
        let c = counts.entry(k).or_default();
        if i.enabled {
            c.0 += 1
        } else {
            c.1 += 1
        }
    }
    let mem = kit_core::memory::files(&eng.env);
    let files: Vec<_> = match (eng.env.harness, cli.scope()) {
        (Harness::Claude, Scope::User) => vec![eng.env.user_settings(), eng.env.claude_json()],
        (Harness::Claude, Scope::Project) => vec![
            eng.env.local_settings(),
            eng.env.shared_settings(),
            eng.env.user_settings(),
            eng.env.claude_json(),
        ],
        (Harness::Antigravity, Scope::User) => vec![
            eng.env.agy_config_json(),
            eng.env.agy_mcp_config(),
            eng.env.agy_user_hooks(),
        ],
        (Harness::Antigravity, Scope::Project) => vec![
            eng.env.agy_project_hooks(),
            eng.env.agy_project_skills_json(),
            eng.env.agy_config_json(),
            eng.env.agy_mcp_config(),
        ],
    };
    if cli.json {
        let v = json!({
            "scope": cli.scope().as_str(),
            "est_tokens_total": total(&items),
            "counts": counts.iter().map(|(k, (e, d))| (k.clone(), json!({"enabled": e, "disabled": d}))).collect::<serde_json::Map<_, _>>(),
            "files": files.iter().map(|f| json!({"path": f.display().to_string(), "exists": f.exists()})).collect::<Vec<_>>(),
            "items": items,
            "memory": mem.iter().map(|f| json!({"path": f.path.display().to_string(), "lines": f.lines, "est_tokens": f.est_tokens, "long": f.long})).collect::<Vec<_>>(),
        });
        println!("{}", serde_json::to_string_pretty(&v).expect("json"));
        return Ok(());
    }
    println!(
        "Scope: {} ({})",
        cli.scope().as_str(),
        eng.env.harness.display_name()
    );
    let read: Vec<_> = mem.iter().filter(|f| f.note.is_none()).collect();
    if !read.is_empty() {
        let mem_label = match eng.env.harness {
            Harness::Claude => "CLAUDE.md file(s)",
            Harness::Antigravity => "GEMINI.md / rule file(s)",
        };
        println!(
            "  memory         {} {mem_label}, ~{} tokens{} (kanban-kit memory)",
            read.len(),
            read.iter().map(|f| f.est_tokens).sum::<u64>(),
            if read.iter().any(|f| f.long) {
                ", one is long"
            } else {
                ""
            }
        );
    }
    for (k, (e, d)) in &counts {
        println!("  {k:<14} {e} on, {d} off");
    }
    for f in &files {
        println!(
            "  {} {}",
            if f.exists() { "found  " } else { "missing" },
            f.display()
        );
    }
    if let Ok(r) = context::report(&eng, cli.scope(), &[], None) {
        println!(
            "Start context now: ~{} tokens ({}) [estimate]",
            r.now.tokens,
            pct_text(&r.now)
        );
    }
    println!(
        "Total of what is enabled: ~{} tokens (estimate)",
        total(&items)
    );
    Ok(())
}

/// Turns one piece on or off in the chosen scope, then prints the plan, backups or JSON.
pub fn run_toggle(cli: &Cli, t: &Toggle, enable: bool) -> Result<(), KitError> {
    let kind: Kind = t.kind.into();
    let name = match (&t.name, kind) {
        (_, Kind::Connector) if t.all => ALL_CONNECTORS.to_string(),
        (Some(n), _) => n.clone(),
        (None, _) => {
            return Err(KitError::User(
                "a name is required (or --all for connectors)".into(),
            ))
        }
    };
    let ch = Change {
        kind,
        name: name.clone(),
        enable,
        target: cli.target()?,
    };
    let eng = engine(cli)?;
    if ch.target != Target::User
        && eng.env.home.canonicalize().ok().as_ref() == Some(&eng.env.project_main)
    {
        return Err(KitError::User(
            "this directory is your home folder, not a project; run kanban-kit inside a project or use --scope user".into(),
        ));
    }
    // Asked before the write: the entry this switch adds must not make the name look real.
    let unknown = kit_core::known::unknown_name_warning(&eng, kind, &name);
    let (mut plan, written) = if cli.dry_run {
        (eng.plan(&[ch])?, Vec::new())
    } else {
        eng.apply(&[ch])?
    };
    if let Some(w) = unknown {
        eprintln!("{w}");
        if cli.json {
            plan.notes.insert(0, w);
        }
    }
    if !cli.dry_run
        && plan.files.iter().any(|f| f.path == eng.env.claude_json())
        && claude_running()
    {
        eprintln!("warning: a claude process is running; it rewrites ~/.claude.json itself and may undo this change. Restart it, or check with `claude mcp list`");
    }
    if !cli.dry_run
        && eng.env.harness == Harness::Antigravity
        && plan
            .files
            .iter()
            .any(|f| f.path == eng.env.agy_config_json())
        && antigravity_running()
    {
        eprintln!("warning: an Antigravity process is running; its language server may rewrite ~/.gemini/config/config.json. Restart or check with `agy plugin list`");
    }
    let backups: Vec<String> = written
        .iter()
        .filter_map(|w| w.backup.as_ref())
        .map(|b| b.display().to_string())
        .collect();
    if cli.json {
        let v = json!({
            "changed": plan.changed(),
            "dry_run": cli.dry_run,
            "kind": kind.as_str(),
            "name": name,
            "enabled": enable,
            "scope": cli.scope().as_str(),
            "files": plan.files.iter().map(|f| json!({"path": f.path.display().to_string(), "diff": f.diff})).collect::<Vec<_>>(),
            "backup": backups.first(),
            "backups": backups,
            "notes": plan.notes,
        });
        println!("{}", serde_json::to_string_pretty(&v).expect("json"));
        return Ok(());
    }
    for n in &plan.notes {
        println!("{n}");
    }
    if !plan.changed() {
        return Ok(());
    }
    for f in &plan.files {
        if cli.dry_run {
            println!("{}", f.diff);
        } else {
            println!("updated {}", f.path.display());
        }
    }
    for b in &backups {
        println!("backup: {b}");
    }
    if cli.dry_run {
        println!("(dry run: nothing was written)");
    }
    Ok(())
}

/// Best effort: is a `claude` process running (it rewrites ~/.claude.json)?
fn claude_running() -> bool {
    std::process::Command::new("pgrep")
        .args(["-x", "claude"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Best effort: is an Antigravity language server running (it may rewrite config.json)?
fn antigravity_running() -> bool {
    std::process::Command::new("pgrep")
        .args(["-f", "language_server.*antigravity"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Parses the KIND:NAME arguments of `context` into what-if changes, failing on a bad one.
fn parse_what(list: &[String], enable: bool, out: &mut Vec<WhatIf>) -> Result<(), KitError> {
    for raw in list {
        let (k, n) = raw
            .split_once(':')
            .ok_or_else(|| KitError::User(format!("expected KIND:NAME, got {raw:?}")))?;
        let kind = KindArg::from_str(k, false).map_err(|_| {
            KitError::User(format!(
                "unknown kind: {k} (expected plugin|mcp|skill|agent|connector|desktop|tool|hook)"
            ))
        })?;
        if n.is_empty() {
            return Err(KitError::User(format!("missing name in {raw:?}")));
        }
        out.push(WhatIf {
            kind: kind.into(),
            name: n.to_string(),
            enable,
        });
    }
    Ok(())
}

/// A context snapshot's percentage of each window size, as one line of text.
pub fn pct_text(s: &context::Snapshot) -> String {
    let get = |w: &str| s.pct.get(w).copied().unwrap_or(0.0);
    let mut t = format!(
        "{:.1}% of 200k, {:.1}% of 1M",
        get("200000"),
        get("1000000")
    );
    for (w, p) in &s.pct {
        if w != "200000" && w != "1000000" {
            t.push_str(&format!(", {p:.1}% of {}", window_label(w)));
        }
    }
    t
}

/// Prints a context report: start tokens, how they were measured, the largest pieces.
pub fn print_report(r: &Report, top: usize) {
    println!(
        "Start context now: ~{} tokens ({}) [estimate]",
        r.now.tokens,
        pct_text(&r.now)
    );
    if r.method == "measured" {
        println!(
            "Method: measured from {} recent session(s){} (median of the first request, corrected to today's on/off setup); per-piece sizes are measured where the transcript has the request, else estimates (chars / 3.18)",
            r.sessions,
            if r.other_projects { " of other projects (none usable in this one)" } else { "" }
        );
    } else if r.method == "estimated" {
        println!(
            "Method: estimated from Antigravity configs, cached lazy MCP tool listings (~/.gemini/antigravity/mcp/), skill/agent frontmatter and always-on rules (chars / 3.18)"
        );
    } else {
        println!(
            "Method: model estimate (no transcripts found): {} fixed + enabled pieces",
            context::FIXED_FALLBACK
        );
    }
    if let Some(x) = &r.fixed {
        println!(
            "Not switchable: ~{} tokens (system prompt {}, environment {}, first message {}). Built-in tools ~{} (each can be switched off: kind `tool`), plus ~{} of skill/agent/tool-name listings that follow your skills, plugins and MCP servers; the rest belongs to MCP servers and desktop tools",
            x.total(),
            x.system,
            x.environment,
            x.messages,
            x.builtin_tools,
            x.listed
        );
    }
    if let Some(a) = &r.after {
        println!(
            "After changes: ~{} tokens ({}), change {:+}",
            a.tokens,
            pct_text(a),
            r.delta
        );
    }
    println!("\nLargest pieces (tokens are estimates):");
    for p in r.pieces.iter().take(top) {
        let k = p.kind.clone();
        println!(
            "  {:>7}  {:<12} {:<40} {} [{}]",
            p.tokens,
            k,
            p.name,
            if p.enabled { "on " } else { "off" },
            p.source
        );
    }
}

/// Runs the `context` command: prints the report as JSON or as text.
pub fn run_context(cli: &Cli, a: &ContextArgs) -> Result<(), KitError> {
    let mut what = Vec::new();
    parse_what(&a.enable, true, &mut what)?;
    parse_what(&a.disable, false, &mut what)?;
    let r = context::report(&engine(cli)?, cli.scope(), &what, a.window)?;
    if cli.json {
        println!("{}", serde_json::to_string_pretty(&r).expect("json"));
    } else {
        print_report(&r, 10);
    }
    Ok(())
}

/// 400000 -> "400k", 2000000 -> "2M"
fn window_label(w: &str) -> String {
    match w.parse::<u64>() {
        Ok(n) if n % 1_000_000 == 0 => format!("{}M", n / 1_000_000),
        Ok(n) if n % 1_000 == 0 => format!("{}k", n / 1_000),
        _ => w.to_string(),
    }
}

// ---- bundles: install and uninstall ----------------------------------------

/// Refuses a write into the home folder, or into a worktree whose main checkout is gone.
fn guard_project(eng: &Engine, target: Target, hint: &str) -> Result<(), KitError> {
    if target != Target::User
        && eng.env.home.canonicalize().ok().as_ref() == Some(&eng.env.project_main)
    {
        return Err(KitError::User(format!(
            "this directory is your home folder, not a project; {hint}"
        )));
    }
    if target != Target::User {
        if let Some(gitdir) = eng.env.broken_worktree() {
            return Err(KitError::User(format!(
                "this git worktree's main checkout is missing ({}); run `git worktree repair` or `git worktree prune`, or use --scope user",
                gitdir.display()
            )));
        }
    }
    Ok(())
}

/// Lists the bundles built into this kanban-kit, with where each one is installed.
pub fn run_bundles(cli: &Cli) -> Result<(), KitError> {
    let all = kit_core::bundles::all()?;
    let eng = engine(cli)?;
    let mut docs = kit_core::plan::Docs::new(&eng.env, false);
    let inst = kit_core::install::installed(&mut docs)?;
    let rows: Vec<serde_json::Value> = all
        .iter()
        .map(|b| {
            let at: Vec<String> = inst
                .iter()
                .filter(|(n, _, _)| *n == b.name)
                .map(|(_, v, t)| format!("{t} ({v})"))
                .collect();
            let supported = b.supports_harness(eng.env.harness).is_ok();
            let description = b.description_for(eng.env.harness);
            json!({
                "name": b.name, "version": b.version, "description": description,
                "files": b.files.len(), "hooks": b.hooks.len(), "installed": at,
                "supported": supported,
            })
        })
        .collect();
    if cli.json {
        println!("{}", serde_json::to_string_pretty(&rows).expect("json"));
        return Ok(());
    }
    if rows.is_empty() {
        println!("No bundles are built into this version of kanban-kit.");
        return Ok(());
    }
    for r in &rows {
        let at = r["installed"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        let status = if r["supported"].as_bool() == Some(false) {
            "claude only".into()
        } else if at.is_empty() {
            "not installed".into()
        } else {
            format!("installed: {at}")
        };
        println!(
            "{:<24} {:<8} {} [{}]",
            r["name"].as_str().unwrap_or(""),
            r["version"].as_str().unwrap_or(""),
            r["description"].as_str().unwrap_or(""),
            status
        );
    }
    Ok(())
}

/// Whether the path has any Unix execute bit set; it does not test for a file, callers do.
#[cfg(unix)]
fn is_executable(p: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p)
        .map(|m| m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}
/// Without Unix permission bits every file counts as executable.
#[cfg(not(unix))]
fn is_executable(_: &std::path::Path) -> bool {
    true
}

/// The binary a hook command runs: `--hook-command`, else `kanban-kit` found on PATH.
/// A path in a build folder or a temp folder is refused unless it was given explicitly.
pub(crate) fn resolve_hook_binary(
    given: &Option<std::path::PathBuf>,
) -> Result<std::path::PathBuf, KitError> {
    if let Some(p) = given {
        return std::path::absolute(p).map_err(|e| KitError::Io(format!("{}: {e}", p.display())));
    }
    if let Some(p) = npm_binary()? {
        return Ok(p);
    }
    let found = std::env::var_os("PATH")
        .into_iter()
        .flat_map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
        .map(|d| d.join(kit_core::paths::BIN_NAME))
        .find(|c| c.is_file() && is_executable(c))
        .ok_or_else(|| {
            KitError::User(
                "this bundle has hooks, and kanban-kit was not found on PATH: put it on PATH or pass --hook-command <path>".into(),
            )
        })?;
    let looks_temp = |p: &std::path::Path| {
        p.components().any(|c| c.as_os_str() == "target")
            || p.starts_with(std::env::temp_dir())
            || p.starts_with("/tmp")
            || p.starts_with("/private/tmp")
            || p.starts_with("/private/var/folders")
    };
    let real = found.canonicalize().unwrap_or_else(|_| found.clone());
    if looks_temp(&found) || looks_temp(&real) {
        return Err(KitError::User(format!(
            "{} is in a build or temp folder and would break when it is cleaned; install kanban-kit first or pass --hook-command <path>",
            found.display()
        )));
    }
    Ok(found)
}

/// Set by the npm launcher (`npm/kanban-kit/bin/kanban-kit.js`) when it runs the real binary.
/// Then the binary to name in a hook or a skill is this one, not the launcher found on PATH
/// (a hook that starts Node on every tool call is slow), and not a copy in the folder `npx`
/// cleans.
fn npm_binary() -> Result<Option<std::path::PathBuf>, KitError> {
    if std::env::var_os("KANBAN_KIT_NPM").is_none() {
        return Ok(None);
    }
    let exe = std::env::current_exe()
        .map_err(|e| KitError::Io(format!("cannot find the kanban-kit binary: {e}")))?;
    if exe.components().any(|c| c.as_os_str() == "_npx") {
        return Err(KitError::User(format!(
            "{} is in the folder `npx` cleans up, so a hook or skill that names it would break: run `npm i -g kanban-kit` and use that, or pass --hook-command <path>",
            exe.display()
        )));
    }
    Ok(Some(exe))
}

/// The kit a skill names: `--hook-command`, else `kanban-kit` on PATH, else this very binary.
fn skill_binary(given: &Option<std::path::PathBuf>) -> Result<std::path::PathBuf, KitError> {
    if let Some(p) = given {
        return std::path::absolute(p).map_err(|e| KitError::Io(format!("{}: {e}", p.display())));
    }
    if let Some(p) = npm_binary()? {
        return Ok(p);
    }
    let on_path = std::env::var_os("PATH")
        .into_iter()
        .flat_map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
        .map(|d| d.join(kit_core::paths::BIN_NAME))
        .find(|c| c.is_file() && is_executable(c));
    match on_path {
        Some(p) => Ok(p),
        None => std::env::current_exe()
            .and_then(|p| p.canonicalize())
            .map_err(|e| KitError::Io(format!("cannot find the kanban-kit binary: {e}"))),
    }
}

/// The binary must answer the hook command with exit 0 and no output: an older kanban-kit
/// has no `hook` command, exits 2, and exit 2 from a hook blocks the user's tool calls.
fn verify_hook_binary(bin: &std::path::Path) -> Result<(), KitError> {
    let out = std::process::Command::new(bin)
        .args(["hook", "agent-limit"])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .map_err(|e| KitError::User(format!("cannot run {}: {e}", bin.display())))?;
    if out.status.code() != Some(0) || !out.stdout.is_empty() {
        return Err(KitError::User(format!(
            "{} does not handle `hook agent-limit` (exit {:?}): it looks like an older kanban-kit. Install this version first or pass --hook-command <path of this binary>",
            bin.display(),
            out.status.code()
        )));
    }
    Ok(())
}

/// The operation that installs a bundle: finds the binary its hooks or its files name and
/// checks it. Shared by the `install` command and the TUI's Bundles tab.
pub fn install_op(
    bundle: kit_core::Bundle,
    target: Target,
    adopt: bool,
    hook_command: &Option<std::path::PathBuf>,
) -> Result<Op, KitError> {
    let names_kit = bundle
        .files
        .iter()
        .any(|f| f.content.contains(kit_core::install::KIT_PLACEHOLDER));
    // On Claude Code a prompt hook runs no command; on Antigravity all hooks run a command.
    let runs_command = bundle
        .hooks
        .iter()
        .any(|h| h.kind == kit_core::install::HookKind::Command);
    let hook_binary = if !runs_command && (names_kit || !bundle.hooks.is_empty()) {
        skill_binary(hook_command)?
    } else if !runs_command {
        std::path::PathBuf::new()
    } else {
        let b = resolve_hook_binary(hook_command)?;
        // The kit's own hook command is checked against the binary it will run.
        if bundle.hooks.iter().any(|h| {
            h.kind == kit_core::install::HookKind::Command && h.args.contains("hook agent-limit")
        }) {
            verify_hook_binary(&b)?;
        }
        b
    };
    Ok(Op::Install(kit_core::Install {
        bundle,
        target,
        adopt,
        hook_binary,
    }))
}

/// A folder the system cleans up: what is recorded about it will outlive it.
fn in_temp_folder(p: &std::path::Path) -> bool {
    // compare as text with forward slashes: on Windows the same folder shows up as `C:\x`,
    // `\\?\C:\x` and `C:/x` depending on who made the path, and its case does not matter
    let norm = |q: &std::path::Path| {
        let s = q.to_string_lossy().replace('\\', "/");
        let s = s.trim_start_matches("//?/").to_string();
        if cfg!(windows) {
            s.to_lowercase()
        } else {
            s
        }
    };
    let under = |q: &str, base: &str| {
        q == base || q.starts_with(&format!("{}/", base.trim_end_matches('/')))
    };
    let real = p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let tmp = std::env::temp_dir();
    let tmp_real = tmp.canonicalize().unwrap_or_else(|_| tmp.clone());
    // TMPDIR set to the home folder (or /) would flag every project
    let home = kit_core::paths::home_dir().map(|h| norm(&h.canonicalize().unwrap_or(h)));
    let tmp_n = norm(&tmp_real);
    let tmp_ok = tmp_n != "/" && home.as_deref() != Some(tmp_n.as_str());
    [norm(p), norm(&real)].iter().any(|q| {
        (tmp_ok && (under(q, &tmp_n) || under(q, &norm(&tmp))))
            || [
                "/tmp",
                "/private/tmp",
                "/var/folders",
                "/private/var/folders",
            ]
            .iter()
            .any(|b| under(q, b))
    })
}

/// Installs one bundle in the chosen scope and notes when the project sits in a temp folder.
pub fn run_install(cli: &Cli, a: &InstallArgs) -> Result<(), KitError> {
    let bundle = kit_core::bundles::find(&a.bundle)?;
    let target = cli.target()?;
    let eng = engine(cli)?;
    guard_project(
        &eng,
        target,
        "run kanban-kit inside a project or use --scope user",
    )?;

    let version = bundle.version.clone();
    let op = install_op(bundle, target, a.adopt, &a.hook_command)?;
    run_ops(cli, &eng, &[op], "install", &a.bundle, &version)?;
    if target != Target::User && !cli.dry_run && in_temp_folder(&eng.env.project_top) {
        eprintln!(
            "note: this project is in a temporary folder. The record of this install stays in {} after the folder is deleted; `kanban-kit doctor --fix` forgets it.",
            eng.env.manifest().display()
        );
    }
    Ok(())
}

/// Parses one limit: a whole number up to 100, or `none` for no limit.
fn limit_value(name: &str, v: &str) -> Result<Option<u32>, KitError> {
    if v == "none" {
        return Ok(None);
    }
    v.parse::<u32>()
        .ok()
        .filter(|n| *n <= 100)
        .map(Some)
        .ok_or_else(|| {
            KitError::User(format!(
                "--{name} {v:?}: use a whole number from 0 to 100, or `none` for no limit"
            ))
        })
}

/// One line that lists every model limit, the total and the stale-minutes setting.
fn limits_line(l: &kit_core::limits::Limits, harness: Harness) -> String {
    let fams: &[&str] = match harness {
        Harness::Claude => &kit_core::limits::FAMILIES,
        Harness::Antigravity => &kit_core::limits::AGY_FAMILIES,
    };
    let mut parts: Vec<String> = fams
        .iter()
        .map(|f| match l.models.get(*f) {
            Some(n) => format!("{f} {n}"),
            None => format!("{f} no limit"),
        })
        .collect();
    parts.push(match l.total {
        Some(n) => format!("total {n}"),
        None => "total no limit".into(),
    });
    parts.push(format!("ignore a running one after {} min", l.stale()));
    parts.join(", ")
}

/// Shows or changes the subagent limits, for the user or for this project only.
pub fn run_limits(cli: &Cli, a: &LimitsArgs) -> Result<(), KitError> {
    let eng = engine(cli)?;
    if a.project {
        guard_project(
            &eng,
            Target::Local,
            "run kanban-kit inside a project to set its own limits, or drop --project for the user's",
        )?;
    }
    let user_path = kit_core::limits::limits_path_for(&eng.env);
    let path = if a.project {
        kit_core::limits::project_limits_path_for(&eng.env)
    } else {
        user_path.clone()
    };
    // a project without its own file uses the user's limits, and starts its own from them
    let inherited = if a.project && !path.exists() {
        std::fs::read_to_string(&user_path)
            .ok()
            .and_then(|t| kit_core::limits::Limits::parse(&t).ok())
    } else {
        None
    };
    // --off and --recommended replace the whole file, so a broken one must not stop them.
    let replaces = a.off || a.recommended;
    let current = match std::fs::read_to_string(&path) {
        Ok(t) => match kit_core::limits::Limits::parse(&t) {
            Ok(l) => Some(l),
            Err(_) if replaces => None,
            Err(e) => {
                return Err(KitError::User(format!(
                    "{}: {e}; fix the file, or replace it with `kanban-kit limits --recommended` or remove it with `kanban-kit limits --off`",
                    path.display()
                )))
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(KitError::io(&path, e)),
    };
    let changes = a.opus.is_some()
        || a.sonnet.is_some()
        || a.haiku.is_some()
        || a.fable.is_some()
        || a.pro.is_some()
        || a.flash.is_some()
        || a.flash_lite.is_some()
        || a.total.is_some()
        || a.stale_minutes.is_some()
        || a.recommended
        || a.off;
    let mut docs = kit_core::plan::Docs::new(&eng.env, false);
    let installed = kit_core::install::installed(&mut docs)?
        .iter()
        .any(|(n, _, _)| n == "limit-agents");
    if !changes {
        let own = current.is_some() || !a.project;
        let shown = current.clone().or_else(|| inherited.clone());
        if cli.json {
            let l = shown.clone();
            let v = json!({
                "scope": if a.project { "project" } else { "user" },
                "path": path.display().to_string(),
                "own_file": own,
                "limits": l.as_ref().map(|l| serde_json::from_str::<serde_json::Value>(&l.to_json()).expect("json")),
                "hook_installed": installed,
                "running": kit_core::limits::running(&eng.env.home).into_iter().map(|(s, n)| json!({"session": s, "subagents": n})).collect::<Vec<_>>(),
            });
            println!("{}", serde_json::to_string_pretty(&v).expect("json"));
        } else {
            match (&shown, a.project, own) {
                (Some(l), true, true) => println!(
                    "limits (this project, {}): {}",
                    path.display(),
                    limits_line(l, eng.env.harness)
                ),
                (Some(l), true, false) => println!(
                    "limits: this project has none of its own, so the user's apply: {}",
                    limits_line(l, eng.env.harness)
                ),
                (None, true, false) => println!(
                    "limits: this project has none of its own and the user has none set (every spawn is allowed)"
                ),
                (Some(l), _, _) => println!("limits: {}", limits_line(l, eng.env.harness)),
                (None, _, _) => println!("limits: none set (every spawn is allowed)"),
            }
            let agent_flag = if eng.env.harness == Harness::Antigravity {
                "--agent antigravity "
            } else {
                ""
            };
            println!(
                "hook: {}",
                if installed {
                    format!("installed (kanban-kit {agent_flag}install limit-agents)")
                } else {
                    format!(
                        "not installed: run `kanban-kit {agent_flag}install limit-agents --scope user`"
                    )
                }
            );
        }
        return Ok(());
    }
    if a.off
        && (a.recommended
            || a.opus.is_some()
            || a.sonnet.is_some()
            || a.haiku.is_some()
            || a.fable.is_some()
            || a.pro.is_some()
            || a.flash.is_some()
            || a.flash_lite.is_some()
            || a.total.is_some()
            || a.stale_minutes.is_some())
    {
        return Err(KitError::User(
            "--off cannot be combined with other flags".into(),
        ));
    }
    let mut l = if a.recommended {
        kit_core::limits::Limits::recommended_for(eng.env.harness)
    } else {
        current.or(inherited).unwrap_or_default()
    };
    for (name, v) in [
        ("opus", &a.opus),
        ("sonnet", &a.sonnet),
        ("haiku", &a.haiku),
        ("fable", &a.fable),
        ("pro", &a.pro),
        ("flash", &a.flash),
        ("flash_lite", &a.flash_lite),
    ] {
        if let Some(v) = v {
            match limit_value(name, v)? {
                Some(n) => {
                    l.models.insert(name.to_string(), n);
                }
                None => {
                    l.models.remove(name);
                }
            }
        }
    }
    if let Some(t) = &a.total {
        l.total = limit_value("total", t)?;
    }
    if let Some(s) = a.stale_minutes {
        l.stale_minutes = Some(s);
    }
    l.validate().map_err(KitError::User)?;
    let op = if a.project {
        Op::ProjectLimits((!a.off).then_some(l))
    } else {
        Op::Limits((!a.off).then_some(l))
    };
    let before = cli.dry_run;
    run_ops(cli, &eng, &[op], "limits", "", "")?;
    if a.project && !a.off && !before && !cli.json {
        println!(
            "note: {} is in the project folder: commit it to share these limits, or add it to .gitignore",
            path.display()
        );
    }
    if !before && !installed && !a.off && !cli.json {
        let agent_flag = if eng.env.harness == Harness::Antigravity {
            "--agent antigravity "
        } else {
            ""
        };
        println!("note: the hook is not installed yet, so nothing is limited: kanban-kit {agent_flag}install limit-agents --scope user");
    }
    Ok(())
}

/// Lists CLAUDE.md, CLAUDE.local.md and AGENTS.md of the user and project, with sizes; read-only.
pub fn run_memory(cli: &Cli) -> Result<(), KitError> {
    let eng = engine(cli)?;
    let files = kit_core::memory::files(&eng.env);
    if cli.json {
        let v: Vec<serde_json::Value> = files
            .iter()
            .map(|f| {
                json!({
                    "path": f.path.display().to_string(), "scope": f.scope, "lines": f.lines,
                    "chars": f.chars, "est_tokens": f.est_tokens, "long": f.long,
                    "note": f.note,
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&v).expect("json"));
        return Ok(());
    }
    if files.is_empty() {
        match eng.env.harness {
            Harness::Claude => {
                println!("no CLAUDE.md found (looked in ~/.claude, the project and .claude)")
            }
            Harness::Antigravity => {
                println!("no GEMINI.md, AGENTS.md or rule files found (looked in ~/.gemini, ~/.gemini/config/rules, the project and .agents/rules)")
            }
        }
        return Ok(());
    }
    for f in &files {
        println!(
            "{}  {} lines, ~{} tokens (estimate)  {}",
            f.scope,
            f.lines,
            f.est_tokens,
            f.path.display()
        );
        if let Some(n) = f.note {
            println!("  note: {n}");
        }
        if f.long {
            println!(
                "  warning: over {} lines. It is loaded in every session. kanban-kit never edits it; consider moving rarely needed rules into a skill or a path-scoped rule file",
                kit_core::memory::LONG_LINES
            );
        }
    }
    println!(
        "total ~{} tokens (estimate, files {} reads only)",
        files
            .iter()
            .filter(|f| f.note.is_none())
            .map(|f| f.est_tokens)
            .sum::<u64>(),
        eng.env.harness.display_name()
    );
    println!("These files are read-only here: kanban-kit never writes them.");
    Ok(())
}

/// Removes one bundle and, for limit-agents, clears the session state it left behind.
pub fn run_uninstall(cli: &Cli, a: &UninstallArgs) -> Result<(), KitError> {
    let target = cli.target()?;
    let eng = engine(cli)?;
    guard_project(
        &eng,
        target,
        "run kanban-kit inside a project or use --scope user",
    )?;
    let op = Op::Uninstall(kit_core::Uninstall {
        bundle: a.bundle.clone(),
        target,
    });
    run_ops(cli, &eng, &[op], "uninstall", &a.bundle, "")?;
    if a.bundle == "limit-agents" && !cli.dry_run {
        let n = kit_core::limits::clear_state(&eng.env.home);
        if !cli.json {
            if n > 0 {
                println!("removed {n} session state file(s); limits.json is kept");
            }
            println!("sessions already open keep running the hook until they restart");
        }
    }
    Ok(())
}

/// Plans or applies operations, then prints the result as text, a diff or JSON.
pub(crate) fn run_ops(
    cli: &Cli,
    eng: &Engine,
    ops: &[Op],
    action: &str,
    bundle: &str,
    version: &str,
) -> Result<(), KitError> {
    let (plan, written) = if cli.dry_run {
        (eng.plan_ops(ops)?, Vec::new())
    } else {
        eng.apply_ops(ops)?
    };
    let backups: Vec<String> = written
        .iter()
        .filter_map(|w| w.backup.as_ref())
        .map(|b| b.display().to_string())
        .collect();
    let op_of = |f: &kit_core::FilePlan| {
        if f.remove {
            "remove"
        } else if f.old.is_none() {
            "create"
        } else {
            "update"
        }
    };
    if cli.json {
        let v = json!({
            "changed": plan.changed(),
            "dry_run": cli.dry_run,
            "action": action,
            "bundle": bundle,
            "version": if version.is_empty() { serde_json::Value::Null } else { json!(version) },
            "scope": cli.scope().as_str(),
            "files": plan.visible().map(|f| json!({"path": f.path.display().to_string(), "op": op_of(f), "diff": f.diff})).collect::<Vec<_>>(),
            "kept": plan.kept.iter().map(|k| json!({"path": k.path.display().to_string(), "reason": k.reason})).collect::<Vec<_>>(),
            "backups": backups,
            "notes": plan.notes,
        });
        println!("{}", serde_json::to_string_pretty(&v).expect("json"));
        return Ok(());
    }
    for n in &plan.notes {
        println!("{n}");
    }
    for f in plan.visible() {
        if cli.dry_run {
            println!("{}", f.diff);
        } else {
            println!("{} {}", op_of(f), f.path.display());
        }
    }
    for k in &plan.kept {
        println!("kept {}: {}", k.path.display(), k.reason);
    }
    for b in &backups {
        println!("backup: {b}");
    }
    if cli.dry_run {
        println!("(dry run: nothing was written)");
    }
    Ok(())
}

/// Name of the Kanban skill bundle (and of its skill).
pub const KANBAN_BUNDLE: &str = "kanban-ticket";

/// Switches this project to the Kanban skill (MCP optionally off) or back to the MCP server.
pub fn run_kanban(cli: &Cli, a: &KanbanArgs) -> Result<(), KitError> {
    let eng = engine(cli)?;
    if eng.env.harness == Harness::Antigravity {
        return run_kanban_antigravity(cli, &eng, a);
    }
    let target = cli.target()?;
    if target == Target::User {
        return Err(KitError::User(
            "MCP servers can only be switched per project: run this inside a project, without --scope user".into(),
        ));
    }
    guard_project(
        &eng,
        target,
        "run kanban-kit inside a project (an MCP server can only be switched per project)",
    )?;
    let mut docs = kit_core::plan::Docs::new(&eng.env, false);
    let installed = kit_core::install::installed(&mut docs)?
        .iter()
        .any(|(n, _, t)| n == KANBAN_BUNDLE && t == "user");
    let toggle = |kind: Kind, name: &str, enable: bool| {
        Op::Toggle(Change {
            kind,
            name: name.to_string(),
            enable,
            target,
        })
    };
    // A server the user does not have is never written into their config.
    let mcp_exists = eng
        .items(Scope::Project)?
        .iter()
        .any(|i| i.kind == Kind::Mcp && i.name == a.mcp_name);
    if !mcp_exists && a.mode == KanbanMode::Mcp {
        return Err(KitError::User(format!(
            "no MCP server named {:?} is configured for this project, so there is nothing to switch on; pass --mcp-name if it has another name",
            a.mcp_name
        )));
    }
    if a.mcp_off && a.mode != KanbanMode::Skill {
        return Err(KitError::User(
            "--mcp-off goes with `kanban skill`; to turn the MCP server off by itself use `kanban-kit disable mcp kanban`".into(),
        ));
    }
    let mcp_on = eng
        .items(Scope::Project)?
        .iter()
        .any(|i| i.kind == Kind::Mcp && i.name == a.mcp_name && i.enabled);
    let by_kit = kit_core::changes::mcp_turned_off_by_kit(&mut docs, &a.mcp_name)?;
    let mut ops: Vec<Op> = Vec::new();
    let mut mcp_note = String::new();
    match a.mode {
        KanbanMode::Skill => {
            if !installed {
                ops.push(Op::Install(kit_core::Install {
                    bundle: kit_core::bundles::find(KANBAN_BUNDLE)?,
                    target: Target::User,
                    adopt: false,
                    hook_binary: skill_binary(&None)?,
                }));
            }
            ops.push(toggle(Kind::Skill, KANBAN_BUNDLE, true));
            if a.mcp_off {
                if mcp_exists && !mcp_on {
                    mcp_note = format!(
                        "MCP server {:?} is already off: left as it is (`kanban mcp` turns it on only when kanban-kit is the one that turned it off).",
                        a.mcp_name
                    );
                } else if mcp_exists {
                    ops.push(Op::McpOffByKit(Change {
                        kind: Kind::Mcp,
                        name: a.mcp_name.clone(),
                        enable: false,
                        target,
                    }));
                    mcp_note = format!(
                        "MCP server {:?} is off: its typed tool schemas are not loaded (about 57,500 characters on board 5.6.0, measured; they were loaded when a tool was first used) and its instructions (about 9,700 characters) are gone from the start of a session; `kanban-kit kb tool NAME` shows a tool's arguments, and ai_run only works in runs the board started. Turn it back on with `kanban-kit kanban mcp`.",
                        a.mcp_name
                    );
                } else {
                    eprintln!(
                        "warning: no MCP server named {:?} is configured for this project, so --mcp-off had nothing to turn off (a server that comes from a plugin cannot be listed by kanban-kit; pass --mcp-name if it has another name)",
                        a.mcp_name
                    );
                }
            } else if mcp_exists {
                mcp_note = format!(
                    "MCP server {:?} is {}: left as it is (use --mcp-off to turn it off).",
                    a.mcp_name,
                    if mcp_on { "on" } else { "off" }
                );
            }
        }
        KanbanMode::Mcp => {
            if installed {
                ops.push(toggle(Kind::Skill, KANBAN_BUNDLE, false));
            }
            if mcp_exists && !mcp_on {
                if by_kit {
                    ops.push(Op::McpOnByKit(Change {
                        kind: Kind::Mcp,
                        name: a.mcp_name.clone(),
                        enable: true,
                        target,
                    }));
                    mcp_note = format!(
                        "MCP server {:?}: kanban-kit turned it on again (`kanban-kit list` shows where it stands; a server that another settings file still rejects stays rejected).",
                        a.mcp_name
                    );
                } else {
                    mcp_note = format!(
                        "MCP server {:?} was off before kanban-kit touched it, so it is left off: turn it on with `kanban-kit enable mcp {}`.",
                        a.mcp_name, a.mcp_name
                    );
                }
            } else if mcp_exists {
                if by_kit {
                    // It is on: a record that kanban-kit turned it off is stale.
                    ops.push(Op::McpForgetOff(a.mcp_name.clone()));
                }
                mcp_note = format!("MCP server {:?} is on.", a.mcp_name);
            }
        }
    }
    let action = match a.mode {
        KanbanMode::Skill => "kanban-skill",
        KanbanMode::Mcp => "kanban-mcp",
    };
    if installed {
        let edited = kit_core::install::edited_files(&mut docs, KANBAN_BUNDLE, Target::User)?;
        if !edited.is_empty() {
            let names: Vec<String> = edited.iter().map(|p| p.display().to_string()).collect();
            eprintln!(
                "note: {} no longer as installed (you changed it or it is gone); left as it is: {}",
                if edited.len() == 1 {
                    "a skill file is"
                } else {
                    "skill files are"
                },
                names.join(", ")
            );
        }
    }
    run_ops(cli, &eng, &ops, action, KANBAN_BUNDLE, "")?;
    if !cli.json && !cli.dry_run {
        println!(
            "Kanban: the kanban-ticket skill is {} in this project.{}",
            if a.mode == KanbanMode::Skill {
                "on"
            } else {
                "off"
            },
            if mcp_note.is_empty() {
                String::new()
            } else {
                format!(" {mcp_note}")
            }
        );
    }
    Ok(())
}

/// Antigravity path for `kanban skill [--mcp-off]` and `kanban mcp`.
fn run_kanban_antigravity(cli: &Cli, eng: &Engine, a: &KanbanArgs) -> Result<(), KitError> {
    if cli.shared {
        return Err(KitError::User(
            "Antigravity `kanban skill` / `kanban mcp` operates at user scope (~/.gemini/config/); drop --shared".into(),
        ));
    }
    if a.mcp_off && a.mode != KanbanMode::Skill {
        return Err(KitError::User(
            "--mcp-off goes with `kanban skill`; to turn the MCP server off by itself use `kanban-kit --agent antigravity disable mcp kanban --scope user`".into(),
        ));
    }
    let mut docs = kit_core::plan::Docs::new(&eng.env, false);
    let installed = kit_core::install::installed(&mut docs)?
        .iter()
        .any(|(n, _, t)| n == KANBAN_BUNDLE && t == "user");
    let items = eng.items(Scope::User)?;
    let mcp_exists = items
        .iter()
        .any(|i| i.kind == Kind::Mcp && i.name == a.mcp_name);
    if !mcp_exists && a.mode == KanbanMode::Mcp {
        return Err(KitError::User(format!(
            "no MCP server named {:?} is configured in {}; pass --mcp-name if it has another name",
            a.mcp_name,
            eng.env.agy_mcp_config().display()
        )));
    }
    let mcp_on = items
        .iter()
        .any(|i| i.kind == Kind::Mcp && i.name == a.mcp_name && i.enabled);
    let by_kit = kit_core::changes::mcp_turned_off_by_kit(&mut docs, &a.mcp_name)?;
    let mut ops: Vec<Op> = Vec::new();
    let mut mcp_note = String::new();
    match a.mode {
        KanbanMode::Skill => {
            if !installed {
                ops.push(Op::Install(kit_core::Install {
                    bundle: kit_core::bundles::find(KANBAN_BUNDLE)?,
                    target: Target::User,
                    adopt: false,
                    hook_binary: skill_binary(&None)?,
                }));
            }
            ops.push(Op::Toggle(Change {
                kind: Kind::Plugin,
                name: KANBAN_BUNDLE.to_string(),
                enable: true,
                target: Target::User,
            }));
            if a.mcp_off {
                if mcp_exists && !mcp_on {
                    mcp_note =
                        format!("MCP server {:?} is already off: left as it is.", a.mcp_name);
                } else if mcp_exists {
                    ops.push(Op::McpOffByKit(Change {
                        kind: Kind::Mcp,
                        name: a.mcp_name.clone(),
                        enable: false,
                        target: Target::User,
                    }));
                    mcp_note = format!(
                        "MCP server {:?} is disabled in {}. Turn it back on with `kanban-kit --agent antigravity kanban mcp`.",
                        a.mcp_name,
                        eng.env.agy_mcp_config().display()
                    );
                } else {
                    eprintln!(
                        "warning: no MCP server named {:?} is configured in {}, so --mcp-off had nothing to turn off",
                        a.mcp_name,
                        eng.env.agy_mcp_config().display()
                    );
                }
            } else if mcp_exists {
                mcp_note = format!(
                    "MCP server {:?} is {}: left as it is (use --mcp-off to turn it off).",
                    a.mcp_name,
                    if mcp_on { "on" } else { "off" }
                );
            }
        }
        KanbanMode::Mcp => {
            if installed {
                ops.push(Op::Toggle(Change {
                    kind: Kind::Plugin,
                    name: KANBAN_BUNDLE.to_string(),
                    enable: false,
                    target: Target::User,
                }));
            }
            if mcp_exists && !mcp_on {
                if by_kit {
                    ops.push(Op::McpOnByKit(Change {
                        kind: Kind::Mcp,
                        name: a.mcp_name.clone(),
                        enable: true,
                        target: Target::User,
                    }));
                    mcp_note = format!(
                        "MCP server {:?}: kanban-kit turned it on again in {}.",
                        a.mcp_name,
                        eng.env.agy_mcp_config().display()
                    );
                } else {
                    mcp_note = format!(
                        "MCP server {:?} was off before kanban-kit touched it, so it is left off: turn it on with `kanban-kit --agent antigravity enable mcp {} --scope user`.",
                        a.mcp_name, a.mcp_name
                    );
                }
            } else if mcp_exists {
                if by_kit {
                    ops.push(Op::McpForgetOff(a.mcp_name.clone()));
                }
                mcp_note = format!("MCP server {:?} is on.", a.mcp_name);
            }
        }
    }
    let action = match a.mode {
        KanbanMode::Skill => "kanban-skill",
        KanbanMode::Mcp => "kanban-mcp",
    };
    if installed {
        let edited = kit_core::install::edited_files(&mut docs, KANBAN_BUNDLE, Target::User)?;
        if !edited.is_empty() {
            let names: Vec<String> = edited.iter().map(|p| p.display().to_string()).collect();
            eprintln!(
                "note: {} no longer as installed (you changed it or it is gone); left as it is: {}",
                if edited.len() == 1 {
                    "a plugin file is"
                } else {
                    "plugin files are"
                },
                names.join(", ")
            );
        }
    }
    run_ops(cli, eng, &ops, action, KANBAN_BUNDLE, "")?;
    if !cli.json && !cli.dry_run {
        println!(
            "Kanban (Antigravity): the kanban-ticket plugin is {}.{}",
            if a.mode == KanbanMode::Skill {
                "on"
            } else {
                "off"
            },
            if mcp_note.is_empty() {
                String::new()
            } else {
                format!(" {mcp_note}")
            }
        );
    }
    Ok(())
}

// ---- subagents: model and deny list -----------------------------------------

/// Shows or changes one subagent's model and denied tools in the chosen scope.
pub fn run_agent(cli: &Cli, a: &AgentArgs) -> Result<(), KitError> {
    let target = cli.target()?;
    let eng = engine(cli)?;
    guard_project(
        &eng,
        target,
        "run kanban-kit inside a project or use --scope user",
    )?;
    if a.model.is_none() && a.deny.is_none() {
        let read_target = if target == Target::Local {
            Target::Shared // reading needs no git-ignore rule: the project's agents are in .claude/agents
        } else {
            target
        };
        let (m, d, p) = kit_core::agents::current(&eng.env, &a.name, read_target)?;
        if cli.json {
            let v = json!({"name": a.name, "model": m, "deny": d.clone().unwrap_or_default(), "file": p.display().to_string()});
            println!("{}", serde_json::to_string_pretty(&v).expect("json"));
        } else {
            println!(
                "{}: model={} deny={} file={}",
                a.name,
                m.unwrap_or_else(|| "(none: inherits)".into()),
                d.filter(|d| !d.is_empty())
                    .map(|d| d.join(", "))
                    .unwrap_or_else(|| "none".into()),
                p.display()
            );
        }
        return Ok(());
    }
    let model = a
        .model
        .as_ref()
        .map(|m| if m == "unset" { None } else { Some(m.clone()) });
    let deny = match &a.deny {
        None => None,
        Some(d) if d.trim() == "none" => Some(None),
        Some(d) => Some(Some(split_tools(d)?)),
    };
    let op = Op::Agent(kit_core::AgentEdit {
        name: a.name.clone(),
        target,
        model,
        deny,
    });
    run_ops(cli, &eng, &[op], "agent", &a.name, "")
}

/// Split a deny list at commas that are not inside parentheses (`Bash(git a,b:*)`).
fn split_tools(s: &str) -> Result<Vec<String>, KitError> {
    let mut out = Vec::new();
    let (mut depth, mut cur) = (0i32, String::new());
    for c in s.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if c == ',' && depth == 0 {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    out.push(cur);
    let out: Vec<String> = out
        .into_iter()
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .collect();
    if out.is_empty() {
        return Err(KitError::User(
            "the deny list is empty: name the tools (Edit, Write) or use `none` to remove the list"
                .into(),
        ));
    }
    Ok(out)
}

/// Shows, sets or removes CLAUDE_CODE_SUBAGENT_MODEL, the model of subagents that name none.
pub fn run_subagent_model(cli: &Cli, a: &SubagentModelArgs) -> Result<(), KitError> {
    let target = cli.target()?;
    let eng = engine(cli)?;
    if eng.env.harness == Harness::Antigravity {
        return Err(KitError::User(
            "`subagent-model` sets Claude Code's CLAUDE_CODE_SUBAGENT_MODEL env var; for Antigravity, set a subagent's model with `kanban-kit --agent antigravity agent <name> --model flash|pro|inherit`".into(),
        ));
    }
    guard_project(
        &eng,
        target,
        "run kanban-kit inside a project or use --scope user",
    )?;
    use kit_core::agents::{ENV_FORCE, ENV_MODEL};
    let Some(m) = &a.model else {
        let v = kit_core::changes::env_value(&eng.env, target, ENV_MODEL);
        let f = kit_core::changes::env_value(&eng.env, target, ENV_FORCE);
        if cli.json {
            println!(
                "{}",
                serde_json::to_string_pretty(
                    &json!({"model": v, "force": f.as_deref() == Some("1")})
                )
                .expect("json")
            );
        } else {
            println!(
                "subagent model: {}{}",
                v.unwrap_or_else(|| "(not set: each agent decides)".into()),
                if f.as_deref() == Some("1") {
                    " (forced)"
                } else {
                    ""
                }
            );
        }
        return Ok(());
    };
    if a.force && m == "unset" {
        return Err(KitError::User(
            "--force goes with a model, not with `unset`".into(),
        ));
    }
    let op = Op::SubagentModel(kit_core::SubagentModel {
        target,
        model: if m == "unset" { None } else { Some(m.clone()) },
        force: a.force,
    });
    run_ops(cli, &eng, &[op], "subagent-model", "", "")
}

/// Shows, sets or removes the percentage at which Claude Code auto-compacts, in one scope.
pub fn run_autocompact(cli: &Cli, a: &AutocompactArgs) -> Result<(), KitError> {
    use kit_core::autocompact::{self, ENV_PCT};
    let target = cli.target()?;
    let eng = engine(cli)?;
    if eng.env.harness == Harness::Antigravity {
        return Err(KitError::User(format!(
            "`autocompact` sets Claude Code's {ENV_PCT} env var; Antigravity has no such setting"
        )));
    }
    guard_project(
        &eng,
        target,
        "run kanban-kit inside a project or use --scope user",
    )?;
    let Some(p) = &a.percent else {
        show_autocompact(cli, &autocompact::read(&eng.env, target)?);
        return Ok(());
    };
    let percent = if p == "unset" {
        None
    } else {
        Some(autocompact::parse_percent(p)?)
    };
    let op = Op::AutoCompact(kit_core::AutoCompact { target, percent });
    run_ops(cli, &eng, &[op], "autocompact", "", "")
}

/// Prints what one scope says about auto-compaction, and what wins over it.
fn show_autocompact(cli: &Cli, s: &kit_core::autocompact::State) {
    use kit_core::autocompact::{self, DEFAULT_PERCENT};
    let percent = s
        .value
        .as_ref()
        .and_then(|v| v.as_str())
        .and_then(|v| v.parse::<u8>().ok())
        .filter(|p| (1..=100).contains(p));
    if cli.json {
        let file = |x: &Option<(std::path::PathBuf, serde_json::Value)>| {
            x.as_ref()
                .map(|(path, value)| json!({"path": path.display().to_string(), "value": value}))
        };
        let v = json!({
            "percent": percent,
            "value": s.value,
            "overridden_by": file(&s.overridden_by),
            "inherited": file(&s.inherited),
        });
        println!("{}", serde_json::to_string_pretty(&v).expect("json"));
        return;
    }
    match (&s.value, percent) {
        (_, Some(p)) => println!("autocompact: {p}% of the window"),
        (Some(v), None) => {
            println!("autocompact: {v} is not a percentage from 1 to 100 (a string such as \"68\")")
        }
        (None, _) => println!(
            "autocompact: not set here (`kanban-kit autocompact default` sets {DEFAULT_PERCENT}%)"
        ),
    }
    if let Some((path, value)) = &s.inherited {
        println!("note: {} sets {value}, which applies here", path.display());
    }
    if let Some((path, value)) = &s.overridden_by {
        println!("note: {}", autocompact::override_note(path, value));
    }
}

/// A byte count as text: plain bytes below 1 KB, else whole kilobytes.
fn human_bytes(n: u64) -> String {
    if n < 1024 {
        format!("{n} B")
    } else {
        format!("{} KB", n.div_ceil(1024))
    }
}

/// Checks the install records against the disk; with --fix, forgets records of gone projects.
pub fn run_doctor(cli: &Cli, a: &DoctorArgs) -> Result<(), KitError> {
    let eng = engine(cli)?;
    let r = kit_core::doctor::report(&eng.env)?;
    let orphans = r.orphans();
    let fixing = a.fix && orphans > 0;
    // with --json and a repair, the result of the repair is the one document printed
    if cli.json && !fixing {
        let recs: Vec<serde_json::Value> = r
            .records
            .iter()
            .map(|x| {
                json!({
                    "bundle": x.bundle, "version": x.version, "target": x.target,
                    "project": x.project, "orphan": x.orphan, "unreachable": x.unreachable,
                    "files": x.files, "files_missing": x.files_missing,
                })
            })
            .collect();
        let un: Vec<serde_json::Value> = r
            .unrecorded
            .iter()
            .map(|x| json!({"bundle": x.bundle, "target": x.target, "present": x.present, "total": x.total}))
            .collect();
        let v = json!({
            "manifest": r.manifest.display().to_string(),
            "records": recs, "orphans": orphans, "unrecorded": un,
            "setups": r.setups.iter().map(|x| json!({"id": x.id, "version": x.version, "problems": x.problems})).collect::<Vec<_>>(),
            "unfinished_installs": r.unfinished.iter().map(|(id, at)| json!({"id": id, "started": at})).collect::<Vec<_>>(),
            "job_problems": r.job_problems,
            "stray_regions": r.stray_regions,
            "backups": {"dir": r.backups.dir.display().to_string(), "count": r.backups.count, "bytes": r.backups.bytes},
        });
        println!("{}", serde_json::to_string_pretty(&v).expect("json"));
    } else if !cli.json {
        println!("Installed by kanban-kit ({}):", r.manifest.display());
        if r.records.is_empty() {
            println!("  nothing");
        }
        for x in &r.records {
            let place = if x.project.is_empty() {
                "user".to_string()
            } else {
                format!("project {}", x.project)
            };
            let state = if x.orphan {
                "the project folder is gone".to_string()
            } else if x.unreachable {
                "the project folder cannot be reached (a drive that is not connected, no permission, or files still there); kept".to_string()
            } else if x.files_missing > 0 {
                format!("{} of {} files missing on disk", x.files_missing, x.files)
            } else {
                "ok".to_string()
            };
            println!("  {} {}  {place}  {state}", x.bundle, x.version);
        }
        if !r.unrecorded.is_empty() {
            println!("Identical to a bundle but with no install record here (an interrupted install, a copy, or files committed by someone else). To let kanban-kit manage them:");
            let agent_flag = if eng.env.harness == Harness::Antigravity {
                "--agent antigravity "
            } else {
                ""
            };
            for u in &r.unrecorded {
                println!(
                    "  {} at {} scope: {} of {} found; kanban-kit {agent_flag}install {} --scope {} --adopt",
                    u.bundle,
                    u.target,
                    u.present,
                    u.total,
                    u.bundle,
                    match u.target {
                        "user" => "user",
                        "shared" => "project --shared",
                        _ => "project",
                    }
                );
            }
        }
        for x in &r.setups {
            if x.problems.is_empty() {
                println!("  setup {} {}  ok", x.id, x.version);
            } else {
                println!("  setup {} {}  does not match its record:", x.id, x.version);
                for p in &x.problems {
                    println!("    {p}");
                }
            }
        }
        for (id, at) in &r.unfinished {
            println!(
                "Unfinished install or update of setup {id} (started {at}): `kanban-kit setups install FILE --yes` (`setups update FILE --yes` for an update) finishes it, `kanban-kit setups remove {id} --yes` takes back what it wrote."
            );
        }
        for p in &r.job_problems {
            println!("Job problem: {p}");
        }
        for p in &r.stray_regions {
            println!("Unowned region: {p}");
        }
        println!(
            "Backups: {} file(s), {} in {} (the newest {} of each config file are kept)",
            r.backups.count,
            human_bytes(r.backups.bytes),
            r.backups.dir.display(),
            kit_core::plan::MAX_BACKUPS_PER_FILE
        );
        if orphans > 0 && !a.fix {
            println!(
                "{orphans} record(s) belong to a project folder that is gone: `kanban-kit doctor --fix` forgets them (nothing else is touched; the old manifest is kept as a backup)."
            );
        } else if orphans == 0
            && r.unrecorded.is_empty()
            && r.unfinished.is_empty()
            && r.job_problems.is_empty()
            && r.stray_regions.is_empty()
            && r.setups.iter().all(|x| x.problems.is_empty())
        {
            println!("Nothing to fix.");
        }
    }
    if a.fix {
        if orphans == 0 {
            if !cli.json {
                println!(
                    "--fix: no record belongs to a project that is surely gone, nothing to forget."
                );
            }
            return Ok(());
        }
        run_ops(cli, &eng, &[Op::ForgetOrphans], "doctor", "", "")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_folder_inside_the_temp_folder_is_a_temp_folder_and_the_home_folder_is_not() {
        let d = tempfile::tempdir().unwrap();
        assert!(
            super::in_temp_folder(d.path()),
            "temp_dir {:?}, folder {:?}, canonical {:?}",
            std::env::temp_dir(),
            d.path(),
            d.path().canonicalize()
        );
        let home = kit_core::paths::home_dir().unwrap();
        // the real home folder (a developer's machine or a CI runner) is never a temp folder,
        // unless the temp folder was put there on purpose
        if !std::env::temp_dir().starts_with(&home) {
            assert!(!super::in_temp_folder(&home), "{home:?}");
        }
    }
}
