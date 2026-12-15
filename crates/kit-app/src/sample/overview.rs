//! What the Overview screen shows, as numbers and words (the view model). `--sample` fills it with
//! the board's figures; with real data `screens::overview::load` fills the same struct from
//! `kit-usage`, so both go through one drawing path.

use super::Sample;

/// The cost pill of the tokens card.
#[derive(Clone, Debug, PartialEq)]
pub enum Cost {
    /// A number; `estimated` when any part of it comes from the price table, not from Claude Code.
    Usd { usd: f64, estimated: bool },
    /// Nothing is priced yet (a running session): "đang tính", never `$0.00`.
    Pending,
    /// Every model of the week is missing from the price table: `not priced`.
    Unpriced,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Running,
    Done,
    Failed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Agent {
    /// Icon name of `assets` (`agent-main`, ...).
    pub icon: String,
    pub name: String,
    pub status: Status,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Day {
    /// `T2` .. `T7`, `CN`.
    pub label: String,
    pub tokens: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Context {
    pub tokens: u64,
    pub limit: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Unused {
    pub count: usize,
    pub tokens: u64,
}

/// A date as (day, month) for the sub line.
pub type Date = (u32, u32);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    /// No session at all: the screen shows the empty-project card and no bars.
    pub empty: bool,
    /// The week shown is the latest one with usage, not this week: the sub line says so.
    pub latest_week: bool,
    pub first_day: Date,
    pub last_day: Date,
    pub projects: usize,
    pub sessions: usize,
    pub total_tokens: u64,
    pub cost: Option<Cost>,
    /// A running session is left out of the totals.
    pub running_note: bool,
    /// The seven days shown, oldest first.
    pub days: Vec<Day>,
    /// Consecutive active days ending at the last day; None when it cannot be computed.
    pub streak: Option<u32>,
    /// Share of the week's input read from the cache, 0..1; None when there is no input.
    pub cache_hit: Option<f64>,
    /// Short id of the session whose agents are listed.
    pub session: Option<String>,
    pub agents: Vec<Agent>,
    pub context: Option<Context>,
    pub unused: Option<Unused>,
}

/// The tokens a bar needs for its height, as the board draws them: heights 43, 33, 60, 29, 50, 15
/// and 80 per cent of the plot, the tallest being 6.3M.
const SAMPLE_DAYS: [(&str, u64); 7] = [
    ("T3", 3_420_000),
    ("T4", 2_620_000),
    ("T5", 4_750_000),
    ("T6", 2_300_000),
    ("T7", 3_970_000),
    ("CN", 1_200_000),
    ("T2", 6_300_000),
];

pub fn sample() -> Data {
    let agent = |icon: &str, name: &str, status| Agent {
        icon: icon.into(),
        name: name.into(),
        status,
    };
    Data {
        empty: false,
        latest_week: false,
        first_day: (8, 12),
        last_day: (14, 12),
        projects: 6,
        sessions: 112,
        total_tokens: 24_560_000,
        cost: Some(Cost::Usd {
            usd: 38.40,
            estimated: false,
        }),
        running_note: true,
        days: SAMPLE_DAYS
            .iter()
            .map(|(l, t)| Day {
                label: (*l).into(),
                tokens: *t,
            })
            .collect(),
        streak: Some(7),
        cache_hit: Some(0.89),
        session: Some("3f9a21".into()),
        agents: vec![
            agent("agent-main", "main", Status::Running),
            agent("agent-explorer", "explorer", Status::Running),
            agent("agent-tester-writer", "tester-writer", Status::Done),
            agent("agent-test-runner", "test-runner", Status::Failed),
            agent("agent-advisor", "advisor", Status::Done),
        ],
        context: Some(Context {
            tokens: 27_900,
            limit: 25_000,
        }),
        unused: Some(Unused {
            count: 9,
            tokens: 6_900,
        }),
    }
}

pub fn fill(sample_data: &mut Sample) {
    sample_data.overview = sample();
}
