//! `button` (`.btn`): 40 px high, 2 px ink border, radius 12, hard shadow (4 rest, 5 hover, 0
//! pressed), lavender by default or a tint. A disabled button is muted, dashed, with no shadow.

use super::{
    paint_box, press_offsets,
    record::{self, Element},
    text,
};
use crate::theme;
use egui::{Color32, Id, Pos2, Rect, Response, Sense, Shape, Stroke, Ui};

/// Height in points of a button drawn with draw; draw_in takes the height of its rect.
pub const HEIGHT: f32 = 40.0;

/// The fill colour of a button, one theme colour per tint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    /// Lavender fill, from `theme::LAVENDER`.
    Lavender,
    /// Surface fill, from `theme::BG_SURFACE`.
    Secondary,
    /// Mint fill, from `theme::MINT`.
    Mint,
    /// Butter fill, from `theme::BUTTER`.
    Butter,
    /// Coral fill, from `theme::CORAL`.
    Coral,
    /// Blush fill, from `theme::BLUSH`.
    Blush,
}

impl Tint {
    /// The button fill for this tint, from the theme palette.
    pub fn color(self) -> Color32 {
        match self {
            Tint::Lavender => theme::LAVENDER,
            Tint::Secondary => theme::BG_SURFACE,
            Tint::Mint => theme::MINT,
            Tint::Butter => theme::BUTTER,
            Tint::Coral => theme::CORAL,
            Tint::Blush => theme::BLUSH,
        }
    }
}

/// Width of a button with `label` (padding 16 each side).
pub fn width(ui: &Ui, label: &str) -> f32 {
    2.0 * theme::SPACE_4 + text::width(ui, label, &theme::T_BTN)
}

/// Draws a dashed outline just inside `rect`, used for a disabled button.
fn dashed_outline(ui: &Ui, rect: Rect, color: Color32) {
    let r = rect.shrink(1.0);
    let pts = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
        r.left_top(),
    ];
    ui.painter().extend(Shape::dashed_line(
        &pts,
        Stroke::new(theme::BORDER_BASE, color),
        5.0,
        4.0,
    ));
}

/// Draws a button with its top left corner at `pos`; returns the response for clicks.
pub fn draw(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    pos: Pos2,
    label: &str,
    tint: Tint,
    enabled: bool,
) -> Response {
    let rect = Rect::from_min_size(pos, egui::vec2(width(ui, label), HEIGHT));
    draw_in(ui, id, rect, label, tint, enabled)
}

/// Draws a button filling `rect`; `id` keeps its hover and press state apart.
pub fn draw_in(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    rect: Rect,
    label: &str,
    tint: Tint,
    enabled: bool,
) -> Response {
    let id = Id::unique(("button", id));
    let resp = ui.interact(
        rect,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    super::motion::focus_ring(ui, &resp, rect, theme::RADIUS_MD);
    if enabled {
        let (shift, shadow) = press_offsets(
            ui,
            id,
            resp.hovered(),
            resp.is_pointer_button_down_on(),
            theme::SHADOW_MD,
        );
        let r = rect.translate(egui::vec2(shift, shift));
        paint_box(
            ui,
            r,
            tint.color(),
            theme::BORDER_BASE,
            theme::RADIUS_MD,
            shadow,
        );
        text::centered(ui, r, label, &theme::T_BTN, theme::INK);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    } else {
        paint_box(ui, rect, theme::BG_MUTED, 0.0, theme::RADIUS_MD, 0.0);
        dashed_outline(ui, rect, theme::INK_SECONDARY);
        text::centered(ui, rect, label, &theme::T_BTN, theme::INK_SECONDARY);
    }
    if record::active() {
        let fill = if enabled {
            tint.color()
        } else {
            theme::BG_MUTED
        };
        record::push(
            Element::new("button", rect)
                .text(label)
                .fill(fill)
                .border(theme::BORDER_BASE)
                .radius(theme::RADIUS_MD)
                .shadow(if enabled { theme::SHADOW_MD } else { 0.0 })
                .font(
                    theme::T_BTN.face.css_family(),
                    theme::T_BTN.size,
                    theme::T_BTN.face.weight(),
                ),
        );
    }
    resp
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    #[test]
    fn is_40_high_with_a_shadow_and_a_tint() {
        let list = testing::record_ui(|ui| {
            draw(ui, "b", egui::pos2(10.0, 10.0), "Tắt", Tint::Coral, true);
        });
        let b = list.iter().find(|e| e.kind == "button").unwrap();
        assert_eq!((b.h, b.shadow, b.fill), (40.0, 4.0, Some([255, 122, 89])));
        assert_eq!(record::texts(&list), vec!["Tắt".to_string()]);
    }

    #[test]
    fn disabled_has_no_shadow_and_the_muted_fill() {
        let list = testing::record_ui(|ui| {
            draw(ui, "b", egui::pos2(10.0, 10.0), "Tắt", Tint::Coral, false);
        });
        let b = list.iter().find(|e| e.kind == "button").unwrap();
        assert_eq!((b.shadow, b.fill), (0.0, Some([243, 236, 224])));
    }

    #[test]
    fn a_click_is_reported() {
        let mut h = testing::harness_state(
            egui::vec2(200.0, 80.0),
            |ui, clicked: &mut bool| {
                if draw(ui, "b", egui::pos2(10.0, 10.0), "Go", Tint::Mint, true).clicked() {
                    *clicked = true;
                }
            },
            false,
        );
        h.run();
        let pos = egui::pos2(30.0, 30.0);
        h.event(egui::Event::PointerMoved(pos));
        h.run();
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        h.event(button(true));
        h.run();
        h.event(button(false));
        h.run();
        assert!(*h.state());
    }
}
