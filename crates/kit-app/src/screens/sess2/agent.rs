//! The Agent page (boards Agent and AgentIdle): one agent in full: tokens and cost, calls per tool,
//! an activity strip, what it used, and the log locked to it.

use super::kit::{self, boxed, dashed_rect, put, put_r, r, tw, M11, M12, S11_14, S12_20};
use super::logcard::{self, Cfg};
use super::{counts, hits, tools, PageUi, View};
use crate::screens::sessions::{self, style, Page};
use crate::state::State;
use crate::theme::{self, Face};
use crate::widgets::card::Card;
use crate::widgets::record::{self, Element};
use crate::widgets::{header, icon};
use egui::{Color32, Id, Rect, Sense, Ui};
use kit_usage::session_log::{AgentState, Level};
use kit_usage::session_view::Key;

/// One stat tile: label, big number, small line, fill.
fn tile(ui: &mut Ui, rect: Rect, id: usize, fill: Color32, label: &str, big: &str, sub: &str) {
    Card::default()
        .fill(fill)
        .show(ui, ("agent-tile", id), rect);
    let w = rect.width() - 36.0;
    kit::in_cell(
        ui,
        r(rect.min.x + 18.0, rect.min.y + 14.0, w, 20.0),
        label,
        &kit::S13_20_600,
        theme::INK,
        kit::Align::Left,
    );
    kit::in_cell(
        ui,
        r(rect.min.x + 18.0, rect.min.y + 34.0, w, 30.0),
        big,
        &kit::NUM26,
        theme::INK,
        kit::Align::Left,
    );
    kit::in_cell(
        ui,
        r(rect.min.x + 18.0, rect.min.y + 64.0, w, 14.0),
        sub,
        &S11_14,
        theme::INK,
        kit::Align::Left,
    );
}

/// Draws the Agent page for agent `ai` of the view, in `content`.
pub fn draw(ui: &mut Ui, st: &mut State, p: &Page, view: &View, ai: usize, pu: &mut PageUi) {
    let a = view.log.agents[ai].clone();
    // a very long name (200 characters) must not push the pills off the window
    let name = cut_title(&a.name);
    // the title and its pills
    crumb(ui, st, p, view, ai);
    let title = header::draw(ui, egui::pos2(p.x0, p.cy + 57.0), &name, None);
    let (label, soft, dotc) = match a.state {
        AgentState::Running => ("Đang chạy", theme::LAVENDER_SOFT, theme::LAVENDER),
        AgentState::Done => ("Xong", theme::MINT_SOFT, theme::MINT),
        AgentState::Missing => ("Thiếu file", theme::CORAL_SOFT, theme::CORAL),
        AgentState::CutOff => ("Cắt dở", theme::BUTTER_SOFT, theme::BUTTER),
    };
    let sp = crate::widgets::tag::Tag::new(label, soft)
        .dot(dotc)
        .size(30.0, 12.0, theme::T_PILL);
    let sr = sp.draw(ui, egui::pos2(title.max.x + 12.0, title.min.y + 4.0));
    let id8: String = a.id.chars().take(8).collect();
    let tagtxt = if a.seq == 0 {
        "main".to_string()
    } else {
        format!("#{:02} · {id8}", a.seq)
    };
    let mst = style(Face::Mono500, 12.0, 16.0);
    let t2w = kit::tw(ui, &tagtxt, &mst) + 28.0;
    let tr2 = r(sr.max.x + 12.0, title.min.y + 4.0, t2w, 30.0);
    kit::composite_wt(
        ui,
        tr2,
        theme::BG_MUTED,
        theme::BORDER_THIN,
        9999.0,
        0.0,
        "pill",
        &tagtxt,
        &mst,
        600,
    );
    kit::plain(
        ui,
        egui::pos2(tr2.min.x + 14.0, tr2.min.y + 7.0),
        &tagtxt,
        &mst,
        theme::INK,
    );
    if let Some(m) = &a.model {
        crate::widgets::tag::Tag::new(m, theme::BG_MUTED)
            .size(30.0, 12.0, theme::T_PILL)
            .draw(ui, egui::pos2(tr2.max.x + 12.0, title.min.y + 4.0));
    }
    let when = match a.span {
        Some((s, e)) => {
            if a.state == AgentState::Running {
                format!(
                    "{} → đang chạy · {}",
                    kit::clock(s),
                    kit::dur(view.now_ms.max(e) - s)
                )
            } else {
                format!(
                    "{} → {} · {}",
                    kit::clock(s),
                    kit::clock(e),
                    kit::dur(e - s)
                )
            }
        }
        None => "chưa có sự kiện".to_string(),
    };
    put_r(ui, p.x0 + p.w, p.cy + 64.0, &when, &kit::M13_24, theme::INK);
    // the five tiles
    let tw5 = (p.w - 64.0) / 5.0;
    let ty = p.cy + 107.0;
    let t = a.totals();
    let cost = view.cost(ai);
    let running = a.state == AgentState::Running;
    let cost_big = cost
        .map(|c| format!("~{}", sessions::fmt_usd(c)))
        .unwrap_or_else(|| "not recorded".into());
    let cost_sub = if cost.is_none() {
        "chưa có giá cho model này".to_string()
    } else if running {
        format!("đang tăng, tổng {}", kit::mil(a.total_tokens()))
    } else {
        format!("tổng {} tokens", kit::mil(a.total_tokens()))
    };
    // an agent whose file is missing has no counts: say so, never 0
    let known = a.state != AgentState::Missing;
    let nr = || "not recorded".to_string();
    let data = [
        (
            theme::BG_SURFACE,
            "Input",
            if known { kit::tok(t.input) } else { nr() },
            "token mới gửi lên".to_string(),
        ),
        (
            theme::BG_SURFACE,
            "Output",
            if known { kit::tok(t.output) } else { nr() },
            "token model viết".to_string(),
        ),
        (
            theme::MINT,
            "Cache read",
            if known { kit::mil(t.cache_read) } else { nr() },
            "đọc lại từ cache".to_string(),
        ),
        (
            theme::BLUSH,
            "Cache write",
            if known {
                kit::tok(t.cache_write())
            } else {
                nr()
            },
            "ghi vào cache".to_string(),
        ),
        (theme::BUTTER, "Chi phí ước tính", cost_big, cost_sub),
    ];
    for (i, (fill, l, big, sub)) in data.iter().enumerate() {
        tile(
            ui,
            r(p.x0 + i as f32 * (tw5 + 16.0), ty, tw5, 92.0),
            i,
            *fill,
            l,
            big,
            sub,
        );
    }
    // the three cards
    let cy = p.cy + 211.0;
    let w1 = (p.w - 32.0) * 375.0 / 1124.0;
    let w3 = (p.w - 32.0) * 277.0 / 1124.0;
    let w2 = p.w - 32.0 - w1 - w3;
    let c1 = r(p.x0, cy, w1, 190.0);
    let c2 = r(p.x0 + w1 + 16.0, cy, w2, 190.0);
    let c3 = r(p.x0 + w1 + w2 + 32.0, cy, w3, 190.0);
    if let Some(pick) = tool_calls(ui, c1, view, ai) {
        let q = pu.query.with_term(Key::Tool, &pick);
        pu.set_query(q);
    }
    activity(ui, c2, view, ai, pu);
    used(ui, c3, view, ai);
    // the log, locked to this agent
    let lc = r(
        p.x0,
        p.cy + 413.0,
        p.w,
        (p.bottom - (p.cy + 413.0)).max(200.0),
    );
    let hl = hits(ui.ctx(), view, pu, Some(ai));
    let c = counts(view, pu, &hl, Some(ai));
    let cap = logcard::caption(view, pu, &hl, &c, Some(&a.key), false);
    logcard::draw(
        ui,
        lc,
        view,
        pu,
        &Cfg {
            lock: Some(ai),
            caption: cap,
            scope: "agent",
        },
    );
    let _ = st;
}

/// The "Tool calls" card: a bar per tool; a click filters the log.
fn tool_calls(ui: &mut Ui, card: Rect, view: &View, ai: usize) -> Option<String> {
    Card::default().show(ui, "agent-toolcalls", card);
    let a = &view.log.agents[ai];
    let u = view.log.used(Some(ai));
    let _ = a;
    let all: Vec<(String, u64, u64)> = u.tools.clone();
    let calls: u64 = all.iter().map(|x| x.1).sum();
    let errs: u64 = all.iter().map(|x| x.2).sum();
    let t = put(
        ui,
        card.min.x + 22.0,
        card.min.y + 18.0,
        "Tool calls",
        &kit::H3,
        theme::INK,
    );
    let sub = if a.state == AgentState::Missing {
        "not recorded".to_string()
    } else if calls == 0 {
        "0 lần".to_string()
    } else {
        format!("{calls} lần · {errs} lỗi · bấm để lọc log")
    };
    put(
        ui,
        t.max.x + 8.0,
        card.min.y + 22.0,
        &sub,
        &S12_20,
        theme::INK,
    );
    if all.is_empty() {
        let b = r(
            card.min.x + 22.0,
            card.min.y + 48.0,
            card.width() - 44.3,
            124.0,
        );
        dashed_rect(ui, b, 12.0, theme::INK_SECONDARY, 2.0, 7.0, 5.0);
        if record::active() {
            record::push(Element::new("box", b).border(2.0).radius(12.0));
        }
        icon::draw(ui, r(b.min.x + 52.2, b.min.y + 42.0, 40.0, 40.0), "flower");
        let title = style(Face::Display600, 16.0, 24.0);
        kit::in_box(
            ui,
            r(b.min.x + 102.2, b.min.y + 40.0, 176.2, 24.0),
            egui::pos2(b.min.x + 102.2, b.min.y + 40.0),
            "Chưa gọi tool nào",
            &title,
            theme::INK,
        );
        kit::in_box(
            ui,
            r(b.min.x + 102.2, b.min.y + 64.0, 176.2, 20.0),
            egui::pos2(b.min.x + 102.2, b.min.y + 64.0),
            "Agent mới chỉ suy nghĩ và viết.",
            &style(Face::Sans400, 12.0, 20.0),
            theme::INK,
        );
        return None;
    }
    let max = all.iter().map(|x| x.1).max().unwrap_or(1).max(1) as f32;
    let mut picked = None;
    for (i, (n, c, e)) in all.iter().take(6).enumerate() {
        let y = card.min.y + 53.0 + 22.0 * i as f32;
        let row = r(card.min.x + 14.0, y - 5.0, card.width() - 28.0, 22.0);
        let resp = ui.interact(row, Id::unique(("agent-tool", i)), Sense::click());
        if resp.hovered() {
            ui.painter()
                .rect_filled(row, 4.0, theme::BG_MUTED.gamma_multiply(0.5));
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            picked = Some(n.clone());
        }
        let nm = kit::fit(ui, n, &M12, 74.0);
        kit::plain(
            ui,
            egui::pos2(card.min.x + 22.0, y - 6.0),
            &nm,
            &M12,
            theme::INK,
        );
        if record::active() {
            record::push(
                Element::new("text", r(card.min.x + 22.0, y - 6.0, 70.0, 24.0))
                    .text(n)
                    .font("JetBrains Mono", 12.0, 500),
            );
        }
        let tr = r(card.min.x + 100.0, y, card.width() - 194.0, 12.0);
        boxed(
            ui,
            tr,
            theme::BG_SURFACE,
            theme::BORDER_THIN,
            9999.0,
            0.0,
            "box",
        );
        let fw = (tr.width() - 2.0) * (*c as f32 / max);
        let fr = r(tr.min.x + 1.0, tr.min.y + 1.0, fw.max(4.0), 10.0);
        ui.painter().rect_filled(fr, 5.0, theme::MINT);
        if record::active() {
            record::push(Element::new("box", fr).fill(theme::MINT));
        }
        kit::in_cell(
            ui,
            r(
                card.min.x + 289.0 * card.width() / 375.0,
                y - 6.0,
                26.0,
                24.0,
            ),
            &c.to_string(),
            &M12,
            theme::INK,
            kit::Align::Left,
        );
        if *e > 0 {
            let lab = format!("⚠{e}");
            let w = crate::widgets::glyph::width(ui, &lab, &kit::S10_16_600) + 14.0;
            let pr = r(card.max.x - 22.0 - w - 4.0, y - 3.0, w, 18.0);
            kit::composite(
                ui,
                pr,
                theme::CORAL,
                theme::BORDER_THIN,
                9999.0,
                0.0,
                "pill",
                &lab,
                &kit::S10_16_600,
            );
            crate::screens::sessions::silent(|| {
                crate::widgets::glyph::label(
                    ui,
                    egui::pos2(pr.min.x + 7.0, pr.min.y + 1.0),
                    &lab,
                    &kit::S10_16_600,
                    theme::INK,
                )
            });
        }
    }
    picked
}

/// The activity strip: a tick per event in three rows, drag to select a range.
fn activity(ui: &mut Ui, card: Rect, view: &View, ai: usize, pu: &mut PageUi) {
    Card::default().show(ui, "agent-activity", card);
    let a = &view.log.agents[ai];
    let running = a.state == AgentState::Running;
    let t = put(
        ui,
        card.min.x + 22.0,
        card.min.y + 18.0,
        "Activity timeline",
        &kit::H3,
        theme::INK,
    );
    let hint = if running {
        "đang chạy: vạch mới thêm vào bên phải"
    } else {
        "mỗi vạch là một sự kiện · kéo để chọn khoảng"
    };
    put(
        ui,
        t.max.x + 8.0,
        card.min.y + 22.0,
        hint,
        &S12_20,
        theme::INK,
    );
    let labels = ["Suy nghĩ · text", "Tool", "Lỗi"];
    let x0 = card.min.x + 105.1;
    let x1 = card.max.x - 44.7;
    let w = x1 - x0;
    let (s, e) = a.span.unwrap_or((0, 1));
    // an agent with no events has no times: a dash, not 00:00:00
    let has_span = a.span.is_some();
    let clock = |t: i64| {
        if has_span {
            kit::clock(t)
        } else {
            "–".to_string()
        }
    };
    let e = if running { e.max(view.now_ms) } else { e };
    let span = (e - s).max(1) as f32;
    for (i, l) in labels.iter().enumerate() {
        let y = card.min.y + 51.0 + 26.0 * i as f32;
        put(ui, card.min.x + 22.0, y, l, &S12_20, theme::INK);
        let ly = y + 12.0;
        let mut x = x0;
        while x < x1 {
            ui.painter().line_segment(
                [egui::pos2(x, ly), egui::pos2((x + 3.0).min(x1), ly)],
                egui::Stroke::new(1.0, theme::INK_SECONDARY),
            );
            x += 6.0;
        }
    }
    // every event of the agent counts here, the internal ones too: the strip shows what happened
    // (one stroke per row and pixel column: a big session has tens of thousands of events)
    let mut drawn: std::collections::HashSet<(usize, i32)> = std::collections::HashSet::new();
    for ev in view.log.events.iter().filter(|ev| ev.agent == ai) {
        let row = match (ev.level, ev.kind.as_str()) {
            (Level::Error, _) => 2,
            (_, "thinking") | (_, "assistant") => 0,
            (_, "tool_use") => 1,
            _ => continue,
        };
        let col = [theme::LAVENDER, theme::MINT, theme::CORAL][row];
        let x = x0 + w * ((ev.ts - s) as f32 / span).clamp(0.0, 1.0);
        if !drawn.insert((row, x.round() as i32)) {
            continue;
        }
        let y = card.min.y + 51.0 + 26.0 * row as f32 + 2.0;
        boxed(ui, r(x - 2.5, y, 5.0, 16.0), col, 1.0, 3.0, 0.0, "box");
    }
    if running {
        kit::dot(
            ui,
            egui::pos2(x1 + 1.0, card.min.y + 55.0),
            10.0,
            theme::LAVENDER,
        );
    }
    // time labels
    let ly = card.min.y + 130.0;
    kit::in_box(
        ui,
        r(x0 - 0.4, ly, 52.8, 24.0),
        egui::pos2(x0, ly),
        &clock(s),
        &M11,
        theme::INK,
    );
    let mid_t = s + (e - s) / 2;
    let mid = clock(if e - s >= 300_000 {
        (mid_t + 30_000) / 60_000 * 60_000
    } else {
        mid_t
    });
    kit::in_box(
        ui,
        r(x0 + w / 2.0 - 26.4, ly, 52.8, 24.0),
        egui::pos2(x0 + w / 2.0 - tw(ui, &mid, &M11) / 2.0, ly),
        &mid,
        &M11,
        theme::INK,
    );
    let endl = if running {
        format!("nay {}", clock(e))
    } else {
        clock(e)
    };
    let ew = if running { 79.2 } else { 52.8 };
    kit::in_box(
        ui,
        r(x1 - ew, ly, ew, 24.0),
        egui::pos2(x1 - tw(ui, &endl, &M11), ly),
        &endl,
        &M11,
        theme::INK,
    );
    // drag to select a range
    let area = r(x0, card.min.y + 48.0, w, 80.0);
    let resp = ui.interact(area, Id::unique("agent-drag"), Sense::click_and_drag());
    let to_t = |px: f32| s + (((px - x0) / w).clamp(0.0, 1.0) * span) as i64;
    if resp.drag_started() {
        if let Some(pp) = resp.interact_pointer_pos() {
            pu.drag = Some((
                ((pp.x - x0) / w).clamp(0.0, 1.0),
                ((pp.x - x0) / w).clamp(0.0, 1.0),
            ));
        }
    }
    if resp.dragged() {
        if let (Some((a0, _)), Some(pp)) = (pu.drag, resp.interact_pointer_pos()) {
            pu.drag = Some((a0, ((pp.x - x0) / w).clamp(0.0, 1.0)));
        }
    }
    if resp.drag_stopped() {
        if let Some((a0, b0)) = pu.drag.take() {
            let (lo, hi) = (a0.min(b0), a0.max(b0));
            if (hi - lo) * w >= 3.0 {
                pu.range = Some((to_t(x0 + lo * w), to_t(x0 + hi * w)));
                pu.pristine = false;
            }
        }
    }
    if resp.double_clicked() {
        pu.range = None;
        pu.pristine = false;
    }
    let live = pu
        .drag
        .map(|(p, q)| (s + (p.min(q) * span) as i64, s + (p.max(q) * span) as i64));
    if let Some((ra, rb)) = live.or(pu.range) {
        let xa = x0 + w * ((ra - s) as f32 / span).clamp(0.0, 1.0);
        let xb = x0 + w * ((rb - s) as f32 / span).clamp(0.0, 1.0);
        ui.painter().rect_filled(
            r(xa, card.min.y + 48.0, (xb - xa).max(2.0), 78.0),
            0.0,
            Color32::from_rgba_unmultiplied(0x8B, 0x72, 0xFF, 0x26),
        );
    }
}

/// The "Đã dùng" card: skills, MCP servers and subagents with their counts.
fn used(ui: &mut Ui, card: Rect, view: &View, ai: usize) {
    Card::default().show(ui, "agent-used", card);
    let w = card.width() - 44.0;
    let t = kit::tw(ui, "Đã dùng", &kit::H3);
    let calls = view.log.agents[ai].tool_calls() > 0;
    kit::in_box(
        ui,
        r(card.min.x + 22.0, card.min.y + 18.0, w, 30.0),
        egui::pos2(card.min.x + 22.0, card.min.y + 18.0),
        "Đã dùng",
        &kit::H3,
        theme::INK,
    );
    if calls {
        kit::in_box(
            ui,
            r(card.min.x + 22.0 + t + 6.0, card.min.y + 24.0, 78.4, 15.0),
            egui::pos2(card.min.x + 22.0 + t + 6.0, card.min.y + 24.0),
            "· số = lượt gọi",
            &S12_20,
            theme::INK,
        );
    }
    let gs = tools::groups(view, Some(ai));
    let mut y = card.min.y + if calls { 48.0 } else { 54.0 };
    for (title, icn, idx, none) in [
        ("Skills", "kind-skill", 1usize, "Chưa dùng skill nào"),
        ("MCP servers", "kind-mcp", 3, "Chưa dùng MCP server nào"),
        ("Subagents", "agent-advisor", 4, "Chưa gọi subagent nào"),
    ] {
        let g = &gs[idx];
        icon::draw(ui, r(card.min.x + 22.0, y, 18.0, 18.0), icn);
        kit::in_cell(
            ui,
            r(card.min.x + 46.0, y + 1.0, w - 24.0 - 26.0, 16.0),
            title,
            &kit::S12_16_600,
            theme::INK,
            kit::Align::Left,
        );
        let total: u64 = g.items.iter().map(|i| i.calls).sum();
        kit::count_pill(
            ui,
            card.max.x - 22.0,
            y,
            &total.to_string(),
            theme::BG_MUTED,
            18.0,
        );
        let mut ry = y + 17.0;
        if g.items.is_empty() {
            let msg = if idx == 4 && calls {
                "Không gọi subagent nào"
            } else {
                none
            };
            kit::in_box(
                ui,
                r(card.min.x + 22.0, y + 18.0, w, 20.0),
                egui::pos2(card.min.x + 22.0, y + 18.0),
                msg,
                &S12_20,
                theme::INK,
            );
            ry += 17.0;
        }
        for it in g.items.iter().take(2) {
            let nm = kit::fit(ui, &it.name, &M11, w - 20.0);
            kit::plain(ui, egui::pos2(card.min.x + 22.0, ry), &nm, &M11, theme::INK);
            if record::active() {
                record::push(
                    Element::new(
                        "text",
                        r(card.min.x + 22.0, ry, kit::tw(ui, &nm, &M11), 24.0),
                    )
                    .text(&it.name)
                    .font("JetBrains Mono", 11.0, 500),
                );
            }
            put_r(
                ui,
                card.max.x - 22.0,
                ry,
                &it.calls.to_string(),
                &M12,
                theme::INK,
            );
            ry += 17.0;
        }
        y += 27.0 + 17.0 * g.items.len().max(1) as f32;
    }
}

/// Width in narrow letters that the page title shows of an agent name (a CJK letter counts two).
const TITLE_CHARS: usize = 26;

/// The agent name as the page title shows it: cut to `TITLE_CHARS` narrow letters, then `…`.
fn cut_title(name: &str) -> String {
    let mut used = 0usize;
    let mut out = String::new();
    for c in name.chars() {
        used += if c.is_ascii() || (c as u32) < 0x2E80 {
            1
        } else {
            2
        };
        if used > TITLE_CHARS {
            return out + "…";
        }
        out.push(c);
    }
    out
}

/// The breadcrumb of the Agent page: `← Lịch sử phiên / bb4592 / kk-advisor`; the first two are links.
fn crumb(ui: &mut Ui, st: &mut State, p: &Page, view: &View, ai: usize) {
    let y = p.cy + 24.0;
    let w = crate::widgets::glyph::width(ui, "← Lịch sử phiên", &kit::S13_20_600);
    let link = r(p.x0, y + 2.0, w, 16.0);
    let back = ui.interact(link, Id::unique("agent-crumb-back"), Sense::click());
    crate::widgets::glyph::label(
        ui,
        egui::pos2(p.x0, y),
        "← Lịch sử phiên",
        &kit::S13_20_600,
        theme::INK,
    );
    let idt = view.head.id.clone();
    let ix = p.x0 + w + 18.83;
    let idr = kit::plain(ui, egui::pos2(ix, y), &idt, &kit::CRUMB_MONO, theme::INK);
    let id_link = ui.interact(idr, Id::unique("agent-crumb-session"), Sense::click());
    kit::plain(
        ui,
        egui::pos2(p.x0 + w + 7.0, y),
        "/",
        &kit::S13_20_600,
        theme::INK,
    );
    kit::plain(
        ui,
        egui::pos2(idr.max.x + 7.0, y),
        "/",
        &kit::S13_20_600,
        theme::INK,
    );
    let a = &view.log.agents[ai];
    let dup = view.log.agents.iter().filter(|o| o.name == a.name).count() > 1;
    let name = if dup && a.seq > 0 {
        format!("{} #{}", a.name, a.seq)
    } else {
        a.name.clone()
    };
    let name = kit::fit(
        ui,
        &name,
        &kit::CRUMB_MONO,
        (p.x0 + p.w - idr.max.x - 40.0).max(60.0),
    );
    kit::plain(
        ui,
        egui::pos2(idr.max.x + 18.8, y),
        &name,
        &kit::CRUMB_MONO,
        theme::INK,
    );
    if record::active() {
        record::push(
            Element::new("text", r(p.x0, y, p.w, 21.0))
                .text("/ /")
                .font("Be Vietnam Pro", 13.0, 600),
        );
        record::push(
            Element::new("text", idr)
                .text(&idt)
                .font("JetBrains Mono", 13.0, 500),
        );
        record::push(
            Element::new(
                "text",
                r(
                    idr.max.x + 18.8,
                    y,
                    kit::tw(ui, &name, &kit::CRUMB_MONO),
                    17.0,
                ),
            )
            .text(&name)
            .font("JetBrains Mono", 13.0, 500),
        );
        record::push(Element::new("link", idr));
    }
    if back.hovered() || id_link.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if back.clicked() {
        if st.back.last() == Some(&crate::state::Route::Sessions) {
            st.go_back();
        } else {
            st.go(crate::state::Route::Sessions);
        }
    } else if id_link.clicked() {
        st.go(crate::state::Route::Session);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_title_counts_a_cjk_letter_as_two_narrow_ones() {
        assert_eq!(super::cut_title("kk-advisor"), "kk-advisor");
        assert_eq!(super::cut_title(&"ê".repeat(200)).chars().count(), 27);
        // 13 CJK letters fill the 26 narrow places; the rest is cut
        assert_eq!(super::cut_title(&"検".repeat(20)).chars().count(), 14);
    }
}
