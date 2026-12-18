//! The Sessions screen (board `Sessions`): the session list of the week. Filter buttons, three
//! totals and a table with a sticky header. `--sample` and real data go through the same code:
//! both give a `Loaded` (rows and the aggregate of the week's rows the table does not list), and
//! one `show` draws it.
//!
//! Where the board measures a table cell or a row of text by its DOM box, the cell's text is
//! recorded with that box (`cell_text`), as `design_test` compares it with the board's `rects.json`.

use crate::sample::sessions::Data as SampleData;
use crate::state::{Route, State};
use crate::theme::{self, Face, TextStyle};
use crate::widgets::statecard::Spec;
use crate::widgets::{
    button,
    card::Card,
    header, icon, pillbtn,
    record::{self, Element},
    row, table,
    tag::Tag,
    text,
};
use egui::{text::LayoutJob, Color32, Context, Id, Pos2, Rect, Sense, Ui};
use std::sync::Arc;

/// Margin in px between the content area and the page at its left, right and bottom edges.
pub const LEFT: f32 = 24.0;
/// Seconds since its last write within which a session still counts as running.
const NOW_WINDOW_S: i64 = 120;

// type styles this board uses that `theme` has no constant for
/// Mono 12 px text for a session id, under its name in the first table cell.
pub const T_ID: TextStyle = style(Face::Mono500, 12.0, 16.0);
/// Semi-bold 13 px text for the session name in the first cell of a table row.
pub const T_NAME: TextStyle = style(Face::Sans600, 13.0, 20.0);
/// The words shown in the name cell of a session that has no name.
pub const NO_NAME: &str = "Chưa đặt tên";
/// 13 px text for a lines cell that holds a count.
pub const T_TD13: TextStyle = style(Face::Sans400, 13.0, 20.0);
/// 12 px text for a lines cell that says why its count is missing.
pub const T_TD12: TextStyle = style(Face::Sans400, 12.0, 20.0);

/// A text style from its face, size and line height, with no letter spacing.
pub const fn style(face: Face, size: f32, line: f32) -> TextStyle {
    TextStyle {
        face,
        size,
        line,
        spacing_em: 0.0,
        upper: false,
    }
}

// ---------------------------------------------------------------- the data

/// Where a session stands in the list: running, finished, or ended with an error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// The session is still writing its transcript.
    Running,
    /// The session has finished.
    Done,
    /// The session ended with an error.
    Error,
}

impl Status {
    /// The status word shown in the pill, in Vietnamese.
    pub fn label(self) -> &'static str {
        match self {
            Status::Running => "Đang chạy",
            Status::Done => "Xong",
            Status::Error => "Lỗi",
        }
    }
    /// The pale fill colour of the status pill.
    pub fn soft(self) -> Color32 {
        match self {
            Status::Running => theme::LAVENDER_SOFT,
            Status::Done => theme::MINT_SOFT,
            Status::Error => theme::CORAL_SOFT,
        }
    }
    /// The colour of the dot in the status pill.
    pub fn dot(self) -> Color32 {
        match self {
            Status::Running => theme::LAVENDER,
            Status::Done => theme::MINT,
            Status::Error => theme::CORAL,
        }
    }
    /// The status pill of a row: 24 px, with its dot (pulsing while running).
    pub fn pill(self) -> Tag<'static> {
        Tag::new(self.label(), self.soft())
            .dot(self.dot())
            .pulse(self == Status::Running)
    }
}

/// What the cost cell of a session shows: a dollar amount, or why there is none.
#[derive(Clone, Debug, PartialEq)]
pub enum CostCell {
    /// The session still runs: its cost is not final.
    Pending,
    /// A dollar cost that Claude Code recorded.
    Usd(f64),
    /// Computed from the price table, not recorded by Claude Code.
    Estimate(f64),
    /// The model has no price, so there is no cost.
    NotPriced,
    /// The session has no usage records.
    NoUsage,
    /// The main transcript was deleted, so the cost cannot be worked out.
    MainDeleted,
}

impl CostCell {
    /// The cost as text for a table cell.
    pub fn label(&self) -> String {
        match self {
            CostCell::Pending => "đang tính".into(),
            CostCell::Usd(u) => fmt_usd(*u),
            CostCell::Estimate(u) => format!("{} est.", fmt_usd(*u)),
            CostCell::NotPriced => kit_usage::NOT_PRICED.into(),
            CostCell::NoUsage => "no usage".into(),
            CostCell::MainDeleted => "main transcript deleted".into(),
        }
    }
    /// The dollar amount of a recorded or estimated cost, or None for the other cases.
    pub fn usd(&self) -> Option<f64> {
        match self {
            CostCell::Usd(u) | CostCell::Estimate(u) => Some(*u),
            _ => None,
        }
    }
}

/// One session in the table: what its row shows, and what the filters and sorts read.
#[derive(Clone, Debug)]
pub struct Row {
    /// The full session id; the table shows its first six characters.
    pub id: String,
    /// The session's name from its transcript; None shows "Chưa đặt tên" in the table.
    pub title: Option<String>,
    /// Epoch seconds of the start, for sorting; None when not recorded.
    pub started: Option<i64>,
    /// The "Thời gian" cell, as the board words it.
    pub when: String,
    /// The project name shown in the table.
    pub project: String,
    /// The folder under `projects/` (the project filter accepts either name).
    pub project_dir: String,
    /// The repository the session belongs to (`repo_key`): what Projects filters by when two
    /// repositories share a folder name.
    pub repo: String,
    /// The model, shortened (for example opus-4), or not recorded.
    pub model: String,
    /// None: the Claude Code version did not record it.
    pub effort: Option<String>,
    /// The Claude Code version that wrote the session, when it is recorded.
    pub version: Option<String>,
    /// Total tokens of the session, its main agent and subagents together.
    pub tokens: u64,
    /// The cost cell of the row.
    pub cost: CostCell,
    /// A forked session: its cost is its own part only.
    pub fork: bool,
    /// The main agent and its subagents: the number of agents of the session.
    pub agents: usize,
    /// None: not recorded (or the session still runs).
    pub lines: Option<(u64, u64)>,
    /// Running, done or error, as the row shows it.
    pub status: Status,
    /// True when the session started within the last seven days.
    pub in_week: bool,
    /// True for a session run in a throw-away folder; hidden unless the sandbox filter is on.
    pub sandbox: bool,
}

impl Default for Row {
    fn default() -> Self {
        Self {
            title: None,
            id: String::new(),
            started: None,
            when: String::new(),
            project: String::new(),
            project_dir: String::new(),
            repo: String::new(),
            model: String::new(),
            effort: None,
            version: None,
            tokens: 0,
            cost: CostCell::NoUsage,
            fork: false,
            agents: 1,
            lines: None,
            status: Status::Done,
            in_week: true,
            sandbox: false,
        }
    }
}

/// Done sessions of the week that have no row in the table (the board's totals count 112 sessions
/// and lists six).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extra {
    /// Sessions of the week that the table does not list.
    pub sessions: u64,
    /// Tokens of those sessions.
    pub tokens: u64,
    /// Dollar cost of those sessions.
    pub cost: f64,
    /// Lines added and removed in those sessions.
    pub lines: (u64, u64),
}

/// What a load of the transcripts gives the screens: rows, extra totals and the index.
#[derive(Default)]
pub struct Loaded {
    /// The rows the table can show, in the order the report lists them.
    pub rows: Vec<Row>,
    /// Sessions of the week with no row, for the totals.
    pub extra: Extra,
    /// The index of the transcripts, for the Session screen (None under `--sample`).
    pub index: Option<kit_usage::index::Index>,
    /// Epoch seconds of "now".
    pub now: i64,
    /// Why nothing could be read (the folder is missing, unreadable).
    pub error: Option<String>,
    /// Transcript files that could not be read and are not counted.
    pub unreadable: usize,
}

impl Loaded {
    /// True when there is no row and no extra session to show.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty() && self.extra.sessions == 0
    }
}

// ---------------------------------------------------------------- formats

/// Tokens in a table cell: `3.18M`, `0.48M`, `1.20B`; small counts as they are.
pub fn fmt_tokens(n: u64) -> String {
    if n >= 1_000_000_000 {
        format!("{:.2}B", n as f64 / 1e9)
    } else if n >= 100_000 {
        format!("{:.2}M", n as f64 / 1e6)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1e3)
    } else {
        n.to_string()
    }
}

/// Tokens in a total: one decimal (`24.6M`).
pub fn fmt_total_tokens(n: u64) -> String {
    if n >= 1_000_000_000 {
        format!("{:.1}B", n as f64 / 1e9)
    } else if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1e6)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1e3)
    } else {
        n.to_string()
    }
}

/// `$38.40`, `$1,438.27`; an amount under half a cent is `<$0.01`, never `$0.00`.
pub fn fmt_usd(u: f64) -> String {
    if u > 0.0 && u < 0.005 {
        return "<$0.01".into();
    }
    let cents = (u * 100.0).round() as u64;
    format!("${}.{:02}", thousands(cents / 100), cents % 100)
}

/// Groups the digits of n in threes with commas, as in 24,630.
pub fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `+412 −97` (the minus is U+2212, as on the board).
pub fn fmt_lines(a: u64, r: u64) -> String {
    format!("+{} −{}", thousands(a), thousands(r))
}

/// The text for a value that was not recorded, naming the version when it is known.
pub fn not_recorded(version: Option<&str>) -> String {
    match version {
        Some(v) => format!("not recorded in v{v}"),
        None => "not recorded".into(),
    }
}

/// The effort as the table shows it: medium as med, and not recorded when unknown.
pub fn effort_label(effort: Option<&str>, version: Option<&str>) -> String {
    match effort {
        Some("medium") => "med".into(),
        Some(e) => e.to_string(),
        None => not_recorded(version),
    }
}

impl Row {
    /// The effort cell of the row.
    pub fn effort_text(&self) -> String {
        effort_label(self.effort.as_deref(), self.version.as_deref())
    }
    /// The lines cell of the row: the counts, or why they are missing.
    pub fn lines_text(&self) -> String {
        match (self.lines, self.status) {
            (Some((a, r)), _) => fmt_lines(a, r),
            (None, Status::Running) => "đang tính".into(),
            (None, _) => not_recorded(self.version.as_deref()),
        }
    }
    /// The cost cell of the row, with fork added for a forked session.
    pub fn cost_text(&self) -> String {
        if self.fork {
            format!("{} · fork", self.cost.label())
        } else {
            self.cost.label()
        }
    }
}

/// `Bắt đầu 05:32` for a running session, else `2 giờ trước`, `Hôm qua`, `12 thg 12`.
pub fn when_label(started: Option<i64>, running: bool, now: i64) -> String {
    use chrono::{Local, TimeZone};
    let Some(t) = started.and_then(|s| Local.timestamp_opt(s, 0).single()) else {
        return "not recorded".into();
    };
    if running {
        return format!("Bắt đầu {}", t.format("%H:%M"));
    }
    let now_t = Local
        .timestamp_opt(now, 0)
        .single()
        .unwrap_or_else(Local::now);
    let days = (now_t.date_naive() - t.date_naive()).num_days();
    let secs = now - t.timestamp();
    match days {
        0 if secs < 3600 => format!("{} phút trước", (secs / 60).max(1)),
        0 => format!("{} giờ trước", secs / 3600),
        1 => "Hôm qua".into(),
        _ => {
            use chrono::Datelike;
            // another year: the year too, so an old date is not taken for one of this year
            if t.year() == now_t.year() {
                format!("{} thg {}", t.day(), t.month())
            } else {
                format!("{} thg {}, {}", t.day(), t.month(), t.year())
            }
        }
    }
}

// ---------------------------------------------------------------- loading

/// Unix seconds of an RFC 3339 time, or None when it does not parse.
fn epoch(iso: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(iso)
        .ok()
        .map(|t| t.timestamp())
}

/// Unix seconds now, or 0 when the clock is before 1970.
fn now_epoch() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// UTC time as ISO 8601 text for Unix seconds, or empty when they are out of range.
fn iso_from_epoch(s: i64) -> String {
    chrono::DateTime::<chrono::Utc>::from_timestamp(s, 0)
        .map(|t| t.format("%Y-%m-%dT%H:%M:%SZ").to_string())
        .unwrap_or_default()
}

/// The id as the board shows it: the first 6 characters (`3f9a21`); links keep the whole id.
pub fn short_id(id: &str) -> String {
    id.chars().take(6).collect()
}

/// `claude-opus-4-5-20251101` -> `opus-4-5`
pub fn short_model(m: &str) -> String {
    let m = m.strip_prefix("claude-").unwrap_or(m);
    let parts: Vec<&str> = m.split('-').collect();
    match parts.last() {
        Some(last)
            if parts.len() > 1 && last.len() == 8 && last.chars().all(|c| c.is_ascii_digit()) =>
        {
            parts[..parts.len() - 1].join("-")
        }
        _ => m.to_string(),
    }
}

/// The repository a session belongs to, as `kit_usage::report::project_key` groups it: the
/// working directory with a Claude worktree `<repo>/.claude/worktrees/<name>` counted as its
/// repository, else the transcripts folder.
pub fn repo_key(cwd: Option<&str>, project_dir: &str) -> String {
    match cwd {
        Some(c) if !c.is_empty() => match c.find("/.claude/worktrees/") {
            Some(i) if i > 0 => c[..i].to_string(),
            _ => c.to_string(),
        },
        _ => project_dir.to_string(),
    }
}

/// A project filter for the screen: a repository path (two repositories of one name are told
/// apart by their folder) shows its last two folders, `…/parent/name`.
pub fn short_project(filter: &str) -> String {
    if !filter.contains('/') {
        return filter.to_string();
    }
    let parts: Vec<&str> = filter.trim_end_matches('/').rsplit('/').take(2).collect();
    match parts.as_slice() {
        [name, parent] if !parent.is_empty() => format!("…/{parent}/{name}"),
        // a top-level folder (`/workspace`) has no parent to show
        _ => filter.to_string(),
    }
}

/// The name of a project: the last folder of its working directory (of the repository, for a
/// Claude worktree), else of its transcripts folder.
pub fn project_name(cwd: Option<&str>, project_dir: &str) -> String {
    let from = |p: &str| {
        p.trim_end_matches(['/', '\\'])
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or("")
            .to_string()
    };
    // a Claude worktree `<repo>/.claude/worktrees/<name>` belongs to its repository, as in
    // `kanban-kit usage report --by project` (`report::project_key`)
    let repo = cwd.map(|c| match c.find("/.claude/worktrees/") {
        Some(i) if i > 0 => &c[..i],
        _ => c,
    });
    match repo.map(from).filter(|n| !n.is_empty()) {
        Some(n) => n,
        // the folder name encodes the path with `-` for `/`: it cannot be turned back into a name
        // (`my-app` and `my/app` look alike), so it is shown as it is
        None => project_dir.trim_start_matches('-').to_string(),
    }
}

/// One table row from a row of the usage report, with its model and fork flag.
pub fn row_from(
    r: &kit_usage::report::SessionRow,
    fork: bool,
    model: Option<&str>,
    now: i64,
) -> Row {
    let started = r.started_at.as_deref().and_then(epoch);
    let status = if r.running {
        Status::Running
    } else if r.ended_cleanly == Some(false) {
        Status::Error
    } else {
        Status::Done
    };
    let cost = match (r.cost.usd, r.cost.source) {
        (_, "pending") => CostCell::Pending,
        (Some(u), "estimate") => CostCell::Estimate(u),
        (Some(u), _) => CostCell::Usd(u),
        (None, "unknown") if r.orphan => CostCell::MainDeleted,
        (None, "no-usage") => CostCell::NoUsage,
        (None, _) => CostCell::NotPriced,
    };
    Row {
        id: r.session_id.clone(),
        title: r.title.clone(),
        started,
        when: when_label(started, r.running, now),
        project: project_name(r.cwd.as_deref(), &r.project_dir),
        project_dir: r.project_dir.clone(),
        repo: repo_key(r.cwd.as_deref(), &r.project_dir),
        model: model
            .map(short_model)
            .unwrap_or_else(|| "not recorded".into()),
        effort: r.effort.clone(),
        version: r.version.clone(),
        tokens: r.tokens.total(),
        cost,
        fork,
        agents: r.agents,
        lines: r.lines_added.zip(r.lines_removed),
        status,
        in_week: started.is_some_and(|s| s >= now - 7 * 86_400),
        sandbox: r.sandbox,
    }
}

/// Read the transcripts as `kanban-kit usage sessions` does, but never write an index.
pub fn load_real(data: &crate::state::Data) -> Loaded {
    use kit_usage::index::{Index, IndexFile, INDEX_VERSION};
    let now = now_epoch();
    let home = kit_core::paths::home_dir();
    let root = data
        .projects
        .clone()
        .or_else(|| home.as_ref().map(|h| h.join(".claude/projects")));
    let Some(root) = root else {
        return Loaded {
            now,
            error: Some("HOME is not set. Pass the transcripts folder with --projects.".into()),
            ..Default::default()
        };
    };
    // An index is read only when `inspect` says it is a current, readable one: `Index::load` keeps
    // an unreadable file as `.bad`, and a viewer must write nothing next to the user's files.
    let mut idx = match (&data.index, data.no_index) {
        (Some(p), false) if kit_usage::index::inspect(p) == IndexFile::Ok => {
            let i = Index::load(p);
            if i.root.is_empty() || i.root == Index::root_key(&root) {
                i
            } else {
                Index::default()
            }
        }
        _ => Index::default(),
    };
    if idx.files.is_empty() {
        // the first read of the window already built an index: start from it
        if let Some(warm) = crate::startup::warm_index(&root) {
            idx = warm;
        }
    }
    idx.version = INDEX_VERSION;
    let mut error = None;
    let mut unreadable = 0;
    if !root.exists() {
        error = Some(format!(
            "{} does not exist. Pass the folder that holds the transcripts (one folder per project) with --projects.",
            root.display()
        ));
    } else {
        match idx.refresh(&root) {
            Ok(stats) => unreadable = stats.files_unreadable,
            Err(e) => {
                error = Some(format!(
                    "cannot read {}: {e}. Check that you may read the folder.",
                    root.display()
                ));
            }
        }
    }
    let forks: std::collections::BTreeSet<String> = idx
        .files
        .values()
        .filter(|e| !e.agg.is_subagent && e.agg.inherited_cost.is_some())
        .map(|e| e.agg.session_id.clone())
        .collect();
    // the model that wrote most of a session (the placeholder `<synthetic>` is no model)
    let mut models: std::collections::BTreeMap<String, String> = Default::default();
    for e in idx.files.values().filter(|e| !e.agg.is_subagent) {
        let best = e
            .agg
            .models
            .iter()
            .filter(|(m, t)| m.as_str() != "<synthetic>" && t.total() > 0)
            .max_by_key(|(_, t)| t.total())
            .map(|(m, _)| m.clone());
        if let Some(b) = best {
            models.insert(e.agg.session_id.clone(), b);
        }
    }
    let rows = kit_usage::report::sessions(&idx, &iso_from_epoch(now), NOW_WINDOW_S)
        .iter()
        .map(|r| {
            row_from(
                r,
                forks.contains(&r.session_id),
                models.get(&r.session_id).map(String::as_str),
                now,
            )
        })
        .collect();
    Loaded {
        rows,
        extra: Extra::default(),
        index: Some(idx),
        now,
        error,
        unreadable,
    }
}

/// Loads the rows of the Sessions screen: the sample data under --sample, else the transcripts.
pub fn load(data: &crate::state::Data) -> Loaded {
    match &data.sample {
        Some(s) => load_sample(&s.sessions),
        None => load_real(data),
    }
}

/// Turns the sample sessions into a Loaded, with no index and no clock.
pub fn load_sample(d: &SampleData) -> Loaded {
    Loaded {
        rows: d.rows.clone(),
        extra: d.extra.clone(),
        index: None,
        now: 0,
        error: None,
        unreadable: 0,
    }
}

/// The key under which the loaded data is kept in the egui context.
fn loaded_id() -> Id {
    Id::unique("kak32-sessions-loaded")
}

/// The data of this run, read once and kept for the life of the window (the retry button reads again).
pub fn loaded(ctx: &Context, st: &State) -> Arc<Loaded> {
    if let Some(l) = ctx.data(|d| d.get_temp::<Arc<Loaded>>(loaded_id())) {
        return l;
    }
    let l = Arc::new(load(&st.data));
    ctx.data_mut(|d| d.insert_temp(loaded_id(), l.clone()));
    l
}

/// Put `l` in place of what was read (a test, or a reload).
pub fn set_loaded(ctx: &Context, l: Option<Arc<Loaded>>) {
    ctx.data_mut(|d| match l {
        Some(l) => {
            d.insert_temp(loaded_id(), l);
        }
        None => {
            d.remove::<Arc<Loaded>>(loaded_id());
        }
    });
}

// ---------------------------------------------------------------- shared state (in the context)

/// The sort of the session table: a column and its direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sort {
    /// Index of the sorted column, as in COLUMNS.
    pub col: usize,
    /// True to sort from the largest value down.
    pub desc: bool,
}

/// The key under which the table sort is kept in the egui context.
fn sort_id() -> Id {
    Id::unique("kak32-sessions-sort")
}
/// The key under which the selected session is kept in the egui context.
fn selected_id() -> Id {
    Id::unique("kak32-selected-session")
}

/// The table's current sort, or None when no column is sorted.
pub fn sort_of(ctx: &Context) -> Option<Sort> {
    ctx.data(|d| d.get_temp::<Sort>(sort_id()))
}

/// Stores the table's sort, or clears it when s is None.
fn set_sort(ctx: &Context, s: Option<Sort>) {
    ctx.data_mut(|d| match s {
        Some(s) => {
            d.insert_temp(sort_id(), s);
        }
        None => {
            d.remove::<Sort>(sort_id());
        }
    });
}

/// The session the Session screen shows (None: the newest one).
pub fn selected(ctx: &Context) -> Option<String> {
    ctx.data(|d| d.get_temp::<String>(selected_id()))
}

/// Open the Session screen for `id` (the back link returns here, with the same filters).
pub fn open_session(ctx: &Context, st: &mut State, id: &str) {
    ctx.data_mut(|d| d.insert_temp(selected_id(), id.to_string()));
    super::sess2::forget_agent(ctx);
    // the agent lit in the session before is not lit in this one
    ctx.data_mut(|d| {
        d.remove::<String>(super::session::highlight_id());
    });
    st.go(Route::Session);
}

// ---------------------------------------------------------------- filters, sorting, totals

/// Labels of the status filter buttons: all, running and error.
pub const CHIPS: [&str; 3] = ["Tất cả", "● Đang chạy", "● Lỗi"];

/// The on or off state of the three status filter buttons, reset to All when invalid.
fn chips_of(st: &mut State) -> [bool; 3] {
    if st.filters.sessions_chips.len() != 3 {
        st.filters.sessions_chips = vec![true, false, false];
    }
    let c = &st.filters.sessions_chips;
    [c[0], c[1], c[2]]
}

/// A click on a filter button: "Tất cả" clears the others; a status button toggles and "Tất cả"
/// follows (on while no status is chosen).
pub fn click_chip(st: &mut State, i: usize) {
    chips_of(st);
    let c = &mut st.filters.sessions_chips;
    match i {
        0 => *c = vec![true, false, false],
        1 | 2 => {
            c[i] = !c[i];
            c[0] = !(c[1] || c[2]);
        }
        _ => {}
    }
}

/// True when a row passes the status, project and sandbox filters.
pub fn passes(st: &State, r: &Row) -> bool {
    let c = &st.filters.sessions_chips;
    let status_ok = c.len() != 3
        || c[0]
        || (c[1] && r.status == Status::Running)
        || (c[2] && r.status == Status::Error);
    let project_ok = st
        .filters
        .project
        .as_ref()
        .is_none_or(|p| r.project == *p || r.project_dir == *p || r.repo == *p);
    let sandbox_ok = st.filters.show_sandbox || !r.sandbox;
    status_ok && project_ok && sandbox_ok
}

/// Header labels of the session table, in column order.
pub const COLUMNS: [&str; 10] = [
    "Tên phiên",
    "Thời gian",
    "Dự án",
    "Model",
    "Effort",
    "Tokens",
    "Chi phí",
    "Agents",
    "Dòng code",
    "Trạng thái",
];
/// The board's column widths in px (they add up to the 1152 of a 1156 px card).
pub const COLUMN_W: [f32; 10] = [
    218.0, 119.39, 143.64, 94.91, 65.61, 73.39, 88.47, 73.89, 146.06, 128.64,
];

/// Compare two values that may be missing: a missing one is last in both directions.
fn key_cmp<T: PartialOrd>(a: Option<T>, b: Option<T>, desc: bool) -> std::cmp::Ordering {
    use std::cmp::Ordering::*;
    match (a, b) {
        (Some(x), Some(y)) => {
            let o = x.partial_cmp(&y).unwrap_or(Equal);
            if desc {
                o.reverse()
            } else {
                o
            }
        }
        (Some(_), None) => Less,
        (None, Some(_)) => Greater,
        (None, None) => Equal,
    }
}

/// Sort rank of a status: running first, then error, then done.
fn status_rank(s: Status) -> u8 {
    match s {
        Status::Running => 0,
        Status::Error => 1,
        Status::Done => 2,
    }
}

/// low < med < high < the rest; an effort that was not recorded is missing.
fn effort_rank(r: &Row) -> Option<u8> {
    match r.effort.as_deref()? {
        "low" => Some(0),
        "medium" | "med" => Some(1),
        "high" => Some(2),
        _ => Some(3),
    }
}

/// The indices of the rows to show: filtered, then sorted. With no column chosen the rows keep the
/// order they came in (newest activity first, as `usage sessions` lists them); the sort is stable,
/// so equal rows keep that order. A value that is not recorded is last in both directions.
pub fn visible(st: &State, rows: &[Row], sort: Option<Sort>) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..rows.len()).filter(|&i| passes(st, &rows[i])).collect();
    if let Some(s) = sort {
        let d = s.desc;
        idx.sort_by(|&a, &b| {
            let (x, y) = (&rows[a], &rows[b]);
            match s.col {
                0 => key_cmp(x.title.as_ref(), y.title.as_ref(), d),
                1 => key_cmp(x.started, y.started, d),
                2 => key_cmp(
                    Some(x.project.to_lowercase()),
                    Some(y.project.to_lowercase()),
                    d,
                ),
                3 => key_cmp(
                    (x.model != "not recorded").then_some(&x.model),
                    (y.model != "not recorded").then_some(&y.model),
                    d,
                ),
                4 => key_cmp(effort_rank(x), effort_rank(y), d),
                5 => key_cmp(Some(x.tokens), Some(y.tokens), d),
                6 => key_cmp(x.cost.usd(), y.cost.usd(), d),
                7 => key_cmp(Some(x.agents), Some(y.agents), d),
                8 => key_cmp(x.lines.map(|l| l.0), y.lines.map(|l| l.0), d),
                _ => key_cmp(Some(status_rank(x.status)), Some(status_rank(y.status)), d),
            }
        });
    }
    idx
}

/// The totals of the summary tiles, over the rows in view and the extra sessions.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Totals {
    /// Sessions in the week that pass the filters.
    pub sessions: u64,
    /// Total tokens of those sessions.
    pub tokens: u64,
    /// Finished sessions only: the cost of a running one is not final.
    pub cost: f64,
    /// Finished sessions counted, and how many of them have no price (their cost is not in `cost`).
    pub finished: u64,
    /// Finished sessions with no price, left out of cost.
    pub unpriced: u64,
    /// Lines added and removed, summed over the rows that record them.
    pub lines: (u64, u64),
    /// The version of a finished session that did not record its lines.
    pub lines_missing: Option<String>,
}

/// The totals of the summary tiles for the rows that pass the filters.
pub fn totals(st: &State, loaded: &Loaded) -> Totals {
    let c = &st.filters.sessions_chips;
    let all = c.len() != 3 || c[0];
    let mut t = Totals::default();
    for r in loaded.rows.iter().filter(|r| r.in_week && passes(st, r)) {
        t.sessions += 1;
        t.tokens += r.tokens;
        if r.status != Status::Running {
            t.finished += 1;
            match r.cost.usd() {
                Some(u) => t.cost += u,
                None => t.unpriced += 1,
            }
        }
        match r.lines {
            Some((a, d)) => {
                t.lines.0 += a;
                t.lines.1 += d;
            }
            None if r.status != Status::Running && t.lines_missing.is_none() => {
                t.lines_missing = Some(not_recorded_version(r));
            }
            None => {}
        }
    }
    if all && st.filters.project.is_none() {
        let e = &loaded.extra;
        t.sessions += e.sessions;
        t.finished += e.sessions;
        t.tokens += e.tokens;
        t.cost += e.cost;
        t.lines.0 += e.lines.0;
        t.lines.1 += e.lines.1;
    }
    t
}

/// The cost tile: `$38.40`; `đang tính` while no session in view has finished; `not priced` when
/// none of the finished ones has a price; `$12.00 + 2 chưa có giá` when some have none.
pub fn cost_total_text(t: &Totals) -> String {
    if t.finished == 0 && t.sessions > 0 {
        "đang tính".into()
    } else if t.finished > 0 && t.unpriced == t.finished {
        kit_usage::NOT_PRICED.into()
    } else if t.unpriced > 0 {
        format!("{} + {} chưa có giá", fmt_usd(t.cost), t.unpriced)
    } else {
        fmt_usd(t.cost)
    }
}

/// The version named in the note about missing lines, or an old build when there is none.
fn not_recorded_version(r: &Row) -> String {
    r.version
        .as_ref()
        .map(|v| format!("v{v}"))
        .unwrap_or_else(|| "bản cũ".into())
}

// ---------------------------------------------------------------- drawing helpers

/// Run `f` and drop what it recorded: a piece of text the board measures as part of a bigger DOM
/// element is recorded once, as that element.
pub fn silent<R>(f: impl FnOnce() -> R) -> R {
    let was = record::active();
    let saved = record::take();
    let r = f();
    if was {
        record::begin();
        for e in saved {
            record::push(e);
        }
    }
    r
}

/// Draw `s` with its top left at `pos` (`italic` slants it) and record it with the box `cell`, the
/// DOM box that holds it on the board.
pub fn cell_text(
    ui: &Ui,
    cell: Rect,
    pos: Pos2,
    s: &str,
    style: &TextStyle,
    color: Color32,
    italic: bool,
) {
    cell_text_fit(ui, cell, pos, s, style, color, italic, f32::INFINITY, 1);
}

/// `cell_text` that keeps the text inside `avail` px: a text that does not fit is cut with `…`
/// (`rows` 1), or set in 11 px over at most `rows` lines centred in the cell; what is
/// recorded is still the whole string.
#[allow(clippy::too_many_arguments)]
pub fn cell_text_fit(
    ui: &Ui,
    cell: Rect,
    pos: Pos2,
    s: &str,
    style: &TextStyle,
    color: Color32,
    italic: bool,
    avail: f32,
    rows: usize,
) {
    let fmt = |job: &mut LayoutJob, st: &TextStyle| {
        for sec in &mut job.sections {
            sec.format.italics = italic;
            sec.format.extra_letter_spacing = st.spacing_em * st.size;
        }
    };
    let mut job = LayoutJob::simple_singleline(s.to_string(), style.font_id(), color);
    fmt(&mut job, style);
    let mut galley = ui.painter().layout_job(job);
    let mut top = egui::pos2(pos.x, pos.y + (style.line - galley.size().y) / 2.0);
    if galley.size().x > avail {
        if rows >= 2 {
            let small = TextStyle {
                size: style.size.min(11.0),
                line: 13.0,
                ..*style
            };
            let mut job = LayoutJob::simple(s.to_string(), small.font_id(), color, avail);
            fmt(&mut job, &small);
            job.wrap.max_width = avail;
            job.wrap.max_rows = rows;
            job.wrap.overflow_character = Some('…');
            galley = ui.painter().layout_job(job);
            top = egui::pos2(pos.x, cell.center().y - galley.size().y / 2.0);
        } else {
            let mut cut: String = s.to_string();
            while cut.chars().count() > 1 {
                cut.pop();
                let mut job =
                    LayoutJob::simple_singleline(format!("{cut}…"), style.font_id(), color);
                fmt(&mut job, style);
                let g = ui.painter().layout_job(job);
                if g.size().x <= avail {
                    galley = g;
                    break;
                }
            }
        }
    }
    ui.painter().galley(top, galley, color);
    if record::active() {
        record::push(Element::new("text", cell).text(s).font(
            style.face.css_family(),
            style.size,
            style.face.weight(),
        ));
    }
}

/// How many lines `s` takes in a column `width` px wide.
pub fn wrapped_lines(ui: &Ui, width: f32, s: &str, style: &TextStyle) -> usize {
    let mut job = LayoutJob::simple(s.to_string(), style.font_id(), theme::INK, width);
    job.wrap.max_width = width;
    ui.painter().layout_job(job).rows.len().max(1)
}

/// Wrapped text in a column `width` px wide; returns the box it fills.
pub fn wrapped(ui: &Ui, pos: Pos2, width: f32, s: &str, style: &TextStyle, color: Color32) -> Rect {
    let mut job = LayoutJob::simple(s.to_string(), style.font_id(), color, width);
    job.wrap.max_width = width;
    let galley = ui.painter().layout_job(job);
    let lines = galley.rows.len().max(1) as f32;
    let rect = Rect::from_min_size(pos, egui::vec2(width, lines * style.line));
    ui.painter().galley(pos, galley, color);
    if record::active() {
        record::push(Element::new("text", rect).text(s).font(
            style.face.css_family(),
            style.size,
            style.face.weight(),
        ));
    }
    rect
}

/// Paint the corners of a rounded card back to the canvas where a square child fill overran them,
/// then stroke the border again.
pub fn mask_corners(ui: &Ui, card: Rect, radius: f32, top: bool, bottom: bool) {
    let r = radius.round() as i32;
    let strip = |y_from_edge: i32, edge_top: bool| {
        // the width of canvas outside the arc on the row `y_from_edge` px from the card's edge
        let dy = (r - y_from_edge) as f32 - 0.5;
        let x = (radius - (radius * radius - dy * dy).max(0.0).sqrt()).ceil();
        if x <= 0.0 {
            return;
        }
        let y = if edge_top {
            card.min.y + y_from_edge as f32
        } else {
            card.max.y - y_from_edge as f32 - 1.0
        };
        for left in [true, false] {
            let rect = if left {
                Rect::from_min_size(egui::pos2(card.min.x, y), egui::vec2(x, 1.0))
            } else {
                Rect::from_min_size(egui::pos2(card.max.x - x, y), egui::vec2(x, 1.0))
            };
            ui.painter().rect_filled(rect, 0.0, theme::BG_CANVAS);
        }
    };
    for y in 0..r {
        if top {
            strip(y, true);
        }
        if bottom {
            strip(y, false);
        }
    }
    ui.painter().rect_stroke(
        card,
        radius as u8,
        theme::ink_stroke(theme::BORDER_BASE),
        egui::epaint::StrokeKind::Inside,
    );
}

/// The geometry of the page, from the content area (the board: x 258 and y 118 at 1440 x 810).
pub struct Page {
    /// Left edge of the page in px.
    pub x0: f32,
    /// Width of the page in px.
    pub w: f32,
    /// Top edge of the page in px.
    pub cy: f32,
    /// Bottom edge of the page in px, above the bottom margin.
    pub bottom: f32,
}

impl Page {
    /// The page inside content, inset by LEFT at the sides and the bottom.
    pub fn new(content: Rect) -> Self {
        Self {
            x0: content.min.x + LEFT,
            w: content.width() - 2.0 * LEFT,
            cy: content.min.y,
            bottom: content.max.y - LEFT,
        }
    }
}

// ---------------------------------------------------------------- the screen

/// Draws the Sessions screen in content from the loaded data.
pub fn show(ui: &mut Ui, st: &mut State, content: Rect) {
    let l = loaded(ui.ctx(), st);
    show_loaded(ui, st, content, &l);
}

/// Draws the Sessions screen in content from l: the filters, the totals and the table.
pub fn show_loaded(ui: &mut Ui, st: &mut State, content: Rect, l: &Loaded) {
    let p = Page::new(content);
    chips_of(st);
    header::draw(
        ui,
        egui::pos2(p.x0, p.cy + 30.5),
        Route::Sessions.title(),
        Some("agent-test-runner"),
    );

    // the filter buttons, right-aligned on the title's line
    let fills = |on: bool, i: usize| match (i, on) {
        (0, true) => theme::BUTTER,
        (0, false) => theme::BG_SURFACE,
        (1, true) => theme::LAVENDER,
        (1, false) => theme::LAVENDER_SOFT,
        (_, true) => theme::CORAL,
        (_, false) => theme::CORAL_SOFT,
    };
    let chips = chips_of(st);
    let widths: Vec<f32> = CHIPS.iter().map(|c| pillbtn::width(ui, c)).collect();
    let mut x = p.x0 + p.w;
    let mut clicked = None;
    for i in (0..3).rev() {
        x -= widths[i];
        let r = pillbtn::draw(
            ui,
            ("sessions-chip", i),
            egui::pos2(x, p.cy + 24.0),
            CHIPS[i],
            fills(chips[i], i),
        );
        if r.clicked() {
            clicked = Some(i);
        }
        x -= 10.0;
    }
    if let Some(name) = st.filters.project.clone() {
        // a long project name is cut so the chip never covers the title
        let name = crate::screens::overview::fit(ui, &short_project(&name), &theme::T_SEG, 320.0);
        let label = format!("Dự án: {name} ✕");
        let w = pillbtn::width(ui, &label);
        let r = pillbtn::draw(
            ui,
            "sessions-project",
            egui::pos2(x - w, p.cy + 24.0),
            &label,
            theme::BG_MUTED,
        );
        if r.clicked() {
            st.filters.project = None;
        }
    }
    if let Some(i) = clicked {
        click_chip(st, i);
    }

    // "Mới nhất trước · est. = tính từ bảng giá" / "Tổng dòng code +12,430 −3,180 (...)"
    let t = totals(st, l);
    let line1 = "Mới nhất trước · est. = tính từ bảng giá";
    let mut line2 = format!("Tổng dòng code {}", fmt_lines(t.lines.0, t.lines.1));
    if let Some(v) = &t.lines_missing {
        line2 += &format!(" (bỏ qua bản cũ chưa ghi, {v})");
    }
    let sub = egui::pos2(p.x0, p.cy + 77.0);
    if l.is_empty() {
        // nothing to total: no line of zeros
        text::left(ui, sub, line1, &theme::T_BODY, theme::INK);
    } else {
        let (w1, w2) = silent(|| {
            (
                text::left(ui, sub, line1, &theme::T_BODY, theme::INK).width(),
                text::left(
                    ui,
                    egui::pos2(sub.x, sub.y + 24.0),
                    &line2,
                    &theme::T_BODY,
                    theme::INK,
                )
                .width(),
            )
        });
        if record::active() {
            record::push(
                Element::new(
                    "text",
                    Rect::from_min_size(sub, egui::vec2(w1.max(w2), 48.0)),
                )
                .text(&format!("{line1} {line2}"))
                .font("Be Vietnam Pro", 15.0, 400),
            );
        }
    }
    if l.unreadable > 0 {
        text::left(
            ui,
            egui::pos2(p.x0 + 520.0, p.cy + 77.0),
            &format!("{} tệp log không đọc được, chưa tính", l.unreadable),
            &theme::T_BODY_SM,
            theme::INK_SECONDARY,
        );
    }

    if l.is_empty() {
        empty_state(ui, &p, l);
        return;
    }

    // the three totals of the week
    let cw = (p.w - 32.0) / 3.0;
    let tiles = [
        (
            "Phiên tuần này",
            format!("{} phiên", t.sessions),
            theme::BUTTER,
        ),
        (
            "Tokens tuần này",
            format!("{} tokens", fmt_total_tokens(t.tokens)),
            theme::LAVENDER,
        ),
        (
            "Chi phí tuần này · chưa gồm phiên đang chạy",
            cost_total_text(&t),
            theme::BG_SURFACE,
        ),
    ];
    for (i, (label, num, fill)) in tiles.iter().enumerate() {
        let r = Rect::from_min_size(
            egui::pos2(p.x0 + i as f32 * (cw + 16.0), p.cy + 141.0),
            egui::vec2(cw, 104.0),
        );
        Card::default()
            .fill(*fill)
            .show(ui, ("sessions-tile", i), r);
        text::left(
            ui,
            egui::pos2(r.min.x + 22.0, r.min.y + 23.0),
            label,
            &theme::T_BODY,
            theme::INK,
        );
        text::left(
            ui,
            egui::pos2(r.min.x + 22.0, r.min.y + 47.0),
            num,
            &theme::T_NUM,
            theme::INK,
        );
    }

    // the table
    let card = Rect::from_min_max(
        egui::pos2(p.x0, p.cy + 261.0),
        egui::pos2(p.x0 + p.w, p.bottom),
    );
    Card::default().show(ui, "sessions-table", card);
    let sort = sort_of(ui.ctx());
    let shown = visible(st, &l.rows, sort);
    let scale = (card.width() - 4.0) / COLUMN_W.iter().sum::<f32>();
    let titles: Vec<String> = COLUMNS
        .iter()
        .enumerate()
        .map(|(i, c)| match sort {
            Some(s) if s.col == i => format!("{c} {}", if s.desc { "↓" } else { "↑" }),
            _ => c.to_string(),
        })
        .collect();
    let cols: Vec<table::Column> = (0..10)
        .map(|i| table::Column {
            title: &titles[i],
            width: COLUMN_W[i] * scale,
        })
        .collect();
    let inner = card.shrink(theme::BORDER_BASE);
    let mut opened: Option<String> = None;
    if shown.is_empty() {
        // the count the card names: the project's (and sandbox-filtered) sessions, whatever the chips say
        let mut all = st.clone();
        all.filters.sessions_chips = vec![true, false, false];
        let of_project = l.rows.iter().filter(|r| passes(&all, r)).count();
        no_match(ui, st, inner, of_project);
    }
    table::draw(
        ui,
        "sessions",
        inner,
        &cols,
        shown.len(),
        row::HEIGHT,
        |ui, i, rect, xs| {
            let r = &l.rows[shown[i]];
            if let Some(id) = draw_row(ui, i, r, rect, xs, &cols) {
                opened = Some(id);
            }
        },
    );
    mask_corners(ui, card, theme::RADIUS_LG, true, false);
    // the header cells, as the board's `th` boxes, and a click on one sorts by it
    let mut x = inner.min.x;
    let mut sorted = None;
    for (i, c) in cols.iter().enumerate() {
        let th = Rect::from_min_size(egui::pos2(x, inner.min.y), egui::vec2(c.width, 45.0));
        if record::active() {
            record::push(
                Element::new("th", th)
                    .text(COLUMNS[i])
                    .fill(theme::BG_MUTED)
                    .font("Be Vietnam Pro", 14.0, 600),
            );
        }
        let resp = ui.interact(th, Id::unique(("sessions-th", i)), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            sorted = Some(i);
        }
        x += c.width;
    }
    if let Some(i) = sorted {
        set_sort(ui.ctx(), next_sort(sort, i));
    }
    if let Some(id) = opened {
        open_session(&ui.ctx().clone(), st, &id);
    }
}

/// A click on a header: first ascending, then descending, then back to the order the rows came in.
pub fn next_sort(cur: Option<Sort>, col: usize) -> Option<Sort> {
    match cur {
        Some(s) if s.col == col && !s.desc => Some(Sort { col, desc: true }),
        Some(s) if s.col == col => None,
        _ => Some(Sort { col, desc: false }),
    }
}

/// Draw one table row; returns the id of the session whose link was clicked.
fn draw_row(
    ui: &mut Ui,
    i: usize,
    r: &Row,
    rect: Rect,
    xs: &[f32],
    cols: &[table::Column],
) -> Option<String> {
    // a row that is scrolled out of view costs nothing (and its pulse asks for no repaint)
    if !ui.clip_rect().intersects(rect) {
        return None;
    }
    if r.status == Status::Running {
        // `tr.rowhl`: the running session is lit in soft lavender, above the line under the row
        let fill = Rect::from_min_max(rect.min, egui::pos2(rect.max.x, rect.max.y - 1.0));
        ui.painter().rect_filled(fill, 0.0, theme::LAVENDER_SOFT);
        if record::active() {
            record::push(Element::new("box", rect).fill(theme::LAVENDER_SOFT));
        }
    }
    let cell = |c: usize| {
        Rect::from_min_size(
            egui::pos2(xs[c] - 14.0, rect.min.y),
            egui::vec2(cols[c].width, rect.height()),
        )
    };
    let mut opened = None;
    // name over id: the name (or "Chưa đặt tên") on top, the id under it as a mono link
    let name_w = cols[0].width - 28.0; // the board's inner width: 14 px padding each side
    let (name, name_style, name_color, name_italic) = match r.title.as_deref() {
        Some(t) => (t, &T_NAME, theme::INK, false),
        None => (NO_NAME, &theme::T_TD, theme::INK_SECONDARY, true),
    };
    let name_rect = Rect::from_min_size(
        egui::pos2(xs[0], rect.min.y + 2.75),
        egui::vec2(name_w, 20.0),
    );
    cell_text_fit(
        ui,
        name_rect,
        name_rect.min,
        name,
        name_style,
        name_color,
        name_italic,
        name_w,
        1,
    );
    let shown_id = short_id(&r.id);
    let id_box = text::width(ui, &shown_id, &T_ID);
    let id_rect = Rect::from_min_size(
        egui::pos2(xs[0], rect.min.y + 27.75),
        egui::vec2(id_box, 16.0),
    );
    let resp = ui.interact(
        id_rect.union(name_rect),
        Id::unique(("sessions-id", i, &r.id)),
        Sense::click(),
    );
    cell_text(
        ui,
        id_rect,
        id_rect.min,
        &shown_id,
        &T_ID,
        theme::INK,
        false,
    );
    ui.painter().hline(
        id_rect.x_range(),
        id_rect.max.y - 0.5,
        egui::Stroke::new(1.0, theme::INK),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() {
        opened = Some(r.id.clone());
    }
    let ty = rect.min.y + 15.0;
    let td = |ui: &Ui, c: usize, s: &str, style: &TextStyle, italic: bool| {
        cell_text_fit(
            ui,
            cell(c),
            egui::pos2(xs[c], ty),
            s,
            style,
            theme::INK,
            italic,
            cols[c].width - 14.0,
            3,
        );
    };
    td(ui, 1, &r.when, &T_TD13, false);
    td(ui, 2, &r.project, &T_TD13, false);
    td(ui, 3, &r.model, &T_TD13, false);
    td(ui, 4, &r.effort_text(), &T_TD13, false);
    td(ui, 5, &fmt_tokens(r.tokens), &T_TD13, false);
    td(ui, 6, &r.cost_text(), &T_TD13, r.cost == CostCell::Pending);
    td(ui, 7, &r.agents.to_string(), &T_TD13, false);
    let lines = r.lines_text();
    let lines_style = if lines.starts_with("not recorded") {
        &T_TD12
    } else {
        &T_TD13
    };
    td(ui, 8, &lines, lines_style, false);
    r.status
        .pill()
        .draw(ui, egui::pos2(xs[9], rect.min.y + 13.25));
    opened
}

/// The card the States board draws for "Dự án trống": a flower, a title and one sentence.
fn empty_state(ui: &mut Ui, p: &Page, l: &Loaded) {
    let danger = l.error.is_some();
    // the card grows with a long message (a full path): title, the lines, the button
    let mut h = 184.66_f32;
    if let Some(e) = &l.error {
        let lines = wrapped_lines(ui, 233.0, e, &theme::T_BODY_SM);
        h = h.max(100.33 + lines as f32 * 20.0 + 8.0 + 26.0 + 16.0);
    }
    let r = Rect::from_min_size(egui::pos2(p.x0, p.cy + 141.0), egui::vec2(277.0, h));
    Card::default()
        .fill(if danger {
            theme::CORAL_SOFT
        } else {
            theme::BG_SURFACE
        })
        .show(ui, "sessions-empty", r);
    let (ic, title, body) = if danger {
        (
            "state-warn",
            "Không thể đọc log",
            l.error.clone().unwrap_or_default(),
        )
    } else {
        (
            "flower",
            "Dự án trống",
            "Chưa có phiên nào. Chạy Claude Code trong thư mục dự án rồi quay lại, app tự đọc phiên mới."
                .to_string(),
        )
    };
    icon::draw(
        ui,
        Rect::from_min_size(
            egui::pos2(r.center().x - 20.0, r.min.y + 24.33),
            egui::vec2(40.0, 40.0),
        ),
        ic,
    );
    let t = egui::pos2(r.min.x + 22.0, r.min.y + 70.33);
    let tw = text::width(ui, title, &theme::T_H3);
    text::left(
        ui,
        egui::pos2(r.center().x - tw / 2.0, t.y),
        title,
        &theme::T_H3,
        theme::INK,
    );
    let body_r = wrapped(
        ui,
        egui::pos2(t.x, t.y + 30.0),
        233.0,
        &body,
        &theme::T_BODY_SM,
        theme::INK,
    );
    if danger {
        let by = body_r.max.y + 8.0;
        let w = button::width(ui, "Thử lại");
        let resp = button::draw_in(
            ui,
            "sessions-retry",
            Rect::from_min_size(egui::pos2(t.x, by), egui::vec2(w.max(233.0), 26.0)),
            "Thử lại",
            button::Tint::Secondary,
            true,
        );
        if resp.clicked() {
            set_loaded(ui.ctx(), None);
        }
    }
}

/// Inside the table card when no row passes the filters.
fn no_match(ui: &mut Ui, st: &mut State, inner: Rect, shown_of: usize) {
    // the "Không khớp bộ lọc" card of the States board, in the empty body of the table
    let cx = inner.center().x;
    let y = inner.min.y + 44.0 + 28.0;
    icon::draw(
        ui,
        Rect::from_min_size(egui::pos2(cx - 20.0, y), egui::vec2(40.0, 40.0)),
        "action-filter",
    );
    let title = "Không khớp bộ lọc";
    let w = text::width(ui, title, &theme::T_H3);
    text::left(
        ui,
        egui::pos2(cx - w / 2.0, y + 46.0),
        title,
        &theme::T_H3,
        theme::INK,
    );
    // the words of the States card: the project, how many sessions it has, the filter that hides them
    let chips = &st.filters.sessions_chips;
    let filter = if chips.get(2) == Some(&true) {
        "Lỗi"
    } else if chips.get(1) == Some(&true) {
        "Đang chạy"
    } else {
        "sandbox"
    };
    let project = match &st.filters.project {
        Some(p) => short_project(p),
        None => "Tất cả dự án".to_string(),
    };
    let what = Spec::filter_hides_all(&project, shown_of, filter).body;
    let ww = text::width(ui, &what, &theme::T_BODY_SM);
    text::left(
        ui,
        egui::pos2(cx - ww / 2.0, y + 76.0),
        &what,
        &theme::T_BODY_SM,
        theme::INK,
    );
    let label = "Xóa bộ lọc để xem lại";
    let bw = button::width(ui, label);
    let resp = button::draw(
        ui,
        "sessions-clear",
        egui::pos2(cx - bw / 2.0, y + 104.0),
        label,
        button::Tint::Secondary,
        true,
    );
    if resp.clicked() {
        st.filters.sessions_chips = vec![true, false, false];
        st.filters.project = None;
        st.filters.show_sandbox = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Config;
    use crate::widgets::record::Element;
    use crate::{design_test, shot, testing};
    use std::path::PathBuf;

    fn sample_cfg() -> Config {
        Config {
            sample: true,
            ..Default::default()
        }
    }

    pub(crate) fn fixture_projects() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../kit-usage/tests/fixtures/home/.claude/projects")
    }

    /// The last frame's elements, recording goes on.
    fn frame(h: &mut egui_kittest::Harness<'_, crate::app::App>) -> Vec<Element> {
        h.run();
        let l = record::take();
        record::begin();
        l
    }

    fn ids(l: &[Element]) -> Vec<String> {
        l.iter()
            .filter(|e| {
                e.kind == "text" && e.size == 12.0 && e.font.as_deref() == Some("JetBrains Mono")
            })
            .filter_map(|e| e.text.clone())
            .collect()
    }

    fn center(e: &Element) -> egui::Pos2 {
        egui::pos2(e.x + e.w / 2.0, e.y + e.h / 2.0)
    }

    fn find<'a>(l: &'a [Element], kind: &str, text: &str) -> &'a Element {
        l.iter()
            .find(|e| e.kind == kind && e.text.as_deref() == Some(text))
            .unwrap_or_else(|| panic!("no {kind} {text:?} on the screen"))
    }

    fn board_strings(name: &str) -> Vec<String> {
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("design")
            .join("strings")
            .join(format!("{name}.json"));
        let raw = std::fs::read_to_string(p).unwrap();
        serde_json::from_str(&raw).unwrap()
    }

    // ---- the three design checks

    #[test]
    fn sessions_has_every_board_string() {
        let drawn = shot::draw(&sample_cfg(), Route::Sessions, false).unwrap();
        let have: Vec<String> = record::texts(&drawn.elements)
            .iter()
            .map(|t| t.to_lowercase())
            .collect();
        let missing: Vec<String> = board_strings("Sessions")
            .into_iter()
            .filter(|s| !have.contains(&s.to_lowercase()))
            .collect();
        assert!(missing.is_empty(), "board strings not drawn: {missing:?}");
    }

    #[test]
    fn sessions_matches_board_elements() {
        design_test::assert_matches_board("Sessions");
        let drawn = shot::draw(&sample_cfg(), Route::Sessions, false).unwrap();
        let r = design_test::match_elements(&design_test::load_board("Sessions"), &drawn.elements);
        eprintln!("Sessions: {}/{} board elements matched", r.matched, r.total);
        assert!(r.unmatched.is_empty(), "{:?}", r.unmatched);
    }

    #[test]
    fn sessions_draws_every_board_visual() {
        let drawn = shot::draw(&sample_cfg(), Route::Sessions, false).unwrap();
        design_test::assert_draws_every_visual_in("Sessions", &drawn.elements);
        // the sticker next to the title and the pulsing dot of the running row
        let icons: Vec<_> = drawn.elements.iter().filter(|e| e.kind == "icon").collect();
        assert!(icons
            .iter()
            .any(|e| e.name.as_deref() == Some("agent-test-runner") && e.w == 44.0));
        // `.pulse{animation:nb-pulse 1.6s ease-in-out infinite}` is in the board and in the app
        let css = std::fs::read_to_string(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("design/spec/_shared.md"),
        )
        .unwrap();
        assert!(css.contains("nb-pulse 1.6s ease-in-out infinite"));
        assert_eq!(crate::widgets::tag::PULSE_SECONDS, 1.6);
        assert_eq!(crate::widgets::tag::PULSE_SCALE, 1.5);
        assert_eq!(crate::widgets::tag::PULSE_OPACITY, 0.5);
        assert!(css.contains("50%{transform:scale(1.5);opacity:.5}"));
    }

    #[test]
    fn sessions_a_filter_with_no_match_says_so_and_can_be_cleared() {
        let mut h = testing::app_harness(Route::Sessions);
        h.state_mut().state.filters.project = Some("docs-site".into());
        h.state_mut().state.filters.sessions_chips = vec![false, false, true];
        let l = frame(&mut h);
        assert!(ids(&l).is_empty());
        assert!(record::texts(&l).contains(&"Không khớp bộ lọc".to_string()));
        testing::click(&mut h, center(find(&l, "button", "Xóa bộ lọc để xem lại")));
        let l = frame(&mut h);
        assert_eq!(ids(&l).len(), 6);
        assert_eq!(h.state().state.filters.project, None);
    }

    #[test]
    fn sessions_the_project_filter_of_the_shared_state_works_end_to_end() {
        // the Projects screen sets `filters.project` and goes to Sessions
        let mut h = testing::app_harness(Route::Projects);
        h.state_mut().state.filters.project = Some("kanban-agent-kit".into());
        h.state_mut().state.go(Route::Sessions);
        let l = frame(&mut h);
        assert_eq!(ids(&l), vec!["3f9a21".to_string(), "7b1d80".to_string()]);
        // the filter is shown, and a click on it removes it
        let pill = l
            .iter()
            .find(|e| e.text.as_deref() == Some("Dự án: kanban-agent-kit ✕"))
            .expect("the project filter is shown");
        testing::click(&mut h, center(pill));
        let l = frame(&mut h);
        assert_eq!(ids(&l).len(), 6);
    }

    #[test]
    fn sessions_each_id_link_opens_that_session() {
        for id in ["3f9a21", "9c4e12", "7b1d80", "4a8f03", "2e5c19", "8d3a44"] {
            let mut h = testing::app_harness(Route::Sessions);
            let l = frame(&mut h);
            let link = l
                .iter()
                .find(|e| e.kind == "text" && e.text.as_deref() == Some(id))
                .unwrap();
            testing::click(&mut h, center(link));
            assert_eq!(h.state().state.route, Route::Session, "{id}");
            assert_eq!(selected(&h.ctx).as_deref(), Some(id));
            if id == "3f9a21" {
                let l = frame(&mut h);
                assert!(record::texts(&l).contains(&"Phiên 3f9a21".to_string()));
            }
        }
    }

    #[test]
    fn sessions_a_header_click_sorts_by_that_column() {
        let mut h = testing::app_harness(Route::Sessions);
        let l = frame(&mut h);
        let th = l
            .iter()
            .find(|e| e.kind == "th" && e.text.as_deref() == Some("Chi phí"))
            .unwrap();
        testing::click(&mut h, center(th));
        let l = frame(&mut h);
        // ascending by cost: $0.42 first, rows without a cost last
        assert_eq!(
            ids(&l),
            ["2e5c19", "8d3a44", "9c4e12", "4a8f03", "7b1d80", "3f9a21"].map(String::from)
        );
        assert_eq!(
            sort_of(&h.ctx),
            Some(Sort {
                col: 6,
                desc: false
            })
        );
        assert!(record::texts(&l).contains(&"Chi phí ↑".to_string()));
        let th = l.iter().find(|e| e.kind == "th").unwrap().clone();
        let _ = th;
        let th = l
            .iter()
            .find(|e| e.kind == "th" && e.text.as_deref() == Some("Chi phí"))
            .unwrap();
        testing::click(&mut h, center(th));
        let l = frame(&mut h);
        // descending: $4.60 first, the running session (no cost yet) still last
        assert_eq!(
            ids(&l),
            ["7b1d80", "4a8f03", "9c4e12", "8d3a44", "2e5c19", "3f9a21"].map(String::from)
        );
        // a third click goes back to the order the rows came in
        let th = l
            .iter()
            .find(|e| e.kind == "th" && e.text.as_deref() == Some("Chi phí"))
            .unwrap();
        testing::click(&mut h, center(th));
        let l = frame(&mut h);
        assert_eq!(sort_of(&h.ctx), None);
        assert_eq!(ids(&l)[0], "3f9a21");
    }

    #[test]
    fn sessions_the_search_field_opens_the_palette() {
        let mut h = testing::app_harness(Route::Sessions);
        testing::click(&mut h, egui::pos2(400.0, 63.0));
        assert_eq!(h.state().state.route, Route::Palette);
    }

    #[test]
    fn sessions_a_table_of_2000_rows_scrolls_inside_its_card_under_a_sticky_header() {
        let mut h = testing::app_harness(Route::Sessions);
        let rows: Vec<Row> = (0..2000)
            .map(|i| Row {
                id: format!("{i:06x}"),
                started: Some(2_000_000 - i),
                when: "Hôm qua".into(),
                project: "p".into(),
                model: "opus-4".into(),
                effort: Some("high".into()),
                tokens: 1_000 + i as u64,
                cost: CostCell::Usd(1.0),
                lines: Some((1, 1)),
                ..Default::default()
            })
            .collect();
        set_loaded(
            &h.ctx,
            Some(Arc::new(Loaded {
                rows,
                ..Default::default()
            })),
        );
        let l = frame(&mut h);
        let head0 = l.iter().find(|e| e.kind == "th").unwrap().y;
        let first0 = l.iter().find(|e| e.kind == "row").unwrap().y;
        h.event(egui::Event::PointerMoved(egui::pos2(700.0, 550.0)));
        h.run();
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -500.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Default::default(),
        });
        let l = frame(&mut h);
        let head1 = l.iter().find(|e| e.kind == "th").unwrap().y;
        let first1 = l.iter().find(|e| e.kind == "row").unwrap().y;
        assert_eq!(head0, head1, "the header stays");
        assert!(
            first1 < first0 - 100.0,
            "the rows scrolled: {first0} -> {first1}"
        );
        assert!(record::texts(&l).contains(&"2000 phiên".to_string()));
    }

    // ---- real data

    #[test]
    fn sessions_real_data_equals_what_the_cli_reads() {
        let data = crate::state::Data {
            projects: Some(fixture_projects()),
            no_index: true,
            ..Default::default()
        };
        let l = load_real(&data);
        let mut idx = kit_usage::index::Index::default();
        idx.refresh(&fixture_projects()).unwrap();
        let cli = kit_usage::report::sessions(&idx, &iso_from_epoch(l.now), NOW_WINDOW_S);
        assert_eq!(l.rows.len(), cli.len());
        assert!(
            l.rows.len() >= 9,
            "the fixture holds sessions: {}",
            l.rows.len()
        );
        for (row, c) in l.rows.iter().zip(&cli) {
            assert_eq!(row.id, c.session_id);
            assert_eq!(row.tokens, c.tokens.total());
            assert_eq!(row.cost.usd(), c.cost.usd);
            assert_eq!(row.lines, c.lines_added.zip(c.lines_removed));
            assert_eq!(row.agents, c.agents);
            assert_eq!(row.sandbox, c.sandbox);
        }
        // the sandbox session is hidden, as `usage sessions` hides it
        let mut h = testing::app_harness(Route::Sessions);
        h.state_mut().state.data = data;
        set_loaded(&h.ctx, Some(Arc::new(l)));
        let drawn = frame(&mut h);
        let shown = ids(&drawn).len();
        let want = cli.iter().filter(|c| !c.sandbox).count();
        assert_eq!(shown, want);
    }

    #[test]
    fn sessions_real_data_never_shows_a_bare_zero_a_negative_dollar_or_an_error() {
        let data = crate::state::Data {
            projects: Some(fixture_projects()),
            no_index: true,
            ..Default::default()
        };
        let l = load_real(&data);
        for r in &l.rows {
            for s in [
                r.cost_text(),
                r.lines_text(),
                r.effort_text(),
                r.when.clone(),
            ] {
                assert_ne!(s, "0", "{r:?}");
                assert!(!s.contains("-0.00") && !s.contains("$-"), "{s}");
                assert!(!s.is_empty());
            }
        }
        let mut h = testing::app_harness(Route::Sessions);
        h.state_mut().state.data = data;
        set_loaded(&h.ctx, Some(Arc::new(l)));
        let t = record::texts(&frame(&mut h)).join("\n");
        assert!(!t.contains("$-0.00") && !t.contains("error") && !t.contains("Err("));
    }

    #[test]
    fn sessions_an_empty_folder_shows_the_empty_state_card() {
        let dir = tempfile::tempdir().unwrap();
        let data = crate::state::Data {
            projects: Some(dir.path().to_path_buf()),
            no_index: true,
            ..Default::default()
        };
        let mut h = testing::app_harness(Route::Sessions);
        h.state_mut().state.data = data.clone();
        h.state_mut().state.data.sample = None;
        set_loaded(&h.ctx, None);
        let l = frame(&mut h);
        let t = record::texts(&l);
        assert!(t.contains(&"Dự án trống".to_string()), "{t:?}");
        assert!(t.iter().any(|s| s.starts_with("Chưa có phiên nào")));
        assert!(!t.iter().any(|s| s == "0 phiên"), "no zeros: {t:?}");
        assert!(l
            .iter()
            .any(|e| e.kind == "icon" && e.name.as_deref() == Some("flower")));
        // the same through the real binary's code path
        let cfg = Config {
            projects: Some(dir.path().to_path_buf()),
            no_index: true,
            ..Default::default()
        };
        let drawn = shot::draw(&cfg, Route::Sessions, false).unwrap();
        assert!(record::texts(&drawn.elements).contains(&"Dự án trống".to_string()));
    }

    #[test]
    fn sessions_edge_cases_are_worded_as_the_ticket_says() {
        let base = Row {
            version: Some("2.0.5".into()),
            ..Default::default()
        };
        // no cost record: the estimate with the est. mark
        assert_eq!(CostCell::Estimate(1.384).label(), "$1.38 est.");
        // still running: "Đang chạy" and "đang tính"
        let run = Row {
            status: Status::Running,
            cost: CostCell::Pending,
            ..base.clone()
        };
        assert_eq!(run.status.label(), "Đang chạy");
        assert_eq!(run.cost_text(), "đang tính");
        assert_eq!(run.lines_text(), "đang tính");
        // effort not recorded in this version: never 0 or blank
        assert_eq!(base.effort_text(), "not recorded in v2.0.5");
        let nover = Row {
            version: None,
            ..Default::default()
        };
        assert_eq!(nover.effort_text(), "not recorded");
        // a fork says fork
        let fork = Row {
            fork: true,
            cost: CostCell::Usd(0.5),
            ..base.clone()
        };
        assert_eq!(fork.cost_text(), "$0.50 · fork");
        // unknown values
        assert_eq!(CostCell::NotPriced.label(), "not priced");
        assert_eq!(base.lines_text(), "not recorded in v2.0.5");
        assert_eq!(
            Row {
                lines: Some((0, 0)),
                ..base
            }
            .lines_text(),
            "+0 −0"
        );
    }

    #[test]
    fn sessions_number_formats() {
        assert_eq!(fmt_tokens(3_180_000), "3.18M");
        assert_eq!(fmt_tokens(480_000), "0.48M");
        assert_eq!(fmt_tokens(1_200_000_000), "1.20B");
        assert_eq!(fmt_tokens(45_000), "45.0K");
        assert_eq!(fmt_tokens(7), "7");
        assert_eq!(fmt_total_tokens(24_600_000), "24.6M");
        assert_eq!(fmt_total_tokens(4_000_000_000_000), "4000.0B");
        assert_eq!(thousands(12_430), "12,430");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_000_000), "1,000,000");
        assert_eq!(fmt_lines(12_430, 3_180), "+12,430 −3,180");
        assert_eq!(short_model("claude-opus-4-5-20251101"), "opus-4-5");
        assert_eq!(short_model("claude-haiku-5-5"), "haiku-5-5");
        assert_eq!(
            project_name(Some("/Users/me/code/api-gateway"), "-x"),
            "api-gateway"
        );
        assert_eq!(project_name(None, "-Users-me-code"), "Users-me-code");
    }

    #[test]
    fn sessions_the_time_column_is_worded_like_the_board() {
        use chrono::{Local, TimeZone};
        let at = |y, mo, d, h, mi| {
            Local
                .with_ymd_and_hms(y, mo, d, h, mi, 0)
                .unwrap()
                .timestamp()
        };
        let now = at(2026, 12, 15, 12, 0);
        assert_eq!(
            when_label(Some(at(2026, 12, 15, 5, 32)), true, now),
            "Bắt đầu 05:32"
        );
        assert_eq!(
            when_label(Some(at(2026, 12, 15, 10, 0)), false, now),
            "2 giờ trước"
        );
        assert_eq!(
            when_label(Some(at(2026, 12, 15, 11, 40)), false, now),
            "20 phút trước"
        );
        assert_eq!(
            when_label(Some(at(2026, 12, 14, 23, 59)), false, now),
            "Hôm qua"
        );
        assert_eq!(
            when_label(Some(at(2026, 12, 12, 9, 0)), false, now),
            "12 thg 12"
        );
        assert_eq!(when_label(None, false, now), "not recorded");
        // a start a little after "now" (a clock a minute ahead) is not a negative time
        assert_eq!(when_label(Some(now + 30), false, now), "1 phút trước");
    }

    #[test]
    fn sessions_totals_count_the_week_and_leave_a_running_cost_out() {
        let l = load_sample(&crate::sample::build().sessions);
        let mut st = State::new(Route::Sessions, Default::default(), ".".into());
        st.filters.sessions_chips = vec![true, false, false];
        let t = totals(&st, &l);
        assert_eq!((t.sessions, t.tokens), (112, 24_600_000));
        assert!((t.cost - 38.40).abs() < 1e-9);
        assert_eq!(t.lines, (12_430, 3_180));
        assert_eq!(t.lines_missing.as_deref(), Some("v2.1.181"));
        // a session older than the week is in the table but not in the totals
        let mut old = l.rows[1].clone();
        old.in_week = false;
        let l2 = Loaded {
            rows: vec![old],
            ..Default::default()
        };
        assert_eq!(totals(&st, &l2).sessions, 0);
    }

    #[test]
    fn sessions_a_forked_session_and_a_session_without_subagents_have_their_own_rows() {
        let data = crate::state::Data {
            projects: Some(fixture_projects()),
            no_index: true,
            ..Default::default()
        };
        let l = load_real(&data);
        // a fork copies its parent's cost record first: the row says fork and costs its own part
        let dir = tempfile::tempdir().unwrap();
        let proj = dir.path().join("-fixture-fork");
        std::fs::create_dir_all(&proj).unwrap();
        let src = std::fs::read_to_string(
            fixture_projects().join("-fixture-fork/9e0d09ab-2d35-b38d-e0b6-012f09208565.jsonl"),
        )
        .unwrap();
        let parent = r#"{"type":"cost-state","totalCostUSD":1.5,"totalLinesAdded":3,"totalLinesRemoved":1,"modelUsage":{},"hasUnknownModelCost":false,"sessionId":"1f808ba2-d4f8-cb2d-34bf-de03e14216b6"}"#;
        let mut lines: Vec<&str> = src.lines().collect();
        let last = lines.len() - 1;
        lines.insert(last, parent);
        std::fs::write(
            proj.join("9e0d09ab-2d35-b38d-e0b6-012f09208565.jsonl"),
            lines.join("\n") + "\n",
        )
        .unwrap();
        let forked = load_real(&crate::state::Data {
            projects: Some(dir.path().to_path_buf()),
            no_index: true,
            ..Default::default()
        });
        assert_eq!(forked.rows.len(), 1);
        assert!(forked.rows[0].fork, "{:?}", forked.rows[0]);
        assert!(forked.rows[0].cost_text().ends_with("· fork"));
        assert!(l.rows.iter().any(|r| r.agents == 1));
        assert!(l.rows.iter().any(|r| r.agents > 1));
        assert!(
            l.rows
                .iter()
                .any(|r| matches!(r.cost, CostCell::Estimate(_))),
            "a session without a cost record"
        );
        assert!(
            l.rows.iter().any(|r| r.effort.is_none()),
            "an old version without effort"
        );
    }

    #[test]
    fn sessions_other_columns_keep_the_boards_x_positions() {
        let mut h = testing::app_harness(Route::Sessions);
        let l = frame(&mut h);
        let xs: Vec<f32> = [
            "Thời gian",
            "Dự án",
            "Model",
            "Effort",
            "Tokens",
            "Chi phí",
            "Agents",
            "Dòng code",
        ]
        .iter()
        .map(|t| {
            l.iter()
                .find(|e| e.kind == "th" && e.text.as_deref() == Some(t))
                .unwrap()
                .x
        })
        .collect();
        for (got, want) in xs.iter().zip([
            478.0, 597.39, 741.03, 835.94, 901.55, 974.94, 1063.41, 1137.3,
        ]) {
            assert!((got - want).abs() <= 1.0, "{got} vs {want}");
        }
    }

    #[test]
    fn sessions_real_ids_are_shown_short_and_a_model_is_never_synthetic_or_blank() {
        let data = crate::state::Data {
            projects: Some(fixture_projects()),
            no_index: true,
            ..Default::default()
        };
        let l = load_real(&data);
        for r in &l.rows {
            assert!(
                !r.model.is_empty() && r.model != "<synthetic>",
                "{}: {}",
                r.id,
                r.model
            );
        }
        let mut h = testing::app_harness(Route::Sessions);
        h.state_mut().state.data = data;
        h.state_mut().state.filters.show_sandbox = true;
        set_loaded(&h.ctx, Some(Arc::new(l)));
        let shown = ids(&frame(&mut h));
        assert!(!shown.is_empty());
        assert!(shown.iter().all(|s| s.chars().count() == 6), "{shown:?}");
        // a click on a short id opens the session by its whole id
        let l = frame(&mut h);
        let link = l
            .iter()
            .find(|e| e.kind == "text" && e.text.as_deref() == Some(shown[0].as_str()))
            .unwrap();
        testing::click(&mut h, center(link));
        let opened = selected(&h.ctx).unwrap();
        assert!(
            opened.len() > 6 && opened.starts_with(&shown[0]),
            "{opened}"
        );
        assert_eq!(h.state().state.route, Route::Session);
    }

    fn click_chip_and_frame(
        h: &mut egui_kittest::Harness<'_, crate::app::App>,
        label: &str,
    ) -> Vec<Element> {
        let l = frame(h);
        testing::click(h, center(find(&l, "button", label)));
        frame(h)
    }

    #[test]
    fn sessions_chip_running_shows_only_the_running_session_and_its_totals() {
        let mut h = testing::app_harness(Route::Sessions);
        assert_eq!(ids(&frame(&mut h)).len(), 6);
        let l = click_chip_and_frame(&mut h, "● Đang chạy");
        assert_eq!(ids(&l), vec!["3f9a21".to_string()]);
        let t = record::texts(&l);
        assert!(t.contains(&"1 phiên".to_string()), "{t:?}");
        assert!(t.contains(&"3.2M tokens".to_string()), "{t:?}");
        assert!(
            t.contains(&"đang tính".to_string()),
            "no finished session, no cost yet: {t:?}"
        );
        assert!(
            !t.contains(&"$0.00".to_string()),
            "never a bare $0.00: {t:?}"
        );
        assert_eq!(
            h.state().state.filters.sessions_chips,
            vec![false, true, false]
        );
        // pressing it again turns it off: "Tất cả" is back
        let l = click_chip_and_frame(&mut h, "● Đang chạy");
        assert_eq!(
            h.state().state.filters.sessions_chips,
            vec![true, false, false]
        );
        assert_eq!(ids(&l).len(), 6);
    }

    #[test]
    fn sessions_chip_error_shows_only_the_failed_session_and_its_totals() {
        let mut h = testing::app_harness(Route::Sessions);
        let l = click_chip_and_frame(&mut h, "● Lỗi");
        assert_eq!(ids(&l), vec!["7b1d80".to_string()]);
        let t = record::texts(&l);
        assert!(t.contains(&"1 phiên".to_string()), "{t:?}");
        assert!(t.contains(&"2.9M tokens".to_string()), "{t:?}");
        assert!(t.contains(&"$4.60".to_string()), "{t:?}");
        assert_eq!(
            h.state().state.filters.sessions_chips,
            vec![false, false, true]
        );
    }

    #[test]
    fn sessions_chip_all_restores_everything_and_both_status_chips_add_up() {
        let mut h = testing::app_harness(Route::Sessions);
        click_chip_and_frame(&mut h, "● Đang chạy");
        let l = click_chip_and_frame(&mut h, "● Lỗi");
        // both status chips on: running or error
        assert_eq!(ids(&l), vec!["3f9a21".to_string(), "7b1d80".to_string()]);
        assert!(record::texts(&l).contains(&"2 phiên".to_string()));
        assert_eq!(
            h.state().state.filters.sessions_chips,
            vec![false, true, true]
        );
        let l = click_chip_and_frame(&mut h, "Tất cả");
        assert_eq!(ids(&l).len(), 6);
        assert_eq!(
            h.state().state.filters.sessions_chips,
            vec![true, false, false]
        );
        let t = record::texts(&l);
        assert!(t.contains(&"112 phiên".to_string()) && t.contains(&"$38.40".to_string()));
        // "Tất cả" stays on when pressed again
        click_chip_and_frame(&mut h, "Tất cả");
        assert_eq!(
            h.state().state.filters.sessions_chips,
            vec![true, false, false]
        );
    }

    #[test]
    fn sessions_the_filter_buttons_have_no_hover_lift_on_the_board() {
        // `.pillbtn` has no hover rule in the board's stylesheet: it does not move
        let mut h = testing::app_harness(Route::Sessions);
        let before = frame(&mut h);
        let b = find(&before, "button", "Tất cả").clone();
        h.event(egui::Event::PointerMoved(center(&b)));
        let after = frame(&mut h);
        let b2 = find(&after, "button", "Tất cả");
        assert_eq!((b.x, b.y, b.w, b.h), (b2.x, b2.y, b2.w, b2.h));
        assert_eq!(b2.shadow, 2.0);
    }

    #[test]
    fn sessions_the_running_dot_pulses_and_stops_when_motion_is_reduced() {
        let dot_w = |l: &[Element]| {
            l.iter()
                .find(|e| e.name.as_deref() == Some("dot") && e.y > 400.0 && e.y < 440.0)
                .map(|e| e.w)
                .expect("the running row's dot")
        };
        // motion on: the dot changes size between 8 and 12 px over a pulse (1.6 s)
        let mut h = testing::app_harness(Route::Sessions);
        let mut seen = Vec::new();
        for _ in 0..40 {
            h.step();
            h.step();
            h.step();
            h.step();
            h.step();
            h.step();
            let l = record::take();
            record::begin();
            h.step();
            let l2 = record::take();
            record::begin();
            seen.push(dot_w(if l2.is_empty() { &l } else { &l2 }));
        }
        let (lo, hi) = seen
            .iter()
            .fold((99.0f32, 0.0f32), |(a, b), w| (a.min(*w), b.max(*w)));
        assert!(
            lo < 8.5 && hi > 11.0,
            "the dot grows and shrinks: {lo} .. {hi}"
        );
        // reduced motion: 8 px at every moment
        let mut h = testing::app_harness(Route::Sessions);
        h.state_mut().state.settings.reduce_motion = true;
        for _ in 0..40 {
            for _ in 0..6 {
                h.step();
            }
            let l = record::take();
            record::begin();
            h.step();
            let l2 = record::take();
            record::begin();
            let w = dot_w(if l2.is_empty() { &l } else { &l2 });
            assert_eq!(w, 8.0, "no pulse under reduced motion");
        }
    }

    #[test]
    fn sessions_every_column_sorts_and_a_value_not_recorded_is_last_in_both_directions() {
        let base = |id: &str| Row {
            id: id.into(),
            started: Some(100),
            project: "p".into(),
            model: "sonnet-4".into(),
            effort: Some("high".into()),
            tokens: 10,
            cost: CostCell::Usd(1.0),
            lines: Some((5, 1)),
            ..Default::default()
        };
        let mut none = base("none");
        none.started = None;
        none.model = "not recorded".into();
        none.effort = None;
        none.lines = None;
        none.cost = CostCell::NotPriced;
        let mut low = base("low");
        low.effort = Some("low".into());
        low.started = Some(50);
        low.model = "haiku-5-5".into();
        low.lines = Some((1, 1));
        low.cost = CostCell::Usd(0.5);
        let mut med = base("med");
        med.effort = Some("medium".into());
        med.started = Some(75);
        med.model = "opus-4".into();
        med.lines = Some((9, 1));
        med.cost = CostCell::Usd(2.0);
        let rows = vec![none, base("high"), low, med];
        let mut st = State::new(Route::Sessions, Default::default(), ".".into());
        st.filters.sessions_chips = vec![true, false, false];
        let order = |col, desc| -> Vec<&str> {
            visible(&st, &rows, Some(Sort { col, desc }))
                .into_iter()
                .map(|i| rows[i].id.as_str())
                .collect()
        };
        // Thời gian: the start; none (no date) last either way
        assert_eq!(order(1, false), ["low", "med", "high", "none"]);
        assert_eq!(order(1, true), ["high", "med", "low", "none"]);
        // Model: text; none last either way
        assert_eq!(order(3, false), ["low", "med", "high", "none"]);
        assert_eq!(order(3, true), ["high", "med", "low", "none"]);
        // Effort: low < med < high, not alphabetical; none last either way
        assert_eq!(order(4, false), ["low", "med", "high", "none"]);
        assert_eq!(order(4, true), ["high", "med", "low", "none"]);
        // Chi phí: an unpriced cost is last either way
        assert_eq!(order(6, false), ["low", "high", "med", "none"]);
        assert_eq!(order(6, true), ["med", "high", "low", "none"]);
        // Dòng code: lines not recorded last either way
        assert_eq!(order(8, false), ["low", "high", "med", "none"]);
        assert_eq!(order(8, true), ["med", "high", "low", "none"]);
        // the other columns sort and keep every row
        for col in [0, 2, 5, 7, 9] {
            for desc in [false, true] {
                assert_eq!(order(col, desc).len(), 4, "column {col}");
            }
        }
    }

    #[test]
    fn sessions_a_missing_folder_says_it_does_not_exist_and_how_to_fix_it() {
        let cfg = Config {
            projects: Some(PathBuf::from("/definitely/not/here")),
            no_index: true,
            ..Default::default()
        };
        let drawn = shot::draw(&cfg, Route::Sessions, false).unwrap();
        let t = record::texts(&drawn.elements);
        assert!(t.contains(&"Không thể đọc log".to_string()), "{t:?}");
        let msg = t
            .iter()
            .find(|s| s.contains("does not exist"))
            .expect("the message");
        assert!(
            msg.contains("/definitely/not/here") && msg.contains("--projects"),
            "{msg}"
        );
        assert!(
            !t.iter().any(|s| s.contains("Dự án trống")),
            "not an empty project: {t:?}"
        );
        assert!(t.contains(&"Thử lại".to_string()));
    }

    #[test]
    fn sessions_a_long_error_message_stays_inside_its_card_with_the_button() {
        let long = format!("/definitely/not/here/{}", "a-long-folder-name/".repeat(8));
        let cfg = Config {
            projects: Some(PathBuf::from(long)),
            no_index: true,
            ..Default::default()
        };
        let drawn = shot::draw(&cfg, Route::Sessions, false).unwrap();
        let b = drawn
            .elements
            .iter()
            .find(|e| e.kind == "button" && e.text.as_deref() == Some("Thử lại"))
            .expect("the retry button");
        let card = drawn
            .elements
            .iter()
            .rfind(|e| e.kind == "card" && e.x <= b.x && e.y <= b.y && e.x + e.w >= b.x + b.w)
            .expect("a card around the button");
        assert!(
            b.y + b.h <= card.y + card.h,
            "the button ({}..{}) leaves the card ({}..{})",
            b.y,
            b.y + b.h,
            card.y,
            card.y + card.h
        );
    }

    #[test]
    fn sessions_an_empty_folder_shows_no_line_of_zeros() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = Config {
            projects: Some(dir.path().to_path_buf()),
            no_index: true,
            ..Default::default()
        };
        let drawn = shot::draw(&cfg, Route::Sessions, false).unwrap();
        let all = record::texts(&drawn.elements).join("\n");
        assert!(
            !all.contains("Tổng dòng code") && !all.contains("+0"),
            "{all}"
        );
        assert!(!all.contains("$0.00") && !all.contains("0 phiên"));
    }

    #[test]
    fn sessions_an_index_of_a_newer_version_or_a_corrupt_one_is_left_as_it_is() {
        for content in [r#"{"version":999,"root":"","files":{}}"#, "not json at all"] {
            let dir = tempfile::tempdir().unwrap();
            let idx = dir.path().join("idx.json");
            std::fs::write(&idx, content).unwrap();
            let l = load_real(&crate::state::Data {
                projects: Some(fixture_projects()),
                index: Some(idx.clone()),
                ..Default::default()
            });
            assert!(
                l.rows.len() >= 8,
                "the transcripts are read without the index"
            );
            assert_eq!(std::fs::read_to_string(&idx).unwrap(), content);
            let files: Vec<_> = std::fs::read_dir(dir.path()).unwrap().flatten().collect();
            assert_eq!(
                files.len(),
                1,
                "no `.bad` or other file is written: {files:?}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn sessions_a_transcript_that_cannot_be_read_is_said_not_dropped_silently() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let proj = dir.path().join("-p");
        std::fs::create_dir_all(&proj).unwrap();
        let f = proj.join("11111111-2222-3333-4444-555555555555.jsonl");
        std::fs::write(&f, "{}\n").unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o000)).unwrap();
        let l = load_real(&crate::state::Data {
            projects: Some(dir.path().to_path_buf()),
            no_index: true,
            ..Default::default()
        });
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o644)).unwrap();
        if std::fs::read(&f).is_ok() && l.unreadable == 0 {
            // running as a user that may read anything (root): nothing to check
            return;
        }
        assert_eq!(l.unreadable, 1);
    }

    #[test]
    fn sessions_the_cost_total_says_when_a_price_is_missing() {
        let mk = |cost| Row {
            cost,
            tokens: 1,
            ..Default::default()
        };
        let mut st = State::new(Route::Sessions, Default::default(), ".".into());
        st.filters.sessions_chips = vec![true, false, false];
        let total = |rows: Vec<Row>| {
            cost_total_text(&totals(
                &st,
                &Loaded {
                    rows,
                    ..Default::default()
                },
            ))
        };
        assert_eq!(
            total(vec![mk(CostCell::Usd(2.0)), mk(CostCell::Usd(1.5))]),
            "$3.50"
        );
        assert_eq!(
            total(vec![
                mk(CostCell::Usd(2.0)),
                mk(CostCell::NotPriced),
                mk(CostCell::NoUsage)
            ]),
            "$2.00 + 2 chưa có giá"
        );
        assert_eq!(total(vec![mk(CostCell::NotPriced)]), "not priced");
        let running = Row {
            status: Status::Running,
            cost: CostCell::Pending,
            ..Default::default()
        };
        assert_eq!(total(vec![running]), "đang tính");
    }

    #[test]
    fn sessions_a_row_out_of_view_draws_nothing_and_asks_for_no_repaint() {
        // 2000 rows, the running one far below the fold: its pulse is not drawn
        let mut h = testing::app_harness(Route::Sessions);
        let mut rows: Vec<Row> = (0..2000)
            .map(|i| Row {
                id: format!("{i:06x}"),
                started: Some(2_000_000 - i),
                project: "p".into(),
                ..Default::default()
            })
            .collect();
        rows[1500].status = Status::Running;
        set_loaded(
            &h.ctx,
            Some(Arc::new(Loaded {
                rows,
                ..Default::default()
            })),
        );
        let l = frame(&mut h);
        assert!(
            !l.iter()
                .any(|e| e.name.as_deref() == Some("dot") && e.fill == Some([139, 114, 255])),
            "the running row is out of view: no lavender dot"
        );
        assert!(
            ids(&l).len() <= 12,
            "only the rows in view are drawn: {}",
            ids(&l).len()
        );
    }

    #[test]
    fn sessions_money_has_thousands_separators_and_never_shows_a_bare_zero_for_a_tiny_amount() {
        assert_eq!(fmt_usd(38.4), "$38.40");
        assert_eq!(fmt_usd(1438.27), "$1,438.27");
        assert_eq!(fmt_usd(1_234_567.891), "$1,234,567.89");
        assert_eq!(fmt_usd(0.003), "<$0.01");
        assert_eq!(fmt_usd(0.0), "$0.00");
        assert_eq!(CostCell::Estimate(0.001).label(), "<$0.01 est.");
    }

    #[test]
    fn sessions_a_date_of_another_year_names_the_year() {
        use chrono::{Local, TimeZone};
        let at = |y, mo, d| {
            Local
                .with_ymd_and_hms(y, mo, d, 9, 0, 0)
                .unwrap()
                .timestamp()
        };
        let now = at(2026, 12, 15);
        assert_eq!(when_label(Some(at(2026, 1, 2)), false, now), "2 thg 1");
        assert_eq!(
            when_label(Some(at(2015, 1, 2)), false, now),
            "2 thg 1, 2015"
        );
    }

    /// The picture, or `None` on a machine with no GPU adapter (a CI runner).
    fn render_or_skip(
        h: &mut egui_kittest::Harness<'_, crate::app::App>,
    ) -> Option<image::RgbaImage> {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| h.render())) {
            Ok(Ok(img)) => Some(img),
            Ok(Err(e)) if shot::is_no_adapter(&e) => None,
            Ok(Err(e)) => panic!("the headless render failed: {e}"),
            Err(p) if shot::is_no_adapter(&shot::panic_text(p.as_ref())) => None,
            Err(p) => std::panic::resume_unwind(p),
        }
    }

    #[test]
    fn sessions_a_long_value_stays_in_its_cell_wrapped_or_cut() {
        let mut h = testing::app_harness(Route::Sessions);
        let long = "p".repeat(120);
        let rows = vec![Row {
            id: "abcdef".into(),
            project: long.clone(),
            effort: None,
            version: Some("2.0.10".into()),
            tokens: 1,
            ..Default::default()
        }];
        set_loaded(
            &h.ctx,
            Some(Arc::new(Loaded {
                rows,
                ..Default::default()
            })),
        );
        h.run();
        let l = record::take();
        record::begin();
        // every text of the row is recorded with its own cell box, and the cells do not overlap
        let mut cells: Vec<&Element> = l
            .iter()
            .filter(|e| e.kind == "text" && e.y > 400.0 && e.y < 460.0 && e.x > 330.0)
            .collect();
        cells.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap());
        for w in cells.windows(2) {
            assert!(w[0].x + w[0].w <= w[1].x + 0.5, "{:?} / {:?}", w[0], w[1]);
        }
        // the whole string is still recorded
        assert!(cells
            .iter()
            .any(|e| e.text.as_deref() == Some(long.as_str())));
        if let Some(img) = render_or_skip(&mut h) {
            // the pixels of the project cell stop at its right edge (x 646.75 on the board)
            let right: u32 = (647..655u32)
                .flat_map(|x| (402..450u32).map(move |y| (x, y)))
                .filter(|&(x, y)| img.get_pixel(x, y).0[..3] == [28, 25, 23])
                .count() as u32;
            assert!(
                right < 30,
                "text runs into the next column: {right} ink pixels"
            );
        }
    }
}
