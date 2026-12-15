//! Motion of the stylesheet: `cubic-bezier(.2,.8,.2,1)` (the press, hover and growth easing) and
//! the keyboard focus ring (`outline: 3px solid var(--focus-ring); outline-offset: 3px`).

use crate::theme;
use egui::{Id, Rect, Response, Ui};

/// CSS `cubic-bezier(.2,.8,.2,1)` evaluated at time `t` (0..1).
pub fn bezier_out(t: f32) -> f32 {
    const P1: (f32, f32) = (0.2, 0.8);
    const P2: (f32, f32) = (0.2, 1.0);
    let t = t.clamp(0.0, 1.0);
    let at = |u: f32, a: f32, b: f32| {
        3.0 * (1.0 - u) * (1.0 - u) * u * a + 3.0 * (1.0 - u) * u * u * b + u * u * u
    };
    // solve x(u) = t by bisection, then return y(u)
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..40 {
        let mid = (lo + hi) / 2.0;
        if at(mid, P1.0, P2.0) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    at((lo + hi) / 2.0, P1.1, P2.1)
}

/// The id under which the reduced-motion flag is stored in the context.
fn reduce_id() -> Id {
    Id::unique("reduce-motion")
}

/// Turn reduced motion on or off for every widget (the app copies `Settings.reduce_motion` here
/// each frame).
pub fn set_reduced(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(reduce_id(), on));
}

/// Whether reduced motion is on, false when it was never set.
pub fn reduced(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(reduce_id()))
        .unwrap_or(false)
}

/// 0..1 progress toward `on` over `seconds`, eased like the stylesheet; at once when motion is reduced.
pub fn ease_bool(ui: &Ui, id: Id, on: bool, seconds: f32) -> f32 {
    if reduced(ui.ctx()) {
        return if on { 1.0 } else { 0.0 };
    }
    ui.ctx()
        .animate_bool_with_time_and_easing(id, on, seconds, bezier_out)
}

/// The id of the flag that says the last focus change came from the keyboard.
fn keyboard_id() -> Id {
    Id::unique("focus-from-keyboard")
}

/// Call once per frame: Tab turns the focus ring on, a pointer press turns it off (`:focus-visible`).
pub fn track_focus_source(ui: &Ui) {
    let (tab, press) = ui.input(|i| (i.key_pressed(egui::Key::Tab), i.pointer.any_pressed()));
    if tab || press {
        ui.ctx().data_mut(|d| d.insert_temp(keyboard_id(), tab));
    }
}

/// Draw the focus ring around `rect` when `resp` has keyboard focus.
pub fn focus_ring(ui: &Ui, resp: &Response, rect: Rect, radius: f32) {
    let by_keyboard = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(keyboard_id()))
        .unwrap_or(false);
    if resp.has_focus() && by_keyboard {
        let r = rect.expand(theme::SPACE_1 - 1.0 + 3.0 / 2.0);
        ui.painter().rect_stroke(
            r,
            (radius + 3.0).min(255.0) as u8,
            egui::Stroke::new(3.0, theme::FOCUS_RING),
            egui::epaint::StrokeKind::Middle,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_focus_ring_is_drawn_for_keyboard_focus_only() {
        use crate::testing;
        let r = Rect::from_min_size(egui::pos2(40.0, 40.0), egui::vec2(100.0, 40.0));
        let img = |key_focus: bool| {
            let mut first = true;
            testing::render_ui(egui::vec2(200.0, 120.0), move |ui| {
                let resp = ui.interact(r, Id::unique("t"), egui::Sense::click());
                if first {
                    resp.request_focus();
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(keyboard_id(), key_focus));
                    first = false;
                }
                focus_ring(ui, &resp, r, 12.0);
            })
        };
        let Some(with) = img(true) else { return };
        let without = img(false).unwrap();
        let ring =
            |i: &image::RgbaImage| i.pixels().filter(|p| p.0[..3] == [139, 114, 255]).count();
        assert!(ring(&with) > 200, "ring pixels {}", ring(&with));
        assert_eq!(ring(&without), 0);
    }

    #[test]
    fn reduced_motion_is_instant_for_press_offsets_and_switch() {
        use crate::testing;
        testing::with_ui(|ui| {
            set_reduced(ui.ctx(), true);
            assert!(reduced(ui.ctx()));
            let id = Id::unique("p");
            assert_eq!(
                crate::widgets::press_offsets(ui, id, true, false, 4.0),
                (-1.0, 5.0)
            );
            assert_eq!(
                crate::widgets::press_offsets(ui, id, true, true, 4.0),
                (4.0, 0.0)
            );
            assert_eq!(ease_bool(ui, id, true, 1.0), 1.0);
            set_reduced(ui.ctx(), false);
        });
    }

    #[test]
    fn the_curve_starts_at_0_ends_at_1_and_is_front_loaded() {
        assert!(bezier_out(0.0).abs() < 1e-3);
        assert!((bezier_out(1.0) - 1.0).abs() < 1e-3);
        // cubic-bezier(.2,.8,.2,1): well past half at a quarter of the time
        assert!(bezier_out(0.25) > 0.6, "{}", bezier_out(0.25));
        let mut last = 0.0;
        for i in 0..=20 {
            let v = bezier_out(i as f32 / 20.0);
            assert!(v >= last - 1e-4);
            last = v;
        }
    }
}
