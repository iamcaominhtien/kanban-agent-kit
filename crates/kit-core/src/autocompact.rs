//! When Claude Code compacts a conversation: `CLAUDE_AUTOCOMPACT_PCT_OVERRIDE` in the `env` of a
//! settings file, with the same ownership and backup rules as the other settings the kit writes.
use crate::changes::{self, Target};
use crate::error::{KitError, Result};
use crate::jsondoc::get_path;
use crate::paths::{Env, Harness};
use crate::plan::Docs;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The env variable: the percentage of the auto-compact window at which Claude Code compacts.
pub const ENV_PCT: &str = "CLAUDE_AUTOCOMPACT_PCT_OVERRIDE";
/// The env variable that sets the window and wins over the `autoCompactWindow` setting.
const ENV_WINDOW: &str = "CLAUDE_CODE_AUTO_COMPACT_WINDOW";
/// The settings key with the window, in tokens, that the percentage is taken of.
const KEY_WINDOW: &str = "autoCompactWindow";
/// The percentage `kanban-kit autocompact default` sets.
pub const DEFAULT_PERCENT: u8 = 68;
/// Below this percentage the start context alone can reach the threshold again.
const LOW_PERCENT: u8 = 20;

/// A change to the auto-compact percentage in the settings of one scope.
#[derive(Clone, Copy, Debug)]
pub struct AutoCompact {
    /// The settings the variable is written to.
    pub target: Target,
    /// `Some(p)` sets it, from 1 to 100; `None` removes what the kit set.
    pub percent: Option<u8>,
}

/// What the settings say now, as seen from one scope.
pub struct State {
    /// The percentage variable in the scope's file, whatever its JSON type.
    pub value: Option<Value>,
    /// The file that wins over this scope in this project, with its percentage.
    pub overridden_by: Option<(PathBuf, Value)>,
    /// The file that applies and its percentage, when a project scope sets none of its own.
    pub inherited: Option<(PathBuf, Value)>,
}

/// Reads `68`, `68%` or `default` as a percentage from 1 to 100.
pub fn parse_percent(text: &str) -> Result<u8> {
    if text == "default" {
        return Ok(DEFAULT_PERCENT);
    }
    text.strip_suffix('%')
        .unwrap_or(text)
        .parse::<u8>()
        .ok()
        .filter(|p| (1..=100).contains(p))
        .ok_or_else(|| {
            KitError::User(format!(
                "{text:?}: use a whole number from 1 to 100, `default` ({DEFAULT_PERCENT}) or `unset`"
            ))
        })
}

/// The settings scopes that apply to `target` in this project, the one that wins first.
fn scopes(env: &Env, target: Target) -> &'static [Target] {
    // in the home folder the "project" files are the user's own
    if env.home.canonicalize().ok().as_ref() == Some(&env.project_main) {
        return &[Target::User];
    }
    match target {
        Target::User => &[Target::User],
        Target::Shared => &[Target::Shared],
        Target::Local => &[Target::Local, Target::Shared, Target::User],
    }
}

/// A settings file as this pass would leave it; another file that cannot be read counts as empty.
fn settings(docs: &Docs, path: &Path) -> Value {
    if let Some(d) = docs.map.get(path) {
        return d.value.clone();
    }
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok())
        .unwrap_or(Value::Null)
}

/// The first file of `scopes` that has this key, and its value.
fn first(docs: &Docs, scopes: &[Target], keys: &[&str]) -> Option<(PathBuf, Value)> {
    scopes.iter().find_map(|&t| {
        let path = changes::target_path(docs.env, t);
        let v = get_path(&settings(docs, &path), keys)?.clone();
        Some((path, v))
    })
}

/// The settings file, and its percentage, that wins over `target` in this project, if one does.
fn overridden_by(docs: &Docs, target: Target) -> Option<(PathBuf, Value)> {
    let higher: &[Target] = match target {
        Target::User => &[Target::Local, Target::Shared],
        Target::Shared => &[Target::Local],
        Target::Local => &[],
    };
    if scopes(docs.env, Target::Local).len() == 1 {
        return None;
    }
    first(docs, higher, &["env", ENV_PCT])
}

/// The note that says another settings file wins over the one being shown or changed.
pub fn override_note(path: &Path, value: &Value) -> String {
    format!(
        "{} sets {ENV_PCT} to {value}, which wins in this project",
        path.display()
    )
}

/// What the settings of one scope say; an error when that file is not valid JSON.
pub fn read(env: &Env, target: Target) -> Result<State> {
    let mut docs = Docs::new(env, false);
    let path = changes::target_path(env, target);
    let value = get_path(&docs.get(&path, false)?.value, &["env", ENV_PCT]).cloned();
    let lower: &[Target] = match scopes(env, target) {
        [_, lower @ ..] if value.is_none() => lower,
        // a committed file of its own has only the user's under it
        _ if value.is_none() && target == Target::Shared => &[Target::User],
        _ => &[],
    };
    // a file that decides the answer must be readable
    for &t in lower {
        docs.get(&changes::target_path(env, t), false)?;
    }
    let inherited = first(&docs, lower, &["env", ENV_PCT]);
    Ok(State {
        value,
        overridden_by: overridden_by(&docs, target),
        inherited,
    })
}

/// Sets or removes the percentage, and says when that compacts and what else can decide.
pub fn set(docs: &mut Docs, c: &AutoCompact, notes: &mut Vec<String>) -> Result<()> {
    if docs.env.harness == Harness::Antigravity {
        return Err(KitError::User(format!(
            "`autocompact` sets Claude Code's {ENV_PCT} env var; Antigravity has no such setting"
        )));
    }
    let Some(p) = c.percent else {
        return changes::set_env(docs, c.target, ENV_PCT, None, false, notes);
    };
    if !(1..=100).contains(&p) {
        return Err(KitError::User(format!("{p}: use 1 to 100")));
    }
    let path = changes::target_path(docs.env, c.target);
    let before = settings(docs, &path);
    let value = p.to_string();
    changes::set_env(docs, c.target, ENV_PCT, Some(&value), false, notes)?;
    if settings(docs, &path) != before {
        explain(docs, c.target, p, notes);
    }
    if let Some((file, other)) = overridden_by(docs, c.target) {
        if other != json!(value) {
            notes.push(override_note(&file, &other));
        }
    }
    Ok(())
}

/// `"auto"` is the window Claude Code picks itself: nothing the user chose.
fn is_auto(window: &Value) -> bool {
    window.as_str() == Some("auto")
}

/// The notes of a change: what the percentage is taken of and what else can decide.
fn explain(docs: &Docs, target: Target, p: u8, notes: &mut Vec<String>) {
    let applying = scopes(docs.env, target);
    // the variable wins over the setting
    let window = first(docs, applying, &["env", ENV_WINDOW])
        .or_else(|| first(docs, applying, &[KEY_WINDOW]))
        .filter(|(_, v)| !is_auto(v));
    notes.push(match window {
        Some((file, v)) => format!(
            "compacts at {p}% of the window {} sets ({v})",
            file.display()
        ),
        None => format!(
            "compacts at {p}% of the model's context window: about {}k tokens on a 1M model",
            u32::from(p) * 10
        ),
    });
    let per_model = applying.iter().find_map(|&t| {
        let path = changes::target_path(docs.env, t);
        settings(docs, &path)
            .get("modelSettings")?
            .as_object()?
            .values()
            .any(|m| m.get(KEY_WINDOW).is_some_and(|w| !is_auto(w)))
            .then_some(path)
    });
    if let Some(path) = per_model {
        notes.push(format!(
            "a window saved for one model with `/autocompact` ({}) wins for that model",
            path.display()
        ));
    }
    if p < LOW_PERCENT {
        notes.push(format!(
            "under {LOW_PERCENT}% the context can fill up again right after each compaction"
        ));
    }
}
