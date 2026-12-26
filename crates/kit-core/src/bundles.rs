//! The bundles built into the binary, and a loader for a folder of bundles (development and
//! tests: set `KANBAN_KIT_BUNDLE_DIR`).
//!
//! Layout of a bundle folder: `<dir>/<name>/bundle.json` and, for every file the manifest
//! lists, `<dir>/<name>/files/<skills|agents>/<path>`.
use crate::error::{KitError, Result};
use crate::install::{Bundle, Dest};
use std::fs;
use std::path::Path;

/// A bundle compiled in: its `bundle.json` and its files as (`<dest>/<path>`, content).
pub struct Embedded {
    /// The bundle.json text, compiled into the binary.
    pub json: &'static str,
    /// Each file the bundle ships: its path under the install folder and its content.
    pub files: &'static [(&'static str, &'static str)],
}

/// Add each real bundle here with `include_str!`; a test checks that every file under the
/// repository's `bundles/` folder is listed and identical.
pub const EMBEDDED: &[Embedded] = &[
    Embedded {
        json: include_str!("../../../bundles/kanban-ticket/bundle.json"),
        files: &[
            (
                "skills/kanban-ticket/SKILL.md",
                include_str!("../../../bundles/kanban-ticket/files/skills/kanban-ticket/SKILL.md"),
            ),
            (
                "skills/kanban-ticket/docs-guide.md",
                include_str!(
                    "../../../bundles/kanban-ticket/files/skills/kanban-ticket/docs-guide.md"
                ),
            ),
            (
                "skills/kanban-ticket/diagram-guide.md",
                include_str!(
                    "../../../bundles/kanban-ticket/files/skills/kanban-ticket/diagram-guide.md"
                ),
            ),
        ],
    },
    Embedded {
        json: include_str!("../../../bundles/lean-agents/bundle.json"),
        files: &[
            (
                "agents/kk-explorer.md",
                include_str!("../../../bundles/lean-agents/files/agents/kk-explorer.md"),
            ),
            (
                "agents/kk-test-runner.md",
                include_str!("../../../bundles/lean-agents/files/agents/kk-test-runner.md"),
            ),
            (
                "agents/kk-tester-writer.md",
                include_str!("../../../bundles/lean-agents/files/agents/kk-tester-writer.md"),
            ),
            (
                "agents/kk-tester-execute.md",
                include_str!("../../../bundles/lean-agents/files/agents/kk-tester-execute.md"),
            ),
            (
                "agents/kk-advisor.md",
                include_str!("../../../bundles/lean-agents/files/agents/kk-advisor.md"),
            ),
            (
                "skills/kk-no-slop/SKILL.md",
                include_str!("../../../bundles/lean-agents/files/skills/kk-no-slop/SKILL.md"),
            ),
            (
                "skills/kk-delegate/SKILL.md",
                include_str!("../../../bundles/lean-agents/files/skills/kk-delegate/SKILL.md"),
            ),
            (
                "skills/kk-verify/SKILL.md",
                include_str!("../../../bundles/lean-agents/files/skills/kk-verify/SKILL.md"),
            ),
            (
                "skills/kk-ship/SKILL.md",
                include_str!("../../../bundles/lean-agents/files/skills/kk-ship/SKILL.md"),
            ),
            (
                "skills/kk-ship/plan.md",
                include_str!("../../../bundles/lean-agents/files/skills/kk-ship/plan.md"),
            ),
            (
                "skills/kk-ship/fast-mode.md",
                include_str!("../../../bundles/lean-agents/files/skills/kk-ship/fast-mode.md"),
            ),
            (
                "skills/kk-ship/testing.md",
                include_str!("../../../bundles/lean-agents/files/skills/kk-ship/testing.md"),
            ),
            (
                "skills/kk-ship/finish.md",
                include_str!("../../../bundles/lean-agents/files/skills/kk-ship/finish.md"),
            ),
            (
                "skills/kk-ship/no-board.md",
                include_str!("../../../bundles/lean-agents/files/skills/kk-ship/no-board.md"),
            ),
            (
                "skills/kk-idea/SKILL.md",
                include_str!("../../../bundles/lean-agents/files/skills/kk-idea/SKILL.md"),
            ),
            (
                "skills/kk-breakdown/SKILL.md",
                include_str!("../../../bundles/lean-agents/files/skills/kk-breakdown/SKILL.md"),
            ),
            (
                "skills/kk-breakdown/story.md",
                include_str!("../../../bundles/lean-agents/files/skills/kk-breakdown/story.md"),
            ),
            (
                "skills/kk-breakdown/run-desktop.md",
                include_str!(
                    "../../../bundles/lean-agents/files/skills/kk-breakdown/run-desktop.md"
                ),
            ),
            (
                "skills/kk-breakdown/run-terminal.md",
                include_str!(
                    "../../../bundles/lean-agents/files/skills/kk-breakdown/run-terminal.md"
                ),
            ),
            (
                "skills/kk-breakdown/run-cloud.md",
                include_str!("../../../bundles/lean-agents/files/skills/kk-breakdown/run-cloud.md"),
            ),
            (
                "skills/kk-breakdown/watch.md",
                include_str!("../../../bundles/lean-agents/files/skills/kk-breakdown/watch.md"),
            ),
            (
                "skills/kk-breakdown/footer.md",
                include_str!("../../../bundles/lean-agents/files/skills/kk-breakdown/footer.md"),
            ),
            (
                "skills/kk-advisor/SKILL.md",
                include_str!("../../../bundles/lean-agents/files/skills/kk-advisor/SKILL.md"),
            ),
            (
                "rules/kk-delegation.md",
                include_str!("../../../bundles/lean-agents/files/rules/kk-delegation.md"),
            ),
        ],
    },
    Embedded {
        json: include_str!("../../../bundles/limit-agents/bundle.json"),
        files: &[],
    },
    Embedded {
        json: include_str!("../../../bundles/session-tick/bundle.json"),
        files: &[],
    },
    Embedded {
        json: include_str!("../../../bundles/kk-setup/bundle.json"),
        files: &[(
            "skills/kk-setup/SKILL.md",
            include_str!("../../../bundles/kk-setup/files/skills/kk-setup/SKILL.md"),
        )],
    },
    Embedded {
        json: include_str!("../../../bundles/finish-rule/bundle.json"),
        files: &[(
            "rules/finish-rule.md",
            include_str!("../../../bundles/finish-rule/files/rules/finish-rule.md"),
        )],
    },
    Embedded {
        json: include_str!("../../../bundles/ownership/bundle.json"),
        files: &[(
            "rules/ownership.md",
            include_str!("../../../bundles/ownership/files/rules/ownership.md"),
        )],
    },
    Embedded {
        json: include_str!("../../../bundles/end-check/bundle.json"),
        files: &[],
    },
    Embedded {
        json: include_str!("../../../bundles/test-scope/bundle.json"),
        files: &[(
            "rules/test-scope.md",
            include_str!("../../../bundles/test-scope/files/rules/test-scope.md"),
        )],
    },
    Embedded {
        json: include_str!("../../../bundles/hold-position/bundle.json"),
        files: &[(
            "rules/hold-position.md",
            include_str!("../../../bundles/hold-position/files/rules/hold-position.md"),
        )],
    },
    Embedded {
        json: include_str!("../../../bundles/no-attribution/bundle.json"),
        files: &[],
    },
];

/// Environment variable that names a folder of extra bundles (for development and tests).
pub const DIR_ENV: &str = "KANBAN_KIT_BUNDLE_DIR";

/// Loads a built-in bundle, taking each file's content from the binary.
pub fn from_embedded(e: &Embedded) -> Result<Bundle> {
    Bundle::parse(e.json, &|dest: Dest, path: &str| {
        let key = format!("{}/{}", dest.as_str(), path);
        e.files
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, c)| (*c).to_string())
            .ok_or_else(|| KitError::User(format!("built-in bundle lacks the file {key}")))
    })
}

/// Loads a bundle from a folder: its bundle.json and the files under files/.
pub fn from_dir(dir: &Path) -> Result<Bundle> {
    let json = fs::read_to_string(dir.join("bundle.json"))
        .map_err(|e| KitError::io(&dir.join("bundle.json"), e))?;
    Bundle::parse(&json, &|dest: Dest, path: &str| {
        let p = dir.join("files").join(dest.as_str()).join(path);
        fs::read_to_string(&p).map_err(|e| KitError::io(&p, e))
    })
}

/// Every bundle available: the built-in ones, then the folder named by `KANBAN_KIT_BUNDLE_DIR`.
pub fn all() -> Result<Vec<Bundle>> {
    let mut v = Vec::new();
    for e in EMBEDDED {
        v.push(from_embedded(e)?);
    }
    if let Some(dir) = std::env::var_os(DIR_ENV) {
        let dir = Path::new(&dir);
        let mut subs: Vec<_> = fs::read_dir(dir)
            .map_err(|e| KitError::io(dir, e))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.join("bundle.json").is_file())
            .collect();
        subs.sort();
        for p in subs {
            v.push(from_dir(&p)?);
        }
    }
    Ok(v)
}

/// The bundle with this name, from the built-in ones or the extra folder.
pub fn find(name: &str) -> Result<Bundle> {
    all()?.into_iter().find(|b| b.name == name).ok_or_else(|| {
        KitError::User(format!(
            "unknown bundle {name:?}; `kanban-kit bundles` lists the available ones"
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A front matter line `description: a: b` is not valid YAML (a colon followed by a space
    /// starts a mapping); Claude Code tolerates it, a strict parser does not.
    #[test]
    fn a_description_with_a_colon_and_a_space_is_quoted_in_every_shipped_file() {
        let mut bad = Vec::new();
        for e in EMBEDDED {
            for (key, text) in e.files {
                if !(key.starts_with("agents/") || key.ends_with("SKILL.md")) {
                    continue;
                }
                let head = text.split("---").nth(1).unwrap_or("");
                if let Some(d) = head
                    .lines()
                    .find_map(|l| l.strip_prefix("description:"))
                    .map(str::trim)
                {
                    let quoted = d.starts_with('"') || d.starts_with('\'');
                    if !quoted && d.contains(": ") {
                        bad.push(*key);
                    }
                }
            }
        }
        assert!(bad.is_empty(), "unquoted `: ` in description of {bad:?}");
    }
}
