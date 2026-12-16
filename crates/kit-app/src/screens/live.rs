//! The Live screen (board `Live`): the running session as a banner, its agents and the events as
//! they are written. One drawing path: `draw` takes a `Data`; `--sample` builds it from the board's
//! figures and real data from the transcript being followed (`follow`). Geometry is the board's
//! (`design/spec/Live.md`): page padding 24, gap 16, a 112 px banner and two cards under it.

mod follow;

pub use follow::{
    data_for as real_data, fmt_duration, newest_running, paused, set_paused, status, Status2,
    MAX_EVENTS, POLL_EVERY, RUNNING_WINDOW_S, SCAN_EVERY,
};

use super::sessions::{self, fmt_tokens, Status};
use crate::sample::live::{Agent, AgentState, Data, Event, Tone};
use crate::state::{Route, State};
use crate::theme::{self, Face, TextStyle};
use crate::widgets::{
    card::Card,
    header, icon, motion, paint_box, pillbtn,
    record::{self, Element},
    tag::Tag,
    text,
};
use egui::{vec2, Color32, Context, Pos2, Rect, Sense, Ui};

/// `.nb-live1`, `.nb-live2`: `nb-fade 1.6s ease-in-out infinite`, the second one 0.5 s late.
pub const FADE_SECONDS: f32 = 1.6;
/// The delay of the outer arcs of the sticker (`.nb-live2`).
pub const FADE_DELAY_SECONDS: f32 = 0.5;
/// `@keyframes nb-fade` at 50%: `opacity: .25`.
pub const FADE_LOW_OPACITY: f32 = 0.25;

/// Page padding of the content area.
const PAD: f32 = 24.0;
/// Gap between the cards.
const GAP: f32 = 16.0;
/// Distance from a card's edge to its text: 2 px border and 20 px padding.
const CARD_X: f32 = 22.0;
/// Distance from the top of a card to its title.
const CARD_Y: f32 = 18.0;
/// Height of one row of the agent list.
const AGENT_H: f32 = 46.0;
/// Distance between the tops of two rows of the agent list.
const AGENT_PITCH: f32 = 52.0;
/// Height of one row of the event stream.
const EVENT_H: f32 = 44.0;
/// Width of the box of a token count: the count is right-aligned in it.
const COUNT_W: f32 = 56.0;

/// A style of this board that `theme` has no constant for.
const fn style(face: Face, size: f32, line: f32) -> TextStyle {
    TextStyle {
        face,
        size,
        line,
        spacing_em: 0.0,
        upper: false,
    }
}
/// Mono 15 px: agent names and token counts.
const T_MONO15: TextStyle = style(Face::Mono500, 15.0, 24.0);
/// Mono 14 px: the project and model under the banner title.
const T_MONO14: TextStyle = style(Face::Mono500, 14.0, 24.0);
/// Mono 13 px: the time of an event.
const T_MONO13: TextStyle = style(Face::Mono500, 13.0, 24.0);
/// Mono 12 px: the session id pill.
const T_MONO12: TextStyle = style(Face::Mono500, 12.0, 16.0);
/// Sans 15 px semibold: the three figures of the banner.
const T_FIG: TextStyle = style(Face::Sans600, 15.0, 18.0);

/// What a click asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// The pause button: pause, or resume.
    TogglePause,
    /// The session id in the banner: open that session.
    OpenSession(String),
}

/// What `draw` needs besides the data: the state of the pause button and whether things move.
#[derive(Clone, Copy, Debug, Default)]
pub struct View {
    /// Following is paused.
    pub paused: bool,
    /// The board's animations run (the pulse of the dots and the fade of the sticker); they never
    /// stop on their own, only when following is paused or motion is reduced.
    pub active: bool,
}

/// The opacity of a fading arc of the sticker at `t` seconds: 1, down to `FADE_LOW_OPACITY` at the
/// middle of the cycle, and back (`ease-in-out`).
pub fn fade_at(t: f64, delay: f32) -> f32 {
    let p = (((t - delay as f64) / FADE_SECONDS as f64).rem_euclid(1.0)) as f32;
    let half = if p < 0.5 { p * 2.0 } else { (1.0 - p) * 2.0 };
    let e = half * half * (3.0 - 2.0 * half);
    1.0 - (1.0 - FADE_LOW_OPACITY) * e
}

/// The sticker next to the title: still, or its two pairs of arcs fading one after the other.
fn sticker(ui: &Ui, rect: Rect, moving: bool) {
    if !moving || motion::reduced(ui.ctx()) {
        icon::draw(ui, rect, "action-live");
        return;
    }
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(33));
    let t = ui.input(|i| i.time);
    let full = Rect::from_min_size(rect.min, rect.size() * (50.0 / 48.0));
    // shadows first, the middle dot, then the arcs (inner: live1, outer: live2), the dot on top
    for (name, delay) in [
        ("action-live.inner.shadow", Some(0.0)),
        ("action-live.outer.shadow", Some(FADE_DELAY_SECONDS)),
        ("action-live.rest", None),
        ("action-live.inner", Some(0.0)),
        ("action-live.outer", Some(FADE_DELAY_SECONDS)),
        ("action-live.rest.over", None),
    ] {
        let Some(bytes) = crate::icons::svg(name) else {
            continue;
        };
        let a = delay.map_or(1.0, |d| fade_at(t, d));
        egui::Image::from_bytes(crate::icons::uri(name), bytes)
            .tint(Color32::from_white_alpha((255.0 * a) as u8))
            .paint_at(ui, full);
    }
    if record::active() {
        record::push(Element::new("icon", rect).named("action-live"));
    }
}

/// A figure of the banner: 40 px high, 2 px border, hard shadow of 2, pill radius; its right edge
/// at `right`. Returns where the next one ends (12 px further left).
fn figure(ui: &Ui, right: f32, y: f32, label: &str) -> f32 {
    let w = 2.0 * (12.0 + theme::BORDER_BASE) + text::width(ui, label, &T_FIG);
    let r = Rect::from_min_size(Pos2::new(right - w, y), vec2(w, 40.0));
    paint_box(
        ui,
        r,
        theme::BG_SURFACE,
        theme::BORDER_BASE,
        theme::RADIUS_PILL,
        theme::SHADOW_SM,
    );
    text::centered(ui, r, label, &T_FIG, theme::INK);
    if record::active() {
        record::push(
            Element::new("pill", r)
                .text(label)
                .fill(theme::BG_SURFACE)
                .border(theme::BORDER_BASE)
                .radius(theme::RADIUS_PILL)
                .shadow(theme::SHADOW_SM)
                .font(T_FIG.face.css_family(), T_FIG.size, T_FIG.face.weight()),
        );
    }
    r.min.x - 12.0
}

/// Text right-aligned in `box_`, recorded as the box (as the board's span is).
fn right_text(ui: &Ui, box_: Rect, s: &str, style: &TextStyle) {
    let tw = text::width(ui, s, style);
    text::paint(
        ui,
        Pos2::new(box_.max.x - tw, box_.min.y),
        egui::Align2::LEFT_TOP,
        s,
        style,
        theme::INK,
    );
    if record::active() {
        record::push(Element::new("text", box_).text(s).font(
            style.face.css_family(),
            style.size,
            style.face.weight(),
        ));
    }
}

/// The status of an agent as a `sessions::Status`, for its pill.
fn status_of(s: AgentState) -> Status {
    match s {
        AgentState::Running => Status::Running,
        AgentState::Done => Status::Done,
        AgentState::Failed => Status::Error,
    }
}

/// The dot colour of an event.
fn tone_color(t: Tone) -> Color32 {
    match t {
        Tone::Info => theme::LAVENDER,
        Tone::Success => theme::MINT,
        Tone::Danger => theme::CORAL,
        Tone::Warning => theme::BUTTER,
    }
}

/// One row of the agent list in `row` (the layout box of the board's row).
fn agent_row(ui: &Ui, row: Rect, a: &Agent, view: &View) {
    let boxed = a.state == AgentState::Running;
    let inset = if boxed { 12.0 } else { 10.0 };
    if boxed {
        paint_box(ui, row, theme::LAVENDER_SOFT, theme::BORDER_BASE, 10.0, 0.0);
        if record::active() {
            record::push(
                Element::new("box", row)
                    .fill(theme::LAVENDER_SOFT)
                    .border(theme::BORDER_BASE)
                    .radius(10.0),
            );
        }
    }
    let cy = row.center().y;
    icon::draw(
        ui,
        Rect::from_center_size(Pos2::new(row.min.x + inset + 14.0, cy), vec2(28.0, 28.0)),
        super::session::icon_for(&a.name),
    );
    text::left(
        ui,
        Pos2::new(row.min.x + inset + 38.0, cy - 12.0),
        &a.name,
        &T_MONO15,
        theme::INK,
    );
    let count = Rect::from_min_size(
        Pos2::new(row.max.x - inset - COUNT_W, cy - 12.0),
        vec2(COUNT_W, 24.0),
    );
    let n = if a.tokens == 0 {
        "—".to_string()
    } else {
        fmt_tokens(a.tokens)
    };
    right_text(ui, count, &n, &T_MONO15);
    let tag = status_of(a.state)
        .pill()
        .pulse(a.state == AgentState::Running && view.active && !view.paused);
    let w = tag.width(ui).round();
    tag.draw(ui, Pos2::new(count.min.x - 10.0 - w, cy - 12.0));
}

/// One row of the event stream: its left edge `x`, width `w`, top `y`.
fn event_row(ui: &Ui, x: f32, w: f32, y: f32, e: &Event) {
    text::left(
        ui,
        Pos2::new(x, y + 10.0),
        &e.time,
        &T_MONO13,
        theme::INK_SECONDARY,
    );
    let c = Pos2::new(x + 70.0 + 12.0 + 6.0, y + EVENT_H / 2.0);
    ui.painter().circle(
        c,
        6.0 - 0.75,
        tone_color(e.tone),
        theme::ink_stroke(theme::BORDER_THIN),
    );
    if record::active() {
        record::push(
            Element::new("box", Rect::from_center_size(c, vec2(12.0, 12.0)))
                .fill(tone_color(e.tone))
                .border(theme::BORDER_THIN)
                .radius(6.0),
        );
    }
    text::left(
        ui,
        Pos2::new(x + 70.0 + 12.0 + 12.0 + 12.0, y + 10.0),
        &e.text,
        &theme::T_BODY,
        theme::INK,
    );
    let line = Rect::from_min_size(Pos2::new(x, y + EVENT_H - theme::BORDER_THIN), vec2(w, 1.0));
    ui.painter().rect_filled(line, 0.0, theme::INK);
}

/// A small card with a sticker, a title and a line of text: the state card of the States board.
fn state_card(ui: &mut Ui, rect: Rect, icon_name: &str, title: &str, body: &str) {
    Card::default().show(ui, "live-state", rect);
    let cx = rect.center().x;
    icon::draw(
        ui,
        Rect::from_center_size(Pos2::new(cx, rect.min.y + 18.0 + 20.0), vec2(40.0, 40.0)),
        icon_name,
    );
    text::draw(
        ui,
        Pos2::new(cx, rect.min.y + 18.0 + 40.0 + 6.0),
        egui::Align2::CENTER_TOP,
        title,
        &theme::T_H3,
        theme::INK,
    );
    let y = rect.min.y + 18.0 + 40.0 + 6.0 + 24.0 + 6.0;
    let mut lines: Vec<String> = vec![String::new()];
    let st = &theme::T_BODY_SM;
    for word in body.split_whitespace() {
        let cur = lines.last_mut().expect("one line");
        let try_ = if cur.is_empty() {
            word.to_string()
        } else {
            format!("{cur} {word}")
        };
        if cur.is_empty() || text::width(ui, &try_, st) <= rect.width() - 44.0 {
            *cur = try_;
        } else {
            lines.push(word.to_string());
        }
    }
    for (i, l) in lines.iter().enumerate() {
        text::paint(
            ui,
            Pos2::new(cx, y + i as f32 * st.line),
            egui::Align2::CENTER_TOP,
            l,
            st,
            theme::INK,
        );
    }
    if record::active() {
        record::push(
            Element::new(
                "text",
                Rect::from_min_size(
                    Pos2::new(rect.min.x + 22.0, y),
                    vec2(rect.width() - 44.0, lines.len() as f32 * st.line),
                ),
            )
            .text(body)
            .font(st.face.css_family(), st.size, st.face.weight()),
        );
    }
}

/// Draw the screen for `d` in `content`; returns what the owner asked for.
pub fn draw(ui: &mut Ui, d: &Data, view: &View, content: Rect) -> Vec<Action> {
    let mut acts = Vec::new();
    let x0 = content.min.x + PAD;
    let w = content.width() - 2.0 * PAD;
    let h = header::draw(
        ui,
        Pos2::new(x0, content.min.y + 30.5),
        Route::Live.title(),
        None,
    );
    sticker(
        ui,
        Rect::from_min_size(Pos2::new(h.max.x + 10.0, h.min.y - 6.5), vec2(44.0, 44.0)),
        view.active && !view.paused,
    );
    let py = content.min.y + 91.0;
    let Some(b) = &d.banner else {
        if let Some(n) = &d.notice {
            Tag::new(n, theme::BUTTER_SOFT).draw(ui, Pos2::new(x0, py));
        }
        let r = Rect::from_min_size(
            Pos2::new(x0, py + if d.notice.is_some() { 40.0 } else { 0.0 }),
            vec2(277.0, 184.67),
        );
        state_card(
            ui,
            r,
            "agent-main",
            "Chưa có phiên chạy",
            "Live hiện trống tới khi có Claude Code chạy ở một dự án.",
        );
        return acts;
    };
    // ---- the pills under the title
    let (label, dot, soft) = if b.running {
        ("Đang chạy", theme::LAVENDER, theme::LAVENDER_SOFT)
    } else {
        ("Đã dừng", theme::MINT, theme::MINT_SOFT)
    };
    let r = Tag::new(label, soft)
        .dot(dot)
        .size(30.0, 12.0, theme::T_PILL)
        .pulse(b.running && view.active && !view.paused)
        .draw(ui, Pos2::new(x0, py));
    let r = Tag::new(&b.short_id, theme::BG_MUTED)
        .size(24.0, 10.0, T_MONO12)
        .draw(ui, Pos2::new(r.max.x + 12.0, py + 3.0));
    let repo = format!("⑂ {}", b.project);
    let r = Tag::new(&repo, theme::BG_MUTED).draw(ui, Pos2::new(r.max.x + 12.0, py + 3.0));
    if let Some(n) = &d.notice {
        Tag::new(n, theme::BUTTER_SOFT).draw(ui, Pos2::new(r.max.x + 12.0, py + 3.0));
    }
    // ---- the banner
    let by = content.min.y + 137.0;
    let banner = Rect::from_min_size(Pos2::new(x0, by), vec2(w, 112.0));
    Card::default()
        .fill(theme::BUTTER)
        .show(ui, "live-banner", banner);
    let tx = banner.min.x + CARD_X;
    let title = format!("Phiên đang chạy: {}", b.short_id);
    let tr = text::left(
        ui,
        Pos2::new(tx, by + 27.0),
        &title,
        &theme::T_NUM,
        theme::INK,
    );
    // the id is a link to the session
    let id_w = text::width(ui, &b.short_id, &theme::T_NUM);
    let id_rect = Rect::from_min_max(Pos2::new(tr.max.x - id_w, tr.min.y), tr.max);
    let resp = ui.interact(
        id_rect,
        egui::Id::unique("live-open-session"),
        Sense::click(),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        ui.painter().line_segment(
            [
                Pos2::new(id_rect.min.x, id_rect.max.y - 2.0),
                Pos2::new(id_rect.max.x, id_rect.max.y - 2.0),
            ],
            theme::ink_stroke(2.0),
        );
    }
    if resp.clicked() {
        acts.push(Action::OpenSession(b.id.clone()));
    }
    let sub = format!("{} · {}", b.project, b.model);
    // the board's span is 18 px high inside a 24 px line: drawn on the line, recorded as the span
    let sw = text::paint(
        ui,
        Pos2::new(tx, by + 61.0),
        egui::Align2::LEFT_TOP,
        &sub,
        &T_MONO14,
        theme::INK,
    )
    .width();
    if record::active() {
        record::push(
            Element::new(
                "text",
                Rect::from_min_size(Pos2::new(tx, by + 64.0), vec2(sw, 18.0)),
            )
            .text(&sub)
            .font(
                T_MONO14.face.css_family(),
                T_MONO14.size,
                T_MONO14.face.weight(),
            ),
        );
    }
    let mut right = banner.max.x - CARD_X;
    right = figure(ui, right, by + 36.0, &format!("Thời gian: {}", b.duration));
    right = figure(ui, right, by + 36.0, &format!("Chi phí: {}", b.cost));
    figure(
        ui,
        right,
        by + 36.0,
        &if b.tokens == 0 {
            "tokens: chưa ghi".to_string()
        } else {
            format!("{} tokens", fmt_tokens(b.tokens))
        },
    );
    // ---- the two cards
    let cy = by + 112.0 + GAP;
    let ch = content.max.y - PAD - cy;
    let cw = (w - GAP) / 2.0;
    let left = Rect::from_min_size(Pos2::new(x0, cy), vec2(cw, ch));
    let rightc = Rect::from_min_size(Pos2::new(x0 + cw + GAP, cy), vec2(cw, ch));
    Card::default().show(ui, "live-agents", left);
    Card::default().show(ui, "live-events", rightc);
    // agents
    let ax = left.min.x + CARD_X;
    let aw = left.width() - 2.0 * CARD_X;
    text::left(
        ui,
        Pos2::new(ax, left.min.y + CARD_Y),
        "Agents đang hoạt động",
        &theme::T_H3,
        theme::INK,
    );
    let fits = (((left.max.y - 16.0) - (left.min.y + 50.0)) / AGENT_PITCH).floor() as usize;
    for (i, a) in d.agents.iter().take(fits.max(1)).enumerate() {
        let row = Rect::from_min_size(
            Pos2::new(ax, left.min.y + 50.0 + i as f32 * AGENT_PITCH),
            vec2(aw, AGENT_H),
        );
        agent_row(ui, row, a, view);
    }
    // events
    let ex = rightc.min.x + CARD_X;
    let ew = rightc.width() - 2.0 * CARD_X;
    text::left(
        ui,
        Pos2::new(ex, rightc.min.y + CARD_Y),
        "Sự kiện gần đây",
        &theme::T_H3,
        theme::INK,
    );
    let live = Tag::new("Live stream", theme::LAVENDER_SOFT)
        .dot(theme::LAVENDER)
        .pulse(view.active && !view.paused);
    let lw = live.width(ui).round();
    live.draw(ui, Pos2::new(ex + ew - lw, rightc.min.y + CARD_Y));
    // the pause button sits left of the pill; the board has none, so it is not a card
    let label = if view.paused {
        "Tiếp tục"
    } else {
        "Tạm dừng"
    };
    let bw = pillbtn::width(ui, label);
    let bpos = Pos2::new(
        ex + ew - lw - 12.0 - bw,
        rightc.min.y + CARD_Y + 12.0 - pillbtn::HEIGHT / 2.0,
    );
    let fill = if view.paused {
        theme::BUTTER
    } else {
        theme::BG_SURFACE
    };
    if pillbtn::draw(ui, "live-pause", bpos, label, fill).clicked() {
        acts.push(Action::TogglePause);
    }
    let first = rightc.min.y + 47.5;
    let room = (((rightc.max.y - 16.0) - first) / EVENT_H).floor() as usize;
    if d.events.is_empty() {
        text::left(
            ui,
            Pos2::new(ex, first + 10.0),
            "Chưa có sự kiện nào",
            &theme::T_BODY,
            theme::INK_SECONDARY,
        );
    }
    for (i, e) in d.events.iter().take(room.min(MAX_EVENTS)).enumerate() {
        event_row(ui, ex, ew, first + i as f32 * EVENT_H, e);
    }
    acts
}

/// Carry out an action.
pub fn apply(ctx: &Context, st: &mut State, a: Action) {
    match a {
        Action::TogglePause => set_paused(ctx, !paused(ctx)),
        Action::OpenSession(id) => {
            // the Sessions data may predate this session: read it again so Session finds it
            sessions::set_loaded(ctx, None);
            sessions::open_session(ctx, st, &id)
        }
    }
}

/// Draw the screen of `st` in `content` and apply what the owner did.
pub fn show(ui: &mut Ui, st: &mut State, content: Rect) {
    let ctx = ui.ctx().clone();
    let (data, view) = match st.data.sample.as_ref() {
        Some(s) => (
            s.live.clone(),
            View {
                paused: paused(&ctx),
                active: true,
            },
        ),
        None => {
            let (d, wait) = real_data(&ctx, st);
            if let Some(w) = wait {
                ctx.request_repaint_after(w);
            }
            let view = View {
                paused: paused(&ctx),
                active: true,
            };
            (d, view)
        }
    };
    for a in draw(ui, &data, &view, content) {
        apply(&ctx, st, a);
    }
}
