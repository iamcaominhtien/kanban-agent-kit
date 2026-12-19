//! The Session page v2 and the Agent page (boards SessionV2, SessionV2Token, Agent, AgentIdle,
//! SessionNone and the five log boards). One `View` (a session read in full, or the sample's) feeds
//! both pages; the page's own state (query, range, toggles, opened row) lives in `PageUi`, kept in
//! the egui context per session, so a frame only reads and draws.

pub mod agent;
pub mod kit;
pub mod load;
pub mod logcard;
pub mod timeline;
pub mod tools;

use crate::screens::sessions::{self, Page};
use crate::state::{Route, State};
use egui::{Context, Id};
use kit_usage::session_log::{Level, SessionLog};
use kit_usage::session_view::{self, Filter, Query};
use std::sync::Arc;

/// The ten board states the page can start in (`--screen NAME`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scene {
    /// The Session page in Time mode with a selected range and the hover card.
    SessionV2,
    /// The same page in Token mode.
    SessionV2Token,
    /// The page of a finished agent.
    Agent,
    /// The page of an agent that still runs.
    AgentIdle,
    /// A session that has no subagents.
    SessionNone,
    /// The log filtered by `agent:` and `level:`.
    LogFiltered,
    /// The log with one row opened.
    LogExpanded,
    /// The log with a query that matches nothing.
    LogEmpty,
    /// The log with debug records shown.
    LogDebug,
    /// The log while the transcript is still being read.
    LogLoading,
}

impl Scene {
    /// Every scene, in the order of the boards.
    pub const ALL: [Scene; 10] = [
        Scene::SessionV2,
        Scene::SessionV2Token,
        Scene::Agent,
        Scene::AgentIdle,
        Scene::SessionNone,
        Scene::LogFiltered,
        Scene::LogExpanded,
        Scene::LogEmpty,
        Scene::LogDebug,
        Scene::LogLoading,
    ];

    /// The board name, which `--screen` takes.
    pub fn name(self) -> &'static str {
        match self {
            Scene::SessionV2 => "SessionV2",
            Scene::SessionV2Token => "SessionV2Token",
            Scene::Agent => "Agent",
            Scene::AgentIdle => "AgentIdle",
            Scene::SessionNone => "SessionNone",
            Scene::LogFiltered => "LogFiltered",
            Scene::LogExpanded => "LogExpanded",
            Scene::LogEmpty => "LogEmpty",
            Scene::LogDebug => "LogDebug",
            Scene::LogLoading => "LogLoading",
        }
    }

    /// The scene with this board name, or None.
    pub fn from_name(n: &str) -> Option<Scene> {
        Scene::ALL.into_iter().find(|s| s.name() == n)
    }

    /// The screen that draws the scene.
    pub fn route(self) -> Route {
        match self {
            Scene::Agent | Scene::AgentIdle => Route::Agent,
            _ => Route::Session,
        }
    }
}

/// The numbers a board shows that its few sample rows cannot add up to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fixed {
    /// How many events match (the number before the slash).
    pub result: usize,
    /// How many events there are with the debug switch as it is (the number after the slash).
    pub total: usize,
    /// Events per level in the result: error, warning, info, debug.
    pub levels: [usize; 4],
    /// Debug records of the session or the agent (the number on the hidden chip).
    pub debug_all: usize,
    /// For the virtual-scroll caption: the first and last row drawn.
    pub rows: Option<(usize, usize)>,
}

/// What the header of the page shows besides the id.
#[derive(Clone, Debug, Default)]
pub struct Head {
    /// The short session id (six characters).
    pub id: String,
    /// The project name.
    pub project: String,
    /// The status label and its tone.
    pub status: Option<sessions::Status>,
    /// The tokens pill, as written.
    pub tokens: String,
    /// The cost pill, as written.
    pub cost: String,
    /// The agents pill, as written.
    pub agents: String,
    /// The lines pill, as written (None when not recorded).
    pub lines: Option<String>,
}

/// A session ready to draw.
#[derive(Clone)]
pub struct View {
    /// The session read in full.
    pub log: Arc<SessionLog>,
    /// The header.
    pub head: Head,
    /// The sample's fixed numbers, if this is a board state.
    pub fixed: Option<Fixed>,
    /// While the transcript is read: files done and in all.
    pub loading: Option<(usize, usize)>,
    /// The caption lines the board prints under a card, by scene.
    pub sample: bool,
    /// The moment "now" for a running agent, in ms (the sample fixes it).
    pub now_ms: i64,
    /// Where the pointer is over a lane in the board's picture: (lane, x, y).
    pub fake_hover: Option<(usize, f32, f32)>,
    /// Costs the sample fixes per agent (the board's figures), by agent index.
    pub costs: Vec<Option<f64>>,
    /// Tool calls and errors the sample fixes per agent (the board's figures), by agent index.
    pub calls: Vec<Option<(u64, u64)>>,
}

impl View {
    /// The tool calls and failed ones of agent `i`: the sample's figure, else the counted ones.
    pub fn calls(&self, i: usize) -> (u64, u64) {
        match self.calls.get(i) {
            Some(Some(c)) => *c,
            _ => self.log.agents.get(i).map_or((0, 0), |a| {
                (a.tool_calls(), a.tools.values().map(|t| t.1).sum())
            }),
        }
    }

    /// The estimated cost of agent `i`: the sample's figure, else the price table's.
    pub fn cost(&self, i: usize) -> Option<f64> {
        match self.costs.get(i) {
            Some(Some(c)) => Some(*c),
            _ => self.log.agents.get(i).and_then(|a| a.cost()),
        }
    }
}

/// The state a page keeps between frames.
#[derive(Clone, Debug)]
pub struct PageUi {
    /// The text of the query box.
    pub text: String,
    /// The last query that parsed.
    pub query: Query,
    /// Why the text does not parse, if it does not.
    pub error: Option<String>,
    /// The selected range of the timeline, in ms.
    pub range: Option<(i64, i64)>,
    /// Whether debug records are listed.
    pub show_debug: bool,
    /// The row that is opened (an index into the log's events).
    pub open: Option<usize>,
    /// Scroll of the opened row's text box, in lines.
    pub open_scroll: f32,
    /// Token mode of the timeline.
    pub token: bool,
    /// The timeline covers the whole session, not only the subagents.
    pub whole: bool,
    /// Scroll of the log in px.
    pub scroll: f32,
    /// Scroll of the timeline lanes in px.
    pub lane_scroll: f32,
    /// A drag on the timeline: (start, current) as places of the axis.
    pub drag: Option<(f32, f32)>,
    /// Still as the board shows it: the fixed numbers apply.
    pub pristine: bool,
    /// Rows the table laid out last frame (the caption of the debug list says so).
    pub drawn: usize,
    /// The query box has the keyboard.
    pub focused: bool,
    /// A dropdown (`agent`, `kind`, `tool`) is open.
    pub menu: Option<u8>,
    /// A fake hover of the sample scene is still wanted.
    pub fake_hover: bool,
}

impl Default for PageUi {
    fn default() -> Self {
        Self {
            text: String::new(),
            query: Query::default(),
            error: None,
            range: None,
            show_debug: false,
            open: None,
            open_scroll: 0.0,
            token: false,
            whole: false,
            scroll: 0.0,
            lane_scroll: 0.0,
            drag: None,
            pristine: true,
            drawn: 0,
            focused: false,
            menu: None,
            fake_hover: false,
        }
    }
}

impl PageUi {
    /// The filter the log is drawn with, for an agent lock.
    pub fn filter(&self, lock: Option<usize>) -> Filter {
        Filter {
            query: self.query.clone(),
            range: self.range,
            show_debug: self.show_debug,
            lock_agent: lock,
        }
    }

    /// Sets the query from text: a text that parses replaces the query, else the error is shown.
    pub fn set_text(&mut self, t: &str) {
        self.text = t.to_string();
        self.pristine = false;
        match session_view::parse(t) {
            Ok(q) => {
                self.query = q;
                self.error = None;
            }
            Err(e) => self.error = Some(e.message),
        }
        self.scroll = 0.0;
        self.open = None;
    }

    /// Replaces the query by `q` and rewrites the text to match it.
    pub fn set_query(&mut self, q: Query) {
        self.text = q.to_text();
        self.query = q;
        self.error = None;
        self.pristine = false;
        self.scroll = 0.0;
        self.open = None;
    }

    /// Whether the log has the page: any query term, debug shown, a row opened.
    pub fn log_focus(&self, loading: bool) -> bool {
        loading
            || !self.query.terms.is_empty()
            || !self.query.words.is_empty()
            || self.show_debug
            || self.open.is_some()
    }
}

/// The key of a page's state.
fn ui_id(agent: Option<usize>, session: &str) -> Id {
    Id::unique(("sess2-ui", session, agent))
}

/// Reads the page's state (a fresh one on the first frame, started as the scene wants).
pub fn page_ui(
    ctx: &Context,
    session: &str,
    agent: Option<usize>,
    scene: Option<Scene>,
    log: &SessionLog,
) -> PageUi {
    let id = ui_id(agent, session);
    if let Some(p) = ctx.data(|d| d.get_temp::<PageUi>(id)) {
        return p;
    }
    let mut p = PageUi::default();
    if let Some(s) = scene {
        crate::sample::sess2::start(&mut p, s, log);
    }
    ctx.data_mut(|d| d.insert_temp(id, p.clone()));
    p
}

/// Keeps the page's state for the next frame.
pub fn save_ui(ctx: &Context, session: &str, agent: Option<usize>, p: &PageUi) {
    ctx.data_mut(|d| d.insert_temp(ui_id(agent, session), p.clone()));
}

/// Forgets every page state (the sample is drawn again from its board).
pub fn reset(ctx: &Context) {
    ctx.data_mut(|d| d.remove_by_type::<PageUi>());
}

/// Forgets the agent picked on the Agent page (another session has other agents).
pub fn forget_agent(ctx: &Context) {
    ctx.data_mut(|d| d.remove::<usize>(Id::unique("sess2-agent")));
}

/// The agent the Agent page shows: an index into the log's agents.
pub fn selected_agent(ctx: &Context) -> Option<usize> {
    ctx.data(|d| d.get_temp::<usize>(Id::unique("sess2-agent")))
}

/// Opens the Agent page for agent `i` of the session.
pub fn open_agent(ctx: &Context, st: &mut State, i: usize) {
    ctx.data_mut(|d| d.insert_temp(Id::unique("sess2-agent"), i));
    st.go(Route::Agent);
}

/// The counts a log card prints: (result, total, per level, debug hidden).
pub struct Counts {
    /// Events that match the filter.
    pub result: usize,
    /// Events listed with no query.
    pub total: usize,
    /// Matches per level.
    pub levels: [usize; 4],
    /// Debug records of the session (or agent), shown or not.
    pub debug_all: usize,
}

/// The counts for a filter, or the board's fixed numbers while the page is as drawn.
pub fn counts(view: &View, ui: &PageUi, hits: &[usize], lock: Option<usize>) -> Counts {
    if let (Some(f), true) = (&view.fixed, ui.pristine) {
        return Counts {
            result: f.result,
            total: f.total,
            levels: f.levels,
            debug_all: f.debug_all,
        };
    }
    let (shown, all) = session_view::totals(&view.log, lock);
    let debug_all = all - shown;
    Counts {
        result: hits.len(),
        total: if ui.show_debug { all } else { shown },
        levels: session_view::level_counts(&view.log, hits),
        debug_all,
    }
}

/// The row of the page: its geometry from the content area.
pub fn page(content: egui::Rect) -> Page {
    Page::new(content)
}

/// A level name for the chips, in the order error, warning, info, debug.
pub fn level_label(l: Level) -> &'static str {
    l.name()
}

/// The filter result of a page, worked out once per change of the filter, not per frame.
pub fn hits(ctx: &Context, view: &View, ui: &PageUi, lock: Option<usize>) -> Arc<Vec<usize>> {
    let key = Id::unique(("sess2-hits", Arc::as_ptr(&view.log) as usize, lock));
    let want = (ui.filter(lock), view.log.events.len());
    if let Some((w, h)) = ctx.data(|d| d.get_temp::<((Filter, usize), Arc<Vec<usize>>)>(key)) {
        if w == want {
            return h;
        }
    }
    let h = Arc::new(session_view::apply(&view.log, &want.0));
    ctx.data_mut(|d| d.insert_temp(key, (want, h.clone())));
    h
}

// ---------------------------------------------------------------- the pages

use crate::screens::session::Detail;
use crate::screens::sessions::{fmt_tokens, fmt_usd, CostCell, Status};
use crate::theme;
use egui::{Rect, Ui};

/// The agents pill, as written: `8 agents · 1 chạy`.
fn agents_text(log: &SessionLog, d: &Detail) -> String {
    // the lanes of the page are the log's agents; the list's count stands in until the log is read
    let n = if log.agents.is_empty() {
        d.agents.len().max(1)
    } else {
        log.agents.len()
    };
    let running = log
        .agents
        .iter()
        .skip(1)
        .filter(|a| a.state == kit_usage::session_log::AgentState::Running)
        .count();
    let word = if n == 1 { "agent" } else { "agents" };
    if running > 0 && n > 1 {
        format!("{n} {word} · {running} chạy")
    } else {
        format!("{n} {word}")
    }
}

/// The header pills of a session from its Detail and its log.
pub fn head_of(d: &Detail, log: &SessionLog) -> Head {
    let cost = match &d.cost {
        Some(CostCell::Usd(u)) => fmt_usd(*u),
        Some(CostCell::Estimate(u)) => format!("~{}", fmt_usd(*u)),
        Some(CostCell::Pending) => d
            .estimate
            .map(|e| format!("~{}", fmt_usd(e)))
            .unwrap_or_else(|| "đang tính".into()),
        Some(c) => c.label(),
        None => "not recorded".into(),
    };
    Head {
        id: sessions::short_id(&d.id),
        project: d.project.clone(),
        status: d.status,
        tokens: format!("{} tokens", fmt_tokens(d.tokens)),
        cost,
        agents: agents_text(log, d),
        lines: d
            .lines
            .map(|(a, r)| format!("+{} −{}", kit::num(a), kit::num(r))),
    }
}

/// The path of a session's main transcript, from the index of this run.
fn main_path(l: &sessions::Loaded, st: &State, id: &str) -> Option<std::path::PathBuf> {
    let idx = l.index.as_ref()?;
    let key = idx
        .files
        .iter()
        .find(|(_, e)| !e.agg.is_subagent && e.agg.session_id == id)
        .map(|(k, _)| k.clone())?;
    let root = st.data.projects.clone().or_else(|| {
        st.home
            .clone()
            .or_else(kit_core::paths::home_dir)
            .map(|h| st.default_projects_dir(&h))
    })?;
    Some(root.join(key))
}

/// The view of the session in `d`: the sample's scene, or the transcript read off the UI thread.
pub fn view_for(ctx: &Context, st: &State, d: &Detail) -> Option<View> {
    if st.is_sample() {
        // an agent picked on the Session page is one of that page's lanes; with none picked the Agent page shows its board
        let picked = st.route == Route::Agent && selected_agent(ctx).is_some();
        let scene = st.scene.filter(|s| s.route() == st.route).unwrap_or(
            if st.route == Route::Agent && !picked {
                Scene::Agent
            } else {
                Scene::SessionV2
            },
        );
        return Some(crate::sample::sess2::view(scene, d));
    }
    let l = sessions::loaded(ctx, st);
    let path = main_path(&l, st, &d.id)?;
    // a test holds the read through the context (one app), a run by hand through the environment
    let delay = ctx
        .data(|d| d.get_temp::<u64>(Id::unique("sess2-test-delay")))
        .or_else(|| {
            std::env::var("KANBAN_KIT_APP_TEST_LOAD_DELAY_MS")
                .ok()
                .and_then(|v| v.parse().ok())
        })
        .unwrap_or(0);
    Some(match load::request(ctx, &path, delay) {
        load::Slot::Ready(log) => View {
            head: head_of(d, &log),
            log,
            fixed: None,
            loading: None,
            sample: false,
            now_ms: chrono::Utc::now().timestamp_millis(),
            fake_hover: None,
            costs: Vec::new(),
            calls: Vec::new(),
        },
        load::Slot::Loading(p) => {
            // one empty log for all the frames of the loading state (the filter cache is keyed by it)
            let key = Id::unique("sess2-empty-log");
            let log = ctx.data_mut(|d| {
                d.get_temp_mut_or_insert_with(key, || Arc::new(SessionLog::default()))
                    .clone()
            });
            View {
                head: head_of(d, &log),
                log,
                fixed: None,
                loading: Some((p.done, p.total)),
                sample: false,
                now_ms: 0,
                fake_hover: None,
                costs: Vec::new(),
                calls: Vec::new(),
            }
        }
    })
}

/// A pill of the header: 32 px, 14 px text.
fn pill32(ui: &Ui, right: f32, y: f32, label: &str, fill: egui::Color32) -> f32 {
    let w = kit::tw(ui, label, &kit::S14_16_600) + 30.0;
    let rect = kit::r(right - w, y, w, 32.0);
    kit::pill_text(
        ui,
        rect,
        fill,
        theme::BORDER_THIN,
        &kit::S14_16_600,
        label,
        theme::INK,
        0.0,
    );
    rect.min.x
}

/// Draws a found session: header pills, timeline, tools card and log.
pub fn session_page(ui: &mut Ui, st: &mut State, p: &Page, title: Rect, d: &Detail) {
    let Some(view) = view_for(ui.ctx(), st, d) else {
        return;
    };
    let status = view.head.status.unwrap_or(Status::Done);
    let sp = crate::widgets::tag::Tag::new(status.label(), status.soft())
        .dot(status.dot())
        .pulse(status == Status::Running)
        .size(30.0, 12.0, theme::T_PILL);
    let sr = sp.draw(ui, egui::pos2(title.max.x + 12.0, title.min.y + 4.0));
    let proj: String = view.head.project.chars().take(40).collect();
    crate::widgets::tag::Tag::new(&format!("⑂ {proj}"), theme::BG_MUTED)
        .size(30.0, 12.0, theme::T_PILL)
        .draw(ui, egui::pos2(sr.max.x + 12.0, title.min.y + 4.0));
    let mut right = p.x0 + p.w;
    let mut items: Vec<(String, egui::Color32)> = vec![
        (view.head.tokens.clone(), theme::BUTTER),
        (view.head.cost.clone(), theme::BG_SURFACE),
        (view.head.agents.clone(), theme::LAVENDER_SOFT),
    ];
    match &view.head.lines {
        Some(l) => items.push((l.clone(), theme::BG_SURFACE)),
        // this Claude Code version did not record the line counts: say so, not nothing
        None if !view.sample => {
            let text = if view.head.status == Some(Status::Running) {
                "lines: đang tính"
            } else {
                "lines: not recorded"
            };
            items.push((text.to_string(), theme::BG_MUTED));
        }
        None => {}
    }
    for (label, fill) in items.iter().rev() {
        right = pill32(ui, right, title.min.y + 3.0, label, *fill) - 12.0;
    }
    let ctx = ui.ctx().clone();
    let mut pu = page_ui(
        &ctx,
        &d.id,
        None,
        st.scene.filter(|_| view.sample),
        &view.log,
    );
    if view.sample && pu.fake_hover && ui.input(|i| i.pointer.hover_pos()).is_some() {
        pu.fake_hover = false;
    }
    let loading = view.loading.is_some();
    let focus = pu.log_focus(loading);
    let hl = hits(&ctx, &view, &pu, None);
    let c = counts(&view, &pu, &hl, None);
    let no_subs = view.log.agents.len() <= 1 && !loading;
    let mut cap = logcard::caption(&view, &pu, &hl, &c, None, no_subs);
    if !focus && !no_subs && !pu.token {
        cap = None;
    }
    let mut open = None;
    let mut pick = None;
    if focus {
        let strip = kit::r(p.x0, p.cy + 57.0, p.w, 74.0);
        timeline::draw_strip(ui, strip, &view, &mut pu);
        let log_y = strip.max.y + 12.0;
        let lc = kit::r(p.x0, log_y, p.w, p.bottom - log_y);
        logcard::draw(
            ui,
            lc,
            &view,
            &mut pu,
            &logcard::Cfg {
                lock: None,
                caption: cap,
                scope: "session",
            },
        );
    } else {
        let top = p.cy + 107.0;
        let w1 = (p.w - 16.0) * 668.0 / 1140.0;
        let tl = kit::r(p.x0, top, w1, 276.0);
        let tc = kit::r(p.x0 + w1 + 16.0, top, p.w - w1 - 16.0, 276.0);
        let out = timeline::draw(ui, tl, &view, &mut pu);
        open = out.open;
        pick = tools::draw(ui, tc, &view);
        if pu.token {
            let ch = timeline::chart(&view, &pu, tl.width() - 272.0);
            let end = if ch.token_max >= 1_000_000 {
                format!("{:.1}M", ch.token_max as f64 / 1e6)
            } else {
                timeline::tick_label(ch.token_max, ch.token_max)
            };
            let note = format!("Thang chỉ subagent 0–{end} · main ngoài thang · bar không hẹp hơn 12px, số thật kề bên · không break mark");
            kit::put(
                ui,
                tl.min.x + 22.0,
                tl.max.y - 26.0,
                &note,
                &kit::style_note(),
                theme::INK,
            );
        }
        let ly = top + 276.0 + 12.0;
        let lc = kit::r(p.x0, ly, p.w, p.bottom - ly);
        logcard::draw(
            ui,
            lc,
            &view,
            &mut pu,
            &logcard::Cfg {
                lock: None,
                caption: cap,
                scope: "session",
            },
        );
    }
    if let Some(pk) = pick {
        let q = match pk {
            tools::Pick::Term(k, v) => pu.query.with_term(k, &v),
            tools::Pick::Word(w) => {
                let mut q = pu.query.clone();
                if !q.words.contains(&w) {
                    q.words.push(w);
                }
                q
            }
        };
        pu.set_query(q);
    }
    save_ui(&ctx, &d.id, None, &pu);
    if let Some(i) = open {
        open_agent(&ctx, st, i);
    }
}

/// Draws the Agent page of the selected agent.
pub fn agent_page(ui: &mut Ui, st: &mut State, p: &Page, d: &Detail) {
    let Some(view) = view_for(ui.ctx(), st, d) else {
        return;
    };
    let ctx = ui.ctx().clone();
    let ai = selected_agent(&ctx)
        .filter(|i| *i < view.log.agents.len())
        .or_else(|| {
            let sample_pick = if view.sample {
                crate::sample::sess2::agent_of(st.scene)
            } else {
                None
            };
            sample_pick.filter(|i| *i < view.log.agents.len())
        })
        .unwrap_or(usize::from(view.log.agents.len() > 1));
    if view.log.agents.is_empty() {
        return;
    }
    let mut pu = page_ui(
        &ctx,
        &d.id,
        Some(ai),
        st.scene.filter(|_| view.sample),
        &view.log,
    );
    agent::draw(ui, st, p, &view, ai, &mut pu);
    save_ui(&ctx, &d.id, Some(ai), &pu);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_another_session_forgets_the_agent_picked_in_the_last_one() {
        let h = crate::testing::app_harness(Route::Sessions);
        h.ctx
            .data_mut(|d| d.insert_temp(Id::unique("sess2-agent"), 3usize));
        assert_eq!(selected_agent(&h.ctx), Some(3));
        let mut st = h.state().state.clone();
        crate::screens::sessions::open_session(&h.ctx, &mut st, "another");
        assert_eq!(selected_agent(&h.ctx), None);
    }
}
