//! `table`: a sticky header (muted, 2 px ink line under it) over an inner scroll area of rows.
//! The caller gives the columns (title, width) and a closure that draws row `i` in its rectangle.

use super::{
    record::{self, Element},
    row, text,
};
use crate::theme;
use egui::{Rect, ScrollArea, Ui, UiBuilder};

/// A table column: its header title and its width in points.
pub struct Column<'a> {
    /// Header text of the column.
    pub title: &'a str,
    /// Width of the column in points.
    pub width: f32,
}

/// Height of the sticky header in points.
pub const HEADER_HEIGHT: f32 = 44.0;

/// Draw the table in `rect`. `rows` rows of `row_h` px; `cell(ui, i, row_rect, column_x)` draws a
/// row; `column_x` holds the left edge of each column inside the row.
pub fn draw(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug + Copy,
    rect: Rect,
    columns: &[Column],
    rows: usize,
    row_h: f32,
    mut cell: impl FnMut(&mut Ui, usize, Rect, &[f32]),
) {
    let head = Rect::from_min_size(rect.min, egui::vec2(rect.width(), HEADER_HEIGHT));
    ui.painter().rect_filled(head, 0.0, theme::BG_MUTED);
    ui.painter().hline(
        head.x_range(),
        head.bottom() - theme::BORDER_BASE / 2.0,
        theme::ink_stroke(theme::BORDER_BASE),
    );
    let mut xs = Vec::new();
    let mut x = rect.min.x + 14.0;
    for c in columns {
        xs.push(x);
        text::left(
            ui,
            egui::pos2(x, head.min.y + 12.0),
            c.title,
            &theme::T_TH,
            theme::INK,
        );
        x += c.width;
    }
    let body = Rect::from_min_max(egui::pos2(rect.min.x, head.bottom()), rect.max);
    let mut child = ui.new_child(UiBuilder::new().max_rect(body));
    child.set_clip_rect(body.intersect(ui.clip_rect()));
    ScrollArea::vertical()
        .id_salt(("table", id))
        .max_height(body.height())
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            // rows are placed from where the scrolled content starts, so they move with the bar
            let origin = ui.cursor().min;
            for i in 0..rows {
                let r = Rect::from_min_size(
                    egui::pos2(origin.x, origin.y + i as f32 * row_h),
                    egui::vec2(rect.width(), row_h),
                );
                row::draw(ui, (id, i), r, i + 1 == rows, false);
                cell(ui, i, r, &xs);
            }
            ui.allocate_space(egui::vec2(rect.width(), rows as f32 * row_h));
        });
    if record::active() {
        record::push(Element::new("table", rect).border(theme::BORDER_BASE));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    #[test]
    fn header_is_drawn_once_and_rows_call_back() {
        let mut seen = Vec::new();
        let list = testing::record_ui(|ui| {
            let r = Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(400.0, 200.0));
            draw(
                ui,
                "t",
                r,
                &[
                    Column {
                        title: "Tên",
                        width: 200.0,
                    },
                    Column {
                        title: "Phiên",
                        width: 100.0,
                    },
                ],
                3,
                48.0,
                |_, i, _, xs| {
                    seen.push((i, xs.len()));
                },
            );
        });
        assert_eq!(
            record::texts(&list),
            vec!["Tên".to_string(), "Phiên".to_string()]
        );
        assert!(seen.contains(&(2, 2)));
        assert!(list.iter().any(|e| e.kind == "table"));
    }

    #[test]
    fn the_header_stays_while_the_body_scrolls() {
        let mut h = testing::harness_state(
            egui::vec2(500.0, 300.0),
            |ui, _: &mut ()| {
                crate::widgets::record::restart();
                let r = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(400.0, 200.0));
                draw(
                    ui,
                    "t",
                    r,
                    &[Column {
                        title: "Tên",
                        width: 200.0,
                    }],
                    20,
                    48.0,
                    |_, _, _, _| {},
                );
            },
            (),
        );
        record::begin();
        h.run();
        let rows_y = || {
            let l = record::take();
            record::begin();
            let head = l
                .iter()
                .find(|e| e.text.as_deref() == Some("Tên"))
                .unwrap()
                .y;
            let first_row = l.iter().find(|e| e.kind == "row").unwrap().y;
            (head, first_row)
        };
        let (head0, row0) = rows_y();
        h.event(egui::Event::PointerMoved(egui::pos2(100.0, 120.0)));
        h.run();
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -90.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Default::default(),
        });
        h.run();
        let (head1, row1) = rows_y();
        assert_eq!(head1, head0, "the header stays");
        assert!(
            row1 < row0 - 40.0,
            "the first row moved up with the scroll: {row0} -> {row1}"
        );
    }
}
