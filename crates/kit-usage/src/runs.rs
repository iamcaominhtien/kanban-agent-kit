//! Start context per run: stored, compared, and flagged against a limit.
//! This limit is the start-context limit and has nothing to do with `kit-core::limits` (parallel subagents).

use serde::{Deserialize, Serialize};
use std::path::Path;

/// Start-context limit in tokens, used until the user sets another.
pub const DEFAULT_LIMIT: u64 = 25_000;

/// One part of a run's start context, such as a skill, with its tokens.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    /// What sort of piece it is, as the item kind.
    pub kind: String,
    /// Item name as the context report lists it, such as a skill or MCP server name.
    pub name: String,
    /// Tokens this piece takes in the start context.
    pub tokens: u64,
}

/// One stored measurement of the start context.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Run {
    /// Run number, counted from 1 in the order the runs were stored.
    pub id: u32,
    /// ISO time the run was stored.
    pub at: String,
    /// Short name of the run, as given when it was stored.
    pub label: String,
    /// Total start-context tokens of the run.
    pub tokens: u64,
    /// "measured" or "model", as `kit-core` reports it.
    pub method: String,
    /// Breakdown per item; empty when the run has none.
    #[serde(default)]
    pub pieces: Vec<Piece>,
}

/// The stored runs and the limit they are checked against.
#[derive(Debug, Serialize, Deserialize)]
pub struct RunStore {
    /// The start-context limit in tokens.
    pub limit: u64,
    /// The stored runs, in the order they were added.
    pub runs: Vec<Run>,
}

impl Default for RunStore {
    fn default() -> Self {
        RunStore {
            limit: DEFAULT_LIMIT,
            runs: Vec::new(),
        }
    }
}

/// A piece whose size differs between two runs.
#[derive(Debug, PartialEq, Serialize)]
pub struct Change {
    /// Item kind of the changed piece, copied from `Piece.kind` (skill, agent, MCP server ...).
    pub kind: String,
    /// Item name of the changed piece, copied from `Piece.name`; with kind it identifies the piece.
    pub name: String,
    /// Change in tokens from the first run to the second; negative when it shrank.
    pub delta: i64,
}

/// Two stored runs compared: the total and per-piece differences.
#[derive(Debug, PartialEq, Serialize)]
pub struct Comparison {
    /// Id of the first run.
    pub a: u32,
    /// Id of the second run.
    pub b: u32,
    /// Difference of the stored totals (the measured or modelled start context of each run).
    pub delta: i64,
    /// Sum of the per-item differences: what the changed items explain.
    /// None ("not recorded") when either run has no per-source breakdown.
    pub pieces_delta: Option<i64>,
    /// The piece whose size changed most, None when nothing changed.
    pub biggest: Option<Change>,
    /// Pieces whose tokens changed, largest first; empty when either run has no breakdown.
    pub changes: Vec<Change>,
}

/// Whether a run is over the limit, and by how much.
#[derive(Debug, PartialEq, Serialize)]
pub struct LimitState {
    /// True when the tokens are above the limit.
    pub over: bool,
    /// Tokens over the limit, 0 when under (shown as the word "under", never as a bare 0).
    pub by: u64,
}

impl RunStore {
    /// Reads the store at p, or an empty one; an unreadable file is kept aside.
    pub fn load(p: &Path) -> RunStore {
        crate::keep_unreadable(p, |b| serde_json::from_slice::<RunStore>(b).is_ok());
        std::fs::read(p)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    /// Writes the store to p, keeping a backup of the file it replaces.
    pub fn save(&self, p: &Path) -> std::io::Result<()> {
        crate::write_keeping_backup(
            p,
            &serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?,
        )
    }

    /// Stores a new run and returns its id.
    pub fn add(
        &mut self,
        at: &str,
        label: &str,
        tokens: u64,
        method: &str,
        pieces: Vec<Piece>,
    ) -> u32 {
        let id = self.runs.iter().map(|r| r.id).max().unwrap_or(0) + 1;
        self.runs.push(Run {
            id,
            at: at.into(),
            label: label.into(),
            tokens,
            method: method.into(),
            pieces,
        });
        id
    }

    /// A limit of 0 is refused: it would flag every run.
    pub fn set_limit(&mut self, limit: u64) -> Result<(), String> {
        if limit == 0 {
            return Err("The limit must be above 0 tokens.".into());
        }
        self.limit = limit;
        Ok(())
    }

    /// Checks a token count against the limit.
    pub fn limit_state(&self, tokens: u64) -> LimitState {
        LimitState {
            over: tokens > self.limit,
            by: tokens.saturating_sub(self.limit),
        }
    }

    /// Compares two stored runs by id; None when either id is unknown.
    pub fn compare(&self, a: u32, b: u32) -> Option<Comparison> {
        let ra = self.runs.iter().find(|r| r.id == a)?;
        let rb = self.runs.iter().find(|r| r.id == b)?;
        let mut names: Vec<(&str, &str)> = ra
            .pieces
            .iter()
            .chain(&rb.pieces)
            .map(|p| (p.kind.as_str(), p.name.as_str()))
            .collect();
        names.sort();
        names.dedup();
        let get = |r: &Run, k: &str, n: &str| {
            r.pieces
                .iter()
                .find(|p| p.kind == k && p.name == n)
                .map_or(0, |p| p.tokens as i64)
        };
        let have_pieces = !ra.pieces.is_empty() && !rb.pieces.is_empty();
        let mut changes: Vec<Change> = names
            .into_iter()
            .map(|(k, n)| Change {
                kind: k.into(),
                name: n.into(),
                delta: get(rb, k, n) - get(ra, k, n),
            })
            .filter(|c| have_pieces && c.delta != 0)
            .collect();
        changes.sort_by(|x, y| y.delta.abs().cmp(&x.delta.abs()).then(x.name.cmp(&y.name)));
        let biggest = changes.first().map(|c| Change {
            kind: c.kind.clone(),
            name: c.name.clone(),
            delta: c.delta,
        });
        let pieces_delta = (!ra.pieces.is_empty() && !rb.pieces.is_empty())
            .then(|| changes.iter().map(|c| c.delta).sum());
        Some(Comparison {
            a,
            b,
            delta: rb.tokens as i64 - ra.tokens as i64,
            pieces_delta,
            biggest,
            changes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(k: &str, n: &str, t: u64) -> Piece {
        Piece {
            kind: k.into(),
            name: n.into(),
            tokens: t,
        }
    }

    #[test]
    fn two_runs_compare_and_the_biggest_change_is_named() {
        let mut s = RunStore::default();
        let a = s.add(
            "2026-12-13T10:00:00Z",
            "A",
            21_400,
            "measured",
            vec![p("mcp", "kanban", 3_000), p("mcp", "computer-use", 100)],
        );
        let b = s.add(
            "2026-12-14T10:00:00Z",
            "B",
            27_900,
            "measured",
            vec![
                p("mcp", "kanban", 3_000),
                p("mcp", "computer-use", 3_500),
                p("skill", "x", 3_100),
            ],
        );
        let c = s.compare(a, b).unwrap();
        assert_eq!(c.delta, 6_500);
        assert_eq!(c.pieces_delta, Some(3_400 + 3_100));
        let big = c.biggest.unwrap();
        assert_eq!((big.name.as_str(), big.delta), ("computer-use", 3_400));
        assert_eq!(c.changes.len(), 2);
    }

    #[test]
    fn a_stored_run_without_pieces_still_loads() {
        let j =
            r#"{"limit":25000,"runs":[{"id":1,"at":"t","label":"A","tokens":5,"method":"model"}]}"#;
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("r.json");
        std::fs::write(&f, j).unwrap();
        assert_eq!(RunStore::load(&f).runs.len(), 1);
    }

    #[test]
    fn equal_runs_have_no_biggest_change_and_an_unknown_run_is_none() {
        let mut s = RunStore::default();
        let a = s.add("t", "A", 100, "model", vec![p("mcp", "k", 100)]);
        let b = s.add("t", "B", 100, "model", vec![p("mcp", "k", 100)]);
        let c = s.compare(a, b).unwrap();
        assert_eq!((c.delta, c.biggest), (0, None));
        assert!(s.compare(a, 99).is_none());
    }

    #[test]
    fn the_limit_flags_only_above_it_and_zero_is_refused() {
        let mut s = RunStore::default();
        assert_eq!(s.limit_state(25_000), LimitState { over: false, by: 0 });
        assert_eq!(
            s.limit_state(27_900),
            LimitState {
                over: true,
                by: 2_900
            }
        );
        assert!(s.set_limit(0).is_err());
        s.set_limit(30_000).unwrap();
        assert!(!s.limit_state(27_900).over);
    }

    #[test]
    fn the_store_round_trips_and_a_corrupt_file_gives_an_empty_store() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("runs.json");
        let mut s = RunStore::default();
        s.add("t", "A", 5, "model", vec![]);
        s.save(&f).unwrap();
        assert_eq!(RunStore::load(&f).runs.len(), 1);
        std::fs::write(&f, b"{ not json").unwrap();
        // saving over an unreadable file keeps it as .bak
        RunStore::default().save(&f).unwrap();
        assert_eq!(
            std::fs::read(f.with_extension("json.bak")).unwrap(),
            b"{ not json"
        );
        std::fs::write(&f, b"{ not json").unwrap();
        assert_eq!(RunStore::load(&f).runs.len(), 0);
        // loading it kept the unreadable bytes as .bad, and later saves never replace that copy
        let bad = f.with_extension("json.bad");
        assert_eq!(std::fs::read(&bad).unwrap(), b"{ not json");
        // meeting the same unreadable file again keeps no second copy
        RunStore::load(&f);
        RunStore::load(&f);
        assert!(!f.with_extension("json.bad1").exists());
        let mut s = RunStore::load(&f);
        s.add("t", "B", 6, "model", vec![]);
        s.save(&f).unwrap();
        s.save(&f).unwrap();
        assert_eq!(std::fs::read(&bad).unwrap(), b"{ not json");
    }
}
