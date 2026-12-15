//! `ring`: a progress ring (the cache-hit ring, `.ringarc`): a track and an arc that starts at the
//! top and runs clockwise. `progress` is the draw animation `nb-ringdraw` (1 s, after 1.1 s).

use super::record::{self, Element};
use egui::{Color32, Pos2, Shape, Stroke, Ui};

/// Points on an arc of radius `r` from angle `from` to `to`, in radians from the top.
fn arc(center: Pos2, r: f32, from: f32, to: f32) -> Vec<Pos2> {
    let n = (((to - from).abs() * r) / 3.0).ceil().max(2.0) as usize;
    (0..=n)
        .map(|i| {
            let a = from + (to - from) * i as f32 / n as f32;
            center + egui::vec2(a.sin(), -a.cos()) * r
        })
        .collect()
}

/// A ring of outer radius `outer` and stroke `thickness`, filled `frac` (0..1) of the way round.
#[derive(Clone, Copy)]
pub struct Ring {
    /// Centre of the ring.
    pub center: Pos2,
    /// Outer radius in points.
    pub outer: f32,
    /// Width of the track and the arc in points.
    pub thickness: f32,
    /// Share of the full circle that the arc fills, from 0 to 1.
    pub frac: f32,
    /// Colour of the arc.
    pub color: Color32,
    /// Colour of the full circle behind the arc.
    pub track: Color32,
    /// The draw animation, 0..1 (1 is the end state).
    pub progress: f32,
}

/// Draws the track and the arc of `ring`, and records it when a recording runs.
pub fn draw(ui: &Ui, ring: &Ring) {
    let Ring {
        center,
        outer,
        thickness,
        frac,
        color,
        track,
        progress,
    } = *ring;
    let r = outer - thickness / 2.0;
    let full = std::f32::consts::TAU;
    ui.painter().add(Shape::line(
        arc(center, r, 0.0, full),
        Stroke::new(thickness, track),
    ));
    let sweep = full * frac.clamp(0.0, 1.0) * progress.clamp(0.0, 1.0);
    if sweep > 0.01 {
        ui.painter().add(Shape::line(
            arc(center, r, 0.0, sweep),
            Stroke::new(thickness, color),
        ));
    }
    if record::active() {
        let rect = egui::Rect::from_center_size(center, egui::vec2(2.0 * outer, 2.0 * outer));
        record::push(
            Element::new("ring", rect)
                .fill(color)
                .radius(outer)
                .named(&format!(
                    "{} percent",
                    (frac.clamp(0.0, 1.0) * 100.0).round()
                )),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_record_carries_the_boards_label() {
        // The board's inventory names the ring `89 percent` (its aria-label).
        let ring = |frac: f32| Ring {
            center: egui::pos2(50.0, 50.0),
            outer: 40.0,
            thickness: 10.0,
            frac,
            color: crate::theme::LAVENDER,
            track: crate::theme::BG_MUTED,
            progress: 1.0,
        };
        for (frac, name) in [
            (0.89, "89 percent"),
            (0.0, "0 percent"),
            (1.5, "100 percent"),
        ] {
            record::begin();
            let r = ring(frac);
            render!(egui::vec2(100.0, 100.0), |ui| draw(ui, &r));
            let list = record::take();
            let e = list
                .iter()
                .find(|e| e.kind == "ring")
                .expect("a ring element");
            assert_eq!(e.name.as_deref(), Some(name));
        }
    }

    #[test]
    fn the_arc_starts_at_the_top_and_goes_clockwise() {
        let c = egui::pos2(50.0, 50.0);
        let ring = Ring {
            center: c,
            outer: 40.0,
            thickness: 10.0,
            frac: 0.3,
            color: crate::theme::LAVENDER,
            track: crate::theme::BG_MUTED,
            progress: 1.0,
        };
        let img = render!(egui::vec2(100.0, 100.0), |ui| draw(ui, &ring));
        let at = |x: u32, y: u32| img.get_pixel(x, y).0[..3].to_vec();
        assert_eq!(at(50, 15), vec![139, 114, 255], "top: filled");
        assert_eq!(
            at(85, 50),
            vec![139, 114, 255],
            "right (30 per cent round): filled"
        );
        assert_eq!(at(50, 85), vec![243, 236, 224], "bottom: track");
        assert_eq!(at(15, 50), vec![243, 236, 224], "left: track");
    }
}
