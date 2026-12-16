//! The Session screen (board `Session`): one session traced. A back link, the id with its status,
//! four summary tiles, the agent timeline (one lane per agent, the bars grow from the left), the
//! agent list and the strip of events. `--sample` and real data go through the same code: both give
//! a `Detail`.

use super::sessions::{
    self, cell_text, fmt_tokens, not_recorded, silent, style, wrapped, CostCell, Page, Status,
};
use crate::state::{Route, State};
use crate::theme::{self, Face, TextStyle};
use crate::widgets::glyph;
use crate::widgets::statecard::{self, Spec};
use crate::widgets::{
    button,
    card::Card,
    header, icon, meter, motion, paint_box,
    record::{self, Element},
    tag::Tag,
    text,
};
use egui::{Color32, Context, Id, Rect, ScrollArea, Sense, Ui, UiBuilder};
use std::sync::Arc;

// type styles of this board that `theme` has no constant for
/// Mono 14 px text: agent names and token counts on the timeline lanes.
const T_MONO14: TextStyle = style(Face::Mono500, 14.0, 24.0);
/// Mono 15 px text: agent names in the agent list.
const T_MONO15: TextStyle = style(Face::Mono500, 15.0, 24.0);
/// Mono 13 px text: the session id in the back link and the file name on the missing-log card.
const T_MONO13: TextStyle = style(Face::Mono500, 13.0, 20.0);
/// The back link to the Sessions screen and the slash after it: 13 px semibold.
const T_CRUMB: TextStyle = style(Face::Sans600, 13.0, 20.0);
/// 14 px semibold text for the event pills at the bottom.
const T_PILL14: TextStyle = style(Face::Sans600, 14.0, 16.0);
/// 18 px semibold text for the line counts in the lines tile.
const T_PILL18: TextStyle = TextStyle {
    face: Face::Sans600,
    size: 18.0,
    line: 16.0,
    // letter-spacing -0.3px
    spacing_em: -0.3 / 18.0,
    upper: false,
};

/// `.fill{animation:nb-grow .8s cubic-bezier(.2,.8,.2,1) both}` with `animation-delay` 0, .06 s,
/// .12 s ... one step per lane.
pub const BAR_GROW_SECONDS: f32 = meter::GROW_SECONDS;
/// Seconds between the start of two neighbouring lane bars when they grow.
pub const BAR_DELAY_STEP: f32 = 0.06;

/// Height of one lane of the timeline in px.
const LANE_H: f32 = 36.0;
/// Height of one row of the agent list in px.
const LIST_ROW_H: f32 = 40.0;

// ---------------------------------------------------------------- the data

/// One agent of a session: its bar on the timeline and its row in the list.
#[derive(Clone, Debug)]
pub struct AgentRow {
    /// Unique inside the session (a second `explorer` is `explorer 2`); what a click on the row selects.
    pub key: String,
    /// The agent's name, as the lane and the agent list show it.
    pub name: String,
    /// Name of the icon the agent row shows, from icon_for.
    pub icon: String,
    /// Tokens of this agent alone, not counting its subagents.
    pub tokens: u64,
    /// Whether this agent is running, done or failed.
    pub status: Status,
    /// Where the agent's bar starts and ends on the timeline, 0..1 of the session.
    pub start: f32,
    /// End of the agent's bar on the timeline, as a fraction of the session.
    pub end: f32,
}

/// The kind of an event pill, which sets its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    /// A hook command failed.
    HookFailed,
    /// Time spent thinking, shown in minutes.
    Thinking,
    /// The conversation was compacted.
    Compact,
}

/// One event pill in the strip at the bottom of the Session screen.
#[derive(Clone, Debug)]
pub struct EventPill {
    /// The kind of event, which sets the pill's colour.
    pub kind: EventKind,
    /// The text of the pill, with its symbol and count.
    pub label: String,
}

/// Everything the Session screen shows of one session.
#[derive(Clone, Debug, Default)]
pub struct Detail {
    /// The full session id.
    pub id: String,
    /// The project name, shown on the title pill.
    pub project: String,
    /// Running, done or error, if known.
    pub status: Option<Status>,
    /// The Claude Code version that wrote the session, when it is recorded.
    pub version: Option<String>,
    /// Main agent plus subagents.
    pub tokens: u64,
    /// What the cost tile shows: a recorded or estimated cost, pending, or the reason there is none.
    pub cost: Option<CostCell>,
    /// For a session that still runs: the estimate from the price table.
    pub estimate: Option<f64>,
    /// The main agent first when its transcript exists, then its subagents, one row each.
    pub agents: Vec<AgentRow>,
    /// Lines added and removed, or None when they are not recorded.
    pub lines: Option<(u64, u64)>,
    /// The length of the timeline's axis in minutes.
    pub minutes: f32,
    /// The event pills of the session, in the strip at the bottom.
    pub events: Vec<EventPill>,
}

/// What the Session screen has to show for the selected session.
#[derive(Clone)]
pub enum Outcome {
    /// The session was found: its detail.
    Found(Arc<Detail>),
    /// No transcript of that id (a stale link).
    Missing(String),
    /// Nothing could be read at all.
    Empty,
}

/// The icon name for an agent, picked by its name; a generic tool icon when none fits.
pub fn icon_for(name: &str) -> &'static str {
    match name.to_lowercase().as_str() {
        "main" => "agent-main",
        n if n.contains("explor") => "agent-explorer",
        n if n.contains("tester-writer") || n.contains("test-writer") => "agent-tester-writer",
        n if n.contains("tester-execute") => "agent-tester-execute",
        n if n.contains("test-runner") || n.contains("runner") => "agent-test-runner",
        n if n.contains("advisor") => "agent-advisor",
        _ => "kind-tool",
    }
}

/// Unix seconds of an RFC 3339 time, or None when it does not parse.
fn epoch(iso: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(iso)
        .ok()
        .map(|t| t.timestamp())
}

/// The tokens of one transcript file, summed over all its models.
fn totals_of(e: &kit_usage::index::Entry) -> kit_usage::ModelTotals {
    let mut t = kit_usage::ModelTotals::default();
    for m in e.agg.models.values() {
        t.add(m);
    }
    t
}

/// Everything the screen shows of session `id`, from the index of the transcripts.
pub fn detail_real(l: &sessions::Loaded, id: &str) -> Outcome {
    let Some(idx) = &l.index else {
        return Outcome::Empty;
    };
    let main = idx
        .files
        .values()
        .find(|e| !e.agg.is_subagent && e.agg.session_id == id && e.agg.offset > 0);
    let subs: Vec<_> = idx
        .files
        .values()
        .filter(|e| e.agg.is_subagent && e.parent_session.as_deref() == Some(id))
        .collect();
    let row = l.rows.iter().find(|r| r.id == id);
    let (Some(row), true) = (row, main.is_some() || !subs.is_empty()) else {
        return Outcome::Missing(id.to_string());
    };
    let files: Vec<_> = main.iter().copied().chain(subs.iter().copied()).collect();
    let t0 = files
        .iter()
        .filter_map(|e| e.agg.first_ts.as_deref().and_then(epoch))
        .min()
        .unwrap_or(0);
    let t1 = files
        .iter()
        .filter_map(|e| e.agg.last_ts.as_deref().and_then(epoch))
        .max()
        .unwrap_or(t0);
    let span = ((t1 - t0).max(1)) as f32;
    let frac = |e: &kit_usage::index::Entry| {
        let a = e.agg.first_ts.as_deref().and_then(epoch).unwrap_or(t0);
        let b = e.agg.last_ts.as_deref().and_then(epoch).unwrap_or(t1);
        (
            ((a - t0) as f32 / span).clamp(0.0, 1.0),
            ((b - t0) as f32 / span).clamp(0.0, 1.0),
        )
    };
    let mut agents: Vec<AgentRow> = Vec::new();
    let mut add = |name: String, e: &kit_usage::index::Entry, status: Status| {
        let n = agents.iter().filter(|a| a.name == name).count();
        let (start, end) = frac(e);
        agents.push(AgentRow {
            key: if n == 0 {
                name.clone()
            } else {
                format!("{name} {}", n + 1)
            },
            icon: icon_for(&name).to_string(),
            name,
            tokens: totals_of(e).total(),
            status,
            start,
            end,
        });
    };
    if let Some(m) = main {
        add("main".into(), m, row.status);
    }
    for s in &subs {
        let running = !s.deleted
            && s.finished != Some(true)
            && !s.agg.ends_with_cost_state
            && s.agg
                .last_ts
                .as_deref()
                .and_then(epoch)
                .is_some_and(|t| l.now - t >= 0 && l.now - t <= 120);
        let status = if running {
            Status::Running
        } else if s.agg.pending_issue {
            Status::Error
        } else {
            Status::Done
        };
        add(
            kit_usage::transcript::clean_name(s.agent_type.as_deref().unwrap_or("agent")),
            s,
            status,
        );
    }
    // the estimate of a running session: the price table over every file
    let mut est = Some(0.0f64);
    for e in &files {
        for (m, t) in &e.agg.models {
            if t.total() == 0 || m == "<synthetic>" {
                continue;
            }
            let day = e
                .agg
                .first_ts
                .as_deref()
                .and_then(|s| s.get(..10))
                .unwrap_or("9999-12-31");
            est = match (est, kit_usage::report::estimate_usd(m, day, t)) {
                (Some(a), Some(b)) => Some(a + b),
                _ => None,
            };
        }
    }
    let hooks: u64 = files.iter().map(|e| e.agg.hooks_failed).sum();
    let thinking_ms: u64 = files.iter().map(|e| e.agg.thinking_ms).sum();
    let compactions: u64 = files.iter().map(|e| e.agg.compactions).sum();
    let mut events = Vec::new();
    if hooks > 0 {
        events.push(EventPill {
            kind: EventKind::HookFailed,
            label: if hooks == 1 {
                "⚠ Hook failed once".into()
            } else {
                format!("⚠ Hook failed ×{hooks}")
            },
        });
    }
    if thinking_ms > 0 {
        let m = thinking_ms / 60_000;
        events.push(EventPill {
            kind: EventKind::Thinking,
            label: if m == 0 {
                "✦ Thinking <1m".into()
            } else {
                format!("✦ Thinking {m}m")
            },
        });
    }
    if compactions > 0 {
        events.push(EventPill {
            kind: EventKind::Compact,
            label: if compactions == 1 {
                "⟳ Compact once".into()
            } else {
                format!("⟳ Compact ×{compactions}")
            },
        });
    }
    Outcome::Found(Arc::new(Detail {
        id: id.to_string(),
        project: row.project.clone(),
        status: Some(row.status),
        version: row.version.clone(),
        tokens: row.tokens,
        cost: Some(row.cost.clone()),
        estimate: est,
        agents,
        lines: row.lines,
        minutes: span / 60.0,
        events,
    }))
}

/// A session of the sample data other than the board's own: its row, with the tokens split over its
/// agents (the sample has no transcripts to read them from).
pub fn detail_from_row(r: &sessions::Row) -> Detail {
    let n = r.agents.max(1);
    let each = if n > 1 { r.tokens / (2 * n as u64) } else { 0 };
    let mut agents = Vec::new();
    for i in 1..n {
        let name = format!("agent-{}", i + 1);
        let start = 0.1 + 0.6 * (i as f32 / n as f32);
        let status = match (r.status, i + 1 == n) {
            (Status::Running, _) => Status::Running,
            (Status::Error, true) => Status::Error,
            _ => Status::Done,
        };
        agents.push(AgentRow {
            key: name.clone(),
            icon: icon_for(&name).into(),
            name,
            tokens: each,
            status,
            start,
            end: (start + 0.25).min(1.0),
        });
    }
    agents.insert(
        0,
        AgentRow {
            key: "main".into(),
            name: "main".into(),
            icon: icon_for("main").into(),
            tokens: r.tokens - each * (n as u64 - 1),
            status: r.status,
            start: 0.0,
            end: 1.0,
        },
    );
    Detail {
        id: r.id.clone(),
        project: r.project.clone(),
        status: Some(r.status),
        version: r.version.clone(),
        tokens: r.tokens,
        cost: Some(r.cost.clone()),
        estimate: None,
        agents,
        lines: r.lines,
        minutes: 60.0,
        events: Vec::new(),
    }
}

/// Works out what the Session screen shows for the selected id, from the sample or the transcripts.
fn compute(ctx: &Context, st: &State) -> Outcome {
    let l = sessions::loaded(ctx, st);
    let id = sessions::selected(ctx).or_else(|| {
        st.data
            .sample
            .as_ref()
            .map(|s| s.session.detail.id.clone())
            .or_else(|| {
                l.rows
                    .iter()
                    .find(|r| !r.sandbox || st.filters.show_sandbox)
                    .map(|r| r.id.clone())
            })
    });
    let Some(id) = id else {
        return Outcome::Empty;
    };
    match &st.data.sample {
        Some(s) if s.session.detail.id == id => Outcome::Found(Arc::new(s.session.detail.clone())),
        Some(_) => match l.rows.iter().find(|r| r.id == id) {
            Some(r) => Outcome::Found(Arc::new(detail_from_row(r))),
            None => Outcome::Missing(id),
        },
        None => detail_real(&l, &id),
    }
}

/// What the screen shows: worked out once for a session and the data it was read from, not every frame.
pub fn detail(ctx: &Context, st: &State) -> Outcome {
    let l = sessions::loaded(ctx, st);
    let key = Id::unique("kak32-session-detail");
    let want = (
        l.clone(),
        sessions::selected(ctx),
        st.filters.show_sandbox,
        st.is_sample(),
    );
    if let Some((w, o)) = ctx
        .data(|d| d.get_temp::<((Arc<sessions::Loaded>, Option<String>, bool, bool), Outcome)>(key))
    {
        // the same load (not just the same address: a freed one can be handed out again)
        if Arc::ptr_eq(&w.0, &want.0) && w.1 == want.1 && w.2 == want.2 && w.3 == want.3 {
            return o;
        }
    }
    let o = compute(ctx, st);
    ctx.data_mut(|d| d.insert_temp(key, (want, o.clone())));
    o
}

// ---------------------------------------------------------------- shared state

/// The key under which the highlighted agent is kept in the egui context.
pub(crate) fn highlight_id() -> Id {
    Id::unique("kak32-highlighted-agent")
}

/// The agent whose row was clicked: its bar is lit on the timeline.
pub fn highlighted(ctx: &Context) -> Option<String> {
    ctx.data(|d| d.get_temp::<String>(highlight_id()))
}

/// Lights the agent with this key on the timeline, or clears the light when key is None.
pub fn set_highlight(ctx: &Context, key: Option<String>) {
    ctx.data_mut(|d| match key {
        Some(k) => {
            d.insert_temp(highlight_id(), k);
        }
        None => {
            d.remove::<String>(highlight_id());
        }
    });
}

/// A number that changes each time the screen is opened (it was not drawn in the pass before), so
/// the bars grow again when the screen is shown again, and not when an agent row is clicked.
fn visit_epoch(ctx: &Context) -> u64 {
    let pass = ctx.cumulative_pass_nr();
    let (k_last, k_epoch) = (
        Id::unique("kak32-session-last-pass"),
        Id::unique("kak32-session-epoch"),
    );
    let last: Option<u64> = ctx.data(|d| d.get_temp(k_last));
    let mut epoch: u64 = ctx.data(|d| d.get_temp(k_epoch)).unwrap_or(0);
    if last.is_none_or(|p| p + 1 < pass) {
        epoch += 1;
        ctx.data_mut(|d| d.insert_temp(k_epoch, epoch));
    }
    ctx.data_mut(|d| d.insert_temp(k_last, pass));
    epoch
}

// ---------------------------------------------------------------- axis

/// `0m`, `20m`, `1h 10m`, `2h`.
pub fn fmt_minutes(m: f32) -> String {
    let m = m.round().max(0.0) as u64;
    if m >= 1440 {
        let (d, h) = (m / 1440, m % 1440 / 60);
        return if h == 0 {
            format!("{d}d")
        } else {
            format!("{d}d {h}h")
        };
    }
    match (m / 60, m % 60) {
        (0, mm) => format!("{mm}m"),
        (h, 0) => format!("{h}h"),
        (h, mm) => format!("{h}h {mm}m"),
    }
}

/// The ticks of the axis: 0, every step of a round size while it stays clear of the end, and the end.
/// 70 minutes: `0m`, `20m`, `40m`, `1h 10m`.
pub fn axis_ticks(minutes: f32) -> Vec<(f32, String)> {
    let minutes = minutes.max(1.0);
    let step = [
        1.0, 2.0, 5.0, 10.0, 15.0, 20.0, 30.0, 60.0, 120.0, 180.0, 360.0, 720.0, 1440.0, 2880.0,
        7200.0, 14400.0, 43200.0,
    ]
    .into_iter()
    .find(|s| minutes / s <= 3.5)
    .unwrap_or(43200.0);
    let mut out = vec![(0.0, fmt_minutes(0.0))];
    let mut t = step;
    while t < minutes * 0.85 {
        out.push((t / minutes, fmt_minutes(t)));
        t += step;
    }
    out.push((1.0, fmt_minutes(minutes)));
    out
}

// ---------------------------------------------------------------- the screen

/// Draws the Session screen for the selected session in content: its detail, or a message.
pub fn show(ui: &mut Ui, st: &mut State, content: Rect) {
    let o = detail(ui.ctx(), st);
    show_outcome(ui, st, content, &o);
    // the states this session is in, as cards over the page (real data only; the board of this
    // screen has none of them)
    if let (Outcome::Found(d), false) = (&o, st.is_sample()) {
        for (i, spec) in notices(d).iter().enumerate() {
            statecard::notice(ui, content, spec, i);
        }
    }
}

/// The state cards that apply to a session: its cost is still being worked out, the Claude Code
/// version did not record its line counts, a hook failed.
pub fn notices(d: &Detail) -> Vec<Spec> {
    let id = sessions::short_id(&d.id);
    let running = matches!(d.status, Some(Status::Running));
    let mut v = Vec::new();
    if running {
        v.push(Spec::pending_cost(&id, d.estimate));
    }
    if let (Some(ver), None, false) = (&d.version, d.lines, running) {
        v.push(Spec::not_recorded(ver));
    }
    if let Some(e) = d.events.iter().find(|e| e.kind == EventKind::HookFailed) {
        v.push(Spec::hook_failed(&e.label, None));
    }
    v
}

/// Draws the back link and the session id, and goes back to the list on a click.
fn back_link(ui: &mut Ui, st: &mut State, p: &Page, id: &str) {
    let y = p.cy + 24.0;
    let w = glyph::width(ui, "← Lịch sử phiên", &T_CRUMB);
    let link = Rect::from_min_size(egui::pos2(p.x0, y + 2.0), egui::vec2(w, 16.0));
    let resp = ui.interact(link, Id::unique("session-back"), Sense::click());
    glyph::label(
        ui,
        egui::pos2(p.x0, y),
        "← Lịch sử phiên",
        &T_CRUMB,
        theme::INK,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    // " / " and the id, in mono: the board's `div` holds the slash as its own text
    let sx = p.x0 + w + 7.0;
    silent(|| text::left(ui, egui::pos2(sx, y), "/", &T_CRUMB, theme::INK));
    if record::active() {
        record::push(
            Element::new(
                "text",
                Rect::from_min_size(egui::pos2(p.x0, y), egui::vec2(p.w, 21.0)),
            )
            .text("/")
            .font("Be Vietnam Pro", 13.0, 600),
        );
    }
    let ix = p.x0 + w + 18.83;
    text::left(ui, egui::pos2(ix, y), id, &T_MONO13, theme::INK);
    if resp.clicked() {
        if st.back.last() == Some(&Route::Sessions) {
            st.go_back();
        } else {
            st.go(Route::Sessions);
        }
    }
}

/// Draws the Session screen for an outcome: the title and the detail, or a message.
pub fn show_outcome(ui: &mut Ui, st: &mut State, content: Rect, o: &Outcome) {
    let p = Page::new(content);
    let id_text = match o {
        Outcome::Found(d) => sessions::short_id(&d.id),
        Outcome::Missing(id) => sessions::short_id(id),
        Outcome::Empty => String::new(),
    };
    back_link(ui, st, &p, &id_text);
    let title = format!("Phiên {id_text}");
    let tr = header::draw(ui, egui::pos2(p.x0, p.cy + 61.0), title.trim(), None);
    match o {
        Outcome::Found(d) => found(ui, &p, tr, d),
        Outcome::Missing(id) => missing(ui, &p, id),
        Outcome::Empty => empty(ui, &p),
    }
}

/// A status tag 30 px high, with its label, fill and an optional dot.
fn pill30(label: &str, fill: Color32, dot: Option<Color32>) -> Tag<'_> {
    let mut t = Tag::new(label, fill).size(30.0, 12.0, theme::T_PILL);
    if let Some(c) = dot {
        t = t.dot(c);
    }
    t
}

/// Draws a found session: the title pills, four tiles, the timeline, the agents and the events.
fn found(ui: &mut Ui, p: &Page, title: Rect, d: &Detail) {
    let status = d.status.unwrap_or(Status::Done);
    // the status pill and the project, 30 px high
    let sp = pill30(status.label(), status.soft(), Some(status.dot()));
    let r = sp.draw(ui, egui::pos2(title.max.x + 12.0, title.min.y + 4.0));
    // a long project name is cut so the pill stays on the page
    let proj: String = if d.project.chars().count() > 40 {
        let mut c: String = d.project.chars().take(39).collect();
        c.push('…');
        c
    } else {
        d.project.clone()
    };
    pill30(&format!("⑂ {proj}"), theme::BG_MUTED, None)
        .draw(ui, egui::pos2(r.max.x + 12.0, title.min.y + 4.0));

    // four tiles
    let tw = (p.w - 48.0) / 4.0;
    let ty = p.cy + 115.0;
    let tile = |i: usize| {
        Rect::from_min_size(
            egui::pos2(p.x0 + i as f32 * (tw + 16.0), ty),
            egui::vec2(tw, 104.0),
        )
    };
    let fills = [
        theme::BUTTER,
        theme::BG_SURFACE,
        theme::LAVENDER,
        theme::BG_SURFACE,
    ];
    for (i, f) in fills.iter().enumerate() {
        Card::default()
            .fill(*f)
            .show(ui, ("session-tile", i), tile(i));
    }
    let (num_cost, sub_cost) = cost_tile(d);
    let running = d
        .agents
        .iter()
        .filter(|a| a.status == Status::Running)
        .count();
    let agents_num = format!(
        "{} {}",
        d.agents.len(),
        if d.agents.len() == 1 {
            "agent"
        } else {
            "agents"
        }
    );
    let agents_sub = if running > 0 {
        format!("{running} đang chạy")
    } else {
        "không có agent đang chạy".to_string()
    };
    for (i, num, sub) in [
        (0, fmt_tokens(d.tokens), "tokens".to_string()),
        (1, num_cost, sub_cost),
        (2, agents_num, agents_sub),
    ] {
        let r = tile(i);
        text::left(
            ui,
            egui::pos2(r.min.x + 22.0, r.min.y + 23.0),
            &num,
            &theme::T_NUM,
            theme::INK,
        );
        text::left(
            ui,
            egui::pos2(r.min.x + 22.0, r.min.y + 57.0),
            &sub,
            &theme::T_BODY,
            theme::INK,
        );
    }
    let r = tile(3);
    match d.lines {
        Some((a, rm)) => {
            let plus = format!("+{}", sessions::thousands(a));
            let minus = format!("−{}", sessions::thousands(rm));
            let first = Tag::new(&plus, theme::BG_MUTED).size(32.0, 10.0, T_PILL18);
            let fr = first.draw(ui, egui::pos2(r.min.x + 22.0, r.min.y + 26.5));
            Tag::new(&minus, theme::BG_MUTED)
                .size(32.0, 10.0, T_PILL18)
                .draw(ui, egui::pos2(fr.max.x + 7.32, r.min.y + 26.5));
        }
        None => {
            // a running session has no final line count yet
            let words = if d.status == Some(Status::Running) {
                "đang tính".to_string()
            } else {
                not_recorded(d.version.as_deref())
            };
            text::left(
                ui,
                egui::pos2(r.min.x + 22.0, r.min.y + 32.0),
                &words,
                &theme::T_BODY,
                theme::INK,
            );
        }
    }
    text::left(
        ui,
        egui::pos2(r.min.x + 22.0, r.min.y + 58.5),
        "dòng code",
        &theme::T_BODY,
        theme::INK,
    );

    // the two panels and the strip of events
    let strip = Rect::from_min_size(egui::pos2(p.x0, p.bottom - 72.0), egui::vec2(p.w, 72.0));
    let py = p.cy + 235.0;
    let col = (p.w - 11.0 * 16.0) / 12.0;
    let w7 = 7.0 * col + 6.0 * 16.0;
    let w5 = 5.0 * col + 4.0 * 16.0;
    let ph = (strip.min.y - 16.0 - py).max(120.0);
    let timeline = Rect::from_min_size(egui::pos2(p.x0, py), egui::vec2(w7, ph));
    let list = Rect::from_min_size(egui::pos2(p.x0 + w7 + 16.0, py), egui::vec2(w5, ph));
    Card::default().show(ui, "session-timeline", timeline);
    Card::default().show(ui, "session-agents", list);
    draw_timeline(ui, timeline, d);
    draw_agents(ui, list, d);
    draw_events(ui, strip, d);
}

/// The number and the line under it for the cost tile, from the cost cell and the estimate.
fn cost_tile(d: &Detail) -> (String, String) {
    match &d.cost {
        Some(CostCell::Pending) | None => (
            "đang tính".into(),
            match d.estimate {
                Some(e) => format!("ước tính ~${e:.2} từ usage"),
                None => "chưa có giá cho model này".into(),
            },
        ),
        Some(CostCell::Usd(u)) => (sessions::fmt_usd(*u), "chi phí Claude Code đã ghi".into()),
        Some(CostCell::Estimate(u)) => (
            format!("{} est.", sessions::fmt_usd(*u)),
            "ước tính từ bảng giá".into(),
        ),
        Some(CostCell::NoUsage) => ("no usage".into(), "chưa có token nào".into()),
        Some(c) => (c.label(), "chưa có giá để tính".into()),
    }
}

/// The bar colour of a status: lavender running, mint done, coral error.
fn status_color(s: Status) -> Color32 {
    match s {
        Status::Running => theme::LAVENDER,
        Status::Done => theme::MINT,
        Status::Error => theme::CORAL,
    }
}

/// Rows from `region`'s top, scrolling inside it when they do not fit.
fn scroll_rows(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug + Copy,
    region: Rect,
    n: usize,
    row_h: f32,
    mut f: impl FnMut(&mut Ui, usize, Rect),
) {
    let mut child = ui.new_child(UiBuilder::new().max_rect(region));
    child.set_clip_rect(region.intersect(ui.clip_rect()));
    ScrollArea::vertical()
        .id_salt(("session-rows", id))
        .max_height(region.height())
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            let origin = ui.cursor().min;
            for i in 0..n {
                f(
                    ui,
                    i,
                    Rect::from_min_size(
                        egui::pos2(origin.x, origin.y + i as f32 * row_h),
                        egui::vec2(region.width(), row_h),
                    ),
                );
            }
            ui.allocate_space(egui::vec2(region.width(), n as f32 * row_h));
        });
}

/// Draws the timeline card: a lane per agent with its bar and token count, and the axis.
fn draw_timeline(ui: &mut Ui, card: Rect, d: &Detail) {
    let cx = card.min.x + 22.0;
    let inner_w = card.width() - 44.0;
    text::left(
        ui,
        egui::pos2(cx, card.min.y + 18.0),
        "Agent timeline",
        &theme::T_H3,
        theme::INK,
    );
    let sub = "Màu = trạng thái: lavender đang chạy · mint xong · coral lỗi";
    let sr = Rect::from_min_size(egui::pos2(cx, card.min.y + 44.0), egui::vec2(inner_w, 20.0));
    silent(|| text::left(ui, sr.min, sub, &theme::T_BODY_SM, theme::INK));
    if record::active() {
        record::push(
            Element::new("text", sr)
                .text(sub)
                .font("Be Vietnam Pro", 13.0, 400),
        );
    }
    let top = card.min.y + 70.0;
    let cap = (((card.max.y - 18.0 - 26.0 - top) / LANE_H).floor() as usize).max(1);
    let shown = d.agents.len().min(cap);
    let region = Rect::from_min_size(
        egui::pos2(cx, top),
        egui::vec2(inner_w, shown as f32 * LANE_H),
    );
    let lane_x = cx + 130.0;
    let lane_w = inner_w - 200.0;
    let hl = highlighted(ui.ctx());
    let reduced = motion::reduced(ui.ctx());
    let epoch = visit_epoch(ui.ctx());
    let now = ui.input(|i| i.time);
    scroll_rows(ui, "lanes", region, d.agents.len(), LANE_H, |ui, i, row| {
        let a = &d.agents[i];
        let lit = hl.as_deref() == Some(a.key.as_str());
        if lit {
            let lane = row.shrink2(egui::vec2(-6.0, 0.0));
            ui.painter().rect_filled(lane, 8.0, theme::BUTTER_SOFT);
            if record::active() {
                record::push(
                    Element::new("box", lane)
                        .fill(theme::BUTTER_SOFT)
                        .radius(8.0)
                        .named("lane-highlight"),
                );
            }
        }
        sessions::cell_text_fit(
            ui,
            Rect::from_min_size(
                egui::pos2(row.min.x, row.min.y + 6.0),
                egui::vec2(130.0, 24.0),
            ),
            egui::pos2(row.min.x, row.min.y + 6.0),
            &a.name,
            &T_MONO14,
            theme::INK,
            false,
            122.0,
            1,
        );
        // the dashed lane line, `border-left: 1.5px dashed var(--ink-secondary)`
        ui.painter().extend(egui::Shape::dashed_line(
            &[
                egui::pos2(lane_x + 0.5, row.min.y),
                egui::pos2(lane_x + 0.5, row.max.y),
            ],
            egui::Stroke::new(1.0, theme::INK_SECONDARY),
            3.0,
            3.0,
        ));
        let usable = lane_w - 1.0;
        let x = lane_x + 1.0 + a.start * usable;
        let w = ((a.end - a.start) * usable)
            .max(8.0)
            .min(lane_x + 1.0 + usable - x + 0.01);
        let full = Rect::from_min_size(egui::pos2(x, row.min.y + 8.0), egui::vec2(w, 20.0));
        let progress = if reduced {
            1.0
        } else {
            let delay = i as f64 * BAR_DELAY_STEP as f64;
            let key = Id::unique(("lane-start", i, d.id.as_str(), epoch));
            let start: f64 = ui
                .ctx()
                .data_mut(|dt| *dt.get_temp_mut_or_insert_with(key, || now));
            let t = (((now - start) - delay) / BAR_GROW_SECONDS as f64).clamp(0.0, 1.0) as f32;
            if t < 1.0 {
                ui.ctx().request_repaint();
            }
            motion::bezier_out(t)
        };
        let drawn =
            Rect::from_min_size(full.min, egui::vec2(full.width() * progress, full.height()));
        if drawn.width() >= 1.0 {
            paint_box(
                ui,
                drawn,
                status_color(a.status),
                theme::BORDER_BASE,
                6.0,
                theme::SHADOW_SM,
            );
        }
        if record::active() {
            // what is on screen now (the bar grows from the left), next to the finished bar
            record::push(
                Element::new("shape", drawn)
                    .fill(status_color(a.status))
                    .named("timeline-bar-drawn"),
            );
            record::push(
                Element::new("box", full)
                    .fill(status_color(a.status))
                    .border(theme::BORDER_BASE)
                    .radius(6.0)
                    .shadow(theme::SHADOW_SM)
                    .named("timeline-bar"),
            );
        }
        let vb = Rect::from_min_size(
            egui::pos2(row.min.x + inner_w - 70.0, row.min.y + 6.0),
            egui::vec2(70.0, 24.0),
        );
        let s = fmt_tokens(a.tokens);
        let wv = text::width(ui, &s, &T_MONO14);
        cell_text(
            ui,
            vb,
            egui::pos2(vb.max.x - wv, vb.min.y),
            &s,
            &T_MONO14,
            theme::INK,
            false,
        );
    });
    // the axis under the lanes
    let ay = region.max.y + 6.0;
    let ticks = axis_ticks(d.minutes);
    let n = ticks.len();
    for (i, (f, label)) in ticks.into_iter().enumerate() {
        let w = text::width(ui, &label, &theme::T_BODY_SM);
        let x = if i == 0 {
            lane_x
        } else if i + 1 == n {
            lane_x + lane_w - w
        } else {
            lane_x + f * lane_w - w / 2.0
        };
        text::left(ui, egui::pos2(x, ay), &label, &theme::T_BODY_SM, theme::INK);
    }
}

/// Draws the agent list card: one row per agent, and a click on a row lights its lane.
fn draw_agents(ui: &mut Ui, card: Rect, d: &Detail) {
    let cx = card.min.x + 22.0;
    let inner_w = card.width() - 44.0;
    text::left(
        ui,
        egui::pos2(cx, card.min.y + 18.0),
        "Danh sách agent",
        &theme::T_H3,
        theme::INK,
    );
    let top = card.min.y + 48.0;
    let cap = (((card.max.y - 18.0 - top) / LIST_ROW_H).floor() as usize).max(1);
    let shown = d.agents.len().min(cap);
    let region = Rect::from_min_size(
        egui::pos2(cx, top),
        egui::vec2(inner_w, shown as f32 * LIST_ROW_H),
    );
    let hl = highlighted(ui.ctx());
    let mut clicked: Option<String> = None;
    scroll_rows(
        ui,
        "agents",
        region,
        d.agents.len(),
        LIST_ROW_H,
        |ui, i, row| {
            let a = &d.agents[i];
            let resp = ui.interact(
                row,
                Id::unique(("agent-row", i, a.key.as_str())),
                Sense::click(),
            );
            if hl.as_deref() == Some(a.key.as_str()) {
                let lit = row.shrink2(egui::vec2(-6.0, 0.0));
                ui.painter().rect_filled(lit, 8.0, theme::BUTTER_SOFT);
                if record::active() {
                    record::push(
                        Element::new("box", lit)
                            .fill(theme::BUTTER_SOFT)
                            .radius(8.0)
                            .named("row-highlight"),
                    );
                }
            } else if resp.hovered() {
                ui.painter()
                    .rect_filled(row.shrink2(egui::vec2(-6.0, 0.0)), 8.0, theme::BG_MUTED);
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            icon::draw(
                ui,
                Rect::from_min_size(
                    egui::pos2(row.min.x, row.min.y + 7.0),
                    egui::vec2(26.0, 26.0),
                ),
                &a.icon,
            );
            let pill = a.status.pill().size(24.0, 10.0, theme::T_PILL);
            let pill = Tag {
                pulse: false,
                ..pill
            };
            let pw = pill.width(ui);
            let name_x = row.min.x + 36.0;
            let name_box = Rect::from_min_size(
                egui::pos2(name_x, row.min.y + 8.0),
                egui::vec2(row.max.x - pw - 10.0 - name_x, 24.0),
            );
            sessions::cell_text_fit(
                ui,
                name_box,
                name_box.min,
                &a.name,
                &T_MONO15,
                theme::INK,
                false,
                name_box.width(),
                1,
            );
            pill.draw(ui, egui::pos2(row.max.x - pw, row.min.y + 8.0));
            if resp.clicked() {
                clicked = Some(a.key.clone());
            }
        },
    );
    if let Some(k) = clicked {
        // a second click on the same agent lights nothing
        set_highlight(ui.ctx(), (hl.as_deref() != Some(k.as_str())).then_some(k));
    }
}

/// Draws the event strip at the bottom: the event pills, or a line saying there are none.
fn draw_events(ui: &mut Ui, strip: Rect, d: &Detail) {
    Card::default().show(ui, "session-events", strip);
    let cy = strip.min.y;
    let tw = text::width(ui, "Sự kiện", &theme::T_H3);
    text::left(
        ui,
        egui::pos2(strip.min.x + 22.0, cy + 24.0),
        "Sự kiện",
        &theme::T_H3,
        theme::INK,
    );
    let mut x = strip.min.x + 22.0 + tw + 12.0;
    if d.events.is_empty() {
        text::left(
            ui,
            egui::pos2(x, cy + 26.0),
            "Chưa có sự kiện nào",
            &theme::T_BODY_SM,
            theme::INK_SECONDARY,
        );
        return;
    }
    for e in &d.events {
        let fill = match e.kind {
            EventKind::HookFailed => theme::CORAL,
            EventKind::Thinking => theme::LAVENDER,
            EventKind::Compact => theme::BUTTER,
        };
        let r = Tag::new(&e.label, fill)
            .size(32.0, 14.0, T_PILL14)
            .draw(ui, egui::pos2(x, cy + 20.0));
        x = r.max.x + 12.0;
    }
}

/// A session id the index does not hold: the card of the States board that names the file.
fn missing(ui: &mut Ui, p: &Page, id: &str) {
    let msg =
        "Không tìm thấy log của phiên này. Mở lại Lịch sử phiên và chọn phiên khác, hoặc đọc lại.";
    // the card grows with its sentence: title, sentence, the file, the button
    let lines = sessions::wrapped_lines(ui, 233.0, msg, &theme::T_BODY_SM);
    let h = (64.0 + 30.0 + lines as f32 * 20.0 + 4.0 + 20.0 + 10.0 + 26.0 + 16.0).max(184.66);
    let r = Rect::from_min_size(egui::pos2(p.x0, p.cy + 115.0), egui::vec2(277.0, h));
    Card::default()
        .fill(theme::CORAL_SOFT)
        .show(ui, "session-missing", r);
    icon::draw(
        ui,
        Rect::from_min_size(
            egui::pos2(r.center().x - 20.0, r.min.y + 18.0),
            egui::vec2(40.0, 40.0),
        ),
        "state-warn",
    );
    let title = "Không thể đọc log";
    let w = text::width(ui, title, &theme::T_H3);
    let ty = r.min.y + 64.0;
    text::left(
        ui,
        egui::pos2(r.center().x - w / 2.0, ty),
        title,
        &theme::T_H3,
        theme::INK,
    );
    let body = wrapped(
        ui,
        egui::pos2(r.min.x + 22.0, ty + 30.0),
        233.0,
        msg,
        &theme::T_BODY_SM,
        theme::INK,
    );
    text::left(
        ui,
        egui::pos2(r.min.x + 22.0, body.max.y + 2.0),
        &format!(
            "…/{}.jsonl",
            if id.chars().count() > 13 {
                format!("{}…", id.chars().take(12).collect::<String>())
            } else {
                id.to_string()
            }
        ),
        &T_MONO13,
        theme::INK,
    );
    let resp = button::draw_in(
        ui,
        "session-retry",
        Rect::from_min_size(
            egui::pos2(r.min.x + 22.0, r.max.y - 14.0 - 26.0),
            egui::vec2(233.0, 26.0),
        ),
        "Thử lại",
        button::Tint::Secondary,
        true,
    );
    if resp.clicked() {
        sessions::set_loaded(ui.ctx(), None);
    }
}

/// Nothing was read at all: the same card as the Sessions screen.
fn empty(ui: &mut Ui, p: &Page) {
    let r = Rect::from_min_size(egui::pos2(p.x0, p.cy + 115.0), egui::vec2(277.0, 184.66));
    Card::default().show(ui, "session-empty", r);
    icon::draw(
        ui,
        Rect::from_min_size(
            egui::pos2(r.center().x - 20.0, r.min.y + 24.33),
            egui::vec2(40.0, 40.0),
        ),
        "flower",
    );
    let title = "Dự án trống";
    let w = text::width(ui, title, &theme::T_H3);
    let ty = r.min.y + 70.33;
    text::left(
        ui,
        egui::pos2(r.center().x - w / 2.0, ty),
        title,
        &theme::T_H3,
        theme::INK,
    );
    wrapped(
        ui,
        egui::pos2(r.min.x + 22.0, ty + 30.0),
        233.0,
        "Chưa có phiên nào. Chạy Claude Code trong thư mục dự án rồi quay lại, app tự đọc phiên mới.",
        &theme::T_BODY_SM,
        theme::INK,
    );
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

    fn center(e: &Element) -> egui::Pos2 {
        egui::pos2(e.x + e.w / 2.0, e.y + e.h / 2.0)
    }

    fn frame(h: &mut egui_kittest::Harness<'_, crate::app::App>) -> Vec<Element> {
        h.run();
        let l = record::take();
        record::begin();
        l
    }

    fn fixture_projects() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../kit-usage/tests/fixtures/home/.claude/projects")
    }

    fn board_strings() -> Vec<String> {
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("design/strings/Session.json");
        serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
    }

    #[test]
    fn session_has_every_board_string() {
        let drawn = shot::draw(&sample_cfg(), Route::Session, false).unwrap();
        let have: Vec<String> = record::texts(&drawn.elements)
            .iter()
            .map(|t| t.to_lowercase())
            .collect();
        let missing: Vec<String> = board_strings()
            .into_iter()
            .filter(|s| !have.contains(&s.to_lowercase()))
            .collect();
        assert!(missing.is_empty(), "board strings not drawn: {missing:?}");
    }

    #[test]
    fn session_matches_board_elements() {
        design_test::assert_matches_board("Session");
        let drawn = shot::draw(&sample_cfg(), Route::Session, false).unwrap();
        let r = design_test::match_elements(&design_test::load_board("Session"), &drawn.elements);
        eprintln!(
            "Session: {}/{} board elements matched, unmatched {:?}",
            r.matched, r.total, r.unmatched
        );
    }

    #[test]
    fn session_draws_every_board_visual() {
        let drawn = shot::draw(&sample_cfg(), Route::Session, false).unwrap();
        design_test::assert_draws_every_visual_in("Session", &drawn.elements);
        // five timeline bars, each with the board's border, radius and shadow
        let bars: Vec<_> = drawn
            .elements
            .iter()
            .filter(|e| e.name.as_deref() == Some("timeline-bar"))
            .collect();
        assert_eq!(bars.len(), 5);
        assert!(bars
            .iter()
            .all(|b| b.border == 2.0 && b.radius == 6.0 && b.shadow == 2.0 && b.h == 20.0));
        // `.fill{animation:nb-grow .8s cubic-bezier(.2,.8,.2,1) both}` and the lane delays of the board
        let css = std::fs::read_to_string(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("design/spec/_shared.md"),
        )
        .unwrap();
        assert!(css.contains("nb-grow .8s cubic-bezier(.2,.8,.2,1)"));
        assert_eq!(BAR_GROW_SECONDS, 0.8);
        let src = std::fs::read_to_string(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("design/source/Session.dc.html"),
        )
        .unwrap();
        for i in 0..5 {
            assert!(
                src.contains(
                    &format!("animation-delay:{:.2}s", i as f32 * BAR_DELAY_STEP)
                        .replace("0.00", "0.0")
                ),
                "lane {i}"
            );
        }
    }

    #[test]
    fn session_the_back_link_returns_to_sessions_with_the_same_filters() {
        let mut h = testing::app_harness(Route::Sessions);
        h.state_mut().state.filters.sessions_chips = vec![false, false, true];
        h.state_mut().state.filters.project = Some("kanban-agent-kit".into());
        let l = frame(&mut h);
        let link = l
            .iter()
            .find(|e| e.kind == "text" && e.text.as_deref() == Some("7b1d80"))
            .unwrap();
        testing::click(&mut h, center(link));
        assert_eq!(h.state().state.route, Route::Session);
        let l = frame(&mut h);
        let back = l
            .iter()
            .find(|e| e.text.as_deref() == Some("← Lịch sử phiên") && e.y < 130.0)
            .unwrap();
        testing::click(&mut h, center(back));
        assert_eq!(h.state().state.route, Route::Sessions);
        assert_eq!(
            h.state().state.filters.sessions_chips,
            vec![false, false, true]
        );
        assert_eq!(
            h.state().state.filters.project.as_deref(),
            Some("kanban-agent-kit")
        );
        let l = frame(&mut h);
        let ids: Vec<_> = l
            .iter()
            .filter(|e| {
                e.kind == "text" && e.font.as_deref() == Some("JetBrains Mono") && e.size == 14.0
            })
            .filter_map(|e| e.text.clone())
            .collect();
        assert_eq!(ids, vec!["7b1d80".to_string()]);
    }

    #[test]
    fn session_the_back_link_goes_to_sessions_even_with_nothing_to_go_back_to() {
        let mut h = testing::app_harness(Route::Session);
        let l = frame(&mut h);
        let back = l
            .iter()
            .find(|e| e.text.as_deref() == Some("← Lịch sử phiên"))
            .unwrap();
        testing::click(&mut h, center(back));
        assert_eq!(h.state().state.route, Route::Sessions);
    }

    #[test]
    fn session_the_search_field_opens_the_palette() {
        let mut h = testing::app_harness(Route::Session);
        testing::click(&mut h, egui::pos2(400.0, 63.0));
        assert_eq!(h.state().state.route, Route::Palette);
    }

    #[test]
    fn session_the_sample_agents_add_up_to_the_session_total() {
        let s = crate::sample::build().session.detail;
        assert_eq!(s.agents.iter().map(|a| a.tokens).sum::<u64>(), s.tokens);
        assert!(s.agents.iter().any(|a| a.name == "main"));
    }

    fn real_loaded() -> (crate::state::Data, std::sync::Arc<sessions::Loaded>) {
        let data = crate::state::Data {
            projects: Some(fixture_projects()),
            no_index: true,
            ..Default::default()
        };
        let l = std::sync::Arc::new(sessions::load_real(&data));
        (data, l)
    }

    #[test]
    fn session_real_data_agent_tokens_add_up_to_the_row_and_the_main_agent_is_in() {
        let (_, l) = real_loaded();
        let mut checked = 0;
        for r in l.rows.iter().filter(|r| !r.sandbox) {
            let Outcome::Found(d) = detail_real(&l, &r.id) else {
                continue;
            };
            let sum: u64 = d.agents.iter().map(|a| a.tokens).sum();
            assert_eq!(sum, r.tokens, "session {}", r.id);
            assert_eq!(d.agents.len(), r.agents, "session {}", r.id);
            assert_eq!(d.cost, Some(r.cost.clone()));
            assert!(d.agents.iter().filter(|a| a.name == "main").count() <= 1);
            for a in &d.agents {
                assert!(
                    (0.0..=1.0).contains(&a.start)
                        && (0.0..=1.0).contains(&a.end)
                        && a.start <= a.end
                );
            }
            checked += 1;
        }
        assert!(checked >= 8, "checked {checked} sessions");
        // a session with subagents has a lane for each, and one without has the main lane only
        let many = l.rows.iter().find(|r| r.agents > 1 && !r.sandbox).unwrap();
        let Outcome::Found(d) = detail_real(&l, &many.id) else {
            panic!()
        };
        assert!(d.agents.len() > 1);
        let one = l.rows.iter().find(|r| r.agents == 1 && !r.sandbox).unwrap();
        let Outcome::Found(d) = detail_real(&l, &one.id) else {
            panic!()
        };
        assert_eq!(d.agents.len(), 1);
        assert_eq!(d.agents[0].name, "main");
    }

    #[test]
    fn session_real_data_draws_every_session_of_the_fixture_without_a_raw_error() {
        let (data, l) = real_loaded();
        for r in l.rows.iter().filter(|r| !r.sandbox) {
            let mut h = testing::app_harness(Route::Session);
            h.state_mut().state.data = data.clone();
            sessions::set_loaded(&h.ctx, Some(l.clone()));
            h.ctx
                .data_mut(|d| d.insert_temp(Id::unique("kak32-selected-session"), r.id.clone()));
            let list = frame(&mut h);
            let t = record::texts(&list);
            assert!(
                t.contains(&format!("Phiên {}", sessions::short_id(&r.id))),
                "{}: {t:?}",
                r.id
            );
            let all = t.join("\n");
            assert!(
                !all.contains("$-0.00") && !all.contains("NaN") && !all.contains("inf"),
                "{all}"
            );
            assert!(list.iter().any(|e| e.kind == "card"), "{}", r.id);
        }
    }

    #[test]
    fn session_a_running_session_shows_dang_tinh_and_its_estimate() {
        let d = crate::sample::build().session.detail;
        let (num, sub) = cost_tile(&d);
        assert_eq!(num, "đang tính");
        assert_eq!(sub, "ước tính ~$2.41 từ usage");
        let done = Detail {
            cost: Some(CostCell::Usd(2.15)),
            ..d.clone()
        };
        assert_eq!(cost_tile(&done).0, "$2.15");
        let est = Detail {
            cost: Some(CostCell::Estimate(1.38)),
            ..d.clone()
        };
        assert_eq!(cost_tile(&est).0, "$1.38 est.");
        let none = Detail {
            cost: Some(CostCell::Pending),
            estimate: None,
            ..d
        };
        assert_eq!(cost_tile(&none).1, "chưa có giá cho model này");
    }

    #[test]
    fn session_a_stale_id_shows_the_card_that_names_the_file() {
        let mut h = testing::app_harness(Route::Session);
        h.ctx.data_mut(|d| {
            d.insert_temp(Id::unique("kak32-selected-session"), "deadbe".to_string())
        });
        let l = frame(&mut h);
        let t = record::texts(&l);
        assert!(t.contains(&"Không thể đọc log".to_string()), "{t:?}");
        assert!(t.contains(&"…/deadbe.jsonl".to_string()), "{t:?}");
        assert!(t.contains(&"Phiên deadbe".to_string()));
        assert!(l
            .iter()
            .any(|e| e.kind == "icon" && e.name.as_deref() == Some("state-warn")));
        // the back link still works
        let back = l
            .iter()
            .find(|e| e.text.as_deref() == Some("← Lịch sử phiên"))
            .unwrap();
        testing::click(&mut h, center(back));
        assert_eq!(h.state().state.route, Route::Sessions);
    }

    #[test]
    fn session_with_nothing_read_shows_the_empty_card() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = Config {
            projects: Some(dir.path().to_path_buf()),
            no_index: true,
            ..Default::default()
        };
        let drawn = shot::draw(&cfg, Route::Session, false).unwrap();
        assert!(record::texts(&drawn.elements).contains(&"Dự án trống".to_string()));
    }

    #[test]
    fn session_the_axis_runs_from_0m_to_the_length_of_the_session() {
        let t: Vec<String> = axis_ticks(70.0).into_iter().map(|(_, l)| l).collect();
        assert_eq!(t, vec!["0m", "20m", "40m", "1h 10m"]);
        let f: Vec<f32> = axis_ticks(70.0).into_iter().map(|(f, _)| f).collect();
        assert!(
            (f[1] - 20.0 / 70.0).abs() < 1e-6 && (f[2] - 40.0 / 70.0).abs() < 1e-6 && f[3] == 1.0
        );
        // a minute, a day, a degenerate span: always 0 first and the end last
        for m in [0.0, 0.2, 1.0, 5.0, 59.0, 600.0, 3000.0] {
            let t = axis_ticks(m);
            assert_eq!(t[0].1, "0m");
            assert_eq!(t.last().unwrap().0, 1.0);
            assert!(t.len() <= 6, "{m}: {t:?}");
        }
        assert_eq!(fmt_minutes(120.0), "2h");
        assert_eq!(fmt_minutes(59.6), "1h");
        assert_eq!(fmt_minutes(5.0), "5m");
    }

    #[test]
    fn session_icons_follow_the_agent_name() {
        assert_eq!(icon_for("main"), "agent-main");
        assert_eq!(icon_for("Explore"), "agent-explorer");
        assert_eq!(icon_for("tester-writer"), "agent-tester-writer");
        assert_eq!(icon_for("kk-advisor"), "agent-advisor");
        assert_eq!(icon_for("something-else"), "kind-tool");
    }

    #[test]
    fn session_more_agents_than_the_card_holds_scroll_and_the_screen_still_draws() {
        let mut d = crate::sample::build().session.detail;
        for i in 0..20 {
            d.agents.push(AgentRow {
                key: format!("a{i}"),
                name: format!("a{i}"),
                icon: "kind-tool".into(),
                tokens: 0,
                status: Status::Done,
                start: 0.5,
                end: 0.5,
            });
        }
        let mut st = State::new(Route::Session, Default::default(), ".".into());
        let mut h = testing::harness_state(
            egui::vec2(1440.0, 810.0),
            move |ui, st: &mut State| {
                record::restart();
                let content =
                    Rect::from_min_max(egui::pos2(234.0, 94.0), egui::pos2(1438.0, 808.0));
                show_outcome(ui, st, content, &Outcome::Found(Arc::new(d.clone())));
            },
            {
                st.route = Route::Session;
                st
            },
        );
        record::begin();
        h.run();
        let l = record::take();
        // a zero-token agent is shown as 0, a zero-length agent has a bar of at least 8 px
        let bars: Vec<_> = l
            .iter()
            .filter(|e| e.name.as_deref() == Some("timeline-bar"))
            .collect();
        assert!(bars.len() >= 5 && bars.iter().all(|b| b.w >= 8.0));
        assert!(record::texts(&l).contains(&"a0".to_string()));
    }

    /// Pictures of the controls and animations for the ticket's evidence. Writes nothing unless
    /// `KAK32_EVIDENCE` names a folder (outside the repo): a normal test run skips it.
    #[test]
    fn evidence_pictures_of_the_controls_and_animations() {
        let Some(dir) = std::env::var_os("KAK32_EVIDENCE").map(PathBuf::from) else {
            return;
        };
        std::fs::create_dir_all(&dir).unwrap();
        let save = |h: &mut egui_kittest::Harness<'_, crate::app::App>, name: &str| {
            if let Ok(img) = h.render() {
                img.save(dir.join(format!("{name}.png"))).unwrap();
            }
        };
        let click_text = |h: &mut egui_kittest::Harness<'_, crate::app::App>,
                          kind: &str,
                          text: &str,
                          min_x: f32,
                          max_y: f32| {
            let l = frame(h);
            let e = l
                .iter()
                .find(|e| {
                    e.kind == kind
                        && e.text.as_deref() == Some(text)
                        && e.x >= min_x
                        && e.y <= max_y
                })
                .unwrap_or_else(|| panic!("{kind} {text}"))
                .clone();
            testing::click(h, center(&e));
        };
        // Sessions: the three filter buttons, the sort, the 2000 rows
        let mut h = testing::app_harness(Route::Sessions);
        save(&mut h, "Sessions-00-start");
        click_text(&mut h, "button", "● Đang chạy", 0.0, 200.0);
        save(&mut h, "Sessions-01-chip-running");
        click_text(&mut h, "button", "● Lỗi", 0.0, 200.0);
        save(&mut h, "Sessions-02-chip-running-and-error");
        click_text(&mut h, "button", "● Đang chạy", 0.0, 200.0);
        save(&mut h, "Sessions-03-chip-error-only");
        click_text(&mut h, "button", "Tất cả", 0.0, 200.0);
        click_text(&mut h, "th", "Chi phí", 0.0, 400.0);
        save(&mut h, "Sessions-04-sort-cost-asc");
        click_text(&mut h, "th", "Chi phí", 0.0, 400.0);
        save(&mut h, "Sessions-05-sort-cost-desc");
        // the id link opens Session
        let mut h = testing::app_harness(Route::Sessions);
        click_text(&mut h, "text", "9c4e12", 0.0, 900.0);
        h.run();
        save(&mut h, "Sessions-06-id-link-opens-Session-9c4e12");
        // Session: the highlight, the back link, the stale id
        let mut h = testing::app_harness(Route::Session);
        save(&mut h, "Session-00-start-after-growth");
        click_text(&mut h, "text", "tester-writer", 900.0, 900.0);
        save(&mut h, "Session-01-agent-highlighted");
        click_text(&mut h, "text", "← Lịch sử phiên", 0.0, 130.0);
        save(&mut h, "Session-02-back-to-Sessions");
        let mut h = testing::app_harness(Route::Session);
        h.ctx.data_mut(|d| {
            d.insert_temp(Id::unique("kak32-selected-session"), "deadbe".to_string())
        });
        h.run();
        save(&mut h, "Session-03-stale-id-card");
        // the growth of the bars: right after the start and when it is over; reduced motion
        let mut h = testing::app_harness(Route::Overview);
        h.state_mut().state.go(Route::Session);
        h.step();
        save(&mut h, "Session-04-bars-at-start");
        for _ in 0..24 {
            h.step();
        }
        save(&mut h, "Session-05-bars-at-0.4s");
        for _ in 0..80 {
            h.step();
        }
        save(&mut h, "Session-06-bars-at-end");
        let mut h = testing::app_harness(Route::Overview);
        h.state_mut().state.settings.reduce_motion = true;
        h.state_mut().state.go(Route::Session);
        h.step();
        h.step();
        save(&mut h, "Session-07-reduced-motion-full-at-once");
        // the pulse of the running row's dot, at rest, at the peak and under reduced motion
        let mut h = testing::app_harness(Route::Sessions);
        save(&mut h, "Sessions-07-pulse-frame-a");
        for _ in 0..48 {
            h.step();
        }
        save(&mut h, "Sessions-08-pulse-frame-b");
        h.state_mut().state.settings.reduce_motion = true;
        h.step();
        save(&mut h, "Sessions-09-reduced-motion-dot-at-rest");
    }

    fn bar_widths(l: &[Element]) -> (Vec<f32>, Vec<f32>) {
        let get = |name: &str| {
            l.iter()
                .filter(|e| e.name.as_deref() == Some(name))
                .map(|e| e.w)
                .collect::<Vec<_>>()
        };
        (get("timeline-bar-drawn"), get("timeline-bar"))
    }

    #[test]
    fn session_the_bars_grow_from_the_left_with_a_delay_per_lane_and_are_full_after_it() {
        let mut h = testing::app_harness(Route::Overview);
        h.state_mut().state.go(Route::Session);
        h.step();
        let l = record::take();
        record::begin();
        let (drawn, full) = bar_widths(&l);
        assert_eq!((drawn.len(), full.len()), (5, 5));
        // at the start every bar is short, and the later lanes (a longer delay) are shorter
        assert!(
            drawn.iter().zip(&full).all(|(d, f)| d < &(f / 2.0)),
            "{drawn:?} of {full:?}"
        );
        for w in drawn.windows(2) {
            assert!(w[1] <= w[0] + 0.01, "lane delays: {drawn:?}");
        }
        // after 0.8 s plus the last delay of 0.24 s every bar is full
        for _ in 0..80 {
            h.step();
        }
        let l = record::take();
        record::begin();
        let (drawn, full) = bar_widths(&l);
        for (d, f) in drawn.iter().zip(&full) {
            assert!((d - f).abs() < 0.5, "{drawn:?} of {full:?}");
        }
        // halfway the first lane is on its way
        let mut h = testing::app_harness(Route::Overview);
        h.state_mut().state.go(Route::Session);
        for _ in 0..18 {
            h.step();
        }
        let l = record::take();
        let (drawn, full) = bar_widths(&l);
        assert!(drawn[0] > 0.5 * full[0] && drawn[4] < drawn[0], "{drawn:?}");
    }

    #[test]
    fn session_reduced_motion_draws_the_bars_full_at_once() {
        let mut h = testing::app_harness(Route::Overview);
        h.state_mut().state.settings.reduce_motion = true;
        h.state_mut().state.go(Route::Session);
        h.step();
        h.step();
        let l = record::take();
        let (drawn, full) = bar_widths(&l);
        assert_eq!(drawn.len(), 5);
        for (d, f) in drawn.iter().zip(&full) {
            assert!((d - f).abs() < 0.5, "{drawn:?} of {full:?}");
        }
    }

    #[test]
    fn session_a_click_on_an_agent_row_lights_that_agent_on_the_timeline_and_in_the_list() {
        let mut h = testing::app_harness(Route::Session);
        assert_eq!(highlighted(&h.ctx), None);
        let l = frame(&mut h);
        assert!(!l
            .iter()
            .any(|e| e.name.as_deref() == Some("lane-highlight")));
        let row = l
            .iter()
            .find(|e| e.kind == "text" && e.text.as_deref() == Some("tester-writer") && e.x > 900.0)
            .unwrap();
        testing::click(&mut h, center(row));
        assert_eq!(highlighted(&h.ctx).as_deref(), Some("tester-writer"));
        let l = frame(&mut h);
        // the lit lane is inside the timeline card, on the tester-writer lane (the third); the lit row is in the list card
        let lane = l
            .iter()
            .find(|e| e.name.as_deref() == Some("lane-highlight"))
            .expect("a lit lane");
        assert!(
            lane.x > 250.0 && lane.x + lane.w < 930.0,
            "inside the timeline card: {lane:?}"
        );
        let label = l
            .iter()
            .find(|e| e.kind == "text" && e.text.as_deref() == Some("tester-writer") && e.x < 400.0)
            .unwrap();
        assert!(
            lane.y <= label.y && label.y + label.h <= lane.y + lane.h,
            "on its own lane"
        );
        let lit_row = l
            .iter()
            .find(|e| e.name.as_deref() == Some("row-highlight"))
            .expect("a lit row");
        assert!(lit_row.x > 930.0, "inside the agent list card: {lit_row:?}");
        assert_eq!(
            l.iter()
                .filter(|e| e.name.as_deref() == Some("lane-highlight"))
                .count(),
            1
        );
        // another agent moves the highlight, the same agent again clears it
        let adv = l
            .iter()
            .find(|e| e.kind == "text" && e.text.as_deref() == Some("advisor") && e.x > 900.0)
            .unwrap();
        testing::click(&mut h, center(adv));
        assert_eq!(highlighted(&h.ctx).as_deref(), Some("advisor"));
        testing::click(&mut h, center(adv));
        assert_eq!(highlighted(&h.ctx), None);
        let l = frame(&mut h);
        assert!(!l
            .iter()
            .any(|e| e.name.as_deref() == Some("lane-highlight")));
    }

    #[test]
    fn session_opening_another_session_clears_the_lit_agent() {
        let mut h = testing::app_harness(Route::Session);
        set_highlight(&h.ctx, Some("explorer".into()));
        let mut st = std::mem::replace(
            &mut h.state_mut().state,
            State::new(Route::Session, Default::default(), ".".into()),
        );
        sessions::open_session(&h.ctx.clone(), &mut st, "9c4e12");
        h.state_mut().state = st;
        assert_eq!(highlighted(&h.ctx), None);
    }

    #[test]
    fn session_every_session_of_the_sample_opens_its_own_screen_and_adds_up() {
        let sample = crate::sample::build();
        for r in &sample.sessions.rows {
            let mut h = testing::app_harness(Route::Sessions);
            h.ctx
                .data_mut(|d| d.insert_temp(Id::unique("kak32-selected-session"), r.id.clone()));
            h.state_mut().state.go(Route::Session);
            let l = frame(&mut h);
            let t = record::texts(&l);
            assert!(t.contains(&format!("Phiên {}", r.id)), "{}: {t:?}", r.id);
            assert!(!t.contains(&"Không thể đọc log".to_string()), "{}", r.id);
            assert!(l.iter().any(|e| e.kind == "card"));
            let d = detail_from_row(r);
            assert_eq!(d.agents.iter().map(|a| a.tokens).sum::<u64>(), r.tokens);
            assert_eq!(d.agents.len(), r.agents.max(1));
        }
    }

    #[test]
    fn session_the_axis_of_a_session_resumed_for_days_stays_readable() {
        let t = axis_ticks(5.0 * 1440.0);
        assert!(t.len() <= 6, "{t:?}");
        assert_eq!(t.last().unwrap().1, "5d");
        assert_eq!(fmt_minutes(1440.0 + 120.0), "1d 2h");
        let t = axis_ticks(40.0 * 1440.0);
        assert!(t.len() <= 6, "{t:?}");
    }

    #[test]
    fn session_the_bars_grow_again_when_the_screen_is_opened_again() {
        let mut h = testing::app_harness(Route::Overview);
        h.state_mut().state.go(Route::Session);
        for _ in 0..90 {
            h.step();
        }
        let l = record::take();
        record::begin();
        let (drawn, full) = bar_widths(&l);
        assert!((drawn[0] - full[0]).abs() < 0.5, "grown: {drawn:?}");
        // away to another screen for a moment, then back: they start from nothing
        h.state_mut().state.go(Route::Overview);
        h.step();
        h.step();
        h.state_mut().state.go(Route::Session);
        h.step();
        let l = record::take();
        record::begin();
        let (drawn, full) = bar_widths(&l);
        assert!(
            drawn[0] < full[0] / 2.0,
            "grows again: {drawn:?} of {full:?}"
        );
    }

    #[test]
    fn session_a_long_agent_name_is_cut_inside_its_column() {
        let mut d = crate::sample::build().session.detail;
        d.agents[1].name = "a-very-long-agent-type-name-that-would-run-through-the-bars".into();
        d.agents[1].key = d.agents[1].name.clone();
        let mut h = testing::harness_state(
            egui::vec2(1440.0, 810.0),
            move |ui, st: &mut State| {
                record::restart();
                let content =
                    Rect::from_min_max(egui::pos2(234.0, 94.0), egui::pos2(1438.0, 808.0));
                show_outcome(ui, st, content, &Outcome::Found(Arc::new(d.clone())));
            },
            State::new(Route::Session, Default::default(), ".".into()),
        );
        record::begin();
        h.run();
        let l = record::take();
        // the recorded cell stays inside the 130 px label column of the timeline
        let cell = l
            .iter()
            .find(|e| {
                e.kind == "text"
                    && e.text
                        .as_deref()
                        .is_some_and(|t| t.starts_with("a-very-long"))
            })
            .unwrap();
        assert!(
            cell.x + cell.w <= 280.0 + 130.0 + 0.5 || cell.x > 900.0,
            "{cell:?}"
        );
    }
}
