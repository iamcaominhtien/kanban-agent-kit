//! `statecard`: the 12 states the app shows instead of a blank or a zero (board `States`). One card
//! of 277 x 184.66 px: a 40 px sticker, a title, a body and, for some states, one extra (a meter,
//! a code line, a pill or a secondary button), centred as a column with a 6 px gap. The States
//! screen draws all 12; a screen that owns a state draws the same card with its own numbers, so a
//! state that occurs on two screens has the same words on both.

use super::{
    button::{self, Tint},
    card::Card,
    icon, meter, paint_box,
    record::{self, Element},
    text,
};
use crate::theme::{self, Face, TextStyle};
use egui::{Align2, Color32, Pos2, Rect, Ui};

/// Width of a state card.
pub const WIDTH: f32 = 277.0;
/// Height of a state card in the board.
pub const HEIGHT: f32 = 184.66;
/// Width of the text column inside a card (the card minus 2 x (20 padding + 2 border)).
pub const COLUMN: f32 = 233.0;

/// The 12 states, in the order of the board (left to right, top to bottom).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// No session was found in the projects folder.
    EmptyProject,
    /// The transcripts are being read.
    Loading,
    /// A transcript could not be read.
    LogUnreadable,
    /// The Claude Code version does not record a field.
    NotRecorded,
    /// The start context is over its limit.
    OverLimit,
    /// A running session has no final cost yet.
    PendingCost,
    /// The filters hide every session.
    FilterHidesAll,
    /// A hook failed.
    HookFailed,
    /// The AI analysis is off.
    AiOff,
    /// Some sessions have no AI label.
    NoLabels,
    /// An item was turned off and waits for the next scan.
    TurnedOff,
    /// No Claude Code session is running.
    NoRunning,
}

impl Kind {
    /// Every state, in the order of the board.
    pub const ALL: [Kind; 12] = [
        Kind::EmptyProject,
        Kind::Loading,
        Kind::LogUnreadable,
        Kind::NotRecorded,
        Kind::OverLimit,
        Kind::PendingCost,
        Kind::FilterHidesAll,
        Kind::HookFailed,
        Kind::AiOff,
        Kind::NoLabels,
        Kind::TurnedOff,
        Kind::NoRunning,
    ];
}

/// What a card shows under its body.
#[derive(Clone, Debug, PartialEq)]
pub enum Extra {
    /// Nothing.
    None,
    /// A meter filled to this share (0..1).
    Meter(f32),
    /// A 15 px monospace line.
    Mono15(String),
    /// A 13 px monospace line.
    Mono13(String),
    /// A pill in monospace, filled with this colour.
    MonoPill(String, Color32),
    /// A secondary button; its label.
    Button(String),
}

/// One card: its words and look.
#[derive(Clone, Debug)]
pub struct Spec {
    /// Which state this is.
    pub kind: Kind,
    /// The sticker's name in `assets`.
    pub sticker: &'static str,
    /// Background of the card.
    pub fill: Color32,
    /// The title.
    pub title: String,
    /// The body paragraph, as one string.
    pub body: String,
    /// Colour of the body text.
    pub body_color: Color32,
    /// The file named in a body that has a code span in it (the unreadable log).
    pub file: Option<String>,
    /// What goes under the body.
    pub extra: Extra,
}

/// One megabyte, in bytes.
pub const MB: u64 = 1_000_000;

/// `27900` -> `27.9k`, `25000` -> `25k`, `900` -> `900`.
pub fn fmt_k(n: u64) -> String {
    if n < 1000 {
        return n.to_string();
    }
    let s = format!("{:.1}", n as f64 / 1000.0);
    format!("{}k", s.strip_suffix(".0").unwrap_or(&s))
}

/// Store the active UI harness in `ctx` so state cards and labels adapt without changing `--sample`.
pub fn set_harness(ctx: &egui::Context, harness: kit_core::Harness) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("ui-harness"), harness));
}

/// Active UI harness stored in `ui`'s context (defaults to Claude Code).
pub fn harness(ui: &Ui) -> kit_core::Harness {
    ui.ctx()
        .data(|d| d.get_temp::<kit_core::Harness>(egui::Id::unique("ui-harness")))
        .unwrap_or(kit_core::Harness::Claude)
}

/// Empty-project body text adapted for the active harness.
pub fn empty_project_body(ui: &Ui) -> &'static str {
    match harness(ui) {
        kit_core::Harness::Claude => {
            "Chưa có phiên nào. Chạy Claude Code trong thư mục dự án rồi quay lại, app tự đọc phiên mới."
        }
        kit_core::Harness::Antigravity => {
            "Chưa có phiên nào. Chạy Antigravity trong thư mục dự án rồi quay lại, app tự đọc phiên mới."
        }
    }
}

/// No-running-session body text adapted for the active harness.
pub fn no_running_body(ui: &Ui) -> &'static str {
    match harness(ui) {
        kit_core::Harness::Claude => "Live hiện trống tới khi có Claude Code chạy ở một dự án.",
        kit_core::Harness::Antigravity => {
            "Live hiện trống tới khi có Antigravity chạy ở một dự án."
        }
    }
}

impl Spec {
    /// A card with the common parts; the constructors below fill in the rest.
    fn base(kind: Kind, sticker: &'static str, title: &str, body: &str) -> Spec {
        Spec {
            kind,
            sticker,
            fill: theme::BG_SURFACE,
            title: title.to_string(),
            body: body.to_string(),
            body_color: theme::INK,
            file: None,
            extra: Extra::None,
        }
    }

    /// "Dự án trống": no session yet.
    pub fn empty_project() -> Spec {
        Spec::base(
            Kind::EmptyProject,
            "flower",
            "Dự án trống",
            "Chưa có phiên nào. Chạy Claude Code trong thư mục dự án rồi quay lại, app tự đọc phiên mới.",
        )
    }

    /// "Đang tải N MB": `done` of `total` bytes read.
    pub fn loading(done: u64, total: u64) -> Spec {
        if total == 0 {
            // nothing to read: not a loading card with a bare 0
            let mut s = Spec::base(
                Kind::Loading,
                "nav-download",
                "Chưa có gì để tải",
                "Thư mục phiên trống · các màn khác vẫn dùng được",
            );
            s.body_color = theme::INK_SECONDARY;
            s.extra = Extra::Meter(0.0);
            return s;
        }
        let pct = ((done * 100 + total / 2).checked_div(total)).unwrap_or(0);
        let (unit, div) = if total < MB {
            ("KB", 1000.0)
        } else {
            ("MB", MB as f64)
        };
        let num = |b: u64| {
            let v = b as f64 / div;
            if v >= 10.0 || unit == "KB" {
                format!("{v:.0}")
            } else {
                format!("{v:.1}")
            }
        };
        let (d, t) = (num(done), num(total));
        let mut s = Spec::base(
            Kind::Loading,
            "nav-download",
            &format!("Đang tải {t} {unit}"),
            &format!("{d} / {t} {unit} ({pct}%) · các màn khác vẫn dùng được"),
        );
        s.body_color = theme::INK_SECONDARY;
        s.extra = Extra::Meter(if total == 0 {
            0.0
        } else {
            done as f32 / total as f32
        });
        s
    }

    /// "Không thể đọc log": `reason` (for example "Thiếu quyền đọc") about `file`.
    pub fn log_unreadable(reason: &str, file: &str) -> Spec {
        let mut s = Spec::base(
            Kind::LogUnreadable,
            "state-warn",
            "Không thể đọc log",
            &format!("{reason} . Cấp quyền rồi thử lại."),
        );
        s.fill = theme::CORAL_SOFT;
        s.file = Some(file.to_string());
        s.extra = Extra::Button("Thử lại".into());
        s
    }

    /// "Không thể đọc log" with the sentence of the error itself (no permission advice): for a
    /// failure that is not a missing permission, where the sentence says what to do.
    pub fn log_note(note: &str) -> Spec {
        let mut s = Spec::base(Kind::LogUnreadable, "state-warn", "Không thể đọc log", note);
        s.fill = theme::CORAL_SOFT;
        s.extra = Extra::Button("Thử lại".into());
        s
    }

    /// "Không có dữ liệu": the field is not recorded in this Claude Code version.
    pub fn not_recorded(version: &str) -> Spec {
        let mut s = Spec::base(
            Kind::NotRecorded,
            "tag",
            "Không có dữ liệu",
            "Claude Code bản này không ghi trường đó:",
        );
        s.extra = Extra::MonoPill(format!("not recorded in v{version}"), theme::BG_MUTED);
        s
    }

    /// "Vượt giới hạn": `tokens` against `limit`.
    pub fn over_limit(tokens: u64, limit: u64) -> Spec {
        let mut s = Spec::base(Kind::OverLimit, "metric-effort", "Vượt giới hạn", "");
        s.fill = theme::CORAL_SOFT;
        s.extra = Extra::Mono15(format!(
            "{} / {} (+{})",
            fmt_k(tokens),
            fmt_k(limit),
            fmt_k(tokens.saturating_sub(limit))
        ));
        s
    }

    /// "Chi phí đang tính": session `id`, with an estimate when there is one.
    pub fn pending_cost(id: &str, estimate: Option<f64>) -> Spec {
        let est = match estimate {
            Some(e) => format!("ước tính ~${e:.2}"),
            None => "đang tính".to_string(),
        };
        let mut s = Spec::base(
            Kind::PendingCost,
            "state-pending",
            "Chi phí đang tính",
            &format!("Phiên {id} · {est}, chưa tính vào tổng"),
        );
        s.fill = theme::BUTTER_SOFT;
        s
    }

    /// "Không khớp bộ lọc": `project` has `sessions` sessions, none matches `filter`.
    pub fn filter_hides_all(project: &str, sessions: usize, filter: &str) -> Spec {
        let mut s = Spec::base(
            Kind::FilterHidesAll,
            "action-filter",
            "Không khớp bộ lọc",
            &format!("{project} có {sessions} phiên, không phiên nào khớp \"{filter}\"."),
        );
        s.extra = Extra::Button("Xóa bộ lọc để xem lại".into());
        s
    }

    /// "Hook thất bại": `hook` (event and name) ended with `exit`.
    pub fn hook_failed(hook: &str, exit: Option<i32>) -> Spec {
        let mut s = Spec::base(Kind::HookFailed, "kind-hook", "Hook thất bại", "");
        s.extra = Extra::Mono13(hook.to_string());
        s.file = Some(match exit {
            Some(n) => format!("exit code {n}"),
            None => "exit code: không ghi".to_string(),
        });
        s
    }

    /// "Insights, AI tắt".
    pub fn ai_off() -> Spec {
        let mut s = Spec::base(
            Kind::AiOff,
            "metric-thinking",
            "Insights, AI tắt",
            "Satisfaction và kết quả task đang ẩn. Bật phân tích AI trong Settings.",
        );
        s.extra = Extra::Button("Mở Settings".into());
        s
    }

    /// "Chưa có nhãn AI": `unlabeled` of `total` sessions have no label.
    pub fn no_labels(unlabeled: usize, total: usize) -> Spec {
        Spec::base(
            Kind::NoLabels,
            "state-pending",
            "Chưa có nhãn AI",
            &format!(
                "{unlabeled} trong {total} phiên chưa gắn nhãn. Tỉ lệ chỉ tính trên {} phiên đã gắn.",
                total.saturating_sub(unlabeled)
            ),
        )
    }

    /// "Đã tắt, chờ quét lại": the start context `tokens_text` is an expected number.
    pub fn turned_off(tokens_text: &str) -> Spec {
        let mut s = Spec::base(
            Kind::TurnedOff,
            "action-turn-off",
            "Đã tắt, chờ quét lại",
            &format!(
                "Start context {tokens_text} là số dự kiến. Số đo thật cập nhật ở lần quét sau lượt đầu tiên."
            ),
        );
        s.fill = theme::BUTTER_SOFT;
        s
    }

    /// "Chưa có phiên chạy".
    pub fn no_running() -> Spec {
        Spec::base(
            Kind::NoRunning,
            "agent-main",
            "Chưa có phiên chạy",
            "Live hiện trống tới khi có Claude Code chạy ở một dự án.",
        )
    }

    /// The card as the board shows it, with the board's own numbers.
    pub fn board(kind: Kind) -> Spec {
        match kind {
            Kind::EmptyProject => Spec::empty_project(),
            Kind::Loading => Spec::loading(133 * MB, 196 * MB),
            Kind::LogUnreadable => Spec::log_unreadable("Thiếu quyền đọc", "…/3f9a21.jsonl"),
            Kind::NotRecorded => Spec::not_recorded("2.1.181"),
            Kind::OverLimit => Spec::over_limit(27_900, 25_000),
            Kind::PendingCost => Spec::pending_cost("3f9a21", Some(2.41)),
            Kind::FilterHidesAll => Spec::filter_hides_all("docs-site", 14, "Lỗi"),
            Kind::HookFailed => Spec::hook_failed("PostToolUse · lint", Some(2)),
            Kind::AiOff => Spec::ai_off(),
            Kind::NoLabels => Spec::no_labels(24, 112),
            Kind::TurnedOff => Spec::turned_off("24.5k"),
            Kind::NoRunning => Spec::no_running(),
        }
    }
}

/// The 15 px monospace line of the over-limit card.
const MONO15: TextStyle = TextStyle {
    face: Face::Mono500,
    size: 15.0,
    line: 24.0,
    spacing_em: 0.0,
    upper: false,
};
/// The 13 px monospace line of the hook and log cards.
const MONO13: TextStyle = TextStyle {
    face: Face::Mono500,
    size: 13.0,
    line: 24.0,
    spacing_em: 0.0,
    upper: false,
};
/// The 13 px monospace span inside a paragraph.
const MONO13_SPAN: TextStyle = TextStyle {
    face: Face::Mono500,
    size: 13.0,
    line: 20.0,
    spacing_em: 0.0,
    upper: false,
};
/// The 12 px monospace style of a pill.
const MONO12: TextStyle = TextStyle {
    face: Face::Mono500,
    size: 12.0,
    line: 16.0,
    spacing_em: 0.0,
    upper: false,
};

/// Height of the button of a card.
const BUTTON_H: f32 = 26.0;

/// Break `s` into lines of at most `max` px.
fn wrap(ui: &Ui, s: &str, style: &TextStyle, max: f32) -> Vec<String> {
    let mut lines: Vec<String> = vec![String::new()];
    for word in s.split_whitespace() {
        let cur = lines.last_mut().expect("one line");
        let next = if cur.is_empty() {
            word.to_string()
        } else {
            format!("{cur} {word}")
        };
        if cur.is_empty() || text::width(ui, &next, style) <= max {
            *cur = next;
        } else {
            lines.push(word.to_string());
        }
    }
    lines
}

/// The lines of the body. The unreadable-log body puts its file name in a code span on the first
/// line, so that line is cut where the span goes.
fn body_lines(ui: &Ui, spec: &Spec) -> Vec<String> {
    if spec.body.is_empty() {
        return Vec::new();
    }
    if spec.file.is_some() && spec.kind == Kind::LogUnreadable {
        // "Thiếu quyền đọc . Cấp quyền rồi thử lại.": the span replaces the gap before the dot
        let (a, b) = spec.body.split_once(" . ").unwrap_or((&spec.body, ""));
        return vec![a.to_string(), format!(". {b}")];
    }
    wrap(ui, &spec.body, &theme::T_BODY_SM, COLUMN)
}

/// Height of the content column of `spec`, for centring it in the card.
fn content_height(ui: &Ui, spec: &Spec) -> f32 {
    let mut h = 40.0 + 6.0 + 24.0;
    let lines = body_lines(ui, spec).len();
    if lines > 0 {
        h += 6.0 + 20.0 * lines as f32;
    }
    h += match &spec.extra {
        Extra::None => 0.0,
        Extra::Meter(_) => 6.0 + meter::HEIGHT,
        Extra::Mono15(_) | Extra::Mono13(_) => 6.0 + 24.0,
        Extra::MonoPill(..) => 6.0 + 24.0,
        Extra::Button(_) => 6.0 + BUTTON_H,
    };
    if spec.kind == Kind::HookFailed {
        h += 6.0 + 24.0;
    }
    h
}

/// Draw the card `spec` in `rect`; returns true when its button was clicked. `id` keeps the
/// hover and growth state of two cards apart.
pub fn draw(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug + Copy,
    rect: Rect,
    spec: &Spec,
) -> bool {
    Card::default()
        .fill(spec.fill)
        .show(ui, ("state", id), rect);
    let cx = rect.center().x;
    let h = content_height(ui, spec);
    let mut y = rect.min.y + 18.0 + ((rect.height() - 36.0 - h) / 2.0).max(0.0);
    icon::draw(
        ui,
        Rect::from_min_size(Pos2::new(cx - 20.0, y), egui::vec2(40.0, 40.0)),
        spec.sticker,
    );
    y += 46.0;
    text::draw(
        ui,
        Pos2::new(cx, y),
        Align2::CENTER_TOP,
        &spec.title,
        &theme::T_H3,
        theme::INK,
    );
    y += 30.0;
    if let Extra::Meter(frac) = &spec.extra {
        // the meter sits between the title and the body
        let r = Rect::from_min_size(
            Pos2::new(rect.min.x + 22.0, y),
            egui::vec2(COLUMN, meter::HEIGHT),
        );
        let grow = meter::grow(ui, ("state-meter", id), false);
        meter::draw(ui, r, *frac, theme::INK_SECONDARY, grow);
        y += meter::HEIGHT + 6.0;
    }
    let lines = body_lines(ui, spec);
    let body_top = y;
    for (i, l) in lines.iter().enumerate() {
        let ly = body_top + 20.0 * i as f32;
        if spec.kind == Kind::LogUnreadable && i == 0 {
            let file = spec.file.clone().unwrap_or_default();
            let (wa, wf) = (
                text::width(ui, &format!("{l} "), &theme::T_BODY_SM),
                text::width(ui, &file, &MONO13_SPAN),
            );
            let dot = text::width(ui, ".", &theme::T_BODY_SM);
            let x0 = cx - (wa + wf + dot) / 2.0;
            text::paint(
                ui,
                Pos2::new(x0, ly),
                Align2::LEFT_TOP,
                &format!("{l} "),
                &theme::T_BODY_SM,
                spec.body_color,
            );
            let mono = text::draw(
                ui,
                Pos2::new(x0 + wa, ly),
                Align2::LEFT_TOP,
                &file,
                &MONO13_SPAN,
                theme::INK,
            );
            text::paint(
                ui,
                Pos2::new(mono.max.x, ly),
                Align2::LEFT_TOP,
                ".",
                &theme::T_BODY_SM,
                spec.body_color,
            );
        } else if spec.kind == Kind::LogUnreadable && i == 1 {
            let t = l.trim_start_matches(". ");
            text::paint(
                ui,
                Pos2::new(cx, ly),
                Align2::CENTER_TOP,
                t,
                &theme::T_BODY_SM,
                spec.body_color,
            );
        } else {
            text::paint(
                ui,
                Pos2::new(cx, ly),
                Align2::CENTER_TOP,
                l,
                &theme::T_BODY_SM,
                spec.body_color,
            );
        }
    }
    if !lines.is_empty() {
        if record::active() {
            record::push(
                Element::new(
                    "text",
                    Rect::from_min_size(
                        Pos2::new(rect.min.x + 22.0, body_top),
                        egui::vec2(COLUMN, 20.0 * lines.len() as f32),
                    ),
                )
                .text(&spec.body)
                .font(
                    theme::T_BODY_SM.face.css_family(),
                    theme::T_BODY_SM.size,
                    theme::T_BODY_SM.face.weight(),
                ),
            );
        }
        y = body_top + 20.0 * lines.len() as f32 + 6.0;
    }
    let mut clicked = false;
    let col = Rect::from_min_size(Pos2::new(rect.min.x + 22.0, y), egui::vec2(COLUMN, 0.0));
    match &spec.extra {
        Extra::None => {}
        Extra::Meter(_) => {}
        Extra::Mono15(s) => {
            text::draw(
                ui,
                Pos2::new(cx, y),
                Align2::CENTER_TOP,
                s,
                &MONO15,
                theme::INK,
            );
        }
        Extra::Mono13(s) => {
            text::draw(
                ui,
                Pos2::new(cx, y),
                Align2::CENTER_TOP,
                s,
                &MONO13,
                theme::INK,
            );
            y += 30.0;
            if let Some(code) = &spec.file {
                mono_pill(ui, cx, y, code, theme::CORAL);
            }
        }
        Extra::MonoPill(s, fill) => {
            mono_pill(ui, cx, y, s, *fill);
        }
        Extra::Button(label) => {
            let r = Rect::from_min_size(col.min, egui::vec2(COLUMN, BUTTON_H));
            clicked = button::draw_in(ui, ("state-button", id), r, label, Tint::Secondary, true)
                .clicked();
        }
    }
    clicked
}

/// A pill in monospace (12 px) centred on `cx` with its top at `y`.
fn mono_pill(ui: &Ui, cx: f32, y: f32, label: &str, fill: Color32) {
    let w = text::width(ui, label, &MONO12) + 22.0;
    let r = Rect::from_min_size(
        Pos2::new((cx - w / 2.0).round(), y),
        egui::vec2(w.round(), 24.0),
    );
    paint_box(ui, r, fill, theme::BORDER_THIN, theme::RADIUS_PILL, 0.0);
    text::centered(ui, r, label, &MONO12, theme::INK);
    if record::active() {
        record::push(
            Element::new("pill", r)
                .text(label)
                .fill(fill)
                .border(theme::BORDER_THIN)
                .radius(theme::RADIUS_PILL)
                .font(MONO12.face.css_family(), MONO12.size, MONO12.face.weight()),
        );
    }
}

/// Draw `spec` as a notice in the bottom right corner of `content`, over the screen: the state a
/// real condition puts a screen in, when the screen has no empty body to hold it. Returns true
/// when the card's button was clicked. Not drawn under `--sample`: the boards of the screens
/// have no such card.
pub fn notice(ui: &mut Ui, content: Rect, spec: &Spec, slot: usize) -> bool {
    let r = Rect::from_min_size(
        Pos2::new(
            content.max.x - 24.0 - WIDTH - 4.0 - slot as f32 * (WIDTH + 16.0),
            content.max.y - 24.0 - HEIGHT - 4.0,
        ),
        egui::vec2(WIDTH, HEIGHT),
    );
    let mut clicked = false;
    egui::Area::new(egui::Id::unique(("state-notice", spec.kind as u8, slot)))
        .order(egui::Order::Middle)
        .fixed_pos(r.min)
        .constrain(false)
        .show(ui.ctx(), |ui| {
            clicked = draw(ui, spec.kind as u8, r, spec);
        });
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    #[test]
    fn k_numbers_drop_a_zero_decimal() {
        assert_eq!(fmt_k(27_900), "27.9k");
        assert_eq!(fmt_k(25_000), "25k");
        assert_eq!(fmt_k(900), "900");
        assert_eq!(fmt_k(2_900), "2.9k");
    }

    #[test]
    fn the_board_cards_say_the_board_words() {
        let body = |k| Spec::board(k).body;
        assert_eq!(
            body(Kind::Loading),
            "133 / 196 MB (68%) · các màn khác vẫn dùng được"
        );
        assert_eq!(
            body(Kind::FilterHidesAll),
            "docs-site có 14 phiên, không phiên nào khớp \"Lỗi\"."
        );
        assert_eq!(
            Spec::board(Kind::OverLimit).extra,
            Extra::Mono15("27.9k / 25k (+2.9k)".into())
        );
        assert_eq!(
            body(Kind::PendingCost),
            "Phiên 3f9a21 · ước tính ~$2.41, chưa tính vào tổng"
        );
    }

    #[test]
    fn a_card_records_one_card_and_its_title() {
        let list = testing::record_ui(|ui| {
            let r = Rect::from_min_size(Pos2::new(258.0, 198.0), egui::vec2(WIDTH, HEIGHT));
            draw(ui, 0u8, r, &Spec::board(Kind::EmptyProject));
        });
        assert_eq!(record::cards(&list).len(), 1);
        assert!(record::texts(&list).contains(&"Dự án trống".to_string()));
    }
}
