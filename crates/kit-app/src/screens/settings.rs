//! The settings screen. Placeholder: its ticket draws the board.

use super::placeholder;
use crate::state::{Route, State};
use egui::{Rect, Ui};

/// Draws the settings screen; a placeholder until its ticket builds it.
pub fn show(ui: &mut Ui, _st: &mut State, content: Rect) {
    placeholder::show(ui, content, Route::Settings);
}
