//! Small git helpers for setups and jobs: where a project sits in git (plain checkout, nested
//! worktree, sibling worktree, no repository), whether a path is tracked or ignored, where git
//! reads its hooks and its exclude file from.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// How the project folder relates to git.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// The main checkout of a repository.
    Plain,
    /// A linked worktree that lives inside the main checkout (`<repo>/.claude/worktrees/x`).
    NestedWorktree,
    /// A linked worktree beside the main checkout (`../repo-x`; `.git` is a file there).
    SiblingWorktree,
    /// Not inside a git repository.
    NoGit,
}

impl Layout {
    /// The layout's name as shown to the user, such as plain checkout.
    pub fn as_str(&self) -> &'static str {
        match self {
            Layout::Plain => "plain checkout",
            Layout::NestedWorktree => "nested worktree",
            Layout::SiblingWorktree => "sibling worktree",
            Layout::NoGit => "not a git repository",
        }
    }
}

/// Run git in `cwd`, return trimmed stdout on success.
pub fn git(cwd: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Runs git in cwd with no output shown; true when it succeeds.
fn git_ok(cwd: &Path, args: &[&str]) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// The canonical form of a path, or the path itself when it cannot be resolved.
fn canon(p: &Path) -> PathBuf {
    p.canonicalize().unwrap_or_else(|_| p.to_path_buf())
}

/// Layout of the project that `top` (a git toplevel or plain folder) and `main` (main checkout
/// root) describe, see `paths::Env`.
pub fn layout(top: &Path, main: &Path) -> Layout {
    if git(top, &["rev-parse", "--git-dir"]).is_none() {
        return Layout::NoGit;
    }
    let (top, main) = (canon(top), canon(main));
    if top == main {
        return Layout::Plain;
    }
    if top.starts_with(&main) {
        Layout::NestedWorktree
    } else {
        Layout::SiblingWorktree
    }
}

/// Absolute path git uses for `rel` inside the git directory (`hooks`, `info/exclude`). For a
/// linked worktree the common directory is used for both, because that is what git reads.
pub fn git_path(cwd: &Path, rel: &str) -> Option<PathBuf> {
    git(
        cwd,
        &["rev-parse", "--path-format=absolute", "--git-path", rel],
    )
    .map(PathBuf::from)
}

/// The exclude file git reads for this repository (shared by all its worktrees).
pub fn exclude_file(cwd: &Path) -> Option<PathBuf> {
    let common = git(
        cwd,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )?;
    Some(PathBuf::from(common).join("info/exclude"))
}

/// Is `path` tracked by git (committed or staged)?
pub fn is_tracked(cwd: &Path, path: &Path) -> bool {
    git_ok(
        cwd,
        &["ls-files", "--error-unmatch", "--", &path.to_string_lossy()],
    )
}

/// A folder that has a `.git` which git cannot read (a "dubious ownership" refusal, a damaged
/// repository): the answer to "is this file tracked?" would be a silent "no". Returns the reason.
pub fn unreadable_repo(cwd: &Path) -> Option<String> {
    let mut dir = Some(cwd);
    while let Some(d) = dir {
        if d.join(".git").exists() {
            let out = Command::new("git")
                .arg("-C")
                .arg(d)
                .args(["rev-parse", "--git-dir"])
                .stdin(Stdio::null())
                .output()
                .ok()?;
            return (!out.status.success())
                .then(|| String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        dir = d.parent();
    }
    None
}

/// Is `path` ignored by git (a `.gitignore`, the exclude file or the global ignore)?
pub fn is_ignored(cwd: &Path, path: &Path) -> bool {
    git_ok(cwd, &["check-ignore", "-q", "--", &path.to_string_lossy()])
}

/// Where git looks for hooks: `core.hooksPath` when set, else `<git-common-dir>/hooks`.
/// Second value: whether that folder is inside the work tree and holds tracked files (a hook
/// folder the team shares, such as `.githooks` or `.husky`).
pub struct HooksDir {
    /// Folder where git looks for hooks.
    pub dir: PathBuf,
    /// True when core.hooksPath moves the hooks away from the git folder.
    pub redirected: bool,
    /// True when that folder holds tracked files, so the team shares it.
    pub tracked: bool,
}

/// Where git reads hooks for the repository at cwd, or None outside a repository.
pub fn hooks_dir(cwd: &Path) -> Option<HooksDir> {
    let top = PathBuf::from(git(cwd, &["rev-parse", "--show-toplevel"])?);
    if let Some(cfg) = git(cwd, &["config", "--get", "core.hooksPath"]).filter(|s| !s.is_empty()) {
        let mut p = PathBuf::from(&cfg);
        if let Some(rest) = cfg.strip_prefix("~/") {
            if let Some(h) = crate::paths::home_dir() {
                p = h.join(rest);
            }
        }
        let dir = if p.is_absolute() { p } else { top.join(p) };
        let tracked = dir.is_dir()
            && git(cwd, &["ls-files", "--", &dir.to_string_lossy()])
                .map(|s| !s.is_empty())
                .unwrap_or(false);
        return Some(HooksDir {
            dir,
            redirected: true,
            tracked,
        });
    }
    let common = git(
        cwd,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )?;
    Some(HooksDir {
        dir: PathBuf::from(common).join("hooks"),
        redirected: false,
        tracked: false,
    })
}

/// Names of the remotes of the repository at `cwd` (empty when none).
pub fn remotes(cwd: &Path) -> Vec<String> {
    git(cwd, &["remote"])
        .map(|s| {
            s.lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// HEAD commit id, or None when the repository has no commit yet.
pub fn head(cwd: &Path) -> Option<String> {
    git(cwd, &["rev-parse", "--verify", "-q", "HEAD"])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn init(p: &Path) {
        for args in [
            vec!["init", "-q"],
            vec!["config", "user.email", "t@t"],
            vec!["config", "user.name", "t"],
            vec!["commit", "-q", "--allow-empty", "-m", "init"],
        ] {
            assert!(Command::new("git")
                .arg("-C")
                .arg(p)
                .args(&args)
                .status()
                .unwrap()
                .success());
        }
    }

    #[test]
    fn layout_of_plain_nested_sibling_and_no_git() {
        let d = tempfile::tempdir().unwrap();
        let repo = d.path().join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        init(&repo);
        assert_eq!(layout(&repo, &repo), Layout::Plain);
        let nested = repo.join(".claude/worktrees/x");
        let st = Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(["worktree", "add", "-q", "-b", "nx"])
            .arg(&nested)
            .status()
            .unwrap();
        assert!(st.success());
        assert_eq!(layout(&nested, &repo), Layout::NestedWorktree);
        let sib = d.path().join("repo-x");
        let st = Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(["worktree", "add", "-q", "-b", "sx"])
            .arg(&sib)
            .status()
            .unwrap();
        assert!(st.success());
        assert_eq!(layout(&sib, &repo), Layout::SiblingWorktree);
        let plain = d.path().join("plain");
        std::fs::create_dir_all(&plain).unwrap();
        assert_eq!(layout(&plain, &plain), Layout::NoGit);
    }

    #[test]
    fn exclude_file_is_shared_by_a_worktree() {
        let d = tempfile::tempdir().unwrap();
        let repo = d.path().join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        init(&repo);
        let sib = d.path().join("repo-x");
        assert!(Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(["worktree", "add", "-q", "-b", "sx"])
            .arg(&sib)
            .status()
            .unwrap()
            .success());
        let a = exclude_file(&repo).unwrap();
        let b = exclude_file(&sib).unwrap();
        assert_eq!(canon(a.parent().unwrap()), canon(b.parent().unwrap()));
    }
}
