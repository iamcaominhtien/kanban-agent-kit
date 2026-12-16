//! Fixture data of the command palette: the words around its rows (the rows themselves are the
//! app's screens and actions, the same with sample and real data).

use super::Sample;

/// The words of the palette.
#[derive(Clone, Debug, Default)]
pub struct Data {
    /// Placeholder of the search field.
    pub placeholder: String,
    /// Label of the section that holds the rows.
    pub section: String,
    /// The hint line under the rows.
    pub footer: String,
    /// The row shown when nothing matches the query.
    pub no_match: String,
}

/// Adds this screen's sample data to `sample`.
pub fn fill(sample: &mut Sample) {
    sample.palette = Data::board();
}

impl Data {
    /// The words as the board has them.
    pub fn board() -> Data {
        Data {
            placeholder: "Gõ để tìm màn hình hoặc hành động…".into(),
            section: "ĐI TỚI".into(),
            footer: "↑↓ chọn · ↵ mở · esc đóng".into(),
            no_match: "Không có mục nào khớp".into(),
        }
    }
}
