//! What a screen draws until its ticket builds it: the board's page title (and the sun sticker of
//! the Overview) and the line "Not built yet: KAK-NN". It draws no card.

use crate::state::Route;
use crate::theme;
use crate::widgets::{header, text};
use egui::{Rect, Ui};

/// Left edge of the page content from the content area: the board's 258 minus the rail (234).
pub const PAGE_LEFT: f32 = 24.0;

/// Draws a screen that is not built yet: its title and the ticket that builds it.
pub fn show(ui: &mut Ui, content: Rect, route: Route) {
    let x = content.min.x + PAGE_LEFT;
    let sticker = (route == Route::Overview || route == Route::Palette).then_some("sun");
    header::draw(
        ui,
        egui::pos2(x, content.min.y + 30.5),
        route.title(),
        sticker,
    );
    text::left(
        ui,
        egui::pos2(x, content.min.y + 77.0),
        &format!("Not built yet: {}", route.ticket()),
        &theme::T_BODY,
        theme::INK,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    #[test]
    fn draws_the_title_and_the_ticket_line_and_no_card() {
        let list = testing::record_ui(|ui| {
            show(
                ui,
                Rect::from_min_size(egui::pos2(234.0, 94.0), egui::vec2(1204.0, 714.0)),
                Route::Projects,
            );
        });
        assert_eq!(
            crate::widgets::record::texts(&list),
            vec!["Dự án".to_string(), "Not built yet: KAK-31".to_string()]
        );
        assert!(crate::widgets::record::cards(&list).is_empty());
    }
}
