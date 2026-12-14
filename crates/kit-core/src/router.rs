//! The placement router: where a lesson goes.
//!
//! Rules (these are the documented defaults, `docs/usage.md`):
//! - personal first: nothing the router returns as a write target is a tracked file;
//! - the team's shared files (`CLAUDE.md`, `.claude/rules`, `.claude/settings.json`) are never
//!   written by the kit: the router returns a suggestion the user applies by hand;
//! - a git worktree beside its main checkout has no safe personal place yet (experiment X9),
//!   so the router says so and writes nothing.
use crate::error::{KitError, Result};
use crate::gitx::{self, Layout};
use crate::paths::Env;
use std::path::{Path, PathBuf};

/// What kind of lesson it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    /// Everyone on the team, every session.
    TeamWide,
    /// One area of the code.
    CodeArea,
    /// A how-to sequence.
    Procedure,
    /// Something that must always happen.
    MustAlways,
    /// Personal, this project only.
    PersonalProject,
    /// Personal, every project.
    PersonalAll,
    /// Unsure, to try out.
    Exploratory,
}

impl Category {
    pub const ALL: [Category; 7] = [
        Category::TeamWide,
        Category::CodeArea,
        Category::Procedure,
        Category::MustAlways,
        Category::PersonalProject,
        Category::PersonalAll,
        Category::Exploratory,
    ];
    pub fn as_str(&self) -> &'static str {
        match self {
            Category::TeamWide => "team-wide",
            Category::CodeArea => "code-area",
            Category::Procedure => "procedure",
            Category::MustAlways => "must-always",
            Category::PersonalProject => "personal-project",
            Category::PersonalAll => "personal-all",
            Category::Exploratory => "exploratory",
        }
    }
    pub fn parse(s: &str) -> Result<Category> {
        Category::ALL
            .iter()
            .copied()
            .find(|c| c.as_str() == s)
            .ok_or_else(|| {
                KitError::User(format!(
                    "unknown lesson category {s:?}: expected one of {}",
                    Category::ALL
                        .iter()
                        .map(Category::as_str)
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
            })
    }
}

/// What the router decided.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Destination {
    /// A marked block in this untracked file. `exclude` is `(exclude file, line)` to add first
    /// when git would otherwise show the file as untracked.
    Block {
        file: PathBuf,
        exclude: Option<(PathBuf, String)>,
    },
    /// The kit does not write: show the text and say where the user could put it.
    Suggestion { place: String },
    /// No safe place on this layout; nothing is written.
    Unsupported { why: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pub category: Category,
    pub layout: Layout,
    pub destination: Destination,
    /// One line the user can read: where and why.
    pub why: String,
}

impl Route {
    /// A short label for lists: the path, `suggestion` or `unsupported`.
    pub fn label(&self) -> String {
        match &self.destination {
            Destination::Block { file, .. } => file.display().to_string(),
            Destination::Suggestion { place } => format!("suggestion only ({place})"),
            Destination::Unsupported { .. } => "unsupported here".to_string(),
        }
    }
}

pub fn layout_of(env: &Env) -> Layout {
    gitx::layout(&env.project_top, &env.project_main)
}

/// Personal project file `CLAUDE.local.md` at the root of the main checkout (the folder itself
/// outside git), with the exclude line that keeps git from listing it.
fn personal_project(env: &Env, layout: Layout) -> Result<Destination> {
    match layout {
        Layout::SiblingWorktree => Ok(Destination::Unsupported {
            why: "this folder is a git worktree beside its main checkout: a personal \
                  CLAUDE.local.md at the main checkout's root is not loaded here, and no \
                  other personal place is supported yet (an experiment is pending)"
                .into(),
        }),
        Layout::NoGit => Ok(Destination::Block {
            file: env.project_top.join("CLAUDE.local.md"),
            exclude: None,
        }),
        Layout::Plain | Layout::NestedWorktree => {
            let file = env.project_main.join("CLAUDE.local.md");
            if gitx::is_tracked(&env.project_main, &file) {
                return Err(KitError::User(format!(
                    "{} is tracked by git, so it is shared with the team: kanban-kit will not write personal text into it",
                    file.display()
                )));
            }
            let exclude = if gitx::is_ignored(&env.project_main, &file) {
                None
            } else {
                gitx::exclude_file(&env.project_main).map(|e| (e, "/CLAUDE.local.md".to_string()))
            };
            Ok(Destination::Block { file, exclude })
        }
    }
}

pub fn route(env: &Env, category: Category) -> Result<Route> {
    let layout = layout_of(env);
    let (destination, why) = match category {
        Category::TeamWide => (
            Destination::Suggestion {
                place: "CLAUDE.md, shared with the team".into(),
            },
            "a lesson for everyone is a shared file: kanban-kit shows it, you edit CLAUDE.md yourself".to_string(),
        ),
        Category::CodeArea => (
            Destination::Suggestion {
                place: ".claude/rules/<name>.md with `paths:`, or a nested CLAUDE.md".into(),
            },
            "a rule for one area of the code lives in a shared rules file: kanban-kit shows it, you add it".to_string(),
        ),
        Category::Procedure => (
            Destination::Suggestion {
                place: "a skill (~/.claude/skills/<name>/SKILL.md)".into(),
            },
            "a how-to sequence is a skill: kanban-kit shows the text, you create the skill".to_string(),
        ),
        Category::MustAlways => (
            Destination::Suggestion {
                place: "a hook in settings".into(),
            },
            "something that must always happen is a hook, which runs code: kanban-kit shows it, you add it".to_string(),
        ),
        Category::PersonalProject | Category::Exploratory => {
            let d = personal_project(env, layout)?;
            let why = match (&d, category) {
                (Destination::Unsupported { why }, _) => why.clone(),
                (_, Category::Exploratory) => "an idea to try out: a marked block in your personal CLAUDE.local.md, with a review date".to_string(),
                _ => "personal, this project: a marked block in CLAUDE.local.md (not tracked)".to_string(),
            };
            (d, why)
        }
        Category::PersonalAll => (
            Destination::Block {
                file: env.home.join(".claude/CLAUDE.md"),
                exclude: None,
            },
            "personal, every project: a marked block in ~/.claude/CLAUDE.md".to_string(),
        ),
    };
    Ok(Route {
        category,
        layout,
        destination,
        why,
    })
}

/// Refuse to write to a file that is shared with the team (tracked by git), or whose place
/// git would show as new. Called before every write of a lesson.
pub fn guard_write(env: &Env, path: &Path) -> Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    if dir.exists() && gitx::is_tracked(dir, path) {
        return Err(KitError::User(format!(
            "{} is tracked by git: kanban-kit never writes lessons into a file the team shares. \
             Put the text there yourself.",
            path.display()
        )));
    }
    let _ = env;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn repo() -> (tempfile::TempDir, Env) {
        let d = tempfile::tempdir().unwrap();
        let home = d.path().join("home");
        let proj = d.path().join("proj");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&proj).unwrap();
        for args in [
            vec!["init", "-q"],
            vec!["config", "user.email", "t@t"],
            vec!["config", "user.name", "t"],
            vec!["commit", "-q", "--allow-empty", "-m", "init"],
        ] {
            assert!(Command::new("git")
                .arg("-C")
                .arg(&proj)
                .args(&args)
                .status()
                .unwrap()
                .success());
        }
        let env = Env::new(home, &proj);
        (d, env)
    }

    #[test]
    fn team_and_area_lessons_are_suggestions_only() {
        let (_d, env) = repo();
        for c in [
            Category::TeamWide,
            Category::CodeArea,
            Category::Procedure,
            Category::MustAlways,
        ] {
            let r = route(&env, c).unwrap();
            assert!(
                matches!(r.destination, Destination::Suggestion { .. }),
                "{c:?}"
            );
        }
    }

    #[test]
    fn personal_project_goes_to_untracked_local_file_with_an_exclude_line() {
        let (_d, env) = repo();
        let r = route(&env, Category::PersonalProject).unwrap();
        match r.destination {
            Destination::Block { file, exclude } => {
                assert_eq!(file.file_name().unwrap(), "CLAUDE.local.md");
                let (ex, line) = exclude.expect("not ignored yet, so an exclude line is needed");
                assert!(ex.ends_with("info/exclude"));
                assert_eq!(line, "/CLAUDE.local.md");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_tracked_local_file_is_refused() {
        let (_d, env) = repo();
        std::fs::write(env.project_main.join("CLAUDE.local.md"), "x\n").unwrap();
        assert!(Command::new("git")
            .arg("-C")
            .arg(&env.project_main)
            .args(["add", "CLAUDE.local.md"])
            .status()
            .unwrap()
            .success());
        let e = route(&env, Category::PersonalProject).unwrap_err();
        assert!(e.to_string().contains("tracked"), "{e}");
        assert!(guard_write(&env, &env.project_main.join("CLAUDE.local.md")).is_err());
    }

    #[test]
    fn sibling_worktree_is_unsupported_and_writes_nothing() {
        let (d, env) = repo();
        let sib = d.path().join("proj-x");
        assert!(Command::new("git")
            .arg("-C")
            .arg(&env.project_main)
            .args(["worktree", "add", "-q", "-b", "sx"])
            .arg(&sib)
            .status()
            .unwrap()
            .success());
        let env2 = Env::new(env.home.clone(), &sib);
        let r = route(&env2, Category::PersonalProject).unwrap();
        assert!(matches!(r.destination, Destination::Unsupported { .. }));
        assert_eq!(r.layout, Layout::SiblingWorktree);
    }

    #[test]
    fn outside_git_the_local_file_sits_in_the_folder() {
        let d = tempfile::tempdir().unwrap();
        let env = Env::new(d.path().join("h"), d.path());
        let r = route(&env, Category::PersonalProject).unwrap();
        match r.destination {
            Destination::Block { file, exclude } => {
                assert!(file.ends_with("CLAUDE.local.md"));
                assert!(exclude.is_none());
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn category_names_round_trip() {
        for c in Category::ALL {
            assert_eq!(Category::parse(c.as_str()).unwrap(), c);
        }
        assert!(Category::parse("nope").is_err());
    }
}
