//! `dialog`: a modal over a scrim (`#1C191780`) for Turn off, AI run and the palette: 2.5 px ink
//! border, radius 16, shadow 6, padding 24. Escape or a click on the scrim closes it.

use super::{
    paint_box,
    record::{self, Element},
};
use crate::theme;
use egui::{Align2, Area, Id, Order, Rect, Sense, Ui, UiBuilder};

/// Show a dialog of `size` centred in `frame`; `content(ui, inner_rect)` draws inside the padding.
/// Returns false once the user closed it.
pub fn show(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    frame: Rect,
    size: egui::Vec2,
    content: impl FnOnce(&mut Ui, Rect),
) -> bool {
    let rect = Align2::CENTER_CENTER.align_size_within_rect(size, frame);
    let mut open = true;
    Area::new(Id::unique(("dialog", id)))
        .order(Order::Foreground)
        .fixed_pos(frame.min)
        .constrain(false)
        .show(ui.ctx(), |ui| {
            let scrim = ui.interact(frame, Id::unique("dialog-scrim"), Sense::click());
            ui.painter().rect_filled(frame, 0.0, theme::SCRIM);
            if scrim.clicked() && !rect.contains(scrim.interact_pointer_pos().unwrap_or_default()) {
                open = false;
            }
            paint_box(
                ui,
                rect,
                theme::BG_SURFACE,
                theme::BORDER_THICK,
                theme::RADIUS_LG,
                theme::SHADOW_LG,
            );
            let inner = rect.shrink(theme::SPACE_6);
            let mut child = ui.new_child(UiBuilder::new().max_rect(inner));
            content(&mut child, inner);
        });
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        open = false;
    }
    if record::active() {
        record::push(
            Element::new("dialog", rect)
                .fill(theme::BG_SURFACE)
                .border(theme::BORDER_THICK)
                .radius(theme::RADIUS_LG)
                .shadow(theme::SHADOW_LG),
        );
    }
    open
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    fn frame() -> Rect {
        Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(400.0, 300.0))
    }

    #[test]
    fn draws_the_scrim_and_a_centred_modal() {
        let img = render!(egui::vec2(400.0, 300.0), |ui| {
            show(ui, "d", frame(), egui::vec2(200.0, 100.0), |_, _| {});
        });
        let corner = img.get_pixel(5, 5).0;
        assert!(
            corner[0] < 200 && corner[0] > 100,
            "the canvas under the 50% scrim is darker: {corner:?}"
        );
        assert_eq!(
            img.get_pixel(200, 150).0[..3],
            [255, 253, 248],
            "modal surface at the centre"
        );
    }

    #[test]
    fn records_the_modal_rect_and_the_content_is_called() {
        let mut called = false;
        let list = testing::record_ui(|ui| {
            show(ui, "d", frame(), egui::vec2(200.0, 100.0), |_, inner| {
                called = true;
                assert_eq!(inner.size(), egui::vec2(152.0, 52.0));
            });
        });
        assert!(called);
        let d = list.iter().find(|e| e.kind == "dialog").unwrap();
        assert_eq!(
            (d.x, d.y, d.w, d.h, d.shadow, d.border),
            (100.0, 100.0, 200.0, 100.0, 6.0, 2.5)
        );
    }
}
