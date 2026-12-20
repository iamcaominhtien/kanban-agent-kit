//! The pieces Claude Code loads at session start, and whether each one is switched on.
use crate::changes::{find_project_key, mcp_json_servers, Kind, ALL_CONNECTORS, DEFAULT_OFF_MCP};
use crate::desktop;
use crate::error::Result;
use crate::estimate::{frontmatter_name, listing_chars, tokens};
use crate::jsondoc::{get_path, str_list, Doc};
use crate::plan::Engine;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Which settings to read: the user's own, or those of the current project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Scope {
    /// The user's settings, shared by every project.
    User,
    /// The current project: its local and shared settings, with the user's under them.
    Project,
}

impl Scope {
    /// The scope's name: `user` or `project`.
    pub fn as_str(&self) -> &'static str {
        match self {
            Scope::User => "user",
            Scope::Project => "project",
        }
    }
}

/// The note a copy gets when Claude Code loads another copy of the same name instead.
const SHADOWED: &str = "shadowed by";

impl Item {
    /// Another scope's copy of this skill or agent is the one Claude Code loads: this one costs
    /// nothing in the context and is left out of the totals.
    pub fn is_shadowed(&self) -> bool {
        self.note
            .as_deref()
            .is_some_and(|n| n.starts_with(SHADOWED))
    }
}

/// A skill or agent present at user and project scope is loaded once by Claude Code
/// (measured with `claude -p` 2.1.346, KAK-40): for skills the user copy wins, for agents the
/// project copy. MCP servers and plugins are keyed by name or id and already listed once.
/// When the winner is switched off nobody measured what is loaded, so both copies keep their
/// estimates then.
fn mark_shadowed(items: &mut [Item]) {
    for (kind, winner, loser) in [
        (Kind::Skill, "user", "project"),
        (Kind::Agent, "project", "user"),
    ] {
        let on: Vec<String> = items
            .iter()
            .filter(|i| i.kind == kind && i.scope == winner && i.enabled)
            .map(|i| i.name.clone())
            .collect();
        for it in items.iter_mut() {
            if it.kind == kind && it.scope == loser && on.contains(&it.name) {
                it.est_tokens = 0;
                it.note = Some(format!(
                    "{SHADOWED} {winner} copy: Claude Code loads only that one, so this one costs nothing"
                ));
            }
        }
    }
}

/// One piece Claude Code loads at session start, and whether it is on.
#[derive(Clone, Debug, Serialize)]
pub struct Item {
    /// What sort of piece it is: a plugin, skill, agent, MCP server and so on.
    pub kind: Kind,
    /// The name the piece goes by: plugin id, skill or agent name, server or tool name.
    pub name: String,
    /// File that decides the state, or where the piece comes from.
    pub source: String,
    /// Where it applies: `user` or `project`.
    pub scope: String,
    /// Whether Claude Code loads it in a new session.
    pub enabled: bool,
    /// Estimate (characters / 3.18), not a measured count.
    pub est_tokens: u64,
    /// Where est_tokens comes from: measured | frontmatter | research | unknown.
    #[serde(skip)]
    pub est_source: String,
    /// "yes", "experimental" or "no".
    pub controllable: String,
    /// A short remark for the user, such as why it is off, when there is one.
    pub note: Option<String>,
}

/// Settings files in precedence order, highest first.
struct View {
    /// Each settings file with its parsed JSON, highest precedence first.
    files: Vec<(PathBuf, Value)>,
}

impl View {
    /// The value at a key path in the first file that sets it, with that file.
    fn lookup(&self, p: &[&str]) -> Option<(&PathBuf, &Value)> {
        self.files
            .iter()
            .find_map(|(f, v)| get_path(v, p).map(|x| (f, x)))
    }
    /// The first file with a permissions.deny rule that names one of the rules.
    fn deny_source(&self, rules: &[String]) -> Option<&PathBuf> {
        self.files.iter().find_map(|(f, v)| {
            let l = str_list(v, &["permissions"], "deny");
            rules.iter().any(|r| l.contains(r)).then_some(f)
        })
    }
    /// The first file whose list under `key` contains `name`.
    fn any_list_has(&self, key: &str, name: &str) -> Option<&PathBuf> {
        self.files
            .iter()
            .find_map(|(f, v)| str_list(v, &[], key).iter().any(|x| x == name).then_some(f))
    }
}

/// Reads a settings file as JSON; a missing file reads as an empty object.
fn read(path: &Path) -> Result<Value> {
    Ok(Doc::load(path, false, true)?.value)
}

/// The paths in a folder, sorted; empty when the folder cannot be read.
fn dir_entries(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir)
        .map(|r| r.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// Lists the items of one scope, using the token calibration of this environment.
pub fn load(engine: &Engine, scope: Scope) -> Result<Vec<Item>> {
    let cal = crate::context::Calibration::load(&engine.env);
    load_with(engine, scope, &cal)
}

/// Lists the items of one scope, using the given token calibration.
pub fn load_with(
    engine: &Engine,
    scope: Scope,
    cal: &crate::context::Calibration,
) -> Result<Vec<Item>> {
    let env = &engine.env;
    if env.harness == crate::paths::Harness::Antigravity {
        return crate::antigravity::load_items(env, scope);
    }
    let paths: Vec<PathBuf> = match scope {
        Scope::User => vec![env.user_settings()],
        Scope::Project => vec![
            env.local_settings(),
            env.shared_settings(),
            env.user_settings(),
        ],
    };
    let mut files = Vec::new();
    for p in paths {
        files.push((p.clone(), read(&p)?));
    }
    let view = View { files };
    let cj = read(&env.claude_json())?;
    let sc = scope.as_str();
    let mut out = Vec::new();

    // plugins
    let mut plugins: BTreeMap<String, Option<PathBuf>> = BTreeMap::new();
    if let Ok(s) = fs::read_to_string(env.installed_plugins()) {
        if let Some(m) = serde_json::from_str::<Value>(&s)
            .ok()
            .and_then(|v| v.get("plugins").and_then(Value::as_object).cloned())
        {
            for (id, arr) in m {
                let ip = arr
                    .get(0)
                    .and_then(|e| e.get("installPath"))
                    .and_then(Value::as_str)
                    .map(PathBuf::from);
                plugins.insert(id, ip);
            }
        }
    }
    for (_, v) in &view.files {
        if let Some(m) = v.get("enabledPlugins").and_then(Value::as_object) {
            for k in m.keys() {
                plugins.entry(k.clone()).or_insert(None);
            }
        }
    }
    for (id, ip) in plugins {
        let found = view.lookup(&["enabledPlugins", &id]);
        let (enabled, source) = match found {
            Some((f, v)) => (v.as_bool() == Some(true), f.display().to_string()),
            None => (false, "(not enabled in any file)".to_string()),
        };
        let est = ip
            .map(|ip| {
                dir_entries(&ip.join("skills"))
                    .iter()
                    .map(|d| {
                        tokens(listing_chars(
                            &d.join("SKILL.md"),
                            &d.file_name().unwrap().to_string_lossy(),
                        ))
                    })
                    .sum()
            })
            .unwrap_or(0);
        out.push(Item {
            kind: Kind::Plugin,
            name: id,
            source,
            scope: sc.into(),
            enabled,
            est_tokens: est,
            est_source: String::new(),
            controllable: "yes".into(),
            note: None,
        });
    }

    // skills
    let mut skill_dirs = vec![(env.user_skills(), "user")];
    if scope == Scope::Project {
        skill_dirs.push((env.project_skills(), "project"));
    }
    for (dir, origin) in skill_dirs {
        for d in dir_entries(&dir) {
            let md = d.join("SKILL.md");
            if !md.is_file() {
                continue;
            }
            let folder = d.file_name().unwrap().to_string_lossy().into_owned();
            let name = frontmatter_name(&md).unwrap_or_else(|| folder.clone());
            // A skill the model never sees in the listing costs nothing there; one
            // set to name-only costs just its name.
            let hidden = std::fs::read_to_string(&md)
                .map(|t| {
                    let t = t.replace("\r\n", "\n");
                    t.strip_prefix("---\n")
                        .and_then(|r| r.find("\n---").map(|e| r[..e].to_string()))
                        .map(|fm| {
                            fm.lines().any(|l| {
                                l.replace(' ', "").to_lowercase() == "disable-model-invocation:true"
                            })
                        })
                        .unwrap_or(false)
                })
                .unwrap_or(false);
            let mut est = if hidden {
                0
            } else {
                tokens(listing_chars(&md, &name))
            };
            // Claude Code may key the override by the frontmatter name or the folder name.
            let by_name = view.lookup(&["skillOverrides", &name]);
            let by_folder = view.lookup(&["skillOverrides", &folder]);
            let found = [by_name, by_folder]
                .into_iter()
                .flatten()
                .find(|(_, v)| v.as_str() == Some("off"))
                .or(by_name);
            let enabled = found.and_then(|(_, v)| v.as_str()) != Some("off");
            if matches!(found.and_then(|(_, v)| v.as_str()), Some("name-only")) {
                est = tokens(name.chars().count() + 3);
            }
            let bad_name = crate::names::validate(Kind::Skill, &name).is_err();
            let source = found
                .map(|(f, _)| f.display().to_string())
                .unwrap_or_else(|| md.display().to_string());
            out.push(Item {
                kind: Kind::Skill,
                name,
                source,
                scope: origin.into(),
                enabled,
                est_tokens: est,
                est_source: String::new(),
                controllable: if bad_name { "no" } else { "yes" }.into(),
                note: bad_name.then(|| "the name cannot be used in a settings key".to_string()),
            });
        }
    }

    // agents
    let mut agent_dirs = vec![(env.user_agents(), "user")];
    if scope == Scope::Project {
        agent_dirs.push((env.project_agents(), "project"));
    }
    for (dir, origin) in agent_dirs {
        for f in dir_entries(&dir) {
            if f.extension().map(|e| e != "md").unwrap_or(true) || !f.is_file() {
                continue;
            }
            let name = frontmatter_name(&f)
                .unwrap_or_else(|| f.file_stem().unwrap().to_string_lossy().into_owned());
            let est = tokens(listing_chars(&f, &name));
            let rules = vec![format!("Agent({name})"), format!("Task({name})")];
            let src = view.deny_source(&rules);
            out.push(Item {
                kind: Kind::Agent,
                name,
                source: src
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| f.display().to_string()),
                scope: origin.into(),
                enabled: src.is_none(),
                est_tokens: est,
                est_source: String::new(),
                controllable: "yes".into(),
                note: Some("switched off with a permissions.deny rule".into()),
            });
        }
    }

    mark_shadowed(&mut out);

    // MCP servers
    let pk = env.project_key();
    let proj_key = find_project_key(&cj, &pk);
    let pp: Vec<&str> = proj_key
        .as_deref()
        .map(|k| vec!["projects", k])
        .unwrap_or_default();
    let mut servers: BTreeMap<String, &'static str> = BTreeMap::new();
    if let Some(m) = cj.get("mcpServers").and_then(Value::as_object) {
        for k in m.keys() {
            servers.insert(k.clone(), "user");
        }
    }
    let mcpjson = mcp_json_servers(env);
    if scope == Scope::Project {
        if !pp.is_empty() {
            if let Some(m) = get_path(&cj, &pp)
                .and_then(|p| p.get("mcpServers"))
                .and_then(Value::as_object)
            {
                for k in m.keys() {
                    servers.insert(k.clone(), "project");
                }
            }
        }
        for k in &mcpjson {
            servers.insert(k.clone(), "mcp.json");
        }
        for n in DEFAULT_OFF_MCP {
            servers.entry((*n).to_string()).or_insert("built-in");
        }
    }
    let disabled = if pp.is_empty() {
        vec![]
    } else {
        str_list(&cj, &pp, "disabledMcpServers")
    };
    let enabled_list = if pp.is_empty() {
        vec![]
    } else {
        str_list(&cj, &pp, "enabledMcpServers")
    };
    // Servers kanban-kit took out of `mcpServers` to turn them off for every project.
    let stashed: Vec<String> = crate::changes::mcp_stashed(env)
        .into_iter()
        .filter(|n| !servers.contains_key(n))
        .collect();
    for n in &stashed {
        servers.insert(n.clone(), "user");
    }
    for (name, origin) in servers {
        let is_stashed = stashed.contains(&name);
        let (enabled, source, note) = if scope == Scope::User {
            (
                !is_stashed,
                env.claude_json().display().to_string(),
                is_stashed.then(|| {
                    "off for every project: its definition is kept by kanban-kit, turn it on to put it back".to_string()
                }),
            )
        } else if is_stashed {
            (
                false,
                env.claude_json().display().to_string(),
                Some(
                    "off for every project (turned off at user scope): press u to turn it on"
                        .to_string(),
                ),
            )
        } else if mcpjson.contains(&name) {
            match view.any_list_has("disabledMcpjsonServers", &name) {
                Some(f) => (false, f.display().to_string(), None),
                None => (true, env.mcp_json().display().to_string(), None),
            }
        } else if DEFAULT_OFF_MCP.contains(&name.as_str()) {
            (
                enabled_list.contains(&name),
                env.claude_json().display().to_string(),
                Some("off by default".into()),
            )
        } else {
            (
                !disabled.contains(&name),
                env.claude_json().display().to_string(),
                None,
            )
        };
        out.push(Item {
            kind: Kind::Mcp,
            name,
            source,
            scope: if origin == "user" {
                "user".into()
            } else {
                sc.into()
            },
            enabled,
            est_tokens: 0,
            est_source: String::new(),
            controllable: if scope == Scope::Project && is_stashed {
                "no".into()
            } else {
                "yes".into()
            },
            note: note
                .or_else(|| Some(format!("defined in {origin}; token cost unknown (0 shown)"))),
        });
    }

    // claude.ai connectors
    let all_off = view
        .files
        .iter()
        .any(|(_, v)| v.get("disableClaudeAiConnectors").and_then(Value::as_bool) == Some(true));
    out.push(Item {
        kind: Kind::Connector,
        name: ALL_CONNECTORS.into(),
        source: view
            .files
            .iter()
            .find(|(_, v)| v.get("disableClaudeAiConnectors").is_some())
            .map(|(f, _)| f.display().to_string())
            .unwrap_or_else(|| "(default)".into()),
        scope: sc.into(),
        enabled: !all_off,
        est_tokens: 0,
        est_source: String::new(),
        controllable: "yes".into(),
        note: Some("terminal sessions only; the desktop app delivers connectors itself".into()),
    });
    for n in disabled.iter().filter(|n| n.starts_with("claude.ai ")) {
        out.push(Item {
            kind: Kind::Connector,
            name: n.clone(),
            source: env.claude_json().display().to_string(),
            scope: sc.into(),
            enabled: false,
            est_tokens: 0,
            est_source: String::new(),
            controllable: if scope == Scope::User {
                "no".into()
            } else {
                "yes".into()
            },
            note: Some("terminal sessions only; the desktop app delivers connectors itself".into()),
        });
    }

    // Claude Code built-in tools, as seen in the real requests of your sessions
    for (name, tk) in cal.builtin_tools() {
        if name == "DeferredToolPlaceholder" {
            continue;
        }
        let src = view.deny_source(std::slice::from_ref(&name));
        let core = crate::changes::CORE_TOOLS.contains(&name.as_str());
        out.push(Item {
            kind: Kind::Tool,
            name: name.clone(),
            source: src
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "Claude Code built-in tool".into()),
            scope: sc.into(),
            enabled: src.is_none(),
            est_tokens: tk,
            est_source: String::new(),
            controllable: "yes".into(),
            note: Some(if core {
                "core tool: Claude Code cannot do most work without it; switched off with a permissions.deny rule".to_string()
            } else {
                "switched off with a permissions.deny rule (removes the tool from the request)".to_string()
            }),
        });
    }

    // desktop-app tools
    // The desktop-app tools exist only where the desktop app does.
    let app = crate::context::desktop_app_present(env);
    for t in desktop::TOOLS {
        let rules = vec![format!("mcp__{}", t.name)];
        let src = view.deny_source(&rules);
        if !app && src.is_none() {
            continue; // no app and no rule: nothing to show
        }
        out.push(Item {
            kind: Kind::Desktop,
            name: t.name.into(),
            source: src
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "Claude desktop app".into()),
            scope: sc.into(),
            enabled: src.is_none(),
            est_tokens: if app { t.est_tokens } else { 0 },
            est_source: String::new(),
            controllable: if t.lever {
                "experimental".into()
            } else {
                "no".into()
            },
            note: Some(if t.lever {
                format!("{}. {}", t.note, desktop::EXPERIMENTAL)
            } else {
                format!("{}. No settings file can switch it off", t.note)
            }),
        });
    }
    for it in out.iter_mut() {
        it.est_source = match it.kind {
            Kind::Plugin | Kind::Skill | Kind::Agent => "frontmatter",
            Kind::Desktop => "research",
            Kind::Tool => "measured",
            _ => "unknown",
        }
        .into();
    }
    cal.apply(&mut out);
    Ok(out)
}
