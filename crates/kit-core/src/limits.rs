//! The parallel-subagent limit: the numbers (`limits.json`) and the hook that enforces them.
//!
//! The hook (`kanban-kit hook agent-limit`) reads one Claude Code hook event on stdin. It must
//! never block the user's work because of its own failure: every error path allows the spawn,
//! and the only thing it ever prints is a deny decision.
use crate::agentcfg;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// The Claude Code model families a limit can name. Any other model counts as `other`.
pub const FAMILIES: [&str; 4] = ["opus", "sonnet", "haiku", "fable"];
/// The Antigravity model families a limit can name. Any other model counts as `other`.
pub const AGY_FAMILIES: [&str; 3] = ["pro", "flash", "flash_lite"];
/// All valid model family keys across both harnesses.
const ALL_FAMILIES: [&str; 7] = [
    "opus",
    "sonnet",
    "haiku",
    "fable",
    "pro",
    "flash",
    "flash_lite",
];
/// Minutes before a stuck subagent slot expires, when the file sets no value.
pub const DEFAULT_STALE_MINUTES: u64 = 60;
/// The highest count a total or per-family limit may be set to (not stale minutes).
const MAX_LIMIT: u64 = 100;

/// The parallel-subagent limits from `limits.json`; a missing value means no limit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Limits {
    /// Most subagents running at once across all models, or `None` for no total.
    pub total: Option<u32>,
    /// Most subagents running at once per model family, keyed by family name.
    pub models: BTreeMap<String, u32>,
    /// Minutes before a stuck slot expires, or `None` for the default.
    pub stale_minutes: Option<u64>,
}

impl Limits {
    /// The example set from --recommended and the TUI r key: 6 in total, 2 opus, 4 sonnet, 8 haiku.
    pub fn recommended() -> Limits {
        Self::recommended_for(crate::paths::Harness::Claude)
    }

    /// The example set for `harness`: Claude (`opus`/`sonnet`/`haiku`) or Antigravity (`pro`/`flash`/`flash_lite`).
    pub fn recommended_for(harness: crate::paths::Harness) -> Limits {
        let pairs: [(&str, u32); 3] = match harness {
            crate::paths::Harness::Claude => [("opus", 2), ("sonnet", 4), ("haiku", 8)],
            crate::paths::Harness::Antigravity => [("pro", 2), ("flash", 4), ("flash_lite", 8)],
        };
        Limits {
            total: Some(6),
            models: pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
            stale_minutes: None,
        }
    }

    /// Minutes before a stuck slot expires: the set value, or the default.
    pub fn stale(&self) -> u64 {
        self.stale_minutes.unwrap_or(DEFAULT_STALE_MINUTES)
    }

    /// Checks that the families are known and the numbers are in range; returns the first problem.
    pub fn validate(&self) -> Result<(), String> {
        for (k, v) in &self.models {
            if !ALL_FAMILIES.contains(&k.as_str()) {
                return Err(format!(
                    "unknown model family {k:?}: use opus, sonnet, haiku, fable (Claude) or pro, flash, flash_lite (Antigravity)"
                ));
            }
            if u64::from(*v) > MAX_LIMIT {
                return Err(format!("{k}: {v} is over {MAX_LIMIT}"));
            }
        }
        if let Some(t) = self.total {
            if u64::from(t) > MAX_LIMIT {
                return Err(format!("total: {t} is over {MAX_LIMIT}"));
            }
        }
        if let Some(s) = self.stale_minutes {
            if !(5..=1440).contains(&s) {
                return Err(format!("stale minutes: {s} is not between 5 and 1440"));
            }
        }
        Ok(())
    }

    /// Writes the limits as the pretty JSON stored in `limits.json`, with a final newline.
    pub fn to_json(&self) -> String {
        let mut m = Map::new();
        m.insert("version".into(), json!(1));
        if let Some(t) = self.total {
            m.insert("total".into(), json!(t));
        }
        let models: Map<String, Value> = ALL_FAMILIES
            .iter()
            .filter_map(|f| self.models.get(*f).map(|v| (f.to_string(), json!(v))))
            .collect();
        if !models.is_empty() {
            m.insert("models".into(), Value::Object(models));
        }
        if let Some(s) = self.stale_minutes {
            m.insert("stale_after_minutes".into(), json!(s));
        }
        let mut s = serde_json::to_string_pretty(&Value::Object(m)).expect("json");
        s.push('\n');
        s
    }

    /// Parse `limits.json`. Anything not understood is an error (the hook then allows).
    pub fn parse(text: &str) -> Result<Limits, String> {
        let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
            .map_err(|e| format!("not valid JSON: {e}"))?;
        let o = v.as_object().ok_or("the top level is not an object")?;
        let uint = |x: &Value, what: &str| -> Result<u32, String> {
            x.as_u64()
                .filter(|n| *n <= MAX_LIMIT)
                .map(|n| n as u32)
                .ok_or_else(|| format!("{what} must be a whole number from 0 to {MAX_LIMIT}"))
        };
        let mut l = Limits::default();
        if let Some(t) = o.get("total").filter(|t| !t.is_null()) {
            l.total = Some(uint(t, "total")?);
        }
        if let Some(m) = o.get("models").filter(|m| !m.is_null()) {
            let m = m.as_object().ok_or("models is not an object")?;
            for (k, x) in m {
                if x.is_null() {
                    continue;
                }
                l.models.insert(k.to_lowercase(), uint(x, k)?);
            }
        }
        if let Some(s) = o.get("stale_after_minutes").filter(|s| !s.is_null()) {
            l.stale_minutes = Some(s.as_u64().ok_or("stale_after_minutes must be a number")?);
        }
        // Unknown families are ignored by the hook (they cannot match anything).
        l.models.retain(|k, _| ALL_FAMILIES.contains(&k.as_str()));
        l.stale_minutes = l.stale_minutes.map(|s| s.clamp(5, 1440));
        Ok(l)
    }
}

/// The kanban-kit folder inside a home folder.
pub fn kit_dir(home: &Path) -> PathBuf {
    home.join(".claude/kanban-kit")
}
/// The user's `limits.json`, inside the kit folder of `home`.
pub fn limits_path(home: &Path) -> PathBuf {
    kit_dir(home).join("limits.json")
}
/// Harness-aware user `limits.json` (`~/.claude/kanban-kit/` or `~/.gemini/config/kanban-kit/`).
pub fn limits_path_for(env: &crate::paths::Env) -> PathBuf {
    env.kit_state_dir().join("limits.json")
}
/// A project's own limits: `<project>/.claude/kanban-kit/limits.json`. When it exists it is used
/// instead of the user's file for sessions in that project (nothing is merged).
pub fn project_limits_path(top: &Path) -> PathBuf {
    top.join(".claude/kanban-kit/limits.json")
}
/// Harness-aware project `limits.json` (`.claude/kanban-kit/` or `.agents/kanban-kit/`).
pub fn project_limits_path_for(env: &crate::paths::Env) -> PathBuf {
    match env.harness {
        crate::paths::Harness::Claude => project_limits_path(&env.project_top),
        crate::paths::Harness::Antigravity => env.agy_project_dir().join("kanban-kit/limits.json"),
    }
}

/// The project limits file that applies to a session started in `start`: the nearest one in
/// `start` or a folder above it, never looking in or above the home folder.
pub fn find_project_limits(start: &Path, home: &Path) -> Option<PathBuf> {
    find_project_limits_for(start, home, crate::paths::Harness::Claude)
}

/// Harness-aware lookup for the nearest project `limits.json` above `start`.
pub fn find_project_limits_for(
    start: &Path,
    home: &Path,
    harness: crate::paths::Harness,
) -> Option<PathBuf> {
    if !start.is_absolute() {
        return None;
    }
    for dir in start.ancestors() {
        if dir == home || dir.parent().is_none() {
            return None;
        }
        let p = match harness {
            crate::paths::Harness::Claude => project_limits_path(dir),
            crate::paths::Harness::Antigravity => dir.join(".agents/kanban-kit/limits.json"),
        };
        if fs::symlink_metadata(&p).is_ok() {
            return Some(p);
        }
    }
    None
}

/// The folder where the hook keeps one state file per session.
pub fn state_dir(home: &Path) -> PathBuf {
    kit_dir(home).join("agents")
}

/// Harness-aware folder where the hook keeps per-session subagent state files.
pub fn state_dir_for(home: &Path, harness: crate::paths::Harness) -> PathBuf {
    match harness {
        crate::paths::Harness::Claude => state_dir(home),
        crate::paths::Harness::Antigravity => home.join(".gemini/config/kanban-kit/agents"),
    }
}

/// True if the id is short and has only letters, digits, `-` and `_`, so it is safe in a file name.
pub fn valid_session_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// opus | sonnet | haiku | fable | other (Claude Code model families).
pub fn family(raw: &str) -> &'static str {
    let mut s = raw.trim().to_lowercase();
    if let Some(i) = s.find('[') {
        s.truncate(i);
    }
    if let Some(i) = s.find('@') {
        s.truncate(i);
    }
    for f in FAMILIES {
        if s.contains(f) {
            return f;
        }
    }
    "other"
}

/// pro | flash | flash_lite | other (Antigravity model families).
pub fn agy_family(raw: &str) -> &'static str {
    let mut s = raw.trim().to_lowercase();
    if let Some(i) = s.find('[') {
        s.truncate(i);
    }
    if let Some(i) = s.find('@') {
        s.truncate(i);
    }
    if s == "flash_lite"
        || s.contains("flash-lite")
        || s.contains("hydrogen")
        || s.contains("haiku")
    {
        return "flash_lite";
    }
    if s == "pro" || s.contains("carbon") || s.contains("gemini-pro") || s.contains("opus") {
        return "pro";
    }
    if s == "flash" || s.contains("neon") || s.contains("helium") || s.contains("sonnet") {
        return "flash";
    }
    "other"
}

// ---- the hook --------------------------------------------------------------------------

/// What the hook needs from its surroundings: the home folder, the project and the time.
pub struct HookCtx {
    /// The user's home folder, where the limit and state files live.
    pub home: PathBuf,
    /// Project folder (CLAUDE_PROJECT_DIR), used when the event has no `cwd`.
    pub project_dir: Option<PathBuf>,
    /// The subagent model from `CLAUDE_CODE_SUBAGENT_MODEL`, if it is set.
    pub env_model: Option<String>,
    /// True when `CLAUDE_CODE_SUBAGENT_MODEL_FORCE` is `1`, so that model beats the agent's own.
    pub env_force: bool,
    /// Seconds since the epoch.
    pub now: u64,
}

impl HookCtx {
    /// Builds the context from the running hook's environment; `None` if there is no home folder.
    pub fn from_process() -> Option<HookCtx> {
        let home = crate::paths::home_dir()?;
        Some(HookCtx {
            home,
            project_dir: std::env::var_os("CLAUDE_PROJECT_DIR").map(PathBuf::from),
            env_model: std::env::var("CLAUDE_CODE_SUBAGENT_MODEL").ok(),
            env_force: std::env::var("CLAUDE_CODE_SUBAGENT_MODEL_FORCE").as_deref() == Ok("1"),
            now: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
        })
    }
}

/// One running subagent counted against the limits.
#[derive(Clone, Debug, Default)]
struct Slot {
    /// Model family of the subagent, as `family` reports it.
    family: String,
    /// The model name Claude Code reported, shortened for display.
    raw: String,
    /// The id Claude Code gave the agent once it started, if it is known yet.
    agent_id: Option<String>,
    /// When the slot was taken, in seconds since the epoch.
    t: u64,
}

/// Appends one line to `hook.log`, moving the file aside once it passes 1 MB.
fn log(ctx: &HookCtx, msg: &str) {
    let dir = kit_dir(&ctx.home);
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let p = dir.join("hook.log");
    if fs::metadata(&p)
        .map(|m| m.len() > 1_000_000)
        .unwrap_or(false)
    {
        let _ = fs::rename(&p, dir.join("hook.log.1"));
    }
    use std::io::Write;
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&p) {
        let _ = writeln!(f, "{} {msg}", ctx.now);
    }
}

/// Agents whose SubagentStop came before their PostToolUse bound the id: id -> time.
type Stopped = BTreeMap<String, u64>;

/// Reads a session's state file: its running slots and the agents that already stopped.
fn load_state(path: &Path) -> (BTreeMap<String, Slot>, Stopped) {
    let Ok(text) = fs::read_to_string(path) else {
        return Default::default();
    };
    let Ok(v) = serde_json::from_str::<Value>(&text) else {
        return Default::default();
    };
    let mut stopped = Stopped::new();
    if let Some(m) = v.get("stopped").and_then(Value::as_object) {
        for (id, t) in m {
            stopped.insert(id.clone(), t.as_u64().unwrap_or(0));
        }
    }
    let mut out = BTreeMap::new();
    if let Some(m) = v.get("slots").and_then(Value::as_object) {
        for (id, s) in m {
            out.insert(
                id.clone(),
                Slot {
                    family: s["family"].as_str().unwrap_or("other").to_string(),
                    raw: s["raw"].as_str().unwrap_or("").to_string(),
                    agent_id: s["agent_id"].as_str().map(String::from),
                    t: s["t"].as_u64().unwrap_or(0),
                },
            );
        }
    }
    (out, stopped)
}

/// Writes a session's state file through a temporary file, then renames it into place.
fn save_state(
    path: &Path,
    slots: &BTreeMap<String, Slot>,
    stopped: &Stopped,
) -> std::io::Result<()> {
    let m: Map<String, Value> = slots
        .iter()
        .map(|(id, s)| {
            (
                id.clone(),
                json!({"family": s.family, "raw": s.raw, "agent_id": s.agent_id, "t": s.t}),
            )
        })
        .collect();
    let text =
        serde_json::to_string(&json!({"v": 1, "slots": m, "stopped": stopped})).expect("json");
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    fs::write(&tmp, text)?;
    set_private(&tmp);
    fs::rename(&tmp, path)
}

/// Makes a file readable and writable by its owner only.
#[cfg(unix)]
fn set_private(p: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(p, fs::Permissions::from_mode(0o600));
}
/// Makes a file readable and writable by its owner only; a no-op off Unix.
#[cfg(not(unix))]
fn set_private(_: &Path) {}

/// True if the path is a real folder, not a symlink or a file.
fn is_plain_dir(p: &Path) -> bool {
    fs::symlink_metadata(p)
        .map(|m| m.is_dir() && !m.file_type().is_symlink())
        .unwrap_or(false)
}

/// Run `f` with the state folder locked (waits at most ~300 ms; then gives up: allow).
fn with_lock<T>(dir: &Path, f: impl FnOnce() -> T) -> Option<T> {
    // A folder can be locked on Unix; on Windows it cannot be opened as a file, so a lock
    // file inside it is used.
    #[cfg(unix)]
    let d = fs::File::open(dir).ok()?;
    #[cfg(not(unix))]
    let d = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(".lock"))
        .ok()?;
    for _ in 0..30 {
        match d.try_lock() {
            Ok(()) => return Some(f()),
            Err(std::fs::TryLockError::WouldBlock) => {
                std::thread::sleep(std::time::Duration::from_millis(10))
            }
            Err(_) => return None,
        }
    }
    None
}

/// The model set in the agent file called `name`, looked up in the project, then at home.
fn agent_file_model(ctx: &HookCtx, cwd: Option<&Path>, name: &str) -> Option<String> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(c) = ctx.project_dir.as_deref().or(cwd) {
        dirs.push(c.join(".claude/agents"));
    }
    dirs.push(ctx.home.join(".claude/agents"));
    for d in dirs {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        let mut files: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "md"))
            .collect();
        files.sort();
        for p in files {
            if fs::metadata(&p).map(|m| m.len() > 200_000).unwrap_or(true) {
                continue;
            }
            let Ok(text) = fs::read_to_string(&p) else {
                continue;
            };
            let Ok(fm) = agentcfg::parse(&text) else {
                continue;
            };
            if fm.value("name").as_deref() == Some(name) {
                return fm.model(&text);
            }
        }
    }
    None
}

/// The model a new subagent will run on, as the raw value Claude Code would use.
fn effective_model(ctx: &HookCtx, v: &Value) -> String {
    let usable = |s: Option<String>| s.filter(|s| !s.is_empty() && s != "inherit");
    let env = usable(ctx.env_model.clone());
    if ctx.env_force {
        if let Some(e) = &env {
            return e.clone();
        }
    }
    let input = &v["tool_input"];
    if let Some(m) = usable(input["model"].as_str().map(String::from)) {
        return m;
    }
    if let Some(name) = input["subagent_type"].as_str() {
        if name.contains(':') {
            // a plugin's agent: its model is in the plugin, not found here, and the parent's
            // model would be wrong: count it in the total only
            return usable(env).unwrap_or_else(|| "plugin-agent".to_string());
        }
        let cwd = v["cwd"].as_str().map(PathBuf::from);
        if let Some(m) = usable(agent_file_model(ctx, cwd.as_deref(), name)) {
            return m;
        }
    }
    if let Some(e) = env {
        return e;
    }
    v["model"].as_str().unwrap_or("").to_string()
}

/// The JSON answer that makes Claude Code refuse a subagent, with `reason` shown to Claude.
fn deny(reason: &str) -> String {
    json!({"hookSpecificOutput": {
        "hookEventName": "PreToolUse",
        "permissionDecision": "deny",
        "permissionDecisionReason": reason,
    }})
    .to_string()
}

/// Drops control characters and keeps at most 64 characters of a model name.
fn shorten(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(64).collect()
}

/// The limits that apply: the project's own file when the session's folder has one, else the user's.
fn read_limits(ctx: &HookCtx, cwd: Option<&Path>) -> Option<Limits> {
    let p = cwd
        .or(ctx.project_dir.as_deref())
        .and_then(|c| find_project_limits(c, &ctx.home))
        .unwrap_or_else(|| limits_path(&ctx.home));
    // only a regular file: a FIFO would block the hook until Claude Code kills it
    if fs::metadata(&p).map(|m| !m.is_file()).unwrap_or(false) {
        log(
            ctx,
            &format!("{} is not a regular file; no limit applied", p.display()),
        );
        return None;
    }
    let text = match fs::read_to_string(&p) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => {
            log(ctx, &format!("cannot read {}: {e}", p.display()));
            return None;
        }
    };
    match Limits::parse(&text) {
        Ok(l) => Some(l),
        Err(e) => {
            log(ctx, &format!("{}: {e}; no limit applied", p.display()));
            None
        }
    }
}

/// Live and finished child subagents read from Antigravity's `conversation_summaries.db`.
struct AgyChildren {
    /// Currently running `(conversation_id, agent_name)` pairs.
    running: Vec<(String, String)>,
    /// Conversation ids of children that are idle or killed.
    finished: Vec<String>,
}

/// Query Antigravity's `conversation_summaries.db` (read-only) for children of `parent_conv`.
fn query_agy_children(home: &Path, parent_conv: &str) -> Option<AgyChildren> {
    if !valid_session_id(parent_conv) {
        return None;
    }
    let db = home.join(".gemini/antigravity/conversation_summaries.db");
    if !db.is_file() {
        return None;
    }
    let sql = format!(
        "SELECT conversation_id, agent_name, status, killed FROM conversation_summaries WHERE parent_conversation_id = '{parent_conv}'"
    );
    let out = std::process::Command::new("sqlite3")
        .args(["-readonly", "-json"])
        .arg(&db)
        .arg(&sql)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let rows: Vec<Value> = serde_json::from_slice(&out.stdout).ok()?;
    let mut running = Vec::new();
    let mut finished = Vec::new();
    for r in rows {
        let Some(cid) = r.get("conversation_id").and_then(Value::as_str) else {
            continue;
        };
        let status = r.get("status").and_then(Value::as_str).unwrap_or("");
        let killed = r.get("killed").and_then(Value::as_i64).unwrap_or(0) != 0;
        let agent = r
            .get("agent_name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if status == "CASCADE_RUN_STATUS_RUNNING" && !killed {
            running.push((cid.to_string(), agent));
        } else {
            finished.push(cid.to_string());
        }
    }
    Some(AgyChildren { running, finished })
}

/// Resolve an Antigravity subagent's model from `toolCall.args.Model`, agent `.md`, or parent model.
fn resolve_agy_model(ctx: &HookCtx, cwd: Option<&Path>, v: &Value) -> String {
    let args = &v["toolCall"]["args"];
    let explicit = args["Model"].as_str().unwrap_or("").trim();
    if !explicit.is_empty() && !explicit.eq_ignore_ascii_case("inherit") {
        return explicit.to_string();
    }
    if let Some(type_name) = args["TypeName"].as_str().filter(|s| !s.is_empty()) {
        let env = crate::paths::Env::with_harness(
            ctx.home.clone(),
            cwd.unwrap_or(&ctx.home),
            crate::paths::Harness::Antigravity,
        );
        for target in [crate::changes::Target::Shared, crate::changes::Target::User] {
            if let Ok((Some(m), _, _)) = crate::antigravity::current_agent(&env, type_name, target)
            {
                if !m.eq_ignore_ascii_case("inherit") {
                    return m;
                }
            }
        }
    }
    v["modelName"].as_str().unwrap_or("").to_string()
}

/// Read Antigravity limits: nearest `<project>/.agents/kanban-kit/limits.json`, else user's.
fn read_agy_limits(ctx: &HookCtx, cwd: Option<&Path>) -> Option<Limits> {
    let p = cwd
        .or(ctx.project_dir.as_deref())
        .and_then(|c| find_project_limits_for(c, &ctx.home, crate::paths::Harness::Antigravity))
        .unwrap_or_else(|| ctx.home.join(".gemini/config/kanban-kit/limits.json"));
    if fs::metadata(&p).map(|m| !m.is_file()).unwrap_or(false) {
        return None;
    }
    let text = fs::read_to_string(&p).ok()?;
    Limits::parse(&text).ok()
}

/// Handle one Antigravity `limit-agents` hook event (`PreToolUse`, `PostToolUse`, `Stop`).
/// Uses live `conversation_summaries.db` subagent status plus per-turn pending slots.
pub fn handle_antigravity(ctx: &HookCtx, input: &str) -> Option<String> {
    let v: Value = serde_json::from_str(input).ok()?;
    let event = v["hookEventName"].as_str()?;
    let conv = v["conversationId"]
        .as_str()
        .filter(|s| valid_session_id(s))?;
    let cwd = v["cwd"].as_str().map(Path::new);
    let dir = state_dir_for(&ctx.home, crate::paths::Harness::Antigravity);
    let _ = fs::create_dir_all(&dir);
    let file = dir.join(format!("agy-{conv}.json"));
    let limits = read_agy_limits(ctx, cwd).unwrap_or_default();
    let stale_secs = limits.stale().saturating_mul(60);

    // State entries: [{"id": "<tool_call_id or conv_id>", "conv": "<child_conv_id>", "family": "opus", "at": 123}]
    let mut entries: Vec<Value> = fs::read_to_string(&file)
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<Value>>(&s).ok())
        .unwrap_or_default();

    // Prune stale entries first.
    entries.retain(|e| {
        let at = e["at"].as_u64().unwrap_or(0);
        ctx.now.saturating_sub(at) < stale_secs
    });

    // Reconcile against live Antigravity DB when available.
    if let Some(AgyChildren { running, finished }) = query_agy_children(&ctx.home, conv) {
        // Remove any slot whose child conversation has finished or been killed.
        entries.retain(|e| {
            let child = e["conv"].as_str().unwrap_or("");
            child.is_empty() || !finished.iter().any(|f| f == child)
        });
        // Also drop unlinked pending slots older than 15s once DB reconciliation runs.
        entries.retain(|e| {
            let child = e["conv"].as_str().unwrap_or("");
            let at = e["at"].as_u64().unwrap_or(0);
            !child.is_empty() || ctx.now.saturating_sub(at) < 15
        });
        // Ensure every live RUNNING child in DB is counted at least once.
        for (cid, agent_name) in &running {
            let already = entries
                .iter()
                .any(|e| e["conv"].as_str() == Some(cid.as_str()));
            if !already {
                let fam = agy_family(agent_name);
                entries.push(json!({
                    "id": cid,
                    "conv": cid,
                    "family": fam,
                    "at": ctx.now,
                }));
            }
        }
    }

    match event {
        "PreToolUse" => {
            if v["toolCall"]["name"].as_str() != Some("invoke_subagent") {
                return None;
            }
            if limits.total.is_none() && limits.models.is_empty() {
                return None;
            }
            let raw_model = resolve_agy_model(ctx, cwd, &v);
            let fam = agy_family(&raw_model);
            let total_now = entries.len() as u32;
            let fam_now = entries
                .iter()
                .filter(|e| e["family"].as_str() == Some(fam))
                .count() as u32;
            if let Some(lim) = limits.models.get(fam).copied() {
                if fam_now >= lim {
                    let _ = fs::write(&file, serde_json::to_string(&entries).unwrap_or_default());
                    return Some(
                        json!({
                            "decision": "deny",
                            "reason": format!(
                                "limit-agents: {fam_now} {fam} subagent(s) already running (limit {lim} for model {}). Wait for one to finish or raise limits with `kanban-kit --agent antigravity limits`.",
                                shorten(&raw_model)
                            )
                        })
                        .to_string(),
                    );
                }
            }
            if let Some(lim) = limits.total {
                if total_now >= lim {
                    let _ = fs::write(&file, serde_json::to_string(&entries).unwrap_or_default());
                    return Some(
                        json!({
                            "decision": "deny",
                            "reason": format!(
                                "limit-agents: {total_now} subagent(s) already running (total limit {lim}). Wait for one to finish or raise limits with `kanban-kit --agent antigravity limits`."
                            )
                        })
                        .to_string(),
                    );
                }
            }
            let call_id = v["toolCall"]["id"]
                .as_str()
                .unwrap_or("pending")
                .to_string();
            entries.push(json!({
                "id": call_id,
                "conv": "",
                "family": fam,
                "at": ctx.now,
            }));
            let _ = fs::write(&file, serde_json::to_string(&entries).unwrap_or_default());
            Some(json!({"decision": "allow"}).to_string())
        }
        "PostToolUse" => {
            let name = v["toolCall"]["name"].as_str().unwrap_or("");
            if name == "invoke_subagent" {
                let call_id = v["toolCall"]["id"].as_str().unwrap_or("");
                // Extract returned conversationId from toolResult if present.
                let res_str = v["toolResult"].to_string();
                if let Some(cid) = extract_uuid_after(&res_str, "conversationId") {
                    if let Some(slot) = entries
                        .iter_mut()
                        .rev()
                        .find(|e| e["id"].as_str() == Some(call_id))
                    {
                        slot["conv"] = json!(cid);
                    }
                }
            }
            let _ = fs::write(&file, serde_json::to_string(&entries).unwrap_or_default());
            None
        }
        "Stop" => {
            let _ = fs::write(&file, serde_json::to_string(&entries).unwrap_or_default());
            None
        }
        _ => None,
    }
}

/// Extract a UUID-like token appearing shortly after `needle` in a serialized tool result.
fn extract_uuid_after(haystack: &str, needle: &str) -> Option<String> {
    let idx = haystack.find(needle)?;
    let tail = &haystack[idx + needle.len()..];
    let mut cur = String::new();
    for ch in tail.chars().take(120) {
        if ch.is_ascii_hexdigit() || ch == '-' {
            cur.push(ch);
        } else if cur.len() >= 32 && cur.contains('-') {
            return Some(cur);
        } else {
            cur.clear();
        }
    }
    (cur.len() >= 32 && cur.contains('-')).then_some(cur)
}

/// Handle one hook event. Returns the text to print on stdout (a deny decision), if any.
pub fn handle(ctx: &HookCtx, input: &str) -> Option<String> {
    let v: Value = serde_json::from_str(input).ok()?;
    let event = v["hook_event_name"].as_str()?;
    let sid = v["session_id"].as_str().filter(|s| valid_session_id(s))?;
    let dir = state_dir(&ctx.home);
    let file = dir.join(format!("{sid}.json"));

    match event {
        "SessionStart" => {
            let src = v["source"].as_str().unwrap_or("");
            if (src == "startup" || src == "resume") && is_plain_dir(&dir) {
                let _ = fs::remove_file(&file);
                gc(&dir, ctx.now);
            }
            None
        }
        "SessionEnd" => {
            if is_plain_dir(&dir) {
                let _ = fs::remove_file(&file);
            }
            None
        }
        "PreToolUse" => {
            if v["tool_name"].as_str() != Some("Agent") {
                return None;
            }
            let id = v["tool_use_id"].as_str().filter(|s| !s.is_empty())?;
            let cwd = v["cwd"].as_str().map(PathBuf::from);
            let limits = read_limits(ctx, cwd.as_deref())?;
            let raw = effective_model(ctx, &v);
            let fam = family(&raw);
            if fs::create_dir_all(&dir).is_err() || !is_plain_dir(&dir) {
                log(ctx, "state folder is not usable; allowed");
                return None;
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
            }
            with_lock(&dir, || {
                let (mut slots, mut stopped) = load_state(&file);
                expire(&mut slots, ctx.now, limits.stale());
                stopped.retain(|_, t| *t <= ctx.now && ctx.now - *t <= 600);
                let mut by: BTreeMap<&str, u32> = BTreeMap::new();
                for s in slots.values() {
                    *by.entry(s.family.as_str()).or_default() += 1;
                }
                let total = slots.len() as u32;
                let mine = by.get(fam).copied().unwrap_or(0);
                let model_full = limits.models.get(fam).is_some_and(|l| mine >= *l);
                let total_full = limits.total.is_some_and(|l| total >= l);
                if model_full || total_full {
                    let name = if fam == "other" {
                        shorten(&raw)
                    } else {
                        fam.to_string()
                    };
                    let mut msg = if model_full {
                        let l = limits.models[fam];
                        if l == 0 {
                            format!("kanban-kit: {name} subagents are not allowed here (limit 0).")
                        } else {
                            format!(
                                "kanban-kit: {mine} of {l} {name} subagent{} already running in this session.",
                                if mine == 1 { " is" } else {"s are"}
                            )
                        }
                    } else {
                        format!(
                            "kanban-kit: {total} of {} subagents (all models) are already running in this session.",
                            limits.total.unwrap_or(0)
                        )
                    };
                    let rank = |f: &str| match f {
                        "haiku" => 0,
                        "sonnet" => 1,
                        "opus" => 2,
                        "fable" => 3,
                        _ => 4,
                    };
                    // only cheaper models are suggested: a refusal must not push up the bill
                    let free: Vec<String> = FAMILIES
                        .iter()
                        .filter(|f| rank(f) < rank(fam))
                        .filter_map(|f| {
                            let used = by.get(f).copied().unwrap_or(0);
                            let room = limits.models.get(*f).map(|l| l.saturating_sub(used));
                            let room_total = limits.total.map(|t| t.saturating_sub(total));
                            let free = match (room, room_total) {
                                (Some(a), Some(b)) => Some(a.min(b)),
                                (a, b) => a.or(b),
                            };
                            match free {
                                Some(0) => None,
                                Some(n) => Some(format!("\"{f}\" ({n} free)")),
                                None => Some(format!("\"{f}\"")),
                            }
                        })
                        .collect();
                    msg.push_str(" Wait for one to finish");
                    if !total_full && !free.is_empty() {
                        msg.push_str(&format!(", or spawn with model {}", free.join(", ")));
                    }
                    msg.push_str(". Do not retry at once.");
                    return Some(deny(&msg));
                }
                slots.insert(
                    id.to_string(),
                    Slot {
                        family: fam.to_string(),
                        raw: shorten(&raw),
                        agent_id: None,
                        t: ctx.now,
                    },
                );
                if let Err(e) = save_state(&file, &slots, &stopped) {
                    log(ctx, &format!("cannot write {}: {e}", file.display()));
                }
                None
            })
            .flatten()
        }
        "PostToolUse" | "SubagentStop" | "Stop" | "UserPromptSubmit" => {
            if !is_plain_dir(&dir) || !file.is_file() {
                return None;
            }
            // TaskStop ends a background agent without a SubagentStop (measured, KAK-40).
            let tool = v["tool_name"].as_str();
            if event == "PostToolUse" && tool != Some("Agent") && tool != Some("TaskStop") {
                return None;
            }
            with_lock(&dir, || {
                let (mut slots, mut stopped) = load_state(&file);
                let before = slots.len();
                let mut touched = false;
                match event {
                    "PostToolUse" if tool == Some("TaskStop") => {
                        // Only a background agent that was stopped frees its slot; the id
                        // is the agent id the spawn's Post bound.
                        let resp = &v["tool_response"];
                        if resp["task_type"].as_str() == Some("local_agent") {
                            if let Some(a) = resp["task_id"].as_str() {
                                slots.retain(|_, s| s.agent_id.as_deref() != Some(a));
                                touched = slots.len() != before;
                            }
                        }
                    }
                    "PostToolUse" => {
                        let Some(id) = v["tool_use_id"].as_str() else {
                            return;
                        };
                        let resp = &v["tool_response"];
                        if resp["status"].as_str() == Some("async_launched") {
                            let agent = resp["agentId"].as_str();
                            if agent.is_some_and(|a| stopped.remove(a).is_some()) {
                                // it already stopped before this Post arrived
                                slots.remove(id);
                                touched = true;
                            } else if let (Some(s), Some(a)) = (slots.get_mut(id), agent) {
                                s.agent_id = Some(a.to_string());
                                if let Some(m) = resp["resolvedModel"].as_str() {
                                    s.family = family(m).to_string();
                                    s.raw = shorten(m);
                                }
                                touched = true;
                            }
                        } else {
                            touched = slots.remove(id).is_some();
                        }
                    }
                    "SubagentStop" => {
                        if let Some(a) = v["agent_id"].as_str() {
                            slots.retain(|_, s| s.agent_id.as_deref() != Some(a));
                            touched = slots.len() != before;
                            if !touched {
                                // maybe its Post (the bind) has not arrived yet
                                stopped.insert(a.to_string(), ctx.now);
                                touched = true;
                            }
                        }
                    }
                    _ => {
                        if v.get("agent_id").is_none() {
                            slots.retain(|_, s| s.agent_id.is_some());
                            touched = slots.len() != before;
                        }
                    }
                }
                if touched {
                    if slots.is_empty() && stopped.is_empty() {
                        let _ = fs::remove_file(&file);
                    } else if let Err(e) = save_state(&file, &slots, &stopped) {
                        log(ctx, &format!("cannot write {}: {e}", file.display()));
                    }
                }
            });
            None
        }
        _ => None,
    }
}

/// Drops slots older than the stale limit, and slots dated in the future.
fn expire(slots: &mut BTreeMap<String, Slot>, now: u64, stale_minutes: u64) {
    let max = stale_minutes * 60;
    // A slot from the future (the clock went back) counts as expired.
    slots.retain(|_, s| s.t <= now && now - s.t <= max);
}

/// Delete state files nobody has touched for a day.
fn gc(dir: &Path, now: u64) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let old = e
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|t| now.saturating_sub(t.as_secs()) > 86_400)
            .unwrap_or(false);
        if old && e.path().extension().is_some_and(|x| x == "json") {
            let _ = fs::remove_file(e.path());
        }
    }
}

/// Remove every state file the hook made (uninstall). Returns how many.
pub fn clear_state(home: &Path) -> usize {
    let dir = state_dir(home);
    if !is_plain_dir(&dir) {
        return 0;
    }
    let mut n = 0;
    if let Ok(rd) = fs::read_dir(&dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if let Some(stem) = name.strip_suffix(".json") {
                if valid_session_id(stem) && fs::remove_file(e.path()).is_ok() {
                    n += 1;
                }
            }
        }
    }
    // the lock file the hook uses on Windows (a folder cannot be locked there)
    let _ = fs::remove_file(dir.join(".lock"));
    let _ = fs::remove_dir(&dir);
    n
}

/// Slots in use per session: (session id, count) for `status`-style displays.
pub fn running(home: &Path) -> Vec<(String, usize)> {
    let dir = state_dir(home);
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(&dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if let Some(stem) = name.strip_suffix(".json") {
                if valid_session_id(stem) {
                    out.push((stem.to_string(), load_state(&e.path()).0.len()));
                }
            }
        }
    }
    out.sort();
    out
}
