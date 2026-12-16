//! The data of the Insights screen (board `Insights`) and its `--sample` fixture. The real data
//! (`screens/insights.rs`) fills the same `Data`, so the screen has one drawing path. A rate that
//! cannot be computed is `None`: the screen says "not recorded", never 0.

use super::Sample;

/// How the AI estimates (satisfaction and task outcome) stand.
#[derive(Clone, Debug, PartialEq)]
pub enum Ai {
    /// The opt-in in Settings is off: the screen says "AI off" and shows no figure.
    Off,
    /// The opt-in is on but no session has labels yet.
    NoLabels,
    /// Labels exist.
    Labels(Box<Labels>),
}

/// What the stored AI labels add up to, in whole percent of the labelled sessions.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Labels {
    /// Sessions with labels.
    pub labelled: usize,
    /// Sessions whose task was completed, in percent.
    pub completed: u32,
    /// Sessions whose task was partly done, in percent.
    pub partial: u32,
    /// Sessions whose task was dropped, in percent.
    pub abandoned: u32,
    /// Sessions the user seemed satisfied with, in percent.
    pub satisfied: u32,
    /// Sessions with no clear feeling, in percent.
    pub neutral: u32,
    /// Sessions the user seemed let down by, in percent.
    pub disappointed: u32,
    /// Sessions the user seemed angry in, in percent.
    pub angry: u32,
    /// Agreement of the task outcome with the hand labels (percent, sessions compared); `None`
    /// when no session has both labels.
    pub outcome_agree: Option<(u32, usize)>,
    /// Agreement of the satisfaction with the hand labels; `None` as above.
    pub satisfaction_agree: Option<(u32, usize)>,
}

/// A big number of a tile with the line under it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Metric {
    /// The number as the board writes it (`64%`); `None` when it is not recorded.
    pub value: Option<String>,
    /// The line under the number.
    pub caption: String,
}

/// One row of "Used vs loaded".
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Used {
    /// `Skills`, `MCP servers` or `Plugins`.
    pub label: String,
    /// Items called at least once.
    pub used: usize,
    /// Items loaded.
    pub loaded: usize,
    /// The share of the track that is filled, 0..1.
    pub frac: f32,
}

/// What the Insights screen shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    /// Main sessions counted; 0 means there is nothing to show but the state card.
    pub sessions: usize,
    /// Why nothing could be read (a sentence for the user); `None` for an empty folder.
    pub note: Option<String>,
    /// Automation: how much the agent did on its own.
    pub automation: Metric,
    /// The friction score, 0 to 100; `None` when no tool call was recorded.
    pub friction: Option<u32>,
    /// Finished sessions that ended cleanly: percent, ended, finished; `None` when not recorded.
    pub ended: Option<(u32, usize, usize)>,
    /// The AI estimates.
    pub ai: Option<Ai>,
    /// Loaded versus used, one row per kind.
    pub used: Vec<Used>,
    /// The lines of "Tín hiệu nổi bật".
    pub signals: Vec<String>,
}

impl Data {
    /// The AI state, `Off` when none was set.
    pub fn ai(&self) -> Ai {
        self.ai.clone().unwrap_or(Ai::Off)
    }
    /// Sessions with AI labels (0 when none).
    pub fn labelled(&self) -> usize {
        match self.ai() {
            Ai::Labels(l) => l.labelled,
            _ => 0,
        }
    }
}

/// The numbers of the board, as the board shows them.
pub fn board() -> Data {
    let used = |label: &str, used: usize, loaded: usize, frac: f32| Used {
        label: label.into(),
        used,
        loaded,
        frac,
    };
    Data {
        sessions: 112,
        note: None,
        automation: Metric {
            value: Some("64%".into()),
            caption: "lượt không do người gõ".into(),
        },
        friction: Some(18),
        ended: Some((88, 99, 112)),
        ai: Some(Ai::Labels(Box::new(Labels {
            labelled: 88,
            completed: 71,
            partial: 19,
            abandoned: 10,
            satisfied: 61,
            neutral: 27,
            disappointed: 9,
            angry: 3,
            outcome_agree: Some((82, 50)),
            satisfaction_agree: Some((86, 50)),
        }))),
        used: vec![
            used("Skills", 17, 24, 0.70),
            used("MCP servers", 4, 5, 0.80),
            used("Plugins", 7, 8, 0.87),
        ],
        signals: vec![
            "Automation tăng +8% tuần này".into(),
            "9 mục chưa dùng tốn 6.9k tokens".into(),
        ],
    }
}

/// Adds this screen's sample data to `sample`.
pub fn fill(sample: &mut Sample) {
    sample.insights = board();
}
