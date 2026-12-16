//! The loaded-vs-used screen (board `Loaded`): what Claude Code loads at the start of a session,
//! the tokens each item costs, which ones were never called, and a Turn off button on each row.
//! The sample and the real data fill the same `sample::loaded::Data`, so there is one drawing
//! path. Geometry is the board's (`design/spec/Loaded.md`): the page starts at the content origin
//! + 24 px, three tiles of 100 px, then one card with five tabs and rows of 42 px.

pub mod data;

use super::turnoff;
use crate::sample::loaded::{Data, Row};
use crate::state::{Route, State};
use crate::theme::{self, Face, TextStyle};
use crate::widgets::statecard::{self, Spec};
use crate::widgets::{
    button::{self, Tint},
    card::Card,
    header, icon, paint_box, pill, pillbtn,
    record::{self, Element},
    text,
};
use egui::{Align2, Id, Pos2, Rect, Ui, Vec2};

/// The padding in px from the content edge to the title and the cards.
const PAD: f32 = 24.0;
/// The space in px between the three tiles.
const GAP: f32 = 16.0;
/// The height in px of one row of the list.
pub const ROW_H: f32 = 42.0;
/// The height in px of the sentence under the unused list.
const NOTE_H: f32 = 28.0;

/// The five tabs of the board, in order; the first three show a count.
pub const TAB_ALL: usize = 0;
/// The index of the tab that lists the unused items.
pub const TAB_UNUSED: usize = 1;
/// The index of the tab that lists the skills.
pub const TAB_SKILLS: usize = 2;
/// The index of the tab that lists the MCP servers.
pub const TAB_MCP: usize = 3;
/// The index of the tab that lists the plugins.
pub const TAB_PLUGINS: usize = 4;

/// `.nb-rays{animation:nb-blink 1.4s steps(2,jump-none) infinite}` (the rays of the bulb sticker).
pub const RAYS_BLINK_SECONDS: f32 = 1.4;
/// `@keyframes nb-blink{0%{opacity:1}50%{opacity:.3}100%{opacity:1}}`
pub const RAYS_LOW_OPACITY: f32 = 0.3;

/// The width of the Turn off button on the board (16 px of padding each side and the label as
/// Chrome sets it; egui sets the same label about 4 px narrower).
pub const TURN_OFF_W: f32 = 89.61;

/// The 15 px monospace style of the names; the other row styles are based on it.
const MONO15: TextStyle = TextStyle {
    face: Face::Mono500,
    size: 15.0,
    line: 24.0,
    spacing_em: 0.0,
    upper: false,
};
/// The 15 px sans style of names with letters the monospace font lacks.
const SANS15: TextStyle = TextStyle {
    face: Face::Sans500,
    ..MONO15
};
/// The 32 px style of the big numbers on the tiles, from the theme's number style.
const NUM32: TextStyle = TextStyle {
    size: 32.0,
    ..theme::T_NUM
};

/// A name with letters the monospace font lacks (Vietnamese) is set in the sans face.
fn name_style(s: &str) -> TextStyle {
    if s.is_ascii() {
        MONO15
    } else {
        SANS15
    }
}

// ---------------------------------------------------------------------------------- formatting

/// Tokens as the board writes them in this screen: in thousands with one decimal (0.3k); under
/// 100 tokens the plain number.
pub fn fmt_k(n: u64) -> String {
    if n >= 1_000_000 {
        super::usage::fmt_tokens(n)
    } else if n < 100 {
        // 7 tokens are not 0.0k
        n.to_string()
    } else {
        format!("{:.1}k", n as f64 / 1_000.0)
    }
}

/// The limit as the board writes it: 25k, or 27.5k when it is not a round number.
pub fn fmt_limit(n: u64) -> String {
    if n.is_multiple_of(1_000) && n < 1_000_000 {
        format!("{}k", n / 1_000)
    } else {
        fmt_k(n)
    }
}

/// A count in words for the sentence under the list ("Chín mục"), digits above ten.
fn count_word(n: usize) -> String {
    const W: [&str; 11] = [
        "Không", "Một", "Hai", "Ba", "Bốn", "Năm", "Sáu", "Bảy", "Tám", "Chín", "Mười",
    ];
    W.get(n).map_or_else(|| n.to_string(), |w| w.to_string())
}

/// The label of an item kind in its pill.
pub fn kind_label(kind: &str) -> String {
    match kind {
        "mcp" => "MCP".into(),
        "skill" => "Skill".into(),
        "plugin" => "Plugin".into(),
        "agent" => "Agent".into(),
        "connector" => "Connector".into(),
        "desktop" => "Desktop".into(),
        "tool" => "Tool".into(),
        other => other.to_string(),
    }
}

/// The rows a tab shows.
pub fn rows_of(d: &Data, tab: usize) -> Vec<&Row> {
    d.rows
        .iter()
        .filter(|r| match tab {
            TAB_UNUSED => r.unused(),
            TAB_SKILLS => r.kind == "skill",
            TAB_MCP => r.kind == "mcp",
            TAB_PLUGINS => r.kind == "plugin",
            _ => true,
        })
        .collect()
}

/// The labels of the five tabs; the all and unused tabs show their counts.
pub fn tab_labels(d: &Data) -> [String; 5] {
    [
        format!("Tất cả ({})", d.rows.len()),
        format!("Chưa dùng ({})", d.unused().len()),
        "Skills".into(),
        "MCP servers".into(),
        "Plugins".into(),
    ]
}

/// The chosen tab; "Chưa dùng" until one is clicked.
pub fn tab(st: &State) -> usize {
    st.filters
        .loaded_chips
        .iter()
        .position(|&on| on)
        .unwrap_or(TAB_UNUSED)
}

/// Makes the tab at index i the only one selected.
pub fn set_tab(st: &mut State, i: usize) {
    st.filters.loaded_chips = (0..5).map(|k| k == i).collect();
}

/// The sentence under the unused list.
pub fn note(d: &Data) -> String {
    let used = d.rows.len() - d.unused().len();
    let n = d.unused().len();
    let cost = match d.unused_tokens() {
        Some(t) if d.unused_unmeasured() > 0 => format!(
            "{} mục trên cộng lại tốn ít nhất {} tokens mỗi lần bắt đầu phiên ({} mục chưa đo).",
            count_word(n),
            fmt_k(t),
            d.unused_unmeasured()
        ),
        Some(t) => format!(
            "{} mục trên cộng lại tốn {} tokens mỗi lần bắt đầu phiên.",
            count_word(n),
            fmt_k(t)
        ),
        None => format!("{} mục trên chưa đo được số token.", count_word(n)),
    };
    if used == 0 {
        cost
    } else {
        format!("{used} mục đang dùng nằm ở tab Tất cả. {cost}")
    }
}

/// Why Turn off stays disabled for a row, in words for the row; `None` when it can be pressed.
pub fn block_reason(r: &Row) -> Option<String> {
    if r.ambiguous {
        return Some(
            "ambiguous name: another loaded item spells the same, so the count is shared".into(),
        );
    }
    if r.controllable == "no" {
        return Some("kanban-kit không tắt được mục này từ đây".into());
    }
    if turnoff::scope_flag(&r.scope).is_none() {
        return Some(format!(
            "phạm vi {} không đổi được từ đây, sửa trong file cấu hình",
            r.scope
        ));
    }
    None
}

/// Adds the element to the recording of the screen, when a recording is running.
fn rec(e: Element) {
    if record::active() {
        record::push(e);
    }
}

// ------------------------------------------------------------------------------------- the bulb

/// The opacity of the rays at `t` seconds: the keyframes 1, 0.3, 1 with `steps(2, jump-none)` in
/// each half, so the rays are full for the first quarter of the cycle, dim for the middle half and
/// full again for the last quarter.
pub fn rays_opacity(t: f32) -> f32 {
    let p = (t % RAYS_BLINK_SECONDS) / RAYS_BLINK_SECONDS;
    if (0.25..0.75).contains(&p) {
        RAYS_LOW_OPACITY
    } else {
        1.0
    }
}

/// The bulb sticker next to the title, drawn from its layers so that the rays blink (without `bulb.rest`, which is only the ink shadow the
/// board's inline sticker does not have).
pub fn bulb(ui: &Ui, rect: Rect) {
    rec(Element::new("icon", rect).named("bulb"));
    let reduced = crate::widgets::motion::reduced(ui.ctx());
    let alpha = if reduced {
        1.0
    } else {
        if ui.input(|i| i.viewport().focused) != Some(false) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(33));
        }
        rays_opacity(ui.input(|i| i.time) as f32)
    };
    let drawn = Rect::from_min_size(rect.min, rect.size() * (50.0 / 48.0));
    for (layer, a) in [("bulb.rays", alpha), ("bulb.rest.over", 1.0)] {
        if let Some(bytes) = crate::icons::svg(layer) {
            egui::Image::from_bytes(crate::icons::uri(layer), bytes)
                .tint(egui::Color32::from_white_alpha((a * 255.0) as u8))
                .paint_at(ui, drawn);
        }
    }
}

// ----------------------------------------------------------------------------------------- show

/// Draws the screen with the data of this frame, read again after a minute at most.
pub fn show(ui: &mut Ui, st: &mut State, content: Rect) {
    let data = data::data_for(ui, st);
    draw(ui, st, content, &data);
    // an item was turned off and the list has not been read again: the "Đã tắt, chờ quét lại" state
    if !st.is_sample() {
        let ctx = ui.ctx().clone();
        let offs: Vec<&Row> = data
            .rows
            .iter()
            .filter(|r| turnoff::is_off(&ctx, r))
            .collect();
        if !offs.is_empty() {
            let saved: u64 = offs.iter().filter_map(|r| r.tokens).sum();
            let expected = data
                .start_tokens
                .map_or_else(|| "chưa đo".to_string(), |t| fmt_k(t.saturating_sub(saved)));
            statecard::notice(ui, content, &Spec::turned_off(&expected), 0);
        }
    }
}

/// Draws the title, the tiles and the list from the given data, without reading any folder.
pub fn draw(ui: &mut Ui, st: &mut State, content: Rect, d: &Data) {
    let x0 = content.min.x + PAD;
    let width = content.max.x - PAD - x0;
    let title = header::draw(
        ui,
        Pos2::new(x0, content.min.y + 30.5),
        Route::Loaded.title(),
        None,
    );
    bulb(
        ui,
        Rect::from_min_size(
            // 10 px after the title; the title is drawn about 2 px narrower than Chrome sets it
            Pos2::new(title.max.x + 12.0, title.min.y - 6.5),
            Vec2::splat(44.0),
        ),
    );
    let top = content.min.y + 91.0;
    if d.rows.is_empty() {
        empty(ui, Pos2::new(x0, top), d);
        return;
    }
    let tile_w = (width - 2.0 * GAP) / 3.0;
    let tiles = [
        (
            theme::BG_SURFACE,
            d.rows.len().to_string(),
            "mục đã tải".to_string(),
        ),
        (
            theme::BUTTER,
            format!("{} chưa dùng", d.unused().len()),
            "đã tải mà chưa dùng lần nào".to_string(),
        ),
        (
            theme::MINT,
            d.unused_tokens().map_or(
                // nothing unused is a real zero; unused but never measured is not
                if d.unused().is_empty() {
                    "0 tokens"
                } else {
                    "chưa đo"
                }
                .to_string(),
                |t| {
                    // a total that leaves unmeasured items out says so with a plus
                    let plus = if d.unused_unmeasured() > 0 { "+" } else { "" };
                    format!("{}{plus} tokens", fmt_k(t))
                },
            ),
            "có thể tiết kiệm".to_string(),
        ),
    ];
    for (i, (fill, num, label)) in tiles.iter().enumerate() {
        let r = Rect::from_min_size(
            Pos2::new(x0 + i as f32 * (tile_w + GAP), top),
            Vec2::new(tile_w, 100.0),
        );
        Card::default().fill(*fill).show(ui, ("loaded-tile", i), r);
        text::left(ui, r.min + Vec2::new(22.0, 21.0), num, &NUM32, theme::INK);
        text::left(
            ui,
            r.min + Vec2::new(22.0, 55.0),
            label,
            &theme::T_BODY,
            theme::INK,
        );
    }
    let big = Rect::from_min_max(
        Pos2::new(x0, top + 116.0),
        Pos2::new(content.max.x - PAD, content.max.y - PAD),
    );
    Card::default().show(ui, "loaded-list", big);
    list(ui, st, big, d);
}

/// Draws the five tabs and the rows of the current tab, with their scroll.
fn list(ui: &mut Ui, st: &mut State, big: Rect, d: &Data) {
    let x = big.min.x + 22.0;
    // the five tabs
    let labels = tab_labels(d);
    let cur = tab(st);
    let mut px = x;
    for (i, l) in labels.iter().enumerate() {
        let fill = if i == cur {
            theme::BUTTER_SOFT
        } else {
            theme::BG_SURFACE
        };
        let r = pillbtn::draw(
            ui,
            ("loaded-tab", i),
            Pos2::new(px, big.min.y + 16.0),
            l,
            fill,
        );
        px += pillbtn::width(ui, l) + 10.0;
        if r.clicked() && i != cur {
            set_tab(st, i);
        }
    }
    let cur = tab(st);
    let rows = rows_of(d, cur);
    let area = Rect::from_min_max(
        Pos2::new(x, big.min.y + 54.0),
        Pos2::new(big.max.x - 22.0, big.max.y - 16.0),
    );
    let with_note = cur == TAB_UNUSED && !rows.is_empty();
    let total = rows.len() as f32 * ROW_H + if with_note { NOTE_H } else { 0.0 };
    let max_scroll = (total - area.height()).max(0.0);
    let sid = Id::unique(("loaded-scroll", cur));
    let mut offset: f32 = ui.ctx().data(|m| m.get_temp(sid)).unwrap_or(0.0);
    if ui.rect_contains_pointer(area) {
        offset -= ui.input(|i| i.smooth_scroll_delta.y);
    }
    offset = offset.clamp(0.0, max_scroll);
    ui.ctx().data_mut(|m| m.insert_temp(sid, offset));

    let old = ui.clip_rect();
    ui.set_clip_rect(area.intersect(old));
    if rows.is_empty() {
        text::left(
            ui,
            area.min + Vec2::new(0.0, 8.0),
            "Không có mục nào ở tab này.",
            &theme::T_BODY_SM,
            theme::INK_SECONDARY,
        );
    }
    let mut clicked: Option<Row> = None;
    for (i, r) in rows.iter().enumerate() {
        let y = area.min.y + i as f32 * ROW_H - offset;
        if y + ROW_H < area.min.y || y > area.max.y {
            continue;
        }
        let rect = Rect::from_min_size(Pos2::new(area.min.x, y), Vec2::new(area.width(), ROW_H));
        if draw_row(ui, rect, r, ("loaded-row", cur, i)) {
            clicked = Some((*r).clone());
        }
    }
    if with_note {
        let y = area.min.y + rows.len() as f32 * ROW_H - offset;
        // the board's box is 28 px high: 8 px of padding, then the line
        let n = note(d);
        text::paint(
            ui,
            Pos2::new(area.min.x, y + 8.0),
            Align2::LEFT_TOP,
            &n,
            &theme::T_BODY_SM,
            theme::INK,
        );
        rec(Element::new(
            "text",
            Rect::from_min_size(Pos2::new(area.min.x, y), Vec2::new(area.width(), NOTE_H)),
        )
        .text(&n)
        .font(
            theme::T_BODY_SM.face.css_family(),
            theme::T_BODY_SM.size,
            theme::T_BODY_SM.face.weight(),
        ));
    }
    ui.set_clip_rect(old);
    if let Some(row) = clicked {
        turnoff::open(ui.ctx(), st, row);
    }
}

/// One row: its kind, name, state, how often it was loaded and called, its tokens and Turn off.
/// Returns whether Turn off was clicked.
fn draw_row(ui: &mut Ui, rect: Rect, r: &Row, id: (&str, usize, usize)) -> bool {
    let unused = r.unused();
    let off = turnoff::is_off(ui.ctx(), r);
    if unused {
        paint_box(ui, rect, theme::BUTTER_SOFT, 0.0, 0.0, 0.0);
        rec(Element::new("shape", rect)
            .fill(theme::BUTTER_SOFT)
            .named("row"));
    }
    // the 1.5 px ink line under every row (Chrome snaps it to one pixel)
    ui.painter().rect_filled(
        Rect::from_min_max(Pos2::new(rect.min.x, rect.max.y - 1.0), rect.max),
        0.0,
        theme::INK,
    );
    let o = rect.min;
    // the kind, in a pill 74 px wide
    let kind = kind_label(&r.kind);
    let kr = Rect::from_min_size(o + Vec2::new(10.0, 8.5), Vec2::new(74.0, 24.0));
    paint_box(
        ui,
        kr.round(),
        theme::BG_MUTED,
        theme::BORDER_THIN,
        theme::RADIUS_PILL,
        0.0,
    );
    text::centered(ui, kr, &kind, &theme::T_PILL, theme::INK);
    rec(Element::new("pill", kr)
        .text(&kind)
        .fill(theme::BG_MUTED)
        .border(theme::BORDER_THIN)
        .radius(theme::RADIUS_PILL)
        .font(
            theme::T_PILL.face.css_family(),
            theme::T_PILL.size,
            theme::T_PILL.face.weight(),
        ));
    // the name, cut at its 210 px
    let ns = name_style(&r.name);
    let shown = fit(ui, &r.name, &ns, 210.0);
    text::left(ui, o + Vec2::new(98.0, 8.5), &shown, &ns, theme::INK);
    // the state
    let (label, tone, dot) = if off {
        ("Đã tắt, chờ quét lại", pill::Tone::Success, false)
    } else if unused {
        ("Chưa dùng", pill::Tone::Warning, true)
    } else {
        ("Đang dùng", pill::Tone::Success, true)
    };
    let pr = pill::draw(ui, o + Vec2::new(322.0, 9.0), label, tone, dot);
    if dot {
        let d = Rect::from_min_size(
            Pos2::new(pr.min.x + 11.0, pr.center().y - 4.0),
            Vec2::splat(8.0),
        );
        rec(Element::new("shape", d)
            .fill(tone.dot())
            .border(theme::BORDER_THIN)
            .radius(4.0)
            .named("dot"));
    }
    let block = block_reason(r);
    // what the row says about use (or why it cannot be turned off)
    let info = match &block {
        Some(b) => b.clone(),
        None => format!("đã tải ở {} phiên · dùng {} lần", r.sessions, r.used),
    };
    let info = fit(ui, &info, &theme::T_BODY, 468.39);
    text::left(
        ui,
        o + Vec2::new(446.0, 8.5),
        &info,
        &theme::T_BODY,
        theme::INK_SECONDARY,
    );
    // the tokens it adds, right-aligned in 70 px
    let tokens = r
        .tokens
        .map_or("chưa đo".to_string(), |t| format!("+{}", fmt_k(t)));
    let tw = text::width(ui, &tokens, &MONO15_B);
    let tbox = Rect::from_min_size(
        Pos2::new(rect.max.x - 10.0 - TURN_OFF_W - 14.0 - 70.0, o.y + 8.5),
        Vec2::new(70.0, 24.0),
    );
    text::paint(
        ui,
        Pos2::new(tbox.max.x - tw, tbox.min.y),
        Align2::LEFT_TOP,
        &tokens,
        &MONO15_B,
        theme::INK,
    );
    rec(Element::new("text", tbox).text(&tokens).font(
        MONO15_B.face.css_family(),
        MONO15_B.size,
        MONO15_B.face.weight(),
    ));
    // Turn off
    let bw = TURN_OFF_W;
    let br = Rect::from_min_size(
        Pos2::new(rect.max.x - 10.0 - bw, o.y + 3.5),
        Vec2::new(bw, 34.0),
    );
    let enabled = block.is_none() && !off;
    let resp = button::draw_in(ui, id, br, "Turn off", Tint::Secondary, enabled);
    // keep the click inside the visible part of a scrolled list
    enabled && resp.clicked()
}

/// The 15 px monospace style of the token figure on a row.
const MONO15_B: TextStyle = TextStyle {
    face: Face::Mono500,
    ..MONO15
};

/// `s` cut with an ellipsis so that it fits in `max` px.
pub fn fit(ui: &Ui, s: &str, style: &TextStyle, max: f32) -> String {
    if text::width(ui, s, style) <= max {
        return s.to_string();
    }
    let mut out: String = s.to_string();
    while !out.is_empty() && text::width(ui, &format!("{out}…"), style) > max {
        out.pop();
    }
    format!("{out}…")
}

// ------------------------------------------------------------------------------------ empty card

/// Splits the text into lines of at most max px, breaking between words.
fn wrap(ui: &Ui, s: &str, style: &TextStyle, max: f32) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for w in s.split_whitespace() {
        let next = if cur.is_empty() {
            w.to_string()
        } else {
            format!("{cur} {w}")
        };
        if !cur.is_empty() && text::width(ui, &next, style) > max {
            out.push(std::mem::take(&mut cur));
            cur = w.to_string();
        } else {
            cur = next;
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// The state card of the States board: a project with nothing to compare against, or a folder
/// that could not be read.
fn empty(ui: &mut Ui, o: Pos2, d: &Data) {
    let (title, body) = match &d.note {
        Some(n) => ("Không thể đọc log".to_string(), n.clone()),
        None => (
            "Dự án trống".to_string(),
            "Chưa có phiên nào. Chạy Claude Code trong thư mục dự án rồi quay lại, app tự đọc phiên mới."
                .to_string(),
        ),
    };
    let r = Rect::from_min_size(o, Vec2::new(277.0, 184.66));
    Card::default().show(ui, "loaded-empty", r);
    let c = r.center().x;
    let icon_r = Rect::from_min_size(Pos2::new(c - 20.0, r.min.y + 24.33), Vec2::splat(40.0));
    icon::draw(ui, icon_r, "flower");
    text::draw(
        ui,
        Pos2::new(c, r.min.y + 70.33 + 12.0),
        Align2::CENTER_CENTER,
        &title,
        &theme::T_H3,
        theme::INK,
    );
    for (i, l) in wrap(ui, &body, &theme::T_BODY_SM, 233.0).iter().enumerate() {
        text::left(
            ui,
            Pos2::new(r.min.x + 22.0, r.min.y + 100.33 + 20.0 * i as f32),
            l,
            &theme::T_BODY_SM,
            theme::INK,
        );
    }
}
