//! `glyph`: the symbols a board writes in front of a label (`●` `←` `⚠` `✦` `⟳` `⑂`). Chrome draws
//! them with whatever font on the machine has them; the app's own fonts would draw some of them
//! from egui's fallback fonts at other sizes and weights, and some not at all. They are drawn here as
//! shapes in the ink colour, so every machine shows the same symbol; the label is still recorded
//! as authored, with its symbol.

use super::record::{self, Element};
use super::text;
use crate::theme::TextStyle;
use egui::{Color32, Pos2, Rect, Shape, Stroke, Ui};

/// The symbols drawn as shapes in the ink colour, instead of by the font.
pub const SYMBOLS: [char; 6] = ['●', '←', '⚠', '✦', '⟳', '⑂'];

/// `"● Lỗi"` -> `('●', "Lỗi")`
pub fn split(label: &str) -> Option<(char, &str)> {
    let mut it = label.chars();
    let c = it.next()?;
    SYMBOLS.contains(&c).then(|| (c, it.as_str().trim_start()))
}

/// The room a symbol takes in front of its label: the symbol and a space.
pub fn advance(ui: &Ui, style: &TextStyle) -> f32 {
    style.size * 0.9 + text::width(ui, " ", style)
}

/// Width of a label with its symbol.
pub fn width(ui: &Ui, label: &str, style: &TextStyle) -> f32 {
    match split(label) {
        Some((_, rest)) => advance(ui, style) + text::width(ui, rest, style),
        None => text::width(ui, label, style),
    }
}

/// Draw the symbol `c` inside the square of side `size` centred on `c0`.
pub fn symbol(ui: &Ui, c: char, c0: Pos2, size: f32, color: Color32) {
    let p = ui.painter();
    let s = size * 0.5;
    let st = Stroke::new((size / 9.0).max(1.2), color);
    let pt = |x: f32, y: f32| egui::pos2(c0.x + x * s, c0.y + y * s);
    match c {
        '●' => {
            p.circle_filled(c0, s * 0.9, color);
        }
        '←' => {
            p.line_segment([pt(0.9, 0.0), pt(-0.9, 0.0)], st);
            p.line_segment([pt(-0.9, 0.0), pt(-0.3, -0.55)], st);
            p.line_segment([pt(-0.9, 0.0), pt(-0.3, 0.55)], st);
        }
        '⚠' => {
            p.add(Shape::closed_line(
                vec![pt(0.0, -0.85), pt(0.95, 0.8), pt(-0.95, 0.8)],
                st,
            ));
            p.line_segment([pt(0.0, -0.3), pt(0.0, 0.3)], st);
            p.circle_filled(pt(0.0, 0.58), st.width * 0.6, color);
        }
        '✦' => {
            // two crossed narrow diamonds make the four-point star
            p.add(Shape::convex_polygon(
                vec![pt(0.0, -1.0), pt(0.28, 0.0), pt(0.0, 1.0), pt(-0.28, 0.0)],
                color,
                Stroke::NONE,
            ));
            p.add(Shape::convex_polygon(
                vec![pt(-1.0, 0.0), pt(0.0, -0.28), pt(1.0, 0.0), pt(0.0, 0.28)],
                color,
                Stroke::NONE,
            ));
        }
        '⟳' => {
            let n = 14;
            let pts: Vec<Pos2> = (0..=n)
                .map(|i| {
                    let a = (-40.0 + 280.0 * i as f32 / n as f32).to_radians();
                    pt(0.8 * a.cos(), 0.8 * a.sin())
                })
                .collect();
            let end = *pts.last().unwrap();
            p.add(Shape::line(pts, st));
            p.line_segment([end, pt(0.3, -0.05)], st);
            p.line_segment([end, pt(0.9, 0.3)], st);
        }
        _ => {
            // ⑂: a stem that forks
            p.line_segment([pt(-0.3, 0.9), pt(-0.3, -0.5)], st);
            p.line_segment([pt(-0.3, 0.2), pt(0.5, -0.5)], st);
            p.circle_filled(pt(-0.3, -0.7), st.width * 0.9, color);
            p.circle_filled(pt(0.5, -0.7), st.width * 0.9, color);
        }
    }
}

/// Draw `label` with its top left at `pos` and record it once, as authored. Returns its box.
pub fn label(ui: &Ui, pos: Pos2, label: &str, style: &TextStyle, color: Color32) -> Rect {
    let Some((c, rest)) = split(label) else {
        return text::left(ui, pos, label, style, color);
    };
    let adv = advance(ui, style);
    symbol(
        ui,
        c,
        egui::pos2(pos.x + style.size * 0.45, pos.y + style.line / 2.0),
        style.size * 0.8,
        color,
    );
    let was = record::active();
    let saved = record::take();
    let r = text::left(ui, egui::pos2(pos.x + adv, pos.y), rest, style, color);
    if was {
        record::begin();
        for e in saved {
            record::push(e);
        }
    }
    let all = Rect::from_min_max(pos, egui::pos2(r.max.x, pos.y + style.line));
    if record::active() {
        record::push(Element::new("text", all).text(label).font(
            style.face.css_family(),
            style.size,
            style.face.weight(),
        ));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{testing, theme};

    #[test]
    fn splits_a_leading_symbol_only() {
        assert_eq!(split("● Lỗi"), Some(('●', "Lỗi")));
        assert_eq!(split("⚠ Hook failed"), Some(('⚠', "Hook failed")));
        assert_eq!(split("Lỗi"), None);
        assert_eq!(split("a ● b"), None);
    }

    #[test]
    fn a_label_is_recorded_once_as_authored_with_its_symbol() {
        let list = testing::record_ui(|ui| {
            label(
                ui,
                egui::pos2(10.0, 10.0),
                "● Đang chạy",
                &theme::T_SEG,
                theme::INK,
            );
        });
        assert_eq!(record::texts(&list), vec!["● Đang chạy".to_string()]);
    }

    #[test]
    fn every_symbol_draws_ink() {
        for c in SYMBOLS {
            let img = render!(egui::vec2(60.0, 60.0), |ui| {
                symbol(ui, c, egui::pos2(30.0, 30.0), 24.0, theme::INK);
            });
            let inked = img.pixels().filter(|p| p.0[0] < 120).count();
            assert!(inked > 8, "{c} drew {inked} dark pixels");
        }
    }
}
