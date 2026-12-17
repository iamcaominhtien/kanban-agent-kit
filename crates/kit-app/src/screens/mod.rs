//! One file per screen. Each is a placeholder until its ticket builds it; a screen ticket edits
//! its own file only.

pub mod airun;
pub mod context;
pub mod insights;
pub mod live;
pub mod loaded;
pub mod overview;
pub mod palette;
pub mod placeholder;
pub mod projects;
pub mod sess2;
pub mod session;
pub mod sessions;
pub mod settings;
pub mod states;
pub mod turnoff;
pub mod usage;

use crate::state::{Route, State};
use egui::{Rect, Ui};

/// Draw the screen of `st.route` in `content` (the area right of the rail and under the top bar).
pub fn show(ui: &mut Ui, st: &mut State, content: Rect) {
    match st.route {
        Route::Overview => overview::show(ui, st, content),
        Route::Projects => projects::show(ui, st, content),
        Route::Sessions => sessions::show(ui, st, content),
        Route::Session => session::show(ui, st, content),
        Route::Usage => usage::show(ui, st, content),
        Route::Loaded => loaded::show(ui, st, content),
        Route::Context => context::show(ui, st, content),
        Route::Insights => insights::show(ui, st, content),
        Route::Live => live::show(ui, st, content),
        Route::Settings => settings::show(ui, st, content),
        Route::States => states::show(ui, st, content),
        Route::Palette => palette::show(ui, st, content),
        Route::Turnoff => turnoff::show(ui, st, content),
        Route::AiRun => airun::show(ui, st, content),
        Route::Agent => session::show_agent(ui, st, content),
    }
}
