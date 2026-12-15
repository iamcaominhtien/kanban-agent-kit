//! `text`: draws a string in one of the type styles and records it as authored.
//! The page title is drawn in capitals through its style (`T_PAGE_TITLE`), yet `--dump-text` and
//! the strings test see the authored string ("Tổng quan"), compared with Unicode lower-casing.

use super::record::{self, Element};
use crate::theme::{self, TextStyle};
use egui::{text::LayoutJob, Align2, Color32, Pos2, Rect, TextFormat, Ui};

/// The layout job for `s` in `style` and `color`, upper-cased when the style asks.
fn job(s: &str, style: &TextStyle, color: Color32) -> LayoutJob {
    let shown = if style.upper {
        s.to_uppercase()
    } else {
        s.to_string()
    };
    LayoutJob::simple_singleline(shown, style.font_id(), color).tap(|j| {
        for sec in &mut j.sections {
            sec.format = TextFormat {
                font_id: style.font_id(),
                color,
                extra_letter_spacing: style.spacing_em * style.size,
                ..Default::default()
            };
        }
    })
}

/// Lets a value be configured in place inside a method chain.
trait Tap: Sized {
    /// Calls `f` on the value and returns it, so a chain can continue.
    fn tap(mut self, f: impl FnOnce(&mut Self)) -> Self {
        f(&mut self);
        self
    }
}
impl Tap for LayoutJob {}

/// Width in px of `s` in `style` (what the board's span measures).
pub fn width(ui: &Ui, s: &str, style: &TextStyle) -> f32 {
    ui.painter().layout_job(job(s, style, theme::INK)).size().x
}

/// Draw `s` with its anchor point at `pos` (`Align2::LEFT_TOP` puts the top left of the line box
/// there; `CENTER_CENTER` centres the text on it). Returns the CSS box of the text: the width of
/// the string and the line height of the style.
pub fn draw(ui: &Ui, pos: Pos2, align: Align2, s: &str, style: &TextStyle, color: Color32) -> Rect {
    let rect = paint(ui, pos, align, s, style, color);
    if record::active() {
        record::push(Element::new("text", rect).text(s).font(
            style.face.css_family(),
            style.size,
            style.face.weight(),
        ));
    }
    rect
}

/// The same drawing without the record: for a piece of a string the board holds as one element
/// (a paragraph with a code span in it), whose caller records the whole.
pub fn paint(
    ui: &Ui,
    pos: Pos2,
    align: Align2,
    s: &str,
    style: &TextStyle,
    color: Color32,
) -> Rect {
    let galley = ui.painter().layout_job(job(s, style, color));
    let size = egui::vec2(galley.size().x, style.line);
    let rect = align.anchor_size(pos, size);
    // the font's own line is not the CSS line: centre the glyph line inside the line box
    let top = egui::pos2(
        rect.min.x,
        rect.min.y + (style.line - galley.size().y) / 2.0,
    );
    ui.painter().galley(top, galley, color);
    rect
}

/// Draws `s` with its top left corner at `pos`; returns its box.
pub fn left(ui: &Ui, pos: Pos2, s: &str, style: &TextStyle, color: Color32) -> Rect {
    draw(ui, pos, Align2::LEFT_TOP, s, style, color)
}

/// Text centred horizontally and vertically in `rect`.
pub fn centered(ui: &Ui, rect: Rect, s: &str, style: &TextStyle, color: Color32) -> Rect {
    draw(ui, rect.center(), Align2::CENTER_CENTER, s, style, color)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    #[test]
    fn records_the_authored_string_but_draws_capitals() {
        let list = testing::record_ui(|ui| {
            left(
                ui,
                egui::pos2(10.0, 10.0),
                "Tổng quan",
                &theme::T_PAGE_TITLE,
                theme::INK,
            );
        });
        assert_eq!(record::texts(&list), vec!["Tổng quan".to_string()]);
        let e = &list[0];
        assert_eq!(
            (e.size, e.weight, e.font.as_deref()),
            (34.0, 700, Some("Space Grotesk"))
        );
        assert_eq!(e.h, 38.0);
    }

    #[test]
    fn upper_style_widens_the_text() {
        testing::with_ui(|ui| {
            let lower = width(ui, "tổng quan", &theme::T_BODY);
            assert!(lower > 10.0);
            let a = width(ui, "ab", &theme::T_PAGE_TITLE);
            let up = width(ui, "AB", &theme::T_PAGE_TITLE);
            assert!(
                (a - up).abs() < 0.01,
                "the style upper-cases the string before measuring it"
            );
        });
    }
}
