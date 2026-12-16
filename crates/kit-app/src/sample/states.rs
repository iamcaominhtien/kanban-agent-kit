//! Fixture data of the States screen: the 12 cards with the board's own words and numbers.

use super::Sample;
use crate::widgets::statecard::{Kind, Spec};

/// What the screen shows under `--sample`: one card per state.
#[derive(Clone, Debug, Default)]
pub struct Data {
    /// The 12 cards, in the order of the board.
    pub cards: Vec<Spec>,
}

/// Adds this screen's sample data to `sample`.
pub fn fill(sample: &mut Sample) {
    sample.states.cards = Kind::ALL.into_iter().map(Spec::board).collect();
}
