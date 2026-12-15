//! `tooltip`: a small ink-bordered label next to the pointer, for hover texts.

use super::{
    paint_box,
    record::{self, Element},
    text,
};
use crate::theme;
use egui::{Pos2, Rect, Ui};

/// Draw the tooltip with its top left corner at `pos`; returns its rectangle.
pub fn draw(ui: &Ui, pos: Pos2, label: &str) -> Rect {
    let w = text::width(ui, label, &theme::T_BODY_SM) + 2.0 * theme::SPACE_3;
    let rect = Rect::from_min_size(pos, egui::vec2(w, 32.0));
    paint_box(
        ui,
        rect,
        theme::BG_SURFACE,
        theme::BORDER_THIN,
        theme::RADIUS_SM,
        theme::SHADOW_SM,
    );
    text::centered(ui, rect, label, &theme::T_BODY_SM, theme::INK);
    if record::active() {
        record::push(
            Element::new("tooltip", rect)
                .text(label)
                .fill(theme::BG_SURFACE)
                .border(theme::BORDER_THIN)
                .radius(theme::RADIUS_SM)
                .shadow(theme::SHADOW_SM),
        );
    }
    rect
}

/// Show `label` next to the pointer while `response` is hovered.
pub fn on_hover(ui: &Ui, response: &egui::Response, label: &str) {
    if response.hovered() {
        if let Some(p) = ui.ctx().pointer_hover_pos() {
            egui::Area::new(response.id.with("tip"))
                .order(egui::Order::Tooltip)
                .fixed_pos(p + egui::vec2(12.0, 16.0))
                .show(ui.ctx(), |ui| {
                    draw(ui, ui.max_rect().min, label);
                });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    #[test]
    fn records_the_text_and_is_32_high() {
        let list = testing::record_ui(|ui| {
            draw(ui, egui::pos2(10.0, 10.0), "Tắt trong dự án");
        });
        assert!(list.iter().any(|e| e.kind == "tooltip"
            && e.h == 32.0
            && e.text.as_deref() == Some("Tắt trong dự án")));
        assert_eq!(record::texts(&list), vec!["Tắt trong dự án".to_string()]);
    }
}
