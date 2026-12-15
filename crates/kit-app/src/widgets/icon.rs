//! `icon`: an icon or sticker of `assets`, drawn into a rectangle, recorded by name.
//! The SVGs have a 50 x 50 box around the boards' 48 grid, so the picture is drawn 50/48 larger
//! than the rectangle, from the same top left corner (the board's own SVG has `overflow: visible`).

use super::record::{self, Element};
use crate::icons;
use egui::{Image, Rect, Ui};

/// Draws icon `name` from the top left of `rect`, 50/48 of its size; draws nothing if unknown.
pub fn draw(ui: &Ui, rect: Rect, name: &str) {
    if record::active() {
        record::push(Element::new("icon", rect).named(name));
    }
    let Some(bytes) = icons::svg(name) else {
        // an unknown name is a bug that the spec test catches; draw nothing rather than panic
        return;
    };
    let scale = 50.0 / 48.0;
    let drawn = Rect::from_min_size(rect.min, rect.size() * scale);
    Image::from_bytes(icons::uri(name), bytes).paint_at(ui, drawn);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    #[test]
    fn records_the_name_and_rect() {
        let list = testing::record_ui(|ui| {
            draw(
                ui,
                Rect::from_min_size(egui::pos2(32.0, 60.0), egui::vec2(24.0, 24.0)),
                "nav-home",
            );
        });
        assert_eq!(list.len(), 1);
        assert_eq!(
            (list[0].kind.as_str(), list[0].name.as_deref()),
            ("icon", Some("nav-home"))
        );
        assert_eq!((list[0].x, list[0].y, list[0].w), (32.0, 60.0, 24.0));
    }

    #[test]
    fn draws_pixels_not_a_blank() {
        let img = render!(egui::vec2(100.0, 100.0), |ui| {
            draw(
                ui,
                Rect::from_min_size(egui::pos2(20.0, 20.0), egui::vec2(48.0, 48.0)),
                "sun",
            );
        });
        let inked = img.pixels().filter(|p| p.0[0] < 120).count();
        assert!(inked > 50, "the sun sticker drew only {inked} dark pixels");
    }
}
