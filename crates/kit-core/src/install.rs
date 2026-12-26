//! Install and uninstall bundles: skill folders, agent definitions and hook entries.
//!
//! The rules (docs/research/08-installer-design.md):
//! - the kit adds its own matcher group and never edits a group or handler the user wrote;
//! - every file and hook it adds is recorded in the manifest (`installs`), with the sha256 of
//!   the content, and the manifest is written last;
//! - a path that exists but is not recorded is a conflict (exit 3); `adopt` takes over a file
//!   or handler that is byte-identical to the bundle's (how an interrupted install is repaired);
//! - uninstall removes only what still matches what was installed, and says what it kept.
use crate::changes::{target_path, Change, Kind, Target};
use crate::error::{KitError, Result};
use crate::jsondoc::{ensure_arr, ensure_obj};
use crate::names;
use crate::plan::{Disk, Docs, Kept};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::path::{Component, Path, PathBuf};

/// Where a bundle file is installed: the skills, agents or rules folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dest {
    /// A skill folder, installed under the skills folder.
    Skills,
    /// An agent file, installed under the agents folder.
    Agents,
    /// A rule file, installed under the rules folder.
    Rules,
}

impl Dest {
    /// The folder name of this destination: skills, agents or rules.
    pub fn as_str(&self) -> &'static str {
        match self {
            Dest::Skills => "skills",
            Dest::Agents => "agents",
            Dest::Rules => "rules",
        }
    }
    /// Read a destination name from a bundle file; any other name is a user error.
    pub fn parse(s: &str) -> Result<Dest> {
        match s {
            "skills" => Ok(Dest::Skills),
            "agents" => Ok(Dest::Agents),
            "rules" => Ok(Dest::Rules),
            _ => Err(KitError::User(format!(
                "bundle file destination {s:?}: expected \"skills\", \"agents\" or \"rules\""
            ))),
        }
    }
}

/// One file that a bundle installs, with its text and optional Unix mode.
#[derive(Clone, Debug)]
pub struct BundleFile {
    /// Which folder the file is installed into.
    pub dest: Dest,
    /// Relative to the skills, agents or rules folder: `x/SKILL.md`, `x/run.sh`, `reviewer.md`.
    pub path: String,
    /// The full text of the file.
    pub content: String,
    /// Unix mode for the new file (scripts: 0o755); `None` = 0o644.
    pub mode: Option<u32>,
}

/// What a hook runs: a command (the kanban-kit binary with arguments) or a prompt that Claude
/// Code gives to a small model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookKind {
    /// A shell command: the kanban-kit binary with arguments.
    Command,
    /// A prompt that Claude Code gives to a small model.
    Prompt,
}

/// One hook a bundle declares, as it is written into a settings file.
#[derive(Clone, Debug)]
pub struct HookSpec {
    /// Whether this is a command hook or a prompt hook.
    pub kind: HookKind,
    /// The Claude Code event name, such as PreToolUse.
    pub event: String,
    /// The matcher that picks the tool calls the hook runs for, if any.
    pub matcher: Option<String>,
    /// Arguments after the kanban-kit binary, e.g. `hook pre-agent`. Empty for a prompt hook.
    pub args: String,
    /// The text given to the small model. `Some` only for a prompt hook.
    pub prompt: Option<String>,
    /// The model of a prompt hook; `None` leaves the choice to Claude Code.
    pub model: Option<String>,
    /// Seconds before the hook is stopped; None leaves the choice to Claude Code.
    pub timeout: Option<u64>,
}

/// A parsed and checked bundle: its name, version, description, files and hooks.
#[derive(Clone, Debug)]
pub struct Bundle {
    /// The bundle name, checked against the name rules.
    pub name: String,
    /// The dotted version of the bundle, such as 1.2.0.
    pub version: String,
    /// The description from bundle.json; empty when there is none.
    pub description: String,
    /// The files the bundle installs.
    pub files: Vec<BundleFile>,
    /// The hooks the bundle adds to the settings files.
    pub hooks: Vec<HookSpec>,
}

/// The bundle.json fields as they are read, before any check.
#[derive(Deserialize)]
struct RawBundle {
    /// The bundle name as written in bundle.json.
    name: String,
    /// The version as written in bundle.json.
    version: String,
    /// The description as written; empty when missing.
    #[serde(default)]
    description: String,
    /// The file entries as written.
    #[serde(default)]
    files: Vec<RawFile>,
    /// The hook entries as written.
    #[serde(default)]
    hooks: Vec<RawHook>,
}

/// One file entry of bundle.json as it is read.
#[derive(Deserialize)]
struct RawFile {
    /// The destination name: skills, agents or rules.
    dest: String,
    /// The path inside the destination folder.
    path: String,
    /// The octal mode as text, such as 0o755; None means the default.
    #[serde(default)]
    mode: Option<String>,
}

/// One hook entry of bundle.json as it is read.
#[derive(Deserialize)]
struct RawHook {
    /// The kind name, command or prompt; None means command.
    #[serde(default)]
    kind: Option<String>,
    /// The Claude Code event name.
    event: String,
    /// The matcher that picks the tool calls, if any.
    #[serde(default)]
    matcher: Option<String>,
    /// The arguments after the kanban-kit binary, for a command hook.
    #[serde(default)]
    args: Option<String>,
    /// The prompt text, for a prompt hook.
    #[serde(default)]
    prompt: Option<String>,
    /// The model a prompt hook uses, if one is named.
    #[serde(default)]
    model: Option<String>,
    /// Seconds before the hook is stopped, if one is set.
    #[serde(default)]
    timeout: Option<u64>,
}

/// Why a bundle file path is not acceptable, or None. The path must already be in plain form
/// (`a/b.md`): relative, no `.`/`..` parts, no `//`, no trailing `/`, no backslash.
fn path_problem(path: &str) -> Option<&'static str> {
    let comps: Vec<Component> = Path::new(path).components().collect();
    if comps.is_empty() || comps.iter().any(|c| !matches!(c, Component::Normal(_))) {
        return Some("must be a relative path without '.', '..' or a leading '/'");
    }
    if path.contains('\\') || path.ends_with('/') {
        return Some("use '/' between names and no trailing '/'");
    }
    let plain: Vec<String> = comps
        .iter()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    if plain.join("/") != path {
        return Some("write the path in plain form: no '//' and no '.' parts");
    }
    None
}

impl Bundle {
    /// Parse `bundle.json`; `read(dest, path)` returns the content of each declared file.
    pub fn parse(json: &str, read: &dyn Fn(Dest, &str) -> Result<String>) -> Result<Bundle> {
        let raw: RawBundle = serde_json::from_str(json)
            .map_err(|e| KitError::User(format!("invalid bundle.json: {e}")))?;
        let mut files = Vec::new();
        for f in raw.files {
            let dest = Dest::parse(&f.dest)?;
            // Check the path before reading anything from it.
            if let Some(why) = path_problem(&f.path) {
                return Err(KitError::User(format!(
                    "bundle {}: file {:?}: {why}",
                    raw.name, f.path
                )));
            }
            let mode = match f.mode {
                None => None,
                Some(m) => Some(u32::from_str_radix(m.trim_start_matches("0o"), 8).map_err(
                    |_| KitError::User(format!("bundle file {}: bad mode {m:?}", f.path)),
                )?),
            };
            let content = read(dest, &f.path)?;
            files.push(BundleFile {
                dest,
                path: f.path,
                content,
                mode,
            });
        }
        let mut hooks = Vec::new();
        for h in raw.hooks {
            let kind = match h.kind.as_deref() {
                None | Some("command") => HookKind::Command,
                Some("prompt") => HookKind::Prompt,
                Some(other) => {
                    return Err(KitError::User(format!(
                    "bundle {}: hook {}: unknown kind {other:?} (use \"command\" or \"prompt\")",
                    raw.name, h.event
                )))
                }
            };
            hooks.push(HookSpec {
                kind,
                event: h.event,
                matcher: h.matcher,
                args: h.args.unwrap_or_default(),
                prompt: h.prompt,
                model: h.model,
                timeout: h.timeout,
            });
        }
        let b = Bundle {
            name: raw.name,
            version: raw.version,
            description: raw.description,
            files,
            hooks,
        };
        b.validate()?;
        Ok(b)
    }

    /// Check whether this bundle can be installed for `harness`.
    pub fn supports_harness(
        &self,
        harness: crate::paths::Harness,
    ) -> std::result::Result<(), &'static str> {
        match harness {
            crate::paths::Harness::Claude => Ok(()),
            crate::paths::Harness::Antigravity => {
                if self.hooks.is_empty()
                    || crate::antigravity::bundle_hooks_json(&self.name, "kanban-kit").is_some()
                {
                    Ok(())
                } else {
                    Err("this hook bundle has no Antigravity hooks.json adapter")
                }
            }
        }
    }

    /// Check the name, version, files and hooks; the first problem found is the error.
    pub fn validate(&self) -> Result<()> {
        names::validate(Kind::Skill, &self.name)?;
        if self
            .version
            .split('.')
            .any(|p| p.is_empty() || !p.chars().all(|c| c.is_ascii_digit()))
        {
            return Err(KitError::User(format!(
                "bundle {}: version {:?} must be dotted numbers such as 1.2.0",
                self.name, self.version
            )));
        }
        if self.files.is_empty() && self.hooks.is_empty() {
            return Err(KitError::User(format!(
                "bundle {} is empty: it has no files and no hooks",
                self.name
            )));
        }
        let mut seen = Vec::new();
        for f in &self.files {
            let bad = |why: &str| {
                Err(KitError::User(format!(
                    "bundle {}: file {:?}: {why}",
                    self.name, f.path
                )))
            };
            if let Some(why) = path_problem(&f.path) {
                return bad(why);
            }
            let comps: Vec<Component> = Path::new(&f.path).components().collect();
            let first = comps[0].as_os_str().to_string_lossy();
            match f.dest {
                Dest::Skills => {
                    names::validate(Kind::Skill, &first)?;
                    if comps.len() < 2 {
                        return bad("a skill file must sit inside a folder: <name>/SKILL.md");
                    }
                }
                Dest::Agents => {
                    if comps.len() != 1 || !first.ends_with(".md") {
                        return bad("an agent file is a single <name>.md");
                    }
                    names::validate(Kind::Agent, first.trim_end_matches(".md"))?;
                }
                Dest::Rules => {
                    if comps.len() != 1 || !first.ends_with(".md") {
                        return bad("a rule file is a single <name>.md");
                    }
                    names::validate(Kind::Agent, first.trim_end_matches(".md"))?;
                }
            }
            if seen.contains(&(f.dest, f.path.clone())) {
                return bad("listed twice");
            }
            // macOS and Windows disks ignore letter case: two paths that differ only in case
            // would become one file (two spellings of an accented letter, composed or not, do
            // the same on APFS; that is not checked)
            let lower = f.path.to_lowercase();
            if seen
                .iter()
                .any(|(d, p)| *d == f.dest && p.to_lowercase() == lower)
            {
                return bad("listed twice (it differs from another path only by letter case)");
            }
            seen.push((f.dest, f.path.clone()));
        }
        for h in &self.hooks {
            // Claude Code event names are CamelCase (PreToolUse); a wrong-case name would be ignored.
            if !h.event.starts_with(|c: char| c.is_ascii_uppercase())
                || !h.event.chars().all(|c| c.is_ascii_alphanumeric())
            {
                return Err(KitError::User(format!(
                    "bundle {}: bad hook event {:?} (expected CamelCase such as PreToolUse)",
                    self.name, h.event
                )));
            }
            if h.timeout.is_some_and(|t| !(1..=3600).contains(&t)) {
                return Err(KitError::User(format!(
                    "bundle {}: hook {}: \"timeout\" must be 1 to 3600 seconds",
                    self.name, h.event
                )));
            }
            match h.kind {
                HookKind::Command => {
                    if h.args.trim().is_empty() || h.args.contains('\n') {
                        return Err(KitError::User(format!(
                            "bundle {}: hook {} needs one line of arguments",
                            self.name, h.event
                        )));
                    }
                    if h.prompt.is_some() || h.model.is_some() {
                        return Err(KitError::User(format!(
                            "bundle {}: hook {}: \"prompt\" and \"model\" belong to a hook of kind \"prompt\"",
                            self.name, h.event
                        )));
                    }
                }
                HookKind::Prompt => {
                    if h.prompt.as_deref().is_none_or(|p| p.trim().is_empty()) {
                        return Err(KitError::User(format!(
                            "bundle {}: hook {} of kind \"prompt\" needs a non-empty \"prompt\"",
                            self.name, h.event
                        )));
                    }
                    if !h.args.is_empty() {
                        return Err(KitError::User(format!(
                            "bundle {}: hook {} of kind \"prompt\" takes no \"args\"",
                            self.name, h.event
                        )));
                    }
                    if h.model.as_deref().is_some_and(|m| m.trim().is_empty()) {
                        return Err(KitError::User(format!(
                            "bundle {}: hook {}: \"model\" is empty (leave it out to let Claude Code choose)",
                            self.name, h.event
                        )));
                    }
                }
            }
        }
        Ok(())
    }

    /// Human-readable description adapted for `harness` (replaces Claude-specific terms on Antigravity).
    pub fn description_for(&self, harness: crate::paths::Harness) -> String {
        if harness == crate::paths::Harness::Claude {
            return self.description.clone();
        }
        match self.name.as_str() {
            "end-check" => "After each reply, a second, smaller model (flash_lite) reads how it ends. If the agent asks permission for work you already asked for, or leaves parts of the task undone, it can send the agent back once to do them. Questions about saving, deleting or spending are let through. It adds one `agy -p` call and up to 30 seconds per reply, in every project. Off by default. Not proven to help".into(),
            "finish-rule" => "Tells Antigravity to finish the work it was given instead of asking whether it may fix its own unfinished parts. It still asks before saving or sharing your work, deleting, spending money, when two approaches really differ, or when only you know the answer. It must show how it checked each thing you asked for, and not shrink a request you worded as \"all\". Off by default. Not proven to change behaviour".into(),
            "lean-agents" => "Subagents and skills for work that floods the main context: test and build runs on a cheap model (flash_lite), a pro adviser with the review views in its prompt, a test writer and a separate test executor, a wide-search agent, a short rule on when to delegate, and skills to ship a ticket, delegate, verify, write for a reader, develop an idea and break a ready ticket into pieces".into(),
            "limit-agents" => "Limit how many subagents run at once in one session, per model (set the numbers with `kanban-kit --agent antigravity limits`). Over the limit, a spawn is refused at once with a message that says what to do".into(),
            "ownership" => "Adds one sentence for Antigravity to read: it is the owner and long-term maintainer of the code, and the design is up to it. The agent may then combine duplicated code and add tests or notes you did not ask for; your instructions and rules files still come first. In every project. Off by default".into(),
            "session-tick" => "When an Antigravity session opens, start the jobs of yours that are set to run then (at most once a day each, in the background) and say how many proposals wait in the inbox. Nothing runs until you install this and a job is enabled".into(),
            "test-scope" => "Tells Antigravity to run only the tests of what it changed, to run none after an edit to a changelog or docs, and not to repeat a green run when nothing changed since. The whole suite is left to CI, or run once at the end. Every claim still needs a run that covers it. Off by default. Not proven to change behaviour".into(),
            _ => self
                .description
                .replace("Claude Code", "Antigravity")
                .replace("Claude", "Antigravity")
                .replace("Haiku", "flash_lite")
                .replace("Sonnet", "flash")
                .replace("Opus", "pro"),
        }
    }
}

/// What an install asks for: the bundle, the scope and the hook binary.
#[derive(Clone, Debug)]
pub struct Install {
    /// The bundle to install.
    pub bundle: Bundle,
    /// The scope to install at: user, local or shared.
    pub target: Target,
    /// Take over files and hook entries that are byte-identical to the bundle's.
    pub adopt: bool,
    /// Absolute path of the kanban-kit binary the hook commands run.
    pub hook_binary: PathBuf,
}

/// What an uninstall asks for: a bundle name and the scope to remove it from.
#[derive(Clone, Debug)]
pub struct Uninstall {
    /// The name of the bundle to remove.
    pub bundle: String,
    /// The scope to remove the bundle from.
    pub target: Target,
}

/// One change that kanban-kit applies to the Claude Code files.
#[derive(Clone, Debug)]
pub enum Op {
    /// Turn an item on or off, as the change describes.
    Toggle(Change),
    /// Turn an MCP server off and record that the kit did (`kanban skill --mcp-off`).
    McpOffByKit(Change),
    /// Turn an MCP server back on that the kit turned off (`kanban mcp`).
    McpOnByKit(Change),
    /// Drop the record "the kit turned this MCP server off" (the server is on).
    McpForgetOff(String),
    /// Install a bundle.
    Install(Install),
    /// Remove an installed bundle.
    Uninstall(Uninstall),
    /// Change an agent definition.
    Agent(crate::agents::AgentEdit),
    /// Set (or with None clear) the default subagent model, via the env settings of a scope.
    SubagentModel(crate::agents::SubagentModel),
    /// Set (or with None remove) the percentage at which Claude Code auto-compacts, in a scope.
    AutoCompact(crate::autocompact::AutoCompact),
    /// Write (`Some`) or delete (`None`) the user's `limits.json`.
    Limits(Option<crate::limits::Limits>),
    /// Write (`Some`) or delete (`None`) this project's own limits file.
    ProjectLimits(Option<crate::limits::Limits>),
    /// Forget the install records of projects whose folder is gone (`doctor --fix`).
    ForgetOrphans,
    /// Install (or update) a setup: marked blocks, exclude lines, git hooks, jobs.
    SetupInstall(crate::setup::SetupInstall),
    /// Remove an installed setup.
    SetupRemove(crate::setup::SetupRemove),
    /// Write, replace or remove one approved lesson of the inbox.
    LessonApply(crate::lesson::LessonApply),
    /// Take one approved lesson out of its file.
    LessonRemove(crate::lesson::LessonRemove),
    /// Turn a job on or off (its `enabled` switch).
    JobEnable(String, bool),
    /// Delete a job file (the setup that made it keeps its record).
    JobRemove(String),
    /// Change the money caps of a job: (id, per run, per day).
    JobBudget(String, Option<f64>, Option<f64>),
}

// ---- helpers ---------------------------------------------------------------

/// The name of a scope as the manifest writes it: user, local or shared.
pub fn target_str(t: Target) -> &'static str {
    match t {
        Target::User => "user",
        Target::Local => "local",
        Target::Shared => "shared",
    }
}

/// The SHA-256 of a text as lowercase hex, to record and compare files.
pub fn sha_hex(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Quote a path for a shell command line, in single quotes.
fn shell_quote(p: &Path) -> String {
    format!("'{}'", crate::paths::for_shell(p).replace('\'', "'\\''"))
}

/// The folder a bundle file of this scope and destination is installed into.
pub fn root_for(docs: &Docs, t: Target, dest: Dest) -> Result<PathBuf> {
    let env = docs.env;
    match (t, dest) {
        (Target::User, Dest::Skills) => Ok(env.user_skills()),
        (Target::User, Dest::Agents) => Ok(env.user_agents()),
        (Target::Shared, Dest::Skills) => Ok(env.project_skills()),
        (Target::Shared, Dest::Agents) => Ok(env.project_agents()),
        (Target::User, Dest::Rules) => Ok(env.user_rules()),
        (Target::Shared, Dest::Rules) => Ok(env.project_rules()),
        (Target::Local, _) => Err(KitError::User(
            "skills, agents and rules have no git-ignored project folder: use --shared (committed .claude/) or --scope user".into(),
        )),
    }
}

/// Refuse a path whose folders below the skills/agents root are symlinks.
fn no_symlinks(root: &Path, rel: &str) -> Result<()> {
    let mut cur = root.to_path_buf();
    for c in Path::new(rel).components() {
        cur.push(c);
        if let Ok(md) = std::fs::symlink_metadata(&cur) {
            if md.file_type().is_symlink() {
                return Err(KitError::User(format!(
                    "{} is a symlink; kanban-kit will not install through it",
                    cur.display()
                )));
            }
        }
    }
    Ok(())
}

/// The JSON of one hook handler, as it is written into a settings file.
fn handler_json(h: &HookSpec, bin: &Path) -> Value {
    let mut m = Map::new();
    match h.kind {
        HookKind::Command => {
            m.insert("type".into(), json!("command"));
            m.insert(
                "command".into(),
                json!(format!("{} {}", shell_quote(bin), h.args)),
            );
        }
        HookKind::Prompt => {
            m.insert("type".into(), json!("prompt"));
            m.insert("prompt".into(), json!(h.prompt.clone().unwrap_or_default()));
            if let Some(model) = &h.model {
                m.insert("model".into(), json!(model));
            }
        }
    }
    if let Some(t) = h.timeout {
        m.insert("timeout".into(), json!(t));
    }
    Value::Object(m)
}

/// Wrap a handler in a matcher group, the way settings hold it.
fn group_json(matcher: &Option<String>, handler: &Value) -> Value {
    let mut m = Map::new();
    if let Some(x) = matcher {
        m.insert("matcher".into(), json!(x));
    }
    m.insert("hooks".into(), json!([handler]));
    Value::Object(m)
}

/// Is this exact handler already in the groups of an event in the settings?
fn has_handler(settings: &Value, event: &str, handler: &Value) -> bool {
    settings
        .get("hooks")
        .and_then(|h| h.get(event))
        .and_then(Value::as_array)
        .map(|groups| {
            groups.iter().any(|g| {
                g.get("hooks")
                    .and_then(Value::as_array)
                    .map(|hs| hs.iter().any(|x| x == handler))
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

/// Does a group hold only the keys the kit writes: matcher and hooks.
fn kit_keys_only(g: &Value) -> bool {
    g.as_object()
        .map(|m| m.keys().all(|k| k == "matcher" || k == "hooks"))
        .unwrap_or(false)
}

/// The group a handler is taken from: when several hold an identical handler, the kit's own
/// (same matcher, nothing else in it) wins over a user's group.
fn find_group(groups: &[Value], handler: &Value, matcher: Option<&str>) -> Option<usize> {
    let holds = |g: &Value| {
        g.get("hooks")
            .and_then(Value::as_array)
            .map(|hs| hs.iter().any(|x| x == handler))
            .unwrap_or(false)
    };
    let ours = |g: &Value| {
        holds(g)
            && kit_keys_only(g)
            && g.get("matcher").and_then(Value::as_str) == matcher
            && g["hooks"].as_array().map(|a| a.len() == 1).unwrap_or(false)
    };
    groups
        .iter()
        .position(ours)
        .or_else(|| groups.iter().position(holds))
}

/// Swap the kit's handler for a new one where it stands, so an upgrade does not move the
/// group behind other groups. False when the old handler is not there.
fn replace_handler(
    settings: &mut Value,
    event: &str,
    old: &Value,
    new: &Value,
    matcher: Option<&str>,
) -> Result<bool> {
    if !has_handler(settings, event, old) {
        return Ok(false);
    }
    let hooks = ensure_obj(settings, &["hooks"])?;
    let groups = hooks
        .get_mut(event)
        .and_then(Value::as_array_mut)
        .ok_or_else(|| KitError::User(format!("expected an array at hooks.{event}")))?;
    let gi = find_group(groups, old, matcher).expect("has_handler said a group holds it");
    let hs = groups[gi]
        .get_mut("hooks")
        .and_then(Value::as_array_mut)
        .expect("a group that holds the handler has a hooks array");
    let hi = hs
        .iter()
        .position(|x| x == old)
        .expect("handler is in the group");
    hs[hi] = new.clone();
    Ok(true)
}

/// Remove one handler that is exactly `handler`, then prune what that leaves empty, but only
/// the levels the kit created (`prune_event`, `prune_hooks`): an empty `"Stop": []` the user
/// had before stays. Only the group it took the handler from is removed, and only if that
/// leaves it empty.
fn remove_handler(
    settings: &mut Value,
    event: &str,
    handler: &Value,
    matcher: Option<&str>,
    prune_event: bool,
    prune_hooks: bool,
) -> Result<bool> {
    if !has_handler(settings, event, handler) {
        return Ok(false);
    }
    let hooks = ensure_obj(settings, &["hooks"])?;
    let groups = hooks
        .get_mut(event)
        .and_then(Value::as_array_mut)
        .ok_or_else(|| KitError::User(format!("expected an array at hooks.{event}")))?;
    let gi = find_group(groups, handler, matcher).expect("has_handler said a group holds it");
    let hs = groups[gi]
        .get_mut("hooks")
        .and_then(Value::as_array_mut)
        .expect("a group that holds the handler has a hooks array");
    let hi = hs
        .iter()
        .position(|x| x == handler)
        .expect("handler is in the group");
    hs.remove(hi);
    let now_empty = hs.is_empty();
    if now_empty && kit_keys_only(&groups[gi]) {
        groups.remove(gi);
    }
    if groups.is_empty() && prune_event {
        hooks.shift_remove(event);
    }
    if hooks.is_empty() && prune_hooks {
        settings
            .as_object_mut()
            .expect("object")
            .shift_remove("hooks");
    }
    Ok(true)
}

/// Version of the `installs` record layout this binary writes and understands.
const RECORD_V: u64 = 1;

/// Load the manifest; a damaged one gets a way out in the message.
fn open_manifest(docs: &mut Docs, backup: bool) -> Result<()> {
    let mp = docs.env.manifest();
    docs.get(&mp, backup).map(|_| ()).map_err(|e| match e {
        KitError::User(m) => KitError::User(format!(
            "{m}. Fix it by hand or delete it: kanban-kit then forgets what it installed, and `install --adopt` takes over files and hooks that are identical to the bundle's"
        )),
        other => other,
    })
}

/// The install records in the manifest, after a check of their version.
fn installs(docs: &mut Docs) -> Result<Vec<Value>> {
    open_manifest(docs, false)?;
    let mp = docs.env.manifest();
    let d = docs.get(&mp, false)?;
    match d.value.get("installs") {
        None => Ok(Vec::new()),
        Some(Value::Array(a)) => {
            if let Some(v) = a
                .iter()
                .filter_map(|r| r.get("v").and_then(Value::as_u64))
                .find(|v| *v > RECORD_V)
            {
                return Err(KitError::User(format!(
                    "{}: written by a newer kanban-kit (record version {v}); upgrade kanban-kit before changing installed bundles",
                    mp.display()
                )));
            }
            Ok(a.clone())
        }
        Some(_) => Err(KitError::User(format!(
            "{}: \"installs\" must be an array",
            mp.display()
        ))),
    }
}

/// Write the install records back into the manifest; an empty list removes them.
fn set_installs(docs: &mut Docs, list: Vec<Value>) -> Result<()> {
    let mp = docs.env.manifest();
    let d = docs.get(&mp, false)?;
    let obj = d.value.as_object_mut().expect("manifest is an object");
    if list.is_empty() {
        obj.shift_remove("installs");
    } else {
        obj.insert("installs".into(), Value::Array(list));
    }
    Ok(())
}

/// The project key a record is kept under: empty for user scope, else this project.
fn project_of(docs: &Docs, t: Target) -> String {
    if t == Target::User {
        String::new()
    } else {
        docs.env.project_key()
    }
}

/// Does a record belong to this bundle, at this scope and this project?
fn rec_matches(r: &Value, bundle: &str, t: Target, project: &str) -> bool {
    r["bundle"] == bundle
        && r["target"] == target_str(t)
        && r["project"].as_str().unwrap_or("") == project
}

/// The error for an uninstall when nothing is recorded for the bundle at that scope.
fn no_installed(b: &str, t: Target) -> KitError {
    KitError::User(format!(
        "nothing is recorded as installed by kanban-kit for {b} at {} scope; nothing was removed",
        target_str(t)
    ))
}

// ---- install ---------------------------------------------------------------

/// A file that the install will write, with its path and the hash of its content.
struct Want {
    /// The skills, agents or rules folder the file goes into.
    root: PathBuf,
    /// The skills/agents folder was there before this install (else it goes when empty).
    root_existed: bool,
    /// The full path of the file to write.
    path: PathBuf,
    /// The bundle file to write.
    file: BundleFile,
    /// The SHA-256 of the content to write.
    sha: String,
}

/// A hook that the install will add to a settings file.
struct WantHook {
    /// The settings file the hook is added to.
    file: PathBuf,
    /// The Claude Code event name of the hook.
    event: String,
    /// The matcher that picks the tool calls the hook runs for; None writes a group without one.
    matcher: Option<String>,
    /// The JSON of the handler to add.
    handler: Value,
}

/// The manifest record of an added hook, with what existed before the install.
fn hook_record(
    h: &WantHook,
    hooks_existed: bool,
    event_existed: bool,
    file_existed: bool,
) -> Value {
    let mut m = Map::new();
    m.insert("file".into(), json!(h.file.to_string_lossy()));
    m.insert("event".into(), json!(h.event));
    if let Some(x) = &h.matcher {
        m.insert("matcher".into(), json!(x));
    }
    m.insert("handler".into(), h.handler.clone());
    // Whether `hooks` and `hooks.<event>` were there before this install: uninstall removes
    // only the levels the kit created.
    m.insert("hooks_existed".into(), json!(hooks_existed));
    m.insert("event_existed".into(), json!(event_existed));
    // Whether the settings file itself was there: a file the kit created is removed again
    // when nothing else is left in it.
    m.insert("file_existed".into(), json!(file_existed));
    Value::Object(m)
}

/// Does an install record describe this hook: same file, event, matcher and handler?
fn same_hook(r: &Value, h: &WantHook) -> bool {
    r["file"] == h.file.to_string_lossy().as_ref()
        && r["event"] == h.event.as_str()
        && r.get("matcher").and_then(Value::as_str) == h.matcher.as_deref()
        && r["handler"] == h.handler
}

/// In a bundle's files, this stands for the absolute path of the kanban-kit binary (a skill that
/// runs kanban-kit names it, so the user never has to put it on PATH).
pub const KIT_PLACEHOLDER: &str = "{{KANBAN_KIT}}";

/// The path as a shell word: plain when it is made of safe characters, else in single quotes.
pub(crate) fn shell_word(p: &std::path::Path) -> String {
    let s = crate::paths::for_shell(p);
    if !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+:@".contains(c))
    {
        s
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// Install a bundle at its scope: write its files, add its hooks and record both.
pub fn install(docs: &mut Docs, i: &Install, notes: &mut Vec<String>) -> Result<()> {
    let mut bundle = i.bundle.clone();
    if bundle
        .files
        .iter()
        .any(|f| f.content.contains(KIT_PLACEHOLDER))
    {
        if i.hook_binary.as_os_str().is_empty() {
            return Err(KitError::User(format!(
                "bundle {} names the kanban-kit binary and none was given",
                bundle.name
            )));
        }
        let word = shell_word(&i.hook_binary);
        for f in &mut bundle.files {
            let repl = if docs.env.harness == crate::paths::Harness::Antigravity
                && f.dest == Dest::Skills
                && f.path.ends_with("kk-setup/SKILL.md")
            {
                format!("{word} --agent antigravity")
            } else {
                word.clone()
            };
            f.content = f.content.replace(KIT_PLACEHOLDER, &repl);
        }
    }
    let b = &bundle;
    b.validate()?;
    if let Err(why) = b.supports_harness(docs.env.harness) {
        return Err(KitError::User(format!(
            "bundle {} is not supported for {}: {why}",
            b.name,
            docs.env.harness.display_name()
        )));
    }
    let t = i.target;
    // Load the manifest first so that overwriting it keeps a backup of the old one.
    open_manifest(docs, true)?;
    if t == Target::Shared && !b.hooks.is_empty() {
        let why = if b.hooks.iter().any(|h| h.kind == HookKind::Command) {
            "its hook command holds a path on your machine and would be committed for the whole team"
        } else {
            "hooks are not installed into the file that is shared with the team; install it with --scope user, or with --scope project for this checkout only"
        };
        return Err(KitError::User(format!(
            "a bundle with hooks cannot be installed with --shared: {why}"
        )));
    }

    let mut want: Vec<Want> = Vec::new();
    if docs.env.harness == crate::paths::Harness::Antigravity {
        let plugins_root = match t {
            Target::User => docs.env.agy_user_plugins(),
            Target::Shared => docs.env.agy_project_plugins(),
            Target::Local => {
                return Err(KitError::User(
                    "Antigravity plugins have no git-ignored project folder: use --shared (committed .agents/plugins/) or --scope user".into(),
                ));
            }
        };
        let plugin_root = plugins_root.join(&b.name);
        let root_existed = plugins_root.exists();
        no_symlinks(&plugins_root, &b.name)?;
        let plugin_json = format!("{{\n  \"name\": {}\n}}\n", json!(b.name));
        want.push(Want {
            path: plugin_root.join("plugin.json"),
            root_existed,
            root: plugins_root.clone(),
            sha: sha_hex(&plugin_json),
            file: BundleFile {
                dest: Dest::Rules,
                path: "plugin.json".into(),
                content: plugin_json,
                mode: None,
            },
        });
        for f in &b.files {
            let rel = format!("{}/{}", f.dest.as_str(), f.path);
            no_symlinks(&plugin_root, &rel)?;
            let mut adapted = f.clone();
            adapted.content = crate::antigravity::adapt_bundle_text(f.dest, &f.path, &f.content);
            let mut file_path = plugin_root.join(f.dest.as_str());
            for part in f.path.split('/') {
                file_path = file_path.join(part);
            }
            want.push(Want {
                path: file_path,
                root_existed,
                root: plugins_root.clone(),
                sha: sha_hex(&adapted.content),
                file: adapted,
            });
        }
        if !b.hooks.is_empty() {
            let cmd_bin = if i.hook_binary.as_os_str().is_empty() {
                "kanban-kit".to_string()
            } else {
                shell_word(&i.hook_binary)
            };
            if let Some(hooks_json) = crate::antigravity::bundle_hooks_json(&b.name, &cmd_bin) {
                want.push(Want {
                    path: plugin_root.join("hooks.json"),
                    root_existed,
                    root: plugins_root.clone(),
                    sha: sha_hex(&hooks_json),
                    file: BundleFile {
                        dest: Dest::Rules,
                        path: "hooks.json".into(),
                        content: hooks_json,
                        mode: None,
                    },
                });
            }
        }
    } else {
        for f in &b.files {
            let root = root_for(docs, t, f.dest)?;
            no_symlinks(&root, &f.path)?;
            want.push(Want {
                path: root.join(&f.path),
                root_existed: root.exists(),
                root,
                sha: sha_hex(&f.content),
                file: f.clone(),
            });
        }
    }
    let settings = target_path(docs.env, t);
    let want_hooks: Vec<WantHook> = if docs.env.harness == crate::paths::Harness::Antigravity {
        // Antigravity hooks live in `<plugin>/hooks.json` (already in `want`), not Claude settings.json.
        Vec::new()
    } else {
        b.hooks
            .iter()
            .map(|h| WantHook {
                file: settings.clone(),
                event: h.event.clone(),
                matcher: h.matcher.clone(),
                handler: handler_json(h, &i.hook_binary),
            })
            .collect()
    };

    let project = project_of(docs, t);
    let mut records = installs(docs)?;
    // The same bundle at another scope that overlaps this one.
    for r in &records {
        if r["bundle"] == b.name.as_str() && !rec_matches(r, &b.name, t, &project) {
            let rt = r["target"].as_str().unwrap_or("");
            let rp = r["project"].as_str().unwrap_or("");
            // Only a hook is harmful twice (it would run at both scopes and a counting hook
            // would count double); a skill or agent at two scopes is resolved by precedence.
            let has_hooks =
                !b.hooks.is_empty() || r["hooks"].as_array().is_some_and(|a| !a.is_empty());
            if has_hooks && (rt == "user" || t == Target::User || rp == project) {
                return Err(KitError::Conflict(format!(
                    "{} is already installed at {rt} scope; uninstall it there first",
                    b.name
                )));
            }
        }
    }
    let existing = records
        .iter()
        .position(|r| rec_matches(r, &b.name, t, &project));

    if t == Target::Local && !want_hooks.is_empty() {
        let ignored = std::process::Command::new("git")
            .arg("-C")
            .arg(&docs.env.project_main)
            .args(["check-ignore", "-q"])
            .arg(&settings)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.code());
        if matches!(ignored, Ok(Some(1))) {
            let what = if b.hooks.iter().any(|h| h.kind == HookKind::Command) {
                "holds a path on your machine; do not commit it"
            } else {
                "holds the hooks of this bundle; committing it gives them to everyone who uses the project"
            };
            notes.push(format!(
                "warning: {} is not git-ignored here and now {what}",
                settings.display()
            ));
        }
    }
    if !want_hooks.is_empty() {
        let d = docs.get(&settings, true)?;
        if d.value.get("disableAllHooks") == Some(&json!(true)) {
            notes.push(format!(
                "warning: disableAllHooks is true in {}; the hooks of {} will not run",
                settings.display(),
                b.name
            ));
        }
    }

    let mut rec_files: Vec<Value> = Vec::new();
    let mut rec_hooks: Vec<Value> = Vec::new();

    if let Some(idx) = existing {
        let old = records[idx].clone();
        if version_lt(&b.version, old["version"].as_str().unwrap_or("")) {
            return Err(KitError::Conflict(format!(
                "{} {} is installed and this is the older {}; nothing was changed. Uninstall first to go back",
                b.name,
                old["version"].as_str().unwrap_or(""),
                b.version
            )));
        }
        let old_files: Vec<Value> = old["files"].as_array().cloned().unwrap_or_default();
        let old_hooks: Vec<Value> = old["hooks"].as_array().cloned().unwrap_or_default();

        // Nothing to do when everything is already as the bundle says.
        // (A file the kit itself edited, with `kanban-kit agent`, has its new hash recorded:
        // it is still "as installed".)
        let recorded_sha = |p: &Path| {
            old_files
                .iter()
                .find(|f| f["path"].as_str() == Some(&p.to_string_lossy()))
                .and_then(|f| f["sha256"].as_str().map(String::from))
        };
        let files_same = want.iter().all(|w| {
            matches!(Docs::disk(&w.path), Disk::Text(t)
                if sha_hex(&t) == w.sha || recorded_sha(&w.path).as_deref() == Some(sha_hex(&t).as_str()))
        }) && old_files.len() == want.len();
        let hooks_same = want_hooks.iter().all(|h| {
            old_hooks.iter().any(|r| same_hook(r, h)) && {
                let d = docs
                    .get(&h.file, true)
                    .map(|d| has_handler(&d.value, &h.event, &h.handler));
                matches!(d, Ok(true))
            }
        }) && old_hooks.len() == want_hooks.len();
        if old["version"] == b.version.as_str() && files_same && hooks_same {
            notes.push(format!(
                "no change: {} {} is already installed at {} scope",
                b.name,
                b.version,
                target_str(t)
            ));
            return Ok(());
        }

        // An upgrade or repair: refuse if the user edited a file we installed.
        let mut edited = Vec::new();
        for f in &old_files {
            let p = PathBuf::from(f["path"].as_str().unwrap_or(""));
            match Docs::disk(&p) {
                Disk::Missing => {}
                Disk::Text(txt) if sha_hex(&txt) == f["sha256"].as_str().unwrap_or("") => {}
                // Already the new version's bytes: an upgrade that was interrupted, not an edit.
                Disk::Text(txt) if want.iter().any(|w| w.path == p && w.sha == sha_hex(&txt)) => {}
                _ => edited.push(p.display().to_string()),
            }
        }
        for r in &old_hooks {
            let file = PathBuf::from(r["file"].as_str().unwrap_or(""));
            let ev = r["event"].as_str().unwrap_or("");
            let d = docs.get(&file, true)?;
            if !has_handler(&d.value, ev, &r["handler"]) {
                edited.push(format!("the {ev} hook in {}", file.display()));
            }
        }
        if !edited.is_empty() {
            return Err(KitError::Conflict(format!(
                "cannot update {}: you changed {}; nothing was written. Uninstall (it keeps edited files) and install again, or restore them",
                b.name,
                edited.join(", ")
            )));
        }
        // A path the new version adds must be free, like in a first install.
        for w in &want {
            if old_files
                .iter()
                .any(|f| f["path"] == w.path.to_string_lossy().as_ref())
            {
                continue;
            }
            check_free(w, i.adopt)?;
        }
        // A skills/agents folder the kit created stays the kit's across an upgrade.
        for w in want.iter_mut() {
            if let Some(of) = old_files
                .iter()
                .find(|f| f["root"] == w.root.to_string_lossy().as_ref())
            {
                w.root_existed = flag(of, "root_existed");
            }
        }
        // A model or deny list you set on an installed agent with `kanban-kit agent` survives
        // the upgrade: the new file keeps those two lines as they are now.
        for w in want.iter_mut() {
            if w.file.dest != Dest::Agents {
                continue;
            }
            let Disk::Text(cur) = Docs::disk(&w.path) else {
                continue;
            };
            let (Ok(old), Ok(_)) = (
                crate::agentcfg::parse(&cur),
                crate::agentcfg::parse(&w.file.content),
            ) else {
                continue;
            };
            let mut txt = w.file.content.clone();
            if let Some(m) = old.model(&cur) {
                if let Ok(fm) = crate::agentcfg::parse(&txt) {
                    txt = fm.set(&txt, "model", Some(&m));
                }
            }
            if docs.env.harness == crate::paths::Harness::Claude {
                if let Some(d) = old.deny(&cur).filter(|d| !d.is_empty()) {
                    if let Ok(fm) = crate::agentcfg::parse(&txt) {
                        txt = fm.set(&txt, "disallowedTools", Some(&d.join(", ")));
                    }
                }
            }
            if txt != w.file.content {
                w.sha = sha_hex(&txt);
                w.file.content = txt;
            }
        }
        // Files the new version no longer has.
        for f in &old_files {
            let p = PathBuf::from(f["path"].as_str().unwrap_or(""));
            if !want.iter().any(|w| w.path == p) && matches!(Docs::disk(&p), Disk::Text(_)) {
                let td = docs.text(&p)?;
                td.new = None;
                td.prune_to = f["root"]
                    .as_str()
                    .and_then(|r| prune_limit(r, flag(f, "root_existed")));
            }
        }
        // Hooks: an unchanged one stays where it is; one whose slot (file, event, matcher) has
        // a new handler is swapped in place (so the group keeps its position among the
        // others); the rest are removed or added.
        let mut new_rec: Vec<Option<Value>> = vec![None; want_hooks.len()];
        for (wi, h) in want_hooks.iter().enumerate() {
            if let Some(r) = old_hooks.iter().find(|r| same_hook(r, h)) {
                new_rec[wi] = Some(r.clone());
            }
        }
        for r in old_hooks
            .iter()
            .filter(|r| !want_hooks.iter().any(|h| same_hook(r, h)))
        {
            let file = PathBuf::from(r["file"].as_str().unwrap_or(""));
            let ev = r["event"].as_str().unwrap_or("");
            let m = r.get("matcher").and_then(Value::as_str);
            let partner = want_hooks.iter().enumerate().find(|(wi, h)| {
                new_rec[*wi].is_none()
                    && h.file == file
                    && h.event == ev
                    && h.matcher.as_deref() == m
            });
            let d = docs.get(&file, true)?;
            match partner {
                Some((wi, h))
                    if replace_handler(&mut d.value, ev, &r["handler"], &h.handler, m)? =>
                {
                    new_rec[wi] = Some(hook_record(
                        h,
                        flag(r, "hooks_existed"),
                        flag(r, "event_existed"),
                        flag(r, "file_existed"),
                    ));
                }
                _ => {
                    let (pe, ph) = (!flag(r, "event_existed"), !flag(r, "hooks_existed"));
                    remove_handler(&mut d.value, ev, &r["handler"], m, pe, ph)?;
                }
            }
        }
        for (wi, h) in want_hooks.iter().enumerate() {
            if new_rec[wi].is_none() {
                let (he, ee, fe) = add_hook(docs, h)?;
                new_rec[wi] = Some(hook_record(h, he, ee, fe));
            }
        }
        rec_hooks = new_rec.into_iter().flatten().collect();
        for w in &want {
            write_file(docs, w)?;
            rec_files.push(file_record(w));
        }
        normalize_flags(&mut rec_hooks);
        records[idx] = new_record(b, t, &project, rec_files, rec_hooks);
    } else {
        // First install here: every target must be free (or, with --adopt, identical).
        for w in &want {
            check_free(w, i.adopt)?;
        }
        for w in &want {
            write_file(docs, w)?;
            rec_files.push(file_record(w));
        }
        for h in &want_hooks {
            let d = docs.get(&h.file, true)?;
            if has_handler(&d.value, &h.event, &h.handler) {
                if i.adopt {
                    rec_hooks.push(hook_record(h, true, true, true));
                    continue;
                }
                return Err(KitError::Conflict(format!(
                    "the {} hook is already in {} but kanban-kit did not record adding it; nothing was changed. If an earlier install was interrupted, `install --adopt` takes it over",
                    h.event,
                    h.file.display()
                )));
            }
            let (he, ee, fe) = add_hook(docs, h)?;
            rec_hooks.push(hook_record(h, he, ee, fe));
        }
        normalize_flags(&mut rec_hooks);
        records.push(new_record(b, t, &project, rec_files, rec_hooks));
    }
    set_installs(docs, records)
}

/// A path a bundle wants to create must not exist, unless `adopt` and it is identical.
fn check_free(w: &Want, adopt: bool) -> Result<()> {
    let taken = |why: &str| {
        KitError::Conflict(format!(
            "{} already exists{why} and kanban-kit did not install it; nothing was overwritten. If an earlier install was interrupted, `install --adopt` takes over files identical to the bundle's",
            w.path.display()
        ))
    };
    match Docs::disk(&w.path) {
        Disk::Missing => Ok(()),
        Disk::Text(txt) if adopt && sha_hex(&txt) == w.sha => Ok(()),
        Disk::Text(_) => Err(taken("")),
        Disk::Other(why) => Err(taken(&format!(" ({why})"))),
    }
}

/// Dotted numeric versions compare by number (0.10 > 0.9); anything else compares as text.
fn version_lt(a: &str, b: &str) -> bool {
    let parts = |v: &str| -> Vec<(u64, String)> {
        v.split('.')
            .map(|x| (x.parse::<u64>().unwrap_or(0), x.to_string()))
            .collect()
    };
    let (pa, pb) = (parts(a), parts(b));
    for k in 0..pa.len().max(pb.len()) {
        let x = pa.get(k).cloned().unwrap_or((0, String::new()));
        let y = pb.get(k).cloned().unwrap_or((0, String::new()));
        if x.0 != y.0 {
            return x.0 < y.0;
        }
        if x.1.parse::<u64>().is_err() && y.1.parse::<u64>().is_err() && x.1 != y.1 {
            return x.1 < y.1;
        }
    }
    false
}

/// The manifest record of an installed file: its path, folder, hash and mode.
fn file_record(w: &Want) -> Value {
    let mut m = Map::new();
    m.insert("path".into(), json!(w.path.to_string_lossy()));
    m.insert("root".into(), json!(w.root.to_string_lossy()));
    m.insert("root_existed".into(), json!(w.root_existed));
    m.insert("sha256".into(), json!(w.sha));
    if let Some(mode) = w.file.mode {
        m.insert("mode".into(), json!(mode));
    }
    Value::Object(m)
}

/// The install record of a bundle, as it is written to the manifest.
fn new_record(b: &Bundle, t: Target, project: &str, files: Vec<Value>, hooks: Vec<Value>) -> Value {
    let mut m = Map::new();
    m.insert("v".into(), json!(RECORD_V));
    m.insert("bundle".into(), json!(b.name));
    m.insert("version".into(), json!(b.version));
    m.insert("target".into(), json!(target_str(t)));
    if !project.is_empty() {
        m.insert("project".into(), json!(project));
    }
    m.insert("files".into(), Value::Array(files));
    m.insert("hooks".into(), Value::Array(hooks));
    Value::Object(m)
}

/// Where removing a file stops cleaning up empty folders: at the skills/agents folder
/// itself, or one level above it when the kit created that folder.
fn prune_limit(root: &str, existed: bool) -> Option<PathBuf> {
    let root = PathBuf::from(root);
    if existed {
        Some(root)
    } else {
        root.parent().map(Path::to_path_buf)
    }
}

/// Queue a bundle file to be written, with its folder and mode.
fn write_file(docs: &mut Docs, w: &Want) -> Result<()> {
    let td = docs.text(&w.path)?;
    td.new = Some(w.file.content.clone());
    td.mode = w.file.mode;
    td.prune_to = prune_limit(&w.root.to_string_lossy(), w.root_existed);
    Ok(())
}

/// Append the kit's group; returns whether `hooks` and `hooks.<event>` already existed.
fn add_hook(docs: &mut Docs, h: &WantHook) -> Result<(bool, bool, bool)> {
    let d = docs.get(&h.file, true)?;
    let file_existed = d.orig.is_some();
    let hooks_existed = d.value.get("hooks").is_some();
    let event_existed = d
        .value
        .get("hooks")
        .map(|x| x.get(&h.event).is_some())
        .unwrap_or(false);
    ensure_arr(&mut d.value, &["hooks"], &h.event)?.push(group_json(&h.matcher, &h.handler));
    Ok((hooks_existed, event_existed, file_existed))
}

/// A container (`hooks`, `hooks.<event>`) that one hook of a record created is the record's to
/// remove: set the flag on all of the record's hooks that share it, so the last one out
/// removes it.
fn normalize_flags(hooks: &mut [Value]) {
    let keys: Vec<(Value, Value)> = hooks
        .iter()
        .map(|h| (h["file"].clone(), h["event"].clone()))
        .collect();
    for i in 0..hooks.len() {
        for j in 0..hooks.len() {
            if keys[i].0 == keys[j].0 {
                if !flag(&hooks[j], "hooks_existed") {
                    hooks[i]["hooks_existed"] = json!(false);
                }
                if !flag(&hooks[j], "file_existed") {
                    hooks[i]["file_existed"] = json!(false);
                }
                if keys[i].1 == keys[j].1 && !flag(&hooks[j], "event_existed") {
                    hooks[i]["event_existed"] = json!(false);
                }
            }
        }
    }
}

/// A flag of a hook record; a record without it counts as "existed" (prune nothing).
fn flag(r: &Value, k: &str) -> bool {
    r.get(k).and_then(Value::as_bool).unwrap_or(true)
}

// ---- uninstall -------------------------------------------------------------

/// Remove what a bundle installed, keeping any file or hook the user changed.
pub fn uninstall(
    docs: &mut Docs,
    u: &Uninstall,
    notes: &mut Vec<String>,
    kept: &mut Vec<Kept>,
) -> Result<()> {
    let t = u.target;
    open_manifest(docs, true)?;
    let project = project_of(docs, t);
    let mut records = installs(docs)?;
    let idx = records
        .iter()
        .position(|r| rec_matches(r, &u.bundle, t, &project))
        .ok_or_else(|| no_installed(&u.bundle, t))?;
    let rec = records.remove(idx);

    for f in rec["files"].as_array().cloned().unwrap_or_default() {
        let p = PathBuf::from(f["path"].as_str().unwrap_or(""));
        match Docs::disk(&p) {
            Disk::Missing => notes.push(format!("{} is already gone; forgetting it", p.display())),
            Disk::Text(txt) if sha_hex(&txt) == f["sha256"].as_str().unwrap_or("") => {
                let td = docs.text(&p)?;
                td.new = None;
                td.prune_to = f["root"]
                    .as_str()
                    .and_then(|r| prune_limit(r, flag(&f, "root_existed")));
            }
            Disk::Text(_) => kept.push(Kept {
                path: p,
                reason: "you changed it".into(),
            }),
            Disk::Other(why) => kept.push(Kept {
                path: p,
                reason: format!("not a plain file we wrote ({why})"),
            }),
        }
    }
    for h in rec["hooks"].as_array().cloned().unwrap_or_default() {
        let file = PathBuf::from(h["file"].as_str().unwrap_or(""));
        let ev = h["event"].as_str().unwrap_or("").to_string();
        let (pe, ph) = (!flag(&h, "event_existed"), !flag(&h, "hooks_existed"));
        let created = !flag(&h, "file_existed");
        let d = docs.get(&file, true)?;
        if created {
            d.delete_if_empty = true;
        }
        let m = h.get("matcher").and_then(Value::as_str);
        if !remove_handler(&mut d.value, &ev, &h["handler"], m, pe, ph)? {
            kept.push(Kept {
                path: file.clone(),
                reason: format!("the {ev} hook entry was changed or removed by you"),
            });
        }
        // Another bundle's group may still sit in a container this one created: the
        // container is theirs to remove now.
        for other in records.iter_mut() {
            if let Some(hs) = other.get_mut("hooks").and_then(Value::as_array_mut) {
                for oh in hs.iter_mut() {
                    if oh["file"] == h["file"] {
                        if pe && oh["event"] == h["event"] {
                            oh["event_existed"] = json!(false);
                        }
                        if ph {
                            oh["hooks_existed"] = json!(false);
                        }
                        if created {
                            oh["file_existed"] = json!(false);
                        }
                    }
                }
            }
        }
    }
    set_installs(docs, records)
}

/// The kit edited an installed file itself (a model or deny-list change): record the new hash so
/// that `uninstall` still removes it. Only when the file was still as installed before the edit.
pub(crate) fn refresh_recorded_hash(
    docs: &mut Docs,
    path: &Path,
    before: &str,
    after: &str,
) -> Result<()> {
    let mut records = installs(docs)?;
    let (b, a) = (sha_hex(before), sha_hex(after));
    let mut changed = false;
    for r in records.iter_mut() {
        if let Some(files) = r.get_mut("files").and_then(Value::as_array_mut) {
            for f in files.iter_mut() {
                if f["path"] == path.to_string_lossy().as_ref() && f["sha256"] == b.as_str() {
                    f["sha256"] = json!(a);
                    changed = true;
                }
            }
        }
    }
    if changed {
        set_installs(docs, records)?;
    }
    Ok(())
}

/// Installed files of a bundle that are no longer as installed (edited, or gone).
pub fn edited_files(docs: &mut Docs, bundle: &str, t: Target) -> Result<Vec<PathBuf>> {
    let project = project_of(docs, t);
    let records = installs(docs)?;
    let mut out = Vec::new();
    if let Some(r) = records.iter().find(|r| rec_matches(r, bundle, t, &project)) {
        for f in r["files"].as_array().cloned().unwrap_or_default() {
            let p = PathBuf::from(f["path"].as_str().unwrap_or(""));
            match Docs::disk(&p) {
                Disk::Text(txt) if sha_hex(&txt) == f["sha256"].as_str().unwrap_or("") => {}
                _ => out.push(p),
            }
        }
    }
    Ok(out)
}

/// An install record that counts in the folder the kit runs in: a user-scope one, or one made
/// for this very project (another project's records stay in the manifest but are not shown).
fn applies_here(docs: &Docs, r: &Value) -> bool {
    let p = r["project"].as_str().unwrap_or("");
    p.is_empty() || p == docs.env.project_key()
}

/// One line per installed record that counts here, for `bundles`.
pub fn installed(docs: &mut Docs) -> Result<Vec<(String, String, String)>> {
    let here: Vec<Value> = installs(docs)?
        .into_iter()
        .filter(|r| applies_here(docs, r))
        .collect();
    Ok(here
        .iter()
        .map(|r| {
            (
                r["bundle"].as_str().unwrap_or("").to_string(),
                r["version"].as_str().unwrap_or("").to_string(),
                r["target"].as_str().unwrap_or("").to_string(),
            )
        })
        .collect())
}

/// The first word of a hook command the kit wrote: the binary, shell-quoted by `shell_quote`.
fn command_binary(cmd: &str) -> Option<PathBuf> {
    let rest = cmd.strip_prefix('\'')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        if c == '\'' {
            // `'\''` is a quote inside the path; a lone quote ends it
            let tail = chars.as_str();
            if let Some(after) = tail.strip_prefix("\\''") {
                out.push('\'');
                chars = after.chars();
                continue;
            }
            return Some(PathBuf::from(out));
        }
        out.push(c);
    }
    None
}

/// The binaries the hooks of an installed bundle run (as recorded at install), without repeats.
pub fn hook_binaries(docs: &mut Docs, bundle: &str, target: Target) -> Result<Vec<PathBuf>> {
    let mut out: Vec<PathBuf> = Vec::new();
    for r in installs(docs)? {
        if r["bundle"] != bundle || r["target"] != target_str(target) || !applies_here(docs, &r) {
            continue;
        }
        for h in r["hooks"].as_array().into_iter().flatten() {
            if let Some(b) = h["handler"]["command"].as_str().and_then(command_binary) {
                if !out.contains(&b) {
                    out.push(b);
                }
            }
        }
    }
    Ok(out)
}

/// Every install record in the manifest, whatever project it is for.
pub fn all_records(docs: &mut Docs) -> Result<Vec<Value>> {
    installs(docs)
}

/// Does the system report that nothing exists at this path?
fn not_found(p: &str) -> bool {
    matches!(std::fs::symlink_metadata(p), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
}

/// The nearest folder that still exists is where drives are mounted: the path is on a drive
/// that is not connected, not a folder that was deleted.
fn volume_missing(p: &Path) -> bool {
    p.ancestors().skip(1).find(|a| a.exists()).is_none_or(|a| {
        ["/", "/Volumes", "/mnt", "/media", "/net", "/run/media"]
            .iter()
            .any(|m| a == Path::new(m))
            || a.parent()
                .is_some_and(|q| q == Path::new("/run/media") || q == Path::new("/media"))
    })
}

/// A record whose project is gone for sure: the system answers "not found" for the project
/// folder and for every file and settings file the record names. A folder that cannot be read
/// (no permission), a drive that is not connected, or a worktree that still holds the files is
/// not gone.
pub fn is_orphan(r: &Value) -> bool {
    let p = r["project"].as_str().unwrap_or("");
    if p.is_empty() || !not_found(p) || volume_missing(Path::new(p)) {
        return false;
    }
    let files = r["files"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| f["path"].as_str());
    let hooks = r["hooks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|h| h["file"].as_str());
    files.chain(hooks).all(not_found)
}

/// Remove the records of projects that are gone from the manifest. Nothing else is touched.
pub fn forget_orphans(docs: &mut Docs, notes: &mut Vec<String>) -> Result<usize> {
    // install and uninstall open the manifest with a backup first; so does this, so that a
    // wrong forget can be undone
    open_manifest(docs, true)?;
    let all = installs(docs)?;
    let (gone, keep): (Vec<Value>, Vec<Value>) = all.into_iter().partition(is_orphan);
    if gone.is_empty() {
        return Ok(0);
    }
    for g in &gone {
        notes.push(format!(
            "forget {} {} ({}: the folder is gone)",
            g["bundle"].as_str().unwrap_or("?"),
            g["version"].as_str().unwrap_or(""),
            g["project"].as_str().unwrap_or("")
        ));
    }
    set_installs(docs, keep)?;
    Ok(gone.len())
}

/// Is there a record of this bundle at this scope, for this project when the scope is a project's?
pub fn is_recorded(docs: &mut Docs, bundle: &str, t: Target) -> Result<bool> {
    let project = project_of(docs, t);
    Ok(installs(docs)?
        .iter()
        .any(|r| rec_matches(r, bundle, t, &project)))
}

#[cfg(test)]
mod command_binary_tests {
    use super::*;

    #[test]
    fn the_binary_is_read_back_from_a_quoted_command() {
        let p = Path::new("/opt/it's here/kanban-kit");
        let cmd = format!("{} hook agent-limit", shell_quote(p));
        assert_eq!(command_binary(&cmd), Some(p.to_path_buf()));
        assert_eq!(
            command_binary("'/a/kanban-kit' hook x"),
            Some(PathBuf::from("/a/kanban-kit"))
        );
        assert_eq!(command_binary("kanban-kit hook x"), None);
        assert_eq!(command_binary("'/unterminated"), None);
    }
}
