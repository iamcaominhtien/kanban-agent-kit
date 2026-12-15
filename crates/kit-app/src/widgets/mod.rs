//! The shared widgets. One file per widget, so a screen ticket adds a file and edits no other.
//! Every widget takes the screen rectangle it fills (the boards are placed in pixels), draws with
//! the tokens of `theme`, and records an `Element` (see `record`) when a test or `--shot` asks.

pub mod button;
pub mod card;
pub mod chips;
pub mod dialog;
pub mod header;
pub mod icon;
pub mod meter;
pub mod motion;
pub mod pill;
pub mod record;
pub mod ring;
pub mod row;
pub mod switch;
pub mod table;
pub mod text;
pub mod tooltip;

pub use record::Element;

use crate::theme;
use egui::{epaint::StrokeKind, Color32, CornerRadius, Rect, Ui};

/// A box with ink border and an optional hard offset shadow (no blur): the recipe of `.nb`.
pub fn paint_box(ui: &Ui, rect: Rect, fill: Color32, border: f32, radius: f32, shadow: f32) {
    let r = CornerRadius::from(radius.min(rect.height() / 2.0).min(255.0));
    let p = ui.painter();
    if shadow > 0.0 {
        p.rect_filled(rect.translate(egui::vec2(shadow, shadow)), r, theme::INK);
    }
    p.rect_filled(rect, r, fill);
    if border > 0.0 {
        p.rect_stroke(rect, r, theme::ink_stroke(border), StrokeKind::Inside);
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
