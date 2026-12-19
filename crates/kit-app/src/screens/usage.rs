//! The usage and cost screen (board `Usage`): tokens per day by model, the cache ring, and the
//! tables by model and by agent with the effort bars. The sample and the real data fill the same
//! `sample::usage::Data`, so there is one drawing path. Geometry is the board's
//! (`design/spec/Usage.md`): the page starts at the content origin + 24 px, a 12-column grid with
//! 16 px gaps, rows of 1.25fr and 1fr.

pub mod data;

use crate::sample::usage::{Data, Day, Family, Row};
use crate::state::{Route, State};
use crate::theme::{self, Face, TextStyle};
use crate::widgets::statecard::{self, Kind, Spec};
use crate::widgets::{
    card::Card,
    chips, header, motion, paint_box, projectfilter,
    record::{self, Element},
    row, table, text, tooltip,
};
use egui::{epaint::StrokeKind, Align2, Color32, CornerRadius, Id, Pos2, Rect, Sense, Ui, Vec2};
use std::sync::Arc;

pub use data::{
    default_index_path, epoch_of, from_index, from_index_for, iso_of, load, narrow_to_project,
    now_iso, open_index, project_list, weekday_label, Loader, Source, PANIC_ON, RUNNING_WINDOW_S,
};

/// `nb-up .7s cubic-bezier(.2,.8,.2,1)` with `animation-delay` 0.05 s more for each bar.
pub const BAR_UP_SECONDS: f32 = 0.7;
/// Delay between two chart bars, in seconds.
pub const BAR_DELAY_STEP: f32 = 0.05;
/// `nb-ringdraw 1s cubic-bezier(.2,.8,.2,1) 1.1s`
pub const RING_DRAW_SECONDS: f32 = 1.0;
/// Seconds after the load before the usage ring starts to draw.
pub const RING_DRAW_DELAY: f32 = 1.1;
/// `nb-grow .8s cubic-bezier(.2,.8,.2,1)` (the meters)
pub const METER_GROW_SECONDS: f32 = crate::widgets::meter::GROW_SECONDS;

/// The views of the group-by switch that stay on this screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// Tokens by agent, in a table.
    Agent,
    /// Tokens by model, in a table.
    Model,
    /// Tokens by day, in the chart.
    Day,
}

impl View {
    /// Index of this view's label in `GROUP_LABELS`.
    fn cell(self) -> usize {
        match self {
            View::Agent => 0,
            View::Model => 1,
            View::Day => 2,
        }
    }
}

/// Labels of the group-by switch; each sets the view. Project and Session are not here: the
/// project filter narrows the page to one project, and Sessions has its own screen.
pub const GROUP_LABELS: [&str; 3] = ["Agent", "Model", "Day"];

/// How long real data is used before the transcripts are read again.
pub const REFRESH_SECONDS: f64 = 60.0;

/// Gap between the cards of the page grid, in px.
const GAP: f32 = 16.0;
/// Space between the page edge and the cards, in px.
const PAD: f32 = 24.0;

/// Monospace 14 px style for the names in the tables.
const MONO14: TextStyle = TextStyle {
    face: Face::Mono500,
    size: 14.0,
    line: 20.0,
    spacing_em: 0.0,
    upper: false,
};
/// Names with letters the monospace font lacks (Vietnamese) are set in the sans face.
fn name_style(s: &str) -> TextStyle {
    if s.is_ascii() {
        MONO14
    } else {
        TextStyle {
            face: Face::Sans500,
            ..MONO14
        }
    }
}

/// Monospace 13 px style, 24 px line, for the peak value over the chart.
const MONO13_24: TextStyle = TextStyle {
    face: Face::Mono500,
    size: 13.0,
    line: 24.0,
    spacing_em: 0.0,
    upper: false,
};
/// Bold 15 px body style, for the effort percentages.
const BODY_B: TextStyle = TextStyle {
    face: Face::Sans700,
    size: 15.0,
    line: 24.0,
    spacing_em: 0.0,
    upper: false,
};
/// 13 px style of the chart legend.
const LEGEND: TextStyle = TextStyle {
    face: Face::Sans500,
    size: 13.0,
    line: 18.0,
    spacing_em: 0.0,
    upper: false,
};
/// Display 35 px style of the percentage in the cache ring.
const RING_TEXT: TextStyle = TextStyle {
    face: Face::Display700,
    size: 35.0,
    line: 40.0,
    spacing_em: 0.0,
    upper: false,
};

// ---------------------------------------------------------------------------------- formatting

/// Tokens as text: `1.2B`, `1.2M`, `27.9k`, or the plain number under 1000.
pub fn fmt_tokens(n: u64) -> String {
    if n >= 999_950_000 {
        format!("{:.1}B", n as f64 / 1_000_000_000.0)
    } else if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 999_950 {
        // 999,950 rounds to 1000.0k: it is 1.0M
        "1.0M".to_string()
    } else if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

/// A USD amount with two decimals, like `$38.40`.
pub fn fmt_usd(x: f64) -> String {
    format!("${x:.2}")
}

/// An optional cost as text: a USD amount, or `not priced` when there is none.
fn fmt_cost(c: Option<f64>) -> String {
    c.map(fmt_usd)
        .unwrap_or_else(|| kit_usage::NOT_PRICED.to_string())
}

/// A share with one decimal; a whole 100 is written 100% so it fits its box.
fn fmt_share(pct: f64) -> String {
    if pct >= 99.95 {
        "100%".to_string()
    } else {
        format!("{pct:.1}%")
    }
}

/// Share of `tokens` in `total`, in per cent; 0 when the total is 0.
fn share(tokens: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        tokens as f64 * 100.0 / total as f64
    }
}

/// The line under the page title: the total, and what it leaves out.
pub fn subtitle(d: &Data) -> String {
    let mut s = format!(
        "{} tokens · {}",
        fmt_tokens(d.total_tokens),
        fmt_cost(d.total_cost)
    );
    if d.unpriced_sessions > 0 {
        s += &format!(
            " · {} phiên not priced, chưa tính vào tổng",
            d.unpriced_sessions
        );
    }
    if !d.running.is_empty() {
        s += &format!(" (chưa gồm phiên đang chạy {})", d.running.join(", "));
    }
    s
}

/// The colour of a model family in the chart and its legend.
fn family_color(f: Family) -> Color32 {
    match f {
        Family::Opus => theme::LAVENDER,
        Family::Sonnet => theme::MINT,
        Family::Haiku => theme::BLUSH,
        Family::Other => theme::CORAL,
    }
}

// ------------------------------------------------------------------------------ view and clock

/// The egui memory id under which the group-by view is kept.
fn view_id() -> Id {
    Id::unique("usage-view")
}

/// The group-by view the usage screen shows; Day when none is set.
pub fn view(ctx: &egui::Context) -> View {
    ctx.data(|d| d.get_temp::<View>(view_id()))
        .unwrap_or(View::Day)
}

/// Sets the group-by view the usage screen shows.
pub fn set_view(ctx: &egui::Context, v: View) {
    ctx.data_mut(|d| d.insert_temp(view_id(), v));
}

/// Seconds since the screen first drew (the animations of the board start when it loads).
fn since_load(ui: &Ui) -> f32 {
    let now = ui.input(|i| i.time);
    let t0: f64 = ui
        .ctx()
        .data_mut(|d| *d.get_temp_mut_or_insert_with(Id::unique("usage-t0"), || now));
    (now - t0) as f32
}

/// 0..1 of an animation of `seconds` that starts `delay` seconds after the load, `t` seconds in:
/// 0 before it starts, the board's easing while it runs, 1 after.
pub fn anim(t: f32, delay: f32, seconds: f32) -> f32 {
    motion::bezier_out(((t - delay) / seconds).clamp(0.0, 1.0))
}

/// The same for this frame; 1 when motion is reduced.
fn progress(ui: &Ui, delay: f32, seconds: f32) -> f32 {
    if motion::reduced(ui.ctx()) {
        return 1.0;
    }
    let t = since_load(ui);
    if t < delay + seconds {
        ui.ctx().request_repaint();
    }
    anim(t, delay, seconds)
}

// --------------------------------------------------------------------------------- data source

/// The identity of the real data read: projects folder, index file and no-index flag.
type DataKey = (Option<std::path::PathBuf>, Option<std::path::PathBuf>, bool);

/// The slot where a refresh running on another thread leaves its result.
type Refresh = Arc<std::sync::Mutex<Option<Option<Data>>>>;

/// What the screen keeps between frames for real data: the last numbers, the loader that holds
/// the index in memory, and the result of a refresh that runs on another thread.
#[derive(Clone)]
struct Live {
    /// The DataKey the numbers were read with; a change of the flags reads again.
    key: DataKey,
    /// The last numbers shown.
    data: Arc<Data>,
    /// Frame time, in seconds, of the last read or refresh.
    at: f64,
    /// The sandbox filter the numbers were folded with.
    sandbox: bool,
    /// The project the numbers were narrowed to; None for every project.
    project: Option<String>,
    /// The loader that holds the index in memory.
    loader: Arc<std::sync::Mutex<Loader>>,
    /// The result of a refresh on another thread, until the next frame takes it.
    pending: Refresh,
    /// True while a refresh runs on another thread.
    busy: Arc<std::sync::atomic::AtomicBool>,
}

/// The data of this frame: the sample under `--sample`, else the real transcripts. They are read
/// once (the first frame waits for them), then again every `REFRESH_SECONDS` on another thread,
/// refreshing the index in memory (only new bytes are read), and the next frame shows the result.
/// A failing refresh keeps the numbers on screen and is tried again a minute later; the sandbox
/// filter changes the numbers from the index already read.
fn data_for(ui: &Ui, st: &State) -> Arc<Data> {
    use std::sync::atomic::Ordering;
    if let Some(s) = &st.data.sample {
        return Arc::new(match &st.filters.project {
            Some(p) => s.usage.for_project(p),
            None => s.usage.clone(),
        });
    }
    let key: DataKey = (
        st.data.projects.clone(),
        st.data.index.clone(),
        st.data.no_index,
    );
    let sandbox = st.filters.show_sandbox;
    let project = st.filters.project.clone();
    let id = Id::unique("usage-data");
    let now = ui.input(|i| i.time);
    let ctx = ui.ctx().clone();
    let mut live = match ctx
        .data(|m| m.get_temp::<Live>(id))
        .filter(|l| l.key == key)
    {
        Some(l) => l,
        None => {
            let mut loader = Loader::new(Source {
                projects: st.data.projects.clone(),
                index: st.data.index.clone(),
                no_index: st.data.no_index,
                include_sandbox: sandbox,
            });
            let data = Arc::new(loader.load());
            Live {
                key,
                data,
                at: now,
                sandbox,
                project: None,
                loader: Arc::new(std::sync::Mutex::new(loader)),
                pending: Default::default(),
                busy: Default::default(),
            }
        }
    };
    // a finished refresh first: its numbers use the filter of the moment the read began, and the
    // filter below then folds the refreshed index again
    let done = live.pending.lock().ok().and_then(|mut p| p.take());
    if let Some(result) = done {
        // a read that failed (a panic, an unreadable folder) keeps the numbers already shown
        if let Some(d) = result.filter(|d| d.note.is_none() || live.data.is_empty()) {
            live.data = Arc::new(d);
            // fold again below with the filter of this frame (the read used the one it began with)
            live.sandbox = !sandbox;
        }
        live.at = now;
        live.busy.store(false, Ordering::SeqCst);
    } else if now - live.at >= REFRESH_SECONDS && !live.busy.swap(true, Ordering::SeqCst) {
        let (loader, pending, c) = (live.loader.clone(), live.pending.clone(), ctx.clone());
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                loader
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .load()
            }))
            .ok();
            if let Ok(mut p) = pending.lock() {
                *p = Some(result);
            }
            c.request_repaint();
        });
    }
    if live.sandbox != sandbox || live.project != project {
        // a filter, not a new read: fold the index the loader already holds again (when a
        // refresh holds the loader, the next frame does it)
        let lock = match live.loader.try_lock() {
            Ok(l) => Some(l),
            // a panic in a refresh poisoned it: the index is still sound
            Err(std::sync::TryLockError::Poisoned(p)) => Some(p.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => None,
        };
        if let Some(mut l) = lock {
            l.set_sandbox(sandbox);
            l.set_project(project.clone());
            if let Some(d) = l.rebuild() {
                live.data = Arc::new(d);
            }
            live.sandbox = sandbox;
            live.project = project;
        }
    }
    // wake up for the next refresh even when nothing else redraws the window
    ctx.request_repaint_after(std::time::Duration::from_secs_f64(REFRESH_SECONDS));
    let data = live.data.clone();
    ctx.data_mut(|m| m.insert_temp(id, live));
    data
}

// ----------------------------------------------------------------------------------- recording

/// Adds `e` to the recorded elements when a recording runs.
fn rec(e: Element) {
    if record::active() {
        record::push(e);
    }
}

/// Sets the font of a recorded element from the face, size and weight of `s`.
fn style_font(e: Element, s: &TextStyle) -> Element {
    e.font(s.face.css_family(), s.size, s.face.weight())
}

/// Where text sits in its box: at the left, centre or right.
#[derive(Clone, Copy, PartialEq)]
enum Align {
    /// Text starts at the box's left edge.
    Left,
    /// Text is centred in the box.
    Center,
    /// Text ends at the box's right edge.
    Right,
}

/// Text in a box of the board (a table cell, a span with a fixed width): the string is drawn at
/// the box's left, centre or right, `dy` below its top, and the box is recorded as the element
/// (that is what the board lists).
fn put(ui: &Ui, bx: Rect, align: Align, dy: f32, s: &str, style: &TextStyle, color: Color32) {
    let w = text::width(ui, s, style);
    let x = match align {
        Align::Left => bx.min.x,
        Align::Center => bx.center().x - w / 2.0,
        Align::Right => bx.max.x - w,
    };
    let drawn = text::left(ui, Pos2::new(x, bx.min.y + dy), s, style, color);
    let off = |a: f32, b: f32| (a - b).abs() > 1.0;
    if record::active()
        && (off(drawn.min.x, bx.min.x)
            || off(drawn.min.y, bx.min.y)
            || off(drawn.width(), bx.width())
            || off(drawn.height(), bx.height()))
    {
        rec(style_font(Element::new("text", bx).text(s), style));
    }
}

/// A round dot of `fill`, the colour key in a legend.
fn dot(ui: &Ui, rect: Rect, fill: Color32) {
    paint_box(ui, rect, fill, theme::BORDER_THIN, rect.width() / 2.0, 0.0);
    rec(Element::new("shape", rect)
        .fill(fill)
        .border(theme::BORDER_THIN)
        .radius(rect.width() / 2.0)
        .named("dot"));
}

/// A `.track` with its `.fill`: the track is 16 px high, a pill with a 2 px ink border; the fill
/// grows from the left (`nb-grow`), is clipped by the pill and has a 2 px ink edge on the right.
fn track(ui: &Ui, rect: Rect, frac: f32, grow: f32) {
    paint_box(
        ui,
        rect,
        theme::BG_SURFACE,
        theme::BORDER_BASE,
        theme::RADIUS_PILL,
        0.0,
    );
    rec(Element::new("shape", rect)
        .fill(theme::BG_SURFACE)
        .border(theme::BORDER_BASE)
        .radius(theme::RADIUS_PILL)
        .named(&format!("meter-track {:.0}%", frac * 100.0)));
    let inner = rect.shrink(theme::BORDER_BASE);
    let full = inner.width() * frac.clamp(0.0, 1.0);
    rec(Element::new(
        "shape",
        Rect::from_min_size(inner.min, Vec2::new(full, inner.height())),
    )
    .fill(theme::INK_SECONDARY)
    .named(&format!("meter-fill {:.0}%", frac * 100.0)));
    let w = full * grow.clamp(0.0, 1.0);
    if w >= 1.0 {
        let r = Rect::from_min_size(inner.min, Vec2::new(w, inner.height()));
        let round = (inner.height() / 2.0) as u8;
        let corners = CornerRadius {
            nw: round,
            sw: round,
            ne: if frac >= 0.999 { round } else { 0 },
            se: if frac >= 0.999 { round } else { 0 },
        };
        ui.painter().rect_filled(r, corners, theme::INK_SECONDARY);
        if frac < 0.999 {
            let edge = Rect::from_min_max(
                Pos2::new((r.max.x - theme::BORDER_BASE).max(r.min.x), r.min.y),
                r.max,
            );
            ui.painter().rect_filled(edge, 0.0, theme::INK);
        }
    }
}

// ----------------------------------------------------------------------------------------- show

/// Draws the usage screen for `content`: header, group switch and cards.
pub fn show(ui: &mut Ui, st: &mut State, content: Rect) {
    let data = data_for(ui, st);
    // sessions are still running: the "Chi phí đang tính" state (real data only; the Usage board
    // has no such card)
    if !st.is_sample() && !data.is_empty() {
        if let Some(id) = data.running.first() {
            statecard::notice(ui, content, &Spec::pending_cost(id, None), 0);
        }
    }
    let o = content.min + Vec2::splat(PAD);
    let right = content.max.x - PAD;
    let width = right - o.x;

    header::draw(ui, o, Route::Usage.title(), None);
    if data.is_empty() {
        empty(ui, o, &empty_spec(&data, st.data.projects.as_deref()));
        group_switch(ui, st, o.y, right, &data);
        return;
    }
    text::left(
        ui,
        Pos2::new(o.x, o.y + 40.0),
        &subtitle(&data),
        &theme::T_BODY,
        theme::INK,
    );
    group_switch(ui, st, o.y, right, &data);

    // the 12-column grid
    let col = (width - 11.0 * GAP) / 12.0;
    let span = |from: usize, to: usize| {
        let x = o.x + (from - 1) as f32 * (col + GAP);
        let n = (to - from) as f32;
        (x, n * col + (n - 1.0) * GAP)
    };
    let top = o.y + 80.0;
    let grid_h = (content.max.y - PAD - top).max(0.0);
    let unit = (grid_h - GAP) / 2.25;
    let (h1, h2) = (unit * 1.25, unit);
    let cell = |from: usize, to: usize, y: f32, h: f32| {
        let (x, w) = span(from, to);
        Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h))
    };
    let chart = cell(1, 9, top, h1);
    let ring = cell(9, 13, top, h1);
    let y2 = top + h1 + GAP;
    let models = cell(1, 5, y2, h2);
    let agents = cell(5, 10, y2, h2);
    let effort = cell(10, 13, y2, h2);

    clipped(ui, chart, |ui| match view(ui.ctx()) {
        View::Day => chart_card(ui, chart, &data),
        View::Agent => plain_table_card(
            ui,
            chart,
            "Tokens theo agent",
            "Agent",
            &data.agents,
            data.total_tokens,
            false,
        ),
        View::Model => plain_table_card(
            ui,
            chart,
            "Tokens theo model",
            "Model",
            &data.models,
            data.total_tokens,
            true,
        ),
    });
    clipped(ui, ring, |ui| ring_card(ui, ring, &data));
    clipped(ui, models, |ui| model_card(ui, models, &data));
    clipped(ui, agents, |ui| agent_card(ui, agents, &data));
    clipped(ui, effort, |ui| effort_card(ui, effort, &data));
}

/// Draw inside a card: what does not fit is cut at the card (with room for its 4 px shadow), not
/// drawn over the next one.
fn clipped(ui: &mut Ui, card: Rect, f: impl FnOnce(&mut Ui)) {
    let old = ui.clip_rect();
    ui.set_clip_rect(card.expand(5.0).intersect(old));
    f(ui);
    ui.set_clip_rect(old);
}

/// The group-by switch at the top right, with the project filter to its left.
fn group_switch(ui: &mut Ui, st: &mut State, y: f32, right: f32, data: &Data) {
    let total: f32 = GROUP_LABELS
        .iter()
        .map(|l| 28.0 + text::width(ui, l, &theme::T_SEG))
        .sum::<f32>()
        + theme::BORDER_BASE * (GROUP_LABELS.len() as f32 + 1.0);
    let pos = Pos2::new(right - total, y);
    let mut sel = view(ui.ctx()).cell();
    let clicked = chips::tabs(ui, "usage-group", pos, &GROUP_LABELS, &mut sel);
    // the frame of the control with its surface fill (the widget records the frame without it)
    rec(
        Element::new("tab", Rect::from_min_size(pos, Vec2::new(total, 36.0)))
            .fill(theme::BG_SURFACE)
            .border(theme::BORDER_BASE)
            .radius(theme::RADIUS_MD)
            .shadow(theme::SHADOW_SM)
            .named("group-by"),
    );
    // the cells of the control, as the board lists them (the widget records the frame and the text)
    let mut x = pos.x + theme::BORDER_BASE;
    for (i, l) in GROUP_LABELS.iter().enumerate() {
        let w = 28.0 + text::width(ui, l, &theme::T_SEG);
        let last = i + 1 == GROUP_LABELS.len();
        let r = Rect::from_min_size(
            Pos2::new(x, pos.y + theme::BORDER_BASE),
            Vec2::new(w + if last { 0.0 } else { theme::BORDER_BASE }, 32.0),
        );
        let mut e = style_font(Element::new("tab", r).text(l), &theme::T_SEG);
        if i == sel {
            e = e.fill(theme::BUTTER);
        }
        rec(e);
        x += w + theme::BORDER_BASE;
    }
    match clicked {
        Some(0) => set_view(ui.ctx(), View::Agent),
        Some(1) => set_view(ui.ctx(), View::Model),
        Some(2) => set_view(ui.ctx(), View::Day),
        _ => {}
    }
    if let Some(choice) = projectfilter::show(
        ui,
        "usage",
        pos.x - projectfilter::GAP,
        y,
        st.filters.project.as_deref(),
        &data.projects,
        true,
        "Lọc áp dụng cho mọi thẻ và biểu đồ trên trang này.",
    ) {
        st.filters.project = choice;
    }
}

// ------------------------------------------------------------------------------------ empty card

/// Read the transcripts again on the next frame (the "Thử lại" button of the unreadable-log card).
pub fn retry(ctx: &egui::Context) {
    ctx.data_mut(|m| m.remove::<Live>(Id::unique("usage-data")));
}

/// The state card of an empty screen: nothing read yet, a folder that cannot be read, or only
/// running sessions. `projects` names the folder in the card.
pub fn empty_spec(d: &Data, projects: Option<&std::path::Path>) -> Spec {
    match (&d.note, d.running.first()) {
        (Some(n), _) if !(n.contains("quyền") || n.contains("permission")) => Spec::log_note(n),
        (Some(_), _) => {
            let name = projects.and_then(|p| p.file_name()).map_or_else(
                || "projects".to_string(),
                |n| n.to_string_lossy().into_owned(),
            );
            Spec::log_unreadable("Thiếu quyền đọc", &format!("…/{name}"))
        }
        (None, Some(id)) => Spec::pending_cost(id, None),
        (None, None) => Spec::empty_project(),
    }
}

/// Nothing to show: a state card of the `States` board, in the page's grid.
fn empty(ui: &mut Ui, o: Pos2, spec: &Spec) {
    let mut spec = spec.clone();
    if spec.kind == Kind::EmptyProject {
        spec.body = statecard::empty_project_body(ui).to_string();
    }
    let r = Rect::from_min_size(Pos2::new(o.x, o.y + 80.0), Vec2::new(277.0, 184.66));
    if statecard::draw(ui, "usage-empty", r, &spec) && spec.kind == Kind::LogUnreadable {
        retry(ui.ctx());
    }
}

// ------------------------------------------------------------------------------------ chart card

/// The chart card: tokens per day, stacked by model family, with its legend.
fn chart_card(ui: &mut Ui, r: Rect, d: &Data) {
    Card::default()
        .fill(theme::BUTTER)
        .show(ui, "usage-chart", r);
    let inner = Rect::from_min_max(
        Pos2::new(r.min.x + 22.0, r.min.y + 18.0),
        Pos2::new(r.max.x - 22.0, r.max.y - 18.0),
    );
    text::left(
        ui,
        inner.min,
        "Tokens theo ngày (theo model)",
        &theme::T_H3,
        theme::INK,
    );
    legend(ui, inner, d);

    // the plot: columns of equal width 14 px apart, the label under each bar, a 2 px line below
    let n = d.days.len().max(1);
    let colw = (inner.width() - 14.0 * (n as f32 - 1.0)) / n as f32;
    let label_top = inner.max.y - theme::BORDER_BASE - 20.0;
    let bar_bottom = label_top - 6.0;
    let wrapper_top = inner.min.y + 24.0 + 8.0;
    let wrapper_h = bar_bottom - wrapper_top;
    ui.painter().rect_filled(
        Rect::from_min_max(
            Pos2::new(inner.min.x, inner.max.y - theme::BORDER_BASE),
            inner.max,
        ),
        0.0,
        theme::INK,
    );
    let max = d.days.iter().map(Day::total).max().unwrap_or(0);
    for (i, day) in d.days.iter().enumerate() {
        let x = inner.min.x + i as f32 * (colw + 14.0);
        let total = day.total();
        let full_h = if max == 0 {
            0.0
        } else {
            (total as f32 / max as f32 * 0.80 * wrapper_h).max(if total > 0 { 10.0 } else { 0.0 })
        };
        let bar_h = if total == 0 { 8.0 } else { full_h };
        let grow = progress(ui, i as f32 * BAR_DELAY_STEP, BAR_UP_SECONDS);
        let shown = bar_h * grow;
        let bar = Rect::from_min_size(Pos2::new(x, bar_bottom - shown), Vec2::new(colw, shown));
        if shown >= 1.0 {
            draw_bar(ui, bar, day, full_h > 0.0 && total > 0);
        }
        if record::active() {
            // the end state is what the board lists, whatever the animation has reached
            let end = Rect::from_min_size(Pos2::new(x, bar_bottom - bar_h), Vec2::new(colw, bar_h));
            record_bar(end, day);
            // and what the frame really drew (a test reads the animation from it)
            rec(Element::new("shape", bar).named(&format!("drawn-bar {}", day.date)));
        }
        put(
            ui,
            Rect::from_min_size(Pos2::new(x, label_top), Vec2::new(colw, 20.0)),
            Align::Center,
            0.0,
            &day.label,
            &theme::T_BODY_SM,
            theme::INK,
        );
        if total == max && max > 0 && i == d.days.iter().position(|x| x.total() == max).unwrap() {
            let w = text::width(ui, &fmt_tokens(max), &MONO13_24);
            put(
                ui,
                Rect::from_min_size(
                    Pos2::new(x + colw / 2.0 - w / 2.0, bar_bottom - bar_h - 28.0),
                    Vec2::new(w, 24.0),
                ),
                Align::Left,
                0.0,
                &fmt_tokens(max),
                &MONO13_24,
                theme::INK,
            );
        }
        // the tooltip of the day: its tokens and cost
        let hit = Rect::from_min_max(
            Pos2::new(x, wrapper_top),
            Pos2::new(x + colw, label_top + 20.0),
        );
        let resp = ui.interact(hit, Id::unique(("usage-day", i)), Sense::hover());
        tooltip::on_hover(ui, &resp, &day_tip(day));
    }
}

/// Tooltip text of a day: label, date, tokens and cost, or that it has no sessions.
pub fn day_tip(day: &Day) -> String {
    if day.total() == 0 {
        return format!("{} {} · no sessions", day.label, day.date);
    }
    format!(
        "{} {} · {} tokens · {}",
        day.label,
        day.date,
        fmt_tokens(day.total()),
        fmt_cost(day.cost)
    )
}

/// Draws the chart legend: Opus, Sonnet and Haiku always, Other only when it has tokens.
fn legend(ui: &Ui, inner: Rect, d: &Data) {
    let mut fams = vec![Family::Opus, Family::Sonnet, Family::Haiku];
    if d.days.iter().any(|x| x.tokens[3] > 0) {
        fams.push(Family::Other);
    }
    let widths: Vec<f32> = fams
        .iter()
        .map(|f| 12.0 + 3.5 + text::width(ui, f.label(), &LEGEND))
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + 14.0 * (fams.len() as f32 - 1.0);
    let mut x = inner.max.x - total;
    for (f, w) in fams.iter().zip(&widths) {
        let item = Rect::from_min_size(Pos2::new(x, inner.min.y), Vec2::new(*w, 24.0));
        dot(
            ui,
            Rect::from_min_size(Pos2::new(x, inner.min.y + 3.0), Vec2::splat(12.0)),
            family_color(*f),
        );
        text::left(
            ui,
            Pos2::new(x + 12.0 + 3.5, inner.min.y + 3.0),
            f.label(),
            &LEGEND,
            theme::INK,
        );
        rec(style_font(
            Element::new("text", item).text(f.label()),
            &LEGEND,
        ));
        x += w + 14.0;
    }
}

/// Segments from the top: other, Haiku, Sonnet, Opus; each after the first has a 2 px ink line on top.
fn segments(day: &Day, inner_h: f32) -> Vec<(Family, f32)> {
    let total = day.total().max(1) as f32;
    [Family::Other, Family::Haiku, Family::Sonnet, Family::Opus]
        .into_iter()
        .filter(|f| day.tokens[f.slot()] > 0)
        .map(|f| (f, day.tokens[f.slot()] as f32 / total * inner_h))
        .collect()
}

/// Corner radius of a chart bar: rounded at the top only, 8 px.
fn bar_corners() -> CornerRadius {
    CornerRadius {
        nw: 8,
        ne: 8,
        sw: 0,
        se: 0,
    }
}

/// Draws one chart bar from its family segments; an empty stub when not filled.
fn draw_bar(ui: &Ui, bar: Rect, day: &Day, filled: bool) {
    let p = ui.painter();
    p.rect_filled(
        bar.translate(Vec2::splat(theme::SHADOW_SM)),
        bar_corners(),
        theme::INK,
    );
    let inner = bar.shrink(theme::BORDER_BASE);
    if filled {
        let mut y = inner.min.y;
        for (k, (f, h)) in segments(day, inner.height()).into_iter().enumerate() {
            let seg = Rect::from_min_size(Pos2::new(inner.min.x, y), Vec2::new(inner.width(), h));
            let corners = if k == 0 {
                CornerRadius {
                    nw: 6,
                    ne: 6,
                    sw: 0,
                    se: 0,
                }
            } else {
                CornerRadius::ZERO
            };
            p.rect_filled(seg, corners, family_color(f));
            if k > 0 {
                p.rect_filled(
                    Rect::from_min_size(seg.min, Vec2::new(seg.width(), theme::BORDER_BASE)),
                    0.0,
                    theme::INK,
                );
            }
            y += h;
        }
    } else {
        p.rect_filled(inner, CornerRadius::ZERO, theme::BG_SURFACE);
    }
    p.rect_stroke(
        bar,
        bar_corners(),
        theme::ink_stroke(theme::BORDER_BASE),
        StrokeKind::Inside,
    );
}

/// Records one chart bar for the screen record; an empty day is a stub.
fn record_bar(bar: Rect, day: &Day) {
    rec(Element::new("shape", bar)
        .border(theme::BORDER_BASE)
        .radius(8.0)
        .shadow(theme::SHADOW_SM)
        .named(&format!("day-bar {}", day.date)));
    if day.total() == 0 {
        // an empty day paints a surface-coloured stub
        rec(Element::new("shape", bar.shrink(theme::BORDER_BASE))
            .fill(theme::BG_SURFACE)
            .named("empty-day"));
        return;
    }
    let inner = bar.shrink(theme::BORDER_BASE);
    let mut y = inner.min.y;
    for (k, (f, h)) in segments(day, inner.height()).into_iter().enumerate() {
        rec(Element::new(
            "shape",
            Rect::from_min_size(Pos2::new(inner.min.x, y), Vec2::new(inner.width(), h)),
        )
        .fill(family_color(f))
        .border(if k > 0 { theme::BORDER_BASE } else { 0.0 })
        .named("bar-segment"));
        y += h;
    }
}

// -------------------------------------------------------------------------- the other two views

/// Agent and Model view: the board draws only the Day view, so these show a plain table in the
/// chart card's place, in the same style (a reading of "the table below changes", logged on KAK-33).
fn plain_table_card(
    ui: &mut Ui,
    r: Rect,
    title: &str,
    first: &str,
    rows: &[Row],
    total: u64,
    model: bool,
) {
    Card::default().show(ui, ("usage-plain", first), r);
    let inner = Rect::from_min_max(
        Pos2::new(r.min.x + 22.0, r.min.y + 18.0),
        Pos2::new(r.max.x - 22.0, r.max.y - 18.0),
    );
    text::left(ui, inner.min, title, &theme::T_H3, theme::INK);
    let tbl = Rect::from_min_max(Pos2::new(inner.min.x, inner.min.y + 32.0), inner.max);
    let w = tbl.width();
    let tail = [100.0, 110.0, 100.0];
    let columns = [
        table::Column {
            title: first,
            width: w - tail.iter().sum::<f32>() - 14.0,
        },
        table::Column {
            title: "Tokens",
            width: tail[0],
        },
        table::Column {
            title: "Chi phí",
            width: tail[1],
        },
        table::Column {
            title: "Tỉ lệ",
            width: tail[2],
        },
    ];
    table::draw(
        ui,
        ("usage-plain", first),
        tbl,
        &columns,
        rows.len(),
        row::HEIGHT_TIGHT,
        |ui, i, rr, xs| {
            let r = &rows[i];
            let pct = share(r.tokens, total);
            let name =
                Rect::from_min_size(Pos2::new(xs[0], rr.min.y), Vec2::new(xs[1] - xs[0], 26.0));
            if model {
                dot(
                    ui,
                    Rect::from_min_size(Pos2::new(xs[0], rr.min.y + 6.25), Vec2::splat(12.0)),
                    family_color(Family::of(&r.name)),
                );
                put(
                    ui,
                    name.with_min_x(xs[0] + 20.0),
                    Align::Left,
                    3.25,
                    &fit(ui, &r.name, &MONO14, name.width() - 26.0),
                    &MONO14,
                    theme::INK,
                );
            } else {
                put(
                    ui,
                    name,
                    Align::Left,
                    3.25,
                    &fit(ui, &r.name, &MONO14, name.width() - 6.0),
                    &MONO14,
                    theme::INK,
                );
            }
            cell(ui, xs[1], xs[2], rr, &fmt_tokens(r.tokens));
            cell(ui, xs[2], xs[3], rr, &cost_text(r));
            cell(ui, xs[3], xs[3] + 100.0, rr, &fmt_share(pct));
        },
    );
}

/// Draws `s` in a table cell from `x0` to `x1`, left aligned.
fn cell(ui: &Ui, x0: f32, x1: f32, rr: Rect, s: &str) {
    let bx = Rect::from_min_size(Pos2::new(x0, rr.min.y), Vec2::new(x1 - x0, rr.height()));
    put(ui, bx, Align::Left, 3.0, s, &theme::T_TD, theme::INK);
}

/// Cost text of a table row: the amount, `est.` when estimated, `not priced` if unknown.
fn cost_text(r: &Row) -> String {
    match (r.cost, r.estimate) {
        (Some(c), true) => format!("{} est.", fmt_usd(c)),
        (Some(c), false) => fmt_usd(c),
        (None, _) => kit_usage::NOT_PRICED.to_string(),
    }
}

// --------------------------------------------------------------------------------- the ring card

/// The cache card: the hit ring, the saving, the compactions and the cache tokens.
fn ring_card(ui: &mut Ui, r: Rect, d: &Data) {
    Card::default().show(ui, "usage-ring", r);
    let cx = r.center().x;
    // the ring is 140 px on the board; in a short window it shrinks (down to 100) so the card's
    // lines stay inside it
    let below =
        8.0 + 24.0 + 8.0 + 30.0 + 8.0 + 20.0 + if d.cache_split_recorded { 0.0 } else { 28.0 };
    let size = (r.height() - 36.0 - below).clamp(100.0, 140.0);
    let stack = size + below;
    let top = r.min.y + 2.0 + 16.0 + ((r.height() - 36.0) - stack).max(0.0) / 2.0;
    let ring = Rect::from_center_size(Pos2::new(cx, top + size / 2.0), Vec2::splat(size));
    draw_ring(ui, ring, d.cache_hit);
    let mut y = top + size + 8.0;
    text::draw(
        ui,
        Pos2::new(cx, y + 12.0),
        Align2::CENTER_CENTER,
        "Cache hit",
        &theme::T_H3,
        theme::INK,
    );
    y += 24.0 + 8.0;
    let label = match d.saved_usd {
        Some(s) => format!("Tiết kiệm ~{}", fmt_usd(s)),
        None => "Tiết kiệm: chưa tính được".to_string(),
    };
    let pw = text::width(ui, &label, &theme::T_SEG) + 28.0;
    let pill = Rect::from_min_size(Pos2::new(cx - pw / 2.0, y), Vec2::new(pw, 30.0));
    paint_box(
        ui,
        pill,
        theme::BG_SURFACE,
        theme::BORDER_BASE,
        theme::RADIUS_PILL,
        theme::SHADOW_SM,
    );
    text::centered(ui, pill, &label, &theme::T_SEG, theme::INK);
    rec(style_font(
        Element::new("button", pill)
            .text(&label)
            .fill(theme::BG_SURFACE)
            .border(theme::BORDER_BASE)
            .radius(theme::RADIUS_PILL)
            .shadow(theme::SHADOW_SM),
        &theme::T_SEG,
    ));
    y += 30.0 + 8.0;
    let compact = match d.compactions {
        Some(n) => format!("compact {n} lần"),
        None => "compact: not recorded".to_string(),
    };
    let line = format!(
        "đọc {} · ghi {} · {}",
        fmt_tokens(d.cache_read),
        fmt_tokens(d.cache_write),
        compact
    );
    text::draw(
        ui,
        Pos2::new(cx, y + 10.0),
        Align2::CENTER_CENTER,
        &line,
        &theme::T_BODY_SM,
        theme::INK,
    );
    if !d.cache_split_recorded {
        text::draw(
            ui,
            Pos2::new(cx, y + 20.0 + 10.0 + 8.0),
            Align2::CENTER_CENTER,
            "cache write: 5m/1h not recorded",
            &theme::T_BODY_SM,
            theme::INK_SECONDARY,
        );
    }
}

/// The board's `89 percent` picture: an ink ring (stroke 14 of 80), a muted ring on it (stroke 9),
/// and the arc in ink-secondary with round caps, drawn after 1.1 s (`nb-ringdraw`).
fn draw_ring(ui: &Ui, rect: Rect, hit: Option<f64>) {
    let k = rect.width() / 80.0;
    let c = rect.center();
    let frac = hit.unwrap_or(0.0).clamp(0.0, 1.0) as f32;
    let outer = 34.0 * k + 4.5 * k;
    // egui strokes a circle outwards from its radius: the ink ring spans radius 27..41 of 80
    ui.painter()
        .circle_stroke(c, 27.0 * k, egui::Stroke::new(14.0 * k, theme::INK));
    let anim = progress(ui, RING_DRAW_DELAY, RING_DRAW_SECONDS);
    crate::widgets::ring::draw(
        ui,
        &crate::widgets::ring::Ring {
            center: c,
            outer,
            thickness: 9.0 * k,
            frac,
            color: theme::INK_SECONDARY,
            track: theme::BG_MUTED,
            progress: anim,
        },
    );
    rec(Element::new("shape", rect).named(&format!("drawn-arc {:.3}", frac * anim)));
    let sweep = std::f32::consts::TAU * frac * anim;
    if sweep > 0.01 {
        for a in [0.0, sweep] {
            let p = c + Vec2::new(a.sin(), -a.cos()) * (34.0 * k);
            ui.painter().circle_filled(p, 4.5 * k, theme::INK_SECONDARY);
        }
    }
    let label = hit.map_or("—".to_string(), |h| format!("{:.0}%", h * 100.0));
    // "100%" is one digit wider than the hole is comfortable with: a smaller size
    let style = if label.chars().count() > 3 {
        TextStyle {
            size: 28.0,
            line: 32.0,
            ..RING_TEXT
        }
    } else {
        RING_TEXT
    };
    text::centered(
        ui,
        Rect::from_center_size(c, Vec2::new(60.0, 40.0)),
        &label,
        &style,
        theme::INK,
    );
    rec(Element::new("icon", rect).named(&format!("{:.0} percent", frac * 100.0)));
}

// ------------------------------------------------------------------------------ the tables

/// Distance from the top of a table card to its header row, in px.
const TABLE_TOP: f32 = 572.66 - 530.66;

/// Rows of a table inside `body`, scrolled when they do not fit.
fn rows_area(
    ui: &mut Ui,
    id: &str,
    body: Rect,
    n: usize,
    row_h: f32,
    mut f: impl FnMut(&mut Ui, usize, Rect, bool),
) {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body));
    child.set_clip_rect(body.intersect(ui.clip_rect()));
    egui::ScrollArea::vertical()
        .id_salt(("usage-rows", id))
        .max_height(body.height())
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            let origin = ui.cursor().min;
            for i in 0..n {
                let r = Rect::from_min_size(
                    Pos2::new(origin.x, origin.y + i as f32 * row_h),
                    Vec2::new(body.width(), row_h),
                );
                row::draw(ui, (id, i), r, i + 1 == n, false);
                f(ui, i, r, i + 1 == n);
            }
            ui.allocate_space(Vec2::new(body.width(), n as f32 * row_h));
        });
}

/// Draws one header cell of a table on a grey band.
fn head_cell(ui: &Ui, rect: Rect, s: &str, pad: f32) {
    ui.painter().rect_filled(rect, 0.0, theme::BG_MUTED);
    text::left(
        ui,
        Pos2::new(rect.min.x, rect.min.y + pad),
        s,
        &theme::T_TH,
        theme::INK,
    );
    rec(style_font(
        Element::new("cell", rect).text(s).fill(theme::BG_MUTED),
        &theme::T_TH,
    ));
}

/// Draws the ink line under a table header.
fn head_line(ui: &Ui, rect: Rect) {
    ui.painter().rect_filled(
        Rect::from_min_max(
            Pos2::new(rect.min.x, rect.max.y - theme::BORDER_BASE),
            rect.max,
        ),
        0.0,
        theme::INK,
    );
}

/// Tail columns of a table: the board's widths, wider when a real number or cost does not fit.
fn widen(ui: &Ui, mut tails: [f32; 3], rows: &[Row]) -> [f32; 3] {
    for r in rows {
        tails[0] = tails[0].max(text::width(ui, &fmt_tokens(r.tokens), &theme::T_TD) + 8.0);
        tails[1] = tails[1].max(text::width(ui, &cost_text(r), &theme::T_TD) + 8.0);
    }
    tails
}

/// `s` shortened with an ellipsis to fit `max` px.
fn fit(ui: &Ui, s: &str, style: &TextStyle, max: f32) -> String {
    if text::width(ui, s, style) <= max {
        return s.to_string();
    }
    let mut out: String = s.to_string();
    while !out.is_empty() && text::width(ui, &format!("{out}…"), style) > max {
        out.pop();
    }
    format!("{out}…")
}

/// The by-model table card: model, tokens, cost and share of the total.
fn model_card(ui: &mut Ui, r: Rect, d: &Data) {
    Card::default().show(ui, "usage-models", r);
    let inner = Rect::from_min_max(
        Pos2::new(r.min.x + 18.0, r.min.y + 16.0),
        Pos2::new(r.max.x - 18.0, r.max.y - 16.0),
    );
    text::left(ui, inner.min, "Theo model", &theme::T_H3, theme::INK);
    let head_y = r.min.y + TABLE_TOP;
    let tails = widen(ui, [58.02, 60.16, 37.17], &d.models);
    let first = (inner.width() - tails.iter().sum::<f32>()).max(60.0);
    let xs = [
        inner.min.x,
        inner.min.x + first,
        inner.min.x + first + tails[0],
        inner.min.x + first + tails[0] + tails[1],
    ];
    let head = Rect::from_min_size(
        Pos2::new(inner.min.x, head_y),
        Vec2::new(inner.width(), 37.0),
    );
    for (i, t) in ["Model", "Tokens", "Chi phí", "Tỉ lệ"].iter().enumerate() {
        let w = if i < 3 { xs[i + 1] - xs[i] } else { tails[2] };
        head_cell(
            ui,
            Rect::from_min_size(Pos2::new(xs[i], head_y), Vec2::new(w, 37.0)),
            t,
            8.0,
        );
    }
    head_line(ui, head);
    let body = Rect::from_min_max(Pos2::new(inner.min.x, head.max.y), inner.max);
    let total = d.total_tokens;
    rows_area(ui, "models", body, d.models.len(), 26.0, |ui, i, rr, _| {
        let m = &d.models[i];
        dot(
            ui,
            Rect::from_min_size(Pos2::new(xs[0], rr.min.y + 6.25), Vec2::splat(12.0)),
            family_color(Family::of(&m.name)),
        );
        put(
            ui,
            Rect::from_min_max(
                Pos2::new(xs[0] + 20.0, rr.min.y),
                Pos2::new(xs[1], rr.max.y),
            ),
            Align::Left,
            3.25,
            &fit(ui, &m.name, &name_style(&m.name), xs[1] - xs[0] - 26.0),
            &name_style(&m.name),
            theme::INK,
        );
        cell(ui, xs[1], xs[2], rr, &fmt_tokens(m.tokens));
        cell(ui, xs[2], xs[3], rr, &cost_text(m));
        cell(
            ui,
            xs[3],
            xs[3] + tails[2],
            rr,
            &format!("{:.0}%", share(m.tokens, total)),
        );
    });
}

/// The by-agent table card: agent, tokens, cost and a meter of the share.
fn agent_card(ui: &mut Ui, r: Rect, d: &Data) {
    Card::default().show(ui, "usage-agents", r);
    let inner = Rect::from_min_max(
        Pos2::new(r.min.x + 18.0, r.min.y + 16.0),
        Pos2::new(r.max.x - 18.0, r.max.y - 16.0),
    );
    text::left(ui, inner.min, "Theo agent", &theme::T_H3, theme::INK);
    let head_y = r.min.y + TABLE_TOP;
    let mut tails = widen(ui, [65.17, 64.33, 150.0], &d.agents);
    // in a narrow window the meter column gives way (bar 60 px + 8 + the 44 px share), not the name
    let room = inner.width() - tails[0] - tails[1] - 90.0;
    tails[2] = tails[2].min(room).max(112.0);
    let track_w = tails[2] - 52.0;
    let first = (inner.width() - tails.iter().sum::<f32>()).max(60.0);
    let xs = [
        inner.min.x,
        inner.min.x + first,
        inner.min.x + first + tails[0],
        inner.min.x + first + tails[0] + tails[1],
    ];
    let head = Rect::from_min_size(
        Pos2::new(inner.min.x, head_y),
        Vec2::new(inner.width(), 33.0),
    );
    for (i, t) in ["Agent", "Tokens", "Chi phí", "Tỉ lệ"].iter().enumerate() {
        let w = if i < 3 { xs[i + 1] - xs[i] } else { tails[2] };
        head_cell(
            ui,
            Rect::from_min_size(Pos2::new(xs[i], head_y), Vec2::new(w, 33.0)),
            t,
            6.0,
        );
    }
    head_line(ui, head);
    let body = Rect::from_min_max(Pos2::new(inner.min.x, head.max.y), inner.max);
    let total = d.total_tokens;
    let grow = progress_meter(ui);
    rows_area(ui, "agents", body, d.agents.len(), 26.0, |ui, i, rr, _| {
        let a = &d.agents[i];
        put(
            ui,
            Rect::from_min_max(Pos2::new(xs[0], rr.min.y), Pos2::new(xs[1], rr.max.y)),
            Align::Left,
            3.25,
            &fit(ui, &a.name, &name_style(&a.name), xs[1] - xs[0] - 6.0),
            &name_style(&a.name),
            theme::INK,
        );
        cell(ui, xs[1], xs[2], rr, &fmt_tokens(a.tokens));
        cell(ui, xs[2], xs[3], rr, &cost_text(a));
        let pct = share(a.tokens, total);
        let tr = Rect::from_min_size(Pos2::new(xs[3], rr.min.y + 5.25), Vec2::new(track_w, 16.0));
        // the board's fill is the whole per cent (46% for 46.3%)
        track(ui, tr, pct.round() as f32 / 100.0, grow);
        put(
            ui,
            Rect::from_min_size(
                Pos2::new(xs[3] + tails[2] - 44.0, rr.min.y + 3.25),
                Vec2::new(44.0, 20.0),
            ),
            Align::Right,
            0.0,
            &fmt_share(pct),
            &theme::T_TD,
            theme::INK,
        );
    });
}

/// The 0 to 1 grow progress of the meters on this screen.
fn progress_meter(ui: &Ui) -> f32 {
    progress(ui, 0.0, METER_GROW_SECONDS)
}

/// The effort card: one meter per effort level, with its share in per cent.
fn effort_card(ui: &mut Ui, r: Rect, d: &Data) {
    Card::default().show(ui, "usage-effort", r);
    let inner = Rect::from_min_max(
        Pos2::new(r.min.x + 18.0, r.min.y + 16.0),
        Pos2::new(r.max.x - 18.0, r.max.y - 16.0),
    );
    text::left(ui, inner.min, "Effort", &theme::T_H3, theme::INK);
    if d.effort.is_empty() {
        text::left(
            ui,
            Pos2::new(inner.min.x, inner.min.y + 36.0),
            "not recorded in this Claude Code version",
            &theme::T_BODY_SM,
            theme::INK_SECONDARY,
        );
        return;
    }
    let grow = progress_meter(ui);
    let base = inner.min.y + 24.0 + 8.0;
    // as many levels as the card has room for
    let fit_rows = (((inner.height() - 32.0) / 34.0).floor().max(0.0)) as usize;
    for (i, (level, pct)) in d.effort.iter().take(fit_rows).enumerate() {
        let y = base + 34.0 * i as f32;
        put(
            ui,
            Rect::from_min_size(Pos2::new(inner.min.x, y + 5.0), Vec2::new(62.0, 24.0)),
            Align::Left,
            0.0,
            level,
            &theme::T_BODY,
            theme::INK,
        );
        let tw = inner.width() - 62.0 - 12.0 - 12.0 - 40.0;
        track(
            ui,
            Rect::from_min_size(Pos2::new(inner.min.x + 74.0, y + 9.0), Vec2::new(tw, 16.0)),
            *pct as f32 / 100.0,
            grow,
        );
        put(
            ui,
            Rect::from_min_size(
                Pos2::new(inner.max.x - 40.0, y + 5.0),
                Vec2::new(40.0, 24.0),
            ),
            Align::Right,
            0.0,
            &format!("{pct}%"),
            &BODY_B,
            theme::INK,
        );
    }
}
