//! What the Projects screen shows, as numbers and words (the view model). `--sample` fills it with
//! the board's figures; real data fills the same struct from `kit-usage` (`screens::projects::real`),
//! so both go through one drawing path.

use super::Sample;

/// One checkout of a repository: its main folder or a git worktree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Worktree {
    /// `main` for the repository's own folder, else the worktree's folder name.
    pub name: String,
    /// The folder is gone; its history is kept and listed, marked "đã xóa".
    pub deleted: bool,
}

impl Worktree {
    /// A worktree with this name that is not deleted.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            deleted: false,
        }
    }
}

/// One repository card. Git worktrees of one repository are one project.
#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    /// The repository (its folder, or the transcripts folder when no `cwd` was recorded): what
    /// tells two repositories of the same name apart.
    pub key: String,
    /// The name Sessions filters by: the last folder of the repository.
    pub name: String,
    /// Total tokens of the project's sessions.
    pub tokens: u64,
    /// Cost in dollars, or None when no session of the project has a price.
    pub cost: Option<f64>,
    /// The cost comes (in part) from the price table, not from Claude Code.
    pub estimated: bool,
    /// Sessions of the project that have no price (the cost leaves them out).
    pub unpriced: usize,
    /// Number of sessions of the project, running ones included.
    pub sessions: usize,
    /// How many of the sessions are still running: their usage is not final yet.
    pub running: usize,
    /// Every checkout that ran a session, `main` first; empty when the repository has no worktree.
    pub worktrees: Vec<Worktree>,
    /// Every session ran in a throw-away place (shown only when the sandbox filter is off).
    pub sandbox: bool,
}

impl Project {
    /// A project with these figures: priced, not estimated, no worktrees.
    pub fn new(name: &str, tokens: u64, cost: f64, sessions: usize) -> Self {
        Self {
            key: name.to_string(),
            name: name.to_string(),
            tokens,
            cost: Some(cost),
            estimated: false,
            unpriced: 0,
            sessions,
            running: 0,
            worktrees: Vec::new(),
            sandbox: false,
        }
    }
}

/// What the Projects screen shows: its cards, the hidden sessions and a note.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    /// Most tokens first.
    pub projects: Vec<Project>,
    /// Sessions the sandbox filter hides (a card per sandbox-only project is hidden with them).
    pub hidden_sessions: usize,
    /// Why nothing could be read, in words (the screen shows it instead of the cards).
    pub note: Option<String>,
}

impl Data {
    /// Sum of the tokens of all projects on the screen.
    pub fn total_tokens(&self) -> u64 {
        self.projects.iter().map(|p| p.tokens).sum()
    }
    /// Sum of the sessions of all projects on the screen.
    pub fn total_sessions(&self) -> usize {
        self.projects.iter().map(|p| p.sessions).sum()
    }
}

/// The board's six cards: 24.6M tokens in 112 sessions, the first with three worktrees.
pub fn fill(sample: &mut Sample) {
    let mut first = Project::new("kanban-agent-kit", 12_800_000, 20.88, 58);
    first.worktrees = vec![
        Worktree::new("main"),
        Worktree::new("reverent-wright"),
        Worktree::new("cool-davinci"),
    ];
    sample.projects = Data {
        projects: vec![
            first,
            Project::new("api-gateway", 5_000_000, 7.45, 21),
            Project::new("ml-notebooks", 3_900_000, 6.02, 9),
            Project::new("docs-site", 1_600_000, 2.10, 14),
            Project::new("infra-terraform", 1_100_000, 1.64, 7),
            Project::new(
                "enterprise-analytics-data-pipeline-orchestration-and-reporting-service-for-the-finance-team",
                200_000,
                0.31,
                3,
            ),
        ],
        hidden_sessions: 0,
        note: None,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sample_adds_up_to_the_boards_summary_line() {
        let mut s = Sample::default();
        fill(&mut s);
        assert_eq!(s.projects.projects.len(), 6);
        assert_eq!(s.projects.total_sessions(), 112);
        assert_eq!(s.projects.total_tokens(), 24_600_000);
    }
}
