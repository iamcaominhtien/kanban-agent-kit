//! `tag`: the soft pill of the boards in the sizes they use (`.pill`): the 24 px status pill of a
//! table row (padding 10), the 30 px pill next to a page title (padding 12) and the 32 px pills of
//! a summary (padding 14, or 10 for a number). It may carry the 8 px status dot, and the dot of a
//! running session pulses (`nb-pulse 1.6s ease-in-out infinite`: scale 1 to 1.5, opacity 1 to .5).
//! It records a `pill` element, as `pill::draw` does.

use super::{
    glyph, motion, paint_box,
    record::{self, Element},
};
use crate::theme::{self, TextStyle};
use egui::{Color32, Pos2, Rect, Ui};

/// `.pulse{animation:nb-pulse 1.6s ease-in-out infinite}`
pub const PULSE_SECONDS: f32 = 1.6;
/// `@keyframes nb-pulse` at 50%: `transform: scale(1.5); opacity: .5`
pub const PULSE_SCALE: f32 = 1.5;
/// Opacity of the pulsing dot at its peak; it rests at full opacity.
pub const PULSE_OPACITY: f32 = 0.5;

/// A soft status pill with a label and an optional dot, drawn at a chosen size.
#[derive(Clone, Copy)]
pub struct Tag<'a> {
    /// The text shown in the pill.
    pub label: &'a str,
    /// Background colour of the pill.
    pub fill: Color32,
    /// The colour of the 8 px dot, if the pill has one.
    pub dot: Option<Color32>,
    /// Height of the pill in points.
    pub height: f32,
    /// Horizontal padding in points on each side, inside the 1 px border.
    pub pad: f32,
    /// Text style of the label.
    pub style: TextStyle,
    /// Whether the dot pulses; a pulsing dot repaints about every 33 ms unless motion is reduced.
    pub pulse: bool,
}

impl<'a> Tag<'a> {
    /// The 24 px pill of a table row.
    pub fn new(label: &'a str, fill: Color32) -> Self {
        Self {
            label,
            fill,
            dot: None,
            height: 24.0,
            pad: 10.0,
            style: theme::T_PILL,
            pulse: false,
        }
    }
    /// Adds a dot of colour `c` before the label.
    pub fn dot(mut self, c: Color32) -> Self {
        self.dot = Some(c);
        self
    }
    /// Sets whether the dot pulses.
    pub fn pulse(mut self, on: bool) -> Self {
        self.pulse = on;
        self
    }
    /// Sets the height, the horizontal padding and the label style.
    pub fn size(mut self, height: f32, pad: f32, style: TextStyle) -> Self {
        self.height = height;
        self.pad = pad;
        self.style = style;
        self
    }

    /// Width in points of the label, padding, 1 px border on each side and the dot.
    pub fn width(&self, ui: &Ui) -> f32 {
        // padding and a 1 px border on each side (the board's border counts as one whole pixel)
        2.0 * (self.pad + 1.0)
            + glyph::width(ui, self.label, &self.style)
            + if self.dot.is_some() { 8.0 + 6.0 } else { 0.0 }
    }

    /// Scale and opacity of the pulsing dot at time `t` seconds: both keyframe halves ease in and out.
    pub fn pulse_at(t: f64) -> (f32, f32) {
        let p = ((t / PULSE_SECONDS as f64).fract()) as f32;
        let half = if p < 0.5 { p * 2.0 } else { (1.0 - p) * 2.0 };
        // `ease-in-out` of the stylesheet, close to cubic-bezier(.42,0,.58,1)
        let e = half * half * (3.0 - 2.0 * half);
        (
            1.0 + (PULSE_SCALE - 1.0) * e,
            1.0 - (1.0 - PULSE_OPACITY) * e,
        )
    }

    /// Draw the pill with its top left corner at `pos`; returns its rectangle.
    pub fn draw(&self, ui: &Ui, pos: Pos2) -> Rect {
        let rect =
            Rect::from_min_size(pos.round(), egui::vec2(self.width(ui).round(), self.height));
        paint_box(
            ui,
            rect,
            self.fill,
            theme::BORDER_THIN,
            theme::RADIUS_PILL,
            0.0,
        );
        let mut x = rect.min.x + self.pad + 1.0;
        if let Some(dot) = self.dot {
            let c = egui::pos2(x + 4.0, rect.center().y);
            let (scale, alpha) = if self.pulse && !motion::reduced(ui.ctx()) {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(33));
                Self::pulse_at(ui.input(|i| i.time))
            } else {
                (1.0, 1.0)
            };
            let fade = |c: Color32| {
                Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (255.0 * alpha) as u8)
            };
            ui.painter().circle(
                c,
                (4.0 - theme::BORDER_THIN / 2.0) * scale,
                fade(dot),
                egui::Stroke::new(theme::BORDER_THIN, fade(theme::INK)),
            );
            if record::active() {
                record::push(
                    Element::new(
                        "shape",
                        Rect::from_center_size(c, egui::vec2(8.0, 8.0) * scale),
                    )
                    .fill(dot)
                    .border(theme::BORDER_THIN)
                    .radius(4.0 * scale)
                    .named("dot"),
                );
            }
            x += 14.0;
        }
        let ty = rect.min.y + (self.height - self.style.line) / 2.0;
        glyph::label(ui, egui::pos2(x, ty), self.label, &self.style, theme::INK);
        if record::active() {
            record::push(
                Element::new("pill", rect)
                    .text(self.label)
                    .fill(self.fill)
                    .border(theme::BORDER_THIN)
                    .radius(theme::RADIUS_PILL)
                    .font(
                        self.style.face.css_family(),
                        self.style.size,
                        self.style.face.weight(),
                    ),
            );
        }
        rect
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    #[test]
    fn the_table_pill_is_24_high_the_title_pill_30_and_the_summary_pill_32() {
        let list = testing::record_ui(|ui| {
            Tag::new("Xong", theme::MINT_SOFT)
                .dot(theme::MINT)
                .draw(ui, egui::pos2(10.0, 10.0));
            Tag::new("Đang chạy", theme::LAVENDER_SOFT)
                .dot(theme::LAVENDER)
                .size(30.0, 12.0, theme::T_PILL)
                .draw(ui, egui::pos2(10.0, 50.0));
            Tag::new("+412", theme::BG_MUTED)
                .size(32.0, 10.0, theme::T_PILL)
                .draw(ui, egui::pos2(10.0, 100.0));
        });
        let hs: Vec<f32> = list
            .iter()
            .filter(|e| e.kind == "pill")
            .map(|e| e.h)
            .collect();
        assert_eq!(hs, vec![24.0, 30.0, 32.0]);
    }

    #[test]
    fn a_dot_adds_14_px_and_a_wider_padding_2_px_a_side() {
        testing::with_ui(|ui| {
            let a = Tag::new("Xong", theme::MINT_SOFT);
            let b = a.dot(theme::MINT);
            assert!((b.width(ui) - a.width(ui) - 14.0).abs() < 0.01);
            let c = a.size(30.0, 12.0, theme::T_PILL);
            assert!((c.width(ui) - a.width(ui) - 4.0).abs() < 0.01);
        });
    }

    #[test]
    fn the_pulse_runs_from_scale_1_through_1_5_and_back() {
        let (s0, o0) = Tag::pulse_at(0.0);
        let (s1, o1) = Tag::pulse_at(0.8);
        let (s2, o2) = Tag::pulse_at(1.6);
        assert_eq!((s0, o0), (1.0, 1.0));
        assert!((s1 - PULSE_SCALE).abs() < 1e-4 && (o1 - PULSE_OPACITY).abs() < 1e-4);
        assert!((s2 - 1.0).abs() < 1e-4 && (o2 - 1.0).abs() < 1e-4);
    }
}
