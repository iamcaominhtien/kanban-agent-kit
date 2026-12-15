//! `meter`: a horizontal track with a fill (`.track` / `.fill`): 16 px high, 2 px ink border,
//! pill radius. `progress` is the growth animation `nb-grow` (0.8 s, scaleX from the left): pass
//! 1.0 for the end state; `grow` gives the animated value (and 1.0 when motion is reduced).

use super::{
    paint_box,
    record::{self, Element},
};
use crate::theme;
use egui::{epaint::StrokeKind, Color32, CornerRadius, Id, Rect, Ui};

/// Height of the meter track in points.
pub const HEIGHT: f32 = 16.0;
/// `nb-grow .8s cubic-bezier(.2,.8,.2,1)`
pub const GROW_SECONDS: f32 = 0.8;

/// Animated 0..1 progress of a growth animation that starts when the widget first draws.
pub fn grow(ui: &Ui, id: impl std::hash::Hash + std::fmt::Debug, reduce_motion: bool) -> f32 {
    if reduce_motion || super::motion::reduced(ui.ctx()) {
        return 1.0;
    }
    let id = Id::unique(("grow", id));
    let now = ui.input(|i| i.time);
    let start: f64 = ui
        .ctx()
        .data_mut(|d| *d.get_temp_mut_or_insert_with(id, || now));
    let t = (((now - start) as f32) / GROW_SECONDS).clamp(0.0, 1.0);
    if t < 1.0 {
        ui.ctx().request_repaint();
    }
    super::motion::bezier_out(t)
}

/// `rect` is the whole track; `frac` is the filled share of its inner width (0..1).
pub fn draw(ui: &Ui, rect: Rect, frac: f32, fill: Color32, progress: f32) {
    paint_box(
        ui,
        rect,
        theme::BG_SURFACE,
        theme::BORDER_BASE,
        theme::RADIUS_PILL,
        0.0,
    );
    let inner = rect.shrink(theme::BORDER_BASE);
    let w = inner.width() * frac.clamp(0.0, 1.0) * progress.clamp(0.0, 1.0);
    if w > 0.5 {
        let f = Rect::from_min_size(inner.min, egui::vec2(w, inner.height()));
        ui.painter()
            .rect_filled(f, CornerRadius::from((inner.height() / 2.0) as u8), fill);
        ui.painter().rect_stroke(
            f,
            CornerRadius::from((inner.height() / 2.0) as u8),
            egui::Stroke::new(0.0, theme::INK),
            StrokeKind::Inside,
        );
    }
    if record::active() {
        record::push(
            Element::new("meter", rect)
                .fill(fill)
                .border(theme::BORDER_BASE)
                .radius(theme::RADIUS_PILL)
                .named(&format!("{:.3}", frac)),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    #[test]
    fn fill_width_follows_the_fraction() {
        let r = Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(104.0, 16.0));
        let img = render!(egui::vec2(130.0, 40.0), |ui| draw(
            ui,
            r,
            0.5,
            theme::LAVENDER,
            1.0
        ));
        let px = |x: u32| img.get_pixel(x, 18).0;
        assert_eq!(px(30)[..3], [139, 114, 255], "inside the filled half");
        assert_eq!(px(100)[..3], [255, 253, 248], "inside the empty half");
    }

    #[test]
    fn zero_progress_draws_an_empty_track_and_reduced_motion_is_full() {
        let r = Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(104.0, 16.0));
        let img = render!(egui::vec2(130.0, 40.0), |ui| draw(
            ui,
            r,
            1.0,
            theme::LAVENDER,
            0.0
        ));
        assert_eq!(img.get_pixel(30, 18).0[..3], [255, 253, 248]);
        testing::with_ui(|ui| assert_eq!(grow(ui, "m", true), 1.0));
    }

    #[test]
    fn growth_starts_at_zero_and_ends_at_one() {
        let mut h = testing::harness_state(
            egui::vec2(100.0, 50.0),
            |ui, seen: &mut Vec<f32>| seen.push(grow(ui, "g", false)),
            Vec::new(),
        );
        h.run_steps(40);
        let seen = h.state().clone();
        assert!(seen[0] < 0.2, "first frame: {}", seen[0]);
        assert!(
            *seen.last().unwrap() > 0.99,
            "last frame: {}",
            seen.last().unwrap()
        );
        assert!(seen.windows(2).all(|w| w[1] >= w[0]), "never goes back");
    }
}
