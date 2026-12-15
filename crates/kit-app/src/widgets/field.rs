//! `field` (`.input` / `span.input`): 40 px high, 2 px ink border, radius 8, hard shadow 2, surface
//! fill, text 14/20 at 12 px inside the border. At rest it is drawn like the board; a click turns it
//! into a text box (the same box, a `TextEdit` inside) and Enter or leaving it hands back what was
//! typed. Escape drops the edit.

use super::{
    motion, paint_box,
    record::{self, Element},
    text,
};
use crate::theme;
use egui::{Align2, Id, Pos2, Rect, Response, Sense, TextEdit, Ui};

/// Height of a field.
pub const HEIGHT: f32 = 40.0;
/// Space between the border and the text.
const PAD: f32 = 14.0;

/// Where the text being typed is kept.
fn buf_id(id: Id) -> Id {
    id.with("buffer")
}

/// The box alone (no edit): used for a value that is shown and not typed, like the index path.
pub fn paint(ui: &Ui, rect: Rect) {
    paint_box(
        ui,
        rect,
        theme::BG_SURFACE,
        theme::BORDER_BASE,
        theme::RADIUS_SM,
        theme::SHADOW_SM,
    );
    if record::active() {
        record::push(
            Element::new("input", rect)
                .fill(theme::BG_SURFACE)
                .border(theme::BORDER_BASE)
                .radius(theme::RADIUS_SM)
                .shadow(theme::SHADOW_SM),
        );
    }
}

/// Draw the field in `rect`: `shown` at rest, `suffix` (a unit) at the right edge. `start` is the
/// text the edit begins with. Returns `Some(typed)` when the edit ended with Enter or by leaving
/// the box.
pub fn draw(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    rect: Rect,
    shown: &str,
    suffix: Option<&str>,
    start: &str,
) -> Option<String> {
    let id = Id::unique(("field", id));
    let resp: Response = ui.interact(rect, id, Sense::click());
    paint(ui, rect);
    let mut done = None;
    let mut buf: Option<String> = ui.ctx().data(|d| d.get_temp(buf_id(id)));
    // an edit whose box was not drawn for a while (the owner went to another screen) is dropped:
    // the box shows the stored value again, not a half-typed one that looks saved
    let pass = ui.ctx().cumulative_pass_nr();
    let seen: Option<u64> = ui.ctx().data(|d| d.get_temp(id.with("seen")));
    if buf.is_some() && seen.is_some_and(|p| pass > p + 2) {
        ui.ctx().data_mut(|d| d.remove_temp::<String>(buf_id(id)));
        buf = None;
    }
    ui.ctx().data_mut(|d| d.insert_temp(id.with("seen"), pass));
    let mut fresh = false;
    if buf.is_none() && resp.clicked() {
        buf = Some(start.to_string());
        fresh = true;
    }
    match buf {
        Some(mut b) => {
            let inner = Rect::from_min_max(
                Pos2::new(rect.min.x + PAD, rect.min.y + 2.0),
                Pos2::new(rect.max.x - PAD, rect.max.y - 2.0),
            );
            let te = TextEdit::singleline(&mut b)
                .id(id.with("edit"))
                .frame(egui::Frame::NONE)
                .font(theme::T_INPUT.font_id())
                .text_color(theme::INK)
                .margin(egui::Margin::ZERO)
                .align(egui::Align2::LEFT_CENTER);
            let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
            let r = ui.put(inner, te);
            if fresh {
                r.request_focus();
                ui.ctx()
                    .data_mut(|d| d.insert_temp(id.with("select"), true));
            }
            // typing replaces the old value: everything is selected once the box has the focus
            if r.has_focus()
                && ui.ctx().data(|d| d.get_temp::<bool>(id.with("select"))) == Some(true)
            {
                ui.ctx()
                    .data_mut(|d| d.remove_temp::<bool>(id.with("select")));
                let eid = id.with("edit");
                let mut state = TextEdit::load_state(ui.ctx(), eid).unwrap_or_default();
                state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::two(
                        egui::text::CCursor::new(0),
                        egui::text::CCursor::new(b.chars().count()),
                    )));
                state.store(ui.ctx(), eid);
            }
            if esc {
                ui.ctx().data_mut(|d| d.remove_temp::<String>(buf_id(id)));
                r.surrender_focus();
            } else if r.lost_focus() {
                ui.ctx().data_mut(|d| d.remove_temp::<String>(buf_id(id)));
                done = Some(b);
            } else {
                ui.ctx().data_mut(|d| d.insert_temp(buf_id(id), b));
            }
            // the board's `:focus-visible` outline while typing
            let ring = rect.expand(theme::SPACE_1 - 1.0 + 3.0 / 2.0);
            if r.has_focus() {
                ui.painter().rect_stroke(
                    ring,
                    (theme::RADIUS_SM + 3.0) as u8,
                    egui::Stroke::new(3.0, theme::FOCUS_RING),
                    egui::epaint::StrokeKind::Middle,
                );
            }
            // keep the recorded text of the box
            record_text(rect, shown);
        }
        None => {
            motion::focus_ring(ui, &resp, rect, theme::RADIUS_SM);
            text::left(
                ui,
                Pos2::new(
                    rect.min.x + PAD,
                    rect.center().y - theme::T_INPUT.line / 2.0,
                ),
                shown,
                &theme::T_INPUT,
                theme::INK,
            );
        }
    }
    if let Some(s) = suffix {
        text::draw(
            ui,
            Pos2::new(rect.max.x - PAD, rect.center().y),
            Align2::RIGHT_CENTER,
            s,
            &theme::T_BODY_SM,
            theme::INK_SECONDARY,
        );
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
    }
    done
}

/// Record the text of the box for the tests and `--dump-text`.
fn record_text(rect: Rect, shown: &str) {
    if record::active() {
        let r = Rect::from_min_size(
            Pos2::new(
                rect.min.x + PAD,
                rect.center().y - theme::T_INPUT.line / 2.0,
            ),
            egui::vec2(rect.width() - 2.0 * PAD, theme::T_INPUT.line),
        );
        record::push(Element::new("text", r).text(shown).font(
            theme::T_INPUT.face.css_family(),
            theme::T_INPUT.size,
            theme::T_INPUT.face.weight(),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    #[test]
    fn is_40_high_with_a_2_px_border_radius_8_and_a_shadow_of_2() {
        let list = testing::record_ui(|ui| {
            let r = Rect::from_min_size(Pos2::new(10.0, 10.0), egui::vec2(190.0, 40.0));
            draw(ui, "f", r, "25,000", Some("tokens"), "25000");
        });
        let b = list.iter().find(|e| e.kind == "input").unwrap();
        assert_eq!((b.h, b.border, b.radius, b.shadow), (40.0, 2.0, 8.0, 2.0));
        assert_eq!(record::texts(&list), vec!["25,000", "tokens"]);
    }
}
