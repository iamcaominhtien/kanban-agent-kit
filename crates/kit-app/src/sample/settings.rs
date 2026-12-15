//! What the Settings screen shows, as numbers and words (the view model). `--sample` fills it with
//! the board's figures; real data fills the same struct from the stores (`screens::settings::data_for`),
//! so both go through one drawing path. The three switches that live in `state::Settings` (sandbox
//! filter, group worktrees, reduce motion) and the warning level are the board's defaults.

use super::Sample;

/// One row of the price table (USD per million tokens).
#[derive(Clone, Debug, PartialEq)]
pub struct PriceRow {
    /// The model name prefix the row applies to.
    pub model: String,
    /// USD per million input tokens.
    pub input: f64,
    /// USD per million output tokens.
    pub output: f64,
    /// USD per million cache-read tokens.
    pub cache_read: f64,
    /// USD per million tokens written to the 5-minute cache.
    pub cache_write_5m: f64,
    /// USD per million tokens written to the 1-hour cache.
    pub cache_write_1h: f64,
}

#[derive(Clone, Debug, PartialEq)]
/// Everything the Settings screen shows that is not a switch of `state::Settings`.
pub struct Data {
    /// The start-context limit in tokens.
    pub limit: u64,
    /// Sandbox sessions and all sessions; `None` while they are being counted.
    pub sandbox: Option<(usize, usize)>,
    /// `AiSettings.enabled`.
    pub ai_enabled: bool,
    /// The line under "Cho phép phân tích AI".
    pub ai_last: String,
    /// The sentence in the box: what is stored, and that the cost is shown first.
    pub ai_note: String,
    /// The sentence shown instead while the opt-in is off.
    pub ai_off_note: String,
    /// The model the AI analysis uses.
    pub ai_model: String,
    /// The day the price table was read, `YYYY-MM-DD`.
    pub price_date: String,
    /// Today, `YYYY-MM-DD` (a parameter, so a test passes its own).
    pub today: String,
    /// The rows of the price table.
    pub prices: Vec<PriceRow>,
    /// The index file, as shown.
    pub index_path: String,
}

impl Default for Data {
    fn default() -> Self {
        Self {
            limit: kit_usage::runs::DEFAULT_LIMIT,
            sandbox: None,
            ai_enabled: false,
            ai_last: AI_NEVER.to_string(),
            ai_note: AI_NOTE.to_string(),
            ai_off_note: AI_OFF_NOTE.to_string(),
            ai_model: "haiku-5-5".to_string(),
            price_date: kit_usage::report::PRICE_TABLE_DATE.to_string(),
            today: kit_usage::report::PRICE_TABLE_DATE.to_string(),
            prices: price_rows(),
            index_path: String::new(),
        }
    }
}

/// Shown while no AI run has labelled a session.
pub const AI_NEVER: &str = "Chưa chạy lần nào";
/// What the code stores (the session id, the two labels, the model and the time; T09), as it is
/// worded for the owner. The board's own sentence is `BOARD_AI_NOTE`, shown under `--sample`.
pub const AI_NOTE: &str = "Mỗi lần chạy, một AI đọc tin nhắn của anh một lần và chỉ lưu id phiên, nhãn hài lòng, nhãn kết quả, model và thời gian. Không lưu nội dung. Anh thấy chi phí ước tính trước khi chạy.";
/// The board's own sentence about what is stored (shown under `--sample` only).
pub const BOARD_AI_NOTE: &str = "Mỗi lần chạy, một AI đọc tin nhắn của anh một lần và chỉ lưu nhãn, độ tin cậy và dấu vân tay. Không lưu nội dung. Anh thấy chi phí ước tính trước khi chạy.";
/// Shown in the note box while the opt-in is off.
pub const AI_OFF_NOTE: &str = "Đang tắt. Bật lên không chạy gì cả: mỗi lần chạy sẽ hiện chi phí ước tính trước, anh bấm mới chạy.";

/// The rows of `kit-usage`'s price table.
pub fn price_rows() -> Vec<PriceRow> {
    kit_usage::report::PRICES
        .iter()
        .map(|p| PriceRow {
            model: p.prefix.to_string(),
            input: p.input,
            output: p.output,
            cache_read: p.cache_read,
            cache_write_5m: p.cache_write_5m,
            cache_write_1h: p.cache_write_1h,
        })
        .collect()
}

/// Add the board's settings figures to `sample`.
pub fn fill(sample: &mut Sample) {
    sample.settings = Data {
        limit: 25_000,
        sandbox: Some((278, 641)),
        ai_enabled: true,
        ai_last: "Lần chạy gần nhất: 13 thg 12, 88 / 112 phiên có nhãn".to_string(),
        ai_note: BOARD_AI_NOTE.to_string(),
        ai_model: "haiku-5-5".to_string(),
        price_date: "2026-12-14".to_string(),
        today: "2026-12-14".to_string(),
        index_path: "~/.claude/kanban-kit/index.db".to_string(),
        ..Data::default()
    };
}
