//! The agent timeline card of the Session page: one lane per agent, the Time and Token scales, the
//! compressed idle gaps, the range selection (drag, double-click to reset) and the hover card.

use super::kit::{
    self, boxed, dashed_rect, hatch, put, put_r, r, tw, M10, M11, M12, M9, S10_12_600, S11_14,
    S11_20_700,
};
use super::{PageUi, View};
use crate::screens::session::icon_for;
use crate::theme;
use crate::widgets::card::Card;
use crate::widgets::record::{self, Element};
use crate::widgets::{icon, text};
use egui::{Color32, Id, Pos2, Rect, Sense, Ui};
use kit_usage::session_log::{Agent, AgentState};
use kit_usage::session_view::{token_ticks, whole_axis, Axis};

/// Height of a lane in px.
pub const LANE_H: f32 = 24.0;
/// Width of the hover card in px.
pub const HCARD_W: f32 = 266.0;
/// Height of the hover card in px.
pub const HCARD_H: f32 = 106.0;
/// Shortest bar of the Token scale in px: a shorter one is drawn this wide and hatched.
pub const MIN_BAR: f32 = 12.0;
/// Idle gap (ms) that is compressed whatever the span.
pub const MIN_GAP_MS: i64 = 10 * 60_000;

/// One lane: an agent and what it draws.
#[derive(Clone, Debug)]
pub struct Lane {
    /// Index into the log's agents.
    pub agent: usize,
    /// The name the lane shows.
    pub name: String,
    /// The icon of the agent.
    pub icon: &'static str,
    /// Whether this is the main agent (a thin line, not a bar).
    pub main: bool,
    /// The agent's first and last event, in ms.
    pub span: Option<(i64, i64)>,
    /// Total tokens.
    pub tokens: u64,
    /// The agent is still running.
    pub running: bool,
    /// Its counts are known (false when its file is missing).
    pub known: bool,
    /// The agent had errors.
    pub failed: bool,
}

/// The lanes of a view and the axis the timeline draws them on.
pub struct Chart {
    /// The lanes, main first.
    pub lanes: Vec<Lane>,
    /// The Time axis (a compressed one in subagent focus).
    pub axis: Axis,
    /// The largest subagent token count: the end of the Token scale.
    pub token_max: u64,
    /// The session has no subagents.
    pub no_subagents: bool,
    /// First and last time of the whole session in ms.
    pub session: (i64, i64),
}

/// The lanes and the axes of a view.
pub fn chart(view: &View, pu: &PageUi, axis_w: f32) -> Chart {
    let log = &view.log;
    let lanes: Vec<Lane> = log
        .agents
        .iter()
        .enumerate()
        .map(|(i, a)| Lane {
            agent: i,
            name: a
                .key
                .clone()
                .split('#')
                .next()
                .unwrap_or(&a.key)
                .to_string(),
            icon: lane_icon(&a.name),
            main: i == 0,
            span: a.span,
            tokens: a.total_tokens(),
            running: a.state == AgentState::Running,
            known: a.state != AgentState::Missing,
            failed: a.errors > 0,
        })
        .collect();
    let subs: Vec<(i64, i64)> = log.agents.iter().skip(1).filter_map(|a| a.span).collect();
    let session = log.span().unwrap_or((0, 1));
    let no_subagents = log.agents.len() <= 1;
    let axis = if pu.whole || subs.is_empty() {
        whole_axis(session)
    } else {
        kit_usage::session_view::focus_axis_w(
            &subs,
            MIN_GAP_MS,
            kit_usage::session_view::BREAK_PX / axis_w.max(100.0),
        )
        .unwrap_or_else(|| whole_axis(session))
    };
    let token_max = log
        .agents
        .iter()
        .skip(1)
        .map(Agent::total_tokens)
        .max()
        .unwrap_or(0);
    Chart {
        lanes,
        axis,
        token_max,
        no_subagents,
        session,
    }
}

/// The icon of a lane: the agent's own, or the explorer's for any other subagent.
fn lane_icon(name: &str) -> &'static str {
    if name.contains("tester-execute") {
        return "agent-test-runner";
    }
    match icon_for(name) {
        "kind-tool" => "agent-explorer",
        other => other,
    }
}

/// What the card tells the page: an agent to open.
pub struct Out {
    /// A lane label was clicked.
    pub open: Option<usize>,
}

/// The text of a duration for the right column of a lane.
fn lane_dur(l: &Lane) -> String {
    l.span
        .map(|(a, b)| kit::dur(b - a))
        .unwrap_or_else(|| "–".into())
}

/// The fill of a lane's bar.
fn bar_color(l: &Lane) -> Color32 {
    if l.failed {
        theme::CORAL
    } else if l.running {
        theme::LAVENDER
    } else {
        theme::MINT
    }
}

/// The hover card for a lane at `at`: its top left corner.
pub fn hover_card(ui: &mut Ui, view: &View, ch: &Chart, lane: &Lane, token: bool, at: Pos2) {
    let a = &view.log.agents[lane.agent];
    let rect = r(at.x, at.y, HCARD_W, HCARD_H);
    Card::default()
        .radius(12.0)
        .show(ui, ("hcard", lane.agent), rect);
    let x = rect.min.x + 12.0;
    let y = rect.min.y + 9.0;
    kit::put_wt(ui, x, y, &lane.name, &M12, theme::INK, 700, Some(132.0));
    // the mode pill and, for an agent with errors, the error pill
    let errs = a.errors;
    let mode = if token { "Token" } else { "Time" };
    let pw = tw(ui, mode, &kit::S11_16) + 16.0 + 3.0;
    let mut right = rect.max.x - 12.0;
    if errs > 0 {
        let w = 49.0;
        let pr = r(right - w, y + 1.0, w, 20.0);
        kit::composite(
            ui,
            pr,
            theme::CORAL_SOFT,
            theme::BORDER_THIN,
            9999.0,
            0.0,
            "pill",
            "Lỗi",
            &kit::S11_16,
        );
        kit::dot(
            ui,
            egui::pos2(pr.min.x + 13.0, pr.center().y),
            8.0,
            theme::CORAL,
        );
        kit::plain(
            ui,
            egui::pos2(pr.min.x + 21.0, pr.min.y + 2.0),
            "Lỗi",
            &kit::S11_16,
            theme::INK,
        );
        right -= w + 8.0;
    }
    let pr = r(right - pw, y + 1.0, pw, 20.0);
    kit::pill_text(
        ui,
        pr,
        theme::LAVENDER_SOFT,
        theme::BORDER_THIN,
        &kit::S11_16,
        mode,
        theme::INK,
        0.0,
    );
    let _ = ch;
    let cost = view
        .cost(lane.agent)
        .map(|c| format!("~{}", crate::screens::sessions::fmt_usd(c)))
        .unwrap_or_else(|| "not recorded".into());
    let (start, end) = a
        .span
        .map(|(s, e)| {
            (
                kit::clock(s),
                if lane.running {
                    "đang chạy".into()
                } else {
                    kit::clock(e)
                },
            )
        })
        .unwrap_or(("–".into(), "–".into()));
    let calls = view.calls(lane.agent).0;
    let tc = if !lane.known {
        "not recorded".to_string()
    } else if errs > 0 {
        format!("{calls} ({errs} lỗi)")
    } else {
        calls.to_string()
    };
    let cells = [
        ("Bắt đầu", start),
        ("Kết thúc", end),
        ("Thời lượng", lane_dur(lane)),
        (
            "Tokens",
            if lane.known {
                amount(lane.tokens, ch.token_max)
            } else {
                "not recorded".into()
            },
        ),
        ("Chi phí (ước)", cost),
        ("Tool calls", tc),
    ];
    for (i, (l, v)) in cells.iter().enumerate() {
        let cx = x + [0.0, 78.0, 156.0][i % 3];
        let cy = rect.min.y + 36.0 + 32.0 * (i / 3) as f32;
        put(ui, cx, cy, l, &S10_12_600, theme::INK_SECONDARY);
        put(
            ui,
            cx,
            cy + 12.0,
            v,
            // "not recorded" is wider than a cell at 12 px: the same words at 10 px
            if v == "not recorded" {
                &M10
            } else {
                &kit::M12_16
            },
            theme::INK,
        );
    }
    let _ = S11_14;
}

/// Draws the full card (lanes, axis, selection) into `card`. Returns the lane to open, if any.
pub fn draw(ui: &mut Ui, card: Rect, view: &View, pu: &mut PageUi) -> Out {
    let ch = chart(view, pu, card.width() - 272.0);
    let mut out = Out { open: None };
    Card::default().show(ui, "session-timeline", card);
    let x = card.min.x + 22.0;
    let t = put(
        ui,
        x,
        card.min.y + 21.0,
        "Agent timeline",
        &kit::H3,
        theme::INK,
    );
    // the header names the period the axis shows (the whole session in "Cả phiên")
    let (s0, s1) = (ch.axis.start(), ch.axis.end());
    let sub = format!(
        "{} → {} · {}",
        kit::clock_hm(s0),
        kit::clock_hm(s1),
        kit::day_month(s0)
    );
    // the two toggles, on the right
    let seg2_w = seg_width(ui, &["Time", "Token"]);
    let seg1_w = seg_width(ui, &["Subagent", "Cả phiên"]);
    let seg2_x = card.max.x - 22.0 - seg2_w;
    let seg1_x = seg2_x - 16.0 - seg1_w;
    let sub_max = (seg1_x - 8.0 - (t.max.x + 8.0)).max(0.0);
    let sub_shown = if sub_max > 0.0 {
        kit::fit(ui, &sub, &theme::T_BODY_SM, sub_max)
    } else {
        String::new()
    };
    if !sub_shown.is_empty() {
        kit::plain(
            ui,
            egui::pos2(t.max.x + 8.0, card.min.y + 23.0),
            &sub_shown,
            &theme::T_BODY_SM,
            theme::INK,
        );
        if record::active() {
            record::push(
                Element::new(
                    "text",
                    r(
                        t.max.x + 8.0,
                        card.min.y + 23.0,
                        tw(ui, &sub_shown, &theme::T_BODY_SM),
                        theme::T_BODY_SM.line,
                    ),
                )
                .text(&sub)
                .font(
                    theme::T_BODY_SM.face.css_family(),
                    theme::T_BODY_SM.size,
                    theme::T_BODY_SM.face.weight(),
                ),
            );
        }
    }
    let dim = ch.no_subagents;
    if let Some(i) = kit::seg(
        ui,
        "focus",
        seg1_x,
        card.min.y + 15.0,
        &["Subagent", "Cả phiên"],
        usize::from(pu.whole && !dim),
        dim,
    ) {
        pu.whole = i == 1;
        pu.pristine = false;
    }
    if let Some(i) = kit::seg(
        ui,
        "scale",
        seg2_x,
        card.min.y + 15.0,
        &["Time", "Token"],
        usize::from(pu.token),
        false,
    ) {
        pu.token = i == 1;
        pu.pristine = false;
    }
    if ch.no_subagents && !pu.whole {
        // nothing to focus on: the axis already covers the whole session
    }
    let ax0 = card.min.x + 182.0;
    let ax1 = card.max.x - 90.0;
    let aw = ax1 - ax0;
    let rows_y = card.min.y + 65.0;
    // header line: the lane list and the axis labels
    let n_sub = ch.lanes.len();
    put(
        ui,
        x,
        card.min.y + 46.0,
        &format!("Agent ({n_sub}) · bấm để mở"),
        &S11_20_700,
        theme::INK_SECONDARY,
    );
    let head_right = if pu.token { "Thời lượng" } else { "Time" };
    kit::in_cell(
        ui,
        r(ax1, card.min.y + 50.0, 68.0, 16.0),
        head_right,
        &kit::S11_16,
        theme::INK,
        kit::Align::Right,
    );
    if pu.token {
        let ticks = token_ticks(ch.token_max);
        let ylab = card.min.y + 48.0;
        put(ui, ax0, ylab, "0", &M11, theme::INK);
        for t in &ticks {
            let tx = ax0 + aw * (*t as f32 / ch.token_max.max(1) as f32);
            let lab = tick_label(*t, ch.token_max);
            let w = tw(ui, &lab, &M11);
            put(ui, tx - w / 2.0, ylab, &lab, &M11, theme::INK);
        }
        put_r(
            ui,
            ax1,
            ylab,
            &if ch.token_max >= 1_000_000 {
                format!("{:.1}M", ch.token_max as f64 / 1e6)
            } else {
                tick_label(ch.token_max, ch.token_max)
            },
            &M11,
            theme::INK,
        );
    } else {
        axis_labels(ui, &ch.axis, ax0, aw, card.min.y + 48.0);
    }
    // lanes: clipped to the card; scrolled when there are more than fit
    let area_h = card.max.y - 20.0 - rows_y;
    let total_h = ch.lanes.len() as f32 * LANE_H;
    let max_scroll = (total_h - area_h).max(0.0);
    let area = r(x, rows_y, card.width() - 44.0, area_h);
    let hov = ui.input(|i| i.pointer.hover_pos());
    if let Some(p) = hov {
        if area.contains(p) {
            let d = ui.input(|i| i.smooth_scroll_delta.y);
            if d != 0.0 {
                pu.lane_scroll = (pu.lane_scroll - d).clamp(0.0, max_scroll);
            }
        }
    }
    pu.lane_scroll = pu.lane_scroll.clamp(0.0, max_scroll);
    let scroll = pu.lane_scroll;
    // the drag area: every lane, on the axis
    let chart_rect = r(ax0, rows_y, aw, area_h);
    let drag_id = Id::unique("timeline-drag");
    let resp = ui.interact(chart_rect, drag_id, Sense::click_and_drag());
    let to_axis = |px: f32| ((px - ax0) / aw).clamp(0.0, 1.0);
    if !pu.token {
        if resp.drag_started() {
            if let Some(p) = resp.interact_pointer_pos() {
                pu.drag = Some((to_axis(p.x), to_axis(p.x)));
            }
        }
        if resp.dragged() {
            if let (Some((s, _)), Some(p)) = (pu.drag, resp.interact_pointer_pos()) {
                pu.drag = Some((s, to_axis(p.x)));
            }
        }
        if resp.drag_stopped() {
            if let Some((s, e)) = pu.drag.take() {
                let (a, b) = (s.min(e), s.max(e));
                // a drag from right to left selects the same range; a zero-width one selects nothing
                if (b - a) * aw >= 3.0 {
                    pu.range = Some((ch.axis.t(a), ch.axis.t(b)));
                    pu.pristine = false;
                    pu.scroll = 0.0;
                }
            }
        }
        if resp.double_clicked() {
            pu.range = None;
            pu.drag = None;
            pu.pristine = false;
            pu.scroll = 0.0;
        }
    }
    // the lane under the pointer (the whole lane is the target), and the label click
    let hovered_lane: Option<usize> = hov.and_then(|p| {
        if p.x >= x
            && p.x <= card.max.x - 22.0
            && p.y >= rows_y
            && p.y < rows_y + area_h
            && pu.drag.is_none()
        {
            let i = ((p.y - rows_y + scroll) / LANE_H) as usize;
            (i < ch.lanes.len()).then_some(i)
        } else {
            None
        }
    });
    let fake = view.fake_hover.filter(|_| pu.fake_hover && hov.is_none());
    let hovered_lane = hovered_lane.or(fake.map(|f| f.0));
    // the lanes are painted inside the list's box: a half-scrolled lane must not cover the axis labels
    let old_clip = ui.clip_rect();
    ui.set_clip_rect(area.intersect(old_clip));
    for (i, l) in ch.lanes.iter().enumerate() {
        let y = rows_y + i as f32 * LANE_H - scroll;
        if y + LANE_H <= rows_y || y >= rows_y + area_h {
            continue; // virtual: a lane out of view is not drawn
        }
        let lane_rect = r(x, y, card.width() - 44.0, LANE_H);
        if hovered_lane == Some(i) {
            ui.painter()
                .rect_filled(lane_rect, 6.0, theme::LAVENDER_SOFT);
            if record::active() {
                record::push(
                    Element::new("row", lane_rect)
                        .fill(theme::LAVENDER_SOFT)
                        .radius(6.0),
                );
            }
        }
        draw_lane(
            ui,
            &ch,
            l,
            ch.no_subagents,
            x,
            y,
            ax0,
            aw,
            ax1,
            pu.token,
            pu.range,
        );
        let label = r(x, y, 160.0, LANE_H);
        if record::active() {
            record::push(Element::new("link", label));
        }
        let lr = ui.interact(label, Id::unique(("lane-label", i)), Sense::click());
        if lr.clicked() {
            out.open = Some(l.agent);
        }
        if lr.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    ui.set_clip_rect(old_clip);
    if ch.no_subagents {
        no_subagents_box(
            ui,
            r(x, rows_y + 31.0, card.width() - 44.0, 162.0),
            ch.session,
        );
    }
    // the break marks and the range band
    let band_top = rows_y + 1.0;
    let band_h = (n_sub as f32 * LANE_H).min(area_h) - 2.0;
    if !pu.token {
        for b in &ch.axis.breaks {
            let bx0 = ax0 + aw * b.x0;
            let bx1 = ax0 + aw * b.x1;
            let br = r(bx0, band_top, bx1 - bx0, band_h);
            hatch(
                ui,
                br,
                Color32::from_rgba_unmultiplied(0x4A, 0x44, 0x3F, 0x55),
                5.0,
            );
            dashed_rect(ui, br, 0.0, theme::INK_SECONDARY, 1.5, 4.0, 3.0);
            if record::active() {
                record::push(Element::new("box", br));
            }
            let lab = kit::dur(b.to - b.from).replace(" 00s", "").replace(' ', "");
            let lab = lab.trim_end_matches("00s").to_string();
            let bb = r(br.center().x - 13.0, band_top + 2.0, 26.0, 26.0);
            kit::composite(
                ui,
                bb,
                theme::BG_SURFACE,
                theme::BORDER_THIN,
                0.0,
                0.0,
                "box",
                &lab,
                &M9,
            );
            let w = tw(ui, &lab, &M9);
            kit::plain(
                ui,
                egui::pos2(bb.center().x - w / 2.0, bb.min.y + 1.0),
                &lab,
                &M9,
                theme::INK,
            );
        }
        let live = pu
            .drag
            .map(|(s, e)| (ch.axis.t(s.min(e)), ch.axis.t(s.max(e))));
        if let Some((ra, rb)) = live.or(pu.range) {
            let (xa, xb) = (ax0 + aw * ch.axis.x(ra), ax0 + aw * ch.axis.x(rb));
            band(ui, xa, xb, band_top, band_h, rb - ra, area_h);
        }
    }
    // the hover card, at the pointer
    if let Some(i) = hovered_lane {
        let lane = &ch.lanes[i];
        let pos = match (hov, fake) {
            (Some(p), _) => flip(ui, p),
            (None, Some(f)) => egui::pos2(f.1, f.2),
            _ => return out,
        };
        let id = Id::unique("hover-card");
        egui::Area::new(id)
            .order(egui::Order::Tooltip)
            .fixed_pos(pos)
            .interactable(false)
            .show(ui.ctx(), |ui| {
                hover_card(ui, view, &ch, lane, pu.token, pos);
            });
    }
    out
}

/// The empty state under the lone `main` lane: a dashed box that says there is no subagent.
fn no_subagents_box(ui: &Ui, rect: Rect, session: (i64, i64)) {
    dashed_rect(ui, rect, 12.0, theme::INK_SECONDARY, 2.0, 6.0, 4.0);
    if record::active() {
        record::push(Element::new("box", rect).border(2.0).radius(12.0));
    }
    icon::draw(
        ui,
        r(rect.min.x + 108.63, rect.min.y + 61.0, 40.0, 40.0),
        "flower",
    );
    put(
        ui,
        rect.min.x + 160.63,
        rect.min.y + 59.0,
        "Phiên này không có subagent",
        &theme::T_H3,
        theme::INK,
    );
    let sub = format!(
        "Chỉ có main chạy. Timeline hiện cả phiên, {} → {}.",
        kit::clock_hm(session.0),
        kit::clock_hm(session.1)
    );
    put(
        ui,
        rect.min.x + 160.63,
        rect.min.y + 83.0,
        &sub,
        &theme::T_BODY_SM,
        theme::INK,
    );
}

/// A token amount in the unit of the axis: millions with two decimals when the axis reaches 1M, else k.
fn amount(n: u64, axis_max: u64) -> String {
    if axis_max >= 1_000_000 || n >= 1_000_000 {
        kit::mil(n)
    } else {
        // the same unit and case as the ticks of the axis
        tick_label(n, axis_max)
    }
}

/// The label of a Token tick: whole millions as `2M`, half and tenth ones as `0.5M`.
pub fn tick_label(t: u64, max: u64) -> String {
    // one unit for the whole axis, chosen by its end
    if max >= 1_000_000 {
        if t.is_multiple_of(1_000_000) {
            format!("{}M", t / 1_000_000)
        } else {
            let s = format!("{:.2}", t as f64 / 1e6);
            format!("{}M", s.trim_end_matches('0').trim_end_matches('.'))
        }
    } else if max >= 1_000 {
        let s = format!("{:.1}", t as f64 / 1e3);
        format!("{}k", s.trim_end_matches('0').trim_end_matches('.'))
    } else {
        t.to_string()
    }
}

/// Where the hover card goes for a pointer at `p`: right and below it, flipped at the window edges.
pub fn flip(ui: &Ui, p: Pos2) -> Pos2 {
    let screen = ui.ctx().content_rect();
    let mut x = p.x + 12.0;
    let mut y = p.y + 14.0;
    if x + HCARD_W + 4.0 > screen.max.x {
        x = p.x - 12.0 - HCARD_W;
    }
    if y + HCARD_H + 4.0 > screen.max.y {
        y = p.y - 14.0 - HCARD_H;
    }
    egui::pos2(x.max(screen.min.x), y.max(screen.min.y))
}

/// The width of a segmented toggle with these labels.
fn seg_width(ui: &Ui, labels: &[&str]) -> f32 {
    labels
        .iter()
        .map(|l| tw(ui, l, &theme::T_SEG) + 28.0)
        .sum::<f32>()
        + 2.0 * (labels.len() as f32 - 1.0)
        + 4.0
}

/// The clock labels above a Time axis: both ends, and the middle or round steps when it has breaks.
fn axis_labels(ui: &Ui, axis: &Axis, ax0: f32, aw: f32, y: f32) {
    let (start, end) = (axis.start(), axis.end());
    let mut marks: Vec<(f32, String)> = vec![(0.0, kit::clock_hm(start))];
    if axis.breaks.is_empty() {
        marks.push((0.5, kit::clock_hm(start + (end - start) / 2)));
    } else {
        let total = (end - start).max(1);
        let step = [5, 10, 15, 20, 30, 60, 120]
            .iter()
            .map(|m| *m as i64 * 60_000)
            .find(|s| total / s <= 8)
            .unwrap_or(240 * 60_000);
        let mut t = start + step;
        while t < end {
            let inside = axis.breaks.iter().find(|b| t > b.from && t < b.to);
            match inside {
                None => marks.push((axis.x(t), kit::clock_hm(t))),
                Some(b) if b.to - t <= step / 4 => marks.push((axis.x(b.to), kit::clock_hm(t))),
                Some(_) => {}
            }
            t += step;
        }
    }
    marks.push((1.0, kit::clock_hm(end)));
    let mut last_right = f32::MIN;
    let n = marks.len();
    let end_x = marks
        .last()
        .map(|(_, lab)| ax0 + aw - tw(ui, lab, &M11))
        .unwrap_or(ax0 + aw);
    for (i, (f, lab)) in marks.into_iter().enumerate() {
        let w = tw(ui, &lab, &M11);
        let x = if i == 0 {
            ax0
        } else if i == n - 1 {
            ax0 + aw - w
        } else {
            ax0 + aw * f - w / 2.0
        };
        if i != n - 1 && (x < last_right + 6.0 || (i > 0 && x + w > end_x - 6.0)) {
            continue;
        }
        let bold = i == 0 || i == n - 1;
        kit::put_wt(
            ui,
            x,
            y,
            &lab,
            &M11,
            theme::INK,
            if bold { 700 } else { 500 },
            Some(33.0),
        );
        last_right = x + w;
    }
}

/// The selection band: a tinted column with dashed edges, two handles and its length.
fn band(ui: &Ui, xa: f32, xb: f32, top: f32, h: f32, ms: i64, _area: f32) {
    let br = r(xa, top, (xb - xa).max(2.0), h);
    ui.painter().rect_filled(
        br,
        0.0,
        Color32::from_rgba_unmultiplied(0x8B, 0x72, 0xFF, 0x26),
    );
    for ex in [br.min.x, br.max.x] {
        let mut y = br.min.y;
        while y < br.max.y {
            ui.painter().line_segment(
                [egui::pos2(ex, y), egui::pos2(ex, (y + 4.0).min(br.max.y))],
                egui::Stroke::new(2.0, theme::INK),
            );
            y += 7.0;
        }
    }
    if record::active() {
        record::push(Element::new("box", br).fill(theme::LAVENDER));
    }
    for hx in [br.min.x - 4.0, br.max.x - 4.0] {
        let hr = r(hx, br.center().y - 11.0, 8.0, 22.0);
        boxed(ui, hr, theme::LAVENDER, 2.0, 4.0, 0.0, "box");
    }
    let lab = kit::dur(ms).replace(" 00s", "");
    let lab = lab.trim().to_string();
    let lw = tw(ui, &lab, &M10);
    kit::put_wt(
        ui,
        br.center().x - lw / 2.0,
        br.max.y - 25.0,
        &lab,
        &M10,
        theme::INK,
        700,
        Some(br.width() - 2.0),
    );
}

/// One lane: icon, dot, name, the bar (or line for main) and the duration.
#[allow(clippy::too_many_arguments)]
fn draw_lane(
    ui: &Ui,
    ch: &Chart,
    l: &Lane,
    alone: bool,
    x: f32,
    y: f32,
    ax0: f32,
    aw: f32,
    ax1: f32,
    token: bool,
    range: Option<(i64, i64)>,
) {
    icon::draw(ui, r(x, y + 3.0, 18.0, 18.0), l.icon);
    let dot_col = if l.failed {
        theme::CORAL
    } else if l.running || l.main {
        theme::LAVENDER
    } else {
        theme::MINT
    };
    let nx = if alone {
        x + 24.0
    } else {
        kit::dot(ui, egui::pos2(x + 28.0, y + 12.0), 8.0, dot_col);
        x + 38.0
    };
    let name = kit::fit(ui, &l.name, &M12, 122.0);
    kit::plain(ui, egui::pos2(nx, y), &name, &M12, theme::INK);
    if record::active() {
        let wide = tw(ui, &name, &M12).max(tw(ui, &l.name, &M12).min(122.0));
        record::push(
            Element::new("text", r(nx, y, wide, 24.0))
                .text(&l.name)
                .font("JetBrains Mono", 12.0, 500),
        );
    }
    kit::in_cell(
        ui,
        r(ax1, y, 68.0, 24.0),
        &lane_dur(l),
        &M12,
        theme::INK,
        kit::Align::Right,
    );
    let faded = |c: Color32, inside: bool| if inside { c } else { c.gamma_multiply(0.35) };
    if token {
        draw_token_bar(ui, ch, l, y, ax0, aw);
        return;
    }
    let Some((a, b)) = l.span else { return };
    let xa = ax0 + aw * ch.axis.x(a);
    let xb = ax0 + aw * ch.axis.x(b);
    if l.main {
        let line = r(ax0, y + 10.0, aw, 5.0);
        boxed(
            ui,
            line,
            theme::LAVENDER,
            theme::BORDER_THIN,
            3.0,
            0.0,
            "box",
        );
        kit::tri(
            ui,
            '◂',
            egui::pos2(ax0 + 1.0, y + 18.0),
            4.5,
            theme::INK,
            Some(r(ax0 - 2.0, y + 4.0, 5.3, 24.0)),
            ("Be Vietnam Pro", 11.0, 400),
        );
        kit::tri(
            ui,
            '▸',
            egui::pos2(ax1 - 1.5, y + 18.0),
            4.5,
            theme::INK,
            Some(r(ax1 - 3.3, y + 4.0, 5.3, 24.0)),
            ("Be Vietnam Pro", 11.0, 400),
        );
        return;
    }
    let w = (xb - xa).max(5.0);
    let bar = r(xa, y + 5.0, w, 14.0);
    let inside = range.is_none_or(|(ra, rb)| a <= rb && b >= ra);
    crate::widgets::paint_box(ui, bar, faded(bar_color(l), inside), 2.0, 6.0, 2.0);
    if record::active() {
        record::push(
            Element::new("box", bar)
                .fill(bar_color(l))
                .border(2.0)
                .radius(6.0),
        );
    }
    if l.running {
        let c = egui::pos2(bar.max.x + 7.0, y + 12.0);
        kit::dot(ui, c, 10.0, theme::LAVENDER);
    }
}

/// A bar of the Token scale: starts at the left, as wide as its tokens, 12 px at least (hatched).
fn draw_token_bar(ui: &Ui, ch: &Chart, l: &Lane, y: f32, ax0: f32, aw: f32) {
    if l.main {
        // outside the scale: a dashed line with its label
        let ly = y + 14.0;
        let mut x = ax0;
        while x < ax0 + aw {
            ui.painter().line_segment(
                [egui::pos2(x, ly), egui::pos2((x + 6.0).min(ax0 + aw), ly)],
                egui::Stroke::new(2.0, theme::INK),
            );
            x += 10.0;
        }
        if record::active() {
            record::push(Element::new("box", r(ax0, y + 13.0, aw, 2.0)).border(2.0));
        }
        let label = format!(
            "main · {} token · ngoài thang đo",
            amount(l.tokens, ch.token_max)
        );
        let w = tw(ui, &label, &M11) + 14.0;
        let br = r(ax0 + 8.0, y + 4.0, w, 17.0);
        kit::composite(
            ui,
            br,
            theme::BG_SURFACE,
            theme::BORDER_THIN,
            6.0,
            0.0,
            "box",
            &label,
            &M11,
        );
        kit::plain(
            ui,
            egui::pos2(br.min.x + 7.0, br.min.y - 3.5),
            &label,
            &M11,
            theme::INK,
        );
        return;
    }
    let max = ch.token_max.max(1) as f32;
    let raw = aw * (l.tokens as f32 / max);
    let w = raw.max(MIN_BAR);
    let bar = r(ax0, y + 4.0, w, 18.0);
    boxed(ui, bar, bar_color(l), 2.0, 6.0, 0.0, "box");
    if raw < MIN_BAR {
        hatch(ui, bar.shrink(2.0), theme::INK, 4.0);
    }
    let fig = if l.known {
        amount(l.tokens, ch.token_max)
    } else {
        "not recorded".to_string()
    };
    let fw = tw(ui, &fig, &M11);
    let fx = if bar.width() >= 2.0 * fw + 24.0 {
        bar.max.x - fw - 8.0
    } else {
        bar.max.x + 8.0
    };
    kit::plain(ui, egui::pos2(fx, y + 1.0), &fig, &M11, theme::INK);
    if record::active() {
        record::push(
            Element::new("text", r(fx, y + 5.0, fw, 16.0))
                .text(&fig)
                .font("JetBrains Mono", 11.0, 700),
        );
    }
}

/// The compact strip of the log-focus layout: lanes as thin bars on one shared axis.
pub fn draw_strip(ui: &mut Ui, card: Rect, view: &View, pu: &mut PageUi) {
    let ch = chart(view, pu, card.width() - 396.0);
    Card::default().show(ui, "session-timeline", card);
    let x = card.min.x + 22.0;
    put(
        ui,
        x,
        card.min.y + 15.0,
        "Agent timeline",
        &kit::H3,
        theme::INK,
    );
    let (s0, s1) = (ch.axis.start(), ch.axis.end());
    let sub = format!(
        "{} → {} · {} agents",
        kit::clock_hm(s0),
        kit::clock_hm(s1),
        ch.lanes.len()
    );
    put(ui, x, card.min.y + 39.0, &sub, &kit::S12_20, theme::INK);
    let seg_w = seg_width(ui, &["Time", "Token"]);
    if let Some(i) = kit::seg(
        ui,
        "scale",
        card.max.x - 22.0 - seg_w,
        card.min.y + 19.0,
        &["Time", "Token"],
        usize::from(pu.token),
        false,
    ) {
        pu.token = i == 1;
        pu.pristine = false;
    }
    let ax0 = card.min.x + 208.0;
    let aw = card.width() - 208.0 - 188.0;
    let top = card.min.y + 22.0;
    let chart_rect = r(ax0, top, aw, 30.0);
    let resp = ui.interact(
        chart_rect,
        Id::unique("strip-drag"),
        Sense::click_and_drag(),
    );
    let to_axis = |px: f32| ((px - ax0) / aw).clamp(0.0, 1.0);
    if resp.drag_started() {
        if let Some(p) = resp.interact_pointer_pos() {
            pu.drag = Some((to_axis(p.x), to_axis(p.x)));
        }
    }
    if resp.dragged() {
        if let (Some((s, _)), Some(p)) = (pu.drag, resp.interact_pointer_pos()) {
            pu.drag = Some((s, to_axis(p.x)));
        }
    }
    if resp.drag_stopped() {
        if let Some((s, e)) = pu.drag.take() {
            let (a, b) = (s.min(e), s.max(e));
            if (b - a) * aw >= 3.0 {
                pu.range = Some((ch.axis.t(a), ch.axis.t(b)));
                pu.pristine = false;
            }
        }
    }
    if resp.double_clicked() {
        pu.range = None;
        pu.pristine = false;
    }
    // main as a thin line
    if !pu.token {
        let line = r(ax0, top + 1.0, aw, 3.0);
        boxed(
            ui,
            line,
            theme::LAVENDER,
            theme::BORDER_THIN,
            2.0,
            0.0,
            "box",
        );
    }
    // subagents in three rows, one after the other (lane 1 in row 0, lane 2 in row 1, ...)
    for (k, l) in ch.lanes.iter().skip(1).enumerate() {
        let Some((a, b)) = l.span else { continue };
        let (bx0, bw) = (ax0, aw);
        let (xa, xb) = (bx0 + bw * ch.axis.x(a), bx0 + bw * ch.axis.x(b));
        let xb = xb.max(xa + 6.0);
        let bar = r(xa, top + 4.0 + 8.0 * (k % 3) as f32, xb - xa, 6.0);
        boxed(ui, bar, bar_color(l), 1.0, 3.0, 0.0, "box");
    }
    for b in &ch.axis.breaks {
        let br = r(ax0 + aw * b.x0, top, aw * (b.x1 - b.x0), 30.0);
        if record::active() {
            record::push(Element::new("box", br));
        }
        hatch(
            ui,
            br,
            Color32::from_rgba_unmultiplied(0x4A, 0x44, 0x3F, 0x55),
            5.0,
        );
        dashed_rect(ui, br, 0.0, theme::INK_SECONDARY, 1.5, 4.0, 3.0);
    }
    let live = pu
        .drag
        .map(|(s, e)| (ch.axis.t(s.min(e)), ch.axis.t(s.max(e))));
    if let Some((ra, rb)) = live.or(pu.range) {
        let (xa, xb) = (ax0 + aw * ch.axis.x(ra), ax0 + aw * ch.axis.x(rb));
        let br = r(xa, top, (xb - xa).max(2.0), 30.0);
        ui.painter().rect_filled(
            br,
            0.0,
            Color32::from_rgba_unmultiplied(0x8B, 0x72, 0xFF, 0x26),
        );
        if record::active() {
            record::push(Element::new("box", br).fill(theme::LAVENDER));
        }
        for ex in [br.min.x, br.max.x] {
            ui.painter().line_segment(
                [egui::pos2(ex, br.min.y), egui::pos2(ex, br.max.y)],
                egui::Stroke::new(2.0, theme::INK),
            );
        }
        for hx in [br.min.x - 4.0, br.max.x - 4.0] {
            boxed(
                ui,
                r(hx, br.center().y - 11.0, 8.0, 22.0),
                theme::LAVENDER,
                2.0,
                4.0,
                0.0,
                "box",
            );
        }
    }
    let _ = text::width;
}

#[cfg(test)]
mod tests {
    use super::tick_label;

    #[test]
    fn amounts_follow_the_unit_of_the_axis() {
        assert_eq!(super::amount(270_000, 28_400_000), "0.27M");
        assert_eq!(super::amount(8_000, 12_100), "8k");
        assert_eq!(super::amount(12_100, 12_100), "12.1k");
        assert_eq!(super::amount(40, 900), "40");
        assert_eq!(super::amount(2_500_000, 12_100), "2.50M");
    }

    #[test]
    fn token_tick_labels_use_one_unit_and_are_never_zero() {
        assert_eq!(tick_label(500_000, 1_200_000), "0.5M");
        assert_eq!(tick_label(1_000_000, 1_200_000), "1M");
        assert_eq!(tick_label(20_000_000, 40_000_000), "20M");
        assert_eq!(tick_label(5_000, 9_000), "5k");
        assert_eq!(tick_label(1_500, 3_000), "1.5k");
        // 120 000 tokens: every tick in k, none "0.1M" beside "50k"
        let labels: Vec<String> = kit_usage::session_view::token_ticks(120_000)
            .iter()
            .map(|t| tick_label(*t, 120_000))
            .collect();
        assert!(labels.iter().all(|l| l.ends_with('k')), "{labels:?}");
        for max in [3_000u64, 9_000, 850_000, 1_200_000, 2_000_000, 7_500_000] {
            for t in kit_usage::session_view::token_ticks(max) {
                let l = tick_label(t, max);
                assert!(
                    l != "0M" && l != "0k" && l != "0.01M",
                    "max {max} tick {t}: {l}"
                );
            }
        }
    }
}
