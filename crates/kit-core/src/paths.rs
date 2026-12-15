//! Where kanban-kit and Claude Code keep their files, from HOME and the working folder.
use crate::error::{KitError, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Where everything lives. HOME and cwd are injected so tests can sandbox.
#[derive(Clone, Debug)]
pub struct Env {
    /// The user's home folder; every user-level path starts here.
    pub home: PathBuf,
    /// Git toplevel of the cwd (the worktree), or the cwd itself.
    pub project_top: PathBuf,
    /// Main checkout root; same as `project_top` outside a linked worktree.
    pub project_main: PathBuf,
}

/// Run `git` in `cwd` and return its trimmed output as a path, or None when it fails.
fn git(cwd: &Path, args: &[&str]) -> Option<PathBuf> {
    let out = Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(args)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8(out.stdout).ok()?;
    let s = s.trim();
    (!s.is_empty()).then(|| PathBuf::from(s))
}

impl Env {
    /// The environment of this process: the home folder and the current folder's project.
    pub fn detect() -> Result<Env> {
        let home = home_dir().ok_or_else(|| {
            KitError::User(if cfg!(windows) {
                "neither HOME nor USERPROFILE is set".into()
            } else {
                "HOME is not set".into()
            })
        })?;
        let cwd = std::env::current_dir().map_err(|e| KitError::Io(e.to_string()))?;
        Ok(Env::new(home, &cwd))
    }

    /// Build the environment from a home folder and a working folder.
    pub fn new(home: PathBuf, cwd: &Path) -> Env {
        let cwd = cwd.canonicalize().unwrap_or_else(|_| cwd.to_path_buf());
        let top = git(&cwd, &["rev-parse", "--show-toplevel"])
            .and_then(|p| p.canonicalize().ok())
            .unwrap_or_else(|| cwd.clone());
        let main = git(
            &cwd,
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        )
        .and_then(|p| p.canonicalize().ok())
        .and_then(|common| {
            if common.file_name().map(|n| n == ".git").unwrap_or(false) {
                common.parent().map(Path::to_path_buf)
            } else {
                None
            }
        })
        .unwrap_or_else(|| top.clone());
        Env {
            home,
            project_top: top,
            project_main: main,
        }
    }

    /// A linked git worktree whose main checkout is gone: git then answers nothing and the
    /// project would silently become the worktree folder. Returns the dangling `gitdir`.
    pub fn broken_worktree(&self) -> Option<PathBuf> {
        for dir in self.project_top.ancestors() {
            let dot = dir.join(".git");
            if dot.is_file() {
                let text = std::fs::read_to_string(&dot).ok()?;
                let target = PathBuf::from(text.trim().strip_prefix("gitdir:")?.trim());
                let target = if target.is_absolute() {
                    target
                } else {
                    dir.join(target)
                };
                return (!target.exists()).then_some(target);
            }
        }
        None
    }

    /// The user's settings file, ~/.claude/settings.json.
    pub fn user_settings(&self) -> PathBuf {
        self.home.join(".claude/settings.json")
    }
    /// Claude Code's own state file, ~/.claude.json.
    pub fn claude_json(&self) -> PathBuf {
        self.home.join(".claude.json")
    }
    /// The project's local settings file, in the main checkout.
    pub fn local_settings(&self) -> PathBuf {
        self.project_main.join(".claude/settings.local.json")
    }
    /// The project's shared settings file, at the top of this worktree.
    pub fn shared_settings(&self) -> PathBuf {
        self.project_top.join(".claude/settings.json")
    }
    /// The project's .mcp.json file of MCP servers.
    pub fn mcp_json(&self) -> PathBuf {
        self.project_top.join(".mcp.json")
    }
    /// The user's skills folder.
    pub fn user_skills(&self) -> PathBuf {
        self.home.join(".claude/skills")
    }
    /// The project's skills folder.
    pub fn project_skills(&self) -> PathBuf {
        self.project_top.join(".claude/skills")
    }
    /// The user's agents folder.
    pub fn user_agents(&self) -> PathBuf {
        self.home.join(".claude/agents")
    }
    /// The project's agents folder.
    pub fn project_agents(&self) -> PathBuf {
        self.project_top.join(".claude/agents")
    }
    /// The user's rules folder.
    pub fn user_rules(&self) -> PathBuf {
        self.home.join(".claude/rules")
    }
    /// The project's rules folder.
    pub fn project_rules(&self) -> PathBuf {
        self.project_top.join(".claude/rules")
    }
    /// The plugin registry file, installed_plugins.json.
    pub fn installed_plugins(&self) -> PathBuf {
        self.home.join(".claude/plugins/installed_plugins.json")
    }
    /// The kit's install manifest, which records the rules it owns.
    pub fn manifest(&self) -> PathBuf {
        self.home.join(".claude/kanban-kit/manifest.json")
    }
    /// Folder where the kit keeps backups of the files it edits.
    pub fn backup_dir(&self) -> PathBuf {
        self.home.join(".claude/backups/kanban-kit")
    }
    /// Key of this project in ~/.claude.json `projects`.
    pub fn project_key(&self) -> String {
        self.project_main.to_string_lossy().into_owned()
    }
}

/// The user's home folder: `HOME`, and on Windows `USERPROFILE` when `HOME` is not set.
pub fn home_dir() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty());
    var("HOME")
        .or_else(|| {
            if cfg!(windows) {
                var("USERPROFILE")
            } else {
                None
            }
        })
        .map(PathBuf::from)
}

/// File name of the kanban-kit binary on this system.
pub const BIN_NAME: &str = if cfg!(windows) {
    "kanban-kit.exe"
} else {
    "kanban-kit"
};

/// A path as it is written into a shell command or a skill: on Windows without the `\\?\` prefix
/// and with forward slashes, which Git Bash and the Windows shells all take.
pub fn for_shell(p: &Path) -> String {
    let s = p.to_string_lossy().into_owned();
    if cfg!(windows) {
        s.trim_start_matches(r"\\?\").replace('\\', "/")
    } else {
        s
    }
}
