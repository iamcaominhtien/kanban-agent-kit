//! The data of the loaded screen (board `Loaded`) and its `--sample` fixture. The real data
//! (`screens/loaded/data.rs`) fills the same `Data`, so the screen has one drawing path. The
//! numbers of the board are here as numbers: 3.4k is 3_400 tokens and the screen formats them the
//! way the board does.

use super::Sample;

/// One loaded item: a row of `kit_usage::loaded::loaded_vs_used`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    /// `mcp`, `skill`, `plugin`, `agent`, `connector`, `desktop` or `tool`.
    pub kind: String,
    /// The name of the item, as Claude Code and the board spell it.
    pub name: String,
    /// `user`, `project` or another place the item is defined in.
    pub scope: String,
    /// What the item adds to the start context; `None` when it was never measured.
    pub tokens: Option<u64>,
    /// Calls in the sessions read. 0 is a real zero: loaded and never called.
    pub used: u64,
    /// In how many sessions the item was loaded (the sessions read).
    pub sessions: usize,
    /// Another loaded item spells the same: the count is shared, so Turn off stays disabled.
    pub ambiguous: bool,
    /// `yes`, `experimental` or `no`: whether `kanban-kit disable` can switch it.
    pub controllable: String,
}

impl Row {
    /// Whether the item was loaded and never called in the sessions read.
    pub fn unused(&self) -> bool {
        self.used == 0
    }
}

/// The data of the loaded screen: its rows, the start context and the limit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    /// Every loaded item, one row each.
    pub rows: Vec<Row>,
    /// Why nothing could be read (a sentence for the user); `None` for an empty folder.
    pub note: Option<String>,
    /// The start context of the newest session, when one was recorded.
    pub start_tokens: Option<u64>,
    /// The start-context limit (`runs::DEFAULT_LIMIT` unless the owner set another).
    pub limit: u64,
    /// A session is running in the project the screen is for (the dialog says so).
    pub running: bool,
}

impl Data {
    /// The rows that were loaded and never called.
    pub fn unused(&self) -> Vec<&Row> {
        self.rows.iter().filter(|r| r.unused()).collect()
    }
    /// How many unused rows were never measured (their tokens are not in the total).
    pub fn unused_unmeasured(&self) -> usize {
        self.unused().iter().filter(|r| r.tokens.is_none()).count()
    }
    /// The tokens the unused rows add up to; `None` when none of them was measured (never 0).
    pub fn unused_tokens(&self) -> Option<u64> {
        let t: Vec<u64> = self.unused().iter().filter_map(|r| r.tokens).collect();
        (!t.is_empty()).then(|| t.iter().sum())
    }
}

/// Builds a sample row with the given numbers; it is measured and controllable.
fn row(kind: &str, name: &str, scope: &str, tokens: u64, used: u64, sessions: usize) -> Row {
    Row {
        kind: kind.into(),
        name: name.into(),
        scope: scope.into(),
        tokens: Some(tokens),
        used,
        sessions,
        ambiguous: false,
        controllable: "yes".into(),
    }
}

/// The 37 loaded items of the board: the nine unused ones it lists, and 28 used ones that live on
/// its All tab (their names are invented; no real configuration is copied).
pub fn sample_data() -> Data {
    let mut rows = vec![
        row("mcp", "computer-use", "project", 3_400, 0, 31),
        row("skill", "legacy-deploy-v1", "user", 1_200, 0, 112),
        row("plugin", "jira-sync-beta", "user", 900, 0, 112),
        row("skill", "old-changelog", "user", 300, 0, 112),
        row("skill", "tmp-notes", "user", 300, 0, 112),
        row("skill", "demo-recipe", "user", 200, 0, 112),
        row("skill", "stale-checklist", "user", 200, 0, 112),
        row("skill", "scratch-pad", "user", 200, 0, 112),
        row("skill", "old-readme-gen", "user", 200, 0, 112),
    ];
    let used: [(&str, &str, &str, u64, u64); 28] = [
        ("mcp", "kanban", "user", 2_100, 640),
        ("mcp", "github", "user", 1_800, 212),
        ("mcp", "postgres", "project", 1_100, 87),
        ("mcp", "browser", "user", 900, 54),
        ("plugin", "code-review", "user", 1_600, 41),
        ("plugin", "pdf-tools", "user", 700, 12),
        ("plugin", "design-kit", "user", 600, 9),
        ("plugin", "release-notes", "project", 500, 6),
        ("skill", "kk-ship", "user", 800, 58),
        ("skill", "kk-verify", "user", 500, 77),
        ("skill", "kk-delegate", "user", 450, 33),
        ("skill", "kk-breakdown", "user", 400, 12),
        ("skill", "kk-idea", "user", 350, 5),
        ("skill", "commit-style", "user", 300, 90),
        ("skill", "pr-template", "project", 250, 18),
        ("skill", "rust-lint", "project", 250, 44),
        ("skill", "test-scope", "user", 200, 61),
        ("skill", "docs-sync", "user", 200, 7),
        ("agent", "kk-advisor", "user", 400, 23),
        ("agent", "kk-explorer", "user", 380, 31),
        ("agent", "kk-test-runner", "user", 360, 47),
        ("agent", "kk-tester-writer", "user", 340, 9),
        ("agent", "kk-tester-execute", "user", 340, 11),
        ("agent", "Explore", "user", 300, 52),
        ("tool", "Bash", "user", 250, 3_100),
        ("tool", "Read", "user", 200, 2_400),
        ("tool", "Edit", "user", 200, 1_900),
        ("tool", "Grep", "user", 150, 1_300),
    ];
    for (k, n, s, t, u) in used {
        rows.push(row(k, n, s, t, u, 112));
    }
    Data {
        rows,
        note: None,
        start_tokens: Some(27_900),
        limit: 25_000,
        running: false,
    }
}

/// Puts the sample loaded data into the sample set that the screens read under --sample.
pub fn fill(sample: &mut Sample) {
    sample.loaded = sample_data();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sample_has_the_numbers_of_the_board() {
        let d = sample_data();
        assert_eq!(d.rows.len(), 37);
        assert_eq!(d.unused().len(), 9);
        assert_eq!(d.unused_tokens(), Some(6_900));
        assert_eq!(d.rows[0].name, "computer-use");
        assert_eq!(d.rows[0].tokens, Some(3_400));
    }
}
