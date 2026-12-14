//! Usage and cost data layer. Reads Claude Code transcripts (`~/.claude/projects/**/*.jsonl`)
//! and keeps aggregates only: ids, times, models, counts. It never keeps prompt text,
//! tool input or tool output.

pub mod ai;
pub mod index;
pub mod insights;
pub mod live;
pub mod loaded;
pub mod report;
pub mod runs;
pub mod transcript;

pub use report::NOT_PRICED;
pub use transcript::{CostState, ModelTotals, SessionAgg};

/// Write a file the user would miss (saved runs, paid AI labels): a temp file in the same folder,
/// then a rename, and the file it replaces is kept once as `<name>.bak` (an unreadable one is
/// loaded as empty, so the next save must not destroy it).
pub fn write_keeping_backup(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    if path.is_file() {
        let mut bak = path.as_os_str().to_owned();
        bak.push(".bak");
        std::fs::copy(path, bak)?;
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(tmp, path)
}
