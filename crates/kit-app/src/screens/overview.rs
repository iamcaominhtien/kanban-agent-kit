//! The overview screen (board `Overview`): the week's tokens and cost, the activity streak, the
//! cache hit ring, the agents of the latest session, the start context against its limit and what
//! is loaded but unused. One drawing path: `draw` takes a `Data`; `--sample` builds it from the
//! board's figures and real data builds it from `kit-usage` (`load` in `real.rs`).

use crate::sample::overview::{Agent, Cost, Data, Status};
use crate::state::{Route, State};
use crate::theme::{self, TextStyle};
use crate::widgets::{
    card::Card,
    header, icon,
    meter::GROW_SECONDS,
    motion, paint_box, pill, press_offsets,
    record::{self, Element},
    ring, text,
};
use egui::{
    emath::TSTransform, epaint::StrokeKind, vec2, Align2, Color32, CornerRadius, Id, Pos2, Rect, Ui,
};
use std::sync::Arc;

mod real;
pub use real::{load_from, week_from_index, Sources};

// ---- motion of the board (inventory lines 141-151, 93-94) ----
/// `.bar { animation: nb-up .7s cubic-bezier(.2,.8,.2,1) both }`
pub const BAR_UP_SECONDS: f32 = 0.7;
/// `animation-delay` of bar `i` is `i * 0.05s`.
pub const BAR_STAGGER_SECONDS: f32 = 0.05;
/// `.ringarc { animation: nb-ringdraw 1s cubic-bezier(.2,.8,.2,1) 1.1s both }`
pub const RING_DRAW_SECONDS: f32 = 1.0;
/// Seconds after the screen appears before the cache ring starts to draw.
pub const RING_DRAW_DELAY_SECONDS: f32 = 1.1;
/// `.nb-flame { animation: nb-flick 1.1s ease-in-out infinite }`, `.nb-flame2` .8 s, after the
/// `.late` delay of 2.3 s.
pub const FLAME_SECONDS: f32 = 1.1;
/// Length of one flicker cycle of the second flame layer, in seconds.
pub const FLAME2_SECONDS: f32 = 0.8;
/// Seconds after the screen appears before the flame starts to flicker.
pub const FLAME_DELAY_SECONDS: f32 = 2.3;
/// The keyframes of `nb-flick` (`scaleY(1.07) rotate(-2deg)` at 30 %, `scaleY(.97) rotate(2deg)`
/// at 60 %) and `nb-flick2` (`scale(1.12, 1.18)` at 50 %).
pub const FLICK_SCALE_UP: f32 = 1.07;
/// Vertical scale of the flame at 60 per cent of its cycle.
pub const FLICK_SCALE_DOWN: f32 = 0.97;
/// Tilt of the flame in degrees: minus at 30 per cent, plus at 60 per cent.
pub const FLICK_TURN_DEG: f32 = 2.0;
/// Horizontal scale of the second flame layer at half its cycle.
pub const FLICK2_SCALE_X: f32 = 1.12;
/// Vertical scale of the second flame layer at half its cycle.
pub const FLICK2_SCALE_Y: f32 = 1.18;

// ---- type styles that the board sets on a span ----
/// `.num` in a span whose line box is 39 px (inline content in a 34 px line).
const T_NUM_SPAN: TextStyle = TextStyle {
    line: 39.0,
    ..theme::T_NUM
};
/// Big number style, 28 px, for the streak count on the streak card.
const T_NUM_28: TextStyle = TextStyle {
    size: 28.0,
    line: 34.0,
    spacing_em: -0.01,
    ..theme::T_NUM
};
/// Cost pill style, 18 px, for the cost of the tokens card.
const T_COST: TextStyle = TextStyle {
    size: 18.0,
    line: 22.0,
    spacing_em: 0.0,
    ..theme::T_NUM
};
/// Body text at semibold weight, for the caption under the cache ring.
const T_BODY_SEMI: TextStyle = TextStyle {
    face: theme::Face::Sans600,
    ..theme::T_BODY
};
/// Monospace 14 px style for the agent names.
const T_MONO_14: TextStyle = TextStyle {
    size: 14.0,
    line: 24.0,
    ..theme::T_MONO
};
/// Monospace 13 px style with a 24 px line, for the peak value over the chart.
const T_MONO_13_24: TextStyle = TextStyle {
    line: 24.0,
    ..theme::T_MONO
};
/// Monospace 12 px style, for the session id pill.
const T_MONO_12: TextStyle = TextStyle {
    size: 12.0,
    line: 16.0,
    ..theme::T_MONO
};
/// Monospace 20 px style, for the start-context number.
const T_MONO_20: TextStyle = TextStyle {
    size: 20.0,
    line: 26.0,
    ..theme::T_MONO
};
/// Small semibold control text, for the saving button of the unused card.
const T_PILLBTN: TextStyle = TextStyle {
    face: theme::Face::Sans600,
    size: 13.0,
    line: 18.0,
    spacing_em: 0.0,
    upper: false,
};
/// Number style, 33 px, in the middle of the cache ring.
const T_RING: TextStyle = TextStyle {
    size: 33.0,
    line: 40.0,
    spacing_em: 0.0,
    ..theme::T_NUM
};

/// What the screen says where a figure is missing from the transcripts (never a bare 0).
const NOT_RECORDED: &str = "not recorded";

/// Gap between the cards of the grid, in px.
const MID_GAP: f32 = 16.0;
/// Space between the screen edge and the cards, in px.
const PAD: f32 = 24.0;
/// Inner padding of a card: 2 px border and 20 px of padding on the left, 18 on top.
const CARD_X: f32 = 22.0;
/// Top inner padding of a card, in px.
const CARD_Y: f32 = 18.0;

/// Tokens of a bar: below 3M is the soft lavender, 3M to 5M lavender, from 5M blush (the legend).
fn tier_color(tokens: u64) -> Color32 {
    if tokens >= 5_000_000 {
        theme::BLUSH
    } else if tokens >= 3_000_000 {
        theme::LAVENDER
    } else {
        theme::LAVENDER_SOFT
    }
}

/// `24.6M`, `27.9k`, `640`: one decimal for millions and thousands, as the board writes them.
pub fn fmt_tokens(n: u64) -> String {
    let one = |v: f64, unit: &str| {
        let t = format!("{v:.1}");
        format!("{}{unit}", t.strip_suffix(".0").unwrap_or(&t))
    };
    // pick the unit after rounding, so 999,960 is `1M` and not `1000k`
    let rounded = |v: f64| (v * 10.0).round() / 10.0;
    if rounded(n as f64 / 1e6) >= 1000.0 {
        one(n as f64 / 1e9, "B")
    } else if rounded(n as f64 / 1e3) >= 1000.0 {
        one(n as f64 / 1e6, "M")
    } else if n >= 1_000 {
        one(n as f64 / 1e3, "k")
    } else {
        n.to_string()
    }
}

/// `Tuần này, 8 đến 14 thg 12 · 6 dự án · 112 phiên`
pub fn subtitle(d: &Data) -> String {
    let ((d0, m0), (d1, m1)) = (d.first_day, d.last_day);
    let range = if m0 == m1 {
        format!("{d0} đến {d1} thg {m1}")
    } else {
        format!("{d0} thg {m0} đến {d1} thg {m1}")
    };
    format!(
        "{}, {range} · {} dự án · {} phiên",
        if d.latest_week {
            "Tuần gần nhất"
        } else {
            "Tuần này"
        },
        d.projects,
        d.sessions
    )
}

/// The pill words of the start-context card: red when over, neutral when not.
pub fn limit_pill(tokens: u64, limit: u64) -> (String, pill::Tone) {
    if tokens > limit {
        (
            format!("Vượt {}", fmt_tokens(tokens - limit)),
            pill::Tone::Danger,
        )
    } else {
        ("Dưới giới hạn".to_string(), pill::Tone::Neutral)
    }
}

/// Where the warning level is kept for the frame.
fn warning_id() -> Id {
    Id::unique("overview-warning-percent")
}

/// The warning level of the Settings screen, which the start-context card reads while it draws.
pub fn set_warning_percent(ctx: &egui::Context, percent: u32) {
    ctx.data_mut(|d| d.insert_temp(warning_id(), percent));
}

/// The warning level in force: the board's 90 until a screen sets another.
pub fn warning_percent(ctx: &egui::Context) -> u32 {
    ctx.data(|d| d.get_temp::<u32>(warning_id())).unwrap_or(90)
}

/// As `limit_pill`, with the warning level: the pill is amber from `warn_percent` of the limit up
/// to the limit (its words stay "Dưới giới hạn"), red over it, neutral below.
pub fn limit_pill_at(tokens: u64, limit: u64, warn_percent: u32) -> (String, pill::Tone) {
    if tokens <= limit && tokens as u128 * 100 >= limit as u128 * warn_percent as u128 {
        return ("Dưới giới hạn".to_string(), pill::Tone::Warning);
    }
    limit_pill(tokens, limit)
}

// ---- animation clock: starts when the screen first draws, restarts after it was left ----

/// Seconds since the screen appeared; it restarts when the screen was away for a while.
fn clock(ui: &Ui) -> f32 {
    let id = Id::unique("overview-clock");
    let now = ui.input(|i| i.time);
    let (start, last): (f64, f64) = ui.ctx().data(|d| d.get_temp(id)).unwrap_or((now, now));
    let start = if now - last > 0.5 { now } else { start };
    ui.ctx().data_mut(|d| d.insert_temp(id, (start, now)));
    (now - start) as f32
}

/// 0..1 of an animation of `dur` seconds that begins `delay` seconds after the screen appears,
/// eased like the board's `cubic-bezier(.2,.8,.2,1)`; 1 at once when motion is reduced.
pub fn progress(ui: &Ui, at: f32, delay: f32, dur: f32) -> f32 {
    if motion::reduced(ui.ctx()) {
        return 1.0;
    }
    if at < delay + dur {
        ui.ctx().request_repaint();
    }
    anim_t(at, delay, dur)
}

/// The eased 0..1 value of an animation `at` seconds after the screen appeared (no context).
pub fn anim_t(at: f32, delay: f32, dur: f32) -> f32 {
    motion::bezier_out(((at - delay) / dur).clamp(0.0, 1.0))
}

// ---- recording helpers ----

/// Records a box of the screen (border, radius, shadow) when recording is on.
fn rec_box(kind: &str, rect: Rect, fill: Option<Color32>, border: f32, radius: f32, shadow: f32) {
    if !record::active() {
        return;
    }
    let mut e = Element::new(kind, rect)
        .border(border)
        .radius(radius)
        .shadow(shadow);
    if let Some(f) = fill {
        e = e.fill(f);
    }
    record::push(e);
}

/// Text the board puts in a span wider than the glyphs (a legend item with its dot): drawn at
/// `at`, recorded with the span's box.
fn span_text(ui: &Ui, at: Pos2, span: Rect, s: &str, style: &TextStyle) {
    text::left(ui, at, s, style, theme::INK);
    if record::active() {
        // the plain text element is already recorded; replace its box with the span's
        let mut all = record::take();
        if let Some(last) = all.iter_mut().rev().find(|e| e.kind == "text") {
            last.x = span.min.x;
            last.y = span.min.y;
            last.w = span.width();
            last.h = span.height();
        }
        record::begin();
        for e in all {
            record::push(e);
        }
    }
}

/// The bar of a day: ink border, hard 2 px shadow, rounded top corners only.
fn bar(ui: &Ui, rect: Rect, fill: Color32) {
    let top = CornerRadius {
        nw: 8,
        ne: 8,
        sw: 0,
        se: 0,
    };
    let p = ui.painter();
    p.rect_filled(rect.translate(vec2(2.0, 2.0)), top, theme::INK);
    p.rect_filled(rect, top, fill);
    p.rect_stroke(rect, top, theme::ink_stroke(2.0), StrokeKind::Inside);
}

/// A pill with a mono label (the session id), 24 px high, with its right edge at `right`.
fn mono_pill(ui: &Ui, right: f32, y: f32, label: &str, tone: pill::Tone) {
    let w = (2.0 * 11.0 + text::width(ui, label, &T_MONO_12)).round();
    let rect = Rect::from_min_size(egui::pos2((right - w).round(), y), vec2(w, 24.0));
    paint_box(
        ui,
        rect,
        tone.soft(),
        theme::BORDER_THIN,
        theme::RADIUS_PILL,
        0.0,
    );
    text::centered(ui, rect, label, &T_MONO_12, theme::INK);
    if record::active() {
        record::push(
            Element::new("pill", rect)
                .text(label)
                .fill(tone.soft())
                .border(theme::BORDER_THIN)
                .radius(theme::RADIUS_PILL)
                .font(
                    T_MONO_12.face.css_family(),
                    T_MONO_12.size,
                    T_MONO_12.face.weight(),
                ),
        );
    }
}

/// A small control pill (`.pillbtn` / `.nb.pillbtn`): ink border, 2 px shadow, surface fill.
fn pill_button(ui: &Ui, rect: Rect, label: &str, style: &TextStyle, radius: f32) {
    paint_box(
        ui,
        rect,
        theme::BG_SURFACE,
        theme::BORDER_BASE,
        radius,
        theme::SHADOW_SM,
    );
    text::centered(ui, rect, label, style, theme::INK);
    if record::active() {
        record::push(
            Element::new("button", rect)
                .text(label)
                .fill(theme::BG_SURFACE)
                .border(theme::BORDER_BASE)
                .radius(radius)
                .shadow(theme::SHADOW_SM)
                .font(style.face.css_family(), style.size, style.face.weight()),
        );
    }
}

/// Wrapped text in a box `w` wide at `pos` (the empty card's explanation); returns its height.
fn paragraph(ui: &Ui, pos: Pos2, w: f32, s: &str, style: &TextStyle, color: Color32) -> f32 {
    let mut job = egui::text::LayoutJob::simple(s.to_string(), style.font_id(), color, w);
    job.halign = egui::Align::Center;
    let galley = ui.painter().layout_job(job);
    let h = galley.size().y.max(style.line);
    ui.painter()
        .galley(egui::pos2(pos.x + w / 2.0, pos.y), galley, color);
    if record::active() {
        record::push(
            Element::new("text", Rect::from_min_size(pos, vec2(w, h)))
                .text(s)
                .font(style.face.css_family(), style.size, style.face.weight()),
        );
    }
    h
}

// ---- screen ----

/// How often real data is read again, in seconds.
const RELOAD_SECONDS: f64 = 10.0;

/// The last real data of this screen and whether a reload is running.
#[derive(Default)]
struct Loader {
    /// The data of the last finished read; None before the first one.
    data: Option<Arc<Data>>,
    /// `ui.input(|i| i.time)` of the last start of a read.
    started: f64,
    /// True while a read runs on another thread.
    reading: bool,
    /// The project the last read was narrowed to; a change of the filter reads again.
    project: Option<String>,
}

/// The data of this frame: the fixtures under `--sample`, else what `kit-usage` reads. The first
/// read happens before the first frame is drawn; later reads run on a thread of their own, so a
/// large index never stalls a frame, and the screen keeps showing the last data until the new
/// one is in.
fn data_for(ui: &Ui, st: &State) -> Arc<Data> {
    if let Some(s) = &st.data.sample {
        return Arc::new(match &st.filters.project {
            Some(p) => s.overview.for_project(p),
            None => s.overview.clone(),
        });
    }
    let id = Id::unique("overview-loader");
    let now = ui.input(|i| i.time);
    let shared: Arc<std::sync::Mutex<Loader>> = ui.ctx().data_mut(|d| {
        d.get_temp_mut_or_insert_with(id, || Arc::new(std::sync::Mutex::new(Loader::default())))
            .clone()
    });
    let mut l = shared.lock().unwrap_or_else(|e| e.into_inner());
    // a new project filter reads again at once (the numbers on screen are of another project)
    if l.data.is_some() && l.project != st.filters.project {
        l.data = None;
    }
    match l.data.clone() {
        None => {
            let data = Arc::new(real::load(st));
            l.data = Some(data.clone());
            l.started = now;
            l.project = st.filters.project.clone();
            data
        }
        Some(data) => {
            if !l.reading && now - l.started >= RELOAD_SECONDS {
                l.reading = true;
                l.started = now;
                let (st, ctx, shared) = (st.clone(), ui.ctx().clone(), shared.clone());
                std::thread::spawn(move || {
                    let fresh = Arc::new(real::load(&st));
                    let mut l = shared.lock().unwrap_or_else(|e| e.into_inner());
                    l.data = Some(fresh);
                    l.reading = false;
                    ctx.request_repaint();
                });
            }
            data
        }
    }
}

/// Draws the overview screen for `content`; a click may switch to another screen.
pub fn show(ui: &mut Ui, st: &mut State, content: Rect) {
    set_warning_percent(ui.ctx(), st.settings.warning_percent);
    let data = data_for(ui, st);
    let to = draw(ui, &data, content);
    // the project filter, at the top right of the header; its menu covers the cards under it
    if let Some(choice) = crate::widgets::projectfilter::show(
        ui,
        "overview",
        content.max.x - PAD,
        content.min.y + 24.0,
        st.filters.project.as_deref(),
        &data.items,
        true,
        "Lọc áp dụng cho mọi thẻ và biểu đồ trên trang này.",
    ) {
        st.filters.project = choice;
    }
    if let Some(to) = to {
        st.go(to);
    }
}

/// Draw the screen for `data` in `content`; returns the screen a click asked for.
pub fn draw(ui: &mut Ui, data: &Data, content: Rect) -> Option<Route> {
    let at = clock(ui);
    let x0 = content.min.x + PAD;
    header::draw(
        ui,
        egui::pos2(x0, content.min.y + 30.5),
        Route::Overview.title(),
        Some("sun"),
    );
    let sub = if data.empty {
        "Chưa có phiên nào trong tuần này".to_string()
    } else {
        subtitle(data)
    };
    text::left(
        ui,
        egui::pos2(x0, content.min.y + 77.0),
        &sub,
        &theme::T_BODY,
        theme::INK,
    );
    let grid_top = content.min.y + 117.0;
    let grid_h = content.max.y - PAD - grid_top;
    let w = content.width() - 2.0 * PAD;
    let col = (w - 11.0 * MID_GAP) / 12.0;
    let span = |n: f32| n * col + (n - 1.0) * MID_GAP;
    let x_of = |k: f32| x0 + k * (col + MID_GAP);
    let row1 = (grid_h - MID_GAP) * 1.1 / 2.1;
    let row2 = grid_h - MID_GAP - row1;
    let y2 = grid_top + row1 + MID_GAP;
    if data.empty {
        empty_card(ui, egui::pos2(x0, grid_top));
        return None;
    }
    let mut go = None;
    let r_tokens = Rect::from_min_size(egui::pos2(x_of(0.0), grid_top), vec2(span(6.0), row1));
    let r_ticket = Rect::from_min_size(egui::pos2(x_of(6.0), grid_top), vec2(span(3.0), row1));
    let r_cache = Rect::from_min_size(egui::pos2(x_of(9.0), grid_top), vec2(span(3.0), row1));
    let r_agents = Rect::from_min_size(egui::pos2(x_of(0.0), y2), vec2(span(6.0), row2));
    let half = (row2 - MID_GAP) / 2.0;
    let r_ctx = Rect::from_min_size(egui::pos2(x_of(6.0), y2), vec2(span(6.0), half));
    let r_bulb = Rect::from_min_size(
        egui::pos2(x_of(6.0), y2 + half + MID_GAP),
        vec2(span(6.0), half),
    );

    let mut tile = |ui: &mut Ui,
                    id: &str,
                    rect: Rect,
                    fill: Color32,
                    to: Route,
                    body: &mut dyn FnMut(&mut Ui, Rect)| {
        let resp = Card::default()
            .fill(fill)
            .clickable()
            .show(ui, id.to_string(), rect);
        motion::focus_ring(ui, &resp, rect, theme::RADIUS_LG);
        let (shift, lift_shadow) = press_offsets(
            ui,
            Id::unique(("overview-lift", id)),
            resp.hovered(),
            resp.is_pointer_button_down_on(),
            theme::SHADOW_MD,
        );
        if record::active() {
            // what the card reports for hover and press: the shadow offset of this frame
            record::push(Element::new("lift", rect).shadow(lift_shadow).named(id));
        }
        ui.with_visual_transform(TSTransform::from_translation(vec2(shift, shift)), |ui| {
            body(ui, rect)
        });
        if resp.clicked() {
            go = Some(to);
        }
    };
    tile(
        ui,
        "tokens",
        r_tokens,
        theme::BUTTER,
        Route::Usage,
        &mut |ui, r| tokens_card(ui, data, r, at),
    );
    ticket_card(ui, data, r_ticket, at);
    tile(
        ui,
        "cache",
        r_cache,
        theme::BG_SURFACE,
        Route::Usage,
        &mut |ui, r| cache_card(ui, data, r, at),
    );
    tile(
        ui,
        "agents",
        r_agents,
        theme::BG_SURFACE,
        Route::Session,
        &mut |ui, r| agents_card(ui, data, r),
    );
    tile(
        ui,
        "context",
        r_ctx,
        theme::BG_SURFACE,
        Route::Context,
        &mut |ui, r| context_card(ui, data, r, at),
    );
    tile(
        ui,
        "bulb",
        r_bulb,
        theme::BUTTER,
        Route::Loaded,
        &mut |ui, r| bulb_card(ui, data, r),
    );
    go
}

/// No session at all: one card with the empty-project words of the States board.
fn empty_card(ui: &mut Ui, pos: Pos2) {
    let rect = Rect::from_min_size(pos, vec2(277.0, 202.0));
    Card::default().show(ui, "empty", rect);
    let cx = rect.center().x;
    let mut y = rect.min.y + CARD_Y;
    icon::draw(
        ui,
        Rect::from_center_size(egui::pos2(cx, y + 20.0), vec2(40.0, 40.0)),
        "flower",
    );
    y += 46.0;
    text::draw(
        ui,
        egui::pos2(cx, y),
        Align2::CENTER_TOP,
        "Dự án trống",
        &theme::T_H3,
        theme::INK,
    );
    y += 30.0;
    let h = paragraph(
        ui,
        egui::pos2(rect.min.x + CARD_X, y),
        233.0,
        "Chưa có phiên nào. Chạy Claude Code trong thư mục dự án rồi quay lại, app tự đọc phiên mới.",
        &theme::T_BODY_SM,
        theme::INK,
    );
    y += h + 6.0;
    let label = "Chưa có dữ liệu";
    let w = pill::width(ui, label, false);
    pill::draw(
        ui,
        egui::pos2((cx - w / 2.0).round(), y),
        label,
        pill::Tone::Neutral,
        false,
    );
}

/// The tokens card: the week's total, its seven day bars and the cost pill.
fn tokens_card(ui: &mut Ui, d: &Data, r: Rect, at: f32) {
    let (x, y) = (r.min.x + CARD_X, r.min.y);
    let right = r.max.x - CARD_X;
    text::left(
        ui,
        egui::pos2(x, y + 15.0),
        &if d.days.iter().all(|day| day.tokens == 0) {
            // every session of the week is still running: nothing is final yet, not zero
            "đang tính".to_string()
        } else {
            format!("{} tokens", fmt_tokens(d.total_tokens))
        },
        &T_NUM_SPAN,
        theme::INK,
    );
    // legend: a dot and a label, 14 px apart
    let legend_y = y + 58.0;
    let mut lx = x;
    // the space between a dot and its label, as the board's 89.08 px legend item measures it
    let space = 4.0_f32;
    for (color, label) in [
        (theme::LAVENDER_SOFT, "ít (dưới 3M)"),
        (theme::LAVENDER, "vừa (3 đến 5M)"),
        (theme::BLUSH, "nhiều (từ 5M)"),
    ] {
        let tw = text::width(ui, label, &theme::T_BODY_SM);
        let sw = 12.0 + space + tw;
        let dot = Rect::from_min_size(egui::pos2(lx, legend_y + 4.0), vec2(12.0, 12.0));
        // the 1 px border sits inside the 12 px box, as on the board
        ui.painter().circle(
            dot.center(),
            5.5,
            color,
            theme::ink_stroke(crate::widgets::snap_border(theme::BORDER_THIN)),
        );
        rec_box("shape", dot, Some(color), theme::BORDER_THIN, 6.0, 0.0);
        span_text(
            ui,
            egui::pos2(lx + 12.0 + space, legend_y),
            Rect::from_min_size(egui::pos2(lx, legend_y), vec2(sw, 20.0)),
            label,
            &theme::T_BODY_SM,
        );
        lx += sw + 14.0;
    }
    // cost pill and the running note, right aligned
    let cost_label = match &d.cost {
        Some(Cost::Usd { usd, estimated }) => {
            if *estimated {
                format!("${usd:.2} est.")
            } else {
                format!("${usd:.2}")
            }
        }
        Some(Cost::Unpriced) => kit_usage::NOT_PRICED.to_string(),
        _ => "đang tính".to_string(),
    };
    let cw = (text::width(ui, &cost_label, &T_COST) + 28.0).round();
    pill_button(
        ui,
        Rect::from_min_size(egui::pos2(right - cw, y + 18.0), vec2(cw, 36.0)),
        &cost_label,
        &T_COST,
        10.0,
    );
    if d.running_note {
        let note = "chưa gồm phiên đang chạy";
        let nw = text::width(ui, note, &theme::T_BODY_SM);
        text::left(
            ui,
            egui::pos2(right - nw, y + 56.0),
            note,
            &theme::T_BODY_SM,
            theme::INK,
        );
    }
    // the bars: the plot is 157.7 px high at the board's size, the tallest bar 80 per cent of it
    let plot_top = y + 88.0;
    let plot_bottom = r.max.y - 46.0;
    let plot_h = (plot_bottom - plot_top).max(1.0);
    let n = d.days.len().max(1) as f32;
    let gap = 12.0;
    let bw = (right - x - gap * (n - 1.0)) / n;
    let max = d
        .days
        .iter()
        .map(|day| day.tokens)
        .max()
        .unwrap_or(0)
        .max(1);
    let tallest = d
        .days
        .iter()
        .enumerate()
        .max_by_key(|(_, day)| day.tokens)
        .map(|(i, _)| i);
    for (i, day) in d.days.iter().enumerate() {
        let bx = x + i as f32 * (bw + gap);
        let t = progress(ui, at, i as f32 * BAR_STAGGER_SECONDS, BAR_UP_SECONDS);
        let full = plot_h * 0.8 * day.tokens as f32 / max as f32;
        if day.tokens > 0 {
            let h = full.max(4.0);
            // nb-up: scaleY from the bottom
            let rect = Rect::from_min_max(
                egui::pos2(bx, plot_bottom - h * t),
                egui::pos2(bx + bw, plot_bottom),
            );
            if h * t > 0.5 {
                bar(ui, rect, tier_color(day.tokens));
            }
            rec_box(
                "shape",
                Rect::from_min_max(
                    egui::pos2(bx, plot_bottom - h),
                    egui::pos2(bx + bw, plot_bottom),
                ),
                Some(tier_color(day.tokens)),
                2.0,
                8.0,
                theme::SHADOW_SM,
            );
        }
        text::draw(
            ui,
            egui::pos2(bx + bw / 2.0, plot_bottom + 6.0),
            Align2::CENTER_TOP,
            &day.label,
            &theme::T_BODY_SM,
            theme::INK,
        );
        if Some(i) == tallest && day.tokens > 0 {
            let top = plot_bottom - plot_h * 0.8 * day.tokens as f32 / max as f32;
            star_label(
                ui,
                egui::pos2(bx + bw / 2.0, top - 4.0),
                &fmt_tokens(day.tokens),
            );
        }
    }
    // the baseline of the chart
    ui.painter().rect_filled(
        Rect::from_min_max(
            egui::pos2(x, r.max.y - 20.0),
            egui::pos2(right, r.max.y - 18.0),
        ),
        0.0,
        theme::INK,
    );
}

/// `6.3M ✦` centred above the tallest bar. The fonts have no ✦ (U+2726), so the star is a
/// four-pointed shape painted after the number; the element records the authored string.
fn star_label(ui: &Ui, bottom_centre: Pos2, number: &str) {
    let style = &T_MONO_13_24;
    let cell = text::width(ui, "M", style);
    let w = cell * (number.chars().count() as f32 + 2.0);
    let rect = Rect::from_min_size(
        egui::pos2(bottom_centre.x - w / 2.0, bottom_centre.y - style.line),
        vec2(w, style.line),
    );
    span_text(ui, rect.min, rect, number, style);
    if record::active() {
        let mut all = record::take();
        if let Some(last) = all.iter_mut().rev().find(|e| e.kind == "text") {
            last.text = Some(format!("{number} ✦"));
        }
        record::begin();
        for e in all {
            record::push(e);
        }
    }
    let c = egui::pos2(rect.max.x - cell / 2.0, rect.center().y);
    let (r, k) = (cell * 0.5, cell * 0.14);
    let pts = vec![
        c + vec2(0.0, -r),
        c + vec2(k, -k),
        c + vec2(r, 0.0),
        c + vec2(k, k),
        c + vec2(0.0, r),
        c + vec2(-k, k),
        c + vec2(-r, 0.0),
        c + vec2(-k, -k),
    ];
    ui.painter().add(egui::Shape::convex_polygon(
        pts,
        theme::INK,
        egui::Stroke::NONE,
    ));
}

/// `nb-flick` / `nb-flick2` for the flame layers: value of a three-point keyframe track.
fn flick(t: f32, dur: f32, keys: &[(f32, f32)]) -> f32 {
    let p = (t % dur) / dur;
    for w in keys.windows(2) {
        let ((p0, v0), (p1, v1)) = (w[0], w[1]);
        if p >= p0 && p <= p1 {
            let u = (p - p0) / (p1 - p0);
            let e = u * u * (3.0 - 2.0 * u); // ease-in-out
            return v0 + (v1 - v0) * e;
        }
    }
    keys[0].1
}

/// Draws the flame of the streak card, flickering after its delay.
fn flame(ui: &Ui, rect: Rect, at: f32) {
    let t = at - FLAME_DELAY_SECONDS;
    let (mut rot, mut sy, mut s2x, mut s2y) = (0.0f32, 1.0f32, 1.0f32, 1.0f32);
    if !motion::reduced(ui.ctx()) {
        // an unfocused window keeps still: no 30 fps redraw behind another window
        if ui.input(|i| i.viewport().focused) != Some(false) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(33));
        }
        if t > 0.0 {
            sy = flick(
                t,
                FLAME_SECONDS,
                &[
                    (0.0, 1.0),
                    (0.3, FLICK_SCALE_UP),
                    (0.6, FLICK_SCALE_DOWN),
                    (1.0, 1.0),
                ],
            );
            rot = flick(
                t,
                FLAME_SECONDS,
                &[
                    (0.0, 0.0),
                    (0.3, -FLICK_TURN_DEG),
                    (0.6, FLICK_TURN_DEG),
                    (1.0, 0.0),
                ],
            )
            .to_radians();
            s2x = flick(
                t,
                FLAME2_SECONDS,
                &[(0.0, 1.0), (0.5, FLICK2_SCALE_X), (1.0, 1.0)],
            );
            s2y = flick(
                t,
                FLAME2_SECONDS,
                &[(0.0, 1.0), (0.5, FLICK2_SCALE_Y), (1.0, 1.0)],
            );
        }
    }
    let unit = rect.width() / 48.0;
    let at48 = |x: f32, y: f32| rect.min + vec2(x, y) * unit;
    let scale_about = |r: Rect, px: f32, py: f32, sx: f32, sy: f32| {
        let p = at48(px, py);
        Rect::from_min_max(
            egui::pos2(p.x + (r.min.x - p.x) * sx, p.y + (r.min.y - p.y) * sy),
            egui::pos2(p.x + (r.max.x - p.x) * sx, p.y + (r.max.y - p.y) * sy),
        )
    };
    let full = Rect::from_min_size(rect.min, rect.size() * (50.0 / 48.0));
    // the outer layer turns and stretches about (24, 44); the inner one grows about (24, 41)
    // first, then follows the outer one
    for (name, shadow, inner) in [
        ("flame.outer.shadow", true, false),
        ("flame.inner.shadow", true, true),
        ("flame.outer", false, false),
        ("flame.inner", false, true),
    ] {
        let Some(bytes) = crate::icons::svg(name) else {
            continue;
        };
        let off = if shadow { 2.5 } else { 0.0 };
        let mut r = full;
        if inner {
            r = scale_about(r, 24.0 + off / unit, 41.0 + off / unit, s2x, s2y);
        }
        r = scale_about(r, 24.0 + off / unit, 44.0 + off / unit, 1.0, sy);
        let pivot = at48(24.0 + off / unit, 44.0 + off / unit);
        let origin = vec2(
            (pivot.x - r.min.x) / r.width(),
            (pivot.y - r.min.y) / r.height(),
        );
        egui::Image::from_bytes(crate::icons::uri(name), bytes)
            .rotate(rot, origin)
            .paint_at(ui, r);
    }
    if record::active() {
        record::push(Element::new("icon", rect).named("flame"));
    }
}

/// The streak card: the flame, the number of days in a row and its label.
fn ticket_card(ui: &mut Ui, d: &Data, r: Rect, at: f32) {
    Card::default()
        .fill(theme::CORAL)
        .radius(12.0)
        .show(ui, "ticket", r);
    let cx = r.center().x;
    let mid = r.center().y;
    // `.ticket::before/::after`: two 20 px canvas-coloured discs on the side edges, each cut to
    // its inner half
    for (centre_x, keep) in [
        (
            r.min.x + 1.0,
            Rect::from_min_max(
                egui::pos2(r.min.x + 1.0, mid - 11.0),
                egui::pos2(r.min.x + 12.0, mid + 11.0),
            ),
        ),
        (
            r.max.x - 1.0,
            Rect::from_min_max(
                egui::pos2(r.max.x - 12.0, mid - 11.0),
                egui::pos2(r.max.x - 1.0, mid + 11.0),
            ),
        ),
    ] {
        ui.painter()
            .with_clip_rect(keep)
            .add(egui::Shape::Circle(egui::epaint::CircleShape {
                center: egui::pos2(centre_x, mid),
                radius: 9.0,
                fill: theme::BG_CANVAS,
                stroke: theme::ink_stroke(theme::BORDER_BASE),
            }));
    }
    flame(
        ui,
        Rect::from_center_size(egui::pos2(cx, mid - 36.5), vec2(72.0, 72.0)),
        at,
    );
    let (big, sub) = match d.streak {
        Some(n) => (format!("{n} NGÀY"), "Chuỗi hoạt động"),
        None => ("Không có dữ liệu".to_string(), "Chuỗi hoạt động"),
    };
    text::draw(
        ui,
        egui::pos2(cx, mid + 10.5),
        Align2::CENTER_TOP,
        &big,
        &T_NUM_28,
        theme::INK,
    );
    text::draw(
        ui,
        egui::pos2(cx, mid + 48.5),
        Align2::CENTER_TOP,
        sub,
        &theme::T_BODY,
        theme::INK,
    );
}

/// The cache card: the cache hit ring, its percentage and the caption.
fn cache_card(ui: &mut Ui, d: &Data, r: Rect, at: f32) {
    let cx = r.center().x;
    let top = r.center().y - 81.0;
    let svg = Rect::from_min_size(egui::pos2(cx - 66.0, top), vec2(132.0, 132.0));
    let u = 132.0 / 80.0;
    let c = svg.center();
    // the ink ring under the grey track: stroke 14 of 80, r 34
    ui.scope(|ui| {
        ui.set_clip_rect(svg);
        ring::draw(
            ui,
            &ring::Ring {
                center: c,
                outer: 41.0 * u,
                thickness: 14.0 * u,
                frac: 1.0,
                color: theme::INK,
                track: theme::INK,
                progress: 1.0,
            },
        );
    });
    let frac = d.cache_hit.unwrap_or(0.0) as f32;
    let p = progress(ui, at, RING_DRAW_DELAY_SECONDS, RING_DRAW_SECONDS);
    ring::draw(
        ui,
        &ring::Ring {
            center: c,
            outer: 34.0 * u + 4.5 * u,
            thickness: 9.0 * u,
            frac,
            color: theme::INK_SECONDARY,
            track: theme::BG_MUTED,
            progress: p,
        },
    );
    // round caps of the arc
    let cap = 4.5 * u;
    let a = |f: f32| {
        let t = f * std::f32::consts::TAU;
        c + vec2(t.sin(), -t.cos()) * (34.0 * u)
    };
    if frac > 0.0 && p > 0.0 {
        ui.painter()
            .circle_filled(a(0.0), cap, theme::INK_SECONDARY);
        ui.painter()
            .circle_filled(a(frac * p), cap, theme::INK_SECONDARY);
    }
    if record::active() {
        record::push(
            Element::new("icon", svg).named(&format!("{} percent", (frac * 100.0).round() as i32)),
        );
    }
    let label = match d.cache_hit {
        Some(f) => format!("{}%", (f * 100.0).round() as i32),
        None => "—".to_string(),
    };
    text::centered(
        ui,
        Rect::from_center_size(c, vec2(60.0, 40.0)),
        &label,
        &T_RING,
        theme::INK,
    );
    text::draw(
        ui,
        egui::pos2(cx, top + 138.0),
        Align2::CENTER_TOP,
        "Cache hit",
        &T_BODY_SEMI,
        theme::INK,
    );
}

/// The label an agent status shows in its pill.
fn status_label(status: Status) -> &'static str {
    match status {
        Status::Running => "Đang chạy",
        Status::Done => "Xong",
        Status::Failed => "Lỗi",
    }
}

/// `s` cut to fit `max_w` px, ending in `…` when it had to be cut.
pub fn fit(ui: &Ui, s: &str, style: &TextStyle, max_w: f32) -> String {
    if text::width(ui, s, style) <= max_w {
        return s.to_string();
    }
    let mut chars: Vec<char> = s.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let cut: String = chars.iter().collect::<String>() + "…";
        if text::width(ui, &cut, style) <= max_w {
            return cut;
        }
    }
    "…".to_string()
}

/// Draws the status pill of an agent, right aligned at `right`.
fn agent_pill(ui: &Ui, right: f32, y: f32, status: Status) {
    let tone = match status {
        Status::Running => pill::Tone::Info,
        Status::Done => pill::Tone::Success,
        Status::Failed => pill::Tone::Danger,
    };
    let label = status_label(status);
    let w = pill::width(ui, label, true).round();
    let rect = pill::draw(ui, egui::pos2(right - w, y), label, tone, true);
    // the pill widget paints its dot; the board lists it as a box of its own
    rec_box(
        "shape",
        Rect::from_min_size(
            egui::pos2(rect.min.x + 11.0, rect.min.y + 8.0),
            vec2(8.0, 8.0),
        ),
        Some(tone.dot()),
        theme::BORDER_THIN,
        4.0,
        0.0,
    );
}

/// The agents card: the session id and up to five of its agents.
fn agents_card(ui: &mut Ui, d: &Data, r: Rect) {
    let (x, y) = (r.min.x + CARD_X, r.min.y);
    let right = r.max.x - CARD_X;
    text::left(
        ui,
        egui::pos2(x, y + CARD_Y),
        "Agents",
        &theme::T_H3,
        theme::INK,
    );
    if let Some(id) = &d.session {
        mono_pill(ui, right, y + CARD_Y, id, pill::Tone::Info);
    }
    for (i, a) in d.agents.iter().take(5).enumerate() {
        let Agent {
            icon: ic,
            name,
            status,
        } = a;
        let row = y + 48.0 + 34.0 * i as f32;
        icon::draw(
            ui,
            Rect::from_min_size(egui::pos2(x, row + 5.0), vec2(24.0, 24.0)),
            ic,
        );
        // the name stops 10 px before the status pill; a longer one ends in an ellipsis
        let pill_w = pill::width(ui, status_label(*status), true).round();
        let name = fit(ui, name, &T_MONO_14, right - pill_w - 10.0 - (x + 34.0));
        text::left(
            ui,
            egui::pos2(x + 34.0, row + 5.0),
            &name,
            &T_MONO_14,
            theme::INK,
        );
        agent_pill(ui, right, row + 5.0, *status);
    }
}

/// The start-context card: tokens against the limit, a track and the limit mark.
fn context_card(ui: &mut Ui, d: &Data, r: Rect, at: f32) {
    let (x, y) = (r.min.x + CARD_X, r.min.y);
    let right = r.max.x - CARD_X;
    text::left(
        ui,
        egui::pos2(x, y + 19.0),
        "Start context",
        &theme::T_H3,
        theme::INK,
    );
    let Some(c) = &d.context else {
        text::draw(
            ui,
            egui::pos2(right, y + 17.0),
            Align2::RIGHT_TOP,
            NOT_RECORDED,
            &T_MONO_20,
            theme::INK,
        );
        return;
    };
    let warn = warning_percent(ui.ctx());
    let (label, tone) = limit_pill_at(c.tokens, c.limit, warn);
    let pw = pill::width(ui, &label, false).round();
    pill::draw(ui, egui::pos2(right - pw, y + 21.0), &label, tone, false);
    text::draw(
        ui,
        egui::pos2(right - pw - 9.45, y + 17.0),
        Align2::RIGHT_TOP,
        &fmt_tokens(c.tokens),
        &T_MONO_20,
        theme::INK,
    );
    // the track: the fill is the start context, the 25k mark is the limit on that scale
    let track = Rect::from_min_size(egui::pos2(x, y + 53.0), vec2(right - x, 18.0));
    paint_box(
        ui,
        track,
        theme::BG_SURFACE,
        theme::BORDER_BASE,
        theme::RADIUS_PILL,
        0.0,
    );
    rec_box("meter", track, Some(theme::BG_SURFACE), 2.0, 9999.0, 0.0);
    let inner = track.shrink(2.0);
    let scale = c.tokens.max(c.limit).max(1) as f32;
    let grow = progress(ui, at, 0.0, GROW_SECONDS);
    let f_tokens = c.tokens as f32 / scale;
    let f_warn = warn as f32 / 100.0 * c.limit as f32 / scale;
    let f_limit = c.limit as f32 / scale;
    let at_x = |f: f32| inner.min.x + inner.width() * f * grow;
    let r7 = 7u8;
    let seg = |a: f32, b: f32, col: Color32, left: bool, rightc: bool| {
        if b - a > 0.0 {
            let rr = CornerRadius {
                nw: if left { r7 } else { 0 },
                sw: if left { r7 } else { 0 },
                ne: if rightc { r7 } else { 0 },
                se: if rightc { r7 } else { 0 },
            };
            ui.painter().rect_filled(
                Rect::from_min_max(
                    egui::pos2(at_x(a), inner.min.y),
                    egui::pos2(at_x(b), inner.max.y),
                ),
                rr,
                col,
            );
        }
    };
    let over = c.tokens > c.limit;
    seg(
        0.0,
        f_warn.min(f_tokens),
        theme::INK_SECONDARY,
        true,
        f_tokens <= f_warn,
    );
    if f_tokens > f_warn {
        seg(f_warn, f_limit.min(f_tokens), theme::BUTTER, false, !over);
    }
    if over {
        seg(f_limit, f_tokens, theme::CORAL, false, true);
    }
    rec_box(
        "shape",
        Rect::from_min_max(
            inner.min,
            egui::pos2(inner.min.x + inner.width() * f_tokens, inner.max.y),
        ),
        None,
        0.0,
        0.0,
        0.0,
    );
    // the limit mark and its label
    let mark_x = (inner.min.x + inner.width() * f_limit + 1.0).min(inner.max.x - 1.0);
    let mark = Rect::from_min_size(egui::pos2(mark_x, y + 47.0), vec2(2.0, 6.0));
    ui.painter().rect_filled(mark, 0.0, theme::INK);
    rec_box("shape", mark, Some(theme::INK), 0.0, 0.0, 0.0);
    text::draw(
        ui,
        egui::pos2(mark_x, y + 77.0),
        Align2::CENTER_TOP,
        &fmt_tokens(c.limit),
        &theme::T_BODY_SM,
        theme::INK_SECONDARY,
    );
    text::left(
        ui,
        egui::pos2(x, y + 86.63),
        &format!("Giới hạn {}", fmt_tokens(c.limit)),
        &theme::T_BODY_SM,
        theme::INK_SECONDARY,
    );
}

/// The unused card: how many loaded items are not used and the tokens they could save.
fn bulb_card(ui: &mut Ui, d: &Data, r: Rect) {
    let x = r.min.x + CARD_X;
    let mid = r.center().y;
    icon::draw(
        ui,
        Rect::from_min_size(egui::pos2(x, mid - 36.0), vec2(72.0, 72.0)),
        "bulb",
    );
    let tx = x + 92.0;
    match &d.unused {
        Some(u) => {
            text::left(
                ui,
                egui::pos2(tx, mid - 30.0),
                &format!("{} mục đã tải, chưa dùng", u.count),
                &theme::T_H3,
                theme::INK,
            );
            if u.tokens == 0 {
                return;
            }
            let label = format!("Tiết kiệm được tới {} token", fmt_tokens(u.tokens));
            let w = (text::width(ui, &label, &T_PILLBTN) + 28.0).round();
            pill_button(
                ui,
                Rect::from_min_size(egui::pos2(tx, mid), vec2(w, 30.0)),
                &label,
                &T_PILLBTN,
                theme::RADIUS_PILL,
            );
        }
        None => {
            text::left(
                ui,
                egui::pos2(tx, mid - 12.0),
                NOT_RECORDED,
                &theme::T_H3,
                theme::INK,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design_test;

    fn sample_cfg() -> crate::cli::Config {
        crate::cli::Config {
            sample: true,
            ..Default::default()
        }
    }

    #[test]
    fn overview_matches_board_elements() {
        let drawn = crate::shot::draw(&sample_cfg(), Route::Overview, false).expect("draws");
        let report =
            design_test::match_elements(&design_test::load_board("Overview"), &drawn.elements);
        println!(
            "Overview board elements matched: {}/{} ({:.1} per cent)",
            report.matched,
            report.total,
            report.ratio() * 100.0
        );
        for u in &report.unmatched {
            println!("unmatched: {u}");
        }
        design_test::assert_report("Overview", &report, 0.95);
        // the rule is 95 per cent; this screen holds itself to all of them
        assert!(report.unmatched.is_empty(), "{:?}", report.unmatched);
    }

    /// Every animation of the board's own markup has its constant here, with the board's duration
    /// and delay; the source is read from the design pack (the board picture is never read).
    #[test]
    fn overview_draws_every_board_visual() {
        design_test::assert_draws_every_visual("Overview");
        let src = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("design/source/Overview.dc.html"),
        )
        .expect("the board source");
        let need = |needle: String, what: &str| {
            assert!(
                src.contains(&needle),
                "{what}: `{needle}` is not in the board source"
            );
        };
        let sec = |v: f32| format!("{v}s").replace("0.", ".");
        need(
            format!("nb-up {}", sec(BAR_UP_SECONDS)),
            "bars grow (nb-up)",
        );
        need(
            format!("animation-delay:{}s", BAR_STAGGER_SECONDS),
            "bars start 0.05 s apart",
        );
        need(
            format!("nb-ringdraw {RING_DRAW_SECONDS}s cubic-bezier(.2,.8,.2,1) {RING_DRAW_DELAY_SECONDS}s"),
            "the ring draws (nb-ringdraw)",
        );
        need(format!("nb-flick {FLAME_SECONDS}s"), "flame (nb-flick)");
        need(
            format!("nb-flick2 {}", sec(FLAME2_SECONDS)),
            "inner flame (nb-flick2)",
        );
        need(
            format!("animation-delay:{FLAME_DELAY_SECONDS}s"),
            "the flame starts late (.late)",
        );
        need(
            format!("nb-grow {}", sec(GROW_SECONDS)),
            "the start-context fill (nb-grow)",
        );
        // the keyframes the flame runs
        let css = |v: f32| format!("{v}").replace("0.", ".");
        need(
            format!(
                "@keyframes nb-flick{{0%,100%{{transform:scaleY(1) rotate(0)}}30%{{transform:scaleY({}) rotate(-{}deg)}}60%{{transform:scaleY({}) rotate({}deg)}}}}",
                css(FLICK_SCALE_UP),
                css(FLICK_TURN_DEG),
                css(FLICK_SCALE_DOWN),
                css(FLICK_TURN_DEG)
            ),
            "nb-flick keyframes",
        );
        need(
            format!(
                "@keyframes nb-flick2{{0%,100%{{transform:scale(1)}}50%{{transform:scale({},{})}}}}",
                css(FLICK2_SCALE_X),
                css(FLICK2_SCALE_Y)
            ),
            "nb-flick2 keyframes",
        );
    }
}
