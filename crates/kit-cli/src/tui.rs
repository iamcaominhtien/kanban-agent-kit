//! The terminal UI that `kanban-kit` opens with no command, or with `tui`.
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
    Block, BorderType, Borders, Cell, Clear, Padding, Paragraph, Row, Scrollbar,
    ScrollbarOrientation, ScrollbarState, Table, TableState, Wrap,
};
use ratatui::{Frame, Terminal};
use std::collections::BTreeMap;

mod auto_tabs;
use auto_tabs::AutoState;

/// The names of the tabs in order: the index of a name is its tab number everywhere.
pub const TABS: [&str; 10] = [
    "Plugins",
    "MCP",
    "Skills",
    "Agents",
    "Desktop tools",
    "Built-in tools",
    "Limits",
    "Bundles",
    "Jobs",
    "Inbox",
];

/// The tab names for a narrow terminal (80 columns).
const TABS_SHORT: [&str; 10] = [
    "Plugins", "MCP", "Skills", "Agents", "Desktop", "Built-in", "Limits", "Bundles", "Jobs",
    "Inbox",
];

/// The item kinds a tab lists. Tabs 6 to 9 (Limits, Bundles, Jobs, Inbox) list none.
fn tab_kinds(tab: usize) -> &'static [Kind] {
    match tab {
        0 => &[Kind::Plugin],
        1 => &[Kind::Mcp, Kind::Connector],
        2 => &[Kind::Skill],
        3 => &[Kind::Agent],
        4 => &[Kind::Desktop],
        6..=9 => &[],
        _ => &[Kind::Tool, Kind::Hook],
    }
}

/// Last two path components, so the file name stays visible in a narrow terminal.
fn short(src: &str) -> String {
    if src == "(not enabled in any file)" {
        return "not set".to_string();
    }
    // a Windows path (`C:\x\y`, `\\?\C:\x\y`) is cut like a Unix one, at its slashes
    let n = src.trim_start_matches(r"\\?\").replace('\\', "/");
    let absolute = n.starts_with('/') || n.as_bytes().get(1) == Some(&b':');
    if !absolute {
        return src.to_string();
    }
    let parts: Vec<&str> = n.rsplit('/').take(2).collect();
    format!("{}/{}", parts[1], parts[0])
}

/// One letter for where a figure came from: m measured, f frontmatter, c cached, r research, ? other.
fn source_mark(s: &str) -> &'static str {
    match s {
        "measured" => "m",
        "frontmatter" => "f",
        "research" => "r",
        "cached" => "c",
        _ => "?",
    }
}

/// What the screen shows: the table, a popup, or a prompt that waits for typing.
#[derive(Clone, Debug, PartialEq)]
pub enum Mode {
    /// The table of the current tab, with no popup.
    List,
    /// The diff of the staged changes, waiting for y (write) or n (back).
    Preview(String),
    /// Asks before quitting with changes staged; y discards them and quits.
    ConfirmQuit,
    /// A popup with one message; any key closes it.
    Message(String),
    /// Typing a filter; Enter applies it, Esc clears it.
    Filter(String),
    /// Typing the tools one agent may not use; Enter stages, Esc cancels, `none` clears.
    Deny(String),
    /// The run history of one job (any key closes it).
    JobHistory(String),
    /// Typing the path of a setup file to update an installed setup from.
    SetupFile(String),
    /// Typing a job's new budget: the most per run and per day, in US dollars.
    JobBudget(String),
    /// The key help, which covers the footer too.
    Help,
}

/// What the user staged for one agent file (nothing is written before the diff is confirmed).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AgentPending {
    /// Staged model: None when unchanged, Some(None) to inherit, Some(Some(name)) to set one.
    pub model: Option<Option<String>>,
    /// Staged tool deny list: None when unchanged, Some(None) to clear it, or the new list.
    pub deny: Option<Option<Vec<String>>>,
}

/// The models that `m` cycles through for Claude Code: inherit (None), then haiku, sonnet and opus.
const MODEL_CYCLE: [Option<&str>; 4] = [None, Some("haiku"), Some("sonnet"), Some("opus")];
/// The models that `m` cycles through for Antigravity: inherit (None), flash_lite, flash and pro.
const AGY_MODEL_CYCLE: [Option<&str>; 4] = [None, Some("flash_lite"), Some("flash"), Some("pro")];

/// The order of the table rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    /// Largest estimated tokens first.
    Tokens,
    /// By name, A to Z.
    Name,
}

/// What the main loop does after a key press.
#[derive(Debug, PartialEq)]
pub enum Action {
    /// Nothing more to do; keep the TUI open.
    None,
    /// Leave the TUI now; nothing staged is written.
    Quit,
    /// Ctrl+C: leave without writing, exit code 130.
    Interrupt,
}

/// The whole state of the TUI: the open tab, the cursor, what is staged, and what is shown.
pub struct App {
    /// The engine that plans and writes the changes, with its environment.
    pub engine: Engine,
    /// The scope on screen: the user's files or the current project's.
    pub scope: Scope,
    /// The open tab, as an index into `TABS`.
    pub tab: usize,
    /// The cursor row of each tab, by tab index.
    pub sel: [usize; 10],
    /// What the screen shows now: the table, a popup or a prompt.
    pub mode: Mode,
    /// How the rows of the current tab are sorted.
    pub sort: Sort,
    /// The filter text of the current tab; empty when no filter is set.
    pub filter: String,
    /// Desired state per (scope, kind, name); only entries that differ from disk are kept.
    pub pending: BTreeMap<(Scope, Kind, String), bool>,
    /// Staged model / deny-list edits of agent files, per (scope, agent name).
    pub agent_edits: BTreeMap<(Scope, String), AgentPending>,
    /// Staged change of the forced subagent model: Some(None) = off, Some(Some(m)) = force m.
    pub force_model: Option<Option<String>>,
    /// Staged `limits.json` (the whole file as it will be).
    pub limits_edit: Option<kit_core::limits::Limits>,
    /// Which scope the staged `limits_edit` belongs to (user file or this project's own file).
    limits_scope: Scope,
    /// Staged removal of this project's own limits file (the user's limits apply again).
    limits_drop: bool,
    /// Staged installs and removals of bundles, per (scope, bundle name): the operation to run.
    bundle_ops: BTreeMap<(Scope, String), Op>,
    /// What each hook binary answered to `--version` (probed once per path, cleared after a write).
    binary_status: BTreeMap<std::path::PathBuf, String>,
    /// The items of each scope, read once and kept until a write clears them.
    cache: BTreeMap<Scope, Vec<Item>>,
    /// The calibration of the token estimates, read when the TUI starts.
    cal: Calibration,
    /// The last error from reading the files, shown in the footer, if any.
    pub error: Option<String>,
    /// Show the diff but never write (from --dry-run).
    pub dry_run: bool,
    /// With project scope, write the committed .claude/settings.json (from --shared).
    pub shared: bool,
    /// The text of the last preview: a write goes ahead only while the diff still matches it.
    previewed: String,
    /// Scroll and selection state of the table, kept between draws.
    table_state: TableState,
    /// Rows visible in the table at the last draw (PageUp/PageDown step).
    page: usize,
    /// MCP servers whose staged "off" came from `K`: kanban-kit records that it turned them off.
    kanban_off: std::collections::BTreeSet<(Scope, String)>,
    /// Name of the Kanban MCP server that `K` switches (from `tui --mcp-name`).
    pub kanban_mcp: String,
    /// Jobs, Inbox and setups: what they show and what is staged in them.
    pub auto: AutoState,
}

impl App {
    /// A new state for `scope`: the first tab, nothing staged, and the calibration loaded.
    pub fn new(engine: Engine, scope: Scope) -> App {
        let cal = Calibration::load(&engine.env);
        App {
            engine,
            scope,
            tab: 0,
            sel: [0; 10],
            mode: Mode::List,
            sort: Sort::Tokens,
            filter: String::new(),
            pending: BTreeMap::new(),
            agent_edits: BTreeMap::new(),
            force_model: None,
            limits_edit: None,
            limits_scope: Scope::User,
            limits_drop: false,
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
            auto: AutoState::new(),
        }
    }

    /// The items of `scope`, read on first use and kept in the cache.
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

    /// How many items the current tab lists in this scope, before the filter.
    fn total_in_tab(&mut self) -> usize {
        let kinds = tab_kinds(self.tab);
        let s = self.scope;
        self.items(s)
            .iter()
            .filter(|i| kinds.contains(&i.kind))
            .count()
    }

    /// Whether a row is on once the staged changes count, else as it is on disk.
    pub fn effective(&self, scope: Scope, i: &Item) -> bool {
        *self
            .pending
            .get(&(scope, i.kind, i.name.clone()))
            .unwrap_or(&i.enabled)
    }

    /// The estimated tokens of the enabled items in this scope, with the staged changes counted.
    pub fn total_tokens(&mut self) -> u64 {
        let s = self.scope;
        let items = self.items(s).clone();
        items
            .iter()
            .filter(|i| self.effective(s, i))
            .map(|i| i.est_tokens)
            .sum()
    }

    /// How many changes are staged, over all tabs.
    pub fn pending_count(&self) -> usize {
        self.pending.len()
            + self.agent_edits.len()
            + usize::from(self.force_model.is_some())
            + usize::from(self.limits_edit.is_some())
            + usize::from(self.limits_drop)
            + self.bundle_ops.len()
            + self.auto.staged_count()
    }

    /// Where a change in `scope` is written: the user's files, or the shared or local project file.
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

    /// Tab indices visible for the active agent harness.
    fn active_tabs(&self) -> &'static [usize] {
        match self.engine.env.harness {
            kit_core::Harness::Claude => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
            kit_core::Harness::Antigravity => &[0, 1, 2, 3, 5, 6, 7, 8, 9],
        }
    }

    /// Display label for tab `idx` (`Hooks` replaces `Built-in tools` on Antigravity).
    fn tab_label(&self, idx: usize, short: bool) -> &'static str {
        if self.engine.env.harness == kit_core::Harness::Antigravity && idx == 5 {
            return "Hooks";
        }
        if short {
            TABS_SHORT[idx]
        } else {
            TABS[idx]
        }
    }

    /// Move to the next or previous active tab for the current harness.
    fn step_tab(&mut self, delta: isize) {
        let tabs = self.active_tabs();
        let pos = tabs.iter().position(|&t| t == self.tab).unwrap_or(0) as isize;
        let next = (pos + delta).rem_euclid(tabs.len() as isize) as usize;
        self.tab = tabs[next];
    }

    /// `a`: switch between Claude Code and Antigravity inside the TUI.
    fn switch_harness(&mut self) {
        if self.pending_count() > 0 {
            self.mode = Mode::Message(format!(
                "{} pending change(s): press w to review/write before switching agent",
                self.pending_count()
            ));
            return;
        }
        let next = match self.engine.env.harness {
            kit_core::Harness::Claude => kit_core::Harness::Antigravity,
            kit_core::Harness::Antigravity => kit_core::Harness::Claude,
        };
        self.engine.env.harness = next;
        self.scope = match next {
            kit_core::Harness::Antigravity => Scope::User,
            kit_core::Harness::Claude => Scope::Project,
        };
        if !self.active_tabs().contains(&self.tab) {
            self.tab = 0;
        }
        self.cache.clear();
        self.auto = AutoState::default();
        self.cal = Calibration::load(&self.engine.env);
        self.error = None;
        self.sel = [0; 10];
    }

    /// `m`: next model for the agent under the cursor.
    fn cycle_agent_model(&mut self) {
        let Some(name) = self.current_agent() else {
            return;
        };
        let Some((cur, _)) = self.agent_state(&name) else {
            self.mode = Mode::Message(format!(
                "{name}: no agent file of yours in this scope; with project scope --shared is needed"
            ));
            return;
        };
        let cycle = if self.engine.env.harness == kit_core::Harness::Antigravity {
            &AGY_MODEL_CYCLE
        } else {
            &MODEL_CYCLE
        };
        let pos = cycle
            .iter()
            .position(|c| c.map(String::from) == cur)
            .map(|p| (p + 1) % cycle.len())
            .unwrap_or(0);
        let want = cycle[pos].map(String::from);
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

    /// Stages the tools an agent may not use, from a comma-separated list; none or empty clears it.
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

    /// The file the Limits tab shows in the current scope: this project's own file when the
    /// scope is project and it exists, else the user's file (a project without its own file
    /// uses the user's limits, and its first change starts from them).
    fn limits_file(&self) -> std::path::PathBuf {
        if self.scope == Scope::Project {
            let p = kit_core::limits::project_limits_path_for(&self.engine.env);
            if p.exists() {
                return p;
            }
        }
        kit_core::limits::limits_path_for(&self.engine.env)
    }

    /// Does this project have a limits file of its own?
    fn has_project_limits(&self) -> bool {
        kit_core::limits::project_limits_path_for(&self.engine.env).exists()
    }

    /// The limits in the scope's file (project's if it has one, else user's); none set if missing or bad.
    fn limits_disk(&self) -> kit_core::limits::Limits {
        std::fs::read_to_string(self.limits_file())
            .ok()
            .and_then(|t| kit_core::limits::Limits::parse(&t).ok())
            .unwrap_or_default()
    }

    /// The limits as they would be after the staged change (for the scope on screen).
    pub fn limits_now(&self) -> kit_core::limits::Limits {
        if self.limits_edit.is_some() && self.limits_scope == self.scope {
            return self.limits_edit.clone().unwrap_or_default();
        }
        self.limits_disk()
    }

    /// Rows of the Limits tab: opus, sonnet, haiku, fable, total, stale minutes.
    /// Model family rows shown on the Limits tab for the active harness.
    fn limit_families(&self) -> &'static [&'static str] {
        match self.engine.env.harness {
            kit_core::Harness::Claude => &kit_core::limits::FAMILIES,
            kit_core::Harness::Antigravity => &kit_core::limits::AGY_FAMILIES,
        }
    }

    /// Number of rows on the Limits tab: one per model family, plus total and stale minutes.
    fn limit_rows(&self) -> usize {
        self.limit_families().len() + 2
    }

    /// The file exists but cannot be read as limits.
    fn limits_broken(&self) -> bool {
        std::fs::read_to_string(self.limits_file())
            .map(|t| kit_core::limits::Limits::parse(&t).is_err())
            .unwrap_or(false)
    }

    /// `X` in project scope: stage removing this project's own limits file (or undo that).
    fn limits_drop_project(&mut self) {
        if self.scope != Scope::Project {
            self.mode = Mode::Message(
                "X removes this project's own limits: press p for project scope first".into(),
            );
        } else if !self.has_project_limits() {
            self.mode =
                Mode::Message("this project has no limits of its own: the user's apply".into());
        } else {
            self.limits_drop = !self.limits_drop;
            if self.limits_drop {
                self.limits_edit = None;
            }
        }
    }

    /// Stages a change to the Limits row at the cursor: + and - step it, x clears, r sets recommended.
    fn limits_adjust(&mut self, key: char) {
        if self.limits_broken() && key != 'r' {
            self.mode = Mode::Message(
                "limits.json cannot be read, so every spawn is allowed now. Press r to replace it with the recommended limits, or fix it by hand".into(),
            );
            return;
        }
        let mut l = self.limits_now();
        let fams = self.limit_families();
        let total_row = fams.len();
        let stale_row = fams.len() + 1;
        let row = self.sel[6].min(stale_row);
        let fam = fams.get(row).copied();
        let cur: Option<u32> = match (fam, row) {
            (Some(f), _) => l.models.get(f).copied(),
            (None, r) if r == total_row => l.total,
            _ => Some(l.stale() as u32),
        };
        let next: Option<u32> = match key {
            'r' => {
                l = kit_core::limits::Limits::recommended_for(self.engine.env.harness);
                cur
            }
            'x' => None,
            '+' => Some(match cur {
                None => 1, // 0 would mean "not allowed": reach it with `-`
                // (stale row: always a number)
                Some(n) if row == stale_row => (n + 5).min(1440),
                Some(n) => (n + 1).min(100),
            }),
            _ => match cur {
                None => None,
                Some(n) if row == stale_row => Some(n.saturating_sub(5).max(5)),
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
                (None, r) if r == total_row => l.total = next,
                _ => {
                    l.stale_minutes = next.map(u64::from).filter(|s| *s != 60);
                }
            }
        }
        self.limits_edit = (l != self.limits_disk()).then_some(l);
        self.limits_scope = self.scope;
        self.limits_drop = false;
    }

    /// `F`: next forced subagent model (off, haiku, sonnet, opus).
    fn cycle_force(&mut self) {
        if self.engine.env.harness == kit_core::Harness::Antigravity {
            self.mode = Mode::Message(
                "`subagent-model` (F) is Claude Code only; use `m` on an agent row to change its model in Antigravity".into(),
            );
            return;
        }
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
        if self.engine.env.harness == kit_core::Harness::Antigravity {
            if let Ok(r) = context::report(&self.engine, s, &what, None) {
                return (r.now, r.after, r.method);
            }
        }
        let items = self.items(s).clone();
        let (now, method) = context::baseline(
            &items,
            &self.cal,
            context::desktop_app_present(&self.engine.env),
        );
        let d = context::delta(&items, &what).unwrap_or(0);
        let after =
            (!what.is_empty()).then(|| context::snapshot((now as i64 + d).max(0) as u64, &WINDOWS));
        (context::snapshot(now, &WINDOWS), after, method)
    }

    /// Rows of the current tab: settings rows, bundles, or the filtered items.
    fn row_count(&mut self) -> usize {
        match self.tab {
            6 => self.limit_rows(),
            7 => kit_core::bundles::all().map(|b| b.len()).unwrap_or(0) + self.bundle_rows_extra(),
            8 => self.jobs_rows(),
            9 => self.inbox_rows(),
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
        if target == Target::Local
            && (self.engine.env.harness == kit_core::Harness::Antigravity || !b.files.is_empty())
        {
            let folder = match self.engine.env.harness {
                kit_core::Harness::Claude => "committed .claude/",
                kit_core::Harness::Antigravity => "committed .agents/plugins/",
            };
            self.mode = Mode::Message(format!(
                "{}: skills, agents and rules go in the {folder} folder: start with --shared, or press u for user scope",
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
            // below the bundles come the installed setups
            let i = self.sel[7].saturating_sub(bundles.len());
            if upgrade {
                self.setup_update_prompt(i);
            } else {
                self.setup_remove_toggle(i);
            }
            return;
        };
        if let Err(why) = b.supports_harness(self.engine.env.harness) {
            self.mode = Mode::Message(format!(
                "{} is not supported for {}: {why}",
                b.name,
                self.engine.env.harness.display_name()
            ));
            return;
        }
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

    /// Keeps the cursor of the current tab inside its rows.
    fn clamp(&mut self) {
        let n = self.row_count();
        self.sel[self.tab] = if n == 0 {
            0
        } else {
            self.sel[self.tab].min(n - 1)
        };
    }

    /// Space on the current row: stages turning it on or off (on Bundles, an install or a removal).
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

    /// `A`: open the usage monitor window. The TUI stays as it is.
    fn open_usage_app(&mut self) {
        let args: Vec<String> = if self.engine.env.harness == kit_core::Harness::Antigravity {
            vec!["--agent".into(), "antigravity".into()]
        } else {
            Vec::new()
        };
        self.mode = Mode::Message(match crate::usage::open_app(&args) {
            Ok(pid) => format!("started the usage monitor window (pid {pid})"),
            Err(e) => e.to_string(),
        });
    }

    /// `K`: step through the three ways to work the board: both the MCP server and the skill on,
    /// the skill only (the typed schemas are not loaded), the MCP server only.
    fn kanban_switch(&mut self) {
        let is_agy = self.engine.env.harness == kit_core::Harness::Antigravity;
        let s = if is_agy { Scope::User } else { self.scope };
        let items = self.items(s).clone();
        let name = self.kanban_mcp.clone();
        let mcp = items.iter().find(|i| i.kind == Kind::Mcp && i.name == name);
        let skill_kind = if is_agy { Kind::Plugin } else { Kind::Skill };
        let skill = items
            .iter()
            .find(|i| i.kind == skill_kind && i.name == "kanban-ticket");
        let (Some(m), Some(sk)) = (mcp, skill) else {
            self.mode = Mode::Message(if is_agy {
                format!(
                    "needs both the MCP server `{name}` and the plugin `kanban-ticket` at user scope: install with `kanban-kit --agent antigravity install kanban-ticket --scope user`"
                )
            } else {
                format!(
                    "needs both the MCP server `{name}` and the skill `kanban-ticket` in this scope: install the skill with `kanban-kit install kanban-ticket --scope user`, and use project scope for the MCP server (`kanban-kit tui --mcp-name NAME` if it has another name; a server that comes from a plugin cannot be listed)"
                )
            });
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

    /// The staged on/off switches as engine Changes, each with the target it is written to.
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

    /// Everything staged, as the engine operations to run in order.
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
                } else if c.kind == Kind::Mcp
                    && c.enable
                    && c.name == self.kanban_mcp
                    && c.target != Target::User
                {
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
            ops.push(if self.limits_scope == Scope::Project {
                Op::ProjectLimits(Some(l.clone()))
            } else {
                Op::Limits(Some(l.clone()))
            });
        }
        if self.limits_drop {
            ops.push(Op::ProjectLimits(None));
        }
        ops.extend(self.bundle_ops.values().cloned());
        ops.extend(self.auto.ops());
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

    /// The text of a plan: its notes, the files it keeps, and the diff of each changed file.
    fn plan_text(plan: &kit_core::Plan) -> String {
        let mut s = String::new();
        for n in &plan.notes {
            s.push_str(n);
            s.push('\n');
        }
        for k in &plan.kept {
            s.push_str(&format!("kept {}: {}\n", k.path.display(), k.reason));
        }
        for f in plan.visible() {
            s.push_str(&f.diff);
            s.push('\n');
        }
        if !plan.changed() {
            s.push_str("no file would change\n");
        }
        s
    }

    /// Plans the staged changes and shows the diff in a popup; nothing is written.
    fn preview(&mut self) {
        let ops = self.ops();
        if ops.is_empty() && !self.auto.has_extras() {
            self.mode = Mode::Message("nothing to apply".into());
            return;
        }
        match self.engine.plan_ops(&ops) {
            Ok(plan) => {
                let text = Self::plan_text(&plan) + &self.extra_text_auto();
                self.previewed = text.clone();
                self.auto.preview_scroll = 0;
                self.mode = Mode::Preview(text);
            }
            Err(e) => {
                self.commit_error_auto(&e.to_string());
                self.mode = Mode::Message(format!("error: {e}"));
            }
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
        let text = Self::plan_text(&plan) + &self.extra_text_auto();
        if text != self.previewed {
            self.previewed = text.clone();
            self.auto.preview_scroll = 0;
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
                self.limits_drop = false;
                self.bundle_ops.clear();
                self.binary_status.clear();
                self.cache.clear();
                let extra = self.after_commit_auto();
                self.mode = Mode::Message(format!(
                    "saved {} file(s). backups: {}.{extra}",
                    written.len(),
                    if backups.is_empty() {
                        "none".into()
                    } else {
                        backups.join(", ")
                    }
                ));
            }
            Err(e) => {
                self.commit_error_auto(&e.to_string());
                self.mode = Mode::Message(format!("error: {e}"));
            }
        }
    }

    /// Handles one key press and returns what the main loop should do next.
    pub fn on_key(&mut self, k: KeyEvent) -> Action {
        if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') {
            return Action::Interrupt; // never writes
        }
        match self.mode.clone() {
            Mode::Message(_) | Mode::Help => self.mode = Mode::List,
            Mode::JobHistory(_) => {
                // a long history scrolls; Esc, q or Enter close it
                match k.code {
                    KeyCode::Down | KeyCode::Char('j') => self.auto.history_scroll += 1,
                    KeyCode::Up | KeyCode::Char('k') => {
                        self.auto.history_scroll = self.auto.history_scroll.saturating_sub(1)
                    }
                    KeyCode::PageDown => self.auto.history_scroll += 10,
                    KeyCode::PageUp => {
                        self.auto.history_scroll = self.auto.history_scroll.saturating_sub(10)
                    }
                    KeyCode::Home => self.auto.history_scroll = 0,
                    _ => {
                        self.auto.history_scroll = 0;
                        self.mode = Mode::List;
                    }
                }
            }
            Mode::Preview(_) => match k.code {
                KeyCode::Char('y') => self.confirm(),
                KeyCode::Char('n') | KeyCode::Esc => self.mode = Mode::List,
                // a long diff scrolls: you see all of it before you write
                KeyCode::Down | KeyCode::Char('j') => self.auto.preview_scroll += 1,
                KeyCode::Up | KeyCode::Char('k') => {
                    self.auto.preview_scroll = self.auto.preview_scroll.saturating_sub(1)
                }
                KeyCode::PageDown => self.auto.preview_scroll += 10,
                KeyCode::PageUp => {
                    self.auto.preview_scroll = self.auto.preview_scroll.saturating_sub(10)
                }
                KeyCode::Home => self.auto.preview_scroll = 0,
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
            Mode::SetupFile(mut buf) => match k.code {
                KeyCode::Enter => self.stage_setup_update(&buf),
                KeyCode::Esc => self.mode = Mode::List,
                KeyCode::Backspace => {
                    buf.pop();
                    self.mode = Mode::SetupFile(buf);
                }
                KeyCode::Char(c) => {
                    buf.push(c);
                    self.mode = Mode::SetupFile(buf);
                }
                _ => {}
            },
            Mode::JobBudget(mut buf) => match k.code {
                KeyCode::Enter => self.stage_job_budget(&buf),
                KeyCode::Esc => self.mode = Mode::List,
                KeyCode::Backspace => {
                    buf.pop();
                    self.mode = Mode::JobBudget(buf);
                }
                KeyCode::Char(c) => {
                    buf.push(c);
                    self.mode = Mode::JobBudget(buf);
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
                if (tab == 8 || tab == 9) && self.auto_key(k) {
                    self.clamp();
                    return Action::None;
                }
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
                    KeyCode::Tab | KeyCode::Right => self.step_tab(1),
                    KeyCode::BackTab | KeyCode::Left => self.step_tab(-1),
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
                    KeyCode::Char('A') => self.open_usage_app(),
                    KeyCode::Char('U') if tab == 7 => self.toggle_bundle(true),
                    KeyCode::Char('I') if tab == 7 => self.mode = Mode::SetupFile(String::new()),
                    KeyCode::Char('m') if tab == 3 => self.cycle_agent_model(),
                    KeyCode::Char('d') if tab == 3 => {
                        if self.engine.env.harness == kit_core::Harness::Antigravity {
                            self.mode = Mode::Message(
                                "Antigravity subagents use a `tools:` allowlist rather than `disallowedTools`; use `m` to change the model".into(),
                            );
                        } else if let Some(name) = self.current_agent() {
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
                    KeyCode::Char('X') if tab == 6 => self.limits_drop_project(),
                    KeyCode::Char(c @ ('+' | '=' | '-' | 'x' | 'r')) if tab == 6 => {
                        self.limits_adjust(if c == '=' { '+' } else { c });
                    }
                    KeyCode::Char('a') => self.switch_harness(),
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

    /// Rows under the header: the totals line only on the tabs that list switchable pieces.
    fn footer_height(&self) -> u16 {
        match self.mode {
            Mode::List | Mode::Filter(_) | Mode::Deny(_) if self.tab < 6 => 2,
            _ => 1,
        }
    }

    /// Does this tab hold a staged change (in the current scope)?
    fn tab_pending(&self, tab: usize) -> bool {
        let s = self.scope;
        match tab {
            0..=5 => {
                let kinds = tab_kinds(tab);
                self.pending
                    .keys()
                    .any(|(sc, k, _)| *sc == s && kinds.contains(k))
                    || (tab == 3
                        && (self.force_model.is_some()
                            || self.agent_edits.keys().any(|(sc, _)| *sc == s)))
            }
            6 => {
                (self.limits_edit.is_some() && self.limits_scope == s)
                    || (self.limits_drop && s == Scope::Project)
            }
            7 => self.bundle_ops.keys().any(|(sc, _)| *sc == s) || self.auto.tab_has_staged(7),
            _ => self.auto.tab_has_staged(tab),
        }
    }

    /// Draws the whole screen: the tabs, the context line, the body and the footer, plus any popup.
    pub fn draw(&mut self, f: &mut Frame) {
        let area = f.area();
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Length(2),
                Constraint::Min(3),
                Constraint::Length(self.footer_height()),
            ])
            .split(area);
        self.draw_tabs(f, rows[0]);
        self.draw_context(f, rows[1]);
        match self.mode.clone() {
            Mode::Help => {
                // the help takes everything under the tab bar, the footer included
                let under = Rect {
                    x: area.x,
                    y: rows[1].y,
                    width: area.width,
                    height: area.bottom().saturating_sub(rows[1].y),
                };
                f.render_widget(Clear, under);
                self.draw_help(f, under);
                return;
            }
            Mode::Preview(text) => {
                f.render_widget(Clear, rows[2]);
                draw_preview(f, rows[2], &text, self.auto.preview_scroll);
            }
            Mode::Message(m) => {
                self.draw_body(f, rows[2]);
                let (title, color) = message_kind(&m);
                popup(f, rows[2], title, color, &m);
            }
            Mode::ConfirmQuit => {
                self.draw_body(f, rows[2]);
                popup(
                    f,
                    rows[2],
                    "Unsaved changes",
                    Color::Yellow,
                    "You have unsaved changes. Discard them and quit? y = discard, any other key = keep editing",
                );
            }
            Mode::JobHistory(id) => self.draw_history(f, rows[2], &id),
            Mode::SetupFile(buf) => {
                self.draw_body(f, rows[2]);
                popup(
                    f,
                    rows[2],
                    "Install or update a setup",
                    Color::Cyan,
                    &format!("Path of a setup file, or the name of a built-in one: daily-learn (an installed id is updated, a new id is installed): {buf}_\nEnter stages it, Esc cancels"),
                );
            }
            Mode::JobBudget(buf) => {
                self.draw_body(f, rows[2]);
                popup(
                    f,
                    rows[2],
                    "Change the budget",
                    Color::Cyan,
                    &format!("Most per run and most per day, in US dollars (for example 0.05 0.25; - keeps one as it is): {buf}_\nEnter stages it, Esc cancels"),
                );
            }
            Mode::List | Mode::Filter(_) | Mode::Deny(_) => self.draw_body(f, rows[2]),
        }
        self.draw_footer(f, rows[3]);
    }

    /// Draws the body of the current tab: Limits, Bundles, Jobs and Inbox have their own screens.
    fn draw_body(&mut self, f: &mut Frame, area: Rect) {
        match self.tab {
            6 => self.draw_limits(f, area),
            7 => self.draw_bundles(f, area),
            8 => self.draw_jobs(f, area),
            9 => self.draw_inbox(f, area),
            _ => self.draw_table(f, area),
        }
    }

    /// Three lines: the title with scope and pending count, the tabs, a rule.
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
        let (forced, forced_style) = match &self.force_model {
            Some(Some(m)) => (format!("  forced model: {m} (staged)"), st_pend()),
            Some(None) => ("  forced model: off (staged)".to_string(), st_pend()),
            None => (
                on_disk
                    .map(|m| format!("  forced model: {m}"))
                    .unwrap_or_default(),
                Style::default(),
            ),
        };
        let pending = self.pending_count();
        let harness_style = if self.engine.env.harness == kit_core::Harness::Antigravity {
            Style::default()
                .fg(Color::Magenta)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD)
        };
        let title = Line::from(vec![
            Span::raw(" "),
            Span::styled("kanban-kit", st_bold()),
            Span::styled(format!(" {}", env!("CARGO_PKG_VERSION")), st_dim()),
            Span::styled("  Scope: ", st_dim()),
            Span::styled(
                self.scope.as_str(),
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("  pending: ", st_dim()),
            Span::styled(
                pending.to_string(),
                if pending > 0 { st_pend() } else { st_dim() },
            ),
            Span::styled("  Agent: ", st_dim()),
            Span::styled(self.engine.env.harness.display_name(), harness_style),
            Span::styled(
                if self.engine.env.harness == kit_core::Harness::Antigravity {
                    String::new()
                } else {
                    forced
                },
                forced_style,
            ),
        ]);
        // Each tab is a padded chip; in a narrow terminal the long names are shortened
        // so that the last tab is never cut off.
        let active = self.active_tabs();
        let full: usize = active
            .iter()
            .map(|&i| self.tab_label(i, false).chars().count() + 2)
            .sum::<usize>()
            + active.len()
            - 1
            + 1;
        let use_short = (area.width as usize) < full;
        let short_full: usize = active
            .iter()
            .map(|&i| self.tab_label(i, use_short).chars().count() + 2)
            .sum::<usize>()
            + active.len()
            - 1
            + 1;
        let gap = usize::from((area.width as usize) >= short_full);
        let mut tabs = vec![Span::raw(" ")];
        for (pos, &i) in active.iter().enumerate() {
            if pos > 0 && gap == 1 {
                tabs.push(Span::raw(" "));
            }
            let n = self.tab_label(i, use_short);
            let chip = if i == self.tab {
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD | Modifier::REVERSED)
            } else {
                Style::default()
            };
            tabs.push(Span::styled(format!(" {n}"), chip));
            // the last cell of the chip carries a star when the tab holds a staged change
            if self.tab_pending(i) {
                tabs.push(Span::styled(
                    "*",
                    if i == self.tab { chip } else { st_pend() },
                ));
            } else {
                tabs.push(Span::styled(" ", chip));
            }
        }
        let line_at = |dy: u16| Rect {
            x: area.x,
            y: area.y + dy,
            width: area.width,
            height: u16::from(area.height > dy),
        };
        f.render_widget(Paragraph::new(title), line_at(0));
        f.render_widget(Paragraph::new(Line::from(tabs)), line_at(1));
        f.render_widget(
            Paragraph::new(Span::styled(
                "\u{2500}".repeat(area.width as usize),
                st_dim(),
            )),
            line_at(2),
        );
    }

    /// The Bundles tab: what kanban-kit can install, and what is installed in this scope.
    fn draw_bundles(&mut self, f: &mut Frame, area: Rect) {
        use kit_core::install::Dest;
        let bundles = kit_core::bundles::all().unwrap_or_default();
        let n = bundles.len();
        self.auto_load();
        let ns = self.auto.setup_count();
        let total = n + ns;
        let sel = self.sel[7].min(total.saturating_sub(1));
        let scope = self.scope;
        let title = Line::from(vec![
            Span::styled(" Bundles ", st_bold()),
            Span::styled(
                format!(
                    " {} scope  row {}/{total} ",
                    scope.as_str(),
                    if total == 0 { 0 } else { sel + 1 }
                ),
                st_dim(),
            ),
        ]);
        let block = panel(title);
        let inner = block.inner(area);
        f.render_widget(block, area);

        /// One row of the Bundles tab: its mark, its colour, and what it holds.
        struct Row3 {
            /// The mark before the bundle: [x] installed, [+] install, [^] upgrade, [-] removal, [ ] none.
            mark: &'static str,
            /// Colour of the mark: pending when a change is staged, on when installed, dim otherwise.
            mark_style: Style,
            /// Whether a change to this bundle is staged.
            staged: bool,
            /// The state text as coloured pieces, such as installed 1.2 or -> upgrade.
            state: Vec<(String, Style)>,
            /// What the bundle holds, as counts such as 2 skills, 1 hook.
            holds: String,
        }
        let mut info: Vec<Row3> = Vec::new();
        for b in &bundles {
            let have = self.bundle_version(scope, &b.name);
            let staged = self.bundle_ops.get(&(scope, b.name.clone()));
            let mark = match (staged, &have) {
                (Some(Op::Uninstall(_)), _) => "[-]",
                (Some(_), Some(_)) => "[^]",
                (Some(_), None) => "[+]",
                (None, Some(_)) => "[x]",
                (None, None) => "[ ]",
            };
            let mark_style = if staged.is_some() {
                st_pend()
            } else if have.is_some() {
                st_on()
            } else {
                st_dim()
            };
            // a staged change replaces the state: the mark and the star say it is not written yet
            let state = match (staged, &have) {
                (Some(Op::Uninstall(_)), _) => vec![("-> remove".to_string(), st_pend())],
                (Some(_), Some(_)) => vec![("-> upgrade".to_string(), st_pend())],
                (Some(_), None) => vec![("-> install".to_string(), st_pend())],
                (None, Some(v)) if *v == b.version => {
                    vec![(format!("installed {v}"), st_on())]
                }
                (None, Some(v)) => vec![(format!("installed {v} (old)"), st_warn())],
                (None, None) => vec![("not installed".to_string(), st_dim())],
            };
            // a skill counts once, however many files its folder holds
            let count = |d: Dest| {
                b.files
                    .iter()
                    .filter(|f| f.dest == d && skill_beside(b, f).is_none())
                    .count()
            };
            let holds = [
                (count(Dest::Agents), "agent"),
                (count(Dest::Skills), "skill"),
                (count(Dest::Rules), "rule"),
                (b.hooks.len(), "hook"),
            ]
            .iter()
            .filter(|(c, _)| *c > 0)
            .map(|(c, w)| format!("{c} {w}{}", if *c == 1 { "" } else { "s" }))
            .collect::<Vec<_>>()
            .join(", ");
            info.push(Row3 {
                mark,
                mark_style,
                staged: staged.is_some(),
                state,
                holds,
            });
        }
        let state_w = info
            .iter()
            .map(|r| {
                r.state
                    .iter()
                    .map(|(s, _)| s.chars().count())
                    .sum::<usize>()
            })
            .max()
            .unwrap_or(0)
            .max("State".len())
            .min(28) as u16;
        let ver_w = bundles
            .iter()
            .map(|b| b.version.chars().count())
            .max()
            .unwrap_or(0)
            .max("Version".len()) as u16;
        let holds_w = info
            .iter()
            .map(|r| r.holds.chars().count())
            .max()
            .unwrap_or(0)
            .max(5);
        let want_name = bundles
            .iter()
            .map(|b| b.name.chars().count() + 2)
            .max()
            .unwrap_or(10)
            .max(10);
        // the name gives way to the "Holds" column, but never below 10 columns
        let room = inner.width.saturating_sub(4 + ver_w + state_w + 8) as usize;
        let name_w = want_name.min(room.saturating_sub(holds_w)).max(10);
        let holds_col = room.saturating_sub(name_w).max(8);
        // with setups below the bundles the table gets more room, so their rows are in view
        let room_rows = if total > bundles.len() {
            (inner.height * 2 / 5).max(4)
        } else {
            (inner.height / 4).max(4)
        };
        let table_h = ((total + 1) as u16).min(room_rows);
        let table_area = Rect {
            height: table_h.min(inner.height),
            ..inner
        };
        let mut rows: Vec<Row> = bundles
            .iter()
            .zip(&info)
            .enumerate()
            .map(|(i, (b, r))| {
                let is_sel = i == sel;
                let st = |x: Style| if is_sel { Style::default() } else { x };
                let name_style = if r.staged {
                    st_pend()
                } else {
                    Style::default()
                };
                let mut name = vec![(truncate(&b.name, name_w.saturating_sub(2)), st(name_style))];
                if r.staged {
                    name.push((" *".to_string(), st(st_pend())));
                }
                let state: Vec<Span> = r
                    .state
                    .iter()
                    .map(|(s, x)| Span::styled(s.clone(), st(*x)))
                    .collect();
                Row::new(vec![
                    Cell::from(format!(" {}", r.mark)).style(st(r.mark_style)),
                    Cell::from(Line::from(fit_spans(name, name_w))),
                    Cell::from(b.version.clone()).style(st(st_dim())),
                    Cell::from(Line::from(state)),
                    Cell::from(truncate(&r.holds, holds_col)).style(st(st_dim())),
                ])
            })
            .collect();
        for i in 0..ns {
            let rec = self.auto.setup_rec(i);
            let id = rec["id"].as_str().unwrap_or("").to_string();
            let is_sel = n + i == sel;
            let st = |x: Style| if is_sel { Style::default() } else { x };
            let act = self.auto.setup_staged(&id);
            let (mark, mark_style, state) = match act {
                Some(auto_tabs::SetupAct::Remove) => ("[-]", st_pend(), "-> remove"),
                Some(auto_tabs::SetupAct::Update(..)) => ("[^]", st_pend(), "-> update"),
                None => ("[x]", st_on(), "installed"),
            };
            let count = rec["artifacts"].as_array().map(|a| a.len()).unwrap_or(0);
            rows.push(Row::new(vec![
                Cell::from(format!(" {mark}")).style(st(mark_style)),
                Cell::from(Line::from(fit_spans(
                    vec![(
                        id.clone(),
                        st(if act.is_some() {
                            st_pend()
                        } else {
                            Style::default()
                        }),
                    )],
                    name_w,
                ))),
                Cell::from(rec["version"].as_str().unwrap_or("").to_string()).style(st(st_dim())),
                Cell::from(truncate(state, state_w as usize)).style(st(if act.is_some() {
                    st_pend()
                } else {
                    st_on()
                })),
                Cell::from(format!(
                    "setup, {count} artifact{}",
                    if count == 1 { "" } else { "s" }
                ))
                .style(st(st_dim())),
            ]));
        }
        let table = Table::new(
            rows,
            [
                Constraint::Length(4),
                Constraint::Length(name_w as u16),
                Constraint::Length(ver_w),
                Constraint::Length(state_w),
                Constraint::Min(8),
            ],
        )
        .column_spacing(2)
        .header(Row::new(["", "Bundle", "Version", "State", "Holds"]).style(st_head()))
        .row_highlight_style(Style::default().add_modifier(Modifier::REVERSED));
        let mut ts = TableState::default();
        if total > 0 {
            ts.select(Some(sel));
        }
        f.render_stateful_widget(table, table_area, &mut ts);

        let Some(b) = bundles.get(sel) else {
            if sel >= n {
                self.draw_setup_detail(f, area, inner, table_h, sel - n);
            }
            return;
        };
        let sep_y = inner.y + table_h;
        if sep_y >= inner.bottom() {
            return;
        }
        // a rule that joins the frame, with the name of the selected bundle in it
        let head = format!(" {} {} ", b.name, b.version);
        let Some(detail) = draw_rule_and_detail(f, area, inner, sep_y, head) else {
            return;
        };
        let w = detail.width as usize;
        let have = self.bundle_version(scope, &b.name);
        let mut sections: Vec<Vec<Line>> = Vec::new();
        // what changes when `w` is pressed, and an upgrade the user may have missed
        let mut notes: Vec<Line> = Vec::new();
        if let Some(op) = self.bundle_ops.get(&(scope, b.name.clone())) {
            let what = match (op, &have) {
                (Op::Uninstall(_), _) => "removed from",
                (_, Some(_)) => "upgraded in",
                (_, None) => "installed in",
            };
            notes.extend(wrap_labeled(
                "Staged: ",
                &format!(
                    "will be {what} {} scope; w reviews the diff first",
                    scope.as_str()
                ),
                w,
                st_pend(),
                st_pend(),
            ));
        } else if let Some(v) = have.as_ref().filter(|v| **v != b.version) {
            notes.extend(wrap_labeled(
                "",
                &format!("installed {v}, {} available (U upgrades)", b.version),
                w,
                st_warn(),
                st_warn(),
            ));
        }
        sections.push(notes);
        sections.push(
            wrap(&b.description_for(self.engine.env.harness), w)
                .into_iter()
                .map(Line::from)
                .collect(),
        );
        // the files, in columns; the files beside a SKILL.md are a number on its line
        let items: Vec<(String, String)> = b
            .files
            .iter()
            .filter(|f| skill_beside(b, f).is_none())
            .map(|f| {
                let more = b
                    .files
                    .iter()
                    .filter(|o| skill_beside(b, o) == Some(f.path.as_str()))
                    .count();
                let more = match more {
                    0 => String::new(),
                    n => format!(" +{n} more"),
                };
                (format!("{}/", f.dest.as_str()), format!("{}{more}", f.path))
            })
            .collect();
        if !items.is_empty() {
            let cw = items
                .iter()
                .map(|(a, p)| a.chars().count() + p.chars().count())
                .max()
                .unwrap_or(1)
                + 2;
            let cols = (w / cw).clamp(1, items.len());
            let per = items.len().div_ceil(cols);
            let mut lines = Vec::new();
            for r in 0..per {
                let mut spans = Vec::new();
                for c in 0..cols {
                    if let Some((a, p)) = items.get(c * per + r) {
                        let text = a.chars().count() + p.chars().count();
                        spans.push(Span::styled(a.clone(), st_dim()));
                        spans.push(Span::raw(truncate(p, w.saturating_sub(a.chars().count()))));
                        if c + 1 < cols {
                            spans.push(Span::raw(" ".repeat(cw.saturating_sub(text))));
                        }
                    }
                }
                lines.push(Line::from(spans));
            }
            sections.push(lines);
        }
        // hooks that share their command are listed together
        let mut groups: Vec<(String, Vec<String>)> = Vec::new();
        for h in &b.hooks {
            let what = if h.kind == kit_core::install::HookKind::Prompt {
                "a small model checks the reply".to_string()
            } else {
                h.args.clone()
            };
            match groups.iter_mut().find(|(a, _)| *a == what) {
                Some((_, ev)) => ev.push(h.event.clone()),
                None => groups.push((what, vec![h.event.clone()])),
            }
        }
        let mut hooks: Vec<Line> = Vec::new();
        for (args, ev) in groups {
            hooks.extend(wrap_labeled(
                "hooks  ",
                &format!("{} -> {args}", ev.join(", ")),
                w,
                st_dim(),
                Style::default(),
            ));
        }
        let bins = {
            let mut docs = kit_core::plan::Docs::new(&self.engine.env, false);
            kit_core::install::hook_binaries(&mut docs, &b.name, self.target_of(scope))
                .unwrap_or_default()
        };
        for bin in bins {
            let status = self.binary_state(&bin);
            hooks.extend(wrap_labeled(
                "hook binary  ",
                &bin.display().to_string(),
                w,
                st_dim(),
                Style::default(),
            ));
            let color = if status.starts_with("MISSING") || status.starts_with("is not") {
                st_err()
            } else if status.contains("same as this one") {
                st_on()
            } else {
                st_warn()
            };
            hooks.extend(wrap_labeled("             ", &status, w, st_dim(), color));
        }
        sections.push(hooks);
        sections.retain(|s| !s.is_empty());
        let h = detail.height as usize;
        let body: usize = sections.iter().map(Vec::len).sum();
        let gaps = sections.len().saturating_sub(1);
        let mut lines: Vec<Line> = Vec::new();
        for (i, s) in sections.into_iter().enumerate() {
            if i > 0 && body + gaps <= h {
                lines.push(Line::from(""));
            }
            lines.extend(s);
        }
        if lines.len() > h {
            lines.truncate(h.saturating_sub(1));
            lines.push(Line::styled("\u{2026}", st_dim()));
        }
        f.render_widget(Paragraph::new(lines), detail);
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
        let fams = self.limit_families();
        let n_rows = self.limit_rows();
        let sel = self.sel[6].min(n_rows - 1);
        let is_agy = self.engine.env.harness == kit_core::Harness::Antigravity;
        let title = Line::from(vec![
            Span::styled(" Limits ", st_bold()),
            Span::styled(
                format!(
                    " subagents at once, per session  row {}/{} ",
                    sel + 1,
                    n_rows
                ),
                st_dim(),
            ),
        ]);
        let block = panel(title);
        let inner = block.inner(area);
        f.render_widget(block, area);
        let w = inner.width.saturating_sub(2) as usize;
        // what needs the user's attention comes first
        let mut banner: Vec<Line> = Vec::new();
        let proj_rel = if is_agy {
            ".agents/kanban-kit/limits.json"
        } else {
            ".claude/kanban-kit/limits.json"
        };
        let scope_note = if self.scope == Scope::User {
            "User limits: they apply to every project that has no limits file of its own."
                .to_string()
        } else if self.limits_drop {
            "This project's own limits file will be removed: the user's limits apply again."
                .to_string()
        } else if self.has_project_limits() {
            format!("This project's own limits ({proj_rel}); the user's are ignored here. X removes them.")
        } else {
            "This project has no limits of its own, so the user's apply. A change creates its own file, starting from them.".to_string()
        };
        banner.extend(wrap_labeled("", &scope_note, w, st_dim(), st_dim()));
        if self.limits_broken() {
            banner.extend(wrap_labeled(
                "! ",
                "limits.json cannot be read: no limit applies. Press r to replace it, or fix it by hand.",
                w,
                st_err().add_modifier(Modifier::BOLD),
                st_err(),
            ));
        }
        if !installed {
            let install_cmd = if is_agy {
                "kanban-kit --agent antigravity install limit-agents --scope user"
            } else {
                "kanban-kit install limit-agents --scope user"
            };
            banner.extend(wrap_labeled(
                "! ",
                &format!("The hook is not installed, so nothing is limited yet: {install_cmd}"),
                w,
                st_warn().add_modifier(Modifier::BOLD),
                st_warn(),
            ));
        }
        let banner_h = if banner.is_empty() {
            0
        } else {
            banner.len() as u16 + 1
        };
        let parts = Layout::default()
            .direction(Direction::Vertical)
            .horizontal_margin(1)
            .constraints([
                Constraint::Length(banner_h),
                Constraint::Length(n_rows as u16 + 1),
                Constraint::Min(0),
            ])
            .split(inner);
        if !banner.is_empty() {
            f.render_widget(Paragraph::new(banner), parts[0]);
        }
        let mut rows: Vec<Row> = Vec::new();
        for row in 0..n_rows {
            let (label, now, was) = if row < fams.len() {
                (
                    format!("{} subagents at once", fams[row]),
                    l.models.get(fams[row]).map(|n| n.to_string()),
                    disk.models.get(fams[row]).map(|n| n.to_string()),
                )
            } else if row == fams.len() {
                (
                    "all models together".to_string(),
                    l.total.map(|n| n.to_string()),
                    disk.total.map(|n| n.to_string()),
                )
            } else {
                (
                    "ignore a running one after (minutes)".to_string(),
                    Some(l.stale().to_string()),
                    Some(disk.stale().to_string()),
                )
            };
            let changed = now != was;
            let is_sel = row == sel;
            let value_style = match (&now, changed) {
                (_, true) => st_pend(),
                (None, _) => st_dim(),
                (Some(n), _) if n == "0" => st_err(),
                _ => st_bold(),
            };
            let st = |x: Style| if is_sel { Style::default() } else { x };
            let shown = now.unwrap_or_else(|| "no limit".into());
            let label_style = if changed { st_pend() } else { Style::default() };
            rows.push(Row::new(vec![
                Cell::from(format!("{label}{}", if changed { " *" } else { "" }))
                    .style(st(label_style)),
                Cell::from(shown).style(st(value_style)),
            ]));
        }
        let table = Table::new(
            rows,
            [
                Constraint::Length(40),
                Constraint::Length(12),
                Constraint::Min(0),
            ],
        )
        .header(Row::new(["Setting", "Limit"]).style(st_head()))
        .row_highlight_style(Style::default().add_modifier(Modifier::REVERSED));
        let mut ts = TableState::default().with_selected(Some(sel));
        f.render_stateful_widget(table, parts[1], &mut ts);
        let mut notes = wrap_labeled(
            "",
            "0 = this model is not allowed. Counted per session, not across sessions.",
            w,
            st_dim(),
            st_dim(),
        );
        let example_note = if is_agy {
            "A spawn needs room in its model's limit and in the total. r sets an example (pro 2, flash 4, flash_lite 8, total 6): it was not measured."
        } else {
            "A spawn needs room in its model's limit and in the total. r sets an example (opus 2, sonnet 4, haiku 8, total 6): it was not measured."
        };
        notes.extend(wrap_labeled("", example_note, w, st_dim(), st_dim()));
        let mut all = vec![Line::from("")];
        all.extend(notes);
        f.render_widget(Paragraph::new(all), parts[2]);
    }

    /// Draws the context line: the start-of-session size now, and after the staged changes.
    fn draw_context(&mut self, f: &mut Frame, area: Rect) {
        let (now, after, method) = self.context_now_after();
        let w = (area.width as usize).saturating_sub(1); // one column of margin
        let is_agy = self.engine.env.harness == kit_core::Harness::Antigravity;
        let full = |s: &context::Snapshot| {
            if is_agy {
                format!("{:.1}% of 1M", s.pct["1000000"])
            } else {
                format!(
                    "{:.1}% of 200k, {:.1}% of 1M",
                    s.pct["200000"], s.pct["1000000"]
                )
            }
        };
        let brief = |s: &context::Snapshot| {
            if is_agy {
                format!("{:.1}%", s.pct["1000000"])
            } else {
                format!("{:.1}%, {:.1}%", s.pct["200000"], s.pct["1000000"])
            }
        };
        let tiny = |s: &context::Snapshot| {
            if is_agy {
                format!("{:.1}%", s.pct["1000000"])
            } else {
                format!("{:.1}%/{:.1}%", s.pct["200000"], s.pct["1000000"])
            }
        };
        // Each variant is (label, number, percentages) for "now" and for "after"; wider
        // terminals get the long form so that now, after and the word "estimate" always fit.
        let seg = |label: &str, num: String, pct: String| -> Vec<(String, Style)> {
            vec![
                (label.to_string(), st_bold()),
                (num, st_bold()),
                (format!(" ({pct})"), st_dim()),
            ]
        };
        let len = |v: &[(String, Style)]| v.iter().map(|(s, _)| s.chars().count()).sum::<usize>();
        let (head, tail): (Segs, Segs) = match &after {
            Some(a) => {
                let d = a.tokens as i64 - now.tokens as i64;
                let sign = if d >= 0 { "+" } else { "-" };
                let dt = format!(" {sign}{}", d.unsigned_abs());
                let color = if a.tokens <= now.tokens {
                    st_on()
                } else {
                    st_err()
                }
                .add_modifier(Modifier::BOLD);
                let tail = |arrow: &str, label: &str, pct: String, est: &str| {
                    let mut v = vec![(arrow.to_string(), st_dim())];
                    v.push((format!("{label}~{}", a.tokens), color));
                    v.push((format!(" ({pct})"), st_dim()));
                    v.push((dt.clone(), color));
                    if !est.is_empty() {
                        v.push((est.to_string(), st_dim()));
                    }
                    v
                };
                let variants = [
                    (
                        seg(
                            "Start context: ",
                            format!("now ~{}", now.tokens),
                            full(&now),
                        ),
                        tail("  \u{2192}  ", "after ", brief(a), ""),
                    ),
                    (
                        seg(
                            "Start context: ",
                            format!("now ~{}", now.tokens),
                            brief(&now),
                        ),
                        tail(" \u{2192} ", "after ", brief(a), ""),
                    ),
                    (
                        seg("Context ", format!("now ~{}", now.tokens), tiny(&now)),
                        tail(" \u{2192} ", "", tiny(a), " est."),
                    ),
                ];
                variants
                    .iter()
                    .find(|(h, t)| len(h) + len(t) <= w)
                    .cloned()
                    .unwrap_or_else(|| variants[2].clone())
            }
            None => {
                let variants = [
                    (
                        seg(
                            "Start context: ",
                            format!("now ~{}", now.tokens),
                            full(&now),
                        ),
                        Vec::new(),
                    ),
                    (
                        seg(
                            "Start context: ",
                            format!("now ~{}", now.tokens),
                            brief(&now),
                        ),
                        Vec::new(),
                    ),
                    (
                        {
                            let mut v = seg("Context ", format!("now ~{}", now.tokens), tiny(&now));
                            v.push((" est.".to_string(), st_dim()));
                            v
                        },
                        Vec::new(),
                    ),
                ];
                variants
                    .iter()
                    .find(|(h, _)| len(h) <= w)
                    .cloned()
                    .unwrap_or_else(|| variants[2].clone())
            }
        };
        let mut l1 = vec![Span::raw(" ")];
        l1.extend(
            head.into_iter()
                .chain(tail)
                .map(|(s, st)| Span::styled(s, st)),
        );
        let how = match method.as_str() {
            "measured" => "measured from your recent sessions",
            "estimated" => "Antigravity configs & cached lazy MCP listings",
            _ => "model: no transcripts found",
        };
        let l2 = Line::styled(format!(" (estimate; {how})"), st_dim());
        f.render_widget(Paragraph::new(vec![Line::from(l1), l2]), area);
    }

    /// Draws the table of the current tab: one row per item, with its state, source and tokens.
    fn draw_table(&mut self, f: &mut Frame, area: Rect) {
        let vis = self.visible();
        let total = self.total_in_tab();
        let scope = self.scope;
        let wide = area.width >= 110;
        let (kind_w, tok_w, src_w): (u16, u16, u16) = if wide {
            (22, 7, 28)
        } else if area.width >= 70 {
            (13, 7, 20)
        } else {
            (9, 7, 0)
        };
        // box (with a margin), name, kind, tokens, source mark [, source]
        let cols: u16 = if src_w > 0 { 6 } else { 5 };
        let fixed = 4 + kind_w + tok_w + 1 + src_w;
        let name_w = area.width.saturating_sub(2 + fixed + (cols - 1)).max(8) as usize;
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
            let base = if eff { Style::default() } else { st_dim() };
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
            let (box_, box_style) = match (pend, eff) {
                (true, true) => ("[x]", st_pend()),
                (true, false) => ("[ ]", st_pend()),
                (false, true) => ("[x]", st_on()),
                (false, false) => ("[ ]", st_dim()),
            };
            // The selected row is drawn reversed as a whole, so its cells carry no colours.
            let st = |x: Style| if is_sel { plain } else { x };
            let name_style = if pend {
                base.fg(Color::Yellow).add_modifier(Modifier::BOLD)
            } else {
                base
            };
            // the star stays visible when a long name is cut
            let room = if pend {
                name_w.saturating_sub(2)
            } else {
                name_w
            };
            // a long name gives way to the model tag of an agent, never the other way round
            let tag_len = tag.chars().count();
            let name_text =
                if tag_len > 0 && i.name.chars().count() + tag_len > room && room > tag_len + 8 {
                    truncate(&i.name, room - tag_len)
                } else {
                    i.name.clone()
                };
            let mut name = fit_spans(vec![(name_text, st(name_style)), (tag, st(st_dim()))], room);
            if pend {
                name.push(Span::styled(" *", st(st_pend())));
            }
            let kind_text = match (i.controllable.as_str(), wide) {
                ("experimental", true) => format!("{} [experimental]", kind_label(i.kind)),
                ("experimental", false) => format!("{} [exp]", kind_label(i.kind)),
                ("no", _) => format!("{} [ro]", kind_label(i.kind)),
                _ => kind_label(i.kind).to_string(),
            };
            let kind_style = if i.controllable == "yes" {
                st_dim()
            } else {
                st_warn()
            };
            let src_style = st(st_dim());
            let mut cells = vec![
                Cell::from(format!(" {box_}")).style(st(box_style)),
                Cell::from(Line::from(name)),
                Cell::from(kind_text).style(st(kind_style)),
                Cell::from(Line::from(i.est_tokens.to_string()).alignment(Alignment::Right))
                    .style(st(base)),
                Cell::from(source_mark(&i.est_source)).style(src_style),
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
                Cell::from(msg).style(st_dim()),
            ]));
        }
        let title = match (&self.mode, self.error.as_ref()) {
            (_, Some(_)) => Line::styled(format!(" {} ", TABS[self.tab]), st_err()),
            (Mode::Deny(b), _) => {
                // the end of what is typed stays visible
                let label = "tools this agent may not use: ";
                let room = (area.width as usize).saturating_sub(label.len() + 6);
                let n = b.chars().count();
                let typed = if n > room {
                    let tail: String = b.chars().skip(n - room.saturating_sub(1)).collect();
                    format!("\u{2026}{tail}")
                } else {
                    b.clone()
                };
                Line::styled(format!(" {label}{typed}_ "), st_warn())
            }
            (Mode::Filter(b), _) => {
                Line::styled(format!(" /{b}_  ({}/{total} match) ", vis.len()), st_warn())
            }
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
                Line::from(vec![
                    Span::styled(format!(" {} ", self.tab_label(self.tab, false)), st_bold()),
                    Span::styled(format!(" {flt}  sort: {sort} "), st_dim()),
                ])
            }
        };
        let mut widths = vec![
            Constraint::Length(4),
            Constraint::Min(8),
            Constraint::Length(kind_w),
            Constraint::Length(tok_w),
            Constraint::Length(1),
        ];
        let mut head = vec![
            Cell::from(""),
            Cell::from("Name"),
            Cell::from("Kind"),
            Cell::from(Line::from("Tokens").alignment(Alignment::Right)),
            Cell::from(""),
        ];
        if src_w > 0 {
            widths.push(Constraint::Length(src_w));
            head.push(Cell::from("Source"));
        }
        let table = Table::new(rows, widths)
            .header(Row::new(head).style(st_head()))
            .row_highlight_style(Style::default().add_modifier(Modifier::REVERSED))
            .block(panel(title));
        if vis.is_empty() {
            self.table_state.select(None);
        } else {
            self.table_state.select(Some(err_rows + selected));
        }
        f.render_stateful_widget(table, area, &mut self.table_state);
        if vis.len() > page && page > 0 && area.height > 2 {
            let mut sb = ScrollbarState::new(vis.len())
                .position(selected)
                .viewport_content_length(page);
            f.render_stateful_widget(
                Scrollbar::new(ScrollbarOrientation::VerticalRight)
                    .begin_symbol(None)
                    .end_symbol(None)
                    .track_symbol(Some("\u{2502}"))
                    .thumb_symbol("\u{2503}"),
                Rect {
                    y: area.y + 1,
                    height: area.height - 2,
                    ..area
                },
                &mut sb,
            );
        }
        if let (Some(e), true) = (&self.error, area.height >= 4 && area.width > 4) {
            let msg = truncate(&format!("! {}", shorten_paths(e)), area.width as usize - 3);
            let r = Rect {
                x: area.x + 2,
                y: area.y + 2,
                width: area.width - 3,
                height: 1,
            };
            f.render_widget(
                Paragraph::new(msg).style(st_err().add_modifier(Modifier::BOLD)),
                r,
            );
        }
    }

    /// Draws the key help popup: shared keys, per-tab keys and how to read the screen.
    fn draw_help(&self, f: &mut Frame, area: Rect) {
        let key_w = 32;
        let k = |keys: &str, what: &str| {
            Line::from(vec![
                Span::styled(format!("  {keys:<key_w$}"), st_bold()),
                Span::raw(what.to_string()),
            ])
        };
        let note = |label: &str, text: &str| {
            Line::from(vec![
                Span::styled(format!("  {label:<10}"), st_bold()),
                Span::raw(text.to_string()),
            ])
        };
        let more = |text: &str| Line::from(format!("  {:<10}{text}", ""));
        let moving = vec![
            k("Tab / Shift+Tab / Left / Right", "switch tab"),
            k("Up / Down / j / k", "move"),
            k("PageUp / PageDown, Home / End", "page, first / last row"),
        ];
        let changing = vec![
            k("space", "toggle the row (Bundles: install or remove)"),
            k("a,  K,  A", "switch agent;  K: Kanban;  A: usage window"),
            k("u / p,  s", "user / project scope;  sort tokens / name"),
            k("/", "filter (Enter keep, Esc clear)"),
            k(
                "w (Enter too, except on Jobs)",
                "review the diff, then y or n",
            ),
            k("q or Esc,  ?", "quit (asks if unsaved);  this help"),
            k("Ctrl+C", "quit at once and never write"),
        ];
        let per_tab = vec![
            Line::from("  Agents: m model, d deny, F force.  Limits: + - x r X (drop project's).  Bundles: U upgrade"),
            Line::from("  Bundles: I install a setup file; setup row: space removes, U updates"),
            Line::from("  Jobs: space on/off, r run now, b budget, Enter history"),
            Line::from("  Inbox: space or a approve, x reject, e edit, D done by hand, f forget"),
        ];
        let legend = vec![
            note(
                "Colours",
                "green [x] on, grey [ ] off, yellow * pending change, red error,",
            ),
            more("reversed row = cursor. [exp] experimental, [ro] read-only here."),
            note(
                "Tokens",
                "m measured, f listing line, r research, ? unknown.",
            ),
            more("All numbers are estimates (characters / 3.18)."),
        ];
        let inner_h = area.height.saturating_sub(2) as usize;
        let flat = moving.len() + changing.len() + per_tab.len() + 1 + legend.len();
        let sections: Vec<(&str, Vec<Line>)> = vec![
            ("Move", moving),
            ("Change", changing),
            ("Per tab", per_tab),
            ("Reading the screen", legend),
        ];
        let roomy = inner_h >= flat + sections.len() * 2 - 1;
        let mut lines: Vec<Line> = Vec::new();
        for (i, (head, body)) in sections.into_iter().enumerate() {
            if roomy {
                if i > 0 {
                    lines.push(Line::from(""));
                }
                lines.push(Line::styled(
                    format!(" {head}"),
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ));
            } else if i == 3 {
                lines.push(Line::from(""));
            }
            lines.extend(body);
        }
        let title = Line::from(vec![
            Span::styled(" Keys ", st_bold()),
            Span::styled(" any key closes ", st_dim()),
        ]);
        f.render_widget(Paragraph::new(lines).block(panel(title)), area);
    }

    /// What the keys do now: the hints of the current screen, fitted to the width.
    fn hints(&self) -> (Hints, Hints) {
        let tail = vec![("?", "help"), ("q", "quit")];
        match &self.mode {
            Mode::Preview(_) => (
                vec![
                    ("y", "write"),
                    ("n/Esc", "back"),
                    ("Up/Down/PageUp/PageDown", "scroll"),
                ],
                vec![],
            ),
            Mode::Message(_) => (vec![("any key", "close")], vec![]),
            Mode::ConfirmQuit => (
                vec![("y", "discard and quit"), ("any other key", "keep editing")],
                vec![],
            ),
            Mode::Filter(_) => (vec![("Enter", "keep"), ("Esc", "clear")], vec![]),
            Mode::Deny(_) => (
                vec![
                    ("Enter", "stage"),
                    ("Esc", "cancel"),
                    ("none", "clears the list"),
                ],
                vec![],
            ),
            Mode::Help => (vec![], vec![]),
            Mode::JobHistory(_) => (
                vec![("Up/Down/PageUp/PageDown", "scroll"), ("Esc", "close")],
                vec![],
            ),
            Mode::SetupFile(_) | Mode::JobBudget(_) => {
                (vec![("Enter", "stage"), ("Esc", "cancel")], vec![])
            }
            Mode::List => {
                let base: Vec<(&'static str, &'static str)> = match self.tab {
                    3 => vec![
                        ("space", "toggle"),
                        ("m", "model"),
                        ("d", "deny"),
                        ("F", "force"),
                        ("w", "apply"),
                        ("u/p", "scope"),
                        ("s", "sort"),
                        ("/", "filter"),
                    ],
                    6 => vec![
                        ("+/-", "change"),
                        ("x", "no limit"),
                        ("r", "example"),
                        ("X", "drop project's"),
                        ("u/p", "scope"),
                        ("w", "apply"),
                    ],
                    7 => vec![
                        ("space", "install / remove"),
                        ("U", "upgrade"),
                        ("I", "setup file"),
                        ("w", "apply"),
                        ("u/p", "scope"),
                    ],
                    8 => vec![
                        ("space", "on/off"),
                        ("r", "run now"),
                        ("b", "budget"),
                        ("Enter", "history"),
                        ("w", "apply"),
                    ],
                    9 => vec![
                        ("space", "approve"),
                        ("x", "reject"),
                        ("e", "edit"),
                        ("D", "done"),
                        ("f", "forget"),
                        ("w", "diff"),
                    ],
                    1 | 2 => vec![
                        ("space", "toggle"),
                        ("w", "apply"),
                        ("a", "agent"),
                        ("/", "filter"),
                        ("u/p", "scope"),
                        ("s", "sort"),
                        ("K", "kanban"),
                    ],
                    _ => vec![
                        ("space", "toggle"),
                        ("w", "apply"),
                        ("a", "agent"),
                        ("/", "filter"),
                        ("u/p", "scope"),
                        ("s", "sort"),
                    ],
                };
                (base, tail)
            }
        }
    }

    /// Draws the footer: the key hints for the current mode and tab, and the totals.
    fn draw_footer(&mut self, f: &mut Frame, area: Rect) {
        let w = (area.width as usize).saturating_sub(1);
        let mut lines: Vec<Line> = Vec::new();
        if self.footer_height() == 2 {
            let total = self.total_tokens();
            let first = format!("Listed pieces on: ~{total} tokens (estimate)");
            let legend = if self.engine.env.harness == kit_core::Harness::Antigravity {
                "   f=frontmatter c=cached ?=unknown"
            } else {
                "   m=measured f=frontmatter r=research ?=unknown"
            };
            let fixed = self.cal.fixed().map(|x| x.total());
            let mut variants: Vec<String> = Vec::new();
            if let Some(x) = fixed {
                variants.push(format!(
                    "{first}   Not switchable: ~{x} (system prompt, environment)"
                ));
                variants.push(format!("{first}   Not switchable: ~{x}"));
            }
            variants.push(first.clone());
            let text = variants
                .into_iter()
                .find(|v| v.chars().count() <= w)
                .unwrap_or_else(|| truncate(&first, w));
            let mut spans = vec![Span::raw(" ")];
            // the label is quiet, the figure is not
            match text.split_once("tokens") {
                Some((a, b)) => {
                    let (label, num) = a.split_at(a.find('~').unwrap_or(0));
                    spans.push(Span::styled(label.to_string(), st_dim()));
                    spans.push(Span::styled(format!("{num}tokens"), st_bold()));
                    spans.push(Span::styled(b.to_string(), st_dim()));
                }
                None => spans.push(Span::styled(text.clone(), st_dim())),
            }
            if text.chars().count() + legend.chars().count() <= w {
                spans.push(Span::styled(legend, st_dim()));
            }
            lines.push(Line::from(spans));
        }
        let (base, tail) = self.hints();
        let width = |v: &[(&str, &str)]| -> usize {
            v.iter()
                .map(|(k, d)| k.chars().count() + 1 + d.chars().count() + 2)
                .sum::<usize>()
        };
        let mut shown: Vec<(&str, &str)> = Vec::new();
        for item in &base {
            let mut probe = shown.clone();
            probe.push(*item);
            if width(&probe) + width(&tail) <= w + 2 {
                shown = probe;
            } else {
                break;
            }
        }
        shown.extend(tail.iter().copied());
        if width(&shown) > w + 2 {
            shown = tail.iter().copied().take(1).collect();
        }
        let mut spans = vec![Span::raw(" ")];
        for (i, (k, d)) in shown.iter().enumerate() {
            if i > 0 {
                spans.push(Span::raw("  "));
            }
            spans.push(Span::styled(k.to_string(), st_bold()));
            spans.push(Span::styled(format!(" {d}"), st_dim()));
        }
        lines.push(Line::from(spans));
        f.render_widget(Paragraph::new(lines), area);
    }
}

// ---- the look: a few styles, each with one meaning ----

/// Pieces of one line, each with its own style.
type Segs = Vec<(String, Style)>;
/// (key, what it does) pairs shown in the footer.
type Hints = Vec<(&'static str, &'static str)>;

/// Dimmed text, for hints, counts and secondary details.
fn st_dim() -> Style {
    Style::default().fg(Color::DarkGray)
}
/// Bold text, for titles and names.
fn st_bold() -> Style {
    Style::default().add_modifier(Modifier::BOLD)
}
/// On, good, saved.
fn st_on() -> Style {
    Style::default().fg(Color::Green)
}
/// A staged change that is not written yet.
fn st_pend() -> Style {
    Style::default()
        .fg(Color::Yellow)
        .add_modifier(Modifier::BOLD)
}
/// Needs a look: experimental, read-only, old, not installed.
fn st_warn() -> Style {
    Style::default().fg(Color::Yellow)
}
/// Red text, for errors and files that cannot be read.
fn st_err() -> Style {
    Style::default().fg(Color::Red)
}
/// The column headers of a table.
fn st_head() -> Style {
    Style::default()
        .fg(Color::DarkGray)
        .add_modifier(Modifier::BOLD)
}

/// The frame of every panel: rounded, in the terminal's own colour.
fn panel<'a>(title: Line<'a>) -> Block<'a> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(title)
}

/// The path of the `SKILL.md` a skill's other file stands beside; `None` for any other file.
fn skill_beside<'a>(
    b: &'a kit_core::install::Bundle,
    f: &kit_core::install::BundleFile,
) -> Option<&'a str> {
    let (dir, name) = f.path.split_once('/')?;
    if f.dest != kit_core::install::Dest::Skills || name == "SKILL.md" {
        return None;
    }
    let main = format!("{dir}/SKILL.md");
    b.files
        .iter()
        .find(|o| o.dest == f.dest && o.path == main)
        .map(|o| o.path.as_str())
}

/// Greedy word wrap to `w` columns; a word longer than `w` is cut.
fn wrap(text: &str, w: usize) -> Vec<String> {
    let w = w.max(1);
    let mut out = Vec::new();
    for para in text.split('\n') {
        let mut cur = String::new();
        let mut n = 0usize;
        for word in para.split_whitespace() {
            let mut word: Vec<char> = word.chars().collect();
            while word.len() > w {
                if n > 0 {
                    out.push(std::mem::take(&mut cur));
                    n = 0;
                }
                out.push(word.drain(..w).collect());
            }
            if word.is_empty() {
                continue;
            }
            if n > 0 && n + 1 + word.len() > w {
                out.push(std::mem::take(&mut cur));
                n = 0;
            }
            if n > 0 {
                cur.push(' ');
                n += 1;
            }
            n += word.len();
            cur.extend(word);
        }
        out.push(cur);
    }
    out
}

/// `text` wrapped under a label; the next lines are indented as far as the label is wide.
fn wrap_labeled(
    label: &str,
    text: &str,
    w: usize,
    label_style: Style,
    text_style: Style,
) -> Vec<Line<'static>> {
    let lw = label.chars().count();
    wrap(text, w.saturating_sub(lw).max(1))
        .into_iter()
        .enumerate()
        .map(|(i, l)| {
            let head = if i == 0 {
                label.to_string()
            } else {
                " ".repeat(lw)
            };
            Line::from(vec![
                Span::styled(head, label_style),
                Span::styled(l, text_style),
            ])
        })
        .collect()
}

/// Styled pieces cut to `max` columns together, ending in an ellipsis when something was cut.
fn fit_spans(segs: Vec<(String, Style)>, max: usize) -> Vec<Span<'static>> {
    let total: usize = segs.iter().map(|(s, _)| s.chars().count()).sum();
    if total <= max {
        return segs.into_iter().map(|(s, x)| Span::styled(s, x)).collect();
    }
    let mut left = max.saturating_sub(1);
    let mut out = Vec::new();
    let mut last = Style::default();
    for (s, x) in segs {
        if left == 0 {
            break;
        }
        let take = s.chars().count().min(left);
        out.push(Span::styled(s.chars().take(take).collect::<String>(), x));
        last = x;
        left -= take;
    }
    out.push(Span::styled("\u{2026}", last));
    out
}

/// Title and colour of a message by what it says.
fn message_kind(m: &str) -> (&'static str, Color) {
    if m.starts_with("error") || m.starts_with("not staged") {
        ("Error", Color::Red)
    } else if m.starts_with("saved") {
        ("Saved", Color::Green)
    } else {
        ("Notice", Color::Yellow)
    }
}

/// A rule across the panel, at row `sep_y`, that joins the frame and carries `head`; returns the
/// area under it for the details, or `None` when there is no room left.
fn draw_rule_and_detail(
    f: &mut Frame,
    area: Rect,
    inner: Rect,
    sep_y: u16,
    head: String,
) -> Option<Rect> {
    let fill = (area.width as usize).saturating_sub(head.chars().count() + 3);
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::raw("\u{251c}\u{2500}"),
            Span::styled(head, st_bold()),
            Span::raw(format!("{}\u{2524}", "\u{2500}".repeat(fill))),
        ])),
        Rect {
            x: area.x,
            y: sep_y,
            width: area.width,
            height: 1,
        },
    );
    let detail = Rect {
        x: inner.x + 1,
        y: sep_y + 1,
        width: inner.width.saturating_sub(2),
        height: inner.bottom().saturating_sub(sep_y + 1),
    };
    (detail.height != 0 && detail.width != 0).then_some(detail)
}

/// A box over the middle of `body`, sized to its text; what is under it is dimmed.
fn popup(f: &mut Frame, body: Rect, title: &str, color: Color, text: &str) {
    let area = f.buffer_mut().area;
    let under = body.intersection(area);
    let buf = f.buffer_mut();
    for y in under.top()..under.bottom() {
        for x in under.left()..under.right() {
            buf[(x, y)].modifier.insert(Modifier::DIM);
        }
    }
    let width = body.width.min(78);
    let lines = wrap(text, (width as usize).saturating_sub(4));
    let height = (lines.len() as u16 + 2).min(body.height);
    let r = Rect {
        x: body.x + (body.width - width) / 2,
        y: body.y + (body.height - height) / 2,
        width,
        height,
    };
    let style = Style::default().fg(color);
    f.render_widget(Clear, r);
    f.render_widget(
        Paragraph::new(lines.into_iter().map(Line::from).collect::<Vec<_>>()).block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(style)
                .padding(Padding::horizontal(1))
                .title(Span::styled(
                    format!(" {title} "),
                    style.add_modifier(Modifier::BOLD),
                )),
        ),
        r,
    );
}

/// Draws the diff preview: the added and removed line counts, then the coloured diff.
fn draw_preview(f: &mut Frame, area: Rect, text: &str, scroll: u16) {
    let added = text
        .lines()
        .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
        .count();
    let removed = text
        .lines()
        .filter(|l| l.starts_with('-') && !l.starts_with("---"))
        .count();
    let title = Line::from(vec![
        Span::styled(" Diff preview ", st_bold()),
        Span::styled(format!("+{added}"), st_on()),
        Span::raw(" "),
        Span::styled(format!("-{removed} "), st_err()),
    ]);
    let lines = diff_lines(text, (area.width as usize).saturating_sub(4));
    let scroll = scroll.min(lines.len().saturating_sub(1) as u16);
    f.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .scroll((scroll, 0))
            .block(panel(title).padding(Padding::horizontal(1))),
        area,
    );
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

/// The label a table shows for an item kind; a desktop tool shows as desktop.
fn kind_label(k: Kind) -> &'static str {
    match k {
        Kind::Desktop => "desktop",
        other => other.as_str(),
    }
}

/// Colour a unified diff: added green, removed red, hunk headers cyan, unchanged lines quiet.
/// A file header that is wider than `w` is broken after a slash instead of in the middle of a name.
fn diff_lines(text: &str, w: usize) -> Vec<Line<'static>> {
    let mut out = Vec::new();
    for l in text.lines() {
        let style = if l.starts_with("+++") || l.starts_with("---") {
            st_bold()
        } else if l.starts_with('+') {
            st_on()
        } else if l.starts_with('-') {
            st_err()
        } else if l.starts_with("@@") {
            Style::default().fg(Color::Cyan)
        } else if l.starts_with("warning") || l.starts_with("The files changed") {
            st_pend()
        } else if l.starts_with(' ') {
            st_dim()
        } else {
            Style::default()
        };
        let header = l.starts_with("+++ ") || l.starts_with("--- ");
        if header && w > 8 && l.chars().count() > w {
            let mut rest: Vec<char> = l.chars().collect();
            let mut first = true;
            while !rest.is_empty() {
                let room = if first { w } else { w - 4 };
                let cut = if rest.len() <= room {
                    rest.len()
                } else {
                    rest[..room]
                        .iter()
                        .rposition(|c| *c == '/' || *c == '\\')
                        .map(|p| p + 1)
                        .filter(|p| *p > 1)
                        .unwrap_or(room)
                };
                let piece: String = rest.drain(..cut).collect();
                out.push(Line::styled(
                    if first { piece } else { format!("    {piece}") },
                    style,
                ));
                first = false;
            }
        } else {
            out.push(Line::styled(l.to_string(), style));
        }
    }
    out
}

/// Set while files are being written: the watchdog must not end the process half-way.
static COMMITTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Set by SIGTERM or SIGHUP: the loop ends and the terminal is restored.
static TERMINATE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Signal handler for SIGTERM and SIGHUP: it only sets the TERMINATE flag.
#[cfg(unix)]
extern "C" fn on_terminate(_: libc::c_int) {
    TERMINATE.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// False when the terminal we draw on has gone away (hang-up).
#[cfg(unix)]
fn terminal_alive() -> bool {
    let mut t = std::mem::MaybeUninit::<libc::termios>::uninit();
    unsafe { libc::tcgetattr(1, t.as_mut_ptr()) == 0 }
}

/// Windows has no hang-up signal and no `tcgetattr`: a closed console ends the process itself.
#[cfg(not(unix))]
fn terminal_alive() -> bool {
    true
}

/// Runs the interactive TUI until the user quits, then restores the terminal.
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
    #[cfg(unix)]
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
                // about once a second: reread the run history and the inbox, so a run that
                // was started here (or elsewhere) shows its progress
                if app.auto_tick() {
                    dirty = true;
                }
                continue;
            }
            match event::read()? {
                Event::Key(k) if k.kind == KeyEventKind::Press => {
                    match app.on_key(k) {
                        Action::Quit => return Ok(false),
                        Action::Interrupt => return Ok(true),
                        Action::None => {}
                    }
                    // `e` in the Inbox: leave the screen, edit in $EDITOR, come back
                    if let Some((id, text)) = app.auto.editor.take() {
                        let _ = disable_raw_mode();
                        let _ = crossterm::execute!(std::io::stdout(), LeaveAlternateScreen);
                        let edited = crate::auto::edit_in_editor(&text);
                        enable_raw_mode()?;
                        crossterm::execute!(std::io::stdout(), EnterAlternateScreen)?;
                        term.clear()?;
                        match edited {
                            Ok(t) => app.apply_edit(id, &t),
                            Err(e) => app.mode = Mode::Message(format!("not changed: {e}")),
                        }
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
