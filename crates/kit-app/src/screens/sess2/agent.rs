//! The Agent page (boards Agent and AgentIdle): one agent in full: tokens and cost, calls per tool,
//! an activity strip, what it used, and the log locked to it.

use super::kit::{self, boxed, dashed_rect, put, put_r, r, tw, M11, M12, S12_20, S11_14};
use super::logcard::{self, Cfg};
use super::{counts, hits, tools, PageUi, View};
use crate::screens::sessions::{self, style, Page};
use crate::state::State;
use crate::theme::{self, Face};
use crate::widgets::card::Card;
use crate::widgets::{header, icon, record};
use egui::{Color32, Id, Rect, Sense, Ui};
use kit_usage::session_log::{AgentState, Level};
use kit_usage::session_view::Key;

/// One stat tile: label, big number, small line, fill.
fn tile(ui: &mut Ui, rect: Rect, id: usize, fill: Color32, label: &str, big: &str, sub: &str) {
    Card::default().fill(fill).show(ui, ("agent-tile", id), rect);
    put(ui, rect.min.x + 18.0, rect.min.y + 14.0, label, &theme::T_BODY_SM, theme::INK);
    put(ui, rect.min.x + 18.0, rect.min.y + 34.0, big, &kit::NUM26, theme::INK);
    put(ui, rect.min.x + 18.0, rect.min.y + 64.0, sub, &S11_14, theme::INK);
}

/// Draws the Agent page for agent `ai` of the view, in `content`.
pub fn draw(ui: &mut Ui, st: &mut State, p: &Page, view: &View, ai: usize, pu: &mut PageUi) {
    let a = view.log.agents[ai].clone();
    let name = a.name.clone();
    // the title and its pills
    let title = header::draw(ui, egui::pos2(p.x0, p.cy + 57.0), &name, None);
    let (label, soft, dotc) = match a.state {
        AgentState::Running => ("Đang chạy", theme::LAVENDER_SOFT, theme::LAVENDER),
        AgentState::Done => ("Xong", theme::MINT_SOFT, theme::MINT),
        AgentState::Missing => ("Thiếu file", theme::CORAL_SOFT, theme::CORAL),
        AgentState::CutOff => ("Cắt dở", theme::BUTTER_SOFT, theme::BUTTER),
    };
    let sp = crate::widgets::tag::Tag::new(label, soft).dot(dotc).size(30.0, 12.0, theme::T_PILL);
    let sr = sp.draw(ui, egui::pos2(title.max.x + 12.0, title.min.y + 4.0));
    let id8: String = a.id.chars().take(8).collect();
    let tagtxt = if a.seq == 0 { "main".to_string() } else { format!("#{:02} · {id8}", a.seq) };
    let t2 = crate::widgets::tag::Tag::new(&tagtxt, theme::BG_MUTED).size(30.0, 12.0, style(Face::Mono500, 12.0, 16.0));
    let tr2 = t2.draw(ui, egui::pos2(sr.max.x + 12.0, title.min.y + 4.0));
    if let Some(m) = &a.model {
        crate::widgets::tag::Tag::new(m, theme::BG_MUTED)
            .size(30.0, 12.0, theme::T_PILL)
            .draw(ui, egui::pos2(tr2.max.x + 12.0, title.min.y + 4.0));
    }
    let when = match a.span {
        Some((s, e)) => {
            if a.state == AgentState::Running {
                format!("{} → đang chạy · {}", kit::clock(s), kit::dur(view.now_ms.max(e) - s))
            } else {
                format!("{} → {} · {}", kit::clock(s), kit::clock(e), kit::dur(e - s))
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
    let cost_big = cost.map(|c| format!("~{}", sessions::fmt_usd(c))).unwrap_or_else(|| "not recorded".into());
    let cost_sub = if cost.is_none() {
        "chưa có giá cho model này".to_string()
    } else if running {
        format!("đang tăng, tổng {}", kit::tok(a.total_tokens()))
    } else {
        format!("tổng {} tokens", kit::tok(a.total_tokens()))
    };
    let data = [
        (theme::BG_SURFACE, "Input", kit::tok(t.input), "token mới gửi lên".to_string()),
        (theme::BG_SURFACE, "Output", kit::tok(t.output), "token model viết".to_string()),
        (theme::MINT, "Cache read", kit::tok(t.cache_read), "đọc lại từ cache".to_string()),
        (theme::BLUSH, "Cache write", kit::tok(t.cache_write()), "ghi vào cache".to_string()),
        (theme::BUTTER, "Chi phí ước tính", cost_big, cost_sub),
    ];
    for (i, (fill, l, big, sub)) in data.iter().enumerate() {
        tile(ui, r(p.x0 + i as f32 * (tw5 + 16.0), ty, tw5, 92.0), i, *fill, l, big, sub);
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
    let lc = r(p.x0, p.cy + 413.0, p.w, (p.bottom - (p.cy + 413.0)).max(200.0));
    let hl = hits(ui.ctx(), view, pu, Some(ai));
    let c = counts(view, pu, &hl, Some(ai));
    let cap = logcard::caption(view, pu, &hl, &c, Some(&a.key), false);
    logcard::draw(ui, lc, view, pu, &Cfg { lock: Some(ai), caption: cap, scope: "agent" });
    let _ = st;
}

/// The "Tool calls" card: a bar per tool; a click filters the log.
fn tool_calls(ui: &mut Ui, card: Rect, view: &View, ai: usize) -> Option<String> {
    Card::default().show(ui, "agent-toolcalls", card);
    let a = &view.log.agents[ai];
    let u = view.log.used(Some(ai));
    let all: Vec<(String, u64, u64)> = u
        .tools
        .iter()
        .cloned()
        .chain(u.mcp.iter().cloned())
        .chain(a.tools.iter().filter(|(k, _)| *k == "Skill" || *k == "Agent").map(|(k, (c, e))| (k.clone(), *c, *e)))
        .collect();
    let calls: u64 = all.iter().map(|x| x.1).sum();
    let errs: u64 = all.iter().map(|x| x.2).sum();
    let t = put(ui, card.min.x + 22.0, card.min.y + 18.0, "Tool calls", &kit::H3, theme::INK);
    let sub = if calls == 0 { "0 lần".to_string() } else { format!("{calls} lần · {errs} lỗi · bấm để lọc log") };
    put(ui, t.max.x + 8.0, card.min.y + 22.0, &sub, &S12_20, theme::INK);
    if all.is_empty() {
        let b = r(card.min.x + 22.0, card.min.y + 48.0, card.width() - 44.0, 124.0);
        dashed_rect(ui, b, 12.0, theme::INK_SECONDARY, 2.0, 7.0, 5.0);
        icon::draw(ui, r(b.min.x + 56.0, b.min.y + 36.0, 40.0, 40.0), "flower");
        put(ui, b.min.x + 106.0, b.min.y + 36.0, "Chưa gọi tool nào", &style(Face::Display600, 15.0, 22.0), theme::INK);
        put(ui, b.min.x + 106.0, b.min.y + 58.0, "Agent mới chỉ suy nghĩ và viết.", &style(Face::Sans400, 12.0, 20.0), theme::INK);
        return None;
    }
    let max = all.iter().map(|x| x.1).max().unwrap_or(1).max(1) as f32;
    let mut picked = None;
    for (i, (n, c, e)) in all.iter().take(6).enumerate() {
        let y = card.min.y + 53.0 + 22.0 * i as f32;
        let row = r(card.min.x + 14.0, y - 5.0, card.width() - 28.0, 22.0);
        let resp = ui.interact(row, Id::unique(("agent-tool", i)), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(row, 4.0, theme::BG_MUTED.gamma_multiply(0.5));
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            picked = Some(n.clone());
        }
        let nm = kit::fit(ui, n, &M12, 74.0);
        put(ui, card.min.x + 22.0, y - 6.0, &nm, &M12, theme::INK);
        let tr = r(card.min.x + 100.0, y, card.width() - 194.0, 12.0);
        boxed(ui, tr, theme::BG_SURFACE, theme::BORDER_THIN, 9999.0, 0.0, "box");
        let fw = (tr.width() - 2.0) * (*c as f32 / max);
        ui.painter().rect_filled(r(tr.min.x + 1.0, tr.min.y + 1.0, fw.max(4.0), 10.0), 5.0, theme::MINT);
        put(ui, card.min.x + 289.0 * card.width() / 375.0, y - 6.0, &c.to_string(), &M12, theme::INK);
        if *e > 0 {
            let lab = format!("⚠{e}");
            let w = tw(ui, &lab, &kit::S10_16_600) + 14.0;
            let pr = r(card.max.x - 22.0 - w, y - 3.0, w, 18.0);
            boxed(ui, pr, theme::CORAL, theme::BORDER_THIN, 9999.0, 0.0, "pill");
            crate::widgets::glyph::label(ui, egui::pos2(pr.min.x + 7.0, pr.min.y + 1.0), &lab, &kit::S10_16_600, theme::INK);
        }
    }
    picked
}

/// The activity strip: a tick per event in three rows, drag to select a range.
fn activity(ui: &mut Ui, card: Rect, view: &View, ai: usize, pu: &mut PageUi) {
    Card::default().show(ui, "agent-activity", card);
    let a = &view.log.agents[ai];
    let running = a.state == AgentState::Running;
    let t = put(ui, card.min.x + 22.0, card.min.y + 18.0, "Activity timeline", &kit::H3, theme::INK);
    let hint = if running { "đang chạy: vạch mới thêm vào bên phải" } else { "mỗi vạch là một sự kiện · kéo để chọn khoảng" };
    put(ui, t.max.x + 8.0, card.min.y + 22.0, hint, &S12_20, theme::INK);
    let labels = ["Suy nghĩ · text", "Tool", "Lỗi"];
    let x0 = card.min.x + 106.0;
    let x1 = card.max.x - 37.0;
    let w = x1 - x0;
    let (s, e) = a.span.unwrap_or((0, 1));
    let e = if running { e.max(view.now_ms) } else { e };
    let span = (e - s).max(1) as f32;
    for (i, l) in labels.iter().enumerate() {
        let y = card.min.y + 51.0 + 26.0 * i as f32;
        put(ui, card.min.x + 22.0, y, l, &S12_20, theme::INK);
        let ly = y + 12.0;
        let mut x = x0;
        while x < x1 {
            ui.painter().line_segment([egui::pos2(x, ly), egui::pos2((x + 3.0).min(x1), ly)], egui::Stroke::new(1.0, theme::INK_SECONDARY));
            x += 6.0;
        }
    }
    for ev in view.log.events.iter().filter(|ev| view.log.events.is_empty() || ev.agent == ai) {
        let row = match (ev.level, ev.kind.as_str()) {
            (Level::Error, _) => 2,
            (_, "thinking") | (_, "assistant") => 0,
            (_, "tool_use") => 1,
            _ => continue,
        };
        let col = [theme::LAVENDER, theme::MINT, theme::CORAL][row];
        let x = x0 + w * ((ev.ts - s) as f32 / span).clamp(0.0, 1.0);
        let y = card.min.y + 51.0 + 26.0 * row as f32 + 3.0;
        boxed(ui, r(x - 2.0, y, 4.0, 14.0), col, theme::BORDER_THIN, 2.0, 0.0, "box");
    }
    if running {
        kit::dot(ui, egui::pos2(x1, card.min.y + 51.0 + 12.0), 10.0, theme::LAVENDER);
    }
    // time labels
    let ly = card.min.y + 130.0;
    put(ui, x0, ly, &kit::clock(s), &M11, theme::INK);
    let mid = kit::clock(s + (e - s) / 2);
    put(ui, x0 + w / 2.0 - tw(ui, &mid, &M11) / 2.0, ly, &mid, &M11, theme::INK);
    let endl = if running { format!("nay {}", kit::clock(e)) } else { kit::clock(e) };
    put_r(ui, x1 + 0.0, ly, &endl, &M11, theme::INK);
    // drag to select a range
    let area = r(x0, card.min.y + 48.0, w, 80.0);
    let resp = ui.interact(area, Id::unique("agent-drag"), Sense::click_and_drag());
    let to_t = |px: f32| s + (((px - x0) / w).clamp(0.0, 1.0) * span) as i64;
    if resp.drag_started() {
        if let Some(pp) = resp.interact_pointer_pos() {
            pu.drag = Some((((pp.x - x0) / w).clamp(0.0, 1.0), ((pp.x - x0) / w).clamp(0.0, 1.0)));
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
    let live = pu.drag.map(|(p, q)| (s + (p.min(q) * span) as i64, s + (p.max(q) * span) as i64));
    if let Some((ra, rb)) = live.or(pu.range) {
        let xa = x0 + w * ((ra - s) as f32 / span).clamp(0.0, 1.0);
        let xb = x0 + w * ((rb - s) as f32 / span).clamp(0.0, 1.0);
        ui.painter().rect_filled(r(xa, card.min.y + 48.0, (xb - xa).max(2.0), 78.0), 0.0, Color32::from_rgba_unmultiplied(0x8B, 0x72, 0xFF, 0x26));
    }
}

/// The "Đã dùng" card: skills, MCP servers and subagents with their counts.
fn used(ui: &mut Ui, card: Rect, view: &View, ai: usize) {
    Card::default().show(ui, "agent-used", card);
    let t = put(ui, card.min.x + 22.0, card.min.y + 18.0, "Đã dùng", &kit::H3, theme::INK);
    if view.log.agents[ai].tool_calls() > 0 {
        put(ui, t.max.x + 6.0, card.min.y + 24.0, "· số = lượt gọi", &S12_20, theme::INK);
    }
    let gs = tools::groups(view, Some(ai));
    let mut y = card.min.y + 48.0;
    for (title, icn, idx, none) in [
        ("Skills", "kind-skill", 1usize, "Chưa dùng skill nào"),
        ("MCP servers", "kind-mcp", 3, "Chưa dùng MCP server nào"),
        ("Subagents", "agent-advisor", 4, "Chưa gọi subagent nào"),
    ] {
        let g = &gs[idx];
        icon::draw(ui, r(card.min.x + 22.0, y, 18.0, 18.0), icn);
        put(ui, card.min.x + 46.0, y + 1.0, title, &kit::S12_16_600, theme::INK);
        let total: u64 = g.items.iter().map(|i| i.calls).sum();
        kit::count_pill(ui, card.max.x - 22.0, y, &total.to_string(), theme::BG_MUTED, 18.0);
        let mut ry = y + 17.0;
        if g.items.is_empty() {
            let msg = if idx == 4 && view.log.agents[ai].tool_calls() > 0 { "Không gọi subagent nào" } else { none };
            put(ui, card.min.x + 22.0, ry + 2.0, msg, &S12_20, theme::INK);
            ry += 20.0;
        }
        for it in g.items.iter().take(2) {
            let nm = kit::fit(ui, &it.name, &M11, card.width() - 70.0);
            put(ui, card.min.x + 22.0, ry, &nm, &M11, theme::INK);
            put_r(ui, card.max.x - 22.0, ry, &it.calls.to_string(), &M12, theme::INK);
            ry += 20.0;
        }
        y = (ry + 10.0).max(y + 44.0);
    }
    let _ = record::active();
}
