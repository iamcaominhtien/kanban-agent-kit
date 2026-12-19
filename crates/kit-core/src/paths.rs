//! Where kanban-kit, Claude Code and Antigravity keep their files, from HOME and the working folder.
use crate::error::{KitError, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Which AI agent harness kanban-kit inspects and edits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Harness {
    /// Claude Code (`~/.claude/`, `.claude/`, `~/.claude.json`).
    #[default]
    Claude,
    /// Antigravity (`~/.gemini/config/`, `.agents/`, `~/.gemini/antigravity/`).
    Antigravity,
}

impl Harness {
    /// Short lowercase name of the harness (`claude` or `antigravity`).
    pub fn as_str(&self) -> &'static str {
        match self {
            Harness::Claude => "claude",
            Harness::Antigravity => "antigravity",
        }
    }
    /// Human-readable name of the harness (`Claude Code` or `Antigravity`).
    pub fn display_name(&self) -> &'static str {
        match self {
            Harness::Claude => "Claude Code",
            Harness::Antigravity => "Antigravity",
        }
    }
}

/// Where everything lives. HOME and cwd are injected so tests can sandbox.
#[derive(Clone, Debug)]
pub struct Env {
    /// The user's home folder; every user-level path starts here.
    pub home: PathBuf,
    /// Git toplevel of the cwd (the worktree), or the cwd itself.
    pub project_top: PathBuf,
    /// Main checkout root; same as `project_top` outside a linked worktree.
    pub project_main: PathBuf,
    /// Target agent harness (defaults to Claude Code).
    pub harness: Harness,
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
        Self::detect_for(Harness::Claude)
    }

    /// The environment of this process for a specific agent harness.
    pub fn detect_for(harness: Harness) -> Result<Env> {
        let home = home_dir().ok_or_else(|| {
            KitError::User(if cfg!(windows) {
                "neither HOME nor USERPROFILE is set".into()
            } else {
                "HOME is not set".into()
            })
        })?;
        let cwd = std::env::current_dir().map_err(|e| KitError::Io(e.to_string()))?;
        Ok(Env::with_harness(home, &cwd, harness))
    }

    /// Build the environment from a home folder and a working folder.
    pub fn new(home: PathBuf, cwd: &Path) -> Env {
        Self::with_harness(home, cwd, Harness::Claude)
    }

    /// Build the environment from a home folder, working folder and target harness.
    pub fn with_harness(home: PathBuf, cwd: &Path, harness: Harness) -> Env {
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
            harness,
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
    /// The kit's own state folder for this harness (manifest, jobs, inbox, usage index).
    pub fn kit_state_dir(&self) -> PathBuf {
        match self.harness {
            Harness::Claude => self.home.join(".claude/kanban-kit"),
            Harness::Antigravity => self.agy_config_dir().join("kanban-kit"),
        }
    }
    /// The kit's install manifest, which records the rules it owns.
    pub fn manifest(&self) -> PathBuf {
        self.kit_state_dir().join("manifest.json")
    }
    /// Folder where the kit keeps backups of the files it edits.
    pub fn backup_dir(&self) -> PathBuf {
        match self.harness {
            Harness::Claude => self.home.join(".claude/backups/kanban-kit"),
            Harness::Antigravity => self.agy_config_dir().join("backups/kanban-kit"),
        }
    }
    /// Key of this project in ~/.claude.json `projects`.
    pub fn project_key(&self) -> String {
        self.project_main.to_string_lossy().into_owned()
    }

    // ---- Antigravity paths -------------------------------------------------

    /// Antigravity user config directory (`~/.gemini/config`).
    pub fn agy_config_dir(&self) -> PathBuf {
        self.home.join(".gemini/config")
    }
    /// Antigravity user config file (`~/.gemini/config/config.json`).
    pub fn agy_config_json(&self) -> PathBuf {
        self.agy_config_dir().join("config.json")
    }
    /// Antigravity global MCP config (`~/.gemini/config/mcp_config.json`).
    pub fn agy_mcp_config(&self) -> PathBuf {
        self.agy_config_dir().join("mcp_config.json")
    }
    /// Antigravity cached lazy MCP tool listings (`~/.gemini/antigravity/mcp`).
    pub fn agy_mcp_cache_dir(&self) -> PathBuf {
        self.home.join(".gemini/antigravity/mcp")
    }
    /// Antigravity user hooks file (`~/.gemini/config/hooks.json`).
    pub fn agy_user_hooks(&self) -> PathBuf {
        self.agy_config_dir().join("hooks.json")
    }
    /// Antigravity project hooks file (`<project>/.agents/hooks.json`).
    pub fn agy_project_hooks(&self) -> PathBuf {
        self.agy_project_dir().join("hooks.json")
    }
    /// Antigravity user skills config (`~/.gemini/config/skills.json`).
    pub fn agy_user_skills_json(&self) -> PathBuf {
        self.agy_config_dir().join("skills.json")
    }
    /// Antigravity project skills config (`<project>/.agents/skills.json`).
    pub fn agy_project_skills_json(&self) -> PathBuf {
        self.agy_project_dir().join("skills.json")
    }
    /// Antigravity user plugins folder (`~/.gemini/config/plugins`).
    pub fn agy_user_plugins(&self) -> PathBuf {
        self.agy_config_dir().join("plugins")
    }
    /// Antigravity built-in plugins folder (`~/.gemini/antigravity/builtin/plugins`).
    pub fn agy_builtin_plugins(&self) -> PathBuf {
        self.home.join(".gemini/antigravity/builtin/plugins")
    }
    /// Antigravity primary project customization root (`<project>/.agents`).
    pub fn agy_project_dir(&self) -> PathBuf {
        self.project_top.join(".agents")
    }
    /// All Antigravity workspace customization roots that exist on disk (read-only discovery).
    pub fn agy_project_dirs(&self) -> Vec<PathBuf> {
        [".agents", ".agent", "_agents", "_agent"]
            .into_iter()
            .map(|d| self.project_top.join(d))
            .filter(|p| p.is_dir())
            .collect()
    }
    /// Antigravity project plugins folder (`<project>/.agents/plugins`).
    pub fn agy_project_plugins(&self) -> PathBuf {
        self.agy_project_dir().join("plugins")
    }
    /// Antigravity user skills folder (`~/.gemini/config/skills`).
    pub fn agy_user_skills(&self) -> PathBuf {
        self.agy_config_dir().join("skills")
    }
    /// Stash folder for disabled standalone Antigravity user skills.
    pub fn agy_disabled_skills(&self) -> PathBuf {
        self.agy_config_dir().join("kanban-kit/disabled-skills")
    }
    /// Alternate user skills folder (`~/.agents/skills`).
    pub fn agy_alt_user_skills(&self) -> PathBuf {
        self.home.join(".agents/skills")
    }
    /// Antigravity user agents folder (`~/.gemini/config/agents`).
    pub fn agy_user_agents(&self) -> PathBuf {
        self.agy_config_dir().join("agents")
    }
    /// Antigravity user rules folder (`~/.gemini/config/rules`).
    pub fn agy_user_rules(&self) -> PathBuf {
        self.agy_config_dir().join("rules")
    }
    /// Antigravity user memory file (`~/.gemini/GEMINI.md`).
    pub fn agy_user_gemini_md(&self) -> PathBuf {
        self.home.join(".gemini/GEMINI.md")
    }
    /// Antigravity conversation brain directory (`~/.gemini/antigravity/brain`).
    pub fn agy_brain_dir(&self) -> PathBuf {
        self.home.join(".gemini/antigravity/brain")
    }
    /// Antigravity conversation summaries SQLite database.
    pub fn agy_summaries_db(&self) -> PathBuf {
        self.home
            .join(".gemini/antigravity/conversation_summaries.db")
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
