//! The Session screen (board `Session`): one session traced. A back link, the id with its status,
//! four summary tiles, the agent timeline (one lane per agent, the bars grow from the left), the
//! agent list and the strip of events. `--sample` and real data go through the same code: both give
//! a `Detail`.

use super::sessions::{
    self, silent, style, wrapped, CostCell, Page, Status,
};
use crate::state::{Route, State};
use crate::theme::{self, Face, TextStyle};
use crate::widgets::glyph;
use crate::widgets::statecard::{self, Spec};
use crate::widgets::{
    button,
    card::Card,
    header, icon, meter,
    record::{self, Element},
    text,
};
use egui::{Context, Id, Rect, Sense, Ui};
use std::sync::Arc;

// type styles of this board that `theme` has no constant for
/// Mono 13 px text: the session id in the back link and the file name on the missing-log card.
const T_MONO13: TextStyle = style(Face::Mono500, 13.0, 20.0);
/// The back link to the Sessions screen and the slash after it: 13 px semibold.
const T_CRUMB: TextStyle = style(Face::Sans600, 13.0, 20.0);

/// `.fill{animation:nb-grow .8s cubic-bezier(.2,.8,.2,1) both}` with `animation-delay` 0, .06 s,
/// .12 s ... one step per lane.
pub const BAR_GROW_SECONDS: f32 = meter::GROW_SECONDS;
/// Seconds between the start of two neighbouring lane bars when they grow.
pub const BAR_DELAY_STEP: f32 = 0.06;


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
            .map(|_| crate::sample::sess2::detail(sample_scene(st)).id)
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
        Some(_) if id == crate::sample::sess2::detail(sample_scene(st)).id => {
            Outcome::Found(Arc::new(crate::sample::sess2::detail(sample_scene(st))))
        }
        Some(_) => match l.rows.iter().find(|r| r.id == id) {
            Some(r) => Outcome::Found(Arc::new(detail_from_row(r))),
            None => Outcome::Missing(id),
        },
        None => detail_real(&l, &id),
    }
}

/// The board state the sample shows on the Session or Agent page.
fn sample_scene(st: &State) -> super::sess2::Scene {
    use super::sess2::Scene;
    st.scene.filter(|s| s.route() == st.route).unwrap_or(if st.route == Route::Agent { Scene::Agent } else { Scene::SessionV2 })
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
    if !(st.route == Route::Agent && matches!(o, Outcome::Found(_))) {
        back_link(ui, st, &p, &id_text);
    }
    let title = format!("Phiên {id_text}");
    let tr = if st.route == Route::Agent && matches!(o, Outcome::Found(_)) {
        egui::Rect::NOTHING
    } else {
        header::draw(ui, egui::pos2(p.x0, p.cy + 57.0), title.trim(), None)
    };
    match o {
        Outcome::Found(d) => {
            if st.route == Route::Agent {
                super::sess2::agent_page(ui, st, &p, d)
            } else {
                super::sess2::session_page(ui, st, &p, tr, d)
            }
        }
        Outcome::Missing(id) => missing(ui, &p, id),
        Outcome::Empty => empty(ui, &p),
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
            let word_inf = all.split(|c: char| !c.is_alphanumeric() && c != '-').any(|w| w == "inf" || w == "-inf");
            assert!(!all.contains("$-0.00") && !all.contains("NaN") && !word_inf, "{all}");
            assert!(list.iter().any(|e| e.kind == "card"), "{}", r.id);
        }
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
}

/// Draws the Agent screen: the page of the selected agent, or the message the Session screen gives.
pub fn show_agent(ui: &mut Ui, st: &mut State, content: Rect) {
    let o = detail(ui.ctx(), st);
    show_outcome(ui, st, content, &o);
}
