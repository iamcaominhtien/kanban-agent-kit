//! Small drawing helpers shared by the Session page v2 and the Agent page: the type styles of the
//! boards, boxes that record themselves, pills, chips, the segmented toggle and the hatch.

use crate::screens::sessions::style;
use crate::theme::{self, Face, TextStyle};
use crate::widgets::paint_box;
use crate::widgets::record::{self, Element};
use crate::widgets::text;
use egui::{Color32, Id, Pos2, Rect, Sense, Ui};
use kit_usage::session_log::Level;

/// Mono 12 px on a 24 px line: agent names, durations, counts.
pub const M12: TextStyle = style(Face::Mono500, 12.0, 24.0);
/// Mono 11 px on a 24 px line: tool names, axis labels.
pub const M11: TextStyle = style(Face::Mono500, 11.0, 24.0);
/// Mono 10 px on a 24 px line: the width of a selected range.
pub const M10: TextStyle = style(Face::Mono500, 10.0, 24.0);
/// Mono 9 px on a 24 px line: the length of a break.
pub const M9: TextStyle = style(Face::Mono500, 9.0, 24.0);
/// Mono 13 px on a 24 px line: the count next to the log title.
pub const M13_24: TextStyle = style(Face::Mono500, 13.0, 24.0);
/// Mono 13 px on a 20 px line: the query box.
pub const M13_20: TextStyle = style(Face::Mono500, 13.0, 20.0);
/// Mono 12 px on a 20 px line: the cells of a log row.
pub const M12_20: TextStyle = style(Face::Mono500, 12.0, 20.0);
/// Mono 12 px on a 18 px line: the text of an opened row.
pub const M12_18: TextStyle = style(Face::Mono500, 12.0, 18.0);
/// Mono 12 px on a 16 px line: the x of a chip.
pub const M12_16: TextStyle = style(Face::Mono500, 12.0, 16.0);
/// Mono 11 px on a 16 px line: the kind tag of a log row.
pub const M11_16: TextStyle = style(Face::Mono500, 11.0, 16.0);
/// Mono 13 px on a 20 px line, the breadcrumb.
pub const CRUMB_MONO: TextStyle = style(Face::Mono500, 13.0, 20.0);
/// Sans 600, 11 px on a 16 px line: the level pill of a row.
pub const S11_16_600: TextStyle = style(Face::Sans600, 11.0, 16.0);
/// Sans 600, 10 px on a 16 px line: the count pill of a tools card.
pub const S10_16_600: TextStyle = style(Face::Sans600, 10.0, 16.0);
/// Sans 600, 12 px on a 16 px line: level buttons, titles inside cards.
pub const S12_16_600: TextStyle = style(Face::Sans600, 12.0, 16.0);
/// Sans 500, 12 px on a 16 px line: chips.
pub const S12_16_500: TextStyle = style(Face::Sans500, 12.0, 16.0);
/// Sans 400, 12 px on a 20 px line: hints.
pub const S12_20: TextStyle = style(Face::Sans400, 12.0, 20.0);
/// Sans 400, 12 px on a 16 px line: the "+N khác" footer.
pub const S12_16: TextStyle = style(Face::Sans400, 12.0, 16.0);
/// Sans 600, 12 px on a 20 px line: bold hint words.
pub const S12_20_600: TextStyle = style(Face::Sans600, 12.0, 20.0);
/// Sans 600, 13 px on a 20 px line: the breadcrumb link.
pub const S13_20_600: TextStyle = style(Face::Sans600, 13.0, 20.0);
/// Sans 400, 13 px on a 20 px line: the summary of a row.
pub const S13_20: TextStyle = style(Face::Sans400, 13.0, 20.0);
/// Sans 600, 14 px on a 16 px line: the summary pills.
pub const S14_16_600: TextStyle = style(Face::Sans600, 14.0, 16.0);
/// Sans 400, 11 px on a 24 px line: the arrows at the ends of main's line.
pub const S11_24: TextStyle = style(Face::Sans400, 11.0, 24.0);
/// Sans 600, 11 px on a 16 px line: a small label.
pub const S11_16: TextStyle = style(Face::Sans600, 11.0, 16.0);
/// Sans 700, 11 px on a 20 px line: the header of the lane list.
pub const S11_20_700: TextStyle = style(Face::Sans700, 11.0, 20.0);
/// Sans 600, 10 px on a 12 px line: a label of the hover card.
pub const S10_12_600: TextStyle = style(Face::Sans600, 10.0, 12.0);
/// Sans 400, 12 px on a 20 px line: a row of the hover card.
pub const S11_14: TextStyle = style(Face::Sans400, 11.0, 14.0);
/// Display 600, 18 px: the title of a card.
pub const H3: TextStyle = theme::T_H3;
/// Display 700, 26 px: the number of a stat tile.
pub const NUM26: TextStyle = style(Face::Display700, 26.0, 30.0);
/// Display 700, 24 px: the title of an empty state.
pub const H2: TextStyle = theme::T_H2;

/// A rectangle from its corner and size.
pub fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h))
}

/// Draws `s` with its top left at (x, y).
pub fn put(ui: &Ui, x: f32, y: f32, s: &str, st: &TextStyle, c: Color32) -> Rect {
    text::left(ui, egui::pos2(x, y), s, st, c)
}

/// Draws `s` so that its right edge is at `right`.
pub fn put_r(ui: &Ui, right: f32, y: f32, s: &str, st: &TextStyle, c: Color32) -> Rect {
    let w = text::width(ui, s, st);
    text::left(ui, egui::pos2(right - w, y), s, st, c)
}

/// `s` cut in the middle with `…` to fit `max` px, keeping its end; whole when it fits.
pub fn fit_mid(ui: &Ui, s: &str, st: &TextStyle, max: f32) -> String {
    if tw(ui, s, st) <= max {
        return s.to_string();
    }
    let ch: Vec<char> = s.chars().collect();
    let mut keep = ch.len();
    while keep > 3 {
        keep -= 1;
        let head = keep / 3;
        let tail = keep - head;
        let t: String = ch[..head].iter().collect::<String>()
            + "…"
            + &ch[ch.len() - tail..].iter().collect::<String>();
        if tw(ui, &t, st) <= max {
            return t;
        }
    }
    fit(ui, s, st, max)
}

/// Width of `s` in a style.
pub fn tw(ui: &Ui, s: &str, st: &TextStyle) -> f32 {
    text::width(ui, s, st)
}

/// `s` cut with `…` so that it fits `max` px; whole when it fits.
pub fn fit(ui: &Ui, s: &str, st: &TextStyle, max: f32) -> String {
    if tw(ui, s, st) <= max {
        return s.to_string();
    }
    // the longest prefix that fits with the ellipsis, found by halving (not one letter at a time)
    let ch: Vec<char> = s.chars().collect();
    let (mut lo, mut hi) = (0usize, ch.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let t: String = ch[..mid].iter().collect::<String>() + "…";
        if tw(ui, &t, st) <= max {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    if lo == 0 {
        return "…".into();
    }
    ch[..lo].iter().collect::<String>() + "…"
}

/// Draws and records a box: fill, border, radius and hard shadow.
pub fn boxed(
    ui: &Ui,
    rect: Rect,
    fill: Color32,
    border: f32,
    radius: f32,
    shadow: f32,
    kind: &str,
) {
    paint_box(ui, rect, fill, border, radius, shadow);
    if record::active() {
        record::push(
            Element::new(kind, rect)
                .fill(fill)
                .border(border)
                .radius(radius)
                .shadow(shadow),
        );
    }
}

/// A dot of 8 px with a 1.5 px ink border, centred on `c`.
pub fn dot(ui: &Ui, c: Pos2, d: f32, fill: Color32) {
    ui.painter().circle(
        c,
        (d - theme::BORDER_THIN) / 2.0,
        fill,
        theme::ink_stroke(theme::BORDER_THIN),
    );
    if record::active() {
        record::push(
            Element::new("shape", Rect::from_center_size(c, egui::vec2(d, d)))
                .fill(fill)
                .border(theme::BORDER_THIN)
                .radius(d / 2.0)
                .named("dot"),
        );
    }
}

/// The colour of a level: (strong, soft).
pub fn level_colors(l: Level) -> (Color32, Color32) {
    match l {
        Level::Error => (theme::CORAL, theme::CORAL_SOFT),
        Level::Warning => (theme::BUTTER, theme::BUTTER_SOFT),
        Level::Info => (theme::LAVENDER, theme::LAVENDER_SOFT),
        Level::Debug => (theme::BG_MUTED, theme::BG_MUTED),
    }
}

/// A dashed outline of a rounded rectangle (dashes of `dash` px, gaps of `gap` px).
pub fn dashed_rect(
    ui: &Ui,
    rect: Rect,
    radius: f32,
    color: Color32,
    width: f32,
    dash: f32,
    gap: f32,
) {
    let rad = radius.min(rect.height() / 2.0).min(rect.width() / 2.0);
    let mut pts: Vec<Pos2> = Vec::new();
    let corner = |c: Pos2, a0: f32, pts: &mut Vec<Pos2>| {
        for i in 0..=6 {
            let a = a0 + std::f32::consts::FRAC_PI_2 * i as f32 / 6.0;
            pts.push(egui::pos2(c.x + rad * a.cos(), c.y + rad * a.sin()));
        }
    };
    let pi = std::f32::consts::PI;
    corner(egui::pos2(rect.min.x + rad, rect.min.y + rad), pi, &mut pts);
    corner(
        egui::pos2(rect.max.x - rad, rect.min.y + rad),
        1.5 * pi,
        &mut pts,
    );
    corner(
        egui::pos2(rect.max.x - rad, rect.max.y - rad),
        0.0,
        &mut pts,
    );
    corner(
        egui::pos2(rect.min.x + rad, rect.max.y - rad),
        0.5 * pi,
        &mut pts,
    );
    pts.push(pts[0]);
    let shapes = egui::Shape::dashed_line(&pts, egui::Stroke::new(width, color), dash, gap);
    ui.painter().extend(shapes);
}

/// Diagonal hatching inside `rect` (lines 135 degrees, `gap` px apart).
pub fn hatch(ui: &Ui, rect: Rect, color: Color32, gap: f32) {
    let p = ui.painter().with_clip_rect(rect);
    let h = rect.height();
    let mut x = rect.min.x - h;
    while x < rect.max.x {
        p.line_segment(
            [egui::pos2(x, rect.min.y), egui::pos2(x + h, rect.max.y)],
            egui::Stroke::new(1.0, color),
        );
        x += gap;
    }
}

/// The segmented toggle (`.seg`): two or more labels, one active; returns the label clicked.
pub fn seg(
    ui: &mut Ui,
    id: &str,
    x: f32,
    y: f32,
    labels: &[&str],
    active: usize,
    dim: bool,
) -> Option<usize> {
    let widths: Vec<f32> = labels
        .iter()
        .map(|l| tw(ui, l, &theme::T_SEG) + 28.0)
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + 2.0 * (labels.len() as f32 - 1.0) + 4.0;
    let outer = r(x, y, total, 36.0);
    let fade = |c: Color32| if dim { c.gamma_multiply(0.5) } else { c };
    boxed(ui, outer, fade(theme::BG_SURFACE), 2.0, 12.0, 2.0, "tab");
    let mut clicked = None;
    let mut cx = x + 2.0;
    for (i, l) in labels.iter().enumerate() {
        let cell = r(cx, y + 2.0, widths[i], 32.0);
        if i == active {
            let rr = egui::CornerRadius::from(10.0);
            let rr = if labels.len() == 1 {
                rr
            } else if i == 0 {
                egui::CornerRadius { ne: 0, se: 0, ..rr }
            } else if i == labels.len() - 1 {
                egui::CornerRadius { nw: 0, sw: 0, ..rr }
            } else {
                egui::CornerRadius::ZERO
            };
            ui.painter().rect_filled(cell, rr, fade(theme::BUTTER));
        }
        if i + 1 < labels.len() {
            ui.painter()
                .rect_filled(r(cell.max.x, y + 2.0, 2.0, 32.0), 0.0, fade(theme::INK));
        }
        let resp = ui.interact(
            cell,
            Id::unique(("seg", id, i)),
            if dim { Sense::hover() } else { Sense::click() },
        );
        if resp.clicked() {
            clicked = Some(i);
        }
        if resp.hovered() && !dim {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let c = fade(theme::INK);
        if i == active {
            if record::active() {
                record::push(
                    Element::new("tab", cell)
                        .fill(fade(theme::BUTTER))
                        .border(0.0)
                        .radius(0.0)
                        .shadow(0.0)
                        .text(l)
                        .font(
                            theme::T_SEG.face.css_family(),
                            theme::T_SEG.size,
                            theme::T_SEG.face.weight(),
                        ),
                );
            }
            let lw = tw(ui, l, &theme::T_SEG);
            plain(
                ui,
                egui::pos2(cell.center().x - lw / 2.0, cell.min.y + 7.0),
                l,
                &theme::T_SEG,
                c,
            );
        } else {
            in_cell(ui, cell, l, &theme::T_SEG, c, Align::Mid);
        }
        cx += widths[i] + 2.0;
    }
    clicked
}

/// A filter chip (`.fchip`): returns (clicked body, clicked ×).
#[allow(clippy::too_many_arguments)]
pub fn chip(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    x: f32,
    y: f32,
    label: &str,
    fill: Color32,
    dashed: bool,
    close: bool,
    min_w: f32,
) -> (Rect, bool, bool) {
    chip_h(ui, id, x, y, label, fill, dashed, close, min_w, 28.0)
}

/// `chip` with its own height (the small "Sao chép" button is 22 px).
#[allow(clippy::too_many_arguments)]
pub fn chip_h(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    x: f32,
    y: f32,
    label: &str,
    fill: Color32,
    dashed: bool,
    close: bool,
    min_w: f32,
    h: f32,
) -> (Rect, bool, bool) {
    let lw = tw(ui, label.strip_suffix(" ▾").unwrap_or(label), &S12_16_500)
        + if label.ends_with(" ▾") { 7.0 } else { 0.0 };
    let xw = if close { 6.0 + 7.0 } else { 0.0 };
    let w = (2.0 * (1.5 + 10.0) + lw + xw).max(min_w);
    let rect = r(x, y, w, h);
    let resp = ui.interact(rect, Id::unique(("chip", id)), Sense::click());
    composite(
        ui,
        rect,
        fill,
        theme::BORDER_THIN,
        8.0,
        0.0,
        "chip",
        label,
        &S12_16_500,
    );
    if dashed {
        dashed_rect(ui, rect, 8.0, theme::INK, 1.5, 4.0, 3.0);
    }
    if let Some(base) = label.strip_suffix(" ▾") {
        let bw = tw(ui, base, &S12_16_500);
        plain(
            ui,
            egui::pos2(rect.min.x + 11.5, y + (h - 16.0) / 2.0),
            base,
            &S12_16_500,
            theme::INK,
        );
        tri(
            ui,
            '▾',
            egui::pos2(rect.min.x + 11.5 + bw + 9.0, y + 14.0),
            7.0,
            theme::INK,
            None,
            ("Be Vietnam Pro", 12.0, 500),
        );
    } else {
        plain(
            ui,
            egui::pos2(rect.min.x + 11.5, y + (h - 16.0) / 2.0),
            label,
            &S12_16_500,
            theme::INK,
        );
    }
    let mut close_clicked = false;
    if close {
        let xr = r(rect.max.x - 11.5 - 7.0, y + 6.0, 7.0, 16.0);
        text::left(ui, xr.min, "×", &M12_16, theme::INK);
        let cr = resp
            .interact_pointer_pos()
            .is_some_and(|p| p.x >= xr.min.x - 4.0);
        close_clicked = resp.clicked() && cr;
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    (rect, resp.clicked() && !close_clicked, close_clicked)
}

/// A count pill (`.pill`, 10 px) with its right edge at `right`: returns its rectangle.
pub fn count_pill(ui: &Ui, right: f32, y: f32, label: &str, fill: Color32, h: f32) -> Rect {
    let w = tw(ui, label, &S10_16_600) + 14.0;
    let rect = r(right - w, y, w, h);
    pill_text(
        ui,
        rect,
        fill,
        theme::BORDER_THIN,
        &S10_16_600,
        label,
        theme::INK,
        0.0,
    );
    rect
}

/// A danger pill `⚠N` (coral) at (x, y), 16 px high; returns its rectangle.
pub fn warn_pill(ui: &Ui, x: f32, y: f32, label: &str) -> Rect {
    let st = style(Face::Sans600, 10.0, 12.0);
    let w = crate::widgets::glyph::width(ui, label, &st) + 14.0;
    let rect = r(x, y, w, 16.0);
    composite(
        ui,
        rect,
        theme::CORAL,
        theme::BORDER_THIN,
        9999.0,
        0.0,
        "pill",
        label,
        &st,
    );
    crate::screens::sessions::silent(|| {
        crate::widgets::glyph::label(
            ui,
            egui::pos2(rect.min.x + 7.0, rect.min.y + 2.0),
            label,
            &st,
            theme::INK,
        );
    });
    rect
}

/// `HH:MM:SS` of a time in ms (local time).
pub fn clock(ms: i64) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|d| d.format("%H:%M:%S").to_string())
        .unwrap_or_else(|| "--:--:--".into())
}

/// `HH:MM` of a time in ms (local time).
pub fn clock_hm(ms: i64) -> String {
    clock(ms)[..5.min(clock(ms).len())].to_string()
}

/// `DD/MM` of a time in ms (local time).
pub fn day_month(ms: i64) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|d| d.format("%d/%m").to_string())
        .unwrap_or_default()
}

/// A duration as the boards write it: `58s`, `15m 45s`, `2h 25m`.
pub fn dur(ms: i64) -> String {
    let s = (ms.max(0) / 1000) as u64;
    if s < 60 {
        format!("{s}s")
    } else if s < 3600 {
        format!("{}m {:02}s", s / 60, s % 60)
    } else {
        format!("{}h {:02}m", s / 3600, (s % 3600) / 60)
    }
}

/// A token total in millions with two decimals: `0.31M`, `12.30M`.
pub fn mil(n: u64) -> String {
    format!("{:.2}M", n as f64 / 1e6)
}

/// A token count: `12.30M`, `402K`, `41.2K`, `60K`, `0.9K`.
pub fn tok(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.2}M", n as f64 / 1e6)
    } else {
        let s = format!("{:.1}", n as f64 / 1e3);
        format!("{}K", s.strip_suffix(".0").unwrap_or(&s))
    }
}

/// A count with a space between thousands: `48 210`.
pub fn num(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// Mono-less note style under the Token chart: sans 400, 11 px on a 14 px line.
pub fn style_note() -> TextStyle {
    style(Face::Sans400, 11.0, 14.0)
}

/// The colour of a query key: lavender darkened to 70 per cent.
pub fn query_key_color() -> Color32 {
    Color32::from_rgb(97, 80, 178)
}

/// A small solid triangle that stands in for `▸`, `◂` or `▾` (no font has them).
pub fn tri(
    ui: &Ui,
    which: char,
    c: Pos2,
    size: f32,
    color: Color32,
    cell: Option<Rect>,
    font: (&str, f32, u16),
) {
    let s = size / 2.0;
    let pts = match which {
        '▸' => vec![
            egui::pos2(c.x - s * 0.6, c.y - s),
            egui::pos2(c.x + s * 0.8, c.y),
            egui::pos2(c.x - s * 0.6, c.y + s),
        ],
        '◂' => vec![
            egui::pos2(c.x + s * 0.6, c.y - s),
            egui::pos2(c.x - s * 0.8, c.y),
            egui::pos2(c.x + s * 0.6, c.y + s),
        ],
        _ => vec![
            egui::pos2(c.x - s, c.y - s * 0.6),
            egui::pos2(c.x + s, c.y - s * 0.6),
            egui::pos2(c.x, c.y + s * 0.8),
        ],
    };
    ui.painter()
        .add(egui::Shape::convex_polygon(pts, color, egui::Stroke::NONE));
    if record::active() {
        let rect = cell.unwrap_or_else(|| Rect::from_center_size(c, egui::vec2(size, size)));
        record::push(
            Element::new("text", rect)
                .text(&which.to_string())
                .font(font.0, font.1, font.2),
        );
    }
}

/// Draws a box and records ONE element with its text and font (the board holds it as one).
#[allow(clippy::too_many_arguments)]
pub fn composite(
    ui: &Ui,
    rect: Rect,
    fill: Color32,
    border: f32,
    radius: f32,
    shadow: f32,
    kind: &str,
    label: &str,
    st: &TextStyle,
) {
    paint_box(ui, rect, fill, border, radius, shadow);
    if record::active() {
        record::push(
            Element::new(kind, rect)
                .fill(fill)
                .border(border)
                .radius(radius)
                .shadow(shadow)
                .text(label)
                .font(st.face.css_family(), st.size, st.face.weight()),
        );
    }
}

/// Draws `s` without recording it.
pub fn plain(ui: &Ui, pos: Pos2, s: &str, st: &TextStyle, c: Color32) -> Rect {
    crate::screens::sessions::silent(|| text::left(ui, pos, s, st, c))
}

/// How a text sits in its cell.
#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    /// At the left edge.
    Left,
    /// In the middle.
    Mid,
    /// At the right edge.
    Right,
}

/// Draws `s` aligned in `cell` and records the whole cell as the text element.
pub fn in_cell(ui: &Ui, cell: Rect, s: &str, st: &TextStyle, c: Color32, a: Align) {
    let w = tw(ui, s, st);
    let x = match a {
        Align::Left => cell.min.x,
        Align::Mid => cell.center().x - w / 2.0,
        Align::Right => cell.max.x - w,
    };
    plain(
        ui,
        egui::pos2(x, cell.min.y + (cell.height() - st.line) / 2.0),
        s,
        st,
        c,
    );
    if record::active() {
        record::push(Element::new("text", cell).text(s).font(
            st.face.css_family(),
            st.size,
            st.face.weight(),
        ));
    }
}

/// Draws a pill (box with its label centred) as one element.
#[allow(clippy::too_many_arguments)]
pub fn pill_text(
    ui: &Ui,
    rect: Rect,
    fill: Color32,
    border: f32,
    st: &TextStyle,
    label: &str,
    color: Color32,
    shadow: f32,
) {
    composite(ui, rect, fill, border, 9999.0, shadow, "pill", label, st);
    let w = tw(ui, label, st);
    plain(
        ui,
        egui::pos2(
            rect.center().x - w / 2.0,
            rect.min.y + (rect.height() - st.line) / 2.0,
        ),
        label,
        st,
        color,
    );
}

/// Draws `s` and records it with the weight the board gives it (the fonts have one mono weight).
#[allow(clippy::too_many_arguments)]
pub fn put_wt(
    ui: &Ui,
    x: f32,
    y: f32,
    s: &str,
    st: &TextStyle,
    c: Color32,
    weight: u16,
    w: Option<f32>,
) -> Rect {
    let rc = plain(ui, egui::pos2(x, y), s, st, c);
    if record::active() {
        let rect = w.map(|w| r(x, y, w, st.line)).unwrap_or(rc);
        record::push(Element::new("text", rect).text(s).font(
            st.face.css_family(),
            st.size,
            weight,
        ));
    }
    rc
}

/// Draws `s` at `pos` and records it with the box `cell` (the board's span is wider than its text).
pub fn in_box(ui: &Ui, cell: Rect, pos: Pos2, s: &str, st: &TextStyle, c: Color32) {
    plain(ui, pos, s, st, c);
    if record::active() {
        record::push(Element::new("text", cell).text(s).font(
            st.face.css_family(),
            st.size,
            st.face.weight(),
        ));
    }
}

/// `composite` with a weight the font set has no file for (the record says what the board says).
#[allow(clippy::too_many_arguments)]
pub fn composite_wt(
    ui: &Ui,
    rect: Rect,
    fill: Color32,
    border: f32,
    radius: f32,
    shadow: f32,
    kind: &str,
    label: &str,
    st: &TextStyle,
    weight: u16,
) {
    paint_box(ui, rect, fill, border, radius, shadow);
    if record::active() {
        record::push(
            Element::new(kind, rect)
                .fill(fill)
                .border(border)
                .radius(radius)
                .shadow(shadow)
                .text(label)
                .font(st.face.css_family(), st.size, weight),
        );
    }
}
