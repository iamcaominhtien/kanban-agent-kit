//! The overview screen. Placeholder: its ticket draws the board.

use super::placeholder;
use crate::state::{Route, State};
use egui::{Rect, Ui};

pub fn show(ui: &mut Ui, _st: &mut State, content: Rect) {
    placeholder::show(ui, content, Route::Overview);
}
