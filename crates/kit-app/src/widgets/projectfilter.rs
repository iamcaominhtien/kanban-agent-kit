//! The project filter of a screen header (`details.pf` of the boards): a 36 px button "Dự án: X ▾"
//! and, when open, a menu with "Tất cả dự án" and one item per project. The menu is drawn on the
//! foreground layer, so it covers the cards below it; a click on an item, a click outside the
//! menu or Esc closes it. The choice is returned, never stored here: the screen sets
//! `filters.project`.

use super::{
    glyph, motion, paint_box,
    record::{self, Element},
    text,
};
use crate::theme::{self, Face, TextStyle};
use egui::{Align2, Id, Order, Pos2, Rect, Sense, Stroke, Ui, Vec2};

/// Height of the closed control in points, as the group-by switch.
pub const HEIGHT: f32 = 36.0;
/// Space between the control and the group-by switch next to it, in points.
pub const GAP: f32 = 12.0;
/// Width of the menu in points.
const MENU_W: f32 = 300.0;
/// Height of one menu item in points: 8 + 18 + 8.
const ITEM_H: f32 = 34.0;
/// Padding inside the menu, in points.
const MENU_PAD: f32 = 8.0;
/// What the control says when no project is chosen.
pub const ALL: &str = "Tất cả";
/// The first item of the menu: no project is chosen.
pub const ALL_ITEM: &str = "Tất cả dự án";

/// A text style of the control: face, size and line height with no letter spacing.
const fn style(face: Face, size: f32, line: f32) -> TextStyle {
    TextStyle {
        face,
        size,
        line,
        spacing_em: 0.0,
        upper: false,
    }
}

/// 13 px semi-bold: the label of the control and of the chosen item.
const T_LABEL: TextStyle = style(Face::Sans600, 13.0, 18.0);
/// 13 px medium: an item of the menu.
const T_ITEM: TextStyle = style(Face::Sans500, 13.0, 18.0);
/// 13 px mono: the name of a project in the menu.
const T_NAME: TextStyle = style(Face::Mono500, 13.0, 18.0);
/// 12 px mono: the tokens of a project, at the right of its item.
const T_TOKENS: TextStyle = style(Face::Mono500, 12.0, 16.0);
/// 12 px body: the note at the foot of the menu.
const T_NOTE: TextStyle = style(Face::Sans400, 12.0, 16.0);

/// The words of the closed control for the project chosen (None: all).
pub fn label(current: Option<&str>) -> String {
    format!("Dự án: {}", current.unwrap_or(ALL))
}

/// Width of the closed control: border, padding, label, gap and the 12 px chevron.
pub fn width(ui: &Ui, current: Option<&str>) -> f32 {
    2.0 * theme::BORDER_BASE + 28.0 + glyph::width(ui, &label(current), &T_LABEL) + 8.0 + 12.0
}

/// Whether the menu of the control `id` is open.
fn open_id(id: &str) -> Id {
    Id::unique(("projectfilter-open", id))
}

/// Tokens as the screens print them: 24.6M, 3.18M, 812k.
fn short_tokens(n: u64) -> String {
    match n {
        0..=999 => n.to_string(),
        1_000..=999_999 => format!("{:.0}k", n as f64 / 1e3),
        1_000_000..=99_999_999 => format!("{:.1}M", n as f64 / 1e6),
        100_000_000..=999_999_999 => format!("{:.0}M", n as f64 / 1e6),
        _ => format!("{:.1}B", n as f64 / 1e9),
    }
}

/// Draws the control with its right edge at `right` and its top at `y`; `items` are the projects
/// (name, tokens) of the menu, `tokens` says whether the menu shows the tokens, and `note` is the
/// line at the foot of the menu. Returns the choice made this frame: `Some(None)` is "all",
/// `Some(Some(name))` a project.
#[allow(clippy::too_many_arguments)] // one call per screen: the position, the choice and the words
pub fn show(
    ui: &mut Ui,
    id: &str,
    right: f32,
    y: f32,
    current: Option<&str>,
    items: &[(String, u64)],
    tokens: bool,
    note: &str,
) -> Option<Option<String>> {
    let text_label = label(current);
    let w = width(ui, current);
    let rect = Rect::from_min_size(Pos2::new(right - w, y), Vec2::new(w, HEIGHT));
    let resp = ui.interact(rect, Id::unique(("projectfilter", id)), Sense::click());
    let open_key = open_id(id);
    let mut open = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(open_key))
        .unwrap_or(false);
    if resp.clicked() {
        open = !open;
    }
    motion::focus_ring(ui, &resp, rect, theme::RADIUS_MD);
    let fill = if open {
        theme::BUTTER
    } else if current.is_some() {
        theme::LAVENDER_SOFT
    } else if resp.hovered() {
        theme::BUTTER_SOFT
    } else {
        theme::BG_SURFACE
    };
    paint_box(
        ui,
        rect,
        fill,
        theme::BORDER_BASE,
        theme::RADIUS_MD,
        theme::SHADOW_SM,
    );
    glyph::label(
        ui,
        Pos2::new(
            rect.min.x + theme::BORDER_BASE + 14.0,
            rect.center().y - T_LABEL.line / 2.0,
        ),
        &text_label,
        &T_LABEL,
        theme::INK,
    );
    // the chevron: 12 px box, a 2 px round-capped line
    let c = Pos2::new(
        rect.max.x - theme::BORDER_BASE - 14.0 - 12.0,
        rect.center().y - 6.0,
    );
    ui.painter().add(egui::Shape::line(
        vec![
            c + Vec2::new(2.0, 4.0),
            c + Vec2::new(6.0, 8.0),
            c + Vec2::new(10.0, 4.0),
        ],
        Stroke::new(2.0, theme::INK),
    ));
    if record::active() {
        record::push(
            Element::new("button", rect)
                .text(&text_label)
                .fill(fill)
                .border(theme::BORDER_BASE)
                .radius(theme::RADIUS_MD)
                .shadow(theme::SHADOW_SM)
                .font(
                    T_LABEL.face.css_family(),
                    T_LABEL.size,
                    T_LABEL.face.weight(),
                )
                .named("project-filter"),
        );
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let mut chosen = None;
    if open {
        let (picked, outside) = menu(ui, id, rect, current, items, tokens, note);
        chosen = picked;
        let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if chosen.is_some() || outside || esc {
            open = false;
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(open_key, open));
    chosen
}

/// Draws the open menu under the control `anchor`. Returns the item clicked, if any, and whether
/// the pointer was pressed outside the menu and the control (the menu then closes).
fn menu(
    ui: &mut Ui,
    id: &str,
    anchor: Rect,
    current: Option<&str>,
    items: &[(String, u64)],
    tokens: bool,
    note: &str,
) -> (Option<Option<String>>, bool) {
    let rows = items.len() + 1;
    let inner_w = MENU_W - 2.0 * (MENU_PAD + theme::BORDER_THICK);
    let note_h = {
        let lines = crate::screens::sessions::wrapped_lines(ui, inner_w - 20.0, note, &T_NOTE);
        8.0 + lines as f32 * T_NOTE.line + 4.0
    };
    let h = 2.0 * (MENU_PAD + theme::BORDER_THICK) + rows as f32 * ITEM_H + 6.0 + note_h;
    let rect = Rect::from_min_size(
        Pos2::new(anchor.max.x - MENU_W, anchor.min.y + 46.0),
        Vec2::new(MENU_W, h),
    );
    let mut chosen = None;
    egui::Area::new(Id::unique(("projectfilter-menu", id)))
        .order(Order::Foreground)
        .fixed_pos(rect.min)
        .show(ui.ctx(), |ui| {
            ui.set_clip_rect(rect.expand(theme::SHADOW_LG + 1.0));
            paint_box(
                ui,
                rect,
                theme::BG_SURFACE,
                theme::BORDER_THICK,
                theme::RADIUS_LG,
                theme::SHADOW_LG,
            );
            let mut y = rect.min.y + theme::BORDER_THICK + MENU_PAD;
            let x0 = rect.min.x + theme::BORDER_THICK + MENU_PAD;
            let all =
                std::iter::once((ALL_ITEM.to_string(), None, items.iter().map(|i| i.1).sum()))
                    .chain(items.iter().map(|(n, t)| (n.clone(), Some(n.clone()), *t)));
            for (i, (name, value, tk)) in all.enumerate() {
                let item = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(inner_w, ITEM_H));
                let on = value.as_deref() == current;
                let r = ui.interact(
                    item,
                    Id::unique(("projectfilter-item", id, i)),
                    Sense::click(),
                );
                if on || r.hovered() {
                    ui.painter().rect_filled(
                        item,
                        theme::RADIUS_SM,
                        if on { theme::BUTTER } else { theme::BG_MUTED },
                    );
                }
                if r.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if on {
                    let c = Pos2::new(item.min.x + 10.0, item.center().y - 8.0);
                    ui.painter().add(egui::Shape::line(
                        vec![
                            c + Vec2::new(3.0, 8.5),
                            c + Vec2::new(6.5, 12.0),
                            c + Vec2::new(13.0, 4.5),
                        ],
                        Stroke::new(2.5, theme::INK),
                    ));
                }
                let (style, shown) = if value.is_none() {
                    (if on { &T_LABEL } else { &T_ITEM }, name.as_str())
                } else {
                    (&T_NAME, name.as_str())
                };
                let style = if on && value.is_some() {
                    &T_LABEL
                } else {
                    style
                };
                text::left(
                    ui,
                    Pos2::new(
                        item.min.x + 10.0 + 16.0 + 8.0,
                        item.center().y - style.line / 2.0,
                    ),
                    shown,
                    style,
                    theme::INK,
                );
                if tokens {
                    text::draw(
                        ui,
                        Pos2::new(item.max.x - 10.0, item.center().y),
                        Align2::RIGHT_CENTER,
                        &short_tokens(tk),
                        &T_TOKENS,
                        theme::INK,
                    );
                }
                if record::active() {
                    record::push(Element::new("menuitem", item).text(&name));
                }
                if r.clicked() {
                    chosen = Some(value);
                }
                y += ITEM_H;
            }
            // the note, over a 1.5 px rule
            let rule_y = y + 6.0;
            ui.painter().hline(
                x0..=x0 + inner_w,
                rule_y,
                Stroke::new(theme::BORDER_THIN, theme::INK),
            );
            crate::screens::sessions::wrapped(
                ui,
                Pos2::new(x0 + 10.0, rule_y + 8.0),
                inner_w - 20.0,
                note,
                &T_NOTE,
                theme::INK_SECONDARY,
            );
        });
    // a press outside the control and the menu closes it
    let pressed = ui.input(|i| i.pointer.any_pressed());
    let at = ui.input(|i| i.pointer.interact_pos());
    let outside = pressed && at.is_some_and(|p| !rect.contains(p) && !anchor.contains(p));
    (chosen, outside)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_label_names_the_project_or_all() {
        assert_eq!(label(None), "Dự án: Tất cả");
        assert_eq!(label(Some("docs-site")), "Dự án: docs-site");
    }

    #[test]
    fn tokens_are_short() {
        assert_eq!(short_tokens(812), "812");
        assert_eq!(short_tokens(11_200_000), "11.2M");
        assert_eq!(short_tokens(2_050_000_000), "2.1B");
    }
}
