//! `header`: the page title (drawn in capitals through its style, the authored string is kept)
//! followed by its sticker, 10 px to the right and 44 px square (the board: title at x 258,
//! sticker at 258 + title width + 10, 6.5 px above the title's line box).

use super::{
    icon,
    record::{self, Element},
    text,
};
use crate::theme;
use egui::{Pos2, Rect, Ui};

/// Draws the page title at pos and its sticker, if any, after it; returns the box of both.
pub fn draw(ui: &Ui, pos: Pos2, title: &str, sticker: Option<&str>) -> Rect {
    let t = text::left(ui, pos, title, &theme::T_PAGE_TITLE, theme::INK);
    let mut all = t;
    if let Some(name) = sticker {
        let s = Rect::from_min_size(
            egui::pos2(t.max.x + 10.0, t.min.y - 6.5),
            egui::vec2(44.0, 44.0),
        );
        icon::draw(ui, s, name);
        all = all.union(s);
    }
    if record::active() {
        record::push(Element::new("header", all).text(title));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    #[test]
    fn title_is_recorded_as_authored_and_the_sticker_follows_it() {
        let list = testing::record_ui(|ui| {
            draw(ui, egui::pos2(258.0, 124.5), "Tổng quan", Some("sun"));
        });
        assert_eq!(record::texts(&list), vec!["Tổng quan".to_string()]);
        let t = list.iter().find(|e| e.kind == "text").unwrap();
        let s = list.iter().find(|e| e.kind == "icon").unwrap();
        assert_eq!(s.name.as_deref(), Some("sun"));
        assert!((s.x - (t.x + t.w + 10.0)).abs() < 0.01);
        assert_eq!((s.w, s.h, s.y), (44.0, 44.0, 118.0));
    }
}
