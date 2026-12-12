use clap::{Args, Parser, Subcommand, ValueEnum};
use kit_core::changes::ALL_CONNECTORS;
use kit_core::context::{self, Report, WhatIf};
use kit_core::{Change, Engine, Env, Item, Kind, KitError, Scope, Target};
use serde_json::json;
use std::collections::BTreeMap;

#[derive(Parser)]
#[command(
    name = "kanban-kit",
    version,
    about = "Turn Claude Code plugins, MCP servers, skills, agents and desktop-app tools on or off, per user or per project"
)]
pub struct Cli {
    /// user = ~/.claude/settings.json; project = <repo>/.claude/settings.local.json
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
    #[command(subcommand)]
    pub cmd: Option<Cmd>,
}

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
    Tui,
}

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

#[derive(Clone, Copy, ValueEnum)]
pub enum ScopeArg {
    User,
    Project,
}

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
        }
    }
}

impl Cli {
    pub fn scope(&self) -> Scope {
        match self.scope {
            ScopeArg::User => Scope::User,
            ScopeArg::Project => Scope::Project,
        }
    }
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

pub fn engine(cli: &Cli) -> Result<Engine, KitError> {
    let mut e = Engine::new(Env::detect()?);
    e.reformat = cli.reformat;
    Ok(e)
}

pub fn tok(item: &Item) -> String {
    format!("~{} tokens (estimate)", item.est_tokens)
}

pub fn total(items: &[Item]) -> u64 {
    items
        .iter()
        .filter(|i| i.enabled)
        .map(|i| i.est_tokens)
        .sum()
}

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
    }
    println!(
        "\nTotal of what is enabled: ~{} tokens (estimate)",
        total(&items)
    );
    Ok(())
}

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
    let files: Vec<_> = match cli.scope() {
        Scope::User => vec![eng.env.user_settings(), eng.env.claude_json()],
        Scope::Project => vec![
            eng.env.local_settings(),
            eng.env.shared_settings(),
            eng.env.user_settings(),
            eng.env.claude_json(),
        ],
    };
    if cli.json {
        let v = json!({
            "scope": cli.scope().as_str(),
            "est_tokens_total": total(&items),
            "counts": counts.iter().map(|(k, (e, d))| (k.clone(), json!({"enabled": e, "disabled": d}))).collect::<serde_json::Map<_, _>>(),
            "files": files.iter().map(|f| json!({"path": f.display().to_string(), "exists": f.exists()})).collect::<Vec<_>>(),
            "items": items,
        });
        println!("{}", serde_json::to_string_pretty(&v).expect("json"));
        return Ok(());
    }
    println!("Scope: {}", cli.scope().as_str());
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
    if kind == Kind::Tool {
        if let Ok(items) = kit_core::items::load(&eng, cli.scope()) {
            if !items.iter().any(|i| i.kind == Kind::Tool && i.name == name) {
                eprintln!("warning: no built-in tool named {name:?} appears in your recent sessions (names are case-sensitive, e.g. Artifact); the rule may do nothing");
            }
        }
    }
    let (plan, written) = if cli.dry_run {
        (eng.plan(&[ch])?, Vec::new())
    } else {
        eng.apply(&[ch])?
    };
    if !cli.dry_run
        && plan.files.iter().any(|f| f.path == eng.env.claude_json())
        && claude_running()
    {
        eprintln!("warning: a claude process is running; it rewrites ~/.claude.json itself and may undo this change. Restart it, or check with `claude mcp list`");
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

fn parse_what(list: &[String], enable: bool, out: &mut Vec<WhatIf>) -> Result<(), KitError> {
    for raw in list {
        let (k, n) = raw
            .split_once(':')
            .ok_or_else(|| KitError::User(format!("expected KIND:NAME, got {raw:?}")))?;
        let kind = KindArg::from_str(k, false).map_err(|_| {
            KitError::User(format!(
                "unknown kind: {k} (expected plugin|mcp|skill|agent|connector|desktop)"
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
