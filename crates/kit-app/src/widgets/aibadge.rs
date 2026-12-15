//! `aibadge` (the `✦ AI estimate` button of the Insights board): a `.pillbtn` made 24 px high with
//! a 12 px label, a 2 px ink border, a pill radius and a hard shadow of 2. It marks a figure as an
//! AI estimate and opens the AI analysis dialog.

use super::{
    glyph, motion, paint_box,
    record::{self, Element},
};
use crate::theme::{self, Face, TextStyle};
use egui::{Id, Pos2, Rect, Response, Sense, Ui};

/// The 12 px label of the badge on an 18 px line.
pub const LABEL: TextStyle = TextStyle {
    face: Face::Sans600,
    size: 12.0,
    line: 18.0,
    spacing_em: 0.0,
    upper: false,
};
/// Height of the badge in points.
pub const HEIGHT: f32 = 24.0;
/// Padding on each side of the label, in points.
const PAD: f32 = 12.0;

/// Width the badge takes for `label`.
pub fn width(ui: &Ui, label: &str) -> f32 {
    2.0 * (PAD + theme::BORDER_BASE) + glyph::width(ui, label, &LABEL)
}

/// Draws the badge with its top left corner at `pos`; the response reports the click.
pub fn draw(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    pos: Pos2,
    label: &str,
) -> Response {
    let rect = Rect::from_min_size(pos, egui::vec2(width(ui, label), HEIGHT));
    let resp = ui.interact(rect, Id::unique(("aibadge", id)), Sense::click());
    motion::focus_ring(ui, &resp, rect, HEIGHT / 2.0);
    paint_box(
        ui,
        rect,
        theme::BG_SURFACE,
        theme::BORDER_BASE,
        theme::RADIUS_PILL,
        theme::SHADOW_SM,
    );
    let lw = glyph::width(ui, label, &LABEL);
    glyph::label(
        ui,
        egui::pos2(
            rect.center().x - lw / 2.0,
            rect.center().y - LABEL.line / 2.0,
        ),
        label,
        &LABEL,
        theme::INK,
    );
    if record::active() {
        record::push(
            Element::new("button", rect)
                .text(label)
                .fill(theme::BG_SURFACE)
                .border(theme::BORDER_BASE)
                .radius(theme::RADIUS_PILL)
                .shadow(theme::SHADOW_SM)
                .font(LABEL.face.css_family(), LABEL.size, LABEL.face.weight()),
        );
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    #[test]
    fn is_24_high_with_a_2_px_border_and_the_star_label_recorded_as_authored() {
        let list = testing::record_ui(|ui| {
            draw(ui, "a", egui::pos2(866.0, 363.5), "✦ AI estimate");
        });
        let b = list.iter().find(|e| e.kind == "button").unwrap();
        assert_eq!((b.h, b.border, b.shadow), (24.0, 2.0, 2.0));
        assert_eq!(b.text.as_deref(), Some("✦ AI estimate"));
        // the board's badge is 108.44 wide; the same label here is within a few px
        assert!((b.w - 108.44).abs() < 6.0, "{}", b.w);
    }
}
