//! Applies on/off changes to Claude Code's settings files, recording what kanban-kit added.
use crate::desktop;
use crate::error::{KitError, Result};
use crate::jsondoc::{ensure_arr, ensure_obj, get_path, str_list};
use crate::names;
use crate::paths::Env;
use crate::plan::Docs;
use serde::Serialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The name that switches every claude.ai connector on or off at once.
pub const ALL_CONNECTORS: &str = "all connectors";
/// Built-in MCP servers that are off until enabled (enabledMcpServers).
pub const DEFAULT_OFF_MCP: &[&str] = &["computer-use"];

/// The kinds of item that kanban-kit can switch on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A plugin, switched in its `enabledPlugins` entry.
    Plugin,
    /// An MCP server.
    Mcp,
    /// A skill, switched through its `skillOverrides` entry.
    Skill,
    /// A subagent, switched by denying its `Agent` and `Task` rules.
    Agent,
    /// A claude.ai connector, switched per project in ~/.claude.json, or all of them at once.
    Connector,
    /// A desktop-app tool, switched by denying its `mcp__` rule.
    #[serde(rename = "desktop_tool")]
    Desktop,
    /// A Claude Code built-in tool (Artifact, Workflow, ...): `permissions.deny` removes
    /// it from the request, measured with `claude -p` (docs/research/06).
    Tool,
    /// A named lifecycle hook in Antigravity `hooks.json` (`enabled: bool`).
    Hook,
}

impl Kind {
    /// The short lowercase name of this kind, such as `plugin` or `mcp`.
    pub fn as_str(&self) -> &'static str {
        match self {
            Kind::Plugin => "plugin",
            Kind::Mcp => "mcp",
            Kind::Skill => "skill",
            Kind::Agent => "agent",
            Kind::Connector => "connector",
            Kind::Desktop => "desktop",
            Kind::Tool => "tool",
            Kind::Hook => "hook",
        }
    }
}

/// The settings file a change is written to: the user, local or shared scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Target {
    /// ~/.claude/settings.json
    User,
    /// <main checkout>/.claude/settings.local.json
    Local,
    /// <toplevel>/.claude/settings.json (committed, shared with the team)
    Shared,
}

/// One requested switch: what to change, whether to turn it on, and where.
#[derive(Clone, Debug)]
pub struct Change {
    /// What kind of item this is.
    pub kind: Kind,
    /// The item's name, as Claude Code knows it.
    pub name: String,
    /// True to turn the item on, false to turn it off.
    pub enable: bool,
    /// The scope asked for (user, local, shared); MCP and connector switches may go to ~/.claude.json.
    pub target: Target,
}

/// The settings file for a scope.
pub fn target_path(env: &Env, t: Target) -> PathBuf {
    match t {
        Target::User => env.user_settings(),
        Target::Local => env.local_settings(),
        Target::Shared => env.shared_settings(),
    }
}

/// Settings files whose deny rules apply to a change at this target.
fn rule_files(env: &Env, t: Target) -> Vec<PathBuf> {
    match t {
        Target::User => vec![env.user_settings()],
        _ => vec![
            env.user_settings(),
            env.shared_settings(),
            env.local_settings(),
        ],
    }
}

/// Applies one change to the settings documents and adds what was done to `notes`.
pub fn apply(docs: &mut Docs, ch: &Change, notes: &mut Vec<String>) -> Result<()> {
    if docs.env.harness == crate::paths::Harness::Antigravity {
        return crate::antigravity::apply_change(docs, ch, notes);
    }
    if !(ch.kind == Kind::Connector && ch.name == ALL_CONNECTORS) {
        names::validate(ch.kind, &ch.name)?;
    }
    if ch.target == Target::Shared {
        notes.push(
            "warning: this writes the committed .claude/settings.json and affects your whole team"
                .into(),
        );
    }
    match ch.kind {
        Kind::Plugin => plugin(docs, ch, notes),
        Kind::Skill => skill(docs, ch, notes),
        Kind::Agent => {
            let rules = vec![format!("Agent({})", ch.name), format!("Task({})", ch.name)];
            toggle_deny(docs, ch, &rules, notes)
        }
        Kind::Desktop => {
            let Some(tool) = desktop::find(&ch.name) else {
                return Err(KitError::User(format!(
                    "unknown desktop tool {:?}",
                    ch.name
                )));
            };
            if !tool.lever {
                return Err(KitError::User(format!(
                    "{}: {}. No settings file can switch it off, so kanban-kit does not write anything",
                    tool.name, tool.note
                )));
            }
            notes.push(desktop::EXPERIMENTAL.into());
            let rules = vec![format!("mcp__{}", ch.name)];
            toggle_deny(docs, ch, &rules, notes)
        }
        Kind::Tool => {
            if ch.name.starts_with("mcp__") || ch.name.contains('(') {
                return Err(KitError::User(format!(
                    "{:?} is not a built-in tool name (MCP servers and agents have their own kinds)",
                    ch.name
                )));
            }
            if CORE_TOOLS.contains(&ch.name.as_str()) && !ch.enable {
                notes.push(format!(
                    "warning: {} is a core tool; Claude Code cannot do most work without it",
                    ch.name
                ));
            }
            toggle_deny(docs, ch, std::slice::from_ref(&ch.name), notes)
        }
        Kind::Connector if ch.name == ALL_CONNECTORS => all_connectors(docs, ch, notes),
        Kind::Connector => mcp_in_claude_json(docs, ch, notes),
        Kind::Mcp => mcp(docs, ch, notes),
        Kind::Hook => Err(KitError::User(
            "named hooks are an Antigravity feature (`--agent antigravity`); Claude Code hooks are managed through bundles".into(),
        )),
    }
}

/// Tools Claude Code needs for almost every task; turning them off is allowed but warned.
pub const CORE_TOOLS: [&str; 7] = [
    "Read",
    "Edit",
    "Write",
    "Bash",
    "Skill",
    "ToolSearch",
    "Agent",
];

/// The word `enabled` or `disabled` for a flag, used in messages.
fn state(enable: bool) -> &'static str {
    if enable {
        "enabled"
    } else {
        "disabled"
    }
}

/// A plugin at user scope is simply set. At a project scope an entry exists only when it
/// differs from what the lower scopes explicitly say (user < shared < local):
/// switching a plugin back to what the user setting gives removes the override instead of
/// pinning it, so the project keeps following the user setting afterwards.
fn plugin(docs: &mut Docs, ch: &Change, notes: &mut Vec<String>) -> Result<()> {
    let tp = target_path(docs.env, ch.target);
    let cur = {
        let doc = docs.get(&tp, true)?;
        get_path(&doc.value, &["enabledPlugins", &ch.name]).and_then(Value::as_bool)
    };
    let mut inherited: Option<bool> = None;
    for t in [Target::User, Target::Shared] {
        if rank(t) >= rank(ch.target) {
            continue;
        }
        let p = target_path(docs.env, t);
        let d = docs.get(&p, true)?;
        if let Some(v) = get_path(&d.value, &["enabledPlugins", &ch.name]).and_then(Value::as_bool)
        {
            inherited = Some(v);
        }
    }
    let has_lower = ch.target != Target::User;
    if cur == Some(ch.enable) || (has_lower && cur.is_none() && inherited == Some(ch.enable)) {
        notes.push(format!(
            "no change: plugin {} is already {} in {}",
            ch.name,
            state(ch.enable),
            if cur.is_some() {
                tp.display().to_string()
            } else {
                "the settings it inherits".to_string()
            }
        ));
        return Ok(());
    }
    let doc = docs.get(&tp, true)?;
    if has_lower && inherited == Some(ch.enable) {
        // the entry (the opposite of what is wanted) only overrides the lower scope: drop it
        let m = ensure_obj(&mut doc.value, &["enabledPlugins"])?;
        m.shift_remove(&ch.name);
        if m.is_empty() {
            doc.value
                .as_object_mut()
                .expect("object")
                .shift_remove("enabledPlugins");
        }
        notes.push(format!(
            "removed the override of {} in {}: it now follows the lower scope ({})",
            ch.name,
            tp.display(),
            state(ch.enable)
        ));
        return Ok(());
    }
    ensure_obj(&mut doc.value, &["enabledPlugins"])?
        .insert(ch.name.clone(), Value::Bool(ch.enable));
    Ok(())
}

/// Files in precedence order, lowest first (user < shared < local).
fn rank(t: Target) -> u8 {
    match t {
        Target::User => 0,
        Target::Shared => 1,
        Target::Local => 2,
    }
}

/// Is there a user or project skill whose frontmatter `name` is this?
fn is_local_skill(env: &Env, name: &str) -> bool {
    [env.user_skills(), env.project_skills()].iter().any(|dir| {
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| {
                crate::estimate::frontmatter_name(&e.path().join("SKILL.md")).as_deref()
                    == Some(name)
            })
    })
}

/// The folder name of the local skill whose frontmatter `name` is this.
fn skill_folder(env: &Env, name: &str) -> Option<String> {
    [env.user_skills(), env.project_skills()]
        .iter()
        .flat_map(|dir| std::fs::read_dir(dir).into_iter().flatten().flatten())
        .find(|e| {
            crate::estimate::frontmatter_name(&e.path().join("SKILL.md")).as_deref() == Some(name)
        })
        .map(|e| e.file_name().to_string_lossy().into_owned())
}

/// Switches a skill through its `skillOverrides` entry; plugin skills are refused.
fn skill(docs: &mut Docs, ch: &Change, notes: &mut Vec<String>) -> Result<()> {
    if ch.name.contains(':') && !is_local_skill(docs.env, &ch.name) {
        return Err(KitError::User(format!(
            "{} is a plugin skill; skillOverrides does not apply to plugin skills, toggle the plugin instead",
            ch.name
        )));
    }
    let tp = target_path(docs.env, ch.target);
    let rule = format!("skillOverrides.{}", ch.name);
    let cur = {
        let doc = docs.get(&tp, true)?;
        get_path(&doc.value, &["skillOverrides", &ch.name])
            .and_then(Value::as_str)
            .map(String::from)
    };
    if cur.is_none() {
        disown(docs, &tp, &rule)?; // stale record of a value that is gone
    }
    // An override keyed by the folder name (not the frontmatter name) counts too.
    let mut alias_cleared = false;
    if ch.enable {
        if let Some(folder) = skill_folder(docs.env, &ch.name).filter(|f| *f != ch.name) {
            let doc = docs.get(&tp, true)?;
            let off = get_path(&doc.value, &["skillOverrides", &folder]).and_then(Value::as_str)
                == Some("off");
            if off {
                let m = ensure_obj(&mut doc.value, &["skillOverrides"])?;
                m.shift_remove(&folder);
                if m.is_empty() {
                    doc.value
                        .as_object_mut()
                        .expect("object")
                        .shift_remove("skillOverrides");
                }
                alias_cleared = true;
            }
        }
    }
    if ch.enable {
        if cur.as_deref() == Some("off") {
            let prev = owned_prev(docs, &tp, &rule)?;
            let doc = docs.get(&tp, true)?;
            let m = ensure_obj(&mut doc.value, &["skillOverrides"])?;
            match prev {
                Some(p) => {
                    m.insert(ch.name.clone(), p);
                }
                None => {
                    m.shift_remove(&ch.name);
                }
            }
            if m.is_empty() {
                doc.value
                    .as_object_mut()
                    .expect("object")
                    .shift_remove("skillOverrides");
            }
            disown(docs, &tp, &rule)?;
            return Ok(());
        }
        // Not off here; is it off at a lower-precedence scope?
        let mut off_at: Option<PathBuf> = None;
        for t in [Target::User, Target::Shared] {
            if rank(t) >= rank(ch.target) {
                continue;
            }
            let p = target_path(docs.env, t);
            let d = docs.get(&p, true)?;
            if get_path(&d.value, &["skillOverrides", &ch.name]).and_then(Value::as_str)
                == Some("off")
            {
                off_at = Some(p);
            }
        }
        match off_at {
            Some(p) => {
                let doc = docs.get(&tp, true)?;
                ensure_obj(&mut doc.value, &["skillOverrides"])?
                    .insert(ch.name.clone(), json!("on"));
                notes.push(format!(
                    "{} is off in {}; wrote \"on\" here to override it",
                    ch.name,
                    p.display()
                ));
            }
            None if alias_cleared => {}
            None => notes.push(format!(
                "no change: skill {} is already enabled in {}",
                ch.name,
                tp.display()
            )),
        }
    } else {
        if cur.as_deref() == Some("off") {
            notes.push(format!(
                "no change: skill {} is already disabled in {}",
                ch.name,
                tp.display()
            ));
            return Ok(());
        }
        let prev = cur.map(Value::String);
        let doc = docs.get(&tp, true)?;
        ensure_obj(&mut doc.value, &["skillOverrides"])?.insert(ch.name.clone(), json!("off"));
        if prev.is_some() {
            own(docs, &tp, &rule, prev)?; // remember the user's value so enable can restore it
        }
    }
    Ok(())
}

// ---- ownership of rules the tool added (sidecar manifest) -----------------

/// The manifest record for a rule in a file, if kanban-kit wrote one.
fn manifest_entry(docs: &mut Docs, file: &Path, rule: &str) -> Result<Option<Value>> {
    let mp = docs.env.manifest();
    let d = docs.get(&mp, false)?;
    let f = file.to_string_lossy().into_owned();
    Ok(d.value
        .get("owned")
        .and_then(Value::as_array)
        .and_then(|a| {
            a.iter()
                .find(|e| e["file"] == f.as_str() && e["rule"] == rule)
                .cloned()
        }))
}

/// True if kanban-kit recorded that it added this rule to this file.
pub(crate) fn owned(docs: &mut Docs, file: &Path, rule: &str) -> Result<bool> {
    Ok(manifest_entry(docs, file, rule)?.is_some())
}

/// The value the user had before the tool changed it, when one was recorded.
pub(crate) fn owned_prev(docs: &mut Docs, file: &Path, rule: &str) -> Result<Option<Value>> {
    Ok(manifest_entry(docs, file, rule)?.and_then(|e| e.get("prev").cloned()))
}

/// Records that kanban-kit added a rule to a file, with the value it replaced, if any.
pub(crate) fn own(docs: &mut Docs, file: &Path, rule: &str, prev: Option<Value>) -> Result<()> {
    if owned(docs, file, rule)? {
        return Ok(());
    }
    let mp = docs.env.manifest();
    let d = docs.get(&mp, false)?;
    let mut e = json!({"file": file.to_string_lossy(), "rule": rule});
    if let Some(p) = prev {
        e["prev"] = p;
    }
    ensure_arr(&mut d.value, &[], "owned")?.push(e);
    Ok(())
}

/// Forgets the record that kanban-kit added a rule to a file.
pub(crate) fn disown(docs: &mut Docs, file: &Path, rule: &str) -> Result<()> {
    if !owned(docs, file, rule)? {
        return Ok(()); // nothing recorded: do not create a manifest just to empty it
    }
    let mp = docs.env.manifest();
    let d = docs.get(&mp, false)?;
    let f = file.to_string_lossy().into_owned();
    ensure_arr(&mut d.value, &[], "owned")?
        .retain(|e| !(e["file"] == f.as_str() && e["rule"] == rule));
    Ok(())
}

/// The error for a rule the user added, which kanban-kit will not remove.
fn not_owned(rule: &str, path: &Path) -> KitError {
    KitError::User(format!(
        "{rule} in {} is not recorded as added by kanban-kit (you or another tool added it); remove it by hand",
        path.display()
    ))
}

/// Turns an item on or off by adding or removing its rules in the deny list.
fn toggle_deny(
    docs: &mut Docs,
    ch: &Change,
    rules: &[String],
    notes: &mut Vec<String>,
) -> Result<()> {
    let target = target_path(docs.env, ch.target);
    let files = rule_files(docs.env, ch.target);
    // A recorded rule that is no longer in the file was removed by hand: forget it,
    // so a rule the user adds later is never mistaken for ours.
    let in_target = {
        let d = docs.get(&target, true)?;
        str_list(&d.value, &["permissions"], "deny")
    };
    for r in rules {
        if !in_target.contains(r) {
            disown(docs, &target, r)?;
        }
    }
    let mut present: Vec<(PathBuf, String)> = Vec::new();
    for p in &files {
        let d = docs.get(p, true)?;
        let list = str_list(&d.value, &["permissions"], "deny");
        for r in rules {
            if list.contains(r) {
                present.push((p.clone(), r.clone()));
            }
        }
    }
    if !ch.enable {
        if let Some((p, r)) = present.first() {
            notes.push(format!(
                "no change: {} is already disabled ({r} in {})",
                ch.name,
                p.display()
            ));
            return Ok(());
        }
        let d = docs.get(&target, true)?;
        ensure_arr(&mut d.value, &["permissions"], "deny")?.push(json!(rules[0]));
        own(docs, &target, &rules[0], None)?;
        return Ok(());
    }
    if present.is_empty() {
        notes.push(format!("no change: {} is already enabled", ch.name));
        return Ok(());
    }
    let mut removed = false;
    for (p, r) in present.iter().filter(|(p, _)| *p == target) {
        if !owned(docs, &target, r)? {
            return Err(not_owned(r, p));
        }
        let d = docs.get(&target, true)?;
        let arr = ensure_arr(&mut d.value, &["permissions"], "deny")?;
        // Remove ONE occurrence: an identical copy the user added stays.
        if let Some(i) = arr.iter().position(|x| x.as_str() == Some(r)) {
            arr.remove(i);
        }
        let copies_left = arr.iter().filter(|x| x.as_str() == Some(r)).count();
        let perms = ensure_obj(&mut d.value, &["permissions"])?;
        if perms
            .get("deny")
            .and_then(Value::as_array)
            .map(|a| a.is_empty())
            .unwrap_or(false)
        {
            perms.shift_remove("deny");
        }
        if perms.is_empty() {
            d.value
                .as_object_mut()
                .expect("object")
                .shift_remove("permissions");
        }
        disown(docs, &target, r)?;
        removed = true;
        if copies_left > 0 {
            notes.push(format!(
                "{} is still disabled: another identical {r} (not added by kanban-kit) remains in {}",
                ch.name,
                p.display()
            ));
        }
    }
    if let Some((p, r)) = present.iter().find(|(p, _)| *p != target) {
        if removed {
            notes.push(format!(
                "{} is still disabled: {r} is also in {}",
                ch.name,
                p.display()
            ));
        } else {
            return Err(KitError::User(format!(
                "denied at {}; a deny rule cannot be overridden from another scope, edit that file instead",
                p.display()
            )));
        }
    }
    Ok(())
}

/// Turns every claude.ai connector on or off with the `disableClaudeAiConnectors` flag.
fn all_connectors(docs: &mut Docs, ch: &Change, notes: &mut Vec<String>) -> Result<()> {
    let target = target_path(docs.env, ch.target);
    let rule = "disableClaudeAiConnectors";
    let cur_v = {
        let d = docs.get(&target, true)?;
        d.value.get(rule).cloned()
    };
    let cur = cur_v.as_ref().and_then(Value::as_bool).unwrap_or(false);
    if cur_v != Some(Value::Bool(true)) {
        disown(docs, &target, rule)?;
    }
    if !ch.enable {
        if cur {
            notes.push(format!(
                "no change: connectors are already disabled in {}",
                target.display()
            ));
            return Ok(());
        }
        let d = docs.get(&target, true)?;
        d.value
            .as_object_mut()
            .expect("object")
            .insert(rule.into(), Value::Bool(true));
        own(docs, &target, rule, cur_v)?; // keeps an explicit `false` to restore
    } else {
        if !cur {
            notes.push("no change: connectors are already enabled".into());
            return Ok(());
        }
        if !owned(docs, &target, rule)? {
            return Err(not_owned(rule, &target));
        }
        let prev = owned_prev(docs, &target, rule)?;
        let d = docs.get(&target, true)?;
        let m = d.value.as_object_mut().expect("object");
        match prev {
            Some(p) => {
                m.insert(rule.into(), p);
            }
            None => {
                m.shift_remove(rule);
            }
        }
        disown(docs, &target, rule)?;
    }
    Ok(())
}

// ---- MCP ------------------------------------------------------------------

/// Refuses a user-wide change for MCP servers, which Claude Code only allows per project.
fn only_project(ch: &Change) -> Result<()> {
    if ch.target == Target::User {
        return Err(KitError::User(
            "MCP servers can only be switched per project (Claude Code has no user-wide switch); use --scope project".into(),
        ));
    }
    Ok(())
}

/// The names of the servers in the project's `.mcp.json`; empty if it is missing.
pub fn mcp_json_servers(env: &Env) -> Vec<String> {
    crate::estimate::read_bounded(&env.mcp_json(), 4 * 1024 * 1024)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| {
            v.get("mcpServers")
                .and_then(Value::as_object)
                .map(|m| m.keys().cloned().collect())
        })
        .unwrap_or_default()
}

/// True if `name` is in the string list at `key`, under the given path.
fn has(v: &Value, p: &[&str], key: &str, name: &str) -> bool {
    str_list(v, p, key).iter().any(|x| x == name)
}

/// Adds `name` to the string list at `key`, creating the list if needed.
fn push(v: &mut Value, p: &[&str], key: &str, name: &str) -> Result<()> {
    ensure_arr(v, p, key)?.push(json!(name));
    Ok(())
}

/// Removes every entry `name` from the string list at `key`.
fn remove(v: &mut Value, p: &[&str], key: &str, name: &str) -> Result<()> {
    ensure_arr(v, p, key)?.retain(|x| x.as_str() != Some(name));
    Ok(())
}

/// Switches an MCP server; a user-wide switch moves its definition out of the user file.
fn mcp(docs: &mut Docs, ch: &Change, notes: &mut Vec<String>) -> Result<()> {
    if ch.target == Target::User {
        return mcp_user(docs, ch, notes);
    }
    only_project(ch)?;
    if mcp_json_servers(docs.env).contains(&ch.name) {
        mcp_json_server(docs, ch, notes)?;
    } else {
        mcp_in_claude_json(docs, ch, notes)?;
    }
    if ch.enable {
        // Whoever turns the server on, the record "kanban-kit turned it off" is stale.
        let (file, rule) = mcp_off_record(docs.env, &ch.name);
        disown(docs, &file, &rule)?;
    }
    Ok(())
}

/// The record of a user-scope server that kanban-kit took out of `mcpServers`: its definition.
fn mcp_stash_record(env: &Env, name: &str) -> (PathBuf, String) {
    (env.claude_json(), format!("mcp-stash:{name}"))
}

/// The names of the servers kanban-kit turned off for every project (read from the manifest).
pub fn mcp_stashed(env: &Env) -> Vec<String> {
    let cj = env.claude_json().to_string_lossy().into_owned();
    let Some(m) = std::fs::read_to_string(env.manifest())
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
    else {
        return vec![];
    };
    m.get("owned")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|e| e["file"] == cj.as_str())
        .filter_map(|e| e["rule"].as_str()?.strip_prefix("mcp-stash:"))
        .map(str::to_string)
        .collect()
}

/// Claude Code has no user-wide switch for an MCP server (`disabledMcpServers` is per project),
/// so a server defined in `~/.claude.json` is turned off for every project by taking its entry
/// out of `mcpServers` and keeping the definition in the manifest; turning it on puts it back.
fn mcp_user(docs: &mut Docs, ch: &Change, notes: &mut Vec<String>) -> Result<()> {
    let cj = docs.env.claude_json();
    if !cj.exists() {
        return Err(KitError::User(format!(
            "{} not found; start Claude Code once so it creates it",
            cj.display()
        )));
    }
    let (file, rule) = mcp_stash_record(docs.env, &ch.name);
    let present = docs
        .get(&cj, true)?
        .value
        .get("mcpServers")
        .and_then(|m| m.get(&ch.name))
        .cloned();
    let recorded = owned(docs, &file, &rule)?;
    let saved = owned_prev(docs, &file, &rule)?;
    if !ch.enable {
        let Some(def) = present else {
            if recorded {
                notes.push(format!("no change: {} is already disabled", ch.name));
                return Ok(());
            }
            return Err(KitError::User(format!(
                "{} is not a server of {} (user scope). Servers of a project, a plugin or .mcp.json are switched per project: use --scope project",
                ch.name,
                cj.display()
            )));
        };
        // A record from an earlier turn-off holds an older definition: keep the one removed now.
        disown(docs, &file, &rule)?;
        own(docs, &file, &rule, Some(def))?;
        let doc = docs.get(&cj, true)?;
        ensure_obj(&mut doc.value, &["mcpServers"])?.remove(&ch.name);
        notes.push(format!(
            "{} is off for every project; its definition is kept by kanban-kit: `kanban-kit enable mcp {} --scope user` puts it back",
            ch.name, ch.name
        ));
        return Ok(());
    }
    if present.is_some() {
        // It is on. A record left from an earlier turn-off is stale (Claude Code put the server
        // back, or the user did).
        disown(docs, &file, &rule)?;
        notes.push(format!("no change: {} is already enabled", ch.name));
        return Ok(());
    }
    let Some(def) = saved else {
        return Err(KitError::User(format!(
            "{} is not a server of {} and kanban-kit did not turn it off, so there is nothing to put back",
            ch.name,
            cj.display()
        )));
    };
    let doc = docs.get(&cj, true)?;
    ensure_obj(&mut doc.value, &["mcpServers"])?.insert(ch.name.clone(), def);
    disown(docs, &file, &rule)?;
    Ok(())
}

/// Turn an MCP server off and remember that kanban-kit did it (unless it was already off), and
/// whether a server of `.mcp.json` was approved, so that `kanban mcp` turns on only what
/// kanban-kit turned off and approves nothing the user never approved.
pub fn mcp_off_by_kit(docs: &mut Docs, ch: &Change, notes: &mut Vec<String>) -> Result<()> {
    if docs.env.harness == crate::paths::Harness::Antigravity {
        return crate::antigravity::mcp_off_by_kit(docs, ch, notes);
    }
    let approved = if mcp_json_servers(docs.env).contains(&ch.name) {
        let target = target_path(docs.env, ch.target);
        let doc = docs.get(&target, true)?;
        has(&doc.value, &[], "enabledMcpjsonServers", &ch.name)
    } else {
        false
    };
    let before = notes.len();
    apply(docs, ch, notes)?;
    if !notes[before..].iter().any(|n| n.starts_with("no change")) {
        let (file, rule) = mcp_off_record(docs.env, &ch.name);
        own(docs, &file, &rule, Some(json!({"approved": approved})))?;
    }
    Ok(())
}

/// Turn a server on that kanban-kit turned off: undo exactly what the record says (a server of
/// `.mcp.json` that was not approved before is not approved now), then drop the record. Without a
/// record it is a plain turn-on.
pub fn mcp_on_by_kit(docs: &mut Docs, ch: &Change, notes: &mut Vec<String>) -> Result<()> {
    if docs.env.harness == crate::paths::Harness::Antigravity {
        return crate::antigravity::mcp_on_by_kit(docs, ch, notes);
    }
    only_project(ch)?;
    let (file, rule) = mcp_off_record(docs.env, &ch.name);
    let prev = owned_prev(docs, &file, &rule)?;
    if mcp_json_servers(docs.env).contains(&ch.name) {
        let approve = prev
            .as_ref()
            .and_then(|p| p.get("approved"))
            .and_then(Value::as_bool)
            .unwrap_or(true);
        mcp_json_server_with(docs, ch, notes, approve)?;
    } else {
        mcp_in_claude_json(docs, ch, notes)?;
    }
    disown(docs, &file, &rule)
}

/// The server is on: whatever kanban-kit recorded about turning it off is stale.
pub fn mcp_forget_off(docs: &mut Docs, name: &str) -> Result<()> {
    if docs.env.harness == crate::paths::Harness::Antigravity {
        return crate::antigravity::mcp_forget_off(docs, name);
    }
    let (file, rule) = mcp_off_record(docs.env, name);
    disown(docs, &file, &rule)
}

/// The manifest record of an MCP server that kanban-kit turned off in this project.
fn mcp_off_record(env: &Env, name: &str) -> (PathBuf, String) {
    (
        env.claude_json(),
        format!("mcp-off:{}:{name}", env.project_key()),
    )
}

/// Did kanban-kit turn this MCP server off in the current project (and it was on before)?
pub fn mcp_turned_off_by_kit(docs: &mut Docs, name: &str) -> Result<bool> {
    if docs.env.harness == crate::paths::Harness::Antigravity {
        return crate::antigravity::mcp_turned_off_by_kit(docs, name);
    }
    let (file, rule) = mcp_off_record(docs.env, name);
    owned(docs, &file, &rule)
}

/// A server defined in .mcp.json: switched with the approval lists of a settings file.
fn mcp_json_server(docs: &mut Docs, ch: &Change, notes: &mut Vec<String>) -> Result<()> {
    mcp_json_server_with(docs, ch, notes, true)
}

/// `approve` false: turning on only lifts a rejection and never adds the server to the approved
/// list (a server the user never approved stays unapproved).
fn mcp_json_server_with(
    docs: &mut Docs,
    ch: &Change,
    notes: &mut Vec<String>,
    approve: bool,
) -> Result<()> {
    let target = target_path(docs.env, ch.target);
    let (d, e) = ("disabledMcpjsonServers", "enabledMcpjsonServers");
    let doc = docs.get(&target, true)?;
    let mut changed = false;
    if ch.enable {
        if has(&doc.value, &[], d, &ch.name) {
            remove(&mut doc.value, &[], d, &ch.name)?;
            changed = true;
        }
        if approve && !has(&doc.value, &[], e, &ch.name) {
            push(&mut doc.value, &[], e, &ch.name)?;
            changed = true;
        }
        let others: Vec<PathBuf> = rule_files(docs.env, ch.target)
            .into_iter()
            .filter(|p| *p != target)
            .collect();
        for p in others {
            let od = docs.get(&p, true)?;
            if has(&od.value, &[], d, &ch.name) {
                notes.push(format!(
                    "{} is still rejected: it is in disabledMcpjsonServers of {}",
                    ch.name,
                    p.display()
                ));
            }
        }
    } else {
        if !has(&doc.value, &[], d, &ch.name) {
            push(&mut doc.value, &[], d, &ch.name)?;
            changed = true;
        }
        if has(&doc.value, &[], e, &ch.name) {
            remove(&mut doc.value, &[], e, &ch.name)?;
            changed = true;
        }
    }
    if !changed {
        notes.push(format!(
            "no change: mcp {} is already {}",
            ch.name,
            state(ch.enable)
        ));
    }
    Ok(())
}

/// Finds the key in `projects` of `~/.claude.json` that matches this project's path.
pub fn find_project_key(v: &Value, pk: &str) -> Option<String> {
    let projects = v.get("projects")?.as_object()?;
    projects
        .keys()
        .find(|k| {
            k.as_str() == pk
                || Path::new(k.as_str())
                    .canonicalize()
                    .ok()
                    .map(|c| c.to_string_lossy() == pk)
                    .unwrap_or(false)
        })
        .cloned()
}

/// MCP servers and claude.ai connectors: lists inside projects[<path>] of ~/.claude.json.
fn mcp_in_claude_json(docs: &mut Docs, ch: &Change, notes: &mut Vec<String>) -> Result<()> {
    only_project(ch)?;
    let cj = docs.env.claude_json();
    if !cj.exists() {
        return Err(KitError::User(format!(
            "{} not found; start Claude Code once so it creates it",
            cj.display()
        )));
    }
    let pk = docs.env.project_key();
    let doc = docs.get(&cj, true)?;
    let key = find_project_key(&doc.value, &pk);
    let default_off = DEFAULT_OFF_MCP.contains(&ch.name.as_str());
    if key.is_none() && ch.enable && !default_off {
        notes.push(format!(
            "no change: {} has no entry for this project, so nothing is disabled",
            cj.display()
        ));
        return Ok(());
    }
    if key.is_none() {
        notes.push(format!(
            "warning: {} has no entry for {pk}; a new one is added. Which key Claude Code uses for a worktree or a symlinked path is not verified, so check with `claude mcp list`",
            cj.display()
        ));
    }
    let key = key.unwrap_or(pk);
    let p = ["projects", key.as_str()];
    let mut changed = false;
    if default_off {
        if ch.enable {
            if !has(&doc.value, &p, "enabledMcpServers", &ch.name) {
                push(&mut doc.value, &p, "enabledMcpServers", &ch.name)?;
                changed = true;
            }
        } else if has(&doc.value, &p, "enabledMcpServers", &ch.name) {
            remove(&mut doc.value, &p, "enabledMcpServers", &ch.name)?;
            changed = true;
        }
    } else if ch.enable {
        if has(&doc.value, &p, "disabledMcpServers", &ch.name) {
            remove(&mut doc.value, &p, "disabledMcpServers", &ch.name)?;
            changed = true;
        }
    } else if !has(&doc.value, &p, "disabledMcpServers", &ch.name) {
        push(&mut doc.value, &p, "disabledMcpServers", &ch.name)?;
        changed = true;
    }
    if !changed {
        notes.push(format!(
            "no change: {} is already {}",
            ch.name,
            state(ch.enable)
        ));
    }
    Ok(())
}

/// Set (`Some`) or remove (`None`) one string key of the `env` object of a settings file.
/// The kit only changes values it set itself (recorded in the manifest, with the value the user
/// had before); a value the user wrote is never overwritten or removed. With `only_if_owned`, a
/// removal of a key that is not ours is silently skipped instead of refused.
pub fn set_env(
    docs: &mut Docs,
    target: Target,
    key: &str,
    value: Option<&str>,
    only_if_owned: bool,
    notes: &mut Vec<String>,
) -> Result<()> {
    let tp = target_path(docs.env, target);
    let rule = format!("env.{key}");
    let cur: Option<Value> = {
        let doc = docs.get(&tp, true)?;
        get_path(&doc.value, &["env", key]).cloned()
    };
    if cur.is_none() {
        disown(docs, &tp, &rule)?; // a record of a value that is gone
    }
    // Ours only while the value is still the one the kit wrote: a value you changed by hand
    // since then is yours, and the record of the old one is dropped.
    let rec = manifest_entry(docs, &tp, &rule)?;
    let mut ours = rec.is_some();
    if let (Some(r), Some(c)) = (&rec, &cur) {
        if r.get("value").is_some_and(|v| v != c) {
            disown(docs, &tp, &rule)?;
            ours = false;
        }
    }
    match value {
        Some(v) => {
            if cur.as_ref().and_then(Value::as_str) == Some(v) {
                notes.push(format!(
                    "no change: {key} is already {v:?} in {}",
                    tp.display()
                ));
                return Ok(());
            }
            if cur.is_some() && !ours {
                return Err(KitError::User(format!(
                    "{key} is set by you in {} ({}); change it by hand, kanban-kit does not overwrite it",
                    tp.display(),
                    cur.as_ref().map(|c| c.to_string()).unwrap_or_default()
                )));
            }
            let doc = docs.get(&tp, true)?;
            ensure_obj(&mut doc.value, &["env"])?.insert(key.to_string(), json!(v));
            let prev = if ours {
                owned_prev(docs, &tp, &rule)?
            } else {
                None
            };
            disown(docs, &tp, &rule)?;
            own(docs, &tp, &rule, prev)?;
            let mp = docs.env.manifest();
            let f = tp.to_string_lossy().into_owned();
            let d = docs.get(&mp, false)?;
            if let Some(e) = ensure_arr(&mut d.value, &[], "owned")?
                .iter_mut()
                .find(|e| e["file"] == f.as_str() && e["rule"] == rule.as_str())
            {
                e["value"] = json!(v);
            }
        }
        None => {
            let Some(_) = cur else {
                if !only_if_owned {
                    notes.push(format!("no change: {key} is not set in {}", tp.display()));
                }
                return Ok(());
            };
            if !ours {
                if only_if_owned {
                    return Ok(());
                }
                return Err(KitError::User(format!(
                    "{key} in {} was set by you, not by kanban-kit; remove it by hand",
                    tp.display()
                )));
            }
            let prev = owned_prev(docs, &tp, &rule)?;
            let doc = docs.get(&tp, true)?;
            let env = ensure_obj(&mut doc.value, &["env"])?;
            match prev {
                Some(p) => {
                    env.insert(key.to_string(), p);
                }
                None => {
                    env.shift_remove(key);
                }
            }
            if env.is_empty() {
                doc.value
                    .as_object_mut()
                    .expect("object")
                    .shift_remove("env");
            }
            disown(docs, &tp, &rule)?;
        }
    }
    Ok(())
}

/// The value of an `env` key in a settings file, if it is a string.
pub fn env_value(env: &Env, target: Target, key: &str) -> Option<String> {
    let text = std::fs::read_to_string(target_path(env, target)).ok()?;
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    get_path(&v, &["env", key])?.as_str().map(String::from)
}
