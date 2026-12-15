//! What the Live screen shows, as numbers and words (the view model). `--sample` fills it with the
//! board's figures; real data fills the same struct from the transcript being followed
//! (`screens::live`), so both go through one drawing path.

use super::Sample;

/// How a row of the agent list ends: running, done or failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentState {
    /// The agent is still writing.
    Running,
    /// The agent finished.
    Done,
    /// The agent ended with an error.
    Failed,
}

/// The colour of the dot of an event row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Lavender: something is going on (reading, thinking).
    Info,
    /// Mint: something finished well.
    Success,
    /// Coral: something failed.
    Danger,
    /// Butter: a notable moment (the context was compacted).
    Warning,
}

/// One row of the agent list.
#[derive(Clone, Debug, PartialEq)]
pub struct Agent {
    /// The agent's name, `main` or the subagent type.
    pub name: String,
    /// Running, done or failed.
    pub state: AgentState,
    /// Tokens of this agent alone.
    pub tokens: u64,
}

/// One row of the event stream.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    /// The time of day, `HH:MM:SS`.
    pub time: String,
    /// The colour of its dot.
    pub tone: Tone,
    /// What happened, in a sentence.
    pub text: String,
}

/// The session being followed, when there is one.
#[derive(Clone, Debug, PartialEq)]
pub struct Banner {
    /// The first six characters of the session id.
    pub short_id: String,
    /// The whole session id (what Session opens).
    pub id: String,
    /// The project (repository) name.
    pub project: String,
    /// The model that wrote most of the session, shortened.
    pub model: String,
    /// Tokens of the session so far.
    pub tokens: u64,
    /// The cost as the banner words it (`đang tính` while the session runs).
    pub cost: String,
    /// How long the session has lasted, as the banner words it (`1h 10m`).
    pub duration: String,
    /// Whether the session is still being written.
    pub running: bool,
}

/// Everything the Live screen shows.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Data {
    /// The session being followed; `None` shows the "no running session" card.
    pub banner: Option<Banner>,
    /// Its agents, the main one first.
    pub agents: Vec<Agent>,
    /// The latest events, newest first.
    pub events: Vec<Event>,
    /// A line about the follower (`restarted`, `transcript gone`), when it has something to say.
    pub notice: Option<String>,
}

/// A row of the agent list.
fn agent(name: &str, state: AgentState, tokens: u64) -> Agent {
    Agent {
        name: name.to_string(),
        state,
        tokens,
    }
}

/// A row of the event stream.
fn event(time: &str, tone: Tone, text: &str) -> Event {
    Event {
        time: time.to_string(),
        tone,
        text: text.to_string(),
    }
}

/// Add the board's Live figures to `sample`.
pub fn fill(sample: &mut Sample) {
    sample.live = Data {
        banner: Some(Banner {
            short_id: "3f9a21".into(),
            id: "3f9a21".into(),
            project: "kanban-agent-kit".into(),
            model: "opus-4".into(),
            tokens: 3_180_000,
            cost: "đang tính".into(),
            duration: "1h 10m".into(),
            running: true,
        }),
        agents: vec![
            agent("main", AgentState::Running, 1_600_000),
            agent("explorer", AgentState::Running, 620_000),
            agent("tester-writer", AgentState::Done, 410_000),
            agent("test-runner", AgentState::Failed, 240_000),
            agent("advisor", AgentState::Done, 310_000),
        ],
        events: vec![
            event(
                "06:42:18",
                Tone::Info,
                "explorer reading src/monitor/stream.ts",
            ),
            event("06:41:55", Tone::Info, "main thinking (42m total)"),
            event(
                "06:40:12",
                Tone::Danger,
                "test-runner hook PostToolUse lint failed (exit code 2)",
            ),
            event(
                "06:38:44",
                Tone::Success,
                "tester-writer wrote 4 unit tests",
            ),
            event("06:35:09", Tone::Warning, "main context compact once"),
            event(
                "06:31:20",
                Tone::Success,
                "advisor architecture review done",
            ),
        ],
        notice: None,
    };
}
