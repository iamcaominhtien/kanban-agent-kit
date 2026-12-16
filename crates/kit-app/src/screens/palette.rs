//! The command palette (board `Palette`): a search field over a list of every screen, the States
//! screen and two actions, in a modal over the screen you came from. Typing filters the rows,
//! the arrow keys move the selection, Enter opens the selected row, Escape closes, a click opens
//! a row. The `G` then letter chords (`CHORDS`) go to the same screens without opening it.
//! Geometry is the board's (`design/spec/Palette.md`): a 620 px modal at x 410, 14 px padding,
//! a 40 px field, rows of 42 px.

use crate::sample::palette::Data;
use crate::state::{Route, State};
use crate::theme::{self, TextStyle};
use crate::widgets::{
    icon, paint_box,
    record::{self, Element},
    text,
};
use egui::{Align2, Context, Id, Key, Modifiers, Pos2, Rect, Sense, TextEdit, Ui};

/// Width of the modal.
const MODAL_W: f32 = 620.0;
/// Top of the modal in the frame (`(810 - 653) / 2`).
const MODAL_TOP: f32 = 78.5;
/// Height of the modal with all 12 rows.
const MODAL_H_FULL: f32 = 653.0;
/// Height of a row.
const ROW_H: f32 = 42.0;
/// Where the first row starts, from the top of the modal.
const ROWS_TOP: f32 = 92.0;

/// What a row does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// Go to this screen.
    Screen(Route),
    /// The action of the Turn off buttons: the Turn off dialog over Loaded.
    TurnOff,
    /// The action of the AI estimate badges: the AI analysis dialog over Insights.
    AiRun,
}

/// One row of the palette.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    /// What it does.
    pub target: Target,
    /// The icon's name.
    pub icon: &'static str,
    /// The label.
    pub label: &'static str,
    /// The chord shown at the right, when the row has one.
    pub chord: Option<&'static str>,
    /// More words that find the row (English names, aliases).
    pub keys: &'static str,
}

/// The 12 rows of the board, in order.
pub const ROWS: [Row; 12] = [
    row(
        Target::Screen(Route::Overview),
        "nav-home",
        "Tổng quan",
        Some("G O"),
        "overview home",
    ),
    row(
        Target::Screen(Route::Projects),
        "nav-folder",
        "Dự án",
        Some("G P"),
        "projects",
    ),
    row(
        Target::Screen(Route::Sessions),
        "agent-test-runner",
        "Lịch sử phiên",
        Some("G S"),
        "sessions history",
    ),
    row(
        Target::Screen(Route::Usage),
        "metric-cost",
        "Usage & chi phí",
        Some("G U"),
        "usage cost",
    ),
    row(
        Target::Screen(Route::Loaded),
        "nav-download",
        "Đã tải, chưa dùng",
        Some("G L"),
        "loaded unused",
    ),
    row(
        Target::Screen(Route::Context),
        "nav-doc",
        "Start context",
        Some("G C"),
        "context",
    ),
    row(
        Target::Screen(Route::Insights),
        "bulb",
        "Insights",
        Some("G I"),
        "insights",
    ),
    row(
        Target::Screen(Route::Live),
        "action-live",
        "Live",
        Some("G V"),
        "live running",
    ),
    row(
        Target::Screen(Route::Settings),
        "nav-settings",
        "Cài đặt",
        Some("G ,"),
        "settings",
    ),
    row(
        Target::Screen(Route::States),
        "tag",
        "Các trạng thái",
        None,
        "states",
    ),
    row(
        Target::TurnOff,
        "action-turn-off",
        "Tắt mục chưa dùng…",
        None,
        "turn off turnoff disable",
    ),
    row(
        Target::AiRun,
        "state-running",
        "Chạy phân tích AI…",
        None,
        "ai run airun analysis estimate",
    ),
];

/// The row of one session, found by typing but not listed on the board: the Session screen shows
/// one session at a time and has no place in the list of screens.
const SESSION_ROW: Row = row(
    Target::Screen(Route::Session),
    "agent-main",
    "Phiên gần nhất",
    None,
    "session phiên",
);

/// A row, for the tables above.
const fn row(
    target: Target,
    icon: &'static str,
    label: &'static str,
    chord: Option<&'static str>,
    keys: &'static str,
) -> Row {
    Row {
        target,
        icon,
        label,
        chord,
        keys,
    }
}

/// The `G` then letter chords: the key after `G` and the screen it opens.
pub const CHORDS: [(Key, Route); 9] = [
    (Key::O, Route::Overview),
    (Key::P, Route::Projects),
    (Key::S, Route::Sessions),
    (Key::U, Route::Usage),
    (Key::L, Route::Loaded),
    (Key::C, Route::Context),
    (Key::I, Route::Insights),
    (Key::V, Route::Live),
    (Key::Comma, Route::Settings),
];

/// The screen of a chord key.
pub fn chord_target(key: Key) -> Option<Route> {
    CHORDS.iter().find(|(k, _)| *k == key).map(|(_, r)| *r)
}

/// Lower-case and without Vietnamese marks, so "du an" finds "Dự án".
pub fn fold(s: &str) -> String {
    const FROM: &str = "àáảãạăằắẳẵặâầấẩẫậèéẻẽẹêềếểễệìíỉĩịòóỏõọôồốổỗộơờớởỡợùúủũụưừứửữựỳýỷỹỵđ";
    const TO: &str = "aaaaaaaaaaaaaaaaaeeeeeeeeeeeiiiiiooooooooooooooooouuuuuuuuuuuyyyyyd";
    s.to_lowercase()
        .chars()
        .map(|c| {
            FROM.chars()
                .position(|f| f == c)
                .and_then(|i| TO.chars().nth(i))
                .unwrap_or(c)
        })
        .collect()
}

/// The rows that match `query`: every word of it must be in the label or the keys of a row. An
/// empty query lists the 12 rows of the board; a query may also find the session row.
pub fn filter(query: &str) -> Vec<Row> {
    let q = fold(query);
    let words: Vec<&str> = q.split_whitespace().collect();
    if words.is_empty() {
        return ROWS.to_vec();
    }
    ROWS.iter()
        .chain(std::iter::once(&SESSION_ROW))
        .filter(|r| {
            let hay = format!("{} {}", fold(r.label), r.keys);
            words.iter().all(|w| hay.contains(w))
        })
        .copied()
        .collect()
}

/// What the palette remembers between frames.
#[derive(Clone, Debug, Default)]
struct Typed {
    /// The query.
    query: String,
    /// The selected row, as an index into the filtered rows.
    selected: usize,
}

/// Where the query and the selection are kept.
fn typed_id() -> Id {
    Id::unique("palette-typed")
}

/// The query now.
pub fn query(ctx: &Context) -> String {
    ctx.data(|d| d.get_temp::<Typed>(typed_id()))
        .unwrap_or_default()
        .query
}

/// The selected row's index now.
pub fn selected(ctx: &Context) -> usize {
    ctx.data(|d| d.get_temp::<Typed>(typed_id()))
        .unwrap_or_default()
        .selected
}

/// Forget the query and the selection (the palette opens empty).
pub fn reset(ctx: &Context) {
    ctx.data_mut(|d| d.remove::<Typed>(typed_id()));
}

/// Go to the screen before the palette; the Overview when there is none.
fn close(ctx: &Context, st: &mut State) {
    reset(ctx);
    if !st.go_back() {
        st.route = Route::Overview;
    }
}

/// Open a row: close the palette, then go where the row says. The two actions do what the
/// buttons they mirror do (`turnoff::open`, `st.go(Route::AiRun)`).
pub fn open(ctx: &Context, st: &mut State, target: Target) {
    close(ctx, st);
    match target {
        Target::Screen(r) => st.go(r),
        Target::TurnOff => st.go(Route::Turnoff),
        Target::AiRun => st.go(Route::AiRun),
    }
}

/// The 11 px monospace style of a chord chip.
const KBD: TextStyle = theme::T_KBD;

/// Draws the palette over the screen it was opened from.
pub fn show(ui: &mut Ui, st: &mut State, content: Rect) {
    let ctx = ui.ctx().clone();
    let words = match &st.data.sample {
        Some(s) => s.palette.clone(),
        None => Data::board(),
    };
    // the keys first, so that the screen behind (a dialog that closes on Escape) never sees them
    let (down, up, enter, esc) = ui.input_mut(|i| {
        (
            i.consume_key(Modifiers::NONE, Key::ArrowDown),
            i.consume_key(Modifiers::NONE, Key::ArrowUp),
            i.consume_key(Modifiers::NONE, Key::Enter),
            i.consume_key(Modifiers::NONE, Key::Escape),
        )
    });
    // the screen behind: the one before the palette on the back stack, the Overview when none
    let under = st
        .back
        .last()
        .copied()
        .filter(|r| *r != Route::Palette)
        .unwrap_or(Route::Overview);
    st.route = under;
    super::show(ui, st, content);
    if st.route == under {
        st.route = Route::Palette;
    }
    if st.route != Route::Palette {
        return; // the screen behind went somewhere else on its own
    }
    let mut typed: Typed = ctx
        .data(|d| d.get_temp::<Typed>(typed_id()))
        .unwrap_or_default();
    let rows = filter(&typed.query);
    let n = rows.len().max(1);
    if down {
        typed.selected = (typed.selected + 1) % n;
    }
    if up {
        typed.selected = (typed.selected + n - 1) % n;
    }
    typed.selected = typed.selected.min(n - 1);
    let frame = ctx.content_rect().shrink(2.0);
    // the scrim over the whole frame (the area paints it; only the modal is recorded as a card)
    if record::active() {
        record::push(Element::new("shape", frame).fill(theme::INK).named("scrim"));
    }
    let h = MODAL_H_FULL - ROW_H * (12.0 - rows.len().max(1) as f32).max(0.0);
    let modal = Rect::from_min_size(
        Pos2::new(frame.center().x - MODAL_W / 2.0, MODAL_TOP),
        egui::vec2(MODAL_W, h),
    );
    let mut chosen: Option<Target> = None;
    let mut closed = esc;
    egui::Area::new(Id::unique("palette-area"))
        .order(egui::Order::Foreground)
        .fixed_pos(frame.min)
        .constrain(false)
        .show(&ctx, |ui| {
            let scrim = ui.interact(frame, Id::unique("palette-scrim"), Sense::click());
            ui.painter().rect_filled(frame, 0.0, theme::SCRIM);
            if scrim.clicked() && !modal.contains(scrim.interact_pointer_pos().unwrap_or_default())
            {
                closed = true;
            }
            paint_box(
                ui,
                modal,
                theme::BG_SURFACE,
                theme::BORDER_THICK,
                theme::RADIUS_LG,
                theme::SHADOW_LG,
            );
            if record::active() {
                // the modal is a card of the board (the compare harness counts cards by this record)
                for kind in ["dialog", "card"] {
                    record::push(
                        Element::new(kind, modal)
                            .fill(theme::BG_SURFACE)
                            .border(theme::BORDER_THICK)
                            .radius(theme::RADIUS_LG)
                            .shadow(theme::SHADOW_LG),
                    );
                }
            }
            let x0 = modal.min.x + 16.0;
            let w = modal.width() - 32.0;
            // the search field
            let field = Rect::from_min_size(Pos2::new(x0, modal.min.y + 16.0), egui::vec2(w, 40.0));
            paint_box(
                ui,
                field,
                theme::BG_SURFACE,
                theme::BORDER_BASE,
                theme::RADIUS_SM,
                0.0,
            );
            if record::active() {
                record::push(
                    Element::new("input", field)
                        .fill(theme::BG_SURFACE)
                        .border(theme::BORDER_BASE)
                        .radius(theme::RADIUS_SM),
                );
            }
            let inner = Rect::from_min_max(
                Pos2::new(field.min.x + 14.0, field.min.y + 2.0),
                Pos2::new(field.max.x - 14.0, field.max.y - 2.0),
            );
            let before = typed.query.clone();
            let te = TextEdit::singleline(&mut typed.query)
                .id(Id::unique("palette-input"))
                .frame(egui::Frame::NONE)
                .font(theme::T_INPUT.font_id())
                .text_color(theme::INK)
                .margin(egui::Margin::ZERO)
                .align(egui::Align2::LEFT_CENTER);
            let r = ui.put(inner, te);
            r.request_focus();
            let label = words.placeholder.clone();
            r.widget_info(|| egui::WidgetInfo::text_edit(true, "", "", label.clone()));
            if typed.query != before {
                typed.selected = 0;
            }
            let (shown, color) = if typed.query.is_empty() {
                (words.placeholder.as_str(), theme::INK_SECONDARY)
            } else {
                (typed.query.as_str(), theme::INK)
            };
            if typed.query.is_empty() {
                text::left(
                    ui,
                    Pos2::new(inner.min.x, field.center().y - theme::T_INPUT.line / 2.0),
                    shown,
                    &theme::T_INPUT,
                    color,
                );
            } else if record::active() {
                record::push(
                    Element::new(
                        "text",
                        Rect::from_min_size(inner.min, egui::vec2(inner.width(), 20.0)),
                    )
                    .text(shown)
                    .font(
                        theme::T_INPUT.face.css_family(),
                        theme::T_INPUT.size,
                        theme::T_INPUT.face.weight(),
                    ),
                );
            }
            // the section label, in the board's 588 x 28 box with 8 px of padding
            text::paint(
                ui,
                Pos2::new(x0 + 8.0, modal.min.y + 70.0),
                Align2::LEFT_TOP,
                &words.section,
                &theme::T_LABEL,
                theme::INK_SECONDARY,
            );
            if record::active() {
                record::push(
                    Element::new(
                        "text",
                        Rect::from_min_size(Pos2::new(x0, modal.min.y + 64.0), egui::vec2(w, 28.0)),
                    )
                    .text(&words.section)
                    .font(
                        theme::T_LABEL.face.css_family(),
                        theme::T_LABEL.size,
                        theme::T_LABEL.face.weight(),
                    ),
                );
            }
            // the rows
            let rows_top = modal.min.y + ROWS_TOP;
            if rows.is_empty() {
                text::left(
                    ui,
                    Pos2::new(x0 + 14.0, rows_top + 11.0),
                    &words.no_match,
                    &theme::T_NAV,
                    theme::INK_SECONDARY,
                );
            }
            for (i, row) in rows.iter().enumerate() {
                let rr = Rect::from_min_size(
                    Pos2::new(x0, rows_top + ROW_H * i as f32),
                    egui::vec2(w, ROW_H),
                );
                let resp = ui.interact(rr, Id::unique(("palette-row", i)), Sense::click());
                let on = i == typed.selected;
                if on {
                    paint_box(
                        ui,
                        rr,
                        theme::BUTTER,
                        theme::BORDER_BASE,
                        theme::RADIUS_MD,
                        theme::SHADOW_SM,
                    );
                } else if resp.hovered() {
                    paint_box(ui, rr, theme::BG_MUTED, 0.0, theme::RADIUS_MD, 0.0);
                }
                if record::active() {
                    // the board's row has no text of its own: the label is a span inside it
                    let mut e = Element::new("button", rr)
                        .named(row.label)
                        .border(if on { theme::BORDER_BASE } else { 0.0 })
                        .radius(theme::RADIUS_MD)
                        .shadow(if on { theme::SHADOW_SM } else { 0.0 })
                        .font(
                            theme::T_NAV.face.css_family(),
                            theme::T_NAV.size,
                            theme::T_NAV.face.weight(),
                        );
                    if on {
                        e = e.fill(theme::BUTTER);
                    }
                    record::push(e);
                }
                icon::draw(
                    ui,
                    Rect::from_min_size(
                        Pos2::new(rr.min.x + 14.0, rr.min.y + 9.0),
                        egui::vec2(24.0, 24.0),
                    ),
                    row.icon,
                );
                text::left(
                    ui,
                    Pos2::new(rr.min.x + 50.0, rr.min.y + 11.0),
                    row.label,
                    &theme::T_NAV,
                    theme::INK,
                );
                if let Some(c) = row.chord {
                    let kw = text::width(ui, c, &KBD) + 12.0;
                    let kbd = Rect::from_min_size(
                        Pos2::new(rr.max.x - 14.0 - kw, rr.min.y + 12.0),
                        egui::vec2(kw, 18.0),
                    );
                    paint_box(ui, kbd, theme::BG_MUTED, theme::BORDER_THIN, 6.0, 0.0);
                    if record::active() {
                        record::push(
                            Element::new("box", kbd)
                                .fill(theme::BG_MUTED)
                                .border(theme::BORDER_THIN)
                                .radius(6.0)
                                .named("kbd"),
                        );
                    }
                    text::centered(ui, kbd, c, &KBD, theme::INK);
                }
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    chosen = Some(row.target);
                }
            }
            // the hint line, with its line above
            let fy = modal.max.y - 16.0 - 33.0;
            ui.painter()
                .hline(x0..=x0 + w, fy + 0.5, theme::ink_stroke(theme::BORDER_THIN));
            footer(ui, Pos2::new(x0 + 8.0, fy + 7.0), &words.footer);
            if record::active() {
                record::push(
                    Element::new(
                        "text",
                        Rect::from_min_size(Pos2::new(x0, fy), egui::vec2(w, 33.0)),
                    )
                    .text(&words.footer)
                    .border(theme::BORDER_THIN)
                    .font(
                        theme::T_BODY_SM.face.css_family(),
                        theme::T_BODY_SM.size,
                        theme::T_BODY_SM.face.weight(),
                    ),
                );
            }
        });
    if enter && chosen.is_none() {
        chosen = rows.get(typed.selected).map(|r| r.target);
    }
    ctx.data_mut(|d| d.insert_temp(typed_id(), typed));
    if let Some(t) = chosen {
        open(&ctx, st, t);
    } else if closed {
        close(&ctx, st);
    }
}

/// Draw the hint line: the fonts have no arrows, so `↑` `↓` and `↵` are drawn as shapes in the
/// ink-secondary colour and the rest as text.
fn footer(ui: &Ui, pos: Pos2, line: &str) {
    let style = &theme::T_BODY_SM;
    let color = theme::INK_SECONDARY;
    let stroke = egui::Stroke::new(1.4, color);
    let mut x = pos.x;
    let mut run = String::new();
    let flush = |x: &mut f32, run: &mut String| {
        if !run.is_empty() {
            let r = text::paint(
                ui,
                Pos2::new(*x, pos.y),
                Align2::LEFT_TOP,
                run,
                style,
                color,
            );
            *x = r.max.x;
            run.clear();
        }
    };
    for c in line.chars() {
        if !matches!(c, '↑' | '↓' | '↵') {
            run.push(c);
            continue;
        }
        flush(&mut x, &mut run);
        let (cx, cy) = (x + 5.0, pos.y + 10.0);
        let p = ui.painter();
        match c {
            '↑' | '↓' => {
                let d = if c == '↑' { -1.0 } else { 1.0 };
                p.line_segment(
                    [Pos2::new(cx, cy - 5.0 * d), Pos2::new(cx, cy + 5.0 * d)],
                    stroke,
                );
                p.line_segment(
                    [
                        Pos2::new(cx, cy + 5.0 * d),
                        Pos2::new(cx - 3.0, cy + 2.0 * d),
                    ],
                    stroke,
                );
                p.line_segment(
                    [
                        Pos2::new(cx, cy + 5.0 * d),
                        Pos2::new(cx + 3.0, cy + 2.0 * d),
                    ],
                    stroke,
                );
                x += 8.0;
            }
            _ => {
                let pts = vec![
                    Pos2::new(cx + 5.0, cy - 5.0),
                    Pos2::new(cx + 5.0, cy + 2.0),
                    Pos2::new(cx - 5.0, cy + 2.0),
                ];
                p.add(egui::Shape::line(pts, stroke));
                p.line_segment(
                    [Pos2::new(cx - 5.0, cy + 2.0), Pos2::new(cx - 2.0, cy - 1.0)],
                    stroke,
                );
                p.line_segment(
                    [Pos2::new(cx - 5.0, cy + 2.0), Pos2::new(cx - 2.0, cy + 5.0)],
                    stroke,
                );
                x += 12.0;
            }
        }
    }
    flush(&mut x, &mut run);
}
