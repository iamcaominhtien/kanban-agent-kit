//! The placement router: where a lesson goes.
//!
//! Rules (these are the documented defaults, `docs/usage.md`):
//! - personal first: nothing the router returns as a write target is a tracked file;
//! - the team's shared files (`CLAUDE.md`, `.claude/rules`, `.claude/settings.json`) are never
//!   written by the kit: a lesson for the whole team is a suggestion the user applies by hand;
//! - every other category is personal and untracked: a marked block in `CLAUDE.local.md` of the
//!   project (or of one folder of it, for a code area) or in `~/.claude/CLAUDE.md`;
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
    /// Every category, in declaration order.
    pub const ALL: [Category; 7] = [
        Category::TeamWide,
        Category::CodeArea,
        Category::Procedure,
        Category::MustAlways,
        Category::PersonalProject,
        Category::PersonalAll,
        Category::Exploratory,
    ];
    /// The category's name as text, such as `team-wide`.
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
    /// Reads a category from its name; an unknown name is an error that lists them.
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
        /// The file the marked block is written into.
        file: PathBuf,
        /// The exclude file and the line to add to it, when git would show the file as new.
        exclude: Option<(PathBuf, String)>,
    },
    /// The kit does not write: show the text and say where the user could put it.
    // The fields are named in the variant's doc; a doc line on each would force a line break.
    #[allow(missing_docs)]
    Suggestion { place: String },
    /// No safe place on this layout; nothing is written.
    // The fields are named in the variant's doc; a doc line on each would force a line break.
    #[allow(missing_docs)]
    Unsupported { why: String },
}

/// Where one lesson goes: its category, layout, destination and reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    /// The category the lesson was routed as.
    pub category: Category,
    /// How the project is laid out in git.
    pub layout: Layout,
    /// Where the lesson is written, or why it cannot be.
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

/// The git layout of the project, which decides which places are safe.
pub fn layout_of(env: &Env) -> Layout {
    gitx::layout(&env.project_top, &env.project_main)
}

/// Personal project file (`CLAUDE.local.md` for Claude Code, `.agents/rules/kanban-kit-local.md`
/// for Antigravity), with the exclude line that keeps git from listing it.
fn personal_project(env: &Env, layout: Layout) -> Result<Destination> {
    let (rel_path, exclude_line) = match env.harness {
        crate::paths::Harness::Claude => ("CLAUDE.local.md", "/CLAUDE.local.md"),
        crate::paths::Harness::Antigravity => (
            ".agents/rules/kanban-kit-local.md",
            "/.agents/rules/kanban-kit-local.md",
        ),
    };
    match layout {
        Layout::SiblingWorktree => Ok(Destination::Unsupported {
            why: format!(
                "this folder is a git worktree beside its main checkout: a personal \
                 {rel_path} at the main checkout's root is not loaded here, and no \
                 other personal place is supported yet (an experiment is pending)"
            ),
        }),
        Layout::NoGit => Ok(Destination::Block {
            file: env.project_top.join(rel_path),
            exclude: None,
        }),
        Layout::Plain | Layout::NestedWorktree => {
            let file = env.project_main.join(rel_path);
            if gitx::is_tracked(&env.project_main, &file) {
                return Err(KitError::User(format!(
                    "{} is tracked by git, so it is shared with the team: kanban-kit will not write personal text into it. Either stop tracking it (`git rm --cached {}`, then commit), or put the text in a file you choose yourself and mark the proposal done (`kanban-kit inbox done ID`)",
                    file.display(),
                    file.display()
                )));
            }
            let exclude = if gitx::is_ignored(&env.project_main, &file) {
                None
            } else {
                gitx::exclude_file(&env.project_main).map(|e| (e, exclude_line.to_string()))
            };
            Ok(Destination::Block { file, exclude })
        }
    }
}

/// Personal file of one folder of the project (`<area>/CLAUDE.local.md`): Claude Code reads it
/// when it works on files below that folder.
fn personal_area(env: &Env, layout: Layout, area: Option<&str>) -> Result<Destination> {
    let Some(area) = area.map(str::trim).filter(|a| !a.is_empty()) else {
        return Err(KitError::User(
            "a code-area proposal names the folder it is about (`area`, for example src/payments); this one does not".into(),
        ));
    };
    let rel = Path::new(area.trim_matches('/'));
    if rel.is_absolute()
        || !rel
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
        || rel
            .components()
            .next()
            .map(|c| c.as_os_str() == ".git")
            .unwrap_or(true)
    {
        return Err(KitError::User(format!(
            "the area {area:?} must be a folder inside the project (relative, no '..', not .git)"
        )));
    }
    if layout == Layout::SiblingWorktree {
        return personal_project(env, layout);
    }
    let base = if layout == Layout::NoGit {
        &env.project_top
    } else {
        &env.project_main
    };
    // a folder that is a link would send the file somewhere git sees as another path
    let mut walk = base.to_path_buf();
    for c in rel.components() {
        walk.push(c);
        if std::fs::symlink_metadata(&walk).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(KitError::User(format!(
                "{} is a symbolic link: kanban-kit will not write through a link (the file could land in a folder the team shares). Name the real folder as the area",
                walk.display()
            )));
        }
    }
    if !base.join(rel).is_dir() {
        return Err(KitError::User(format!(
            "the area {area:?} is not a folder of {}: nothing was written",
            base.display()
        )));
    }
    let file = base.join(rel).join("CLAUDE.local.md");
    if layout == Layout::NoGit {
        return Ok(Destination::Block {
            file,
            exclude: None,
        });
    }
    if gitx::is_tracked(base, &file) {
        return Err(KitError::User(format!(
            "{} is tracked by git, so it is shared with the team: kanban-kit will not write personal text into it. Either stop tracking it (`git rm --cached {}`, then commit), or put the text in a file you choose yourself and mark the proposal done (`kanban-kit inbox done ID`)",
            file.display(),
            file.display()
        )));
    }
    let line = format!("/{}/CLAUDE.local.md", rel.display());
    let exclude = if gitx::is_ignored(base, &file) {
        None
    } else {
        gitx::exclude_file(base).map(|e| (e, line))
    };
    Ok(Destination::Block { file, exclude })
}

/// Routes a lesson that needs no code area.
pub fn route(env: &Env, category: Category) -> Result<Route> {
    route_area(env, category, None)
}

/// Routes a lesson; a code-area lesson also needs the folder it is about.
pub fn route_area(env: &Env, category: Category, area: Option<&str>) -> Result<Route> {
    let layout = layout_of(env);
    let (destination, why) = match category {
        Category::TeamWide => (
            Destination::Suggestion {
                place: "CLAUDE.md, shared with the team".into(),
            },
            "a lesson for everyone is a shared file: kanban-kit shows it, you edit CLAUDE.md yourself".to_string(),
        ),
        Category::CodeArea => {
            let d = personal_area(env, layout, area)?;
            let why = match &d {
                Destination::Unsupported { why } => why.clone(),
                _ => format!("personal, one area of the code: a marked block in {}/CLAUDE.local.md (not tracked)", area.unwrap_or("").trim_matches('/')),
            };
            (d, why)
        }
        Category::Procedure | Category::MustAlways | Category::PersonalProject | Category::Exploratory => {
            let d = personal_project(env, layout)?;
            let why = match (&d, category) {
                (Destination::Unsupported { why }, _) => why.clone(),
                (_, Category::Exploratory) => "an idea to try out: a marked block in your personal CLAUDE.local.md, with a review date".to_string(),
                (_, Category::Procedure) => "a how-to sequence, kept personal: a marked block in CLAUDE.local.md (a skill is yours to make from it)".to_string(),
                (_, Category::MustAlways) => "must always happen, kept personal: a marked block in CLAUDE.local.md (a hook is yours to add if it must be enforced)".to_string(),
                _ => "personal, this project: a marked block in CLAUDE.local.md (not tracked)".to_string(),
            };
            (d, why)
        }
        Category::PersonalAll => match env.harness {
            crate::paths::Harness::Claude => (
                Destination::Block {
                    file: env.home.join(".claude/CLAUDE.md"),
                    exclude: None,
                },
                "personal, every project: a marked block in ~/.claude/CLAUDE.md".to_string(),
            ),
            crate::paths::Harness::Antigravity => (
                Destination::Block {
                    file: env.agy_user_gemini_md(),
                    exclude: None,
                },
                "personal, every project: a marked block in ~/.gemini/GEMINI.md".to_string(),
            ),
        },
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
    if dir.exists() {
        if let Some(why) = gitx::unreadable_repo(dir) {
            return Err(KitError::User(format!(
                "git cannot read the repository around {}, so the kit cannot tell whether the file is tracked: {why}. Nothing was written",
                path.display()
            )));
        }
    }
    if dir.exists() && gitx::is_tracked(dir, path) {
        return Err(KitError::User(format!(
            "{} is tracked by git: kanban-kit never writes lessons into a file the team shares. \
             Stop tracking it (`git rm --cached {}`, then commit) or put the text there yourself.",
            path.display(),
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
    fn only_a_team_wide_lesson_is_a_suggestion_the_rest_are_personal_and_untracked() {
        let (_d, env) = repo();
        let r = route(&env, Category::TeamWide).unwrap();
        assert!(matches!(r.destination, Destination::Suggestion { .. }));
        for c in [
            Category::Procedure,
            Category::MustAlways,
            Category::PersonalProject,
            Category::Exploratory,
        ] {
            let r = route(&env, c).unwrap();
            assert!(matches!(r.destination, Destination::Block { .. }), "{c:?}");
        }
    }

    #[test]
    fn a_code_area_lesson_goes_to_a_personal_file_in_that_folder() {
        let (_d, env) = repo();
        std::fs::create_dir_all(env.project_main.join("src/payments")).unwrap();
        let r = route_area(&env, Category::CodeArea, Some("src/payments")).unwrap();
        match r.destination {
            Destination::Block { file, exclude } => {
                assert!(file.ends_with("src/payments/CLAUDE.local.md"));
                assert_eq!(exclude.unwrap().1, "/src/payments/CLAUDE.local.md");
            }
            other => panic!("{other:?}"),
        }
        assert!(
            route_area(&env, Category::CodeArea, None).is_err(),
            "no area named"
        );
        assert!(route_area(&env, Category::CodeArea, Some("../x")).is_err());
        assert!(route_area(&env, Category::CodeArea, Some("no/such")).is_err());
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
        assert!(
            e.to_string().contains("git rm --cached"),
            "the message offers a way out: {e}"
        );
        assert!(guard_write(&env, &env.project_main.join("CLAUDE.local.md")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn an_area_behind_a_symbolic_link_is_refused() {
        let (_d, env) = repo();
        std::fs::create_dir_all(env.project_main.join("docs")).unwrap();
        std::os::unix::fs::symlink("docs", env.project_main.join("notes")).unwrap();
        let e = route_area(&env, Category::CodeArea, Some("notes")).unwrap_err();
        assert!(e.to_string().contains("symbolic link"), "{e}");
        assert!(route_area(&env, Category::CodeArea, Some("docs")).is_ok());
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
