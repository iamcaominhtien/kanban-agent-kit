use crate::cli::{engine, Cli};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use kit_core::context::{self, Calibration, WhatIf, WINDOWS};
use kit_core::{Change, Engine, Item, Kind, KitError, Op, Scope, Target};
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, Borders, Cell, Clear, Paragraph, Row, Table, TableState, Tabs, Wrap,
};
use ratatui::{Frame, Terminal};
use std::collections::BTreeMap;

pub const TABS: [&str; 8] = [
    "Plugins",
    "MCP",
    "Skills",
    "Agents",
    "Desktop tools",
    "Built-in tools",
    "Limits",
    "Bundles",
];

/// The tab names for a narrow terminal (80 columns).
const TABS_SHORT: [&str; 8] = [
    "Plugins", "MCP", "Skills", "Agents", "Desktop", "Built-in", "Limits", "Bundles",
];

fn tab_kinds(tab: usize) -> &'static [Kind] {
    match tab {
        0 => &[Kind::Plugin],
        1 => &[Kind::Mcp, Kind::Connector],
        2 => &[Kind::Skill],
        3 => &[Kind::Agent],
        4 => &[Kind::Desktop],
        6 | 7 => &[],
        _ => &[Kind::Tool],
    }
}

/// Last two path components, so the file name stays visible in a narrow terminal.
fn short(src: &str) -> String {
    if src == "(not enabled in any file)" {
        return "not set".to_string();
    }
    if !src.starts_with('/') {
        return src.to_string();
    }
    let parts: Vec<&str> = src.rsplit('/').take(2).collect();
    format!("{}/{}", parts[1], parts[0])
}

fn source_mark(s: &str) -> &'static str {
    match s {
        "measured" => "m",
        "frontmatter" => "f",
        "research" => "r",
        _ => "?",
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Mode {
    List,
    Preview(String),
    ConfirmQuit,
    Message(String),
    /// Typing a filter; Enter applies it, Esc clears it.
    Filter(String),
    /// Typing the tools one agent may not use; Enter stages, Esc cancels, `none` clears.
    Deny(String),
    Help,
}

/// What the user staged for one agent file (nothing is written before the diff is confirmed).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AgentPending {
    pub model: Option<Option<String>>,
    pub deny: Option<Option<Vec<String>>>,
}

const MODEL_CYCLE: [Option<&str>; 4] = [None, Some("haiku"), Some("sonnet"), Some("opus")];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Tokens,
    Name,
}

#[derive(Debug, PartialEq)]
pub enum Action {
    None,
    Quit,
    /// Ctrl+C: leave without writing, exit code 130.
    Interrupt,
}

pub struct App {
    pub engine: Engine,
    pub scope: Scope,
    pub tab: usize,
    pub sel: [usize; 8],
    pub mode: Mode,
    pub sort: Sort,
    pub filter: String,
    /// Desired state per (scope, kind, name); only entries that differ from disk are kept.
    pub pending: BTreeMap<(Scope, Kind, String), bool>,
    /// Staged model / deny-list edits of agent files, per (scope, agent name).
    pub agent_edits: BTreeMap<(Scope, String), AgentPending>,
    /// Staged change of the forced subagent model: Some(None) = off, Some(Some(m)) = force m.
    pub force_model: Option<Option<String>>,
    /// Staged `limits.json` (the whole file as it will be).
    pub limits_edit: Option<kit_core::limits::Limits>,
    /// Staged installs and removals of bundles, per (scope, bundle name): the operation to run.
    bundle_ops: BTreeMap<(Scope, String), Op>,
    /// What each hook binary answered to `--version` (probed once per path, cleared after a write).
    binary_status: BTreeMap<std::path::PathBuf, String>,
    cache: BTreeMap<Scope, Vec<Item>>,
    cal: Calibration,
    pub error: Option<String>,
    /// Show the diff but never write (from --dry-run).
    pub dry_run: bool,
    /// With project scope, write the committed .claude/settings.json (from --shared).
    pub shared: bool,
    previewed: String,
    table_state: TableState,
    /// Rows visible in the table at the last draw (PageUp/PageDown step).
    page: usize,
    /// MCP servers whose staged "off" came from `K`: kanban-kit records that it turned them off.
    kanban_off: std::collections::BTreeSet<(Scope, String)>,
    /// Name of the Kanban MCP server that `K` switches (from `tui --mcp-name`).
    pub kanban_mcp: String,
}

impl App {
    pub fn new(engine: Engine, scope: Scope) -> App {
        let cal = Calibration::load(&engine.env);
        App {
            engine,
            scope,
            tab: 0,
            sel: [0; 8],
            mode: Mode::List,
            sort: Sort::Tokens,
            filter: String::new(),
            pending: BTreeMap::new(),
            agent_edits: BTreeMap::new(),
            force_model: None,
            limits_edit: None,
            bundle_ops: BTreeMap::new(),
            binary_status: BTreeMap::new(),
            cache: BTreeMap::new(),
            cal,
            error: None,
            dry_run: false,
            shared: false,
            previewed: String::new(),
            table_state: TableState::default(),
            page: 10,
            kanban_mcp: "kanban".into(),
            kanban_off: Default::default(),
        }
    }

    fn items(&mut self, scope: Scope) -> &Vec<Item> {
        if !self.cache.contains_key(&scope) {
            match kit_core::items::load_with(&self.engine, scope, &self.cal) {
                Ok(v) => {
                    self.cache.insert(scope, v);
                }
                Err(e) => {
                    self.error = Some(e.to_string());
                    self.cache.insert(scope, Vec::new());
                }
            }
        }
        &self.cache[&scope]
    }

    /// Rows of the current tab after the filter and the sort.
    pub fn visible(&mut self) -> Vec<Item> {
        let kinds = tab_kinds(self.tab);
        let s = self.scope;
        let f = self.filter.to_lowercase();
        let mut v: Vec<Item> = self
            .items(s)
            .iter()
            .filter(|i| kinds.contains(&i.kind))
            .filter(|i| {
                f.is_empty()
                    || i.name.to_lowercase().contains(&f)
                    || i.source.to_lowercase().contains(&f)
            })
            .cloned()
            .collect();
        match self.sort {
            Sort::Tokens => v.sort_by(|a, b| {
                b.est_tokens
                    .cmp(&a.est_tokens)
                    .then_with(|| a.name.cmp(&b.name))
            }),
            Sort::Name => v.sort_by(|a, b| a.name.cmp(&b.name)),
        }
        v
    }

    fn total_in_tab(&mut self) -> usize {
        let kinds = tab_kinds(self.tab);
        let s = self.scope;
        self.items(s)
            .iter()
            .filter(|i| kinds.contains(&i.kind))
            .count()
    }

    pub fn effective(&self, scope: Scope, i: &Item) -> bool {
        *self
            .pending
            .get(&(scope, i.kind, i.name.clone()))
            .unwrap_or(&i.enabled)
    }

    pub fn total_tokens(&mut self) -> u64 {
        let s = self.scope;
        let items = self.items(s).clone();
        items
            .iter()
            .filter(|i| self.effective(s, i))
            .map(|i| i.est_tokens)
            .sum()
    }

    pub fn pending_count(&self) -> usize {
        self.pending.len()
            + self.agent_edits.len()
            + usize::from(self.force_model.is_some())
            + usize::from(self.limits_edit.is_some())
            + self.bundle_ops.len()
    }

    fn target_of(&self, scope: Scope) -> Target {
        if scope == Scope::User {
            Target::User
        } else if self.shared {
            Target::Shared
        } else {
            Target::Local
        }
    }

    /// The agent under the cursor, or a message why there is none.
    fn current_agent(&mut self) -> Option<String> {
        if self.tab != 3 {
            return None;
        }
        let vis = self.visible();
        let item = vis.get(self.sel[3])?;
        Some(item.name.clone())
    }

    /// (model, deny) of an agent as it would be after the staged edits.
    pub fn agent_state(&self, name: &str) -> Option<(Option<String>, Option<Vec<String>>)> {
        let t = self.target_of(self.scope);
        let (mut m, mut d, _) = kit_core::agents::current(&self.engine.env, name, t).ok()?;
        if let Some(e) = self.agent_edits.get(&(self.scope, name.to_string())) {
            if let Some(x) = &e.model {
                m = x.clone();
            }
            if let Some(x) = &e.deny {
                d = x.clone();
            }
        }
        Some((m, d))
    }

    /// `m`: next model for the agent under the cursor (inherit, haiku, sonnet, opus).
    fn cycle_agent_model(&mut self) {
        let Some(name) = self.current_agent() else {
            return;
        };
        let Some((cur, _)) = self.agent_state(&name) else {
            self.mode = Mode::Message(format!(
                "{name}: no agent file of yours in this scope (plugin agents cannot be edited here); with project scope the file must be in .claude/agents and --shared is needed"
            ));
            return;
        };
        let pos = MODEL_CYCLE
            .iter()
            .position(|c| c.map(String::from) == cur)
            .map(|p| (p + 1) % MODEL_CYCLE.len())
            .unwrap_or(0);
        let want = MODEL_CYCLE[pos].map(String::from);
        let disk = kit_core::agents::current(&self.engine.env, &name, self.target_of(self.scope))
            .ok()
            .map(|c| c.0);
        let key = (self.scope, name);
        let e = self.agent_edits.entry(key.clone()).or_default();
        e.model = (disk.as_ref() != Some(&want)).then_some(want);
        if *e == AgentPending::default() {
            self.agent_edits.remove(&key);
        }
    }

    fn stage_deny(&mut self, name: &str, text: &str) {
        let t = text.trim();
        let want: Option<Vec<String>> = if t.is_empty() || t == "none" {
            None
        } else {
            let mut v = Vec::new();
            let (mut depth, mut cur) = (0i32, String::new());
            for c in t.chars() {
                match c {
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ => {}
                }
                if c == ',' && depth == 0 {
                    v.push(std::mem::take(&mut cur));
                } else {
                    cur.push(c);
                }
            }
            v.push(cur);
            Some(
                v.into_iter()
                    .map(|x| x.trim().to_string())
                    .filter(|x| !x.is_empty())
                    .collect(),
            )
        };
        let disk = kit_core::agents::current(&self.engine.env, name, self.target_of(self.scope))
            .ok()
            .map(|c| c.1)
            .unwrap_or(None);
        let same = disk.clone().filter(|d| !d.is_empty()) == want.clone().filter(|d| !d.is_empty());
        let key = (self.scope, name.to_string());
        let e = self.agent_edits.entry(key.clone()).or_default();
        e.deny = (!same).then_some(want);
        if *e == AgentPending::default() {
            self.agent_edits.remove(&key);
        }
    }

    fn limits_disk(&self) -> kit_core::limits::Limits {
        std::fs::read_to_string(kit_core::limits::limits_path(&self.engine.env.home))
            .ok()
            .and_then(|t| kit_core::limits::Limits::parse(&t).ok())
            .unwrap_or_default()
    }

    /// The limits as they would be after the staged change.
    pub fn limits_now(&self) -> kit_core::limits::Limits {
        self.limits_edit
            .clone()
            .unwrap_or_else(|| self.limits_disk())
    }

    /// Rows of the Limits tab: opus, sonnet, haiku, fable, total, stale minutes.
    const LIMIT_ROWS: usize = 6;

    /// The file exists but cannot be read as limits.
    fn limits_broken(&self) -> bool {
        std::fs::read_to_string(kit_core::limits::limits_path(&self.engine.env.home))
            .map(|t| kit_core::limits::Limits::parse(&t).is_err())
            .unwrap_or(false)
    }

    fn limits_adjust(&mut self, key: char) {
        if self.limits_broken() && key != 'r' {
            self.mode = Mode::Message(
                "limits.json cannot be read, so every spawn is allowed now. Press r to replace it with the recommended limits, or fix it by hand".into(),
            );
            return;
        }
        let mut l = self.limits_now();
        let row = self.sel[6];
        let fam = ["opus", "sonnet", "haiku", "fable"].get(row).copied();
        let cur: Option<u32> = match (fam, row) {
            (Some(f), _) => l.models.get(f).copied(),
            (None, 4) => l.total,
            _ => Some(l.stale() as u32),
        };
        let next: Option<u32> = match key {
            'r' => {
                l = kit_core::limits::Limits::recommended();
                cur
            }
            'x' => None,
            '+' => Some(match cur {
                None => 1, // 0 would mean "not allowed": reach it with `-`
                // (stale row: always a number)
                Some(n) if row == 5 => (n + 5).min(1440),
                Some(n) => (n + 1).min(100),
            }),
            _ => match cur {
                None => None,
                Some(n) if row == 5 => Some(n.saturating_sub(5).max(5)),
                Some(0) => None,
                Some(n) => Some(n - 1),
            },
        };
        if key != 'r' {
            match (fam, row) {
                (Some(f), _) => match next {
                    Some(n) => {
                        l.models.insert(f.to_string(), n);
                    }
                    None => {
                        l.models.remove(f);
                    }
                },
                (None, 4) => l.total = next,
                _ => {
                    l.stale_minutes = next.map(u64::from).filter(|s| *s != 60);
                }
            }
        }
        self.limits_edit = (l != self.limits_disk()).then_some(l);
    }

    /// `F`: next forced subagent model (off, haiku, sonnet, opus).
    fn cycle_force(&mut self) {
        let t = self.target_of(self.scope);
        let model = kit_core::changes::env_value(&self.engine.env, t, kit_core::agents::ENV_MODEL);
        let forced = kit_core::changes::env_value(&self.engine.env, t, kit_core::agents::ENV_FORCE)
            .as_deref()
            == Some("1");
        let disk: Option<String> = if forced { model } else { None };
        let cur = self.force_model.clone().unwrap_or(disk.clone());
        let order = [None, Some("haiku"), Some("sonnet"), Some("opus")];
        let pos = order
            .iter()
            .position(|c| c.map(String::from) == cur)
            .map(|p| (p + 1) % order.len())
            .unwrap_or(0);
        let want = order[pos].map(String::from);
        self.force_model = (want != disk).then_some(want);
    }

    /// (now, after) start-of-session context for the current scope.
    pub fn context_now_after(&mut self) -> (context::Snapshot, Option<context::Snapshot>, String) {
        let s = self.scope;
        let items = self.items(s).clone();
        let (now, method) = context::baseline(
            &items,
            &self.cal,
            context::desktop_app_present(&self.engine.env),
        );
        let what: Vec<WhatIf> = self
            .pending
            .iter()
            .filter(|((sc, _, _), _)| *sc == s)
            .map(|((_, k, n), e)| WhatIf {
                kind: *k,
                name: n.clone(),
                enable: *e,
            })
            .collect();
        let d = context::delta(&items, &what).unwrap_or(0);
        let after =
            (!what.is_empty()).then(|| context::snapshot((now as i64 + d).max(0) as u64, &WINDOWS));
        (context::snapshot(now, &WINDOWS), after, method)
    }

    /// Rows of the current tab: settings rows, bundles, or the filtered items.
    fn row_count(&mut self) -> usize {
        match self.tab {
            6 => Self::LIMIT_ROWS,
            7 => kit_core::bundles::all().map(|b| b.len()).unwrap_or(0),
            _ => self.visible().len(),
        }
    }

    /// The version of a bundle installed in this scope, if it is.
    fn bundle_version(&self, scope: Scope, name: &str) -> Option<String> {
        let target = kit_core::install::target_str(self.target_of(scope));
        let mut docs = kit_core::plan::Docs::new(&self.engine.env, false);
        kit_core::install::installed(&mut docs)
            .ok()?
            .into_iter()
            .find(|(n, _, t)| n == name && t == target)
            .map(|(_, v, _)| v)
    }

    /// What the binary a hook runs reports: its version, whether it is this TUI's version,
    /// or why it cannot be used. Probed once per path.
    fn binary_state(&mut self, bin: &std::path::Path) -> String {
        if let Some(s) = self.binary_status.get(bin) {
            return s.clone();
        }
        let mine = env!("CARGO_PKG_VERSION");
        let s = match std::process::Command::new(bin)
            .arg("--version")
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
        {
            Err(_) => "MISSING or not runnable: U reinstalls with this binary".to_string(),
            Ok(o) => {
                let out = String::from_utf8_lossy(&o.stdout).trim().to_string();
                match out.strip_prefix("kanban-kit ") {
                    Some(v) if v == mine => format!("(kanban-kit {v}, same as this one)"),
                    Some(v) => format!(
                        "(kanban-kit {v}, this one is {mine}: U reinstalls with the binary on PATH)"
                    ),
                    None => "is not kanban-kit: U reinstalls".to_string(),
                }
            }
        };
        self.binary_status.insert(bin.to_path_buf(), s.clone());
        s
    }

    /// Stage the install (or upgrade) of the bundle under the cursor, or say why not.
    fn stage_bundle_install(&mut self, b: &kit_core::Bundle) {
        let scope = self.scope;
        let target = self.target_of(scope);
        if target == Target::Local && !b.files.is_empty() {
            self.mode = Mode::Message(format!(
                "{}: skills, agents and rules go in the committed .claude/ folder: start with --shared, or press u for user scope",
                b.name
            ));
            return;
        }
        match crate::cli::install_op(b.clone(), target, false, &None) {
            Ok(op) => {
                self.bundle_ops.insert((scope, b.name.clone()), op);
            }
            Err(e) => self.mode = Mode::Message(format!("not staged: {e}")),
        }
    }

    /// Space on the Bundles tab: stage an install, or a removal when it is installed here.
    fn toggle_bundle(&mut self, upgrade: bool) {
        let bundles = match kit_core::bundles::all() {
            Ok(b) => b,
            Err(e) => {
                self.mode = Mode::Message(format!("error: {e}"));
                return;
            }
        };
        let Some(b) = bundles.get(self.sel[7]) else {
            return;
        };
        let scope = self.scope;
        let key = (scope, b.name.clone());
        if self.bundle_ops.remove(&key).is_some() {
            return;
        }
        let have = self.bundle_version(scope, &b.name);
        if have.is_some() && !upgrade {
            self.bundle_ops.insert(
                key,
                Op::Uninstall(kit_core::Uninstall {
                    bundle: b.name.clone(),
                    target: self.target_of(scope),
                }),
            );
        } else if have.is_none() && upgrade {
            self.mode = Mode::Message(format!(
                "{} is not installed here: space installs it",
                b.name
            ));
        } else {
            self.stage_bundle_install(b);
        }
    }

    fn clamp(&mut self) {
        let n = self.row_count();
        self.sel[self.tab] = if n == 0 {
            0
        } else {
            self.sel[self.tab].min(n - 1)
        };
    }

    fn toggle(&mut self) {
        if self.tab == 7 {
            self.toggle_bundle(false);
            return;
        }
        let vis = self.visible();
        let Some(item) = vis.get(self.sel[self.tab]) else {
            return;
        };
        if item.controllable == "no" {
            self.mode = Mode::Message(format!(
                "{} cannot be changed at this scope: {}",
                item.name,
                item.note.clone().unwrap_or_default()
            ));
            return;
        }
        let key = (self.scope, item.kind, item.name.clone());
        let now = self.effective(self.scope, item);
        if now != item.enabled {
            self.pending.remove(&key);
        } else {
            self.pending.insert(key, !now);
        }
    }

    /// Stage a desired state for one row (nothing staged when it already is that state).
    fn stage(&mut self, scope: Scope, item: &Item, enable: bool) {
        let key = (scope, item.kind, item.name.clone());
        if enable == item.enabled {
            self.pending.remove(&key);
        } else {
            self.pending.insert(key, enable);
        }
    }

    /// `K`: step through the three ways to work the board: both the MCP server and the skill on,
    /// the skill only (the typed schemas are not loaded), the MCP server only.
    fn kanban_switch(&mut self) {
        let s = self.scope;
        let items = self.items(s).clone();
        let name = self.kanban_mcp.clone();
        let mcp = items.iter().find(|i| i.kind == Kind::Mcp && i.name == name);
        let skill = items
            .iter()
            .find(|i| i.kind == Kind::Skill && i.name == "kanban-ticket");
        let (Some(m), Some(sk)) = (mcp, skill) else {
            self.mode = Mode::Message(format!(
                "needs both the MCP server `{name}` and the skill `kanban-ticket` in this scope: install the skill with `kanban-kit install kanban-ticket --scope user`, and use project scope for the MCP server (`kanban-kit tui --mcp-name NAME` if it has another name; a server that comes from a plugin cannot be listed)"
            ));
            return;
        };
        if m.controllable == "no" || sk.controllable == "no" {
            self.mode = Mode::Message(format!(
                "cannot switch at this scope: {}",
                m.note
                    .clone()
                    .or_else(|| sk.note.clone())
                    .unwrap_or_default()
            ));
            return;
        }
        let (m_on, sk_on) = (self.effective(s, m), self.effective(s, sk));
        // both -> skill only -> MCP only -> both
        let (want_m, want_sk) = match (m_on, sk_on) {
            (true, true) => (false, true),
            (false, true) => (true, false),
            _ => (true, true),
        };
        let (m, sk) = (m.clone(), sk.clone());
        self.stage(s, &m, want_m);
        self.stage(s, &sk, want_sk);
        if !want_m && m_on {
            self.kanban_off.insert((s, m.name.clone()));
        } else {
            self.kanban_off.remove(&(s, m.name.clone()));
        }
    }

    fn changes(&mut self) -> Vec<Change> {
        let pend: Vec<_> = self.pending.iter().map(|(k, v)| (k.clone(), *v)).collect();
        pend.into_iter()
            .map(|((scope, kind, name), enable)| {
                let target = if scope == Scope::User {
                    Target::User
                } else if self.shared {
                    Target::Shared
                } else {
                    Target::Local
                };
                Change {
                    kind,
                    name,
                    enable,
                    target,
                }
            })
            .collect()
    }

    fn ops(&mut self) -> Vec<Op> {
        let kanban_off = self.kanban_off.clone();
        let scope_of = |t: Target| {
            if t == Target::User {
                Scope::User
            } else {
                Scope::Project
            }
        };
        let mut ops: Vec<Op> = self
            .changes()
            .into_iter()
            .map(|c| {
                if c.kind == Kind::Mcp
                    && !c.enable
                    && kanban_off.contains(&(scope_of(c.target), c.name.clone()))
                {
                    Op::McpOffByKit(c)
                } else if c.kind == Kind::Mcp && c.enable && c.name == self.kanban_mcp {
                    Op::McpOnByKit(c)
                } else {
                    Op::Toggle(c)
                }
            })
            .collect();
        for ((scope, name), e) in &self.agent_edits {
            ops.push(Op::Agent(kit_core::AgentEdit {
                name: name.clone(),
                target: self.target_of(*scope),
                model: e.model.clone(),
                deny: e.deny.clone(),
            }));
        }
        if let Some(l) = &self.limits_edit {
            ops.push(Op::Limits(Some(l.clone())));
        }
        ops.extend(self.bundle_ops.values().cloned());
        if let Some(f) = &self.force_model {
            let target = self.target_of(self.scope);
            // "off" drops the force flag only: the model itself stays as it is
            let model = f.clone().or_else(|| {
                kit_core::changes::env_value(&self.engine.env, target, kit_core::agents::ENV_MODEL)
            });
            ops.push(Op::SubagentModel(kit_core::SubagentModel {
                target,
                model,
                force: f.is_some(),
            }));
        }
        ops
    }

    fn plan_text(plan: &kit_core::Plan) -> String {
        let mut s = String::new();
        for n in &plan.notes {
            s.push_str(n);
            s.push('\n');
        }
        for f in &plan.files {
            s.push_str(&f.diff);
            s.push('\n');
        }
        if plan.files.is_empty() {
            s.push_str("no file would change\n");
        }
        s
    }

    fn preview(&mut self) {
        let ops = self.ops();
        if ops.is_empty() {
            self.mode = Mode::Message("nothing to apply".into());
            return;
        }
        match self.engine.plan_ops(&ops) {
            Ok(plan) => {
                let text = Self::plan_text(&plan);
                self.previewed = text.clone();
                self.mode = Mode::Preview(text);
            }
            Err(e) => self.mode = Mode::Message(format!("error: {e}")),
        }
    }

    /// Write exactly what was previewed. If the files changed since, show the new
    /// diff first instead of writing something the user never saw.
    fn confirm(&mut self) {
        let ops = self.ops();
        let plan = match self.engine.plan_ops(&ops) {
            Ok(p) => p,
            Err(e) => {
                self.mode = Mode::Message(format!("error: {e}"));
                return;
            }
        };
        let text = Self::plan_text(&plan);
        if text != self.previewed {
            self.previewed = text.clone();
            self.mode = Mode::Preview(format!(
                "The files changed since the last preview. Review this diff and press y again.\n\n{text}"
            ));
            return;
        }
        if self.dry_run {
            self.mode = Mode::Message("dry run: nothing was written".into());
            return;
        }
        COMMITTING.store(true, std::sync::atomic::Ordering::SeqCst);
        let committed = self.engine.commit(&plan);
        COMMITTING.store(false, std::sync::atomic::Ordering::SeqCst);
        match committed {
            Ok(written) => {
                let backups: Vec<String> = written
                    .iter()
                    .filter_map(|w| w.backup.as_ref())
                    .map(|b| b.display().to_string())
                    .collect();
                // like the `uninstall` command: remove the limit hook's session state files
                if self
                    .bundle_ops
                    .iter()
                    .any(|(k, op)| k.1 == "limit-agents" && matches!(op, Op::Uninstall(_)))
                {
                    kit_core::limits::clear_state(&self.engine.env.home);
                }
                self.pending.clear();
                self.agent_edits.clear();
                self.force_model = None;
                self.limits_edit = None;
                self.bundle_ops.clear();
                self.binary_status.clear();
                self.cache.clear();
                self.mode = Mode::Message(format!(
                    "saved {} file(s). backups: {}",
                    written.len(),
                    if backups.is_empty() {
                        "none".into()
                    } else {
                        backups.join(", ")
                    }
                ));
            }
            Err(e) => self.mode = Mode::Message(format!("error: {e}")),
        }
    }

    pub fn on_key(&mut self, k: KeyEvent) -> Action {
        if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') {
            return Action::Interrupt; // never writes
        }
        match self.mode.clone() {
            Mode::Message(_) | Mode::Help => self.mode = Mode::List,
            Mode::Preview(_) => match k.code {
                KeyCode::Char('y') => self.confirm(),
                KeyCode::Char('n') | KeyCode::Esc => self.mode = Mode::List,
                _ => {}
            },
            Mode::ConfirmQuit => match k.code {
                KeyCode::Char('y') => return Action::Quit,
                _ => self.mode = Mode::List,
            },
            Mode::Deny(mut buf) => match k.code {
                KeyCode::Enter => {
                    if let Some(name) = self.current_agent() {
                        let bad = buf
                            .split(',')
                            .map(str::trim)
                            .filter(|t| !t.is_empty() && *t != "none")
                            .find_map(|t| kit_core::agentcfg::check_tool(t).err());
                        match bad {
                            Some(e) => {
                                self.mode = Mode::Message(format!("not staged: {e}"));
                                return Action::None;
                            }
                            None => self.stage_deny(&name, &buf),
                        }
                    }
                    self.mode = Mode::List;
                }
                KeyCode::Esc => self.mode = Mode::List,
                KeyCode::Backspace => {
                    buf.pop();
                    self.mode = Mode::Deny(buf);
                }
                KeyCode::Char(c) => {
                    buf.push(c);
                    self.mode = Mode::Deny(buf);
                }
                _ => {}
            },
            Mode::Filter(mut buf) => {
                match k.code {
                    KeyCode::Enter => {
                        self.filter = buf;
                        self.mode = Mode::List;
                    }
                    KeyCode::Esc => {
                        self.filter.clear();
                        self.mode = Mode::List;
                    }
                    KeyCode::Backspace => {
                        buf.pop();
                        self.filter = buf.clone();
                        self.mode = Mode::Filter(buf);
                    }
                    KeyCode::Char(c) => {
                        buf.push(c);
                        self.filter = buf.clone();
                        self.mode = Mode::Filter(buf);
                    }
                    _ => {}
                }
                self.clamp();
            }
            Mode::List => {
                let n = self.row_count();
                let tab = self.tab;
                match k.code {
                    KeyCode::Char('q') | KeyCode::Esc => {
                        if !self.filter.is_empty() && k.code == KeyCode::Esc {
                            self.filter.clear();
                        } else if self.pending_count() == 0 {
                            return Action::Quit;
                        } else {
                            self.mode = Mode::ConfirmQuit;
                        }
                    }
                    KeyCode::Tab | KeyCode::Right => self.tab = (self.tab + 1) % TABS.len(),
                    KeyCode::BackTab | KeyCode::Left => {
                        self.tab = (self.tab + TABS.len() - 1) % TABS.len()
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        self.sel[tab] = (self.sel[tab] + 1).min(n.saturating_sub(1))
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        self.sel[tab] = self.sel[tab].saturating_sub(1)
                    }
                    KeyCode::PageDown => {
                        self.sel[tab] = (self.sel[tab] + self.page).min(n.saturating_sub(1))
                    }
                    KeyCode::PageUp => self.sel[tab] = self.sel[tab].saturating_sub(self.page),
                    KeyCode::Home => self.sel[tab] = 0,
                    KeyCode::End => self.sel[tab] = n.saturating_sub(1),
                    KeyCode::Char(' ') if tab != 6 => self.toggle(),
                    KeyCode::Char('K') => self.kanban_switch(),
                    KeyCode::Char('U') if tab == 7 => self.toggle_bundle(true),
                    KeyCode::Char('m') if tab == 3 => self.cycle_agent_model(),
                    KeyCode::Char('d') if tab == 3 => {
                        if let Some(name) = self.current_agent() {
                            match self.agent_state(&name) {
                                Some((_, d)) => {
                                    self.mode = Mode::Deny(d.unwrap_or_default().join(", "))
                                }
                                None => {
                                    self.mode = Mode::Message(format!(
                                        "{name}: no agent file of yours in this scope (plugin agents cannot be edited here)"
                                    ))
                                }
                            }
                        }
                    }
                    KeyCode::Char('F') if tab == 3 => self.cycle_force(),
                    KeyCode::Char(c @ ('+' | '=' | '-' | 'x' | 'r')) if tab == 6 => {
                        self.limits_adjust(if c == '=' { '+' } else { c })
                    }
                    KeyCode::Char('u') => self.scope = Scope::User,
                    KeyCode::Char('p') => self.scope = Scope::Project,
                    KeyCode::Char('s') if tab < 6 => {
                        // The cursor stays on the same item after the re-sort.
                        let keep = self
                            .visible()
                            .get(self.sel[tab])
                            .map(|i| (i.kind, i.name.clone()));
                        self.sort = if self.sort == Sort::Tokens {
                            Sort::Name
                        } else {
                            Sort::Tokens
                        };
                        if let Some((k, n)) = keep {
                            if let Some(pos) = self
                                .visible()
                                .iter()
                                .position(|i| i.kind == k && i.name == n)
                            {
                                self.sel[tab] = pos;
                            }
                        }
                    }
                    KeyCode::Char('y') => {
                        if self.pending_count() == 0 {
                            self.mode = Mode::Message("nothing to write".into());
                        }
                    }
                    KeyCode::Char('/') if tab < 6 => self.mode = Mode::Filter(self.filter.clone()),
                    KeyCode::Char('?') => self.mode = Mode::Help,
                    KeyCode::Char('w') | KeyCode::Enter => self.preview(),
                    _ => {}
                }
                self.clamp();
            }
        }
        Action::None
    }

    pub fn draw(&mut self, f: &mut Frame) {
        let area = f.area();
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Length(2),
                Constraint::Min(3),
                Constraint::Length(3),
            ])
            .split(area);
        self.draw_tabs(f, rows[0]);
        self.draw_context(f, rows[1]);
        // Full-screen modes draw over what the header left in the same cells.
        match self.mode {
            Mode::Help => f.render_widget(
                Clear,
                Rect {
                    x: area.x,
                    y: rows[1].y,
                    width: area.width,
                    height: rows[1].height + rows[2].height + rows[3].height,
                },
            ),
            Mode::List | Mode::Filter(_) | Mode::Deny(_) => {}
            _ => f.render_widget(Clear, rows[2]),
        }
        match self.mode.clone() {
            Mode::Preview(text) => {
                let p = Paragraph::new(diff_lines(&text))
                    .wrap(Wrap { trim: false })
                    .block(
                        Block::default()
                            .borders(Borders::ALL)
                            .title(" Diff preview: y = write, n/Esc = back "),
                    );
                f.render_widget(p, rows[2]);
            }
            Mode::Message(m) => {
                f.render_widget(
                    Paragraph::new(m).wrap(Wrap { trim: false }).block(
                        Block::default()
                            .borders(Borders::ALL)
                            .title(" Message (any key) "),
                    ),
                    rows[2],
                );
            }
            Mode::ConfirmQuit => {
                f.render_widget(
                    Paragraph::new("You have unsaved changes. Discard them and quit? y = discard, any other key = keep editing")
                        .style(Style::default().fg(Color::Yellow))
                        .block(Block::default().borders(Borders::ALL).title(" Unsaved changes ")),
                    rows[2],
                );
            }
            Mode::Help => {
                let t = "Tab / Shift+Tab / Left / Right   switch tab\n\
                         Up / Down / j / k            move\n\
                         PageUp / PageDown, Home / End   page, first / last row\n\
                         space                        toggle the row\n\
                         K                            Kanban: both, skill only, MCP only\n\
                         u / p                        user / project scope\n\
                         s                            sort: tokens / name\n\
                         /                            filter (Enter keep, Esc clear)\n\
                         w or Enter                   review the diff, then y or n\n\
                         q or Esc                     quit (asks if unsaved)\n\
                         Agents: m model, d deny, F force.  Limits: + - x r.  Bundles: U upgrade\n\
                         ? help, Ctrl+C quit at once and never write\n\n\
                         Colours: green [x] on, grey off, yellow experimental,\n\
                         yellow bold * pending, red error, reversed row = cursor.\n\
                         Tokens: m measured, f listing line, r research, ? unknown.\n\
                         All numbers are estimates (characters / 3.18).";
                f.render_widget(
                    Paragraph::new(t).wrap(Wrap { trim: false }).block(
                        Block::default()
                            .borders(Borders::ALL)
                            .title(" Keys (any key to close) "),
                    ),
                    // the help takes everything under the tab bar
                    Rect {
                        x: area.x,
                        y: rows[1].y,
                        width: area.width,
                        height: rows[1].height + rows[2].height + rows[3].height,
                    },
                );
            }
            Mode::List if self.tab == 6 => self.draw_limits(f, rows[2]),
            Mode::List if self.tab == 7 => self.draw_bundles(f, rows[2]),
            Mode::List | Mode::Filter(_) | Mode::Deny(_) => self.draw_table(f, rows[2]),
        }
        self.draw_footer(f, rows[3]);
    }

    fn draw_tabs(&mut self, f: &mut Frame, area: Rect) {
        let t = self.target_of(self.scope);
        let on_disk =
            kit_core::changes::env_value(&self.engine.env, t, kit_core::agents::ENV_MODEL).filter(
                |_| {
                    kit_core::changes::env_value(&self.engine.env, t, kit_core::agents::ENV_FORCE)
                        .as_deref()
                        == Some("1")
                },
            );
        let forced = match &self.force_model {
            Some(Some(m)) => format!("  forced model: {m} (staged)"),
            Some(None) => "  forced model: off (staged)".to_string(),
            None => on_disk
                .map(|m| format!("  forced model: {m}"))
                .unwrap_or_default(),
        };
        let title = format!(
            " kanban-kit {}  Scope: {}  pending: {}{forced} ",
            env!("CARGO_PKG_VERSION"),
            self.scope.as_str(),
            self.pending_count()
        );
        // Each title gets a space on both sides and a divider between them; in a narrow
        // terminal the long names are shortened so that the last tab is never cut off.
        let full: usize =
            TABS.iter().map(|t| t.chars().count() + 2).sum::<usize>() + TABS.len() + 1;
        let names: Vec<&str> = if (area.width as usize) < full {
            TABS_SHORT.to_vec()
        } else {
            TABS.to_vec()
        };
        let tabs = Tabs::new(names.into_iter().map(Line::from).collect::<Vec<_>>())
            .select(self.tab)
            .highlight_style(
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD | Modifier::REVERSED),
            )
            .block(Block::default().borders(Borders::ALL).title(title));
        f.render_widget(tabs, area);
    }

    /// The Bundles tab: what kanban-kit can install, and what is installed in this scope.
    fn draw_bundles(&mut self, f: &mut Frame, area: Rect) {
        let bundles = kit_core::bundles::all().unwrap_or_default();
        let sel = self.sel[7].min(bundles.len().saturating_sub(1));
        let mut lines: Vec<Line> = vec![
            Line::from(format!(
                " Bundles in {} scope.  space installs or removes, U upgrades, w reviews the diff and applies.",
                self.scope.as_str()
            )),
            Line::from(""),
        ];
        for (i, b) in bundles.iter().enumerate() {
            let have = self.bundle_version(self.scope, &b.name);
            let staged = self.bundle_ops.get(&(self.scope, b.name.clone()));
            let mark = match (staged, &have) {
                (Some(Op::Uninstall(_)), _) => "[-]",
                (Some(_), Some(_)) => "[^]",
                (Some(_), None) => "[+]",
                (None, Some(_)) => "[x]",
                (None, None) => "[ ]",
            };
            let state = match &have {
                Some(v) if *v == b.version => format!("installed {v}"),
                Some(v) => format!("installed {v}, {} available (U upgrades)", b.version),
                None => "not installed".to_string(),
            };
            let count = |d: kit_core::install::Dest| b.files.iter().filter(|f| f.dest == d).count();
            use kit_core::install::Dest;
            let counts = format!(
                "agents {}, skills {}, rules {}, hooks {}",
                count(Dest::Agents),
                count(Dest::Skills),
                count(Dest::Rules),
                b.hooks.len()
            );
            let style = if i == sel {
                Style::default().add_modifier(Modifier::REVERSED)
            } else if staged.is_some() {
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            lines.push(Line::from(Span::styled(
                format!(
                    " {mark} {:<18} {:<8} {state}   ({counts})",
                    b.name, b.version
                ),
                style,
            )));
        }
        if let Some(b) = bundles.get(sel) {
            lines.push(Line::from(""));
            lines.push(Line::from(format!(" {}", b.description)));
            lines.push(Line::from(""));
            for file in &b.files {
                lines.push(Line::from(format!(
                    "   {}/{}",
                    file.dest.as_str(),
                    file.path
                )));
            }
            for h in &b.hooks {
                lines.push(Line::from(format!("   hook {} -> {}", h.event, h.args)));
            }
            let bins = {
                let mut docs = kit_core::plan::Docs::new(&self.engine.env, false);
                kit_core::install::hook_binaries(&mut docs, &b.name, self.target_of(self.scope))
                    .unwrap_or_default()
            };
            for bin in bins {
                let status = self.binary_state(&bin);
                lines.push(Line::from(format!(
                    "   hook binary {}  {status}",
                    bin.display()
                )));
            }
        }
        f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), area);
    }

    /// The Limits tab: how many subagents may run at once in one session.
    fn draw_limits(&mut self, f: &mut Frame, area: Rect) {
        let l = self.limits_now();
        let disk = self.limits_disk();
        let installed = {
            let mut docs = kit_core::plan::Docs::new(&self.engine.env, false);
            kit_core::install::installed(&mut docs)
                .map(|v| v.iter().any(|(n, _, _)| n == "limit-agents"))
                .unwrap_or(false)
        };
        let fams = ["opus", "sonnet", "haiku", "fable"];
        let mut lines: Vec<Line> = Vec::new();
        let sel = self.sel[6].min(Self::LIMIT_ROWS - 1);
        #[allow(clippy::needless_range_loop)]
        for row in 0..Self::LIMIT_ROWS {
            let (label, now, was) = match row {
                0..=3 => (
                    format!("{} subagents at once", fams[row]),
                    l.models.get(fams[row]).map(|n| n.to_string()),
                    disk.models.get(fams[row]).map(|n| n.to_string()),
                ),
                4 => (
                    "all models together".to_string(),
                    l.total.map(|n| n.to_string()),
                    disk.total.map(|n| n.to_string()),
                ),
                _ => (
                    "ignore a running one after (minutes)".to_string(),
                    Some(l.stale().to_string()),
                    Some(disk.stale().to_string()),
                ),
            };
            let shown = now.clone().unwrap_or_else(|| "no limit".into());
            let mark = if now != was { " *" } else { "" };
            let mut style = Style::default();
            if now != was {
                style = style.fg(Color::Yellow).add_modifier(Modifier::BOLD);
            }
            if row == sel {
                style = style.add_modifier(Modifier::REVERSED);
            }
            lines.push(Line::styled(format!("  {label:<40} {shown}{mark}"), style));
        }
        lines.push(Line::from(""));
        lines.push(Line::styled(
            "  + / - change   x no limit   r recommended (opus 2, sonnet 4, haiku 8, total 6)   w apply",
            Style::default().fg(Color::DarkGray),
        ));
        lines.push(Line::styled(
            "  0 = this model is not allowed. Counted per session, not across sessions.",
            Style::default().fg(Color::DarkGray),
        ));
        if self.limits_broken() {
            lines.push(Line::styled(
                "  limits.json cannot be read: no limit applies. Press r to replace it, or fix it by hand.",
                Style::default().fg(Color::Red),
            ));
        }
        if !installed {
            lines.push(Line::styled(
                "  The hook is not installed, so nothing is limited yet: kanban-kit install limit-agents --scope user",
                Style::default().fg(Color::Yellow),
            ));
        }
        f.render_widget(
            Paragraph::new(lines)
                .wrap(Wrap { trim: false })
                .block(Block::default().borders(Borders::ALL).title(" Limits ")),
            area,
        );
    }

    fn draw_context(&mut self, f: &mut Frame, area: Rect) {
        let (now, after, method) = self.context_now_after();
        let w = area.width as usize;
        let full = |s: &context::Snapshot| {
            format!(
                "{:.1}% of 200k, {:.1}% of 1M",
                s.pct["200000"], s.pct["1000000"]
            )
        };
        let brief =
            |s: &context::Snapshot| format!("{:.1}%, {:.1}%", s.pct["200000"], s.pct["1000000"]);
        let tiny =
            |s: &context::Snapshot| format!("{:.1}%/{:.1}%", s.pct["200000"], s.pct["1000000"]);
        // Wider terminals get the long form; narrower ones fall back so now, after
        // and the word "estimate" always fit on the first line.
        let (head, delta_text) = match &after {
            Some(a) => {
                let d = a.tokens as i64 - now.tokens as i64;
                let sign = if d >= 0 { "+" } else { "-" };
                let dt = format!("{sign}{}", d.unsigned_abs());
                let variants = [
                    (
                        format!("Start context: now ~{} ({})", now.tokens, full(&now)),
                        format!("  ->  after ~{} ({}) {dt}", a.tokens, brief(a)),
                    ),
                    (
                        format!("Start context: now ~{} ({})", now.tokens, brief(&now)),
                        format!(" -> after ~{} ({}) {dt}", a.tokens, brief(a)),
                    ),
                    (
                        format!("Context now ~{} ({})", now.tokens, tiny(&now)),
                        format!(" -> ~{} ({}) {dt} est.", a.tokens, tiny(a)),
                    ),
                ];
                variants
                    .iter()
                    .find(|(h, t)| h.chars().count() + t.chars().count() <= w)
                    .cloned()
                    .unwrap_or_else(|| variants[2].clone())
            }
            None => {
                let variants = [
                    (
                        format!("Start context: now ~{} ({})", now.tokens, full(&now)),
                        String::new(),
                    ),
                    (
                        format!("Start context: now ~{} ({})", now.tokens, brief(&now)),
                        String::new(),
                    ),
                    (
                        format!("Context now ~{} ({}) est.", now.tokens, tiny(&now)),
                        String::new(),
                    ),
                ];
                variants
                    .iter()
                    .find(|(h, _)| h.chars().count() <= w)
                    .cloned()
                    .unwrap_or_else(|| variants[2].clone())
            }
        };
        let mut l1 = vec![Span::styled(
            head,
            Style::default().add_modifier(Modifier::BOLD),
        )];
        if let Some(a) = &after {
            let color = if a.tokens <= now.tokens {
                Color::Green
            } else {
                Color::Red
            };
            l1.push(Span::styled(
                delta_text,
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            ));
        }
        let how = if method == "measured" {
            "measured from your recent sessions"
        } else {
            "model: no transcripts found"
        };
        let l2 = Line::styled(
            format!("(estimate; {how})"),
            Style::default().fg(Color::DarkGray),
        );
        f.render_widget(Paragraph::new(vec![Line::from(l1), l2]), area);
    }

    fn draw_table(&mut self, f: &mut Frame, area: Rect) {
        let vis = self.visible();
        let total = self.total_in_tab();
        let scope = self.scope;
        let wide = area.width >= 110;
        let (kind_w, tok_w, src_w): (u16, u16, u16) = if wide {
            (22, 9, 28)
        } else if area.width >= 70 {
            (13, 9, 20)
        } else {
            (9, 8, 0)
        };
        let fixed = 3 + kind_w + tok_w + src_w;
        let spacing = if src_w > 0 { 4 } else { 3 };
        let name_w = area.width.saturating_sub(2 + fixed + spacing).max(8) as usize;
        let page = (area.height.saturating_sub(3)) as usize; // 2 borders + the header row
        self.page = page.max(1);
        let selected = self.sel[self.tab].min(vis.len().saturating_sub(1));
        let mut rows: Vec<Row> = Vec::new();
        if self.error.is_some() {
            // The message itself is drawn across the row after the table (see below).
            rows.push(Row::new(vec![Cell::from("")]));
        }
        let err_rows = rows.len();
        for (idx, i) in vis.iter().enumerate() {
            let is_sel = idx == selected;
            let plain = Style::default();
            let eff = self.effective(scope, i);
            let pend = eff != i.enabled;
            let (box_, box_style) = if eff {
                ("[x]", Style::default().fg(Color::Green))
            } else {
                ("[ ]", Style::default().fg(Color::DarkGray))
            };
            let base = if eff {
                Style::default()
            } else {
                Style::default().fg(Color::DarkGray)
            };
            let staged = self.agent_edits.contains_key(&(scope, i.name.clone()));
            let tag = if i.kind == Kind::Agent && scope == self.scope {
                self.agent_state(&i.name)
                    .map(|(m, d)| {
                        format!(
                            " [{}{}]",
                            m.unwrap_or_else(|| "inherit".into()),
                            d.filter(|d| !d.is_empty())
                                .map(|d| format!(", deny {}", d.len()))
                                .unwrap_or_default()
                        )
                    })
                    .unwrap_or_default()
            } else {
                String::new()
            };
            let pend = pend || staged;
            let name = if pend {
                format!("{}{tag} *", i.name)
            } else {
                format!("{}{tag}", i.name)
            };
            let name = truncate(&name, name_w);
            let name_style = if pend {
                base.fg(Color::Yellow).add_modifier(Modifier::BOLD)
            } else {
                base
            };
            let kind_text = match (i.controllable.as_str(), wide) {
                ("experimental", true) => format!("{} [experimental]", kind_label(i.kind)),
                ("experimental", false) => format!("{} [exp]", kind_label(i.kind)),
                ("no", _) => format!("{} [ro]", kind_label(i.kind)),
                _ => kind_label(i.kind).to_string(),
            };
            let kind_style = if i.controllable == "yes" {
                base
            } else {
                Style::default().fg(Color::Yellow)
            };
            // The selected row is drawn reversed as a whole, so its cells carry no colours.
            let st = |x: Style| if is_sel { plain } else { x };
            let src_style = st(Style::default().fg(Color::DarkGray));
            let mut cells = vec![
                Cell::from(box_).style(st(box_style)),
                Cell::from(name).style(st(name_style)),
                Cell::from(kind_text).style(st(kind_style)),
                Cell::from(
                    Line::from(format!("{} {}", i.est_tokens, source_mark(&i.est_source)))
                        .alignment(Alignment::Right),
                )
                .style(st(base)),
            ];
            if src_w > 0 {
                cells.push(Cell::from(short_fit(&i.source, src_w as usize)).style(src_style));
            }
            rows.push(Row::new(cells));
        }
        if vis.is_empty() && err_rows == 0 {
            let msg = if self.filter.is_empty() {
                "no items"
            } else {
                "no items match the filter"
            };
            rows.push(Row::new(vec![
                Cell::from(""),
                Cell::from(msg).style(Style::default().fg(Color::DarkGray)),
            ]));
        }
        let title = match (&self.mode, self.error.as_ref()) {
            (_, Some(_)) => Line::styled(
                format!(" {} ", TABS[self.tab]),
                Style::default().fg(Color::Red),
            ),
            (Mode::Deny(b), _) => Line::styled(
                format!(
                    " tools this agent may not use: {b}_  (Enter stage, Esc cancel, none clears) "
                ),
                Style::default().fg(Color::Yellow),
            ),
            (Mode::Filter(b), _) => Line::styled(
                format!(" /{b}_  ({}/{total} match) ", vis.len()),
                Style::default().fg(Color::Yellow),
            ),
            _ => {
                let sort = if self.sort == Sort::Tokens {
                    "tokens"
                } else {
                    "name"
                };
                let pos = if vis.is_empty() { 0 } else { selected + 1 };
                let flt = if self.filter.is_empty() {
                    format!("row {pos}/{total}")
                } else {
                    format!("{}/{total} match \"{}\", row {pos}", vis.len(), self.filter)
                };
                Line::from(format!(" {}  {flt}  sort: {sort} ", TABS[self.tab]))
            }
        };
        let mut widths = vec![
            Constraint::Length(3),
            Constraint::Min(8),
            Constraint::Length(kind_w),
            Constraint::Length(tok_w),
        ];
        let mut head = vec!["", "Name", "Kind", "Tokens"];
        if src_w > 0 {
            widths.push(Constraint::Length(src_w));
            head.push("Source");
        }
        let header = Row::new(head).style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        );
        let table = Table::new(rows, widths)
            .header(header)
            .row_highlight_style(Style::default().add_modifier(Modifier::REVERSED))
            .block(Block::default().borders(Borders::ALL).title(title));
        if vis.is_empty() {
            self.table_state.select(None);
        } else {
            self.table_state.select(Some(err_rows + selected));
        }
        f.render_stateful_widget(table, area, &mut self.table_state);
        if let (Some(e), true) = (&self.error, area.height >= 4 && area.width > 4) {
            let msg = truncate(&format!("! {}", shorten_paths(e)), area.width as usize - 2);
            let r = Rect {
                x: area.x + 1,
                y: area.y + 2,
                width: area.width - 2,
                height: 1,
            };
            f.render_widget(
                Paragraph::new(msg)
                    .style(Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
                r,
            );
        }
    }

    fn draw_footer(&mut self, f: &mut Frame, area: Rect) {
        let total = self.total_tokens();
        let w = area.width as usize;
        let keys = [
            "Tab switch  space toggle  u/p scope  s sort  / filter  w review & apply  ? help  q quit",
            "space toggle  / filter  w apply  ? help  q quit",
            "space toggle  ? help  q quit",
            "? help",
        ]
        .into_iter()
        .find(|k| k.len() <= w)
        .unwrap_or("? help");
        let text = vec![
            Line::from(vec![
                Span::styled(
                    match self.cal.fixed() {
                        Some(x) => format!(
                            "Listed pieces on: ~{total} tokens (estimate)   Not switchable: ~{} (system prompt, environment)",
                            x.total()
                        ),
                        None => format!("Listed pieces on: ~{total} tokens (estimate)"),
                    },
                    Style::default().add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    if w >= 100 {
                        "   m=measured f=frontmatter r=research ?=unknown"
                    } else {
                        ""
                    },
                    Style::default().fg(Color::DarkGray),
                ),
            ]),
            Line::styled(keys, Style::default().fg(Color::DarkGray)),
        ];
        f.render_widget(
            Paragraph::new(text).block(Block::default().borders(Borders::TOP)),
            area,
        );
    }
}

/// Short source text that fits `w` columns: two path components, else the file name.
fn short_fit(src: &str, w: usize) -> String {
    let s = short(src);
    if s.chars().count() <= w {
        return s;
    }
    let file = s.rsplit('/').next().unwrap_or(&s).to_string();
    truncate(&file, w)
}

/// Replace absolute paths in an error message by their short form.
fn shorten_paths(msg: &str) -> String {
    msg.split(' ')
        .map(|w| match w.strip_prefix('/') {
            Some(_) => {
                let (path, tail) = match w.strip_suffix(':') {
                    Some(p) => (p, ":"),
                    None => (w, ""),
                };
                format!("{}{tail}", short(path))
            }
            None => w.to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Cut to `max` display columns, ending in an ellipsis when something was cut.
fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let keep = max.saturating_sub(1);
    let mut t: String = s.chars().take(keep).collect();
    t.push('\u{2026}');
    t
}

fn kind_label(k: Kind) -> &'static str {
    match k {
        Kind::Desktop => "desktop",
        other => other.as_str(),
    }
}

/// Colour a unified diff: added green, removed red, hunk headers cyan.
fn diff_lines(text: &str) -> Vec<Line<'static>> {
    text.lines()
        .map(|l| {
            let style = if l.starts_with("+++") || l.starts_with("---") {
                Style::default().add_modifier(Modifier::BOLD)
            } else if l.starts_with('+') {
                Style::default().fg(Color::Green)
            } else if l.starts_with('-') {
                Style::default().fg(Color::Red)
            } else if l.starts_with("@@") {
                Style::default().fg(Color::Cyan)
            } else if l.starts_with("warning") {
                Style::default().fg(Color::Yellow)
            } else {
                Style::default()
            };
            Line::styled(l.to_string(), style)
        })
        .collect()
}

/// Set while files are being written: the watchdog must not end the process half-way.
static COMMITTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static TERMINATE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

extern "C" fn on_terminate(_: libc::c_int) {
    TERMINATE.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// False when the terminal we draw on has gone away (hang-up).
fn terminal_alive() -> bool {
    let mut t = std::mem::MaybeUninit::<libc::termios>::uninit();
    unsafe { libc::tcgetattr(1, t.as_mut_ptr()) == 0 }
}

pub fn run(cli: &Cli, mcp_name: &str) -> Result<(), KitError> {
    let eng = engine(cli)?;
    let mut app = App::new(eng, cli.scope());
    app.kanban_mcp = mcp_name.to_string();
    app.dry_run = cli.dry_run;
    app.shared = cli.shared;
    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        let _ = crossterm::execute!(std::io::stdout(), LeaveAlternateScreen);
        prev_hook(info);
    }));
    // SIGTERM / SIGHUP end the loop like Ctrl+C so the terminal is always restored.
    unsafe {
        libc::signal(
            libc::SIGTERM,
            on_terminate as *const () as libc::sighandler_t,
        );
        libc::signal(
            libc::SIGHUP,
            on_terminate as *const () as libc::sighandler_t,
        );
    }
    enable_raw_mode().map_err(|e| KitError::Io(e.to_string()))?;
    let mut out = std::io::stdout();
    if let Err(e) = crossterm::execute!(out, EnterAlternateScreen) {
        let _ = disable_raw_mode();
        return Err(KitError::Io(e.to_string()));
    }
    // crossterm's `poll` never returns once the terminal is gone (it re-reads end-of-file at
    // 100% CPU), so a watchdog ends the process: on SIGTERM/SIGHUP and when the terminal has
    // vanished. Nothing is written in either case.
    std::thread::spawn(|| loop {
        std::thread::sleep(std::time::Duration::from_millis(500));
        if COMMITTING.load(std::sync::atomic::Ordering::SeqCst) {
            continue; // let a write finish (and roll back if it must) before ending
        }
        if TERMINATE.load(std::sync::atomic::Ordering::SeqCst) || !terminal_alive() {
            let _ = disable_raw_mode();
            let _ = crossterm::execute!(std::io::stdout(), LeaveAlternateScreen);
            std::process::exit(130);
        }
    });
    let res = (|| -> std::io::Result<bool> {
        let mut term = Terminal::new(CrosstermBackend::new(std::io::stdout()))?;
        let mut dirty = true;
        loop {
            if dirty {
                term.draw(|f| app.draw(f))?;
                dirty = false;
            }
            if TERMINATE.load(std::sync::atomic::Ordering::SeqCst) {
                return Ok(true);
            }
            // A terminal closed under us (its window is gone) keeps reporting "readable" and
            // never gives a key, so the loop would spin at 100% CPU: leave as Ctrl+C does.
            if !event::poll(std::time::Duration::from_millis(100))? {
                continue;
            }
            match event::read()? {
                Event::Key(k) if k.kind == KeyEventKind::Press => {
                    match app.on_key(k) {
                        Action::Quit => return Ok(false),
                        Action::Interrupt => return Ok(true),
                        Action::None => {}
                    }
                    dirty = true;
                }
                Event::Resize(..) => dirty = true,
                _ => {}
            }
        }
    })();
    // Always restore the terminal, even when the loop failed.
    let _ = disable_raw_mode();
    let _ = crossterm::execute!(std::io::stdout(), LeaveAlternateScreen);
    match res {
        Ok(false) => Ok(()),
        Ok(true) => Err(KitError::Interrupted),
        Err(e) => Err(KitError::Io(e.to_string())),
    }
}
