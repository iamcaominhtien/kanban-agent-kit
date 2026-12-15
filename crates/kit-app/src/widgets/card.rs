//! `card`: ink border, hard offset shadow (4 px at rest, 5 on hover, 0 pressed), optional candy
//! fill. Each card records its rectangle; `--shot` writes them to `NAME.layout.json` and
//! `tools/design_compare.py` matches them against the board's cards.

use super::{
    paint_box, press_offsets,
    record::{self, Element},
};
use crate::theme;
use egui::{Color32, Id, Rect, Response, Sense, Ui};

/// A card: a filled box with an ink border and a hard shadow, drawn by `show`.
pub struct Card {
    /// Background colour of the card.
    pub fill: Color32,
    /// Corner radius in points.
    pub radius: f32,
    /// Border width in points.
    pub border: f32,
    /// Offset of the hard shadow at rest, in points.
    pub shadow: f32,
    /// Whether the card reacts to clicks: it lifts on hover and presses on click.
    pub clickable: bool,
}

impl Default for Card {
    fn default() -> Self {
        Self {
            fill: theme::BG_SURFACE,
            radius: theme::RADIUS_LG,
            border: theme::BORDER_BASE,
            shadow: theme::SHADOW_MD,
            clickable: false,
        }
    }
}

impl Card {
    /// Sets the background colour of the card.
    pub fn fill(mut self, c: Color32) -> Self {
        self.fill = c;
        self
    }
    /// A tile that opens another screen: lifts on hover, presses down on click.
    pub fn clickable(mut self) -> Self {
        self.clickable = true;
        self
    }
    /// The ticket-shaped coral card of the Overview: 12 px radius.
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = r;
        self
    }

    /// Draw the card in `rect` (its layout box, as the board's DOM reports it).
    pub fn show(
        self,
        ui: &mut Ui,
        id: impl std::hash::Hash + std::fmt::Debug,
        rect: Rect,
    ) -> Response {
        let id = Id::unique(("card", id));
        let sense = if self.clickable {
            Sense::click()
        } else {
            Sense::hover()
        };
        let resp = ui.interact(rect, id, sense);
        let (shift, shadow) = if self.clickable {
            press_offsets(
                ui,
                id,
                resp.hovered(),
                resp.is_pointer_button_down_on(),
                self.shadow,
            )
        } else {
            (0.0, self.shadow)
        };
        paint_box(
            ui,
            rect.translate(egui::vec2(shift, shift)),
            self.fill,
            self.border,
            self.radius,
            shadow,
        );
        if record::active() {
            record::push(
                Element::new("card", rect)
                    .fill(self.fill)
                    .border(self.border)
                    .radius(self.radius)
                    .shadow(self.shadow),
            );
        }
        if self.clickable && resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        resp
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    fn r() -> Rect {
        Rect::from_min_size(egui::pos2(20.0, 20.0), egui::vec2(160.0, 80.0))
    }

    #[test]
    fn records_rect_fill_border_radius_and_shadow() {
        let list = testing::record_ui(|ui| {
            Card::default().fill(theme::BUTTER).show(ui, "c", r());
        });
        let c = &list[0];
        assert_eq!(c.kind, "card");
        assert_eq!((c.x, c.y, c.w, c.h), (20.0, 20.0, 160.0, 80.0));
        assert_eq!(
            (c.fill, c.border, c.radius, c.shadow),
            (Some([255, 216, 107]), 2.0, 16.0, 4.0)
        );
    }

    #[test]
    fn draws_ink_border_and_a_hard_shadow_without_blur() {
        let img = render!(egui::vec2(220.0, 140.0), |ui| {
            Card::default().show(ui, "c", r());
        });
        let px = |x: u32, y: u32| img.get_pixel(x, y).0;
        assert_eq!(px(100, 20)[..3], [28, 25, 23], "ink border on the top edge");
        assert_eq!(px(100, 60)[..3], [255, 253, 248], "surface fill inside");
        assert_eq!(
            px(100, 102)[..3],
            [28, 25, 23],
            "shadow 4 px below the bottom edge"
        );
        assert_eq!(
            px(100, 105)[..3],
            [255, 249, 240],
            "no blur beyond the 4 px (canvas colour)"
        );
    }
}
