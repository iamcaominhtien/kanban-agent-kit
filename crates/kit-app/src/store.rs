//! What the Settings screen reads and writes, and nothing else:
//! - `settings.json` in the app's own folder (`~/.claude/kanban-kit/`): the warning level, the
//!   sandbox filter, grouping of worktrees and reduced motion;
//! - the start-context limit, which stays in the `kit-usage` run store (`start-context-runs.json`,
//!   what `kanban-kit usage context --limit` writes), so the CLI and the app agree;
//! - the AI opt-in `ai_enabled` of `usage-settings.json`, the file `usage ai` reads.
//!
//! Every write goes to a temp file next to the target and is renamed over it, after the previous
//! file was copied to `<name>.bak`; a write that fails between the two leaves the old file intact.
//! A key the app does not own is kept as it was.

use crate::state::Settings;
use serde_json::{json, Map, Value};
use std::io;
use std::path::{Path, PathBuf};

/// The app's settings file.
pub const SETTINGS_FILE: &str = "settings.json";
/// The run store of `kit-usage`, which holds the limit.
pub const RUNS_FILE: &str = "start-context-runs.json";
/// The usage settings file, which holds the AI opt-in.
pub const USAGE_SETTINGS_FILE: &str = "usage-settings.json";

/// `<home>/.claude/kanban-kit` (Claude Code default).
pub fn dir_of(home: &Path) -> PathBuf {
    dir_of_for(home, kit_core::Harness::Claude)
}

/// Harness-specific state folder (`~/.claude/kanban-kit` or `~/.gemini/config/kanban-kit`).
pub fn dir_of_for(home: &Path, harness: kit_core::Harness) -> PathBuf {
    match harness {
        kit_core::Harness::Claude => home.join(".claude").join("kanban-kit"),
        kit_core::Harness::Antigravity => home.join(".gemini").join("config").join("kanban-kit"),
    }
}

/// Write `bytes` to `path`: the old file is kept as `<path>.bak`, the new bytes go to a temp file
/// that `between` may refuse (a test injects its error there), then the temp file replaces the
/// target. The target is never half written.
pub fn write_atomic(
    path: &Path,
    bytes: &[u8],
    between: &dyn Fn() -> io::Result<()>,
) -> io::Result<()> {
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
    if let Err(e) = between() {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    std::fs::rename(&tmp, path)
}

/// Write `bytes` to `path` the safe way, with nothing between the two steps.
fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_atomic(path, bytes, &|| Ok(()))
}

// ------------------------------------------------------------------------------ settings.json

/// What `settings.json` held.
#[derive(Clone, Debug, PartialEq)]
pub struct Loaded {
    /// The settings read, or the defaults.
    pub settings: Settings,
    /// The file exists but cannot be read as settings: it is named here and the defaults are used.
    pub problem: Option<String>,
}

/// The path of `settings.json` in `dir`.
pub fn settings_path(dir: &Path) -> PathBuf {
    dir.join(SETTINGS_FILE)
}

/// The keys the app owns, as JSON.
pub fn to_json(s: &Settings) -> Value {
    json!({
        "warning_percent": s.warning_percent,
        "group_worktrees": s.group_worktrees,
        "sandbox_filter": s.sandbox_filter,
        "reduce_motion": s.reduce_motion,
    })
}

/// Read `settings.json`. A missing file gives the defaults and no problem (nothing is written until
/// a change); an unreadable one gives the defaults and says which file. A key that is missing or
/// of the wrong type keeps its default.
pub fn load_settings(dir: &Path) -> Loaded {
    let path = settings_path(dir);
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Loaded {
                settings: Settings::default(),
                problem: None,
            }
        }
        Err(e) => {
            return Loaded {
                settings: Settings::default(),
                problem: Some(format!(
                    "Không đọc được {} ({e}). Đang dùng giá trị mặc định; chưa ghi gì.",
                    path.display()
                )),
            }
        }
    };
    match serde_json::from_slice::<Value>(&bytes) {
        Ok(Value::Object(m)) => {
            let d = Settings::default();
            let b = |k: &str, v: bool| m.get(k).and_then(Value::as_bool).unwrap_or(v);
            let pct = m
                .get("warning_percent")
                .and_then(Value::as_u64)
                .filter(|p| (1..=100).contains(p))
                .map_or(d.warning_percent, |p| p as u32);
            Loaded {
                settings: Settings {
                    warning_percent: pct,
                    group_worktrees: b("group_worktrees", d.group_worktrees),
                    sandbox_filter: b("sandbox_filter", d.sandbox_filter),
                    reduce_motion: b("reduce_motion", d.reduce_motion),
                },
                problem: None,
            }
        }
        _ => Loaded {
            settings: Settings::default(),
            problem: Some(format!(
                "{} không đọc được. Đang dùng giá trị mặc định; file sẽ được sao lưu trước khi ghi đè.",
                path.display()
            )),
        },
    }
}

/// Save the settings. The keys the app does not know stay as they were; a file that cannot be
/// read is copied to `settings.json.bad` first (never over an earlier `.bad`).
pub fn save_settings(dir: &Path, s: &Settings) -> io::Result<()> {
    save_settings_with(dir, s, &|| Ok(()))
}

/// As `save_settings`, with `between` called after the temp file is written and before the rename.
pub fn save_settings_with(
    dir: &Path,
    s: &Settings,
    between: &dyn Fn() -> io::Result<()>,
) -> io::Result<()> {
    let path = settings_path(dir);
    kit_usage::keep_unreadable(&path, |b| {
        matches!(serde_json::from_slice::<Value>(b), Ok(Value::Object(_)))
    });
    let mut obj: Map<String, Value> = match std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
    {
        Some(Value::Object(m)) => m,
        _ => Map::new(),
    };
    if let Value::Object(ours) = to_json(s) {
        for (k, v) in ours {
            obj.insert(k, v);
        }
    }
    let bytes = serde_json::to_vec_pretty(&Value::Object(obj)).map_err(io::Error::other)?;
    write_atomic(&path, &bytes, between)
}

// ------------------------------------------------------------------------- the start-context limit

/// The path of the run store in `dir`.
pub fn runs_path(dir: &Path) -> PathBuf {
    dir.join(RUNS_FILE)
}

/// The limit of the run store; the default when it is missing or unreadable.
pub fn load_limit(dir: &Path) -> u64 {
    // read only: `RunStore::load` keeps a `.bad` copy of a corrupt file, and looking must not write
    std::fs::read(runs_path(dir))
        .ok()
        .and_then(|b| serde_json::from_slice::<kit_usage::runs::RunStore>(&b).ok())
        .map_or(kit_usage::runs::DEFAULT_LIMIT, |r| r.limit)
}

/// Set the limit in the run store the CLI uses. 0 is refused (`RunStore::set_limit`'s rule), with
/// a sentence that says what to do.
pub fn set_limit(dir: &Path, limit: u64) -> Result<(), String> {
    let path = runs_path(dir);
    let mut store = kit_usage::runs::RunStore::load(&path);
    store
        .set_limit(limit)
        .map_err(|_| "Giới hạn phải lớn hơn 0 token. Chưa đổi gì.".to_string())?;
    store
        .save(&path)
        .map_err(|e| format!("Không ghi được {}: {e}", path.display()))
}

// ------------------------------------------------------------------------------- the AI opt-in

/// The path of the usage settings in `dir`.
pub fn usage_settings_path(dir: &Path) -> PathBuf {
    dir.join(USAGE_SETTINGS_FILE)
}

/// `AiSettings.enabled`: off unless the file says `"ai_enabled": true`.
pub fn ai_settings(dir: &Path) -> kit_usage::ai::AiSettings {
    let on = std::fs::read(usage_settings_path(dir))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v.get("ai_enabled").and_then(Value::as_bool))
        .unwrap_or(false);
    kit_usage::ai::AiSettings { enabled: on }
}

/// Turn the opt-in on or off. Nothing is run and nothing else in the file changes.
pub fn set_ai_enabled(dir: &Path, on: bool) -> Result<(), String> {
    let path = usage_settings_path(dir);
    kit_usage::keep_unreadable(&path, |b| {
        matches!(serde_json::from_slice::<Value>(b), Ok(Value::Object(_)))
    });
    let mut obj: Map<String, Value> = match std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
    {
        Some(Value::Object(m)) => m,
        _ => Map::new(),
    };
    obj.insert("ai_enabled".into(), Value::Bool(on));
    let bytes = serde_json::to_vec_pretty(&Value::Object(obj)).map_err(|e| e.to_string())?;
    write(&path, &bytes).map_err(|e| format!("Không ghi được {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    #[test]
    fn a_missing_file_gives_the_defaults_and_writes_nothing() {
        let d = tmp();
        let l = load_settings(d.path());
        assert_eq!(l.settings, Settings::default());
        assert_eq!(l.problem, None);
        assert!(!settings_path(d.path()).exists());
    }

    #[test]
    fn a_corrupt_file_is_named_and_kept_before_the_next_save() {
        let d = tmp();
        std::fs::write(settings_path(d.path()), b"{not json").unwrap();
        let l = load_settings(d.path());
        assert_eq!(l.settings, Settings::default());
        assert!(l.problem.unwrap().contains(SETTINGS_FILE));
        save_settings(d.path(), &Settings::default()).unwrap();
        assert_eq!(
            std::fs::read(d.path().join("settings.json.bad")).unwrap(),
            b"{not json"
        );
        assert!(load_settings(d.path()).problem.is_none());
    }

    #[test]
    fn unknown_keys_survive_a_save() {
        let d = tmp();
        std::fs::write(
            settings_path(d.path()),
            br#"{"future":7,"reduce_motion":true}"#,
        )
        .unwrap();
        let mut s = load_settings(d.path()).settings;
        assert!(s.reduce_motion);
        s.warning_percent = 70;
        save_settings(d.path(), &s).unwrap();
        let v: Value =
            serde_json::from_slice(&std::fs::read(settings_path(d.path())).unwrap()).unwrap();
        assert_eq!(v["future"], 7);
        assert_eq!(v["warning_percent"], 70);
    }

    #[test]
    fn the_ai_opt_in_is_off_by_default_and_keeps_other_keys() {
        let d = tmp();
        assert!(!ai_settings(d.path()).enabled);
        std::fs::write(usage_settings_path(d.path()), br#"{"other":1}"#).unwrap();
        set_ai_enabled(d.path(), true).unwrap();
        assert!(ai_settings(d.path()).enabled);
        let v: Value =
            serde_json::from_slice(&std::fs::read(usage_settings_path(d.path())).unwrap()).unwrap();
        assert_eq!(v["other"], 1);
    }
}
