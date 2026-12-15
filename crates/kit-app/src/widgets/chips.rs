//! `chips` (`.chip`, 28 px, selected = butter) and `tabs` (`.seg`, the segmented pill buttons of
//! Sessions and Loaded: 2 px border, radius 12, shadow 2, selected cell butter).

use super::{
    paint_box,
    record::{self, Element},
    text,
};
use crate::theme;
use egui::{Id, Pos2, Rect, Sense, Ui};

/// Height of a chip in points.
pub const CHIP_HEIGHT: f32 = 28.0;
/// Space in points between two neighbouring chips.
pub const GAP: f32 = 8.0;

/// A row of chips from `pos`; each chip toggles. Returns the index clicked, if any.
pub fn chips(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug + Copy,
    pos: Pos2,
    labels: &[&str],
    on: &mut [bool],
) -> Option<usize> {
    let mut x = pos.x;
    let mut clicked = None;
    for (i, l) in labels.iter().enumerate() {
        let w = 2.0 * theme::SPACE_3 + text::width(ui, l, &theme::T_CHIP);
        let r = Rect::from_min_size(egui::pos2(x, pos.y), egui::vec2(w, CHIP_HEIGHT));
        let resp = ui.interact(r, Id::unique(("chip", id, i)), Sense::click());
        if resp.clicked() {
            on[i] = !on[i];
            clicked = Some(i);
        }
        let fill = if on[i] {
            theme::BUTTER
        } else {
            theme::BG_MUTED
        };
        paint_box(ui, r, fill, theme::BORDER_THIN, theme::RADIUS_SM, 0.0);
        text::centered(ui, r, l, &theme::T_CHIP, theme::INK);
        if record::active() {
            record::push(
                Element::new("chip", r)
                    .text(l)
                    .fill(fill)
                    .border(theme::BORDER_THIN)
                    .radius(theme::RADIUS_SM)
                    .font(
                        theme::T_CHIP.face.css_family(),
                        theme::T_CHIP.size,
                        theme::T_CHIP.face.weight(),
                    ),
            );
        }
        x += w + GAP;
    }
    clicked
}

/// A segmented control from `pos`; `selected` is the chosen cell. Returns the cell clicked.
pub fn tabs(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug + Copy,
    pos: Pos2,
    labels: &[&str],
    selected: &mut usize,
) -> Option<usize> {
    let widths: Vec<f32> = labels
        .iter()
        .map(|l| 28.0 + text::width(ui, l, &theme::T_SEG))
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + theme::BORDER_BASE * (labels.len() as f32 + 1.0);
    let outer = Rect::from_min_size(
        pos,
        egui::vec2(total, 18.0 + 14.0 + 2.0 * theme::BORDER_BASE),
    );
    paint_box(
        ui,
        outer,
        theme::BG_SURFACE,
        0.0,
        theme::RADIUS_MD,
        theme::SHADOW_SM,
    );
    let mut x = outer.min.x + theme::BORDER_BASE;
    let mut clicked = None;
    for (i, l) in labels.iter().enumerate() {
        let r = Rect::from_min_size(
            egui::pos2(x, outer.min.y + theme::BORDER_BASE),
            egui::vec2(widths[i], outer.height() - 2.0 * theme::BORDER_BASE),
        );
        let resp = ui.interact(r, Id::unique(("tab", id, i)), Sense::click());
        if resp.clicked() {
            *selected = i;
            clicked = Some(i);
        }
        // the outer cells follow the control's rounded corners (it clips its cells: overflow hidden)
        let inner = theme::RADIUS_MD as u8 - theme::BORDER_BASE as u8;
        let corner = egui::CornerRadius {
            nw: if i == 0 { inner } else { 0 },
            sw: if i == 0 { inner } else { 0 },
            ne: if i + 1 == labels.len() { inner } else { 0 },
            se: if i + 1 == labels.len() { inner } else { 0 },
        };
        if i == *selected {
            ui.painter().rect_filled(r, corner, theme::BUTTER);
        } else if resp.hovered() {
            ui.painter().rect_filled(r, corner, theme::BUTTER_SOFT);
        }
        text::centered(ui, r, l, &theme::T_SEG, theme::INK);
        x += widths[i] + theme::BORDER_BASE;
        if i + 1 < labels.len() {
            ui.painter().vline(
                x - theme::BORDER_BASE / 2.0,
                r.y_range(),
                theme::ink_stroke(theme::BORDER_BASE),
            );
        }
    }
    ui.painter().rect_stroke(
        outer,
        theme::RADIUS_MD as u8,
        theme::ink_stroke(theme::BORDER_BASE),
        egui::epaint::StrokeKind::Inside,
    );
    if record::active() {
        record::push(
            Element::new("tab", outer)
                .border(theme::BORDER_BASE)
                .radius(theme::RADIUS_MD)
                .shadow(theme::SHADOW_SM)
                .named(&labels.join("|")),
        );
    }
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    #[test]
    fn selected_chip_is_butter_and_a_click_toggles_it() {
        let on = [false, true];
        let list = testing::record_ui(|ui| {
            chips(
                ui,
                "c",
                egui::pos2(10.0, 10.0),
                &["Tất cả", "Plugin"],
                &mut on.clone(),
            );
        });
        let chips: Vec<_> = list.iter().filter(|e| e.kind == "chip").collect();
        assert_eq!(chips.len(), 2);
        assert_eq!(chips[0].fill, Some([243, 236, 224]));
        assert_eq!(chips[1].fill, Some([255, 216, 107]));
        assert_eq!(chips[0].h, 28.0);
    }

    #[test]
    fn tabs_record_the_cells() {
        let mut sel = 1usize;
        let list = testing::record_ui(|ui| {
            tabs(
                ui,
                "t",
                egui::pos2(10.0, 10.0),
                &["Tuần", "Tháng", "Năm"],
                &mut sel,
            );
        });
        assert_eq!(
            record::texts(&list),
            vec!["Tuần".to_string(), "Tháng".to_string(), "Năm".to_string()]
        );
        assert!(list.iter().any(|e| e.kind == "tab" && e.shadow == 2.0));
    }
}
