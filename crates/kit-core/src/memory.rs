//! The memory files Claude Code reads at the start of a session (CLAUDE.md and friends),
//! shown read-only. kanban-kit never writes them: they are yours.
use crate::estimate;
use crate::paths::Env;
use std::path::PathBuf;

/// Above this many lines the file is called long (Claude Code's own advice is under 200).
pub const LONG_LINES: usize = 200;

#[derive(Clone, Debug, PartialEq)]
pub struct MemFile {
    pub path: PathBuf,
    /// Where it applies: user, project, local.
    pub scope: &'static str,
    pub lines: usize,
    pub chars: usize,
    /// Estimate (characters / 3.18), not a measured count.
    pub est_tokens: u64,
    pub long: bool,
    /// For a file Claude Code does not read by itself.
    pub note: Option<&'static str>,
}

pub fn files(env: &Env) -> Vec<MemFile> {
    let cands: [(PathBuf, &'static str, Option<&'static str>); 5] = [
        (env.home.join(".claude/CLAUDE.md"), "user", None),
        (env.project_top.join("CLAUDE.md"), "project", None),
        (env.project_top.join(".claude/CLAUDE.md"), "project", None),
        (env.project_top.join("CLAUDE.local.md"), "local", None),
        (
            env.project_top.join("AGENTS.md"),
            "project",
            Some("not read by Claude Code unless a CLAUDE.md imports it with @AGENTS.md"),
        ),
    ];
    let mut out = Vec::new();
    for (path, scope, note) in cands {
        // A symlink or a huge file is still just shown; nothing here ever writes.
        let Ok(text) = estimate::read_bounded(&path, 4_000_000) else {
            continue;
        };
        let chars = text.chars().count();
        let lines = text.lines().count();
        out.push(MemFile {
            path,
            scope,
            lines,
            chars,
            est_tokens: estimate::tokens(chars),
            long: lines > LONG_LINES,
            note,
        });
    }
    out
}
