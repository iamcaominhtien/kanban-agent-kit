//! `pillbtn` (`.pillbtn`): the filter button of the Sessions board: 30 px high, 2 px ink border,
//! pill radius, hard shadow 2, padding 0 12, label 13/18 w600, any fill. The board gives it no
//! hover rule, so it does not lift; it only shows the keyboard focus ring and the pointing hand.

use super::{
    glyph, motion, paint_box,
    record::{self, Element},
};
use crate::theme;
use egui::{Color32, Id, Pos2, Rect, Response, Sense, Ui};

/// Height of the filter button in points, 30.
pub const HEIGHT: f32 = 30.0;
/// Horizontal padding on each side of the label, in points.
const PAD: f32 = 12.0;

/// Width the button takes for `label`.
pub fn width(ui: &Ui, label: &str) -> f32 {
    2.0 * (PAD + theme::BORDER_BASE) + glyph::width(ui, label, &theme::T_SEG)
}

/// Draw the button with its top left corner at `pos`.
pub fn draw(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    pos: Pos2,
    label: &str,
    fill: Color32,
) -> Response {
    let rect = Rect::from_min_size(pos, egui::vec2(width(ui, label), HEIGHT));
    let resp = ui.interact(rect, Id::unique(("pillbtn", id)), Sense::click());
    motion::focus_ring(ui, &resp, rect, HEIGHT / 2.0);
    paint_box(
        ui,
        rect,
        fill,
        theme::BORDER_BASE,
        theme::RADIUS_PILL,
        theme::SHADOW_SM,
    );
    let lw = glyph::width(ui, label, &theme::T_SEG);
    glyph::label(
        ui,
        egui::pos2(
            rect.center().x - lw / 2.0,
            rect.center().y - theme::T_SEG.line / 2.0,
        ),
        label,
        &theme::T_SEG,
        theme::INK,
    );
    if record::active() {
        record::push(
            Element::new("button", rect)
                .text(label)
                .fill(fill)
                .border(theme::BORDER_BASE)
                .radius(theme::RADIUS_PILL)
                .shadow(theme::SHADOW_SM)
                .font(
                    theme::T_SEG.face.css_family(),
                    theme::T_SEG.size,
                    theme::T_SEG.face.weight(),
                ),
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
    fn is_30_high_with_a_2_px_border_a_shadow_of_2_and_the_fill_recorded() {
        let list = testing::record_ui(|ui| {
            draw(ui, "a", egui::pos2(10.0, 10.0), "● Lỗi", theme::CORAL_SOFT);
        });
        let b = list.iter().find(|e| e.kind == "button").unwrap();
        assert_eq!((b.h, b.border, b.shadow), (30.0, 2.0, 2.0));
        assert_eq!(b.fill, Some([255, 228, 220]));
        assert_eq!(b.text.as_deref(), Some("● Lỗi"));
    }

    #[test]
    fn a_click_is_reported_and_the_button_does_not_lift_on_hover() {
        let mut h = testing::harness_state(
            egui::vec2(300.0, 100.0),
            |ui, n: &mut u32| {
                record::restart();
                if draw(ui, "a", egui::pos2(10.0, 10.0), "Tất cả", theme::BUTTER).clicked() {
                    *n += 1;
                }
            },
            0u32,
        );
        record::begin();
        h.run();
        let before = record::take();
        record::begin();
        testing::click(&mut h, egui::pos2(40.0, 25.0));
        assert_eq!(*h.state(), 1);
        h.event(egui::Event::PointerMoved(egui::pos2(40.0, 25.0)));
        h.run();
        let after = record::take();
        let y = |l: &[Element]| l.iter().find(|e| e.kind == "button").map(|e| (e.x, e.y));
        assert_eq!(
            y(&before),
            y(&after),
            "no hover lift on the board's pillbtn"
        );
    }
}
