//! What the Overview screen shows, as numbers and words (the view model). `--sample` fills it with
//! the board's figures; with real data `screens::overview::load` fills the same struct from
//! `kit-usage`, so both go through one drawing path.

use super::Sample;

/// The cost pill of the tokens card.
#[derive(Clone, Debug, PartialEq)]
pub enum Cost {
    /// A number; `estimated` when any part of it comes from the price table, not from Claude Code.
    // The fields are named in the variant's doc; a doc line on each would force a line break.
    #[allow(missing_docs)]
    Usd { usd: f64, estimated: bool },
    /// Nothing is priced yet (a running session): "đang tính", never `$0.00`.
    Pending,
    /// Every model of the week is missing from the price table: `not priced`.
    Unpriced,
}

/// Whether an agent of the session is still running, finished or failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// The agent is still working.
    Running,
    /// The agent has finished without an error.
    Done,
    /// The agent has stopped with an error.
    Failed,
}

/// One agent of the session, as a row of the agents card.
#[derive(Clone, Debug, PartialEq)]
pub struct Agent {
    /// Icon name of `assets` (`agent-main`, ...).
    pub icon: String,
    /// The agent's name, shown after its icon.
    pub name: String,
    /// Whether the agent is running, done or failed; picks its pill.
    pub status: Status,
}

/// One day of the week's bar chart.
#[derive(Clone, Debug, PartialEq)]
pub struct Day {
    /// `T2` .. `T7`, `CN`.
    pub label: String,
    /// Tokens used on that day.
    pub tokens: u64,
}

/// The start context of the session: its tokens and the limit.
#[derive(Clone, Debug, PartialEq)]
pub struct Context {
    /// Tokens loaded into the start context.
    pub tokens: u64,
    /// The start-context limit, in tokens.
    pub limit: u64,
}

/// Loaded items that are not used, and the tokens they could save.
#[derive(Clone, Debug, PartialEq)]
pub struct Unused {
    /// How many loaded items are not used.
    pub count: usize,
    /// Tokens the unused items could save from the start context.
    pub tokens: u64,
}

/// A date as (day, month) for the sub line.
pub type Date = (u32, u32);

/// Everything the Overview screen draws, as numbers and words.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    /// No session at all: the screen shows the empty-project card and no bars.
    pub empty: bool,
    /// The week shown is the latest one with usage, not this week: the sub line says so.
    pub latest_week: bool,
    /// First day of the week shown, as (day, month).
    pub first_day: Date,
    /// Last day of the week shown, as (day, month).
    pub last_day: Date,
    /// Number of projects with sessions in the week.
    pub projects: usize,
    /// Number of sessions in the week.
    pub sessions: usize,
    /// Tokens of the week, all models together.
    pub total_tokens: u64,
    /// The cost pill of the week; None only in empty data, drawn like Pending.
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
    /// Agents of the session in `session`; at most five are drawn.
    pub agents: Vec<Agent>,
    /// Start context of the newest session that recorded one; None when no session did.
    pub context: Option<Context>,
    /// Loaded items that are not used; None when the config items could not be read.
    pub unused: Option<Unused>,
    /// Every project with usage and its tokens, largest first: the items of the project filter.
    /// Always the whole history, even when the numbers above are narrowed to one project.
    pub items: Vec<(String, u64)>,
}

impl Data {
    /// The week narrowed to the project `name` by its share of the tokens: the fake data has no
    /// per-project history, so the totals and the bars are scaled. An unknown name gives the
    /// empty state.
    pub fn for_project(&self, name: &str) -> Data {
        let all: u64 = self.items.iter().map(|i| i.1).sum();
        let Some(&(_, tokens)) = self.items.iter().find(|(n, _)| n == name) else {
            return Data {
                empty: true,
                items: self.items.clone(),
                ..Default::default()
            };
        };
        let f = tokens as f64 / all.max(1) as f64;
        let scale = |n: u64| (n as f64 * f).round() as u64;
        Data {
            projects: 1,
            sessions: ((self.sessions as f64 * f).round() as usize).max(1),
            total_tokens: scale(self.total_tokens),
            cost: self.cost.as_ref().map(|c| match c {
                Cost::Usd { usd, estimated } => Cost::Usd {
                    usd: usd * f,
                    estimated: *estimated,
                },
                other => other.clone(),
            }),
            days: self
                .days
                .iter()
                .map(|d| Day {
                    tokens: scale(d.tokens),
                    ..d.clone()
                })
                .collect(),
            ..self.clone()
        }
    }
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

/// Fake Overview data for `--sample`, from the board's figures.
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
        items: super::usage::data().projects,
    }
}

/// Puts the fake Overview data into the sample set.
pub fn fill(sample_data: &mut Sample) {
    sample_data.overview = sample();
}
