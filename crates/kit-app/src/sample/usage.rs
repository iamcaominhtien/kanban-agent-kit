//! The data of the usage screen and its `--sample` fixture. The real data (`screens/usage/data.rs`)
//! fills the same `Data`, so the screen has one drawing path for both. Every number of the board
//! is here as a number (11.4M is 11_390_000 tokens, 46.3 per cent is its share of the total), and
//! the screen formats it the way the board does.

use super::Sample;

/// The colour group of a model in the chart: the board has three, anything else is `Other`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Family {
    /// Claude Opus models.
    Opus,
    /// Claude Sonnet models.
    Sonnet,
    /// Claude Haiku models.
    Haiku,
    /// Any model that is not Opus, Sonnet or Haiku.
    #[default]
    Other,
}

impl Family {
    /// The family of a model name, found by `opus`, `sonnet` or `haiku` in it.
    pub fn of(model: &str) -> Family {
        let m = model.to_lowercase();
        if m.contains("opus") {
            Family::Opus
        } else if m.contains("sonnet") {
            Family::Sonnet
        } else if m.contains("haiku") {
            Family::Haiku
        } else {
            Family::Other
        }
    }
    /// The slot of the family in `Day::tokens` (and the legend order of the board).
    pub fn slot(self) -> usize {
        match self {
            Family::Opus => 0,
            Family::Sonnet => 1,
            Family::Haiku => 2,
            Family::Other => 3,
        }
    }
    /// The legend text of the family: Opus, Sonnet, Haiku, or a Vietnamese word for other.
    pub fn label(self) -> &'static str {
        match self {
            Family::Opus => "Opus",
            Family::Sonnet => "Sonnet",
            Family::Haiku => "Haiku",
            Family::Other => "Khác",
        }
    }
}

/// One line of a by-model or by-agent table.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    /// Model or agent name shown in the row.
    pub name: String,
    /// Tokens used by this model or agent.
    pub tokens: u64,
    /// None: the group could not be priced (shown "not priced", never 0).
    pub cost: Option<f64>,
    /// The cost is an estimate from the price table, not a cost-state (shown with `est.`).
    pub estimate: bool,
}

/// One day of the chart.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Day {
    /// The weekday as the board writes it: T2 .. T7, CN.
    pub label: String,
    /// `YYYY-MM-DD`.
    pub date: String,
    /// Tokens by family: Opus, Sonnet, Haiku, other.
    pub tokens: [u64; 4],
    /// Cost of the day; None when the day has no usage or none of it could be priced.
    pub cost: Option<f64>,
}

impl Day {
    /// Tokens of the day, all four families together.
    pub fn total(&self) -> u64 {
        self.tokens.iter().sum()
    }
}

/// Everything the Usage screen draws: totals, chart days and tables.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    /// Tokens of every counted session; running sessions are left out.
    pub total_tokens: u64,
    /// None when nothing could be priced.
    pub total_cost: Option<f64>,
    /// Short ids of the running sessions, left out of every number.
    pub running: Vec<String>,
    /// Sessions that could not be priced at all: the cost total leaves them out.
    pub unpriced_sessions: usize,
    /// The days of the chart, oldest first.
    pub days: Vec<Day>,
    /// Rows of the by-model table.
    pub models: Vec<Row>,
    /// Rows of the by-agent table.
    pub agents: Vec<Row>,
    /// Tokens read from the prompt cache.
    pub cache_read: u64,
    /// Tokens written to the prompt cache.
    pub cache_write: u64,
    /// False when an old transcript wrote one cache-write total with no 5m/1h split.
    pub cache_split_recorded: bool,
    /// Cache read as a share of everything sent in (input + cache read + cache write), 0..1.
    pub cache_hit: Option<f64>,
    /// What the cache read saved against paying the input price, from the price table.
    pub saved_usd: Option<f64>,
    /// None when no session was read.
    pub compactions: Option<u64>,
    /// Effort of the sessions that recorded one, in per cent: (level, share).
    pub effort: Vec<(String, u32)>,
    /// A sentence for the empty card when nothing could be read (an unreadable folder).
    pub note: Option<String>,
    /// Every project with usage and its tokens, largest first: the items of the project filter.
    /// Always the whole history, even when the numbers above are filtered to one project.
    pub projects: Vec<(String, u64)>,
}

/// `n` scaled by `f`, rounded to the nearest whole number.
fn scaled(n: u64, f: f64) -> u64 {
    (n as f64 * f).round() as u64
}

impl Data {
    /// These numbers narrowed to the project `name` by its share of the tokens: the fake data
    /// has no per-project history, so every figure is scaled. An unknown name gives an empty set.
    pub fn for_project(&self, name: &str) -> Data {
        let Some(&(_, tokens)) = self.projects.iter().find(|(n, _)| n == name) else {
            return Data {
                projects: self.projects.clone(),
                ..Default::default()
            };
        };
        let f = tokens as f64 / self.total_tokens.max(1) as f64;
        let rows = |v: &[Row]| -> Vec<Row> {
            v.iter()
                .map(|r| Row {
                    tokens: scaled(r.tokens, f),
                    cost: r.cost.map(|c| c * f),
                    ..r.clone()
                })
                .collect()
        };
        Data {
            total_tokens: tokens,
            total_cost: self.total_cost.map(|c| c * f),
            days: self
                .days
                .iter()
                .map(|d| Day {
                    tokens: d.tokens.map(|t| scaled(t, f)),
                    cost: d.cost.map(|c| c * f),
                    ..d.clone()
                })
                .collect(),
            models: rows(&self.models),
            agents: rows(&self.agents),
            cache_read: scaled(self.cache_read, f),
            cache_write: scaled(self.cache_write, f),
            saved_usd: self.saved_usd.map(|c| c * f),
            compactions: self.compactions.map(|c| scaled(c, f)),
            ..self.clone()
        }
    }

    /// No session at all: the screen shows the empty state instead of zeros.
    pub fn is_empty(&self) -> bool {
        self.total_tokens == 0 && self.models.is_empty() && self.agents.is_empty()
    }
}

/// A table row with a known cost, for the fake data.
fn row(name: &str, tokens: u64, cost: f64) -> Row {
    Row {
        name: name.into(),
        tokens,
        cost: Some(cost),
        estimate: false,
    }
}

/// A chart day with a known cost, for the fake data.
fn day(label: &str, date: &str, tokens: [u64; 4], cost: f64) -> Day {
    Day {
        label: label.into(),
        date: date.into(),
        tokens,
        cost: Some(cost),
    }
}

/// Fake Usage data for `--sample`: the board's numbers, adding up.
pub fn data() -> Data {
    Data {
        total_tokens: 24_600_000,
        total_cost: Some(38.40),
        running: vec!["3f9a21".into()],
        unpriced_sessions: 0,
        // 24.6M in all; the tallest day is 6.3M. Opus, Sonnet, Haiku, other.
        days: vec![
            day("T3", "2026-12-08", [1_504_000, 1_406_000, 502_000, 0], 5.33),
            day("T4", "2026-12-09", [1_208_000, 1_008_000, 403_000, 0], 4.09),
            day("T5", "2026-12-10", [2_181_000, 1_885_000, 695_000, 0], 7.43),
            day("T6", "2026-12-11", [1_001_000, 900_000, 400_000, 0], 3.59),
            day("T7", "2026-12-12", [1_786_000, 1_587_000, 595_000, 0], 6.19),
            day("CN", "2026-12-13", [495_000, 496_000, 199_000, 0], 1.86),
            day("T2", "2026-12-14", [3_022_000, 2_521_000, 806_000, 0], 9.91),
        ],
        // shares 45.4, 39.8 and 14.7 per cent: the board prints 45%, 40%, 15%
        models: vec![
            row("claude-opus-4", 11_180_000, 22.40),
            row("claude-sonnet-4", 9_800_000, 13.60),
            row("claude-haiku-5-5", 3_620_000, 2.40),
        ],
        // shares 46.3, 21.1, 10.6, 9.8, 6.5 and 5.7 per cent
        agents: vec![
            row("main", 11_390_000, 21.10),
            row("explorer", 5_190_000, 5.80),
            row("tester-writer", 2_608_000, 3.90),
            row("tester-execute", 2_411_000, 2.95),
            row("test-runner", 1_599_000, 1.40),
            row("advisor", 1_402_000, 3.25),
        ],
        cache_read: 21_900_000,
        cache_write: 1_200_000,
        cache_split_recorded: true,
        // 21.9 / (21.9 + 1.2 + 1.4) = 89.4 per cent
        cache_hit: Some(21.9 / 24.5),
        saved_usd: Some(14.20),
        compactions: Some(3),
        effort: vec![
            ("high".into(), 54),
            ("medium".into(), 31),
            ("low".into(), 15),
        ],
        note: None,
        // the shares add up to the 24.6M of the board
        projects: vec![
            ("kanban-agent-kit".into(), 11_200_000),
            ("api-gateway".into(), 6_400_000),
            ("ml-notebooks".into(), 3_100_000),
            ("docs-site".into(), 2_400_000),
            ("infra-terraform".into(), 1_500_000),
        ],
    }
}

/// Puts the fake Usage data into the sample set.
pub fn fill(sample: &mut Sample) {
    sample.usage = data();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sample_adds_up_like_the_board() {
        let d = data();
        assert_eq!(d.days.iter().map(Day::total).sum::<u64>(), d.total_tokens);
        for rows in [&d.models, &d.agents] {
            assert_eq!(rows.iter().map(|r| r.tokens).sum::<u64>(), d.total_tokens);
            let cost: f64 = rows.iter().filter_map(|r| r.cost).sum();
            assert!((cost - 38.40).abs() < 0.005, "{cost}");
        }
        let days_cost: f64 = d.days.iter().filter_map(|x| x.cost).sum();
        assert!((days_cost - 38.40).abs() < 0.005);
        assert!(!d.is_empty());
    }

    #[test]
    fn the_project_items_add_up_to_the_total() {
        let d = data();
        assert_eq!(d.projects.iter().map(|p| p.1).sum::<u64>(), d.total_tokens);
    }

    #[test]
    fn one_project_has_its_share_of_every_number() {
        let d = data();
        let k = d.for_project("kanban-agent-kit");
        assert_eq!(k.total_tokens, 11_200_000);
        assert_eq!(k.projects, d.projects, "the menu keeps every project");
        // the tables and the chart add up to the project's own total, within rounding
        for rows in [&k.models, &k.agents] {
            let sum: u64 = rows.iter().map(|r| r.tokens).sum();
            assert!(sum.abs_diff(k.total_tokens) <= 3, "{sum}");
        }
        let days: u64 = k.days.iter().map(Day::total).sum();
        assert!(days.abs_diff(k.total_tokens) <= 21, "{days}");
        assert!(k.total_cost.unwrap() < d.total_cost.unwrap());
        assert!(d.for_project("nope").is_empty());
    }

    #[test]
    fn families_come_from_the_model_name() {
        assert_eq!(Family::of("claude-opus-4-1"), Family::Opus);
        assert_eq!(Family::of("claude-sonnet-5-5"), Family::Sonnet);
        assert_eq!(Family::of("claude-haiku-5-5"), Family::Haiku);
        assert_eq!(Family::of("gpt-x"), Family::Other);
    }
}
