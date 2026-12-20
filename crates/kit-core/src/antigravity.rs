//! Antigravity harness backend: discovery, token estimation, safe minimal edits
//! (via `patch.rs` + backup + manifest), memory/rules scanning, and bundle/agent adaptation.
use crate::agentcfg;
use crate::agents::AgentEdit;
use crate::changes::{self, Change, Kind, Target};
use crate::context::{delta, snapshot, windows_with, Piece, Report, WhatIf};
use crate::error::{KitError, Result};
use crate::estimate::{frontmatter_name, listing_chars, read_bounded, tokens};
use crate::items::{Item, Scope};
use crate::jsondoc::{ensure_obj, get_path, Doc};
use crate::memory::{MemFile, LONG_LINES};
use crate::names;
use crate::paths::Env;
use crate::plan::{DirMove, Disk, Docs, Engine};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Antigravity caps each rule file at 24,000 bytes (docs/research/11-antigravity-config-map.md).
const RULE_FILE_CAP: u64 = 24_000;

/// Valid Antigravity subagent model aliases (in addition to full model ids).
pub const AGY_MODEL_ALIASES: &[&str] = &["flash_lite", "flash", "pro", "inherit"];

/// Read a JSON file leniency-first, returning an empty object when missing.
fn read_json(path: &Path) -> Result<Value> {
    Ok(Doc::load(path, false, true)?.value)
}

/// Sorted list of entries in `dir`, or empty when the folder does not exist.
fn dir_entries(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir)
        .map(|r| r.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// Find the plugin manifest file inside a plugin directory, if it is a valid plugin.
fn plugin_manifest(dir: &Path) -> Option<PathBuf> {
    for rel in [
        "plugin.json",
        ".antigravity-plugin/plugin.json",
        ".gemini-plugin/plugin.json",
    ] {
        let p = dir.join(rel);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

/// True when a plugin's manifest ships with `"disabled": true`.
fn plugin_ships_disabled(dir: &Path) -> bool {
    plugin_manifest(dir)
        .and_then(|p| read_bounded(&p, 256 * 1024).ok())
        .and_then(|s| serde_json::from_str::<Value>(s.trim_start_matches('\u{feff}')).ok())
        .and_then(|v| v.get("disabled").and_then(Value::as_bool))
        .unwrap_or(false)
}

/// Measure cached lazy tool listing and on-demand schema size for one Antigravity MCP server
/// from `~/.gemini/antigravity/mcp/<cache_name>/`.
/// Returns `(lazy_listing_tokens, tool_count, on_demand_tokens)`.
fn mcp_cache_stats(cache_dir: &Path, cache_name: &str) -> Option<(u64, usize, u64)> {
    let dir = cache_dir.join(cache_name);
    if !dir.is_dir() {
        return None;
    }
    let mut tool_names: Vec<String> = Vec::new();
    let mut schema_chars: usize = 0;
    for p in dir_entries(&dir) {
        if !p.is_file() {
            continue;
        }
        let fname = p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if let Some(stem) = fname.strip_suffix(".json") {
            tool_names.push(stem.to_string());
        }
        if fname.ends_with(".json") || fname == "instructions.md" {
            if let Ok(md) = fs::metadata(&p) {
                schema_chars += md.len() as usize;
            }
        }
    }
    if tool_names.is_empty() && schema_chars == 0 {
        return None;
    }
    // System prompt lists: "# <name>\nLazy:\n<tool1>\n<tool2>\n..."
    let mut listing_chars_total = cache_name.chars().count() + "# \nLazy:\n".len();
    for t in &tool_names {
        listing_chars_total += t.chars().count() + 1;
    }
    Some((
        tokens(listing_chars_total),
        tool_names.len(),
        tokens(schema_chars),
    ))
}

/// Estimate start-context tokens for an Antigravity plugin directory:
/// skills listing + agents listing + rules (capped at 24 KB each) + plugin MCP lazy listings.
fn plugin_est_tokens(env: &Env, dir_name: &str, plugin_dir: &Path) -> u64 {
    let mut total = 0u64;
    // Skills
    for d in dir_entries(&plugin_dir.join("skills")) {
        let md = d.join("SKILL.md");
        if md.is_file() {
            let folder = d
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let name = frontmatter_name(&md).unwrap_or(folder);
            total += tokens(listing_chars(&md, &name));
        }
    }
    // Agents
    for f in dir_entries(&plugin_dir.join("agents")) {
        if f.is_file() && f.extension().is_some_and(|e| e == "md") {
            let stem = f
                .file_stem()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let name = frontmatter_name(&f).unwrap_or(stem);
            total += tokens(listing_chars(&f, &name));
        }
    }
    // Rules (always-on when plugin is enabled, capped at 24 KB/file)
    for f in dir_entries(&plugin_dir.join("rules")) {
        if f.is_file() && f.extension().is_some_and(|e| e == "md") {
            if let Ok(text) = read_bounded(&f, RULE_FILE_CAP) {
                total += tokens(text.chars().count());
            }
        }
    }
    // Plugin MCP servers
    let mcp_cfg = plugin_dir.join("mcp_config.json");
    if mcp_cfg.is_file() {
        if let Ok(s) = read_bounded(&mcp_cfg, 1024 * 1024) {
            if let Ok(v) = serde_json::from_str::<Value>(s.trim_start_matches('\u{feff}')) {
                if let Some(servers) = v.get("mcpServers").and_then(Value::as_object) {
                    let cache = env.agy_mcp_cache_dir();
                    for srv in servers.keys() {
                        let namespaced = format!("{dir_name}_{srv}");
                        if let Some((tk, _, _)) = mcp_cache_stats(&cache, &namespaced)
                            .or_else(|| mcp_cache_stats(&cache, srv))
                        {
                            total += tk;
                        }
                    }
                }
            }
        }
    }
    total
}

/// Resolve a `skills.json` entry path (absolute, `~/...`, or relative to config dir / project root).
fn resolve_entry_path(env: &Env, cfg_dir: &Path, raw: &str) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("~/") {
        return env.home.join(rest);
    }
    let p = Path::new(raw);
    if p.is_absolute() {
        return p.to_path_buf();
    }
    let base = cfg_dir.parent().unwrap_or(cfg_dir);
    let rel = base.join(p);
    if rel.exists() {
        rel
    } else {
        env.project_top.join(p)
    }
}

/// Load all Antigravity items for `list`, `status`, `context`, and `tui`.
pub fn load_items(env: &Env, scope: Scope) -> Result<Vec<Item>> {
    let cfg_path = env.agy_config_json();
    let cfg = read_json(&cfg_path)?;
    let mcp_path = env.agy_mcp_config();
    let mcp_cfg = read_json(&mcp_path)?;
    let mut out = Vec::new();

    // ---- 1. Plugins --------------------------------------------------------
    // Map: dir_name -> (path, origin: "user" | "builtin" | "project")
    let mut plugins: BTreeMap<String, (Option<PathBuf>, &'static str)> = BTreeMap::new();
    for d in dir_entries(&env.agy_builtin_plugins()) {
        if d.is_dir() && plugin_manifest(&d).is_some() {
            if let Some(name) = d.file_name().map(|n| n.to_string_lossy().into_owned()) {
                plugins.insert(name, (Some(d), "builtin"));
            }
        }
    }
    for d in dir_entries(&env.agy_user_plugins()) {
        if d.is_dir() && plugin_manifest(&d).is_some() {
            if let Some(name) = d.file_name().map(|n| n.to_string_lossy().into_owned()) {
                plugins.insert(name, (Some(d), "user"));
            }
        }
    }
    if scope == Scope::Project {
        for pdir in env.agy_project_dirs() {
            for d in dir_entries(&pdir.join("plugins")) {
                if d.is_dir() && plugin_manifest(&d).is_some() {
                    if let Some(name) = d.file_name().map(|n| n.to_string_lossy().into_owned()) {
                        plugins.entry(name).or_insert((Some(d), "project"));
                    }
                }
            }
        }
    }
    if let Some(map) = cfg.get("plugins").and_then(Value::as_object) {
        for k in map.keys() {
            plugins.entry(k.clone()).or_insert((None, "user"));
        }
    }

    for (dir_name, (pdir, origin)) in plugins {
        let cfg_enabled =
            get_path(&cfg, &["plugins", &dir_name, "enabled"]).and_then(Value::as_bool);
        let ships_off = pdir.as_deref().map(plugin_ships_disabled).unwrap_or(false);
        let enabled = match (origin, cfg_enabled) {
            ("project", _) => !ships_off,
            (_, Some(b)) => b,
            (_, None) => !ships_off,
        };
        let source = if origin == "project" {
            pdir.as_deref()
                .and_then(plugin_manifest)
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "(project plugin)".into())
        } else if cfg_enabled.is_some() {
            cfg_path.display().to_string()
        } else if let Some(ref d) = pdir {
            d.display().to_string()
        } else {
            cfg_path.display().to_string()
        };
        let est = pdir
            .as_deref()
            .map(|d| plugin_est_tokens(env, &dir_name, d))
            .unwrap_or(0);
        let controllable = match (scope, origin) {
            (Scope::User, "user" | "builtin") => "yes",
            (Scope::Project, "project") => "yes",
            _ => "no",
        };
        let note = match (scope, origin) {
            (Scope::Project, "user" | "builtin") => Some(
                "user-wide Antigravity plugin (~/.gemini/config/config.json); use --scope user to toggle".into(),
            ),
            (_, "builtin") => Some("built-in Antigravity plugin (toggleable in config.json)".into()),
            (Scope::Project, "project") => {
                Some("project plugin; use --shared to toggle plugin.json".into())
            }
            _ => None,
        };
        out.push(Item {
            kind: Kind::Plugin,
            name: dir_name,
            source,
            scope: if origin == "project" {
                "project".into()
            } else {
                "user".into()
            },
            enabled,
            est_tokens: est,
            est_source: if est > 0 { "frontmatter" } else { "unknown" }.into(),
            controllable: controllable.into(),
            note,
        });
    }

    // ---- 2. MCP Servers ----------------------------------------------------
    let cache_dir = env.agy_mcp_cache_dir();
    if let Some(servers) = mcp_cfg.get("mcpServers").and_then(Value::as_object) {
        let mut names: Vec<&String> = servers.keys().collect();
        names.sort();
        for name in names {
            let entry = &servers[name];
            let disabled = entry
                .get("disabled")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let (est, est_src, cache_note) = match mcp_cache_stats(&cache_dir, name) {
                Some((lazy_tk, count, on_demand)) => (
                    lazy_tk,
                    "cached",
                    format!("{count} lazy tool(s), ~{on_demand} tokens on demand"),
                ),
                None => (
                    0,
                    "unknown",
                    "no cached tool schemas in ~/.gemini/antigravity/mcp/ yet".into(),
                ),
            };
            let controllable = if scope == Scope::User { "yes" } else { "no" };
            let note = if scope == Scope::Project {
                format!(
                    "{cache_note}; Antigravity MCP servers are user-wide (~/.gemini/config/mcp_config.json), use --scope user"
                )
            } else {
                cache_note
            };
            out.push(Item {
                kind: Kind::Mcp,
                name: name.clone(),
                source: mcp_path.display().to_string(),
                scope: "user".into(),
                enabled: !disabled,
                est_tokens: est,
                est_source: est_src.into(),
                controllable: controllable.into(),
                note: Some(note),
            });
        }
    }

    // ---- 3. Named Hooks (Antigravity-native hooks.json) --------------------
    let mut hook_files: Vec<(PathBuf, &'static str)> = vec![(env.agy_user_hooks(), "user")];
    if scope == Scope::Project {
        for pdir in env.agy_project_dirs() {
            let hf = pdir.join("hooks.json");
            if hf.is_file() {
                hook_files.push((hf, "project"));
            }
        }
    }
    for (hf, origin) in hook_files {
        if !hf.is_file() {
            continue;
        }
        let val = read_json(&hf)?;
        if let Some(map) = val.as_object() {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            for name in keys {
                let Some(obj) = map[name].as_object() else {
                    continue;
                };
                let enabled = obj.get("enabled").and_then(Value::as_bool).unwrap_or(true);
                let controllable = (scope == Scope::User && origin == "user")
                    || (scope == Scope::Project && origin == "project");
                let note = if origin == "project" {
                    "Antigravity project hook; use --scope project --shared to toggle"
                } else if scope == Scope::Project {
                    "Antigravity user hook (~/.gemini/config/hooks.json); use --scope user to toggle"
                } else {
                    "Antigravity user hook (~/.gemini/config/hooks.json)"
                };
                out.push(Item {
                    kind: Kind::Hook,
                    name: name.clone(),
                    source: hf.display().to_string(),
                    scope: origin.into(),
                    enabled,
                    est_tokens: 0,
                    est_source: "none".into(),
                    controllable: if controllable { "yes" } else { "no" }.into(),
                    note: Some(note.into()),
                });
            }
        }
    }

    // ---- 4. Skills (loose + skills.json declared) --------------------------
    let mut seen_skills: BTreeSet<(String, &'static str)> = BTreeSet::new();
    let mut loose_skill_dirs: Vec<(PathBuf, &'static str)> = vec![
        (env.agy_user_skills(), "user"),
        (env.agy_alt_user_skills(), "user"),
    ];
    if scope == Scope::Project {
        for pdir in env.agy_project_dirs() {
            loose_skill_dirs.push((pdir.join("skills"), "project"));
        }
    }
    for (dir, origin) in loose_skill_dirs {
        for d in dir_entries(&dir) {
            let md = d.join("SKILL.md");
            if !md.is_file() {
                continue;
            }
            let folder = d
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let name = frontmatter_name(&md).unwrap_or(folder);
            if !seen_skills.insert((name.clone(), origin)) {
                continue;
            }
            let is_symlink = fs::symlink_metadata(&d)
                .map(|m| m.file_type().is_symlink())
                .unwrap_or(false);
            let est = tokens(listing_chars(&md, &name));
            let (controllable, note) = if origin == "user" {
                if is_symlink {
                    ("no", "symlinked skill folder; kanban-kit will not move it")
                } else if scope == Scope::User {
                    (
                        "yes",
                        "standalone user skill; disabling stashes it in ~/.gemini/config/kanban-kit/disabled-skills/ so you can re-enable it anytime",
                    )
                } else {
                    ("no", "user skill; use --scope user (or press u) to toggle")
                }
            } else {
                (
                    "no",
                    "standalone project skill folder; package as a plugin or declare in skills.json to toggle",
                )
            };
            out.push(Item {
                kind: Kind::Skill,
                name,
                source: md.display().to_string(),
                scope: origin.into(),
                enabled: true,
                est_tokens: est,
                est_source: "frontmatter".into(),
                controllable: controllable.into(),
                note: Some(note.into()),
            });
        }
    }

    // Stashed standalone user skills (turned off by kanban-kit, restorable from TUI/CLI)
    for (name, _orig, stash) in stashed_skills(env) {
        if !stash.is_dir() || !seen_skills.insert((name.clone(), "user")) {
            continue;
        }
        let md = stash.join("SKILL.md");
        let est = if md.is_file() {
            tokens(listing_chars(&md, &name))
        } else {
            0
        };
        let controllable = if scope == Scope::User { "yes" } else { "no" };
        out.push(Item {
            kind: Kind::Skill,
            name,
            source: stash.display().to_string(),
            scope: "user".into(),
            enabled: false,
            est_tokens: est,
            est_source: "frontmatter".into(),
            controllable: controllable.into(),
            note: Some(if scope == Scope::User {
                "off (stashed in ~/.gemini/config/kanban-kit/disabled-skills/); enable to restore"
                    .into()
            } else {
                "off (stashed at user scope); use --scope user (or press u) to re-enable".into()
            }),
        });
    }

    // skills.json declared entries (toggleable via `exclude`)
    let mut skills_json_files: Vec<(PathBuf, &'static str)> =
        vec![(env.agy_user_skills_json(), "user")];
    if scope == Scope::Project {
        for pdir in env.agy_project_dirs() {
            let sj = pdir.join("skills.json");
            if sj.is_file() {
                skills_json_files.push((sj, "project"));
            }
        }
    }
    for (sj, origin) in skills_json_files {
        if !sj.is_file() {
            continue;
        }
        let val = read_json(&sj)?;
        let Some(entries) = val.get("entries").and_then(Value::as_array) else {
            continue;
        };
        let cfg_dir = sj.parent().unwrap_or_else(|| Path::new("."));
        for entry in entries {
            let Some(raw_path) = entry.get("path").and_then(Value::as_str) else {
                continue;
            };
            let resolved = resolve_entry_path(env, cfg_dir, raw_path);
            let exclude: Vec<String> = entry
                .get("exclude")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(String::from)
                        .collect()
                })
                .unwrap_or_default();
            for d in dir_entries(&resolved) {
                let md = d.join("SKILL.md");
                if !md.is_file() {
                    continue;
                }
                let folder = d
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let name = frontmatter_name(&md).unwrap_or_else(|| folder.clone());
                if !seen_skills.insert((name.clone(), origin)) {
                    continue;
                }
                let is_excluded = exclude.iter().any(|x| x == &folder || x == &name);
                let controllable = (scope == Scope::User && origin == "user")
                    || (scope == Scope::Project && origin == "project");
                let est = tokens(listing_chars(&md, &name));
                out.push(Item {
                    kind: Kind::Skill,
                    name,
                    source: sj.display().to_string(),
                    scope: origin.into(),
                    enabled: !is_excluded,
                    est_tokens: est,
                    est_source: "frontmatter".into(),
                    controllable: if controllable { "yes" } else { "no" }.into(),
                    note: Some("declared in skills.json (toggled via `exclude`)".into()),
                });
            }
        }
    }

    // ---- 5. Standalone Agents ----------------------------------------------
    let mut agent_dirs: Vec<(PathBuf, &'static str)> = vec![(env.agy_user_agents(), "user")];
    if scope == Scope::Project {
        for pdir in env.agy_project_dirs() {
            agent_dirs.push((pdir.join("agents"), "project"));
        }
    }
    for (dir, origin) in agent_dirs {
        for f in dir_entries(&dir) {
            if !f.is_file() || f.extension().is_none_or(|e| e != "md") {
                continue;
            }
            let stem = f
                .file_stem()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let name = frontmatter_name(&f).unwrap_or(stem);
            let est = tokens(listing_chars(&f, &name));
            out.push(Item {
                kind: Kind::Agent,
                name,
                source: f.display().to_string(),
                scope: origin.into(),
                enabled: true,
                est_tokens: est,
                est_source: "frontmatter".into(),
                controllable: "no".into(),
                note: Some(
                    "edit model with `kanban-kit --agent antigravity agent <name> --model ...`"
                        .into(),
                ),
            });
        }
    }

    Ok(out)
}

// ---- Safe minimal edits (`patch.rs` + backup + manifest) -------------------

/// Human-readable label for a boolean toggle (`enabled` or `disabled`).
fn state(enable: bool) -> &'static str {
    if enable {
        "enabled"
    } else {
        "disabled"
    }
}

/// Apply one on/off change to Antigravity configuration files.
pub fn apply_change(docs: &mut Docs, ch: &Change, notes: &mut Vec<String>) -> Result<()> {
    names::validate(ch.kind, &ch.name)?;
    match ch.kind {
        Kind::Plugin => toggle_plugin(docs, ch, notes),
        Kind::Mcp => toggle_mcp(docs, ch, notes),
        Kind::Hook => toggle_hook(docs, ch, notes),
        Kind::Skill => toggle_skill(docs, ch, notes),
        Kind::Agent => Err(KitError::User(
            "Antigravity has no per-agent on/off switch in config; package agents in a plugin to toggle them, or use `kanban-kit --agent antigravity agent <name> --model ...`".into(),
        )),
        Kind::Tool => Err(KitError::User(
            "Antigravity has no file-based toggle for built-in tools".into(),
        )),
        Kind::Connector | Kind::Desktop => Err(KitError::User(format!(
            "{} is a Claude Code concept and does not apply to Antigravity",
            ch.kind.as_str()
        ))),
    }
}

/// Toggle a user or project Antigravity plugin on or off.
fn toggle_plugin(docs: &mut Docs, ch: &Change, notes: &mut Vec<String>) -> Result<()> {
    match ch.target {
        Target::User => {
            let cfg_path = docs.env.agy_config_json();
            let rule = format!("agy.plugin:{}", ch.name);
            let cur_v = {
                let doc = docs.get(&cfg_path, true)?;
                get_path(&doc.value, &["plugins", &ch.name, "enabled"]).cloned()
            };
            let user_dir = docs.env.agy_user_plugins().join(&ch.name);
            let ships_off = if plugin_manifest(&user_dir).is_some() {
                plugin_ships_disabled(&user_dir)
            } else {
                plugin_ships_disabled(&docs.env.agy_builtin_plugins().join(&ch.name))
            };
            let effective = cur_v
                .as_ref()
                .and_then(Value::as_bool)
                .unwrap_or(!ships_off);
            if effective == ch.enable {
                notes.push(format!(
                    "no change: plugin {} is already {} in {}",
                    ch.name,
                    state(ch.enable),
                    cfg_path.display()
                ));
                return Ok(());
            }
            let doc = docs.get(&cfg_path, true)?;
            ensure_obj(&mut doc.value, &["plugins", &ch.name])?
                .insert("enabled".into(), Value::Bool(ch.enable));
            changes::own(docs, &cfg_path, &rule, cur_v)?;
            Ok(())
        }
        Target::Shared => {
            let found_manifest = docs
                .env
                .agy_project_dirs()
                .into_iter()
                .find_map(|d| plugin_manifest(&d.join("plugins").join(&ch.name)));
            let Some(manifest_path) = found_manifest else {
                return Err(KitError::User(format!(
                    "no project plugin {:?} under {}; user/built-in Antigravity plugins are switched with --scope user",
                    ch.name,
                    docs.env.agy_project_plugins().display()
                )));
            };
            notes.push(format!(
                "warning: this writes the committed {} and affects your whole team",
                manifest_path.display()
            ));
            let rule = format!("agy.project-plugin:{}", ch.name);
            let cur_v = {
                let doc = docs.get(&manifest_path, true)?;
                doc.value.get("disabled").cloned()
            };
            let currently_disabled = cur_v.as_ref().and_then(Value::as_bool).unwrap_or(false);
            if currently_disabled != ch.enable {
                notes.push(format!(
                    "no change: project plugin {} is already {} in {}",
                    ch.name,
                    state(ch.enable),
                    manifest_path.display()
                ));
                return Ok(());
            }
            if !ch.enable {
                let doc = docs.get(&manifest_path, true)?;
                doc.value
                    .as_object_mut()
                    .ok_or_else(|| KitError::User(format!("{} is not a JSON object", manifest_path.display())))?
                    .insert("disabled".into(), Value::Bool(true));
                changes::own(docs, &manifest_path, &rule, cur_v)?;
            } else {
                let prev = changes::owned_prev(docs, &manifest_path, &rule)?;
                let doc = docs.get(&manifest_path, true)?;
                let obj = doc.value.as_object_mut().ok_or_else(|| {
                    KitError::User(format!("{} is not a JSON object", manifest_path.display()))
                })?;
                match prev {
                    Some(p) => {
                        obj.insert("disabled".into(), p);
                    }
                    None => {
                        obj.shift_remove("disabled");
                    }
                }
                changes::disown(docs, &manifest_path, &rule)?;
            }
            Ok(())
        }
        Target::Local => Err(KitError::User(
            "Antigravity plugins have no git-ignored local override: use --scope user (for global/built-in plugins) or --scope project --shared (for project plugins in .agents/plugins/)".into(),
        )),
    }
}

/// Toggle a global Antigravity MCP server in `mcp_config.json`.
fn toggle_mcp(docs: &mut Docs, ch: &Change, notes: &mut Vec<String>) -> Result<()> {
    if ch.target != Target::User {
        return Err(KitError::User(
            "Antigravity MCP servers are configured globally in ~/.gemini/config/mcp_config.json; use --scope user".into(),
        ));
    }
    let mcp_path = docs.env.agy_mcp_config();
    if !mcp_path.is_file() {
        return Err(KitError::User(format!(
            "{} does not exist; no Antigravity MCP servers are configured",
            mcp_path.display()
        )));
    }
    let rule = format!("agy.mcp:{}", ch.name);
    let (exists, cur_v) = {
        let doc = docs.get(&mcp_path, true)?;
        let srv = get_path(&doc.value, &["mcpServers", &ch.name]);
        (srv.is_some(), srv.and_then(|s| s.get("disabled")).cloned())
    };
    if !exists {
        return Err(KitError::User(format!(
            "no MCP server {:?} in {}",
            ch.name,
            mcp_path.display()
        )));
    }
    let currently_disabled = cur_v.as_ref().and_then(Value::as_bool).unwrap_or(false);
    if currently_disabled != ch.enable {
        notes.push(format!(
            "no change: MCP server {} is already {} in {}",
            ch.name,
            state(ch.enable),
            mcp_path.display()
        ));
        return Ok(());
    }
    if !ch.enable {
        let doc = docs.get(&mcp_path, true)?;
        ensure_obj(&mut doc.value, &["mcpServers", &ch.name])?
            .insert("disabled".into(), Value::Bool(true));
        changes::own(docs, &mcp_path, &rule, cur_v)?;
    } else {
        let prev = changes::owned_prev(docs, &mcp_path, &rule)?;
        let doc = docs.get(&mcp_path, true)?;
        let obj = ensure_obj(&mut doc.value, &["mcpServers", &ch.name])?;
        match prev {
            Some(p) => {
                obj.insert("disabled".into(), p);
            }
            None => {
                obj.shift_remove("disabled");
            }
        }
        changes::disown(docs, &mcp_path, &rule)?;
        // Also clear any stale `kanban skill --mcp-off` ownership record.
        let (f, r) = mcp_off_record(docs.env, &ch.name);
        changes::disown(docs, &f, &r)?;
    }
    Ok(())
}

/// Toggle a named Antigravity hook in user or project `hooks.json`.
fn toggle_hook(docs: &mut Docs, ch: &Change, notes: &mut Vec<String>) -> Result<()> {
    let hf = match ch.target {
        Target::User => docs.env.agy_user_hooks(),
        Target::Shared => {
            notes.push(
                "warning: this writes the committed .agents/hooks.json and affects your whole team"
                    .into(),
            );
            docs.env
                .agy_project_dirs()
                .into_iter()
                .map(|d| d.join("hooks.json"))
                .find(|p| p.is_file())
                .unwrap_or_else(|| docs.env.agy_project_hooks())
        }
        Target::Local => {
            return Err(KitError::User(
                "Antigravity project hooks live in .agents/hooks.json (committed): use --scope project --shared or --scope user".into(),
            ));
        }
    };
    if !hf.is_file() {
        return Err(KitError::User(format!(
            "{} does not exist; no Antigravity hooks are configured at this scope",
            hf.display()
        )));
    }
    let rule = format!("agy.hook:{}", ch.name);
    let (exists, cur_v) = {
        let doc = docs.get(&hf, true)?;
        let entry = doc.value.get(&ch.name).and_then(Value::as_object);
        (
            entry.is_some(),
            entry.and_then(|o| o.get("enabled")).cloned(),
        )
    };
    if !exists {
        return Err(KitError::User(format!(
            "no hook {:?} in {}",
            ch.name,
            hf.display()
        )));
    }
    let currently_enabled = cur_v.as_ref().and_then(Value::as_bool).unwrap_or(true);
    if currently_enabled == ch.enable {
        notes.push(format!(
            "no change: hook {} is already {} in {}",
            ch.name,
            state(ch.enable),
            hf.display()
        ));
        return Ok(());
    }
    let doc = docs.get(&hf, true)?;
    ensure_obj(&mut doc.value, &[&ch.name])?.insert("enabled".into(), Value::Bool(ch.enable));
    changes::own(docs, &hf, &rule, cur_v)?;
    Ok(())
}

/// Toggle an Antigravity skill via `skills.json` exclude or user-skill stash.
fn toggle_skill(docs: &mut Docs, ch: &Change, notes: &mut Vec<String>) -> Result<()> {
    let sj = match ch.target {
        Target::User => docs.env.agy_user_skills_json(),
        Target::Shared => docs
            .env
            .agy_project_dirs()
            .into_iter()
            .map(|d| d.join("skills.json"))
            .find(|p| p.is_file())
            .unwrap_or_else(|| docs.env.agy_project_skills_json()),
        Target::Local => {
            return Err(KitError::User(
                "Antigravity skills have no git-ignored local override: use --scope user (standalone/stashed skills) or --scope project --shared (skills.json)".into(),
            ));
        }
    };

    // 1. If `skills.json` exists and declares this skill, toggle it via `exclude`.
    if sj.is_file() {
        let cfg_dir = sj.parent().unwrap_or_else(|| Path::new(".")).to_path_buf();
        let env_snap = docs.env.clone();
        let found: Option<(usize, String)> = {
            let doc = docs.get(&sj, true)?;
            let mut hit = None;
            if let Some(entries) = doc.value.get("entries").and_then(Value::as_array) {
                for (idx, entry) in entries.iter().enumerate() {
                    let Some(raw) = entry.get("path").and_then(Value::as_str) else {
                        continue;
                    };
                    let resolved = resolve_entry_path(&env_snap, &cfg_dir, raw);
                    for d in dir_entries(&resolved) {
                        let md = d.join("SKILL.md");
                        if !md.is_file() {
                            continue;
                        }
                        let folder = d
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        let name = frontmatter_name(&md).unwrap_or_else(|| folder.clone());
                        if folder == ch.name || name == ch.name {
                            hit = Some((idx, folder));
                            break;
                        }
                    }
                    if hit.is_some() {
                        break;
                    }
                }
            }
            hit
        };
        if let Some((idx, folder)) = found {
            if ch.target == Target::Shared {
                notes.push(
                    "warning: this writes the committed .agents/skills.json and affects your whole team"
                        .into(),
                );
            }
            let rule = format!("agy.skill:{folder}");
            let doc = docs.get(&sj, true)?;
            let entry = doc
                .value
                .get_mut("entries")
                .and_then(Value::as_array_mut)
                .and_then(|a| a.get_mut(idx))
                .and_then(Value::as_object_mut)
                .ok_or_else(|| KitError::User(format!("malformed entries in {}", sj.display())))?;
            let is_excluded = entry
                .get("exclude")
                .and_then(Value::as_array)
                .is_some_and(|a| {
                    a.iter().any(|x| {
                        x.as_str() == Some(folder.as_str()) || x.as_str() == Some(ch.name.as_str())
                    })
                });
            if is_excluded != ch.enable {
                notes.push(format!(
                    "no change: skill {} is already {} in {}",
                    ch.name,
                    state(ch.enable),
                    sj.display()
                ));
                return Ok(());
            }
            if !ch.enable {
                let arr = entry
                    .entry("exclude".to_string())
                    .or_insert_with(|| Value::Array(Vec::new()));
                let a = arr.as_array_mut().ok_or_else(|| {
                    KitError::User(format!("exclude in {} is not an array", sj.display()))
                })?;
                a.push(json!(folder));
                changes::own(docs, &sj, &rule, None)?;
            } else {
                if let Some(arr) = entry.get_mut("exclude").and_then(Value::as_array_mut) {
                    arr.retain(|x| {
                        x.as_str() != Some(folder.as_str()) && x.as_str() != Some(ch.name.as_str())
                    });
                    if arr.is_empty() {
                        entry.shift_remove("exclude");
                    }
                }
                changes::disown(docs, &sj, &rule)?;
            }
            return Ok(());
        }
    }

    // 2. Standalone user skills: stash to / restore from `~/.gemini/config/kanban-kit/disabled-skills/`.
    if ch.target == Target::User {
        return toggle_user_skill_stash(docs, ch, notes);
    }

    Err(KitError::User(format!(
        "skill {:?} is not declared in {}; standalone project skill folders are not moved by kanban-kit (declare them in .agents/skills.json or package as a plugin)",
        ch.name,
        sj.display()
    )))
}

/// Read stashed user skill records from the Antigravity manifest: `(name, orig_dir, stash_dir)`.
fn stashed_skills(env: &Env) -> Vec<(String, PathBuf, PathBuf)> {
    let Some(m) = fs::read_to_string(env.manifest())
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok())
    else {
        return Vec::new();
    };
    m.get("owned")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|e| {
                    let name = e["rule"].as_str()?.strip_prefix("agy.skill-stash:")?;
                    let orig = e.get("prev")?.get("orig")?.as_str()?;
                    let stash = e.get("prev")?.get("stash")?.as_str()?;
                    Some((name.to_string(), PathBuf::from(orig), PathBuf::from(stash)))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Locate an active standalone user skill folder matching `wanted`.
fn find_user_skill_dir(env: &Env, wanted: &str) -> Option<(String, String, PathBuf)> {
    for dir in [env.agy_user_skills(), env.agy_alt_user_skills()] {
        for d in dir_entries(&dir) {
            let md = d.join("SKILL.md");
            if !md.is_file() {
                continue;
            }
            let folder = d
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let name = frontmatter_name(&md).unwrap_or_else(|| folder.clone());
            if name == wanted || folder == wanted {
                return Some((name, folder, d));
            }
        }
    }
    None
}

/// Disable or re-enable a standalone user skill by stashing/restoring its folder.
fn toggle_user_skill_stash(docs: &mut Docs, ch: &Change, notes: &mut Vec<String>) -> Result<()> {
    let active = find_user_skill_dir(docs.env, &ch.name);
    let stashed = stashed_skills(docs.env).into_iter().find(|(n, orig, _)| {
        n == &ch.name
            || orig
                .file_name()
                .and_then(|f| f.to_str())
                .is_some_and(|f| f == ch.name)
    });

    if !ch.enable {
        if let Some((name, folder, orig_dir)) = active {
            if fs::symlink_metadata(&orig_dir)
                .map(|m| m.file_type().is_symlink())
                .unwrap_or(false)
            {
                return Err(KitError::User(format!(
                    "{} is a symlink; kanban-kit will not move it",
                    orig_dir.display()
                )));
            }
            let stash_dir = docs.env.agy_disabled_skills().join(&folder);
            if fs::symlink_metadata(&stash_dir).is_ok() {
                return Err(KitError::Conflict(format!(
                    "{} already exists in the stash folder; remove or restore it first",
                    stash_dir.display()
                )));
            }
            let rule = format!("agy.skill-stash:{name}");
            changes::own(
                docs,
                &orig_dir,
                &rule,
                Some(json!({
                    "orig": orig_dir.to_string_lossy(),
                    "stash": stash_dir.to_string_lossy(),
                    "folder": folder,
                })),
            )?;
            notes.push(format!(
                "stash skill {name}: {} -> {} (re-enable anytime to restore)",
                orig_dir.display(),
                stash_dir.display()
            ));
            docs.moves.push(DirMove {
                from: orig_dir,
                to: stash_dir,
            });
            return Ok(());
        }
        if let Some((name, _, stash_dir)) = stashed {
            if stash_dir.is_dir() {
                notes.push(format!(
                    "no change: skill {name} is already disabled (stashed in {})",
                    stash_dir.display()
                ));
                return Ok(());
            }
        }
        return Err(KitError::User(format!(
            "no standalone user skill {:?} found in {} or {}",
            ch.name,
            docs.env.agy_user_skills().display(),
            docs.env.agy_alt_user_skills().display()
        )));
    }

    // enable == true
    if let Some((name, orig_dir, stash_dir)) = stashed {
        if active.is_some() || fs::symlink_metadata(&orig_dir).is_ok() {
            return Err(KitError::Conflict(format!(
                "{} already exists on disk; cannot restore stashed copy from {} without overwriting",
                orig_dir.display(),
                stash_dir.display()
            )));
        }
        if !stash_dir.is_dir() {
            return Err(KitError::User(format!(
                "stashed skill folder {} is missing on disk; nothing to restore",
                stash_dir.display()
            )));
        }
        let rule = format!("agy.skill-stash:{name}");
        changes::disown(docs, &orig_dir, &rule)?;
        notes.push(format!(
            "restore skill {name}: {} -> {}",
            stash_dir.display(),
            orig_dir.display()
        ));
        docs.moves.push(DirMove {
            from: stash_dir,
            to: orig_dir,
        });
        return Ok(());
    }
    if active.is_some() {
        notes.push(format!("no change: skill {} is already enabled", ch.name));
        return Ok(());
    }
    Err(KitError::User(format!(
        "skill {:?} is not stashed by kanban-kit and was not found in {}",
        ch.name,
        docs.env.agy_user_skills().display()
    )))
}

// ---- Kanban skill / MCP tracking for Antigravity ---------------------------

/// Manifest key recording an Antigravity MCP server turned off by `kanban-kit`.
fn mcp_off_record(env: &Env, name: &str) -> (PathBuf, String) {
    (env.agy_mcp_config(), format!("agy.mcp-off:{name}"))
}

/// True if `kanban-kit` recorded turning this Antigravity MCP server off.
pub fn mcp_turned_off_by_kit(docs: &mut Docs, name: &str) -> Result<bool> {
    let (file, rule) = mcp_off_record(docs.env, name);
    changes::owned(docs, &file, &rule)
}

/// Forget any manifest record that `kanban-kit` turned this Antigravity MCP server off.
pub fn mcp_forget_off(docs: &mut Docs, name: &str) -> Result<()> {
    let (file, rule) = mcp_off_record(docs.env, name);
    changes::disown(docs, &file, &rule)
}

/// Turn an Antigravity MCP server off and record that `kanban-kit` did it.
pub fn mcp_off_by_kit(docs: &mut Docs, ch: &Change, notes: &mut Vec<String>) -> Result<()> {
    let user_ch = Change {
        kind: Kind::Mcp,
        name: ch.name.clone(),
        enable: false,
        target: Target::User,
    };
    let before = notes.len();
    toggle_mcp(docs, &user_ch, notes)?;
    if !notes[before..].iter().any(|n| n.starts_with("no change")) {
        let (file, rule) = mcp_off_record(docs.env, &ch.name);
        changes::own(docs, &file, &rule, None)?;
    }
    Ok(())
}

/// Turn an Antigravity MCP server back on and drop the kit's off-record.
pub fn mcp_on_by_kit(docs: &mut Docs, ch: &Change, notes: &mut Vec<String>) -> Result<()> {
    let user_ch = Change {
        kind: Kind::Mcp,
        name: ch.name.clone(),
        enable: true,
        target: Target::User,
    };
    toggle_mcp(docs, &user_ch, notes)?;
    let (file, rule) = mcp_off_record(docs.env, &ch.name);
    changes::disown(docs, &file, &rule)
}

// ---- Memory / Rules (read-only) --------------------------------------------

/// Collect Antigravity memory and always-on rule files with size and token estimates.
pub fn memory_files(env: &Env) -> Vec<MemFile> {
    let mut cands: Vec<(PathBuf, &'static str, Option<&'static str>)> = vec![
        (env.home.join(".gemini/GEMINI.md"), "user", None),
        (env.project_top.join("GEMINI.md"), "project", None),
        (env.project_top.join("AGENTS.md"), "project", None),
    ];
    for f in dir_entries(&env.agy_user_rules()) {
        if f.is_file() && f.extension().is_some_and(|e| e == "md") {
            cands.push((f, "user", None));
        }
    }
    for pdir in env.agy_project_dirs() {
        for f in dir_entries(&pdir.join("rules")) {
            if f.is_file() && f.extension().is_some_and(|e| e == "md") {
                cands.push((f, "project", None));
            }
        }
    }
    let mut out = Vec::new();
    let mut seen: BTreeSet<PathBuf> = BTreeSet::new();
    for (path, scope, note) in cands {
        let canon = path.canonicalize().unwrap_or_else(|_| path.clone());
        if !seen.insert(canon) {
            continue;
        }
        let Ok(text) = read_bounded(&path, 4_000_000) else {
            continue;
        };
        let chars = text.chars().count();
        let lines = text.lines().count();
        let mut cap_end = text.len().min(RULE_FILE_CAP as usize);
        while cap_end > 0 && !text.is_char_boundary(cap_end) {
            cap_end -= 1;
        }
        let capped_chars = text[..cap_end].chars().count();
        out.push(MemFile {
            path,
            scope,
            lines,
            chars,
            est_tokens: tokens(capped_chars),
            long: lines > LONG_LINES,
            note,
        });
    }
    out
}

// ---- Context report --------------------------------------------------------

/// Build the estimated start-context report for Antigravity with optional what-if toggles.
pub fn context_report(
    engine: &Engine,
    scope: Scope,
    what: &[WhatIf],
    extra_window: Option<u64>,
) -> Result<Report> {
    let items = load_items(&engine.env, scope)?;
    let mem_tokens: u64 = memory_files(&engine.env)
        .iter()
        .filter(|m| scope == Scope::Project || m.scope == "user")
        .map(|m| m.est_tokens)
        .sum();
    let enabled_items: u64 = items
        .iter()
        .filter(|i| i.enabled)
        .map(|i| i.est_tokens)
        .sum();
    let now = enabled_items + mem_tokens;
    let d = delta(&items, what)?;
    let w = windows_with(extra_window);
    let after = (!what.is_empty()).then(|| snapshot((now as i64 + d).max(0) as u64, &w));
    let mut pieces: Vec<Piece> = items
        .iter()
        .map(|i| Piece {
            kind: i.kind.as_str().to_string(),
            name: i.name.clone(),
            tokens: i.est_tokens,
            source: i.est_source.clone(),
            enabled: i.enabled,
        })
        .collect();
    pieces.sort_by(|a, b| b.tokens.cmp(&a.tokens).then(a.name.cmp(&b.name)));
    Ok(Report {
        now: snapshot(now, &w),
        method: "estimated".into(),
        sessions: 0,
        other_projects: false,
        fixed: None,
        after,
        delta: d,
        pieces,
    })
}

// ---- Subagent frontmatter adaptation & editing -----------------------------

/// Adapt a plain-text Claude Code agent `.md` file from `bundles/` into Antigravity's
/// native subagent frontmatter format (`model: flash|inherit|pro`, `subagent: true`,
/// `mainAgent: false`, `tools: [read_file, run_command]` when write tools were disallowed).
pub fn adapt_agent_md(claude_md: &str) -> String {
    let stripped = claude_md.trim_start_matches('\u{feff}');
    let normalized = stripped.replace("\r\n", "\n");
    let Some(rest) = normalized.strip_prefix("---\n") else {
        return claude_md.to_string();
    };
    let mut fm_lines: Vec<&str> = Vec::new();
    let mut close_offset: Option<usize> = None;
    let mut pos = 0usize;
    for raw_line in rest.split_inclusive('\n') {
        let line = raw_line.trim_end_matches('\n');
        if line == "---" {
            close_offset = Some(pos + raw_line.len());
            break;
        }
        fm_lines.push(line);
        pos += raw_line.len();
    }
    let Some(after_pos) = close_offset else {
        return claude_md.to_string();
    };
    let after = &rest[after_pos..];

    let mut out_lines: Vec<String> = Vec::new();
    let mut read_only = false;
    let mut skipping_disallowed = false;
    let mut has_subagent = false;
    let mut has_main_agent = false;
    let mut has_tools = false;
    for line in fm_lines {
        let is_top_level = !line.starts_with(' ') && !line.starts_with('\t') && !line.is_empty();
        if skipping_disallowed {
            if is_top_level {
                skipping_disallowed = false;
            } else {
                if line.contains("Edit") || line.contains("Write") {
                    read_only = true;
                }
                continue;
            }
        }
        if is_top_level {
            if let Some(val) = line.strip_prefix("model:") {
                let m = val.trim().trim_matches('"').trim_matches('\'');
                let mapped = match m {
                    "haiku" => "flash_lite",
                    "sonnet" => "flash",
                    "opus" => "pro",
                    other => other,
                };
                out_lines.push(format!("model: {mapped}"));
                continue;
            }
            if line.starts_with("effort:") {
                continue;
            }
            if let Some(val) = line.strip_prefix("disallowedTools:") {
                if val.contains("Edit") || val.contains("Write") {
                    read_only = true;
                }
                skipping_disallowed = true;
                continue;
            }
            if line.starts_with("subagent:") {
                has_subagent = true;
            } else if line.starts_with("mainAgent:") {
                has_main_agent = true;
            } else if line.starts_with("tools:") {
                has_tools = true;
            }
        }
        out_lines.push(line.to_string());
    }
    if !has_subagent {
        out_lines.push("subagent: true".into());
    }
    if !has_main_agent {
        out_lines.push("mainAgent: false".into());
    }
    if read_only && !has_tools {
        out_lines.push("tools: [read_file, run_command]".into());
    }
    format!("---\n{}\n---\n{}", out_lines.join("\n"), after)
}

/// Adapt any bundle file (`skills/`, `agents/`, `rules/`) for Antigravity before installing.
pub fn adapt_bundle_text(dest: crate::install::Dest, path: &str, text: &str) -> String {
    let base = if dest == crate::install::Dest::Agents {
        adapt_agent_md(text)
    } else {
        text.to_string()
    };
    let mut out = base
        .replace("~/.claude/CLAUDE.md", "~/.gemini/GEMINI.md")
        .replace("CLAUDE.local.md", ".agents/rules/kanban-kit-local.md")
        .replace("CLAUDE.md", "GEMINI.md")
        .replace("~/.claude/", "~/.gemini/")
        .replace("~/.claude", "~/.gemini")
        .replace(".claude/", ".agents/")
        .replace("Claude Code", "Antigravity")
        .replace("Claude sessions", "Antigravity sessions")
        .replace("claude -p", "agy -p");
    if dest == crate::install::Dest::Skills && path.ends_with("kk-setup/SKILL.md") {
        out = out
            .replace(
                "kanban-kit setups ",
                "kanban-kit --agent antigravity setups ",
            )
            .replace("kanban-kit jobs ", "kanban-kit --agent antigravity jobs ")
            .replace("kanban-kit inbox ", "kanban-kit --agent antigravity inbox ");
    }
    out
}

/// Validate an Antigravity subagent model alias or full model id.
fn check_agy_model(m: &str) -> Result<()> {
    if AGY_MODEL_ALIASES.contains(&m) {
        return Ok(());
    }
    if m.is_empty()
        || m.len() > 120
        || !m
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err(KitError::User(format!(
            "invalid Antigravity model {m:?} (expected flash_lite, flash, pro, inherit, or a model id)"
        )));
    }
    Ok(())
}

/// Find an Antigravity agent `.md` file by name at user or project `--shared` scope.
/// Searches standalone `agents/` first, then installed plugins' `agents/`.
pub fn find_agent_path(env: &Env, name: &str, t: Target) -> Result<PathBuf> {
    names::validate(Kind::Agent, name)?;
    let (standalone_dir, plugins_dir) = match t {
        Target::User => (env.agy_user_agents(), env.agy_user_plugins()),
        Target::Shared => (
            env.agy_project_dir().join("agents"),
            env.agy_project_plugins(),
        ),
        Target::Local => {
            return Err(KitError::User(
                "Antigravity agent files have no git-ignored project folder: use --shared (.agents/) or --scope user".into(),
            ));
        }
    };
    let direct = standalone_dir.join(format!("{name}.md"));
    if !matches!(Docs::disk(&direct), Disk::Missing) {
        return Ok(direct);
    }
    for pdir in dir_entries(&plugins_dir) {
        let cand = pdir.join("agents").join(format!("{name}.md"));
        if !matches!(Docs::disk(&cand), Disk::Missing) {
            return Ok(cand);
        }
    }
    Err(KitError::User(format!(
        "no Antigravity agent file {name}.md in {} or {}/<plugin>/agents",
        standalone_dir.display(),
        plugins_dir.display()
    )))
}

/// Return the current model and file path of an Antigravity subagent.
pub fn current_agent(
    env: &Env,
    name: &str,
    t: Target,
) -> Result<(Option<String>, Option<Vec<String>>, PathBuf)> {
    let p = find_agent_path(env, name, t)?;
    let text = fs::read_to_string(&p).map_err(|e| KitError::io(&p, e))?;
    let fm = agentcfg::parse(&text).map_err(|e| KitError::User(format!("{}: {e}", p.display())))?;
    Ok((fm.model(&text), None, p))
}

/// Stage a model change for an Antigravity subagent definition file.
pub fn edit_agent(docs: &mut Docs, e: &AgentEdit, notes: &mut Vec<String>) -> Result<()> {
    if e.deny.is_some() {
        return Err(KitError::User(
            "Antigravity subagents use a `tools:` allowlist rather than `disallowedTools`; edit `--model` here or edit `tools:` in the agent file directly".into(),
        ));
    }
    let path = find_agent_path(docs.env, &e.name, e.target)?;
    let before = {
        let td = docs.text(&path)?;
        td.orig.clone().expect("the file exists")
    };
    let wrap = |m: KitError| match m {
        KitError::User(s) => {
            KitError::User(format!("{}: {s}; nothing was written", path.display()))
        }
        o => o,
    };
    let mut text = before.clone();
    if let Some(m) = &e.model {
        if let Some(v) = m {
            check_agy_model(v)?;
        }
        let fm = agentcfg::parse(&text).map_err(wrap)?;
        text = fm.set(&text, "model", m.as_deref());
    }
    if text == before {
        notes.push(format!("no change: {}", path.display()));
        return Ok(());
    }
    docs.text(&path)?.new = Some(text.clone());
    crate::install::refresh_recorded_hash(docs, &path, &before, &text)
}

/// Generate Antigravity `<plugin>/hooks.json` content for a bundle that declares hooks.
pub fn bundle_hooks_json(bundle_name: &str, hook_cmd: &str) -> Option<String> {
    let v = match bundle_name {
        "session-tick" => json!({
            "session-tick": {
                "SessionStart": [
                    {
                        "type": "command",
                        "command": format!("{hook_cmd} --agent antigravity jobs tick --quiet || true"),
                        "timeout": 5
                    }
                ]
            }
        }),
        "end-check" => json!({
            "end-check": {
                "Stop": [
                    {
                        "type": "command",
                        "command": format!("{hook_cmd} --agent antigravity hook end-check || true"),
                        "timeout": 30
                    }
                ]
            }
        }),
        "limit-agents" => json!({
            "limit-agents": {
                "PreToolUse": [
                    {
                        "matcher": "invoke_subagent",
                        "hooks": [
                            {
                                "type": "command",
                                "command": format!("{hook_cmd} --agent antigravity hook agent-limit || true"),
                                "timeout": 5
                            }
                        ]
                    }
                ],
                "PostToolUse": [
                    {
                        "matcher": "invoke_subagent|manage_subagents",
                        "hooks": [
                            {
                                "type": "command",
                                "command": format!("{hook_cmd} --agent antigravity hook agent-limit || true"),
                                "timeout": 5
                            }
                        ]
                    }
                ],
                "Stop": [
                    {
                        "type": "command",
                        "command": format!("{hook_cmd} --agent antigravity hook agent-limit || true"),
                        "timeout": 5
                    }
                ]
            }
        }),
        _ => return None,
    };
    let mut s = serde_json::to_string_pretty(&v).ok()?;
    s.push('\n');
    Some(s)
}

/// Extract the last assistant reply text from an Antigravity `transcript.jsonl` file.
fn last_assistant_reply(transcript_path: &Path) -> Option<String> {
    let text = read_bounded(transcript_path, 4 * 1024 * 1024).ok()?;
    for line in text.lines().rev() {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if v.get("type").and_then(Value::as_str) == Some("PLANNER_RESPONSE") {
            if let Some(c) = v
                .get("content")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return Some(c.to_string());
            }
        }
    }
    None
}

/// Handle an Antigravity `Stop` hook for `end-check`: reads the last reply and asks `agy -p`.
/// Always fails open (returns `None` on any error or when continuation is already active).
pub fn handle_end_check(input: &str) -> Option<String> {
    let v: Value = serde_json::from_str(input).ok()?;
    if v.get("continuationActive").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    if let Some(reason) = v.get("terminationReason").and_then(Value::as_str) {
        if reason != "NO_TOOL_CALL" {
            return None;
        }
    }
    let transcript = v.get("transcriptPath").and_then(Value::as_str)?;
    let last_msg = last_assistant_reply(Path::new(transcript))?;
    let bundle = crate::bundles::find("end-check").ok()?;
    let prompt = bundle.hooks.first()?.prompt.as_deref()?;
    let payload = json!({
        "stop_hook_active": false,
        "last_assistant_message": last_msg,
    })
    .to_string();
    let instructions = prompt.replace("$ARGUMENTS", "");
    let schema = json!({
        "type": "object",
        "properties": {
            "ok": { "type": "boolean" },
            "reason": { "type": "string" }
        },
        "required": ["ok"]
    });
    let call = crate::runner::Call {
        binary: crate::runner::agy_binary(),
        model: "flash_lite",
        instructions: &instructions,
        schema: &schema,
        stdin: &payload,
        max_budget_usd: 0.05,
        timeout_secs: 25,
    };
    let reply = crate::runner::call_for(crate::paths::Harness::Antigravity, &call).ok()?;
    if reply.value.get("ok").and_then(Value::as_bool) == Some(false) {
        let reason = reply
            .value
            .get("reason")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())?;
        return Some(
            json!({
                "decision": "continue",
                "reason": reason,
            })
            .to_string(),
        );
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::Harness;

    #[test]
    fn adapt_agent_md_maps_models_and_tools() {
        let src = "\
---
name: kk-explorer
description: Searches code across files.
model: haiku
effort: medium
disallowedTools: Edit, Write, Agent
---
You search and read; you never change anything.
";
        let out = adapt_agent_md(src);
        assert!(out.contains("name: kk-explorer\n"));
        assert!(out.contains("model: flash_lite\n"));
        assert!(!out.contains("effort:"));
        assert!(!out.contains("disallowedTools:"));
        assert!(out.contains("subagent: true\n"));
        assert!(out.contains("mainAgent: false\n"));
        assert!(out.contains("tools: [read_file, run_command]\n"));
        assert!(out.ends_with("You search and read; you never change anything.\n"));
    }

    #[test]
    fn adapt_agent_md_maps_sonnet_and_opus() {
        let s = "---\nname: a\nmodel: sonnet\n---\nbody\n";
        assert!(adapt_agent_md(s).contains("model: flash\n"));
        let o = "---\nname: b\nmodel: opus\n---\nbody\n";
        assert!(adapt_agent_md(o).contains("model: pro\n"));
    }

    #[test]
    fn toggle_plugin_and_mcp_preserve_formatting_and_record_manifest() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        let proj = dir.path().join("proj");
        fs::create_dir_all(&proj).unwrap();

        let cfg = home.join(".gemini/config/config.json");
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        let orig_cfg = "{\n  \"plugins\": {\n    \"demo\": {\n      \"installProvenance\": {\n        \"installedAt\": \"2026-12-10T00:00:00Z\"\n      }\n    }\n  },\n  \"userSettings\": {\n    \"fontSize\": 14\n  }\n}\n";
        fs::write(&cfg, orig_cfg).unwrap();

        let mcp = home.join(".gemini/config/mcp_config.json");
        let orig_mcp = "{\n  \"mcpServers\": {\n    \"kanban\": {\n      \"command\": \"kanban-mcp\",\n      \"env\": {\n        \"PORT\": \"3000\"\n      }\n    }\n  }\n}\n";
        fs::write(&mcp, orig_mcp).unwrap();

        let env = Env::with_harness(home.clone(), &proj, Harness::Antigravity);
        let eng = Engine::new(env.clone());

        // Disable plugin
        let (_plan, written) = eng
            .apply(&[Change {
                kind: Kind::Plugin,
                name: "demo".into(),
                enable: false,
                target: Target::User,
            }])
            .unwrap();
        assert!(!written.is_empty());
        let after_cfg = fs::read_to_string(&cfg).unwrap();
        assert!(after_cfg.contains("\"enabled\": false"));
        assert!(after_cfg.contains("\"installProvenance\""));
        assert!(after_cfg.contains("\"fontSize\": 14"));
        assert!(env.manifest().is_file());
        assert!(env.backup_dir().is_dir());

        // Disable MCP
        eng.apply(&[Change {
            kind: Kind::Mcp,
            name: "kanban".into(),
            enable: false,
            target: Target::User,
        }])
        .unwrap();
        let after_mcp = fs::read_to_string(&mcp).unwrap();
        assert!(after_mcp.contains("\"disabled\": true"));
        assert!(after_mcp.contains("\"PORT\": \"3000\""));

        // Re-enable MCP removes `disabled`
        eng.apply(&[Change {
            kind: Kind::Mcp,
            name: "kanban".into(),
            enable: true,
            target: Target::User,
        }])
        .unwrap();
        let restored_mcp = fs::read_to_string(&mcp).unwrap();
        assert!(!restored_mcp.contains("\"disabled\""));
    }
}
