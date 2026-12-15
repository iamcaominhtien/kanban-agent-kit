//! Fixture data of the Sessions screen: the numbers and words of the board `Sessions`
//! (`design/spec/Sessions.md`), as rows the screen draws like real ones. The week's totals are
//! computed from these rows and `extra`, the finished sessions of the week the table does not list
//! (112 sessions, 24.6M tokens, $38.40 and 12,430 / 3,180 lines in all).

use super::Sample;
use crate::screens::sessions::{CostCell, Extra, Row, Status};

#[derive(Clone, Debug, Default)]
pub struct Data {
    pub rows: Vec<Row>,
    pub extra: Extra,
}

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
        ],
        // 112 - 6 sessions, 24.6M - 10.78M tokens, $38.40 - $11.49, lines 12,430 / 3,180 minus the rows'
        extra: Extra {
            sessions: 106,
            tokens: 13_820_000,
            cost: 26.91,
            lines: (11_394, 2_929),
        },
    };
}
