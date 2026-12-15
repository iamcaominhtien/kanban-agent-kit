//! The per-frame list of what the widgets drew. Every widget records an `Element` (kind, rect,
//! text, fill, border width, radius, shadow offset, font) when a test or `--shot` asks for it:
//! `begin()` starts a recording on this thread, `take()` returns it. `--dump-text` prints the
//! strings of the `text` elements, `--shot` writes the whole list to `NAME.elements.json` and the
//! rectangles of the `card` elements to `NAME.layout.json`, and `design_test` compares the list
//! with the board's `rects.json`.

use egui::{Color32, Rect};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Element {
    /// card, pill, meter, ring, button, row, header, table, chip, tab, switch, dialog, tooltip,
    /// text, icon, shape, box
    pub kind: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// As authored (not upper-cased by the style).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Fill as [r, g, b]; none for a transparent box.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<[u8; 3]>,
    pub border: f32,
    /// Corner radius in px; 9999 for a pill, a circle is the half of its size.
    pub radius: f32,
    /// Offset of the hard shadow at rest, 0 for none.
    pub shadow: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    pub size: f32,
    pub weight: u16,
    /// Icon, sticker or shape name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl Element {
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
    pub fn fill(mut self, c: Color32) -> Self {
        self.fill = Some([c.r(), c.g(), c.b()]);
        self
    }
    pub fn border(mut self, w: f32) -> Self {
        self.border = w;
        self
    }
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = r;
        self
    }
    pub fn shadow(mut self, s: f32) -> Self {
        self.shadow = s;
        self
    }
    pub fn text(mut self, t: &str) -> Self {
        self.text = Some(t.to_string());
        self
    }
    pub fn named(mut self, n: &str) -> Self {
        self.name = Some(n.to_string());
        self
    }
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

pub fn active() -> bool {
    LIST.with(|l| l.borrow().is_some())
}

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

pub fn texts(list: &[Element]) -> Vec<String> {
    list.iter()
        .filter(|e| e.kind == "text")
        .filter_map(|e| e.text.clone())
        .collect()
}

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
