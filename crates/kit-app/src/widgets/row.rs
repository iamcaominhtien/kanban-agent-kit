//! `row`: one row of a table (`.tbl td`): 48 px high (26 for `tight`), a 1.5 px ink line under it,
//! muted background on hover. The caller draws the cells inside the returned rectangle.

use super::record::{self, Element};
use crate::theme;
use egui::{Id, Rect, Response, Sense, Ui};

/// Height of a row in points.
pub const HEIGHT: f32 = 48.0;
/// Height of a tight row in points.
pub const HEIGHT_TIGHT: f32 = 26.0;

/// Draws a row's hover fill and, unless `last`, its bottom line in `rect`; returns the response.
pub fn draw(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    rect: Rect,
    last: bool,
    clickable: bool,
) -> Response {
    let resp = ui.interact(
        rect,
        Id::unique(("row", id)),
        if clickable {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if resp.hovered() {
        ui.painter().rect_filled(rect, 0.0, theme::BG_MUTED);
    }
    if !last {
        // Chrome snaps the 1.5 px border of the board to one whole pixel
        let line = Rect::from_min_max(
            egui::pos2(rect.min.x, rect.bottom() - 1.0),
            rect.right_bottom(),
        );
        ui.painter().rect_filled(line, 0.0, theme::INK);
    }
    if record::active() {
        record::push(Element::new("row", rect).border(if last { 0.0 } else { theme::BORDER_THIN }));
    }
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_the_line_under_a_row_but_not_under_the_last() {
        let a = Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(100.0, 48.0));
        let b = Rect::from_min_size(egui::pos2(10.0, 58.0), egui::vec2(100.0, 48.0));
        let img = render!(egui::vec2(130.0, 120.0), |ui| {
            draw(ui, 1, a, false, false);
            draw(ui, 2, b, true, false);
        });
        assert_eq!(img.get_pixel(50, 57).0[..3], [28, 25, 23]);
        assert_eq!(img.get_pixel(50, 104).0[..3], [255, 249, 240]);
    }
}
