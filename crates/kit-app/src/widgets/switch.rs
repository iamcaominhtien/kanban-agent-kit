//! `switch` (`.toggle`): 46 x 26, 2 px border, pill, a 18 px knob that moves 20 px; mint when on.

use super::{
    paint_box,
    record::{self, Element},
};
use crate::theme;
use egui::{Id, Pos2, Rect, Response, Sense, Ui};

/// Size of the switch in points, 46 by 26.
pub const SIZE: egui::Vec2 = egui::vec2(46.0, 26.0);

/// Draws a switch at `pos` that flips `on` on a click; returns the response.
pub fn draw(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    pos: Pos2,
    on: &mut bool,
) -> Response {
    let id = Id::unique(("switch", id));
    let rect = Rect::from_min_size(pos, SIZE);
    let mut resp = ui.interact(rect, id, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = super::motion::ease_bool(ui, id, *on, theme::PRESS_SECONDS);
    let fill = if *on { theme::MINT } else { theme::BG_MUTED };
    paint_box(ui, rect, fill, theme::BORDER_BASE, theme::RADIUS_PILL, 0.0);
    let c = egui::pos2(rect.min.x + 2.0 + 2.0 + 9.0 + 20.0 * t, rect.center().y);
    ui.painter().circle(
        c,
        9.0,
        theme::BG_SURFACE,
        theme::ink_stroke(theme::BORDER_THIN),
    );
    if record::active() {
        record::push(
            Element::new("switch", rect)
                .fill(fill)
                .border(theme::BORDER_BASE)
                .radius(theme::RADIUS_PILL)
                .named(if *on { "on" } else { "off" }),
        );
    }
    resp
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    #[test]
    fn is_46_by_26_and_mint_when_on() {
        for (on, fill) in [(false, [243, 236, 224]), (true, [92, 225, 184])] {
            let list = testing::record_ui(|ui| {
                let mut v = on;
                draw(ui, "s", egui::pos2(10.0, 10.0), &mut v);
            });
            let s = &list[0];
            assert_eq!((s.w, s.h, s.fill), (46.0, 26.0, Some(fill)));
        }
    }
}
