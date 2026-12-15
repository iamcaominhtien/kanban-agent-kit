//! Fixture data of the Session screen: session `3f9a21` of the board `Session`
//! (`design/spec/Session.md`): 3.18M tokens over five agents, still running.

use super::Sample;
use crate::screens::session::{AgentRow, Detail, EventKind, EventPill};
use crate::screens::sessions::{CostCell, Status};

/// Fake data of the Session screen for --sample: the one session it shows.
#[derive(Clone, Debug, Default)]
pub struct Data {
    /// The fake session 3f9a21, as the Session screen reads it.
    pub detail: Detail,
}

/// One fake agent row of the sample session, from its name, tokens and bar.
fn agent(name: &str, tokens: u64, status: Status, start: f32, end: f32) -> AgentRow {
    AgentRow {
        key: name.into(),
        name: name.into(),
        icon: crate::screens::session::icon_for(name).into(),
        tokens,
        status,
        start,
        end,
    }
}

/// Fills the sample store with the fake session 3f9a21 for the Session screen.
pub fn fill(sample: &mut Sample) {
    sample.session = Data {
        detail: Detail {
            id: "3f9a21".into(),
            project: "kanban-agent-kit".into(),
            status: Some(Status::Running),
            version: Some("2.1.181".into()),
            tokens: 3_180_000,
            cost: Some(CostCell::Pending),
            estimate: Some(2.41),
            agents: vec![
                agent("main", 1_600_000, Status::Running, 0.0, 1.0),
                agent("explorer", 620_000, Status::Running, 0.08, 1.0),
                agent("tester-writer", 410_000, Status::Done, 0.55, 0.94),
                agent("test-runner", 240_000, Status::Error, 0.91, 0.98),
                agent("advisor", 310_000, Status::Done, 0.66, 0.84),
            ],
            lines: Some((412, 97)),
            minutes: 70.0,
            events: vec![
                EventPill {
                    kind: EventKind::HookFailed,
                    label: "⚠ Hook failed: PostToolUse lint (exit 2)".into(),
                },
                EventPill {
                    kind: EventKind::Thinking,
                    label: "✦ Thinking 42m".into(),
                },
                EventPill {
                    kind: EventKind::Compact,
                    label: "⟳ Compact once".into(),
                },
            ],
        },
    };
}
