//! Tells whether a name the user switches is one kanban-kit has any sign of.
//!
//! A switch for a piece that is not installed yet is allowed, so an unknown name is not an
//! error: it is a warning, because most of the time it is a typo and the real piece stays on.
use crate::changes::{Kind, Target, ALL_CONNECTORS};
use crate::context::Calibration;
use crate::items::{self, Scope};
use crate::paths::{Env, Harness};
use crate::plan::Engine;
use serde_json::Value;
use std::collections::BTreeSet;

/// Subagents Claude Code ships with: they have no file, so no folder lists them.
const BUILTIN_AGENTS: &[&str] = &[
    "Explore",
    "Plan",
    "general-purpose",
    "statusline-setup",
    "claude-code-guide",
    "claude",
];

/// Plugin origins that have no record in `installed_plugins.json`.
const UNRECORDED_ORIGINS: &[&str] = &["@synced", "@inline", "@skills-dir"];

/// A warning when nothing on this machine carries the name, with the closest real one.
///
/// Call it before the switch is written: the settings entry it adds must not count as a sign.
/// None for a known name, for a kind whose switch refuses unknown names itself, and when the
/// files cannot be read (the switch then reports that).
pub fn unknown_name_warning(engine: &Engine, kind: Kind, name: &str) -> Option<String> {
    let label = match kind {
        Kind::Plugin => "plugin",
        Kind::Skill => "skill",
        Kind::Agent => "agent",
        Kind::Mcp => "MCP server",
        Kind::Connector if name != ALL_CONNECTORS => "connector",
        Kind::Tool => "built-in tool",
        _ => return None,
    };
    crate::names::validate(kind, name).ok()?;
    if kind == Kind::Tool {
        // Built-in tools are known only from the requests of your sessions.
        let cal = Calibration::load(&engine.env);
        let rows = items::load_with(engine, Scope::Project, &cal).ok()?;
        return (!rows.iter().any(|i| i.kind == kind && i.name == name)).then(|| {
            format!(
                "warning: no built-in tool named {name:?} appears in your recent sessions (names are case-sensitive, e.g. Artifact); the rule may do nothing"
            )
        });
    }

    // The files first: reading the transcripts is slow and a real name rarely needs it.
    // The project view also holds everything of the user's, so it answers for both scopes.
    let rows = items::load_with(engine, Scope::Project, &Calibration::default()).ok()?;
    let mut real: BTreeSet<String> = match kind {
        Kind::Plugin => plugin_ids(&engine.env),
        _ => rows
            .iter()
            .filter(|i| i.kind == kind)
            .map(|i| i.name.clone())
            .collect(),
    };
    match kind {
        // A skill is also switched by its folder name.
        Kind::Skill => {
            for dir in [engine.env.user_skills(), engine.env.project_skills()] {
                if dir.join(name).join("SKILL.md").is_file() {
                    return None;
                }
            }
        }
        Kind::Agent => real.extend(BUILTIN_AGENTS.iter().map(|n| n.to_string())),
        _ => {}
    }
    if real.contains(name) {
        return None;
    }

    // Some pieces leave no file at all; a session that loaded one is the only sign.
    let cal = Calibration::load(&engine.env);
    real.extend(cal.listed_names(kind));
    let seen_in_sessions = match kind {
        Kind::Mcp | Kind::Connector => cal
            .tokens_for(Kind::Mcp, name, &[name.to_string()])
            .is_some(),
        Kind::Plugin => {
            UNRECORDED_ORIGINS.iter().any(|o| name.ends_with(o))
                && cal.tokens_for(kind, name, &[name.to_string()]).is_some()
        }
        _ => real.contains(name),
    };
    if seen_in_sessions {
        return None;
    }
    let hint = closest(name, &real)
        .map(|n| format!("did you mean {n:?}? "))
        .unwrap_or_default();
    let list = match engine.env.harness {
        Harness::Claude => "kanban-kit list",
        Harness::Antigravity => "kanban-kit --agent antigravity list",
    };
    Some(format!(
        "warning: no {label} named {name:?} was found here, so this may do nothing; {hint}check the names with `{list}`"
    ))
}

/// The plugins that exist: installed, or switched on by a settings file.
fn plugin_ids(env: &Env) -> BTreeSet<String> {
    let json = |p: std::path::PathBuf| -> Value {
        crate::jsondoc::Doc::load(&p, false, true)
            .map(|d| d.value)
            .unwrap_or(Value::Null)
    };
    let mut ids = BTreeSet::new();
    if env.harness == Harness::Antigravity {
        let mut dirs = vec![env.agy_builtin_plugins(), env.agy_user_plugins()];
        dirs.extend(env.agy_project_dirs().iter().map(|d| d.join("plugins")));
        for entry in dirs.iter().filter_map(|d| std::fs::read_dir(d).ok()) {
            ids.extend(
                entry
                    .flatten()
                    .filter(|e| e.path().is_dir())
                    .map(|e| e.file_name().to_string_lossy().into_owned()),
            );
        }
        let config = json(env.agy_config_json());
        if let Some(m) = config.get("plugins").and_then(Value::as_object) {
            ids.extend(
                m.iter()
                    .filter(|(_, v)| v.get("enabled").and_then(Value::as_bool) == Some(true))
                    .map(|(k, _)| k.clone()),
            );
        }
        return ids;
    }
    if let Some(m) = json(env.installed_plugins())
        .get("plugins")
        .and_then(Value::as_object)
    {
        ids.extend(m.keys().cloned());
    }
    for t in [Target::User, Target::Shared, Target::Local] {
        let settings = json(crate::changes::target_path(env, t));
        if let Some(m) = settings.get("enabledPlugins").and_then(Value::as_object) {
            ids.extend(
                m.iter()
                    .filter(|(_, v)| v.as_bool() == Some(true))
                    .map(|(k, _)| k.clone()),
            );
        }
    }
    ids
}

/// The real name most likely meant: same text ignoring case, a plugin without its
/// marketplace, or at most two edits away (one for a short name).
fn closest<'a>(typed: &str, real: &'a BTreeSet<String>) -> Option<&'a String> {
    let low = typed.to_lowercase();
    let limit = if typed.chars().count() < 4 { 1 } else { 2 };
    real.iter()
        .filter_map(|n| {
            let other = n.to_lowercase();
            let score = if other == low || other.split('@').next() == Some(low.as_str()) {
                0
            } else {
                edits(&low, &other)
            };
            (score <= limit).then_some((score, n))
        })
        .min()
        .map(|(_, n)| n)
}

/// Levenshtein distance: the fewest one-character changes that turn `a` into `b`.
fn edits(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let next = (prev + usize::from(x != *y))
                .min(row[j] + 1)
                .min(row[j + 1] + 1);
            prev = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_distance_counts_insert_delete_and_replace() {
        for (a, b, n) in [
            ("demo", "demo", 0),
            ("dmeo", "demo", 2),
            ("helpr", "helper", 1),
            ("kanban", "kanbann", 1),
            ("", "abc", 3),
            ("tiến", "tien", 1),
        ] {
            assert_eq!(edits(a, b), n, "{a} -> {b}");
        }
    }

    #[test]
    fn a_far_name_is_not_suggested() {
        let real: BTreeSet<String> = ["demo".to_string(), "helper".to_string()].into();
        assert_eq!(closest("nosuch", &real), None);
        assert_eq!(closest("ab", &real), None);
    }
}
