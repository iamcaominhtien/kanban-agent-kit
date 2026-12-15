//! The data of the Start context screen (board `Context`) and its `--sample` fixture. The real
//! data (`screens/context/data.rs`) fills the same `Data` from the run store of `kit-usage`, so the
//! screen has one drawing path. The numbers of the board are here as numbers: 21.4k is 21_400
//! tokens and the screen formats them the way the board does.

use super::Sample;

/// One part of a stored run, the same as `kit_usage::runs::Piece`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Piece {
    /// The item kind: `mcp`, `skill`, `plugin`, `agent`, `tool`, or `claude_md`.
    pub kind: String,
    /// The item name as the context report lists it.
    pub name: String,
    /// What the piece takes in the start context.
    pub tokens: u64,
}

/// One stored run, the same as `kit_usage::runs::Run` (the method is not drawn).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    /// The run number, counted from 1.
    pub id: u32,
    /// The ISO time the run was stored.
    pub at: String,
    /// The short name given when it was stored.
    pub label: String,
    /// The start context of the run in tokens.
    pub tokens: u64,
    /// The parts of the run; empty for a run stored by an older version.
    pub pieces: Vec<Piece>,
}

/// The data of the Start context screen: the stored runs and the limit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    /// The stored runs, oldest first.
    pub runs: Vec<Run>,
    /// The start-context limit in tokens (never 0).
    pub limit: u64,
    /// Why the store could not be read (a sentence for the user); `None` when it was read.
    pub note: Option<String>,
}

impl Data {
    /// The run with this id.
    pub fn run(&self, id: u32) -> Option<&Run> {
        self.runs.iter().find(|r| r.id == id)
    }
    /// The run store of `kit-usage` with these runs and this limit, to compare and check limits
    /// with the functions the CLI uses.
    pub fn store(&self) -> kit_usage::runs::RunStore {
        kit_usage::runs::RunStore {
            limit: self.limit,
            runs: self
                .runs
                .iter()
                .map(|r| kit_usage::runs::Run {
                    id: r.id,
                    at: r.at.clone(),
                    label: r.label.clone(),
                    tokens: r.tokens,
                    method: "measured".into(),
                    pieces: r
                        .pieces
                        .iter()
                        .map(|p| kit_usage::runs::Piece {
                            kind: p.kind.clone(),
                            name: p.name.clone(),
                            tokens: p.tokens,
                        })
                        .collect(),
                })
                .collect(),
        }
    }
    /// The ids the pickers show first: the newest run as B and the one before it as A. With one
    /// run only A is set.
    pub fn default_pair(&self) -> (Option<u32>, Option<u32>) {
        match self.runs.len() {
            0 => (None, None),
            1 => (Some(self.runs[0].id), None),
            n => (Some(self.runs[n - 2].id), Some(self.runs[n - 1].id)),
        }
    }
}

/// One sample piece.
fn piece(kind: &str, name: &str, tokens: u64) -> Piece {
    Piece {
        kind: kind.into(),
        name: name.into(),
        tokens,
    }
}

/// The two runs of the board. A is 21.4k: CLAUDE.md 4.1k, skills 5.8k, MCP servers 3.3k and the
/// rest (8.2k) is the system prompt. B is 27.9k: the same, with two MCP servers added, so MCP is
/// 9.8k (+6.5k) and `computer-use` (+3.4k) is the biggest change. Names are invented. The
/// `claude_md` piece is the board's: `kit-core` does not write that kind yet, so a real run shows
/// CLAUDE.md as "not recorded" and its tokens are inside the system share.
pub fn sample_data() -> Data {
    let common = |mcp: Vec<Piece>| {
        let mut v = vec![
            piece("claude_md", "CLAUDE.md", 4_100),
            piece("skill", "kk-ship", 2_000),
            piece("skill", "kk-verify", 1_800),
            piece("skill", "commit-style", 2_000),
        ];
        v.extend(mcp);
        v
    };
    Data {
        runs: vec![
            Run {
                id: 1,
                at: "2026-12-12T09:00:00Z".into(),
                label: "Run 1".into(),
                tokens: 21_400,
                pieces: common(vec![
                    piece("mcp", "kanban", 2_100),
                    piece("mcp", "github", 1_200),
                ]),
            },
            Run {
                id: 2,
                at: "2026-12-13T09:00:00Z".into(),
                label: "Run 2".into(),
                tokens: 27_900,
                pieces: common(vec![
                    piece("mcp", "kanban", 2_100),
                    piece("mcp", "github", 1_200),
                    piece("mcp", "computer-use", 3_400),
                    piece("mcp", "postgres", 3_100),
                ]),
            },
        ],
        limit: 25_000,
        note: None,
    }
}

/// Puts the sample data into the sample set that the screens read under --sample.
pub fn fill(sample: &mut Sample) {
    sample.context = sample_data();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sample_has_the_numbers_of_the_board() {
        let d = sample_data();
        assert_eq!(
            (d.runs[0].tokens, d.runs[1].tokens, d.limit),
            (21_400, 27_900, 25_000)
        );
        let c = d.store().compare(1, 2).unwrap();
        assert_eq!(c.delta, 6_500);
        assert_eq!(c.pieces_delta, Some(6_500));
        let b = c.biggest.unwrap();
        assert_eq!((b.name.as_str(), b.delta), ("computer-use", 3_400));
        assert_eq!(d.default_pair(), (Some(1), Some(2)));
    }
}
