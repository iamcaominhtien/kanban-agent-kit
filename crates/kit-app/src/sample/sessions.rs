//! Fixture data of the Sessions screen: the numbers and words of the board `Sessions`
//! (`design/spec/Sessions.md`), as rows the screen draws like real ones. The week's totals are
//! computed from these rows and `extra`, the finished sessions of the week the table does not list
//! (112 sessions, 24.6M tokens, $38.40 and 12,430 / 3,180 lines in all).

use super::Sample;
use crate::screens::sessions::{CostCell, Extra, Row, Status};

/// Fake data of the Sessions screen for --sample: its table rows and extra totals.
#[derive(Clone, Debug, Default)]
pub struct Data {
    /// The six fake rows the table shows.
    pub rows: Vec<Row>,
    /// Fake totals of the sessions of the week that the table does not list.
    pub extra: Extra,
}

/// One fake row of the sample table; n sets its place in the order, 0 being the newest.
#[allow(clippy::too_many_arguments)]
fn row(
    n: i64,
    id: &str,
    when: &str,
    project: &str,
    model: &str,
    effort: &str,
    tokens: u64,
    cost: CostCell,
    agents: usize,
    lines: Option<(u64, u64)>,
    status: Status,
) -> Row {
    Row {
        id: id.into(),
        // newest first: the first row has the largest number
        started: Some(1_000_000 - n),
        when: when.into(),
        project: project.into(),
        project_dir: format!("-sample-{project}"),
        model: model.into(),
        effort: (!effort.is_empty()).then(|| effort.to_string()),
        version: Some("2.1.181".into()),
        tokens,
        cost,
        agents,
        lines,
        status,
        ..Default::default()
    }
}

/// Fills the sample store with the fake Sessions table: its rows and the extra totals.
pub fn fill(sample: &mut Sample) {
    use CostCell::*;
    sample.sessions = Data {
        rows: vec![
            row(
                0,
                "3f9a21",
                "Bắt đầu 05:32",
                "kanban-agent-kit",
                "opus-4",
                "high",
                3_180_000,
                Pending,
                5,
                Some((412, 97)),
                Status::Running,
            ),
            row(
                1,
                "9c4e12",
                "2 giờ trước",
                "api-gateway",
                "sonnet-4",
                "med",
                1_420_000,
                Usd(2.15),
                3,
                Some((186, 40)),
                Status::Done,
            ),
            row(
                2,
                "7b1d80",
                "Hôm qua",
                "kanban-agent-kit",
                "opus-4",
                "high",
                2_850_000,
                Usd(4.60),
                4,
                Some((233, 61)),
                Status::Error,
            ),
            row(
                3,
                "4a8f03",
                "12 thg 12",
                "ml-notebooks",
                "sonnet-4",
                "high",
                1_900_000,
                Usd(2.94),
                2,
                Some((128, 22)),
                Status::Done,
            ),
            row(
                4,
                "2e5c19",
                "11 thg 12",
                "docs-site",
                "haiku-5-5",
                "low",
                480_000,
                Usd(0.42),
                1,
                None,
                Status::Done,
            ),
            row(
                5,
                "8d3a44",
                "10 thg 12",
                "infra-terraform",
                "sonnet-4",
                "med",
                950_000,
                Estimate(1.38),
                2,
                Some((77, 31)),
                Status::Done,
            ),
        ]
        .into_iter()
        .map(|mut r| {
            // the names of the Sessions board; one session has none ("Chưa đặt tên")
            r.title = match r.id.as_str() {
                "3f9a21" => Some("Canvas Screens Kanban Kit Monitor"),
                "9c4e12" => Some("Rate limit middleware"),
                "7b1d80" => Some("Fix limit-agents bundle"),
                "2e5c19" => Some("Update usage docs"),
                "8d3a44" => Some("Terraform state migration"),
                _ => None,
            }
            .map(str::to_string);
            r
        })
        .collect(),
        // 112 - 6 sessions, 24.6M - 10.78M tokens, $38.40 - $11.49, lines 12,430 / 3,180 minus the rows'
        extra: Extra {
            sessions: 106,
            tokens: 13_820_000,
            cost: 26.91,
            lines: (11_394, 2_929),
        },
    };
}
