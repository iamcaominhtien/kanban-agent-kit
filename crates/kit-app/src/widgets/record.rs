//! The per-frame list of what the widgets drew. Every widget records an `Element` (kind, rect,
//! text, fill, border width, radius, shadow offset, font) when a test or `--shot` asks for it:
//! `begin()` starts a recording on this thread, `take()` returns it. `--dump-text` prints the
//! strings of the `text` elements, `--shot` writes the whole list to `NAME.elements.json` and the
//! rectangles of the `card` elements to `NAME.layout.json`, and `design_test` compares the list
//! with the board's `rects.json`.

use egui::{Color32, Rect};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;

/// One drawn widget or shape as recorded for tests and `--shot`: kind, rectangle, style.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Element {
    /// card, pill, meter, ring, button, row, header, table, chip, tab, switch, dialog, tooltip,
    /// text, icon, shape, box
    pub kind: String,
    /// Left edge of the rectangle, in points.
    pub x: f32,
    /// Top edge of the rectangle, in points.
    pub y: f32,
    /// Width of the rectangle, in points.
    pub w: f32,
    /// Height of the rectangle, in points.
    pub h: f32,
    /// As authored (not upper-cased by the style).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Fill as [r, g, b]; none for a transparent box.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<[u8; 3]>,
    /// Border width in points, 0 for none.
    pub border: f32,
    /// Corner radius in px; 9999 for a pill, a circle is the half of its size.
    pub radius: f32,
    /// Offset of the hard shadow at rest, 0 for none.
    pub shadow: f32,
    /// CSS font family of the text; set by `font()` with the size and weight.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    /// Font size in points; set by `font()` with the family and weight.
    pub size: f32,
    /// Font weight; set by `font()` with the family and size.
    pub weight: u16,
    /// Icon, sticker or shape name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl Element {
    /// An element of `kind` placed at `rect`, with no other fields set.
    pub fn new(kind: &str, rect: Rect) -> Self {
        Self {
            kind: kind.into(),
            x: rect.min.x,
            y: rect.min.y,
            w: rect.width(),
            h: rect.height(),
            ..Default::default()
        }
    }
    /// Sets the fill colour, stored as RGB bytes.
    pub fn fill(mut self, c: Color32) -> Self {
        self.fill = Some([c.r(), c.g(), c.b()]);
        self
    }
    /// Sets the border width in points.
    pub fn border(mut self, w: f32) -> Self {
        self.border = w;
        self
    }
    /// Sets the corner radius in points.
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = r;
        self
    }
    /// Sets the hard shadow offset at rest, in points.
    pub fn shadow(mut self, s: f32) -> Self {
        self.shadow = s;
        self
    }
    /// Sets the text the element shows, as authored.
    pub fn text(mut self, t: &str) -> Self {
        self.text = Some(t.to_string());
        self
    }
    /// Sets the name of an icon, sticker or shape.
    pub fn named(mut self, n: &str) -> Self {
        self.name = Some(n.to_string());
        self
    }
    /// Sets the font family, size in points and weight.
    pub fn font(mut self, family: &str, size: f32, weight: u16) -> Self {
        self.font = Some(family.to_string());
        self.size = size;
        self.weight = weight;
        self
    }
}

thread_local! {
    static LIST: RefCell<Option<Vec<Element>>> = const { RefCell::new(None) };
}

/// Start recording on this thread (drops an earlier, untaken list).
pub fn begin() {
    LIST.with(|l| *l.borrow_mut() = Some(Vec::new()));
}

/// Stop recording and return what was drawn since `begin()`.
pub fn take() -> Vec<Element> {
    LIST.with(|l| l.borrow_mut().take()).unwrap_or_default()
}

/// Whether a recording is running on this thread.
pub fn active() -> bool {
    LIST.with(|l| l.borrow().is_some())
}

/// Adds an element to the running recording; does nothing when none runs.
pub fn push(e: Element) {
    LIST.with(|l| {
        if let Some(v) = l.borrow_mut().as_mut() {
            v.push(e);
        }
    });
}

/// Forget what a frame recorded and start the next one (several frames are drawn per step).
pub fn restart() {
    if active() {
        begin();
    }
}

/// The strings of the `text` elements in `list`, in order.
pub fn texts(list: &[Element]) -> Vec<String> {
    list.iter()
        .filter(|e| e.kind == "text")
        .filter_map(|e| e.text.clone())
        .collect()
}

/// Every string in `list` once, in order: the `text` elements and the texts of boxes (pills, tabs).
pub fn all_texts(list: &[Element]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut seen: Vec<(i32, i32, String)> = Vec::new();
    for e in list {
        let Some(t) = e
            .text
            .clone()
            .filter(|_| e.kind == "text" || e.font.is_some())
        else {
            continue;
        };
        let key = (e.x.round() as i32, e.y.round() as i32, t.clone());
        if !seen.contains(&key) {
            seen.push(key);
            out.push(t);
        }
    }
    out
}

/// The `card` elements in `list`, in order.
pub fn cards(list: &[Element]) -> Vec<&Element> {
    list.iter().filter(|e| e.kind == "card").collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_only_when_asked() {
        push(Element::new(
            "card",
            Rect::from_min_size(egui::pos2(1.0, 2.0), egui::vec2(3.0, 4.0)),
        ));
        assert!(take().is_empty());
        begin();
        push(
            Element::new(
                "card",
                Rect::from_min_size(egui::pos2(1.0, 2.0), egui::vec2(3.0, 4.0)),
            )
            .text("a"),
        );
        let l = take();
        assert_eq!(l.len(), 1);
        assert_eq!((l[0].x, l[0].y, l[0].w, l[0].h), (1.0, 2.0, 3.0, 4.0));
        assert!(!active());
    }
}
