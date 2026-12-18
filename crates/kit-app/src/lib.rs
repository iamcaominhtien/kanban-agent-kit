//! The usage and token monitor of kanban-kit: the app shell, the shared widgets and state, the
//! sample data, and the helpers that check a screen against its design board.

#[cfg(test)]
macro_rules! render {
    ($size:expr, $f:expr) => {
        match $crate::testing::render_ui($size, $f) {
            Some(img) => img,
            // no GPU adapter on this machine (a CI runner): the pixel checks cannot run here
            None => return,
        }
    };
}

pub mod airun_run;
pub mod app;
pub mod cli;
// reads the board files, so it exists for tests only and is never part of the shipped binary
#[cfg(any(test, feature = "test-support"))]
pub mod design_test;
pub mod fonts;
pub mod icons;
mod icons_table;
pub mod sample;
pub mod screens;
pub mod shot;
pub mod startup;
pub mod state;
pub mod store;
pub mod theme;
pub mod widgets;

#[cfg(any(test, feature = "test-support"))]
pub mod testing;
