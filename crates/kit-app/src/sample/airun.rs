//! The data of the AI analysis dialogs (board `AiRun`) and its `--sample` fixture: the question
//! before a run (what it reads and what it costs) and the stopped state after a failed one.

use super::Sample;

/// The dialog that asks before anything runs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Confirm {
    /// Sessions with no label yet.
    pub unlabelled: usize,
    /// Sessions counted, which `unlabelled` is out of.
    pub total: usize,
    /// What the pair of counts is about (`tuần này` on the board).
    pub scope: String,
    /// Messages the run reads.
    pub messages: usize,
    /// The model, as the board writes it.
    pub model: String,
    /// The estimated cost in USD; `None` when the model has no price.
    pub usd: Option<f64>,
    /// The estimated tokens of the run.
    pub tokens: u64,
    /// A real run: one request per session, so the dialog speaks of sessions, not messages.
    pub real: bool,
    /// How many sessions the run takes when it is cut short (the most one run labels).
    pub capped_at: Option<usize>,
}

/// The dialog of a run that stopped.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stopped {
    /// Messages read before the stop.
    pub done: usize,
    /// Messages the run was to read.
    pub total: usize,
    /// Why it stopped, one sentence that says what to do.
    pub reason: String,
    /// What was spent, with its sign (`$0.19`, or `≈ $0.19` when it is an estimate).
    pub spent: String,
    /// What the rest would cost, in the board's words (`52 tin ≈ $0.11`).
    pub remaining: String,
    /// Sessions of this run.
    pub sessions: usize,
    /// A real run: counts are sessions, not messages.
    pub real: bool,
}

/// What the AI run dialogs show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    /// The question before a run.
    pub confirm: Confirm,
    /// The state of a run that stopped.
    pub stopped: Stopped,
    /// Whether the AI opt-in of Settings is on (Run is disabled until it is).
    pub opt_in: bool,
}

/// The numbers of the board.
pub fn board() -> Data {
    Data {
        confirm: Confirm {
            unlabelled: 24,
            total: 112,
            scope: "tuần này".into(),
            messages: 148,
            model: "haiku-5-5".into(),
            usd: Some(0.30),
            tokens: 300_000,
            real: false,
            capped_at: None,
        },
        stopped: Stopped {
            done: 96,
            total: 148,
            reason: "Lệnh claude thoát với lỗi. Hãy kiểm tra tài khoản rồi thử lại.".into(),
            spent: "$0.19".into(),
            remaining: "52 tin ≈ $0.11".into(),
            sessions: 24,
            real: false,
        },
        opt_in: true,
    }
}

/// Adds this screen's sample data to `sample`.
pub fn fill(sample: &mut Sample) {
    sample.airun = board();
}
