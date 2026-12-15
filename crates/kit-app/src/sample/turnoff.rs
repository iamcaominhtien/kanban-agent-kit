//! The data of the Turn off dialog (board `Turnoff`) and its `--sample` fixture: the preview the
//! command `kanban-kit disable <kind> <name> --json --dry-run` prints, for the first row of the
//! loaded screen. The real run fills the same `Preview`.

use super::Sample;

/// One file the command would change: its path and the unified diff, as the command prints them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileDiff {
    /// The path of the file, as the command prints it.
    pub path: String,
    /// The unified diff of the file, as the command prints it.
    pub diff: String,
}

/// The output of `kanban-kit disable ... --json`, as the dialog shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preview {
    /// Whether the command changes a file (or changed one, after the write).
    pub changed: bool,
    /// The files the command changes, one diff each.
    pub files: Vec<FileDiff>,
    /// The sentences the command prints for the user, such as a warning.
    pub notes: Vec<String>,
    /// Where the write kept a copy of the file (only after the write).
    pub backups: Vec<String>,
}

/// What the Turn off dialog shows under --sample: the preview and the folders it names.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    /// The preview of the item the dialog opens for under `--sample`.
    pub preview: Preview,
    /// The project folder the board names.
    pub project: String,
    /// The folder the backups go to, as the board writes it.
    pub backup_dir: String,
}

/// The non-breaking space that indents the lines of the board's diff.
const NB: &str = "\u{a0}";

/// The diff of the board, one line per entry of the board's dialog (the indent is non-breaking
/// spaces there; a context line starts with the diff's one space).
pub fn sample_diff() -> String {
    let nb = |n: usize| NB.repeat(n);
    [
        "--- a//Users/me/.claude.json".to_string(),
        "+++ b//Users/me/.claude.json".to_string(),
        "@@ -412,9 +412,7 @@".to_string(),
        format!(" {}\"/Users/me/coder/kanban-agent-kit\": {{", nb(4)),
        format!(" {}\"allowedTools\": [],", nb(6)),
        format!(" {}\"mcpContextUris\": [],", nb(6)),
        format!("-{}\"enabledMcpServers\": [", nb(5)),
        format!("-{}\"computer-use\"", nb(7)),
        format!("-{}],", nb(5)),
        format!("+{}\"enabledMcpServers\": [],", nb(5)),
        format!(" {}\"disabledMcpServers\": [],", nb(6)),
        format!(" {}\"hasTrustDialogAccepted\": true", nb(6)),
        format!(" {}}}", nb(4)),
    ]
    .join("\n")
        + "\n"
}

/// The data of the dialog under --sample: the board's own preview, for the first row.
pub fn sample_data() -> Data {
    Data {
        preview: Preview {
            changed: true,
            files: vec![FileDiff {
                path: "/Users/me/.claude.json".into(),
                diff: sample_diff(),
            }],
            notes: vec!["computer-use là MCP server mặc định tắt nên chỉ đổi được theo project. Với skill và plugin, hộp thoại này có thêm lựa chọn User hoặc Project.".into()],
            backups: vec![],
        },
        project: "/Users/me/coder/kanban-agent-kit".into(),
        backup_dir: "~/.claude/backups/kanban-kit/".into(),
    }
}

/// Puts the sample Turn off data into the sample set that the screens read under --sample.
pub fn fill(sample: &mut Sample) {
    sample.turnoff = sample_data();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sample_diff_has_the_13_lines_of_the_board() {
        assert_eq!(sample_diff().lines().count(), 13);
        assert!(sample_data().preview.changed);
    }
}
