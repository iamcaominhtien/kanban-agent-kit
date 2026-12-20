//! Usage and cost data layer. Reads Claude Code transcripts (`~/.claude/projects/**/*.jsonl`)
//! and keeps aggregates only: ids, times, models, counts. It never keeps prompt text,
//! tool input or tool output.

pub mod ai;
pub mod antigravity;
pub mod index;
pub mod insights;
pub mod live;
pub mod loaded;
pub mod report;
pub mod runs;
pub mod session_log;
pub mod session_view;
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

/// A saved file that exists but cannot be read is kept once as `<name>.bad` before the next save
/// replaces it (`write_keeping_backup` keeps only the last good copy as `.bak`). An existing
/// `.bad` is never overwritten: the next copy is `.bad1`, `.bad2`, ...
pub fn keep_unreadable(path: &std::path::Path, is_readable: impl Fn(&[u8]) -> bool) {
    let Ok(bytes) = std::fs::read(path) else {
        return;
    };
    if is_readable(&bytes) {
        return;
    }
    // the first unreadable copy is `.bad`; a different one gets the next number; the same bytes
    // are not kept twice (a read-only command may meet the same file on every run)
    for n in 0..100 {
        let mut name = path.as_os_str().to_owned();
        name.push(if n == 0 {
            ".bad".to_string()
        } else {
            format!(".bad{n}")
        });
        let bad = std::path::PathBuf::from(name);
        match std::fs::read(&bad) {
            Ok(old) if old == bytes => return,
            Ok(_) => continue,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let _ = std::fs::write(bad, bytes);
                return;
            }
            Err(_) => continue, // exists but cannot be read: never overwrite it
        }
    }
}
