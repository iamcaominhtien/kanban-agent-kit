//! `pill`: a soft status pill with a dot (`.pill`): 24 px high, padding 0 10, gap 6, thin border.

use super::{
    paint_box,
    record::{self, Element},
    text,
};
use crate::theme;
use egui::{Color32, Pos2, Rect, Ui};

/// The colour family of a pill: its pale fill and its dot colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Muted grey, for a neutral status.
    Neutral,
    /// Lavender fill and dot (the theme info colours), for an informative status.
    Info,
    /// Mint fill and dot (the theme success colours), for a done or passing status.
    Success,
    /// Butter fill and dot (the theme warning colours), for a status that needs a look.
    Warning,
    /// Coral fill and dot (the theme danger colours), for a failed or dangerous status.
    Danger,
}

impl Tone {
    /// The pale background colour of this tone.
    pub fn soft(self) -> Color32 {
        match self {
            Tone::Neutral => theme::BG_MUTED,
            Tone::Info => theme::INFO_SOFT,
            Tone::Success => theme::SUCCESS_SOFT,
            Tone::Warning => theme::WARNING_SOFT,
            Tone::Danger => theme::DANGER_SOFT,
        }
    }
    /// The stronger colour of the dot for this tone.
    pub fn dot(self) -> Color32 {
        match self {
            Tone::Neutral => theme::INK_SECONDARY,
            Tone::Info => theme::INFO,
            Tone::Success => theme::SUCCESS,
            Tone::Warning => theme::WARNING,
            Tone::Danger => theme::DANGER,
        }
    }
}

/// Height of every pill in points.
pub const HEIGHT: f32 = 24.0;

/// Width the pill takes for `label` (with its dot when `dot`).
pub fn width(ui: &Ui, label: &str, dot: bool) -> f32 {
    // 10 px padding and a border on each side (the border counts as one whole pixel in the board)
    2.0 * (10.0 + 1.0) + text::width(ui, label, &theme::T_PILL) + if dot { 8.0 + 6.0 } else { 0.0 }
}

/// Draw a pill with its top left corner at `pos`; returns its rectangle.
pub fn draw(ui: &Ui, pos: Pos2, label: &str, tone: Tone, dot: bool) -> Rect {
    // on whole pixels, as Chrome snaps a box (the board's pill starts at x 1315.8, drawn at 1316)
    let rect = Rect::from_min_size(
        pos.round(),
        egui::vec2(width(ui, label, dot).round(), HEIGHT),
    );
    paint_box(
        ui,
        rect,
        tone.soft(),
        theme::BORDER_THIN,
        theme::RADIUS_PILL,
        0.0,
    );
    let mut x = rect.min.x + 11.0;
    if dot {
        let c = egui::pos2(x + 4.0, rect.center().y);
        ui.painter()
            .circle(c, 4.0, tone.dot(), theme::ink_stroke(theme::BORDER_THIN));
        x += 14.0;
    }
    text::left(
        ui,
        egui::pos2(x, rect.min.y + 4.0),
        label,
        &theme::T_PILL,
        theme::INK,
    );
    if record::active() {
        record::push(
            Element::new("pill", rect)
                .text(label)
                .fill(tone.soft())
                .border(theme::BORDER_THIN)
                .radius(theme::RADIUS_PILL)
                .font(
                    theme::T_PILL.face.css_family(),
                    theme::T_PILL.size,
                    theme::T_PILL.face.weight(),
                ),
        );
    }
    rect
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    #[test]
    fn is_24_high_with_the_soft_fill_and_the_label_recorded() {
        let list = testing::record_ui(|ui| {
            let r = draw(
                ui,
                egui::pos2(10.0, 10.0),
                "Sample data",
                Tone::Warning,
                false,
            );
            assert_eq!(r.height(), 24.0);
        });
        let p = list.iter().find(|e| e.kind == "pill").unwrap();
        assert_eq!(p.fill, Some([255, 243, 204]));
        assert_eq!(p.text.as_deref(), Some("Sample data"));
        assert_eq!(record::texts(&list), vec!["Sample data".to_string()]);
    }

    #[test]
    fn the_pill_sits_on_whole_pixels() {
        let list = testing::record_ui(|ui| {
            draw(
                ui,
                egui::pos2(1315.8, 51.0),
                "Sample data",
                Tone::Warning,
                false,
            );
        });
        let p = list.iter().find(|e| e.kind == "pill").unwrap();
        assert_eq!((p.x.fract(), p.w.fract(), p.y.fract()), (0.0, 0.0, 0.0));
    }

    #[test]
    fn a_dot_adds_14_px() {
        testing::with_ui(|ui| {
            assert!((width(ui, "Xong", true) - width(ui, "Xong", false) - 14.0).abs() < 0.01);
        });
    }
}
