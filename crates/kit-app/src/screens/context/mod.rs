//! The Start context screen (board `Context`): how many tokens Claude Code loads before the first
//! prompt, two stored runs side by side against the limit, what each is made of, the biggest
//! change between them and what turning it off would give. The sample and the real data fill the
//! same `sample::context::Data`, so there is one drawing path. Geometry is the board's
//! (`design/spec/Context.md`): padding 24, a 12-column grid with 16 px gaps, rows of 1.1 / 1.1 /
//! 0.7 parts, cards with 16 px of padding on top and 20 px at the sides.

pub mod data;

use super::loaded::{fmt_k, fmt_limit};
use crate::sample::context::{Data, Run};
use crate::state::{Route, State};
use crate::theme::{self, Face, TextStyle};
use crate::widgets::statecard::{self, Spec};
use crate::widgets::{
    button::{self, Tint},
    card::Card,
    field, glyph, header, icon, meter, paint_box, pill, pillbtn,
    record::{self, Element},
    text,
};
use egui::{Color32, CornerRadius, Id, Pos2, Rect, Sense, Ui, Vec2};

/// The padding in px from the content edge to the title and the cards.
const PAD: f32 = 24.0;
/// The space in px between the cards.
const GAP: f32 = 16.0;
/// The padding of a card at the left and the right.
const CARD_X: f32 = 22.0;
/// The width in px of the area the detail bars are laid out in (the board's flex box).
const DETAIL_W: f32 = 990.0;
/// The most runs a picker lists (the newest ones), so the list fits in the window.
const LIST_MAX: usize = 12;
/// The tokens one full track stands for are rounded up to this many (30k on the board).
const SCALE_STEP: u64 = 5_000;

/// The 40 px number of a run card (`span.num`).
const NUM40: TextStyle = TextStyle {
    face: Face::Display700,
    size: 40.0,
    line: 34.0,
    spacing_em: -0.01,
    upper: false,
};
/// The 20 px bold line of the two bottom cards.
const BOLD20: TextStyle = TextStyle {
    face: Face::Display700,
    size: 20.0,
    line: 26.0,
    spacing_em: 0.0,
    upper: false,
};
/// The 15 px figure at the end of a detail row (`b.mono`).
const MONO15: TextStyle = TextStyle {
    face: Face::Mono500,
    size: 15.0,
    line: 24.0,
    spacing_em: 0.0,
    upper: false,
};

/// The four sources a run is cut into, in the order of the legend: name in the legend, name in
/// the detail chips, colour.
pub const SOURCES: [(&str, &str, Color32); 4] = [
    ("System", "System prompt", theme::LAVENDER),
    ("CLAUDE.md", "CLAUDE.md", theme::BUTTER),
    ("Skills", "Skills", theme::MINT),
    ("MCP servers", "MCP servers", theme::BLUSH),
];

// ---------------------------------------------------------------------------------- formatting

/// A token count with thousands separators: 24,999.
pub fn fmt_exact(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `n` as the board writes it (21.4k), or with every digit (24,999) when another of `others` would
/// read the same and is not the same number.
pub fn fmt_n(n: u64, others: &[u64]) -> String {
    if others.iter().any(|&o| o != n && fmt_k(o) == fmt_k(n)) {
        fmt_exact(n)
    } else {
        fmt_k(n)
    }
}

/// A difference with its sign: `+6.5k`, `-3.4k`.
pub fn fmt_delta(d: i64) -> String {
    let n = fmt_k(d.unsigned_abs());
    if d < 0 {
        format!("-{n}")
    } else {
        format!("+{n}")
    }
}

/// `2026-12-12T09:00:00Z` as `12 thg 12`.
pub fn date_label(at: &str) -> String {
    let d = at.get(..10).unwrap_or("");
    let mut p = d.split('-');
    match (p.next(), p.next(), p.next()) {
        (Some(_), Some(m), Some(day)) => match (m.parse::<u32>(), day.parse::<u32>()) {
            (Ok(m), Ok(day)) => format!("{day} thg {m}"),
            _ => "chưa rõ ngày".into(),
        },
        _ => "chưa rõ ngày".into(),
    }
}

/// The name of an item kind in the biggest-change line.
fn kind_name(kind: &str) -> String {
    match kind {
        "mcp" => "MCP server".into(),
        "skill" => "Skill".into(),
        "plugin" => "Plugin".into(),
        "agent" => "Agent".into(),
        "connector" => "Connector".into(),
        "desktop_tool" | "desktop" => "Desktop tool".into(),
        "tool" => "Tool".into(),
        "claude_md" => "CLAUDE.md".into(),
        other => other.to_string(),
    }
}

/// The tokens of a run in each of the four sources; `None` for a source the run does not record
/// (a run stored without pieces records none; CLAUDE.md is recorded only when a piece says so).
/// The system prompt is what is left of the total after the other three, so agents, tools and
/// plugins are counted there.
pub fn sources(r: &Run) -> [Option<u64>; 4] {
    if r.pieces.is_empty() {
        return [None; 4];
    }
    let of = |k: &str| -> Option<u64> {
        let mut it = r.pieces.iter().filter(|p| p.kind == k).peekable();
        it.peek()?;
        Some(it.fold(0u64, |a, p| a.saturating_add(p.tokens)))
    };
    let md = of("claude_md");
    let skills = of("skill").unwrap_or(0);
    let mcp = of("mcp").unwrap_or(0);
    // pieces that add up to more than the total do not say what the system prompt is
    let known = md.unwrap_or(0).saturating_add(skills).saturating_add(mcp);
    [r.tokens.checked_sub(known), md, Some(skills), Some(mcp)]
}

/// The tokens one full track stands for: the biggest of the limit and the two runs, plus a
/// little, rounded up to 5k (30k for the board's 27.9k).
pub fn scale(limit: u64, runs: &[u64]) -> u64 {
    // a store may hold any number: stay far from the end of u64 and f64
    const TOP: u64 = 1_000_000_000_000_000;
    let top = runs
        .iter()
        .copied()
        .chain([limit])
        .max()
        .unwrap_or(1)
        .min(TOP);
    ((top as f64 * 1.05 / SCALE_STEP as f64).ceil() as u64).max(1) * SCALE_STEP
}

/// What the limit says about a run's tokens: the pill label and its tone.
pub fn limit_pill(tokens: u64, limit: u64) -> (String, pill::Tone) {
    if tokens > limit {
        let by = tokens - limit;
        let by = if by < 1_000 {
            by.to_string()
        } else {
            fmt_k(by)
        };
        (format!("Vượt {by}"), pill::Tone::Danger)
    } else if tokens == limit {
        ("Đúng giới hạn".into(), pill::Tone::Success)
    } else {
        ("Dưới giới hạn".into(), pill::Tone::Success)
    }
}

/// What turning off the biggest change gives: the sentence and whether it passes. Turning an item
/// off takes away all its tokens in B (`off_tokens`), not only what it grew by. `None` when the
/// biggest change is not a growth, so there is nothing to turn off.
pub fn simulation(
    b_tokens: u64,
    grew_by: i64,
    off_tokens: u64,
    limit: u64,
) -> Option<(String, bool)> {
    if grew_by <= 0 {
        return None;
    }
    let after = b_tokens.saturating_sub(off_tokens);
    let n = fmt_n(after, &[limit]);
    Some(if after <= limit {
        (format!("Tắt đi còn {n}, dưới giới hạn"), true)
    } else {
        (format!("Tắt đi còn {n}, vẫn vượt giới hạn"), false)
    })
}

// ------------------------------------------------------------------------------------- state

/// What the screen remembers between frames: the two runs picked, the open picker and the last
/// message of a control.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sel {
    /// The id of the run in the A slot.
    pub a: Option<u32>,
    /// The id of the run in the B slot.
    pub b: Option<u32>,
    /// Whether the two ids were set (from the data, or by the owner).
    pub init: bool,
    /// The picker whose list is open: 0 for A, 1 for B.
    pub open: Option<u8>,
    /// The sentence the last Save run or limit change gave back.
    pub msg: Option<String>,
    /// Whether that sentence is a refusal.
    pub bad: bool,
}

/// The egui id of the state.
fn sel_id() -> Id {
    Id::unique("context-sel")
}

/// The state of the screen as it is now.
pub fn sel_of(ctx: &egui::Context) -> Sel {
    ctx.data(|m| m.get_temp::<Sel>(sel_id()))
        .unwrap_or_default()
}

/// Remembers the state.
fn set_sel(ctx: &egui::Context, s: Sel) {
    ctx.data_mut(|m| m.insert_temp(sel_id(), s));
}

/// The state with its ids checked against the runs: unset or gone ids take the defaults.
fn checked(mut s: Sel, d: &Data) -> Sel {
    let (da, db) = d.default_pair();
    let gone = |x: Option<u32>| x.is_some_and(|i| d.run(i).is_none());
    if !s.init || gone(s.a) {
        s.a = da;
    }
    if !s.init || gone(s.b) {
        s.b = db;
    }
    s.init = true;
    s
}

// ----------------------------------------------------------------------------------------- show

/// Draws the screen with the data of this frame.
pub fn show(ui: &mut Ui, st: &mut State, content: Rect) {
    let d = data::data_for(ui, st);
    draw(ui, st, content, &d);
    // one of the two runs on show is over the limit: the "Vượt giới hạn" state (real data only;
    // the board of this screen has no such card)
    if !st.is_sample() {
        let sel = checked(sel_of(ui.ctx()), &d);
        let over = [sel.a, sel.b]
            .into_iter()
            .flatten()
            .filter_map(|i| d.run(i))
            .filter(|r| r.tokens > d.limit)
            .max_by_key(|r| r.tokens);
        if let Some(run) = over {
            statecard::notice(ui, content, &Spec::over_limit(run.tokens, d.limit), 0);
        }
    }
}

/// Records a text the way the board's DOM box has it (`rect` is that box, which can be taller than
/// the line), in the font of `style`.
fn rec_text(rect: Rect, s: &str, style: &TextStyle) {
    rec(Element::new("text", rect).text(s).font(
        style.face.css_family(),
        style.size,
        style.face.weight(),
    ));
}

/// Draws `s` at `pos` (top left of its line box) without recording it, and returns its box.
fn paint_text(ui: &Ui, pos: Pos2, s: &str, style: &TextStyle, color: Color32) -> Rect {
    text::paint(ui, pos, egui::Align2::LEFT_TOP, s, style, color)
}

/// Adds the element to the recording of the screen, when a recording is running.
fn rec(e: Element) {
    if record::active() {
        record::push(e);
    }
}

/// Draws the title row, the five cards and the pickers' lists from the given data.
pub fn draw(ui: &mut Ui, st: &mut State, content: Rect, d: &Data) {
    let ctx = ui.ctx().clone();
    let mut sel = checked(sel_of(&ctx), d);
    let x0 = content.min.x + PAD;
    let right = content.max.x - PAD;
    header::draw(
        ui,
        Pos2::new(x0, content.min.y + 30.5),
        Route::Context.title(),
        Some("nav-doc"),
    );
    let a = sel.a.and_then(|i| d.run(i));
    let b = sel.b.and_then(|i| d.run(i));
    let top_pills = title_pills(ui, &mut sel, d, a, b, right, content.min.y + PAD);
    let top = content.min.y + 91.0;
    let avail = content.max.y - PAD - top - 2.0 * GAP;
    let (h1, h3) = (avail * 1.1 / 2.9, avail * 0.7 / 2.9);
    let col = (right - x0 - GAP) / 2.0;
    let r_a = Rect::from_min_size(Pos2::new(x0, top), Vec2::new(col, h1));
    let r_b = Rect::from_min_size(Pos2::new(x0 + col + GAP, top), Vec2::new(col, h1));
    let r_d = Rect::from_min_size(Pos2::new(x0, top + h1 + GAP), Vec2::new(right - x0, h1));
    let y3 = top + 2.0 * (h1 + GAP);
    let r_big = Rect::from_min_size(Pos2::new(x0, y3), Vec2::new(col, h3));
    let r_sim = Rect::from_min_size(Pos2::new(x0 + col + GAP, y3), Vec2::new(col, h3));
    // with no stored run the five cards give way to the one state card
    if !d.runs.is_empty() {
        for (i, r) in [r_a, r_b, r_d, r_big, r_sim].iter().enumerate() {
            Card::default().show(ui, ("context-card", i), *r);
        }
    }
    let cmp = match (a, b) {
        (Some(x), Some(y)) => d.store().compare(x.id, y.id),
        _ => None,
    };
    let scale = scale(
        d.limit,
        &[a.map_or(0, |r| r.tokens), b.map_or(0, |r| r.tokens)],
    );
    let ended = d.runs.is_empty();
    if ended {
        empty(ui, st, &mut sel, d, Rect::from_min_max(r_a.min, r_big.max));
    } else {
        run_card(
            ui,
            "A",
            r_a,
            a,
            d.limit,
            scale,
            &[b.map_or(0, |r| r.tokens)],
        );
        run_card(
            ui,
            "B",
            r_b,
            b,
            d.limit,
            scale,
            &[a.map_or(0, |r| r.tokens)],
        );
        controls(ui, st, &mut sel, d, r_b);
        detail(ui, r_d, (a, b), (scale, d.limit), &cmp);
        biggest(ui, r_big, a, b, &cmp);
        simulate(ui, r_sim, b, d.limit, &cmp);
    }
    lists(ui, &mut sel, d, &top_pills);
    set_sel(&ctx, sel);
}

// ------------------------------------------------------------------------------ the title row

/// The three pillbtns of the title row (A, B, limit) and where they are.
type TitleRects = [Rect; 3];

/// Draws the two pickers and the limit, right-aligned at `right`, and opens or closes a picker
/// when one is clicked.
fn title_pills(
    ui: &mut Ui,
    sel: &mut Sel,
    d: &Data,
    a: Option<&Run>,
    b: Option<&Run>,
    right: f32,
    y: f32,
) -> TitleRects {
    let la = format!(
        "Run A ▾ {}",
        a.map_or("chưa có run".to_string(), |r| date_label(&r.at))
    );
    let lb = format!(
        "Run B ▾ {}",
        match (b, d.runs.len()) {
            (Some(r), _) => date_label(&r.at),
            (None, 0) => "chưa có run".to_string(),
            (None, _) => "no second run yet".to_string(),
        }
    );
    let ll = format!("Giới hạn: {} tokens", fmt_limit(d.limit));
    let labels = [la, lb, ll];
    let mut x = right;
    let mut rects = [Rect::NOTHING; 3];
    for i in (0..3).rev() {
        let (w, resp) = if i == 2 {
            let w = pillbtn::width(ui, &labels[i]);
            x -= w;
            let r = pillbtn::draw(
                ui,
                ("context-title", i),
                Pos2::new(x, y),
                &labels[i],
                theme::BUTTER,
            );
            (w, r)
        } else {
            let w = picker_width(ui, &labels[i]);
            x -= w;
            let r = picker(ui, ("context-title", i), Pos2::new(x, y), &labels[i]);
            (w, r)
        };
        rects[i] = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, pillbtn::HEIGHT));
        x -= 8.0;
        if resp.clicked() && i < 2 {
            // a picker with nothing to choose does not open
            let n = d.runs.len();
            let has = if i == 0 { n > 0 } else { n > 1 };
            sel.open = if has && sel.open != Some(i as u8) {
                Some(i as u8)
            } else {
                None
            };
        }
    }
    rects
}

/// The width of the caret the pickers draw in place of the character `▾` (the fonts lack it).
const CARET_W: f32 = 8.0;

/// The width of a picker pillbtn for a label such as `Run A ▾ 12 thg 12`.
fn picker_width(ui: &Ui, label: &str) -> f32 {
    let (l, r) = label.split_once(" ▾ ").unwrap_or((label, ""));
    let sp = text::width(ui, " ", &theme::T_SEG);
    2.0 * (12.0 + theme::BORDER_BASE)
        + text::width(ui, l, &theme::T_SEG)
        + 2.0 * sp
        + CARET_W
        + text::width(ui, r, &theme::T_SEG)
}

/// A pillbtn whose label has a caret in the middle; the caret is drawn as a shape. The label is
/// recorded as authored, with its `▾`.
fn picker(ui: &mut Ui, id: (&str, usize), pos: Pos2, label: &str) -> egui::Response {
    let (l, r) = label.split_once(" ▾ ").unwrap_or((label, ""));
    let w = picker_width(ui, label);
    let rect = Rect::from_min_size(pos, Vec2::new(w, pillbtn::HEIGHT));
    let resp = ui.interact(rect, Id::unique(("pillbtn", id)), Sense::click());
    paint_box(
        ui,
        rect,
        theme::BG_SURFACE,
        theme::BORDER_BASE,
        theme::RADIUS_PILL,
        theme::SHADOW_SM,
    );
    let sp = text::width(ui, " ", &theme::T_SEG);
    let y = rect.center().y - theme::T_SEG.line / 2.0;
    let x = rect.min.x + 12.0 + theme::BORDER_BASE;
    let lw = text::width(ui, l, &theme::T_SEG);
    paint_text(ui, Pos2::new(x, y), l, &theme::T_SEG, theme::INK);
    let cx = x + lw + sp + CARET_W / 2.0;
    let c = Pos2::new(cx, rect.center().y);
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(c.x - 3.5, c.y - 2.0),
            Pos2::new(c.x + 3.5, c.y - 2.0),
            Pos2::new(c.x, c.y + 2.5),
        ],
        theme::INK,
        egui::Stroke::NONE,
    ));
    paint_text(
        ui,
        Pos2::new(x + lw + 2.0 * sp + CARET_W, y),
        r,
        &theme::T_SEG,
        theme::INK,
    );
    // the label is one string on the board: "Run A ▾ 12 thg 12"
    rec_text(
        Rect::from_min_max(
            Pos2::new(x, rect.center().y - 9.0),
            Pos2::new(
                rect.max.x - 12.0 - theme::BORDER_BASE,
                rect.center().y + 9.0,
            ),
        ),
        label,
        &theme::T_SEG,
    );
    rec(Element::new("button", rect)
        .text(label)
        .fill(theme::BG_SURFACE)
        .border(theme::BORDER_BASE)
        .radius(theme::RADIUS_PILL)
        .shadow(theme::SHADOW_SM)
        .font(
            theme::T_SEG.face.css_family(),
            theme::T_SEG.size,
            theme::T_SEG.face.weight(),
        ));
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// The list of the open picker, under its pillbtn: one row per stored run. A click chooses the
/// run; a click anywhere else closes the list.
fn lists(ui: &mut Ui, sel: &mut Sel, d: &Data, pills: &TitleRects) {
    let Some(which) = sel.open else { return };
    let anchor = pills[which as usize];
    let row_h = 34.0;
    let w = 300.0_f32.max(anchor.width());
    let menu = Rect::from_min_size(
        Pos2::new(anchor.max.x - w, anchor.max.y + 8.0),
        Vec2::new(w, 8.0 + row_h * d.runs.len().min(LIST_MAX) as f32),
    );
    let layer = egui::LayerId::new(egui::Order::Foreground, Id::unique("context-list"));
    let ui = ui.new_child(
        egui::UiBuilder::new()
            .layer_id(layer)
            .max_rect(menu)
            .sense(Sense::hover()),
    );
    paint_box(
        &ui,
        menu,
        theme::BG_SURFACE,
        theme::BORDER_BASE,
        theme::RADIUS_MD,
        theme::SHADOW_MD,
    );
    let chosen = if which == 0 { sel.a } else { sel.b };
    let mut pick = None;
    for (i, r) in d.runs.iter().enumerate().rev().take(LIST_MAX) {
        let row = Rect::from_min_size(
            Pos2::new(
                menu.min.x + 4.0,
                menu.min.y + 4.0 + row_h * (d.runs.len() - 1 - i) as f32,
            ),
            Vec2::new(w - 8.0, row_h),
        );
        let resp = ui.interact(
            row,
            Id::unique(("context-list-row", which, r.id)),
            Sense::click(),
        );
        if Some(r.id) == chosen {
            paint_box(&ui, row, theme::BUTTER_SOFT, 0.0, theme::RADIUS_SM, 0.0);
        } else if resp.hovered() {
            paint_box(&ui, row, theme::BG_MUTED, 0.0, theme::RADIUS_SM, 0.0);
        }
        let label = format!("{} · {} · {}", r.label, date_label(&r.at), fmt_k(r.tokens));
        text::left(
            &ui,
            row.min + Vec2::new(10.0, 7.0),
            &label,
            &theme::T_BODY_SM,
            theme::INK,
        );
        rec(Element::new("button", row).text(&label));
        if resp.clicked() {
            pick = Some(r.id);
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    if let Some(id) = pick {
        if which == 0 {
            sel.a = Some(id);
        } else {
            sel.b = Some(id);
        }
        sel.open = None;
        return;
    }
    // a press outside the list and the three pillbtns closes it
    let pressed = ui.input(|i| i.pointer.any_pressed());
    if pressed {
        if let Some(p) = ui.input(|i| i.pointer.interact_pos()) {
            if !menu.contains(p) && !pills.iter().any(|r| r.contains(p)) {
                sel.open = None;
            }
        }
    }
}

// ------------------------------------------------------------------------------- shared pieces

/// The corners of a segment of a bar: round at the ends of the bar only.
fn corners(first: bool, last: bool, r: u8) -> CornerRadius {
    CornerRadius {
        nw: if first { r } else { 0 },
        sw: if first { r } else { 0 },
        ne: if last { r } else { 0 },
        se: if last { r } else { 0 },
    }
}

/// Draws the coloured segments of a bar inside `inner` (the track without its border): each one
/// from its own left edge with its width times `grow` (`nb-grow`, scaleX from the left), with a
/// 2 px ink line at the right of every segment but the last (`border-right`). `parts` are
/// (colour, width in px).
fn segments(ui: &Ui, inner: Rect, parts: &[(Color32, f32)], grow: f32) {
    let mut x = inner.min.x;
    let n = parts.len();
    for (i, (c, w)) in parts.iter().enumerate() {
        let wg = w * grow;
        if wg > 0.5 {
            let r = Rect::from_min_size(Pos2::new(x, inner.min.y), Vec2::new(wg, inner.height()));
            ui.painter()
                .rect_filled(r, corners(i == 0, i + 1 == n, 8), *c);
            if i + 1 < n && wg > 2.0 {
                let line = Rect::from_min_max(Pos2::new(r.max.x - 2.0, r.min.y), r.max);
                ui.painter().rect_filled(line, 0.0, theme::INK);
            }
            rec(Element::new("shape", r).fill(*c).named("segment"));
        }
        x += w;
    }
}

/// The widths in px of the parts of a run inside a bar `total` px wide, with their colours; a run
/// with no recorded parts is one muted segment.
fn parts_of(r: &Run, total: f32) -> Vec<(Color32, f32)> {
    let s = sources(r);
    let sum = s.iter().flatten().fold(0u64, |a, t| a.saturating_add(*t));
    if sum == 0 {
        return vec![(theme::BG_MUTED, total)];
    }
    s.iter()
        .zip(SOURCES.iter())
        .filter_map(|(t, src)| {
            let t = (*t)?;
            (t > 0).then_some((src.2, total * t as f32 / sum as f32))
        })
        .collect()
}

/// A dot of a legend or a chip: 12 px, the colour, a 1.5 px ink border.
fn dot(ui: &Ui, at: Pos2, c: Color32) {
    let r = Rect::from_min_size(at, Vec2::splat(12.0));
    paint_box(ui, r, c, theme::BORDER_THIN, 6.0, 0.0);
    rec(Element::new("shape", r)
        .fill(c)
        .border(theme::BORDER_THIN)
        .radius(6.0)
        .named("dot"));
}

// ------------------------------------------------------------------------------------ run cards

/// One run card: its name, whether it is over the limit, its tokens, the track with the limit
/// mark and the legend. A slot with no run says so.
fn run_card(
    ui: &mut Ui,
    slot: &str,
    r: Rect,
    run: Option<&Run>,
    limit: u64,
    scale: u64,
    others: &[u64],
) {
    let o = r.min;
    text::left(
        ui,
        o + Vec2::new(CARD_X, 18.0),
        &format!("Run {slot}"),
        &theme::T_H3,
        theme::INK,
    );
    let Some(run) = run else {
        text::left(
            ui,
            o + Vec2::new(CARD_X, 54.0),
            "Chưa có run thứ hai để so sánh.",
            &theme::T_BODY,
            theme::INK,
        );
        text::left(
            ui,
            o + Vec2::new(CARD_X, 84.0),
            "Bấm Lưu run để lưu start context hiện tại.",
            &theme::T_BODY_SM,
            theme::INK_SECONDARY,
        );
        return;
    };
    let (label, tone) = limit_pill(run.tokens, limit);
    let pw = pill::width(ui, &label, true);
    let pr = pill::draw(
        ui,
        Pos2::new(r.max.x - CARD_X - pw, o.y + 18.0),
        &label,
        tone,
        true,
    );
    rec(Element::new(
        "shape",
        Rect::from_min_size(
            Pos2::new(pr.min.x + 11.0, pr.center().y - 4.0),
            Vec2::splat(8.0),
        ),
    )
    .fill(tone.dot())
    .border(theme::BORDER_THIN)
    .radius(4.0)
    .named("dot"));
    let num = fmt_n(run.tokens, &[&[limit], others].concat());
    let nr = paint_text(ui, o + Vec2::new(CARD_X, 47.5), &num, &NUM40, theme::INK);
    // the board's box of the number is 51 px high, from the top of the line box minus 8.5
    rec_text(
        Rect::from_min_size(o + Vec2::new(CARD_X, 39.0), Vec2::new(nr.width(), 51.0)),
        &num,
        &NUM40,
    );
    let tr = paint_text(
        ui,
        Pos2::new(nr.max.x + 3.5, o.y + 60.5),
        "tokens",
        &theme::T_BODY,
        theme::INK,
    );
    rec_text(
        Rect::from_min_size(Pos2::new(tr.min.x, o.y + 63.0), Vec2::new(tr.width(), 19.0)),
        "tokens",
        &theme::T_BODY,
    );
    // the track
    let track = Rect::from_min_size(
        Pos2::new(o.x + CARD_X, o.y + 145.06 * (r.height() / 215.06)),
        Vec2::new(r.width() - 2.0 * CARD_X, 20.0),
    );
    paint_box(
        ui,
        track,
        theme::BG_SURFACE,
        theme::BORDER_BASE,
        theme::RADIUS_PILL,
        0.0,
    );
    rec(Element::new("shape", track)
        .fill(theme::BG_SURFACE)
        .border(theme::BORDER_BASE)
        .radius(theme::RADIUS_PILL)
        .named("track"));
    let inner = track.shrink(theme::BORDER_BASE);
    let total = inner.width() * (run.tokens as f32 / scale as f32).min(1.0);
    let p = meter::grow(ui, ("context-grow", slot), false);
    segments(ui, inner, &parts_of(run, total), p);
    // the limit mark: a dashed line, 8 px above and below the track
    let lx = inner.min.x + inner.width() * (limit as f32 / scale as f32).min(1.0);
    ui.painter().add(egui::Shape::dashed_line(
        &[
            Pos2::new(lx + 1.0, inner.min.y - 8.0),
            Pos2::new(lx + 1.0, inner.max.y + 8.0),
        ],
        egui::Stroke::new(2.0, theme::INK),
        4.0,
        3.0,
    ));
    rec(Element::new(
        "shape",
        Rect::from_min_max(
            Pos2::new(lx, inner.min.y - 8.0),
            Pos2::new(lx + 2.0, inner.max.y + 8.0),
        ),
    )
    .named("limit-mark"));
    // the legend, one item per source
    let have = sources(run);
    let mut x = o.x + CARD_X;
    let y = track.max.y + 12.0;
    for (name, _, c) in SOURCES.iter() {
        dot(ui, Pos2::new(x, y + 4.0), *c);
        let tr = paint_text(
            ui,
            Pos2::new(x + 12.0 + 3.5, y),
            name,
            &theme::T_BODY_SM,
            theme::INK,
        );
        // the board's span holds the dot and the word
        rec_text(
            Rect::from_min_max(Pos2::new(x, y), Pos2::new(tr.max.x, y + 20.0)),
            name,
            &theme::T_BODY_SM,
        );
        x = tr.max.x + 12.0;
    }
    if have.iter().all(|h| h.is_none()) {
        text::left(
            ui,
            Pos2::new(x, y),
            "· not recorded",
            &theme::T_BODY_SM,
            theme::INK_SECONDARY,
        );
    }
}

// ------------------------------------------------------------------------------- the controls

/// Save run and the limit field, small controls in the language of the board inside the Run B
/// card (the board draws neither; they are listed as "not drawn in the design").
fn controls(ui: &mut Ui, st: &State, sel: &mut Sel, d: &Data, r: Rect) {
    let h = 30.0;
    let y = r.min.y + 44.0;
    let bw = button::width(ui, "Lưu run");
    let bx = r.max.x - CARD_X - bw;
    let fw = 150.0;
    let fr = Rect::from_min_size(Pos2::new(bx - 8.0 - fw, y), Vec2::new(fw, h));
    let br = Rect::from_min_size(Pos2::new(bx, y), Vec2::new(bw, h));
    let shown = fmt_exact(d.limit);
    if let Some(text) = field::draw(
        ui,
        "context-limit",
        fr,
        &shown,
        Some("tokens"),
        &d.limit.to_string(),
    ) {
        match data::set_limit(ui, st, d, &text) {
            Ok(m) => (sel.msg, sel.bad) = (Some(m), false),
            Err(m) => (sel.msg, sel.bad) = (Some(m), true),
        }
    }
    let resp = button::draw_in(ui, "context-save", br, "Lưu run", Tint::Secondary, true);
    if resp.clicked() {
        match data::save_run(ui, st, d) {
            Ok((m, id)) => {
                (sel.msg, sel.bad) = (Some(m), false);
                // the new run is the newest: show it as B and the run that was newest as A
                (sel.a, sel.b) = (d.runs.last().map(|l| l.id), Some(id));
            }
            Err(m) => (sel.msg, sel.bad) = (Some(m), true),
        }
    }
    if let Some(m) = &sel.msg {
        let tone = if sel.bad {
            theme::INK
        } else {
            theme::INK_SECONDARY
        };
        // cut to the room under the number, so a long path cannot run over it
        let m = &super::loaded::fit(ui, m, &theme::T_BODY_SM, 330.0);
        let w = text::width(ui, m, &theme::T_BODY_SM);
        text::left(
            ui,
            Pos2::new(r.max.x - CARD_X - w, y + h + 8.0),
            m,
            &theme::T_BODY_SM,
            tone,
        );
    }
}

// ----------------------------------------------------------------------------------- detail card

/// The detail card: both runs as bars cut into their sources, and one chip per source.
fn detail(
    ui: &mut Ui,
    r: Rect,
    (a, b): (Option<&Run>, Option<&Run>),
    (scale, limit): (u64, u64),
    cmp: &Option<kit_usage::runs::Comparison>,
) {
    let compared = cmp.is_some();
    let o = r.min;
    let sy = r.height() / 215.06;
    text::left(
        ui,
        o + Vec2::new(CARD_X, 18.0),
        "Chi tiết theo nguồn (Run A → Run B)",
        &theme::T_H3,
        theme::INK,
    );
    for (i, (name, run)) in [("Run A", a), ("Run B", b)].iter().enumerate() {
        let y = o.y + (53.0 + 34.0 * i as f32) * sy.clamp(0.9, 1.0);
        text::left(
            ui,
            Pos2::new(o.x + CARD_X, y),
            name,
            &theme::T_BODY,
            theme::INK,
        );
        let Some(run) = run else { continue };
        let w = DETAIL_W * (run.tokens as f32 / scale as f32).min(1.0);
        let bar = Rect::from_min_size(Pos2::new(o.x + CARD_X + 62.0, y + 2.0), Vec2::new(w, 20.0));
        paint_box(
            ui,
            bar,
            theme::BG_SURFACE,
            theme::BORDER_BASE,
            theme::RADIUS_PILL,
            0.0,
        );
        rec(Element::new("shape", bar)
            .border(theme::BORDER_BASE)
            .radius(theme::RADIUS_PILL)
            .named("bar"));
        let inner = bar.shrink(theme::BORDER_BASE);
        let p = meter::grow(ui, ("context-detail-grow", i), false);
        segments(ui, inner, &parts_of(run, inner.width()), p);
        // the limit mark of this row: 4 px above and below the bar, at limit/scale of the area
        let lx = o.x + CARD_X + 62.0 + DETAIL_W * (limit as f32 / scale as f32).min(1.0);
        ui.painter().add(egui::Shape::dashed_line(
            &[
                Pos2::new(lx + 1.0, bar.min.y - 4.0),
                Pos2::new(lx + 1.0, bar.max.y + 4.0),
            ],
            egui::Stroke::new(2.0, theme::INK),
            4.0,
            3.0,
        ));
        let figure = fmt_n(
            run.tokens,
            &[limit, a.map_or(0, |x| x.tokens), b.map_or(0, |x| x.tokens)],
        );
        let fw = text::width(ui, &figure, &MONO15);
        paint_text(
            ui,
            Pos2::new(r.max.x - CARD_X - fw, y),
            &figure,
            &MONO15,
            theme::INK,
        );
        rec_text(
            Rect::from_min_size(Pos2::new(r.max.x - CARD_X - 48.0, y), Vec2::new(48.0, 24.0)),
            &figure,
            &MONO15,
        );
    }
    let y = o.y + 126.0 * sy.clamp(0.9, 1.0);
    let mut x = o.x + CARD_X;
    let (shown, before) = match (b, a) {
        (Some(b), a) => (b, a),
        (None, Some(a)) => (a, None),
        _ => return,
    };
    let now = sources(shown);
    let was = before.map(sources);
    for (i, (_, chip, c)) in SOURCES.iter().enumerate() {
        let value = match now[i] {
            None => "not recorded".to_string(),
            Some(t) => {
                let delta = match (compared, was.and_then(|w| w[i])) {
                    (true, Some(w)) if w != t => format!(", {}", fmt_delta(t as i64 - w as i64)),
                    _ => String::new(),
                };
                format!("{}{delta}", fmt_k(t))
            }
        };
        let label = format!("{chip} ({value})");
        x += chip_dot(ui, ("context-chip", i), Pos2::new(x, y), &label, *c) + 10.0;
    }
    if b.is_some() && !compared {
        text::left(
            ui,
            Pos2::new(o.x + CARD_X, y + 44.0),
            "Cần hai run để so sánh từng nguồn.",
            &theme::T_BODY_SM,
            theme::INK_SECONDARY,
        );
    } else if cmp.as_ref().is_some_and(|c| c.pieces_delta.is_none()) {
        text::left(
            ui,
            Pos2::new(o.x + CARD_X, y + 44.0),
            "not recorded: một trong hai run được lưu bởi bản cũ, chỉ có tổng số token.",
            &theme::T_BODY_SM,
            theme::INK_SECONDARY,
        );
    }
}

/// A pillbtn with a coloured dot before its label; returns its width.
fn chip_dot(ui: &mut Ui, id: (&str, usize), pos: Pos2, label: &str, c: Color32) -> f32 {
    let sp = text::width(ui, " ", &theme::T_SEG);
    let tw = glyph::width(ui, label, &theme::T_SEG);
    let w = 2.0 * (12.0 + theme::BORDER_BASE) + 12.0 + sp + tw;
    let rect = Rect::from_min_size(pos, Vec2::new(w, pillbtn::HEIGHT));
    ui.interact(rect, Id::unique(id), Sense::hover());
    paint_box(
        ui,
        rect,
        theme::BG_SURFACE,
        theme::BORDER_BASE,
        theme::RADIUS_PILL,
        theme::SHADOW_SM,
    );
    dot(ui, Pos2::new(pos.x + 14.0, rect.center().y - 6.0), c);
    glyph::label(
        ui,
        Pos2::new(
            pos.x + 14.0 + 12.0 + sp,
            rect.center().y - theme::T_SEG.line / 2.0,
        ),
        label,
        &theme::T_SEG,
        theme::INK,
    );
    rec(Element::new("button", rect)
        .text(label)
        .fill(theme::BG_SURFACE)
        .border(theme::BORDER_BASE)
        .radius(theme::RADIUS_PILL)
        .shadow(theme::SHADOW_SM)
        .font(
            theme::T_SEG.face.css_family(),
            theme::T_SEG.size,
            theme::T_SEG.face.weight(),
        ));
    w
}

// ------------------------------------------------------------------------------- bottom cards

/// The card of the biggest change between the runs.
fn biggest(
    ui: &mut Ui,
    r: Rect,
    a: Option<&Run>,
    b: Option<&Run>,
    cmp: &Option<kit_usage::runs::Comparison>,
) {
    let o = r.min;
    let mid = r.height() / 2.0;
    let (head, line) = match (a, b, cmp) {
        (Some(_), Some(_), Some(c)) => match (&c.biggest, c.pieces_delta) {
            (Some(ch), _) => (
                "⚠ Thay đổi lớn nhất".to_string(),
                format!(
                    "{} {}: {}",
                    kind_name(&ch.kind),
                    ch.name,
                    fmt_delta(ch.delta)
                ),
            ),
            (None, Some(_)) => (
                "⚠ Thay đổi lớn nhất".to_string(),
                "Không có thay đổi giữa hai run".to_string(),
            ),
            (None, None) => (
                "⚠ Thay đổi lớn nhất".to_string(),
                "not recorded: run cũ không có chi tiết".to_string(),
            ),
        },
        _ => (
            "⚠ Thay đổi lớn nhất".to_string(),
            "Cần hai run để so sánh".to_string(),
        ),
    };
    glyph::label(
        ui,
        Pos2::new(o.x + CARD_X, o.y + mid - 25.0),
        &head,
        &theme::T_BODY,
        theme::INK,
    );
    text::left(
        ui,
        Pos2::new(o.x + CARD_X, o.y + mid - 1.0),
        &line,
        &BOLD20,
        theme::INK,
    );
}

/// The card of what turning the biggest change off would give.
fn simulate(
    ui: &mut Ui,
    r: Rect,
    b: Option<&Run>,
    limit: u64,
    cmp: &Option<kit_usage::runs::Comparison>,
) {
    let o = r.min;
    let mid = r.height() / 2.0;
    glyph::label(
        ui,
        Pos2::new(o.x + CARD_X, o.y + mid - 25.0),
        "✦ Mô phỏng sau khi tắt",
        &theme::T_BODY,
        theme::INK,
    );
    let sim = match (b, cmp.as_ref().and_then(|c| c.biggest.as_ref())) {
        (Some(b), Some(ch)) => {
            let off = b
                .pieces
                .iter()
                .filter(|p| p.kind == ch.kind && p.name == ch.name)
                .fold(0u64, |a, p| a.saturating_add(p.tokens));
            simulation(b.tokens, ch.delta, off, limit)
        }
        _ => None,
    };
    let Some((line, pass)) = sim else {
        text::left(
            ui,
            Pos2::new(o.x + CARD_X, o.y + mid - 1.0),
            "Chưa có gì để tắt: cần hai run và một thay đổi tăng",
            &theme::T_BODY_SM,
            theme::INK_SECONDARY,
        );
        return;
    };
    let label = if pass {
        "✓ Đạt"
    } else {
        "✗ Chưa đạt"
    };
    let (mark, word) = if pass {
        ("✓", "Đạt")
    } else {
        ("✗", "Chưa đạt")
    };
    // the fonts lack the check and the cross: they are drawn as lines, 9 px wide
    let sp = text::width(ui, " ", &theme::T_SEG);
    let w = 28.0 + 9.0 + sp + text::width(ui, word, &theme::T_SEG);
    let pr = Rect::from_min_size(
        Pos2::new(r.max.x - CARD_X - w, o.y + mid - 26.0),
        Vec2::new(w, 26.0),
    );
    paint_box(
        ui,
        pr,
        theme::BG_SURFACE,
        theme::BORDER_BASE,
        theme::RADIUS_PILL,
        theme::SHADOW_SM,
    );
    let st = egui::Stroke::new(1.6, theme::INK);
    let c = Pos2::new(pr.min.x + 14.0 + 4.5, pr.center().y);
    if mark == "✓" {
        ui.painter()
            .line_segment([c + Vec2::new(-4.0, 0.5), c + Vec2::new(-1.2, 3.5)], st);
        ui.painter()
            .line_segment([c + Vec2::new(-1.2, 3.5), c + Vec2::new(4.2, -3.5)], st);
    } else {
        ui.painter()
            .line_segment([c + Vec2::new(-3.5, -3.5), c + Vec2::new(3.5, 3.5)], st);
        ui.painter()
            .line_segment([c + Vec2::new(-3.5, 3.5), c + Vec2::new(3.5, -3.5)], st);
    }
    paint_text(
        ui,
        Pos2::new(
            pr.min.x + 14.0 + 9.0 + sp,
            pr.center().y - theme::T_SEG.line / 2.0,
        ),
        word,
        &theme::T_SEG,
        theme::INK,
    );
    // one string on the board: "✓ Đạt"
    rec_text(pr.shrink2(Vec2::new(14.0, 4.0)), label, &theme::T_SEG);
    rec(Element::new("button", pr)
        .text(label)
        .fill(theme::BG_SURFACE)
        .border(theme::BORDER_BASE)
        .radius(theme::RADIUS_PILL)
        .shadow(theme::SHADOW_SM)
        .font(
            theme::T_SEG.face.css_family(),
            theme::T_SEG.size,
            theme::T_SEG.face.weight(),
        ));
    text::left(
        ui,
        Pos2::new(o.x + CARD_X, o.y + mid),
        &line,
        &BOLD20,
        theme::INK,
    );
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

/// The state card of the States board for a project with no stored run (or a store that cannot be
/// read), in the place of the grid of cards: the same card, icon and text styles as the
/// other empty screens, with the two controls in it so a first run can be saved.
fn empty(ui: &mut Ui, st: &State, sel: &mut Sel, d: &Data, area: Rect) {
    let (title, body) = match &d.note {
        Some(n) => ("Không thể đọc log".to_string(), n.clone()),
        None => (
            "Chưa có run nào".to_string(),
            "Lưu start context hiện tại bằng nút Lưu run, hoặc `kanban-kit usage context --save TÊN`. Cần hai run để so sánh.".to_string(),
        ),
    };
    let r = Rect::from_min_size(area.min, Vec2::new(320.0, 250.0));
    Card::default().show(ui, "context-empty", r);
    let c = r.center().x;
    icon::draw(
        ui,
        Rect::from_min_size(Pos2::new(c - 20.0, r.min.y + 24.33), Vec2::splat(40.0)),
        "flower",
    );
    text::draw(
        ui,
        Pos2::new(c, r.min.y + 82.33),
        egui::Align2::CENTER_CENTER,
        &title,
        &theme::T_H3,
        theme::INK,
    );
    for (i, l) in wrap(ui, &body, &theme::T_BODY_SM, 276.0)
        .iter()
        .take(5)
        .enumerate()
    {
        text::left(
            ui,
            Pos2::new(r.min.x + 22.0, r.min.y + 100.33 + 20.0 * i as f32),
            l,
            &theme::T_BODY_SM,
            theme::INK,
        );
    }
    controls(
        ui,
        st,
        sel,
        d,
        Rect::from_min_size(
            Pos2::new(r.min.x, r.max.y - 90.0),
            Vec2::new(r.width(), 90.0),
        ),
    );
}
