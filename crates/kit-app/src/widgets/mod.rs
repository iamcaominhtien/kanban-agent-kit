//! The shared widgets. One file per widget, so a screen ticket adds a file and edits no other.
//! Every widget takes the screen rectangle it fills (the boards are placed in pixels), draws with
//! the tokens of `theme`, and records an `Element` (see `record`) when a test or `--shot` asks.

pub mod aibadge;
pub mod anim;
pub mod button;
pub mod card;
pub mod chips;
pub mod dialog;
pub mod field;
pub mod glyph;
pub mod header;
pub mod icon;
pub mod meter;
pub mod motion;
pub mod pill;
pub mod pillbtn;
pub mod projectfilter;
pub mod record;
pub mod ring;
pub mod row;
pub mod statecard;
pub mod switch;
pub mod table;
pub mod tag;
pub mod text;
pub mod tooltip;

pub use record::Element;

use crate::theme;
use egui::{epaint::StrokeKind, Color32, CornerRadius, Rect, Ui};

/// Chrome draws the board's 1.5 px border as 1 px and its 2.5 px border as 2 px (whole pixels, at
/// 1x); the same here, so the ink lands on the same pixels. Recorded values stay the authored ones.
pub fn snap_border(width: f32) -> f32 {
    width.floor().max(1.0)
}

/// A box with ink border and an optional hard offset shadow (no blur): the recipe of `.nb`.
pub fn paint_box(ui: &Ui, rect: Rect, fill: Color32, border: f32, radius: f32, shadow: f32) {
    let r = CornerRadius::from(radius.min(rect.height() / 2.0).min(255.0));
    let p = ui.painter();
    if shadow > 0.0 {
        p.rect_filled(rect.translate(egui::vec2(shadow, shadow)), r, theme::INK);
    }
    p.rect_filled(rect, r, fill);
    if border > 0.0 {
        p.rect_stroke(
            rect,
            r,
            theme::ink_stroke(snap_border(border)),
            StrokeKind::Inside,
        );
    }
}

/// How far a pressable box is lifted: `(box offset, shadow offset)` for rest, hover and press, with
/// the 90 ms `cubic-bezier(.2,.8,.2,1)` transition of the stylesheet. `rest_shadow` is 4 for a card
/// and 2 for a small control.
pub fn press_offsets(
    ui: &Ui,
    id: egui::Id,
    hovered: bool,
    pressed: bool,
    rest_shadow: f32,
) -> (f32, f32) {
    if rest_shadow <= 0.0 {
        return (0.0, 0.0);
    }
    if motion::reduced(ui.ctx()) {
        // no transition: the final state at once (the stylesheet's `prefers-reduced-motion`)
        return if pressed {
            (theme::PRESS_SHIFT, theme::SHADOW_PRESSED)
        } else if hovered {
            (theme::HOVER_SHIFT, rest_shadow + 1.0)
        } else {
            (0.0, rest_shadow)
        };
    }
    let t = theme::PRESS_SECONDS;
    let th = motion::ease_bool(ui, id.with("hover"), hovered, t);
    let tp = motion::ease_bool(ui, id.with("press"), pressed, t);
    let lerp = |a: f32, b: f32, k: f32| a + (b - a) * k;
    let shift = lerp(lerp(0.0, theme::HOVER_SHIFT, th), theme::PRESS_SHIFT, tp);
    let shadow = lerp(
        lerp(rest_shadow, rest_shadow + 1.0, th),
        theme::SHADOW_PRESSED,
        tp,
    );
    (shift, shadow)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn borders_snap_to_whole_pixels_like_the_board() {
        assert_eq!(snap_border(theme::BORDER_THIN), 1.0);
        assert_eq!(snap_border(theme::BORDER_BASE), 2.0);
        assert_eq!(snap_border(theme::BORDER_THICK), 2.0);
    }

    #[test]
    fn a_thin_border_is_one_crisp_ink_pixel() {
        let r = Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(60.0, 24.0));
        let img = render!(egui::vec2(100.0, 60.0), |ui| paint_box(
            ui,
            r,
            theme::BG_SURFACE,
            theme::BORDER_THIN,
            12.0,
            0.0
        ));
        assert_eq!(img.get_pixel(40, 10).0[..3], [28, 25, 23]);
        assert_eq!(img.get_pixel(40, 11).0[..3], [255, 253, 248]);
    }
}
