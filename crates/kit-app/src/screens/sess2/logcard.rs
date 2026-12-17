//! The log card, shared by the Session page and the Agent page: level buttons, the debug switch,
//! the query box with its chips, the table (virtual rows, one row opened), the empty and loading
//! states and the caption line.

use super::kit::{
    self, boxed, chip, dashed_rect, put, put_r, r, tw, M11_16, M12_18, M12_20, M13_20, M13_24,
    S11_16_600, S12_16_600, S12_20, S13_20,
};
use super::{counts, hits, PageUi, View};
use crate::screens::sessions::style;
use crate::theme::{self, Face};

use crate::widgets::card::Card;
use crate::widgets::record::{self, Element};
use crate::widgets::{icon, switch, text};
use egui::{Color32, Id, Key as EKey, Pos2, Rect, Sense, Ui};
use kit_usage::session_log::{Event, Level};
use kit_usage::session_view::{self, Key};

/// Height of a row of the table in px.
pub const ROW_H: f32 = 30.0;
/// Height of the opened row's detail in px.
pub const OPEN_H: f32 = 188.0;
/// Rows drawn beyond the visible ones, above and below (virtual scrolling).
pub const OVERSCAN: usize = 2;
/// Rows built at most in one frame, however long the log is.
pub const VIRTUAL_ROWS: usize = 40;

/// How the card is set up.
pub struct Cfg {
    /// The log of one agent only (the Agent page): no Agent column, a locked chip.
    pub lock: Option<usize>,
    /// The caption under the table, if any.
    pub caption: Option<String>,
    /// A name for ids, so two cards never share state.
    pub scope: &'static str,
}

/// The kinds of dropdown the query line has.
const MENUS: [&str; 3] = ["agent", "kind", "tool · skill · MCP"];

/// The colour of an agent's dot in the table.
pub fn agent_dot(i: usize) -> Color32 {
    [
        theme::LAVENDER,
        theme::BLUSH,
        theme::MINT,
        theme::BUTTER,
        theme::CORAL,
        theme::MINT_SOFT,
        theme::LAVENDER_SOFT,
    ][i % 7]
}

/// The row height up to event position `n` in a list where `open` (a list position) is opened.
fn offset_of(n: usize, open: Option<usize>) -> f32 {
    let base = n as f32 * ROW_H;
    match open {
        Some(o) if n > o => base + OPEN_H,
        _ => base,
    }
}

/// Draws the level button (`.lvbtn`): a dot, the word and the count. Returns (rect, clicked).
fn lvbtn(
    ui: &mut Ui,
    id: &str,
    right: f32,
    y: f32,
    level: Level,
    label: &str,
    solid: bool,
) -> (Rect, bool) {
    let w = 24.0 + 10.0 + 6.0 + tw(ui, label, &S12_16_600);
    let rect = r(right - w, y, w, 28.0);
    let resp = ui.interact(rect, Id::unique(("lvbtn", id)), Sense::click());
    let fill = if solid {
        theme::BG_SURFACE
    } else {
        theme::BG_CANVAS
    };
    kit::composite(
        ui,
        rect,
        fill,
        2.0,
        9999.0,
        if solid { 2.0 } else { 0.0 },
        "button",
        label,
        &S12_16_600,
    );
    if !solid {
        dashed_rect(ui, rect, 14.0, theme::INK, 2.0, 5.0, 4.0);
    }
    let (strong, _) = kit::level_colors(level);
    kit::dot(
        ui,
        egui::pos2(rect.min.x + 17.0, rect.center().y),
        10.0,
        strong,
    );
    let col = if solid {
        theme::INK
    } else {
        theme::INK_SECONDARY
    };
    kit::plain(
        ui,
        egui::pos2(rect.min.x + 12.0 + 10.0 + 6.0 + 2.0, rect.min.y + 6.0),
        label,
        &S12_16_600,
        col,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    (rect, resp.clicked())
}

/// The state of what the table lists.
struct Table<'a> {
    /// The events, in order.
    ev: &'a [Event],
    /// The positions of the hits in the log.
    hits: &'a [usize],
}

/// Draws the whole card into `card`. Returns nothing; the page's state is changed in `pu`.
pub fn draw(ui: &mut Ui, card: Rect, view: &View, pu: &mut PageUi, cfg: &Cfg) {
    Card::default().show(ui, ("log-card", cfg.scope), card);
    let x = card.min.x + 22.0;
    let loading = view.loading.is_some();
    let hit_list = hits(ui.ctx(), view, pu, cfg.lock);
    let c = counts(view, pu, &hit_list, cfg.lock);
    // title and count
    let t = put(
        ui,
        x,
        card.min.y + 21.0,
        "Log sự kiện",
        &kit::H3,
        theme::INK,
    );
    let count_text = if loading {
        "đang đếm…".to_string()
    } else {
        format!(
            "{} / {}",
            kit::num(c.result as u64),
            kit::num(c.total as u64)
        )
    };
    put(
        ui,
        t.max.x + 10.0,
        card.min.y + 21.0,
        &count_text,
        &M13_24,
        theme::INK,
    );
    // the right side: the debug switch, then the level buttons
    let tog_x = card.max.x - 22.0 - 46.0;
    let mut dbg = pu.show_debug;
    let tr = switch::draw(
        ui,
        ("debug", cfg.scope),
        egui::pos2(tog_x, card.min.y + 20.0),
        &mut dbg,
    );
    if tr.clicked() && !loading {
        pu.show_debug = !pu.show_debug;
        pu.pristine = false;
        pu.scroll = 0.0;
        pu.open = None;
    }
    let lab_w = tw(ui, "Hiện debug", &theme::T_BODY_SM);
    put(
        ui,
        tog_x - 10.0 - lab_w,
        card.min.y + 23.0,
        "Hiện debug",
        &kit::S13_20_600,
        theme::INK,
    );
    let sep_x = tog_x - 10.0 - lab_w - 11.0;
    boxed(
        ui,
        r(sep_x, card.min.y + 23.0, 2.0, 20.0),
        theme::INK,
        0.0,
        0.0,
        0.0,
        "box",
    );
    let mut right = sep_x - 10.0;
    let words = ["error", "warning", "info", "debug"];
    let mut level_clicked: Option<Level> = None;
    for (k, l) in Level::ALL.iter().enumerate().rev() {
        let (label, solid) = if loading {
            (format!("{} –", words[k]), false)
        } else if *l == Level::Debug && !pu.show_debug {
            (format!("debug {} ẩn", kit::num(c.debug_all as u64)), false)
        } else {
            (
                format!("{} {}", words[k], kit::num(c.levels[k] as u64)),
                c.levels[k] > 0,
            )
        };
        let (rect, clicked) = lvbtn(ui, words[k], right, card.min.y + 19.0, *l, &label, solid);
        if clicked && !loading {
            level_clicked = Some(*l);
        }
        right = rect.min.x - 10.0;
    }
    if let Some(l) = level_clicked {
        // a click on a level button filters by it (again: removes it)
        let q = if let Some(n) = pu
            .query
            .terms
            .iter()
            .position(|(k, v)| *k == Key::Level && Level::from_name(v) == Some(l))
        {
            pu.query.without_term(n)
        } else if l == Level::Debug && !pu.show_debug {
            pu.show_debug = true;
            pu.query.clone()
        } else {
            pu.query.with_term(Key::Level, l.name())
        };
        pu.set_query(q);
    }
    // the query line
    let qy = card.min.y + 56.0;
    let btn_w: Vec<f32> = MENUS
        .iter()
        .map(|m| tw(ui, m, &kit::S12_16_500) + 30.0)
        .collect();
    let locked = cfg.lock.is_some();
    let mut bx = card.max.x - 22.0;
    let mut menu_pos: [f32; 3] = [0.0; 3];
    for i in (0..3).rev() {
        if i == 0 && locked {
            continue;
        }
        bx -= btn_w[i];
        menu_pos[i] = bx;
        let (rect, click, _) = chip(
            ui,
            ("menu", cfg.scope, i),
            bx,
            qy + 1.0,
            &format!("{} ▾", MENUS[i]),
            theme::BG_MUTED,
            false,
            false,
            0.0,
        );
        let _ = rect;
        if click && !loading {
            pu.menu = if pu.menu == Some(i as u8) {
                None
            } else {
                Some(i as u8)
            };
        }
        bx -= 8.0;
    }
    let mut qright = bx;
    if let (Some(a), true) = (cfg.lock, locked) {
        let name = short_key(&view.log.agents[a].key);
        let label = format!("agent: {name} · khoá");
        let w = tw(ui, &label, &kit::S12_16_500) + 23.0;
        qright -= w;
        chip(
            ui,
            ("lock", cfg.scope),
            qright,
            qy + 1.0,
            &label,
            theme::BG_MUTED,
            true,
            false,
            0.0,
        );
        qright -= 8.0;
    }
    let qbox = r(x, qy, qright - x, 36.0);
    if record::active() {
        record::push(Element::new("input", qbox).named("query"));
    }
    draw_query(ui, qbox, view, pu, cfg, loading);
    // the chips line, the error, or the loading bar
    let mut hdr_y = qbox.max.y + 8.0;
    if loading {
        loading_bar(ui, card, view, qbox.max.y + 8.0);
        hdr_y = qbox.max.y + 8.0 + 44.0 + 8.0;
    } else if let Some(msg) = pu.error.clone() {
        let er = r(x, qbox.max.y + 8.0, card.width() - 44.0, 28.0);
        boxed(
            ui,
            er,
            theme::CORAL_SOFT,
            theme::BORDER_THIN,
            8.0,
            0.0,
            "box",
        );
        put(
            ui,
            er.min.x + 12.0,
            er.min.y + 4.0,
            &format!("⚠ {msg}"),
            &S12_20,
            theme::INK,
        );
        hdr_y = qbox.max.y + 8.0 + 28.0 + 8.0;
    } else if chips_row(ui, card, x, qbox.max.y + 8.0, view, pu, cfg) {
        hdr_y = qbox.max.y + 8.0 + 28.0 + 8.0;
    }
    if let Some(m) = pu.menu {
        dropdown(
            ui,
            m,
            menu_pos[m as usize],
            qbox.max.y + 4.0,
            view,
            pu,
            cfg.lock,
        );
    }
    // the table
    let cap_h = if cfg.caption.is_some() { 44.0 } else { 16.0 };
    let table = r(x, hdr_y, card.width() - 44.0, card.max.y - cap_h - hdr_y);
    let rows = r(
        table.min.x,
        table.min.y + 24.0,
        table.width(),
        table.height() - 24.0,
    );
    if !loading && hit_list.is_empty() {
        // the empty state takes the place of the table, header included
        empty_state(ui, table, view, pu, &c);
    } else {
        header_row(ui, table, locked);
    }
    if loading {
        let old = ui.clip_rect();
        ui.set_clip_rect(rows.intersect(old));
        skeleton(ui, rows);
        ui.set_clip_rect(old);
    } else if hit_list.is_empty() {
    } else {
        let tb = Table {
            ev: &view.log.events,
            hits: &hit_list,
        };
        rows_view(ui, rows, view, pu, &tb, locked, c.result);
        if let Some(a) = cfg
            .lock
            .filter(|a| view.log.agents[*a].state == kit_usage::session_log::AgentState::Running)
        {
            let open_pos = pu.open.and_then(|e| hit_list.iter().position(|h| *h == e));
            live_tail(ui, rows, pu, offset_of(hit_list.len(), open_pos), a);
        }
    }
    if let Some(cap) = &cfg.caption {
        caption_line(ui, x, card.max.y - 38.0, card.width() - 44.0, cap);
    }
}

/// The query box: tokens coloured at rest, a text edit when it has the keyboard.
fn draw_query(ui: &mut Ui, qbox: Rect, view: &View, pu: &mut PageUi, cfg: &Cfg, loading: bool) {
    let locked = cfg.lock.is_some();
    let fill = if locked {
        theme::BG_MUTED
    } else {
        theme::BG_SURFACE
    };
    let shadow = if locked { 0.0 } else { 2.0 };
    let border = if pu.error.is_some() {
        theme::CORAL
    } else {
        theme::INK
    };
    boxed(ui, qbox, fill, 2.0, 8.0, shadow, "input");
    if pu.error.is_some() {
        ui.painter().rect_stroke(
            qbox,
            8.0,
            egui::Stroke::new(2.0, border),
            egui::epaint::StrokeKind::Inside,
        );
    }
    icon::draw(
        ui,
        r(qbox.min.x + 12.0, qbox.min.y + 9.0, 18.0, 18.0),
        "action-filter",
    );
    let tx = qbox.min.x + 38.0;
    let ty = qbox.min.y + 8.0;
    let id = Id::unique(("sess2-query", cfg.scope));
    if let (Some(a), true) = (cfg.lock, locked) {
        put(ui, tx, ty, "agent:", &M13_20, kit::query_key_color());
        let nm = short_key(&view.log.agents[a].key);
        let w = put(ui, tx + 47.0, ty, &nm, &M13_20, theme::INK).width();
        put(
            ui,
            tx + 47.0 + w + 8.0,
            ty,
            "ví dụ: level:error tool:Bash …",
            &M13_20,
            theme::INK_SECONDARY,
        );
        if !pu.text.is_empty() || pu.focused {
            // typing in the locked box still filters inside the agent
        }
    }
    let area = r(tx, qbox.min.y + 4.0, (qbox.width() - 50.0).max(40.0), 28.0);
    let focused = ui.ctx().memory(|m| m.has_focus(id));
    let show_edit = focused || (!pu.text.is_empty() && locked);
    if loading {
        put(ui, tx, ty, &example(view), &M13_20, theme::INK_SECONDARY);
        return;
    }
    let click = ui.interact(qbox, id.with("click"), Sense::click());
    if click.clicked() {
        ui.ctx().memory_mut(|m| m.request_focus(id));
    }
    pu.focused = focused || click.has_focus();
    if focused || show_edit {
        let mut buf = pu.text.clone();
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
        let resp = child.add(
            egui::TextEdit::singleline(&mut buf)
                .id(id)
                .frame(egui::Frame::NONE)
                .font(theme::T_MONO.font_id())
                .desired_width(area.width())
                .hint_text(egui::RichText::new(example(view)).color(theme::INK_SECONDARY)),
        );
        if resp.changed() {
            pu.set_text(&buf);
        }
        if record::active() {
            record::push(Element::new("text", area).text(&buf));
        }
        return;
    }
    if locked {
        return;
    }
    if pu.text.is_empty() {
        put(ui, tx, ty, &example(view), &M13_20, theme::INK_SECONDARY);
    } else {
        // coloured tokens: the key in dark lavender, the value in ink, 8 px apart
        let mut cx = tx;
        for tok in pu.text.split_whitespace() {
            match tok.split_once(':') {
                Some((k, v)) if Key::from_name(k).is_some() => {
                    let kw = put(
                        ui,
                        cx,
                        ty,
                        &format!("{k}:"),
                        &M13_20,
                        kit::query_key_color(),
                    );
                    let vw = put(ui, kw.max.x, ty, v, &M13_20, theme::INK);
                    cx = vw.max.x + 8.0;
                }
                _ => {
                    let w = put(ui, cx, ty, tok, &M13_20, theme::INK);
                    cx = w.max.x + 8.0;
                }
            }
        }
    }
}

/// The chips line; returns whether there was one.
fn chips_row(
    ui: &mut Ui,
    card: Rect,
    x: f32,
    y: f32,
    view: &View,
    pu: &mut PageUi,
    cfg: &Cfg,
) -> bool {
    let has_terms = !pu.query.terms.is_empty() || !pu.query.words.is_empty();
    // an opened row takes the room of the range chip (the band stays on the timeline)
    let has_range = pu.range.is_some() && pu.open.is_none();
    if !has_terms && !has_range {
        return false;
    }
    let mut cx = x;
    let mut remove: Option<usize> = None;
    for (i, (k, v)) in pu.query.terms.clone().iter().enumerate() {
        let (rect, _, close) = chip(
            ui,
            ("term", cfg.scope, i),
            cx,
            y,
            &format!("{}: {}", k.name(), v),
            theme::BUTTER,
            false,
            true,
            0.0,
        );
        if close {
            remove = Some(i);
        }
        cx = rect.max.x + 8.0;
    }
    let nt = pu.query.terms.len();
    let mut remove_word: Option<usize> = None;
    for (i, w) in pu.query.words.clone().iter().enumerate() {
        let (rect, _, close) = chip(
            ui,
            ("word", cfg.scope, i),
            cx,
            y,
            &format!("“{w}”"),
            theme::BUTTER,
            false,
            true,
            0.0,
        );
        if close {
            remove_word = Some(i);
        }
        cx = rect.max.x + 8.0;
    }
    let mut clear_range = false;
    if let (Some((a, b)), true) = (pu.range, has_range) {
        let full = view
            .log
            .span()
            .is_some_and(|(s, e)| a <= s + 1000 && b >= e - 1000);
        let mut label = format!("khoảng {} → {}", kit::clock_hm(a), kit::clock_hm(b));
        if full {
            label.push_str(" (cả phiên)");
        }
        let (rect, _, close) = chip(
            ui,
            ("range", cfg.scope),
            cx,
            y,
            &label,
            theme::BUTTER,
            false,
            true,
            0.0,
        );
        clear_range = close;
        cx = rect.max.x + 8.0;
        if !has_terms && !pu.show_debug {
            let hint = if pu.token {
                "khoảng chọn ở chế độ Time vẫn lọc log · chuyển về Time để đổi"
            } else {
                "double-click timeline để đặt lại"
            };
            put(ui, cx + 2.0, y + 4.0, hint, &S12_20, theme::INK);
        }
    }
    if has_terms {
        let w = tw(ui, "Xoá bộ lọc", &kit::S12_16_500) + 23.0;
        let (_, clicked, _) = chip(
            ui,
            ("clear", cfg.scope),
            card.max.x - 22.0 - w,
            y,
            "Xoá bộ lọc",
            theme::BG_MUTED,
            false,
            false,
            0.0,
        );
        if clicked {
            pu.set_query(session_view::Query::default());
        }
    }
    if let Some(i) = remove {
        let q = pu.query.without_term(i);
        pu.set_query(q);
    } else if let Some(i) = remove_word {
        let mut q = pu.query.clone();
        q.words.remove(i);
        pu.set_query(q);
    }
    let _ = nt;
    if clear_range {
        pu.range = None;
        pu.pristine = false;
    }
    true
}

/// The loading bar of a transcript being read.
fn loading_bar(ui: &mut Ui, card: Rect, view: &View, y: f32) {
    let x = card.min.x + 22.0;
    let bar = r(x, y, card.width() - 44.0, 44.0);
    boxed(ui, bar, theme::LAVENDER_SOFT, 2.0, 12.0, 0.0, "box");
    icon::draw(ui, r(x + 14.0, y + 10.0, 24.0, 24.0), "state-pending");
    let (done, total) = view.loading.unwrap_or((0, 1));
    put(
        ui,
        x + 50.0,
        y + 10.0,
        "Đang đọc transcript…",
        &style(Face::Sans600, 15.0, 24.0),
        theme::INK,
    );
    let pct = (done * 100).checked_div(total).unwrap_or(0);
    put(
        ui,
        x + 226.0,
        y + 10.0,
        &format!("{done} / {total} agent · {pct}%"),
        &kit::M12,
        theme::INK,
    );
    let track = r(x + 360.0, y + 15.0, 252.0, 14.0);
    boxed(ui, track, theme::BG_SURFACE, 2.0, 9999.0, 0.0, "box");
    let fw = (track.width() - 4.0) * (pct as f32 / 100.0);
    if fw > 0.0 {
        let f = r(track.min.x + 2.0, track.min.y + 2.0, fw, 10.0);
        ui.painter().rect_filled(f, 0.0, theme::LAVENDER);
        if record::active() {
            record::push(Element::new("box", f).fill(theme::LAVENDER));
        }
    }
    put_r(
        ui,
        bar.max.x - 14.0,
        y + 12.0,
        "log hiện dần khi đọc xong từng agent",
        &S12_20,
        theme::INK,
    );
}

/// The header of the table.
fn header_row(ui: &Ui, table: Rect, locked: bool) {
    let h = r(table.min.x, table.min.y, table.width(), 24.0);
    boxed(
        ui,
        h,
        theme::BG_MUTED,
        theme::BORDER_THIN,
        8.0,
        0.0,
        "table",
    );
    let mut cols: Vec<(f32, &str)> = vec![(37.0, "Thời gian")];
    if locked {
        cols.extend([(129.0, "Level"), (207.0, "Loại"), (365.0, "Nội dung")]);
    } else {
        cols.extend([
            (129.0, "Agent"),
            (273.0, "Level"),
            (351.0, "Loại"),
            (509.0, "Nội dung"),
        ]);
    }
    for (dx, s) in cols {
        put(ui, h.min.x + dx, h.min.y + 4.0, s, &S12_16_600, theme::INK);
    }
}

/// Skeleton rows while the transcript is read: they fill the table and are clipped at its edge.
fn skeleton(ui: &Ui, rows: Rect) {
    let widths = [
        369.52, 286.08, 423.16, 238.39, 393.36, 327.8, 441.03, 262.23, 357.59, 309.91, 411.23,
    ];
    let n = (rows.height() / ROW_H).ceil() as usize + 1;
    for i in 0..n {
        let y = rows.min.y + 7.0 + i as f32 * ROW_H;
        let sk = |dx: f32, w: f32, rad: f32| {
            let b = r(rows.min.x + dx, y, w, 14.0);
            boxed(ui, b, theme::BG_MUTED, theme::BORDER_THIN, rad, 0.0, "box");
        };
        sk(36.0, 60.0, 7.0);
        sk(128.0, 96.0, 7.0);
        sk(272.0, 50.0, 10.0);
        sk(350.0, 76.0, 7.0);
        sk(508.0, widths[i % widths.len()], 7.0);
        ui.painter().line_segment(
            [
                egui::pos2(rows.min.x, y + 23.0),
                egui::pos2(rows.max.x, y + 23.0),
            ],
            egui::Stroke::new(1.5, theme::BG_MUTED),
        );
    }
}

/// What to say when no event matches.
fn empty_state(ui: &mut Ui, table: Rect, view: &View, pu: &mut PageUi, c: &super::Counts) {
    let b = table;
    dashed_rect(ui, b, 12.0, theme::INK_SECONDARY, 2.0, 7.0, 5.0);
    if record::active() {
        record::push(Element::new("box", b).border(2.0).radius(12.0));
    }
    let cx = b.center().x;
    let top = b.min.y;
    icon::draw(ui, r(cx - 28.0, top + 69.0, 56.0, 56.0), "flower");
    let title = "Không có sự kiện nào khớp";
    let tw_ = tw(ui, title, &kit::H2);
    put(ui, cx - tw_ / 2.0, top + 133.0, title, &kit::H2, theme::INK);
    let get = |k: Key| {
        pu.query
            .terms
            .iter()
            .rev()
            .find(|(kk, _)| *kk == k)
            .map(|(_, v)| v.clone())
    };
    let who = get(Key::Agent)
        .map(|a| format!("agent {a}"))
        .unwrap_or_else(|| "Phiên".into());
    let lvl = get(Key::Level).map(|l| format!("{l} ")).unwrap_or_default();
    let tool = get(Key::Tool)
        .map(|t| format!(" dùng tool {t}"))
        .unwrap_or_default();
    let msg =
        format!("{who} chưa có sự kiện {lvl}nào{tool}. Thử bỏ một điều kiện, hoặc xem cả phiên.");
    let lines = wrap(ui, &msg, &theme::T_BODY_SM, 520.0);
    for (i, l) in lines.iter().enumerate() {
        let w = tw(ui, l, &theme::T_BODY_SM);
        kit::plain(
            ui,
            egui::pos2(cx - w / 2.0, top + 171.0 + 20.0 * i as f32),
            l,
            &theme::T_BODY_SM,
            theme::INK,
        );
    }
    if record::active() {
        record::push(
            Element::new(
                "text",
                r(cx - 260.0, top + 171.0, 520.0, 20.0 * lines.len() as f32),
            )
            .text(&msg)
            .font("Be Vietnam Pro", 13.0, 400),
        );
    }
    let by = top + 225.0;
    let last = pu
        .query
        .terms
        .last()
        .map(|(k, v)| format!("{}:{v}", k.name()));
    let bw1 = last
        .as_ref()
        .map(|l| tw(ui, &format!("Bỏ {l}"), &theme::T_BTN) + 36.0)
        .unwrap_or(0.0);
    let bw2 = tw(ui, "Xoá toàn bộ lọc", &theme::T_BTN) + 36.0;
    let total = bw1 + bw2 + if last.is_some() { 12.0 } else { 0.0 };
    let mut bx = cx - total / 2.0;
    if let Some(l) = last {
        let label = format!("Bỏ {l}");
        if btn36(
            ui,
            ("drop-last", l.clone()),
            r(bx, by, bw1, 36.0),
            &label,
            theme::BG_SURFACE,
        ) {
            let q = pu.query.without_term(pu.query.terms.len() - 1);
            pu.set_query(q);
        }
        bx += bw1 + 12.0;
    }
    if btn36(
        ui,
        "clear-all",
        r(bx, by, bw2, 36.0),
        "Xoá toàn bộ lọc",
        theme::BUTTER,
    ) {
        pu.set_query(session_view::Query::default());
        pu.range = None;
    }
    if !pu.show_debug && c.debug_all > 0 {
        let a = format!(
            "Debug đang ẩn: {} sự kiện debug không được tính.",
            kit::num(c.debug_all as u64)
        );
        let bold = "Bật debug để tìm cả chúng.";
        let wa = tw(ui, &a, &S12_20);
        let wb = tw(ui, bold, &kit::S12_20_600);
        let sx = cx - (wa + 4.0 + wb) / 2.0;
        let ny = top + 275.0;
        kit::in_box(
            ui,
            r(sx, ny, wa + 4.0 + wb, 20.0),
            egui::pos2(sx, ny),
            &a,
            &S12_20,
            theme::INK,
        );
        kit::in_box(
            ui,
            r(sx + wa + 4.0, ny + 2.0, wb, 15.0),
            egui::pos2(sx + wa + 4.0, ny),
            bold,
            &kit::S12_20_600,
            theme::INK,
        );
        let hit = r(sx + wa + 4.0, ny, wb, 20.0);
        if ui
            .interact(hit, Id::unique("enable-debug"), Sense::click())
            .clicked()
        {
            pu.show_debug = true;
            pu.pristine = false;
        }
    }
    let _ = view;
}

/// A 36 px button (`.btn` of the empty state): returns whether it was clicked.
fn btn36(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    rect: Rect,
    label: &str,
    fill: Color32,
) -> bool {
    let resp = ui.interact(rect, Id::unique(("btn36", id)), Sense::click());
    kit::composite(
        ui,
        rect,
        fill,
        2.0,
        12.0,
        4.0,
        "button",
        label,
        &theme::T_BTN,
    );
    let w = tw(ui, label, &theme::T_BTN);
    kit::plain(
        ui,
        egui::pos2(rect.center().x - w / 2.0, rect.min.y + 8.0),
        label,
        &theme::T_BTN,
        theme::INK,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

/// Breaks `s` into lines of at most `max` px.
fn wrap(ui: &Ui, s: &str, st: &crate::theme::TextStyle, max: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for w in s.split(' ') {
        let t = if cur.is_empty() {
            w.to_string()
        } else {
            format!("{cur} {w}")
        };
        if tw(ui, &t, st) > max && !cur.is_empty() {
            lines.push(std::mem::take(&mut cur));
            cur = w.to_string();
        } else {
            cur = t;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// The rows: virtual (only the visible ones are drawn), one of them opened.
fn rows_view(
    ui: &mut Ui,
    rows: Rect,
    view: &View,
    pu: &mut PageUi,
    tb: &Table,
    locked: bool,
    listed: usize,
) {
    let n = tb.hits.len();
    let open_pos = pu.open.and_then(|e| tb.hits.iter().position(|h| *h == e));
    // a sample prints a bigger count than the few rows it holds: the bar is sized by the count
    let total_h = offset_of(n.max(if pu.pristine { listed } else { 0 }), open_pos);
    let max_scroll = (total_h - rows.height()).max(0.0);
    let hov = ui.input(|i| i.pointer.hover_pos());
    let over = hov.is_some_and(|p| rows.contains(p));
    if over {
        // a wheel over an opened row's own box scrolls that box, not the page
        let d = ui.input(|i| i.smooth_scroll_delta.y);
        let in_box = open_pos.is_some_and(|o| {
            let top = rows.min.y + offset_of(o, None) - pu.scroll + ROW_H;
            hov.is_some_and(|p| p.y >= top + 40.0 && p.y < top + 152.0)
        });
        if d != 0.0 && !in_box {
            pu.scroll = (pu.scroll - d).clamp(0.0, max_scroll);
        }
    }
    pu.scroll = pu.scroll.clamp(0.0, max_scroll);
    // keys: up and down move the opened row, Enter opens or closes the first visible one
    if over || pu.open.is_some() {
        let (up, down, enter) = ui.input(|i| {
            (
                i.key_pressed(EKey::ArrowUp),
                i.key_pressed(EKey::ArrowDown),
                i.key_pressed(EKey::Enter),
            )
        });
        if !ui.ctx().text_edit_focused() {
            if let Some(o) = open_pos {
                let to = if up && o > 0 {
                    Some(o - 1)
                } else if down && o + 1 < n {
                    Some(o + 1)
                } else {
                    None
                };
                if let Some(t) = to {
                    pu.open = Some(tb.hits[t]);
                    pu.open_scroll = 0.0;
                    pu.pristine = false;
                }
                if enter {
                    pu.open = None;
                }
            }
        }
    }
    let open_pos = pu.open.and_then(|e| tb.hits.iter().position(|h| *h == e));
    // the first row in view: find it by walking offsets (the opened row makes one row taller)
    let mut first = ((pu.scroll / ROW_H) as usize).min(n);
    while first > 0 && offset_of(first, open_pos) > pu.scroll {
        first -= 1;
    }
    let first = first.saturating_sub(OVERSCAN);
    // rows are drawn a little past the edge and clipped to the table: the rows below the last
    // visible one exist (virtual scrolling) but show nothing
    let old_clip = ui.clip_rect();
    ui.set_clip_rect(rows.intersect(old_clip));
    let mut drawn = 0usize;
    let mut y = rows.min.y + offset_of(first, open_pos) - pu.scroll;
    for pos in first..n {
        if drawn >= VIRTUAL_ROWS || y > rows.max.y + 12.0 * ROW_H {
            break;
        }
        let ei = tb.hits[pos];
        let e = &tb.ev[ei];
        let is_open = open_pos == Some(pos);
        let h = if is_open { ROW_H + OPEN_H } else { ROW_H };
        if y + h >= rows.min.y {
            drawn += 1;
            row(ui, rows, y, ei, e, view, pu, is_open, locked);
        }
        y += h;
    }
    pu.drawn = drawn;
    ui.set_clip_rect(old_clip);
    // the scroll bar
    if max_scroll > 0.0 {
        let tr = r(rows.max.x - 12.0, rows.min.y, 10.0, rows.height());
        boxed(
            ui,
            tr,
            theme::BG_MUTED,
            theme::BORDER_THIN,
            9999.0,
            0.0,
            "box",
        );
        let th = (rows.height() * rows.height() / total_h).clamp(10.0, rows.height());
        let ty = tr.min.y + (tr.height() - th) * (pu.scroll / max_scroll);
        boxed(
            ui,
            r(tr.min.x - 0.5, ty, 11.0, th),
            theme::BUTTER,
            theme::BORDER_THIN,
            9999.0,
            0.0,
            "box",
        );
    }
}

/// The line after the last row of a log that is still being written (the table follows it).
fn live_tail(ui: &mut Ui, rows: Rect, pu: &PageUi, offset: f32, _agent: usize) {
    let y = rows.min.y + offset - pu.scroll;
    let old = ui.clip_rect();
    ui.set_clip_rect(rows.intersect(old));
    kit::dot(
        ui,
        egui::pos2(rows.min.x + 13.0, y + 15.0),
        10.0,
        theme::LAVENDER,
    );
    kit::in_box(
        ui,
        r(rows.min.x + 26.0, y + 5.0, 251.8, 20.0),
        egui::pos2(rows.min.x + 26.0, y + 5.0),
        "đang chạy · log tự cuộn theo hàng mới nhất",
        &S12_20,
        theme::INK,
    );
    ui.set_clip_rect(old);
}

/// The text of a time column: `HH:MM:SS`.
fn time_text(ms: i64) -> String {
    kit::clock(ms)
}

/// One row (and its detail when opened), its top edge at `y`.
#[allow(clippy::too_many_arguments)]
fn row(
    ui: &mut Ui,
    rows: Rect,
    y: f32,
    ei: usize,
    e: &Event,
    view: &View,
    pu: &mut PageUi,
    is_open: bool,
    locked: bool,
) {
    let x = rows.min.x;
    let w = rows.width();
    let rr = r(x, y, w, ROW_H);
    // only what is inside the table is drawn
    if rr.max.y < rows.min.y || rr.min.y > rows.max.y + 12.0 * ROW_H {
        return;
    }
    let ui_clip = rows;
    let resp = ui.interact(
        rr.intersect(ui_clip),
        Id::unique(("log-row", ei)),
        Sense::click(),
    );
    if resp.clicked() {
        pu.open = if is_open { None } else { Some(ei) };
        pu.open_scroll = 0.0;
        pu.pristine = false;
    }
    let (strong, soft) = kit::level_colors(e.level);
    let bg = match e.level {
        Level::Error | Level::Warning => Some(soft),
        _ => None,
    };
    if is_open {
        boxed(
            ui,
            rr.shrink(1.0),
            theme::LAVENDER_SOFT,
            2.0,
            8.0,
            0.0,
            "row",
        );
    } else if let Some(b) = bg {
        ui.painter().rect_filled(rr, 0.0, b);
        if record::active() {
            record::push(Element::new("row", rr).fill(b));
        }
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(rr, 0.0, theme::BG_MUTED.gamma_multiply(0.5));
    }
    if !is_open {
        ui.painter().line_segment(
            [
                egui::pos2(rr.min.x, rr.max.y - 0.75),
                egui::pos2(rr.max.x, rr.max.y - 0.75),
            ],
            egui::Stroke::new(1.5, theme::BG_MUTED),
        );
    }
    let off = if is_open { 2.0 } else { 0.0 };
    let ink = if e.level == Level::Debug {
        theme::INK_SECONDARY
    } else {
        theme::INK
    };
    kit::tri(
        ui,
        if is_open { '▾' } else { '▸' },
        egui::pos2(x + 15.0 + off, y + 15.0),
        7.0,
        theme::INK,
        Some(r(x + 8.0 + off, y + 5.0, 20.0, 20.0)),
        ("JetBrains Mono", 12.0, 500),
    );
    put(
        ui,
        x + 36.0 + off,
        y + 5.0,
        &time_text(e.ts),
        &M12_20,
        theme::INK,
    );
    let mut cx = x + 128.0 + off;
    if !locked {
        kit::dot(ui, egui::pos2(cx + 4.0, y + 15.0), 8.0, agent_dot(e.agent));
        let full = view.log.agents[e.agent]
            .key
            .split('#')
            .next()
            .unwrap_or("")
            .to_string();
        let name = kit::fit(ui, &full, &M12_20, 122.0);
        kit::plain(ui, egui::pos2(cx + 14.0, y + 5.0), &name, &M12_20, ink);
        if record::active() {
            record::push(
                Element::new("text", r(cx + 14.0, y + 5.0, tw(ui, &name, &M12_20), 20.0))
                    .text(&full)
                    .font("JetBrains Mono", 12.0, 500),
            );
        }
        cx = x + 272.0 + off;
    }
    // the level pill
    let lp = r(cx, y + 5.0, 70.0, 20.0);
    let pill_fill = if e.level == Level::Debug {
        theme::BG_MUTED
    } else if e.level == Level::Info {
        theme::LAVENDER_SOFT
    } else {
        strong
    };
    kit::pill_text(
        ui,
        lp,
        pill_fill,
        theme::BORDER_THIN,
        &S11_16_600,
        e.level.name(),
        ink,
        0.0,
    );
    if e.level == Level::Debug {
        dashed_rect(ui, lp, 10.0, theme::INK, 1.5, 4.0, 3.0);
    }
    // the kind tag
    let kx = cx + 78.0;
    let kmax = 150.0;
    let kind = kit::fit(ui, &e.kind, &M11_16, kmax - 14.0);
    let kw = (tw(ui, &kind, &M11_16) + 14.0).min(kmax);
    let kr = r(kx, y + 2.0, kw, 20.0);
    kit::composite(
        ui,
        kr,
        theme::BG_SURFACE,
        theme::BORDER_THIN,
        6.0,
        0.0,
        "pill",
        &e.kind,
        &M11_16,
    );
    kit::plain(
        ui,
        egui::pos2(kr.min.x + 7.0, kr.min.y + 2.0),
        &kind,
        &M11_16,
        ink,
    );
    let sx = kx + kmax + 8.0;
    let sw = (x + w - 8.0 - sx).max(40.0);
    let sum = kit::fit(ui, &e.summary, &S13_20, sw);
    put(ui, sx, y + 5.0, &sum, &S13_20, ink);
    let _ = strong;
    if is_open {
        detail(ui, rr, e, view, pu);
    }
}

/// Characters of one line of an opened row that are laid out (the rest is clipped by the box anyway).
const LINE_CUT: usize = 300;

/// The opened row's detail: facts, the full text in its own scroll box, its length.
fn detail(ui: &mut Ui, row: Rect, e: &Event, view: &View, pu: &mut PageUi) {
    let d = r(row.min.x + 1.0, row.max.y, row.width() - 2.0, OPEN_H);
    ui.painter().rect_filled(d, 0.0, theme::BG_SURFACE);
    if record::active() {
        record::push(Element::new("box", d).fill(theme::BG_SURFACE));
    }
    let side = egui::Stroke::new(2.0, theme::INK);
    ui.painter()
        .line_segment([d.min, egui::pos2(d.min.x, d.max.y)], side);
    ui.painter()
        .line_segment([egui::pos2(d.max.x, d.min.y), d.max], side);
    ui.painter()
        .line_segment([egui::pos2(d.min.x, d.max.y), d.max], side);
    let mut x = d.min.x + 13.0;
    let y = d.min.y + 10.0;
    let a = view.log.agents[e.agent]
        .key
        .split('#')
        .next()
        .unwrap_or("")
        .to_string();
    let mut facts: Vec<(&str, String)> = vec![("Agent", a)];
    if let Some(t) = &e.tool {
        facts.push(("Tool", t.clone()));
    }
    if let Some(id) = &e.tool_use_id {
        let short = if id.chars().count() > 14 {
            let h: String = id.chars().take(10).collect();
            let t: String = id
                .chars()
                .rev()
                .take(3)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            format!("{h}…{t}")
        } else {
            id.clone()
        };
        facts.push(("tool_use_id", short));
    }
    let lab_st = style(Face::Sans400, 12.0, 18.0);
    for (l, v) in &facts {
        let lw = tw(ui, l, &lab_st);
        let vw = tw(ui, v, &M12_18);
        kit::put_wt(ui, x, y, l, &lab_st, theme::INK, 400, Some(lw + 3.5 + vw));
        if record::active() {
            record::push(
                Element::new("text", r(x + lw + 3.5, y + 1.0, vw, 16.0))
                    .text(v)
                    .font("JetBrains Mono", 12.0, 500),
            );
        }
        kit::plain(ui, egui::pos2(x + lw + 3.5, y), v, &M12_18, theme::INK);
        x += lw + 3.5 + vw + 16.0;
    }
    let why = format!("{}: {}", e.level.name(), e.reason);
    let wst = style(Face::Sans700, 12.0, 18.0);
    let lw = tw(ui, "Lý do level", &lab_st);
    let ww = tw(ui, &why, &wst);
    kit::put_wt(
        ui,
        x,
        y,
        "Lý do level",
        &lab_st,
        theme::INK,
        400,
        Some(lw + 3.5 + ww),
    );
    kit::plain(ui, egui::pos2(x + lw + 3.5, y), &why, &wst, theme::INK);
    if record::active() {
        record::push(
            Element::new("text", r(x + lw + 3.5, y + 1.0, ww, 15.0))
                .text(&why)
                .font("Be Vietnam Pro", 12.0, 700),
        );
    }
    // the copy button
    let cw = tw(ui, "Sao chép", &kit::S12_16_500) + 23.0;
    let (_, copy, _) = kit::chip_h(
        ui,
        "copy",
        d.max.x - 14.0 - cw - 1.0,
        d.min.y + 10.0,
        "Sao chép",
        theme::BG_MUTED,
        false,
        false,
        0.0,
        22.0,
    );
    if copy {
        ui.ctx().copy_text(e.detail.clone());
    }
    // the text box
    let bx = r(d.min.x + 13.0, d.min.y + 40.0, d.width() - 28.0, 112.0);
    boxed(
        ui,
        bx,
        theme::BG_SURFACE,
        theme::BORDER_THIN,
        8.0,
        0.0,
        "box",
    );
    let lines: Vec<&str> = e.detail.lines().collect();
    let total = lines.len().max(1);
    let visible = 6usize;
    let max_scroll = total.saturating_sub(visible) as f32;
    if ui
        .input(|i| i.pointer.hover_pos())
        .is_some_and(|p| bx.contains(p))
    {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy != 0.0 {
            pu.open_scroll = (pu.open_scroll - dy / 18.0).clamp(0.0, max_scroll);
        }
    }
    let first = pu.open_scroll.round() as usize;
    // every line is drawn (the box clips them): the text box is a scroll area, not a cut copy
    let old_clip = ui.clip_rect();
    ui.set_clip_rect(bx.shrink(1.0).intersect(old_clip));
    let top = pu.open_scroll.floor();
    for (k, l) in lines.iter().enumerate() {
        let ly = bx.min.y + 9.0 + 18.0 * (k as f32 - top);
        let cell = r(bx.min.x + 11.0, ly, bx.width() - 34.0, 18.0);
        // only the lines in view are laid out, and a long line is cut before it is fitted: a 20 000
        // character line must not cost a layout per character
        if ly > bx.min.y - 18.0 && ly < bx.max.y {
            let head: String = l.chars().take(LINE_CUT).collect();
            let shown = kit::fit(ui, &head, &M12_18, cell.width());
            kit::plain(ui, cell.min, &shown, &M12_18, theme::INK);
        }
        if record::active() {
            let full: String = l.trim_start().chars().take(2000).collect();
            record::push(
                Element::new("text", cell)
                    .text(&full)
                    .font("JetBrains Mono", 12.0, 500),
            );
        }
    }
    ui.set_clip_rect(old_clip);
    if max_scroll > 0.0 {
        let tr = r(bx.max.x - 14.0, bx.min.y + 7.0, 10.0, bx.height() - 14.0);
        boxed(
            ui,
            tr,
            theme::BG_MUTED,
            theme::BORDER_THIN,
            9999.0,
            0.0,
            "box",
        );
        let th = (tr.height() * visible as f32 / total as f32).clamp(6.0, tr.height());
        let ty = tr.min.y + (tr.height() - th) * (pu.open_scroll / max_scroll);
        boxed(
            ui,
            r(tr.min.x - 0.5, ty, 11.0, th),
            theme::BUTTER,
            theme::BORDER_THIN,
            9999.0,
            0.0,
            "box",
        );
    }
    let last = (first + visible).min(total);
    let cap = format!(
        "{} ký tự · dòng {}–{} / {} · cuộn trong khung này, trang không cuộn theo",
        kit::num(e.detail_chars as u64),
        first + 1,
        last,
        total
    );
    put(ui, bx.min.x, bx.max.y + 4.0, &cap, &S12_20, theme::INK);
    let _ = text::width;
    let _: Option<Pos2> = None;
}

/// The menu under a dropdown button: the values that exist in the log, one click adds a term.
fn dropdown(
    ui: &mut Ui,
    which: u8,
    x: f32,
    y: f32,
    view: &View,
    pu: &mut PageUi,
    lock: Option<usize>,
) {
    let mut items: Vec<(Key, String)> = Vec::new();
    let log = &view.log;
    match which {
        0 => {
            let mut seen = std::collections::BTreeSet::new();
            for a in &log.agents {
                if seen.insert(a.name.clone()) {
                    items.push((Key::Agent, a.name.clone()));
                }
            }
        }
        1 => {
            let mut seen = std::collections::BTreeSet::new();
            for e in log
                .events
                .iter()
                .filter(|e| lock.is_none_or(|a| e.agent == a))
            {
                if seen.insert(e.kind.clone()) {
                    items.push((Key::Kind, e.kind.clone()));
                }
            }
        }
        _ => {
            for g in super::tools::groups(view, lock) {
                for it in g.items.iter().take(8) {
                    if let super::tools::Pick::Term(k, v) = &it.pick {
                        items.push((*k, v.clone()));
                    }
                }
            }
        }
    }
    items.truncate(14);
    let w = 220.0;
    let rect = r(
        (x + 0.0).min(ui.ctx().content_rect().max.x - w - 8.0),
        y,
        w,
        8.0 + 24.0 * items.len().max(1) as f32,
    );
    let mut chosen: Option<(Key, String)> = None;
    egui::Area::new(Id::unique("sess2-menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(rect.min)
        .show(ui.ctx(), |ui| {
            boxed(ui, rect, theme::BG_SURFACE, 2.0, 8.0, 2.0, "box");
            for (i, (k, v)) in items.iter().enumerate() {
                let row = r(
                    rect.min.x + 4.0,
                    rect.min.y + 4.0 + 24.0 * i as f32,
                    w - 8.0,
                    24.0,
                );
                let resp = ui.interact(row, Id::unique(("menu-item", i)), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(row, 4.0, theme::BG_MUTED);
                }
                put(
                    ui,
                    row.min.x + 8.0,
                    row.min.y,
                    &kit::fit(ui, v, &kit::M12, w - 24.0),
                    &kit::M12,
                    theme::INK,
                );
                if resp.clicked() {
                    chosen = Some((*k, v.clone()));
                }
            }
            if items.is_empty() {
                put(
                    ui,
                    rect.min.x + 12.0,
                    rect.min.y + 4.0,
                    "Chưa có giá trị nào",
                    &S12_20,
                    theme::INK_SECONDARY,
                );
            }
        });
    if let Some((k, v)) = chosen {
        let q = pu.query.with_term(k, &v);
        pu.set_query(q);
        pu.menu = None;
    } else if ui.input(|i| i.pointer.any_click()) {
        let p = ui.input(|i| i.pointer.interact_pos());
        if p.is_some_and(|p| !(rect.contains(p) || (p.y < y && p.y > y - 40.0))) {
            pu.menu = None;
        }
    }
}

/// Draws the caption; text between backticks is the query, set in mono.
fn caption_line(ui: &Ui, x: f32, y: f32, w: f32, cap: &str) {
    let parts: Vec<&str> = cap.split('`').collect();
    if parts.len() != 3 {
        kit::in_box(
            ui,
            r(x, y, w, 21.0),
            egui::pos2(x, y),
            cap,
            &S13_20,
            theme::INK,
        );
        return;
    }
    let (a, q, b) = (parts[0], parts[1], parts[2]);
    let aw = tw(ui, a, &S13_20);
    let qw = tw(ui, q, &M13_20);
    kit::plain(ui, egui::pos2(x, y), a, &S13_20, theme::INK);
    kit::plain(ui, egui::pos2(x + aw, y + 1.0), q, &M13_20, theme::INK);
    kit::plain(ui, egui::pos2(x + aw + qw, y), b, &S13_20, theme::INK);
    if record::active() {
        record::push(
            Element::new("text", r(x, y, w, 21.0))
                .text(&format!("{}{}", a, b).replace("  ", " "))
                .font("Be Vietnam Pro", 13.0, 400),
        );
        record::push(
            Element::new("text", r(x + aw, y + 2.0, qw, 17.0))
                .text(q)
                .font("JetBrains Mono", 13.0, 500),
        );
    }
}

/// What the parent's task notice says about the agent whose page this is (real data only).
fn parent_notice(view: &View, agent_page: Option<&str>) -> Option<String> {
    let key = agent_page?;
    let n = &view.log.agents.iter().find(|x| x.key == key)?.notified;
    if view.sample || (n.tokens.is_none() && n.tool_uses.is_none() && n.duration_ms.is_none()) {
        return None;
    }
    Some(format!(
        "parent báo: {} token (request cuối) · {} tool · {}",
        n.tokens.map_or("–".into(), kit::num),
        n.tool_uses.map_or("–".into(), |t| t.to_string()),
        n.duration_ms.map_or("–".into(), |d| kit::dur(d as i64)),
    ))
}

/// The caption under the table, with the parent's figures after it on an agent's page.
pub fn caption(
    view: &View,
    pu: &PageUi,
    hits: &[usize],
    c: &super::Counts,
    agent_page: Option<&str>,
    no_subagents: bool,
) -> Option<String> {
    let base = caption_base(view, pu, hits, c, agent_page, no_subagents);
    match (base, parent_notice(view, agent_page)) {
        (Some(b), Some(n)) => Some(format!("{b} · {n}")),
        (None, Some(n)) => Some(n),
        (b, None) => b,
    }
}

/// The caption under the table (None: the board shows none).
fn caption_base(
    view: &View,
    pu: &PageUi,
    hits: &[usize],
    c: &super::Counts,
    agent_page: Option<&str>,
    no_subagents: bool,
) -> Option<String> {
    if view.loading.is_some() {
        return Some("Bộ lọc dùng được sau khi đọc xong".into());
    }
    if hits.is_empty() && !view.log.events.is_empty() {
        return Some("0 sự kiện khớp".into());
    }
    if pu.open.is_some() {
        return Some("Bấm lại hàng để thu gọn · phím ↑ ↓ đổi hàng · Enter mở hoặc thu".into());
    }
    if pu.show_debug {
        let first = (pu.scroll / ROW_H) as usize;
        let shown = (c.result.saturating_sub(first)).clamp(1, 17);
        let (a, b) = match &view.fixed {
            Some(f) if pu.pristine => f.rows.unwrap_or((first + 1, first + shown)),
            _ => (first + 1, first + shown),
        };
        return Some(format!(
            "Hàng {} – {} / {} · cuộn ảo: chỉ dựng {} hàng · debug = bản ghi nội bộ của Claude Code (api-request, data-flow-records, file-history-snapshot)",
            kit::num(a as u64),
            kit::num(b as u64),
            kit::num(c.result as u64),
            if view.sample { 40 } else { pu.drawn.max(1) }
        ));
    }
    if let Some(a) = agent_page {
        let _ = a;
        if view
            .log
            .agents
            .iter()
            .any(|x| x.state == kit_usage::session_log::AgentState::Running)
            && c.result <= 4
            && view.fixed.is_some()
        {
            return Some("Agent này chưa gọi tool nào · thinking bị bỏ khỏi transcript được báo ngay trong hàng".into());
        }
        return Some("Log của riêng agent này · không hiện cột Agent · debug ẩn".into());
    }
    if !pu.query.terms.is_empty() || !pu.query.words.is_empty() {
        return Some(format!(
            "{} sự kiện khớp `{}` · sắp xếp theo thời gian · hàng error tô coral",
            kit::num(c.result as u64),
            pu.query.to_text()
        ));
    }
    if no_subagents {
        return Some("Phiên không có subagent: chỉ có agent main".into());
    }
    None
}

/// An agent key as the lock chip and the query box show it: 28 characters at most, then `…`.
fn short_key(key: &str) -> String {
    // a CJK letter is about two narrow ones wide
    let mut used = 0usize;
    let mut out = String::new();
    for c in key.chars() {
        used += if (c as u32) < 0x2E80 { 1 } else { 2 };
        if used > 28 {
            return out + "…";
        }
        out.push(c);
    }
    out
}

/// The example the empty query box shows: it names `main` when the session has no subagent.
fn example(view: &View) -> String {
    if view.log.agents.len() <= 1 {
        "ví dụ: agent:main level:warning tool:Bash …".to_string()
    } else {
        "ví dụ: agent:kk-advisor level:error tool:Bash …".to_string()
    }
}
