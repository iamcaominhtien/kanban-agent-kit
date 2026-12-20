//! Antigravity transcript reader for `kit-usage`: parses `transcript.jsonl` files under
//! `~/.gemini/antigravity/brain/<id>/.system_generated/logs/` with optional read-only metadata
//! enrichment from `conversation_summaries.db`.

use crate::session_log::{
    clip, parse_ms, Agent, AgentState, Event, Level, Notified, Progress, SessionLog, DETAIL_CAP,
    SUMMARY_CAP,
};
use crate::transcript::{clean_name, ModelTotals, SessionAgg};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

/// Optional conversation metadata read from Antigravity's `conversation_summaries.db`.
#[derive(Clone, Debug, Default)]
pub struct SummaryMeta {
    /// Human-readable conversation title, if set.
    pub title: Option<String>,
    /// Encoded project folder key (e.g. `-Users-me-repo`), if workspace URIs exist.
    pub project_dir: Option<String>,
    /// Raw workspace path, if workspace URIs exist.
    pub cwd: Option<String>,
    /// Parent conversation id for a subagent session, if any.
    pub parent_session: Option<String>,
    /// Subagent name, if any.
    pub agent_type: Option<String>,
}

/// True when a relative path inside a brain folder is an Antigravity `transcript.jsonl`.
pub fn is_agy_rel(rel: &str) -> bool {
    let parts: Vec<&str> = rel.split('/').collect();
    parts.len() == 4
        && parts[1] == ".system_generated"
        && parts[2] == "logs"
        && parts[3] == "transcript.jsonl"
}

/// True when a file inside an Antigravity brain folder should be skipped to avoid double-counting.
pub fn is_agy_ignored(rel: &str) -> bool {
    rel.ends_with("/.system_generated/logs/transcript_full.jsonl")
        || rel.contains("/.system_generated/logs/chunks/")
}

/// Extract the conversation id from `<conv-id>/.system_generated/logs/transcript.jsonl`.
pub fn agy_session_id(rel: &str) -> Option<&str> {
    if is_agy_rel(rel) {
        rel.split('/').next()
    } else {
        None
    }
}

/// True when `main` points to an Antigravity `transcript.jsonl` inside `.system_generated/logs/`.
pub fn is_agy_transcript_path(main: &Path) -> bool {
    let s = main.to_string_lossy().replace('\\', "/");
    s.ends_with("/.system_generated/logs/transcript.jsonl")
}

/// Encode a workspace path the same way Claude projects encode paths (for consistent project labels).
fn encode_project_dir(cwd: &str) -> String {
    let cleaned = cwd.trim().trim_end_matches('/');
    if cleaned.is_empty() {
        return "antigravity".into();
    }
    cleaned
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | ' ' => '-',
            other => other,
        })
        .collect()
}

/// Resolve an Antigravity git worktree (`.../.gemini/antigravity/worktrees/<repo>/<branch>`) back
/// to its main repository path by reading `<cwd>/.git`'s `gitdir:` pointer, if present.
fn resolve_worktree_repo(cwd: String) -> String {
    if !cwd.contains("/.gemini/antigravity/worktrees/") {
        return cwd;
    }
    let Ok(text) = std::fs::read_to_string(Path::new(&cwd).join(".git")) else {
        return cwd;
    };
    let Some(rest) = text.trim().strip_prefix("gitdir:") else {
        return cwd;
    };
    let gitdir = rest.trim();
    if let Some((repo, _)) = gitdir.split_once("/.git/worktrees/") {
        if !repo.is_empty() {
            return repo.to_string();
        }
    }
    cwd
}

/// Extract the first local path from Antigravity's `workspace_uris` column.
fn parse_workspace_uri(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let first = if trimmed.starts_with('[') {
        serde_json::from_str::<Vec<String>>(trimmed)
            .ok()
            .and_then(|v| v.into_iter().next())
    } else {
        trimmed
            .split([',', '\n'])
            .map(str::trim)
            .find(|s| !s.is_empty())
            .map(String::from)
    }?;
    let path = first
        .strip_prefix("file://")
        .unwrap_or(&first)
        .replace("%20", " ");
    (!path.is_empty()).then(|| resolve_worktree_repo(path))
}

/// Best-effort read-only load of conversation metadata from `conversation_summaries.db`.
pub fn load_summaries(brain_root: &Path) -> BTreeMap<String, SummaryMeta> {
    let mut out = BTreeMap::new();
    let Some(db) = brain_root
        .parent()
        .map(|p| p.join("conversation_summaries.db"))
    else {
        return out;
    };
    if !db.is_file() {
        return out;
    }
    let sql = "SELECT conversation_id, title, workspace_uris, parent_conversation_id, agent_name FROM conversation_summaries";
    let Ok(res) = Command::new("sqlite3")
        .args(["-readonly", "-json"])
        .arg(&db)
        .arg(sql)
        .output()
    else {
        return out;
    };
    if !res.status.success() {
        return out;
    }
    let Ok(rows) = serde_json::from_slice::<Vec<Value>>(&res.stdout) else {
        return out;
    };
    for r in rows {
        let Some(cid) = r
            .get("conversation_id")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let title = r
            .get("title")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(clean_name);
        let cwd = r
            .get("workspace_uris")
            .and_then(Value::as_str)
            .and_then(parse_workspace_uri);
        let project_dir = cwd.as_deref().map(encode_project_dir);
        let parent_session = r
            .get("parent_conversation_id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);
        let agent_type = r
            .get("agent_name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(clean_name);
        out.insert(
            cid.to_string(),
            SummaryMeta {
                title,
                project_dir,
                cwd,
                parent_session,
                agent_type,
            },
        );
    }
    out
}

/// Extract a clean one-line title candidate from a `USER_INPUT` content field.
fn extract_user_title(content: &str) -> Option<String> {
    let body = content
        .split("<USER_REQUEST>")
        .nth(1)
        .and_then(|s| s.split("</USER_REQUEST>").next())
        .unwrap_or(content);
    let line = body.lines().map(str::trim).find(|l| !l.is_empty())?;
    let cleaned = clean_name(line);
    let clipped: String = cleaned.chars().take(80).collect();
    (!clipped.is_empty()).then_some(clipped)
}

/// Extract a skill name when `read_file` reads a `*/SKILL.md` file.
fn skill_name_from_path(path: &str) -> Option<String> {
    let norm = path.replace('\\', "/");
    let stripped = norm.strip_suffix("/SKILL.md")?;
    let folder = stripped.rsplit('/').next()?;
    (!folder.is_empty()).then(|| clean_name(folder))
}

/// Convert an ISO timestamp to the 15-minute UTC bucket key used by `SessionAgg::days`.
fn utc_bucket(ts: &str) -> Option<String> {
    let b = ts.as_bytes();
    if b.len() < 16 || b[10] != b'T' || b[13] != b':' {
        return None;
    }
    let min: u32 = ts.get(14..16)?.parse().ok()?;
    let q = (min / 15) * 15;
    Some(format!("{} {:02}", &ts[..13], q))
}

/// FNV-1a hash helper for step deduplication in `SessionAgg::seen_ids`.
fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325, |h, b| {
        (h ^ b as u64).wrapping_mul(0x100000001b3)
    })
}

/// Feed one Antigravity `transcript.jsonl` JSON record into `SessionAgg`.
pub fn feed_record(agg: &mut SessionAgg, v: &Value) {
    let kind = v.get("type").and_then(Value::as_str).unwrap_or("");
    if let Some(ts) = v.get("created_at").and_then(Value::as_str) {
        if agg.first_ts.is_none() {
            agg.first_ts = Some(ts.to_string());
        }
        agg.last_ts = Some(ts.to_string());
    }
    match kind {
        "USER_INPUT" => {
            agg.user_turns = agg.user_turns.saturating_add(1);
            if agg.ai_title.is_none() {
                if let Some(c) = v.get("content").and_then(Value::as_str) {
                    if let Some(t) = extract_user_title(c) {
                        agg.ai_title = Some(t);
                    }
                }
            }
        }
        "PLANNER_RESPONSE" => {
            agg.had_assistant = true;
            let step = v.get("step_index").and_then(Value::as_u64);
            if let Some(idx) = step {
                let key = fnv(&format!("agy:step:{idx}"));
                if agg.seen_ids.contains(&key) {
                    return;
                }
                agg.seen_ids.insert(key);
            }
            if v.get("thinking")
                .and_then(Value::as_str)
                .is_some_and(|t| !t.trim().is_empty())
            {
                if let Some(ts) = v.get("created_at").and_then(Value::as_str) {
                    if agg.events.len() < crate::transcript::MAX_EVENTS {
                        agg.events.push((ts.to_string(), "thinking".into()));
                    }
                }
            }
            if let Some(tcs) = v.get("tool_calls").and_then(Value::as_array) {
                for tc in tcs {
                    let Some(name) = tc.get("name").and_then(Value::as_str) else {
                        continue;
                    };
                    let args = tc.get("args");
                    agg.tool_calls = agg.tool_calls.saturating_add(1);
                    if name == "call_mcp_tool" {
                        let srv = args
                            .and_then(|a| a.get("ServerName"))
                            .and_then(Value::as_str)
                            .unwrap_or("unknown");
                        let tool = args
                            .and_then(|a| a.get("ToolName"))
                            .and_then(Value::as_str)
                            .unwrap_or("call");
                        let full = format!("mcp__{}__{}", clean_name(srv), clean_name(tool));
                        *agg.tools.entry(full).or_default() += 1;
                    } else {
                        *agg.tools.entry(clean_name(name)).or_default() += 1;
                    }
                    if name == "invoke_subagent" {
                        if let Some(tn) = args
                            .and_then(|a| a.get("TypeName"))
                            .and_then(Value::as_str)
                            .filter(|s| !s.is_empty())
                        {
                            *agg.agent_types_used.entry(clean_name(tn)).or_default() += 1;
                        }
                    }
                    if name == "read_file" {
                        if let Some(p) = args.and_then(|a| a.get("Path")).and_then(Value::as_str) {
                            if let Some(sk) = skill_name_from_path(p) {
                                *agg.skills_used.entry(sk).or_default() += 1;
                            }
                        }
                    }
                }
            }
            let model = clean_name(v.get("model").and_then(Value::as_str).unwrap_or("unknown"));
            let input = v.get("input_tokens").and_then(Value::as_u64).unwrap_or(0);
            let cache_read = v
                .get("cache_read_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let output = v.get("output_tokens").and_then(Value::as_u64).unwrap_or(0);
            if input > 0 || cache_read > 0 || output > 0 {
                let t = ModelTotals {
                    input,
                    output,
                    cache_read,
                    messages: 1,
                    ..Default::default()
                };
                if agg.start_tokens.is_none() && !agg.is_subagent {
                    agg.start_tokens = Some(t.input.saturating_add(t.cache_read));
                }
                agg.models.entry(model.clone()).or_default().add(&t);
                if let Some(bucket) = v
                    .get("created_at")
                    .and_then(Value::as_str)
                    .and_then(utc_bucket)
                {
                    agg.days
                        .entry(bucket)
                        .or_default()
                        .entry(model)
                        .or_default()
                        .add(&t);
                }
            }
        }
        "GENERIC"
            if v.get("status").and_then(Value::as_str).is_some_and(|s| {
                s.eq_ignore_ascii_case("ERROR") || s.eq_ignore_ascii_case("FAILED")
            }) =>
        {
            agg.tool_errors = agg.tool_errors.saturating_add(1);
        }
        _ => {}
    }
}

/// Extract text for `kit-usage::ai::digest` from an Antigravity `transcript.jsonl` byte slice.
pub fn digest_lines(transcript: &[u8], max_chars: usize) -> Option<String> {
    let text = std::str::from_utf8(transcript).ok()?;
    let mut is_agy = false;
    let mut users: Vec<String> = Vec::new();
    let mut assistants: Vec<String> = Vec::new();
    let mut errors = 0usize;
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        match v.get("type").and_then(Value::as_str) {
            Some("USER_INPUT") => {
                is_agy = true;
                if let Some(c) = v.get("content").and_then(Value::as_str) {
                    let body = c
                        .split("<USER_REQUEST>")
                        .nth(1)
                        .and_then(|s| s.split("</USER_REQUEST>").next())
                        .unwrap_or(c)
                        .trim();
                    if !body.is_empty() {
                        users.push(clip(body, 400));
                    }
                }
            }
            Some("PLANNER_RESPONSE") => {
                is_agy = true;
                if let Some(c) = v.get("content").and_then(Value::as_str) {
                    let t = c.trim();
                    if !t.is_empty() {
                        assistants.push(clip(t, 300));
                    }
                }
            }
            Some("GENERIC") => {
                is_agy = true;
                if v.get("status").and_then(Value::as_str).is_some_and(|s| {
                    s.eq_ignore_ascii_case("ERROR") || s.eq_ignore_ascii_case("FAILED")
                }) {
                    errors += 1;
                }
            }
            _ => {}
        }
    }
    if !is_agy {
        return None;
    }
    let mut out = format!("User messages: {}. Tool errors: {errors}.\n", users.len());
    for u in users.iter().take(12) {
        out.push_str(&format!("USER: {u}\n"));
    }
    for a in assistants.iter().rev().take(3).rev() {
        out.push_str(&format!("ASSISTANT: {a}\n"));
    }
    Some(out.chars().take(max_chars).collect())
}

/// Update an `Agent`'s `(min, max)` timestamp span with `ts`.
fn bump_span(span: &mut Option<(i64, i64)>, ts: i64) {
    if ts == 0 {
        return;
    }
    *span = Some(match *span {
        Some((a, b)) => (a.min(ts), b.max(ts)),
        None => (ts, ts),
    });
}

/// Push one event into `events` with bounded detail text.
#[allow(clippy::too_many_arguments)]
fn push_event(
    events: &mut Vec<Event>,
    ts: i64,
    level: Level,
    kind: &str,
    summary: String,
    detail: String,
    tool: Option<String>,
    skill: Option<String>,
    mcp: Option<String>,
    reason: &str,
) {
    let detail_chars = detail.chars().count();
    events.push(Event {
        ts,
        agent: 0,
        level,
        kind: kind.into(),
        summary: clip(&summary, SUMMARY_CAP),
        detail: clip(&detail, DETAIL_CAP),
        detail_chars,
        tool,
        skill,
        mcp,
        tool_use_id: None,
        reason: reason.into(),
    });
}

/// Load a full Antigravity `transcript.jsonl` into `SessionLog` for the Session v2 / Event Log screens.
pub fn load_session_log(main: &Path, progress: &mut dyn FnMut(Progress)) -> SessionLog {
    let conv_id = main
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .and_then(Path::file_name)
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut log = SessionLog {
        id: conv_id,
        project: "antigravity".into(),
        ..SessionLog::default()
    };
    let mut agent = Agent {
        key: "main".into(),
        name: "main".into(),
        id: String::new(),
        seq: 0,
        model: None,
        span: None,
        state: AgentState::Done,
        tokens: BTreeMap::new(),
        tools: BTreeMap::new(),
        skills: BTreeMap::new(),
        mcp: BTreeMap::new(),
        hooks: BTreeMap::new(),
        spawned: BTreeMap::new(),
        notified: Notified::default(),
        last_request_tokens: 0,
        errors: 0,
        day: String::new(),
    };
    let mut events = Vec::new();
    match std::fs::read_to_string(main) {
        Ok(text) => {
            log.has_main = true;
            let mut last_ts = 0i64;
            for raw in text.lines() {
                if raw.trim().is_empty() {
                    continue;
                }
                let Ok(v) = serde_json::from_str::<Value>(raw) else {
                    log.corrupt_lines += 1;
                    continue;
                };
                if let Some(ts_str) = v.get("created_at").and_then(Value::as_str) {
                    if let Some(ms) = parse_ms(ts_str) {
                        last_ts = ms;
                    }
                    if ts_str.len() >= 10 {
                        agent.day = ts_str[..10].to_string();
                    }
                }
                bump_span(&mut agent.span, last_ts);
                match v.get("type").and_then(Value::as_str).unwrap_or("") {
                    "USER_INPUT" => {
                        let content = v.get("content").and_then(Value::as_str).unwrap_or("");
                        let summary =
                            extract_user_title(content).unwrap_or_else(|| "User input".into());
                        push_event(
                            &mut events,
                            last_ts,
                            Level::Info,
                            "user",
                            summary,
                            content.into(),
                            None,
                            None,
                            None,
                            "user prompt",
                        );
                    }
                    "PLANNER_RESPONSE" => {
                        let model =
                            clean_name(v.get("model").and_then(Value::as_str).unwrap_or("unknown"));
                        agent.model = Some(model.clone());
                        let input = v.get("input_tokens").and_then(Value::as_u64).unwrap_or(0);
                        let cache_read = v
                            .get("cache_read_tokens")
                            .and_then(Value::as_u64)
                            .unwrap_or(0);
                        let output = v.get("output_tokens").and_then(Value::as_u64).unwrap_or(0);
                        if input > 0 || cache_read > 0 || output > 0 {
                            let t = ModelTotals {
                                input,
                                output,
                                cache_read,
                                messages: 1,
                                ..Default::default()
                            };
                            agent.last_request_tokens = t.total();
                            agent.tokens.entry(model).or_default().add(&t);
                        }
                        if let Some(th) = v
                            .get("thinking")
                            .and_then(Value::as_str)
                            .filter(|s| !s.trim().is_empty())
                        {
                            push_event(
                                &mut events,
                                last_ts,
                                Level::Info,
                                "thinking",
                                th.lines().next().unwrap_or("thinking").to_string(),
                                th.to_string(),
                                None,
                                None,
                                None,
                                "model thinking",
                            );
                        }
                        if let Some(c) = v
                            .get("content")
                            .and_then(Value::as_str)
                            .filter(|s| !s.trim().is_empty())
                        {
                            push_event(
                                &mut events,
                                last_ts,
                                Level::Info,
                                "assistant",
                                c.lines().next().unwrap_or("assistant").to_string(),
                                c.to_string(),
                                None,
                                None,
                                None,
                                "assistant reply",
                            );
                        }
                        if let Some(tcs) = v.get("tool_calls").and_then(Value::as_array) {
                            for tc in tcs {
                                let Some(name) = tc.get("name").and_then(Value::as_str) else {
                                    continue;
                                };
                                let args = tc.get("args");
                                let mut skill = None;
                                let mut mcp = None;
                                let tool_name = if name == "call_mcp_tool" {
                                    let srv = args
                                        .and_then(|a| a.get("ServerName"))
                                        .and_then(Value::as_str)
                                        .unwrap_or("unknown");
                                    let tn = args
                                        .and_then(|a| a.get("ToolName"))
                                        .and_then(Value::as_str)
                                        .unwrap_or("call");
                                    let srv_clean = clean_name(srv);
                                    mcp = Some(srv_clean.clone());
                                    agent.mcp.entry(srv_clean.clone()).or_default().0 += 1;
                                    format!("mcp__{}__{}", srv_clean, clean_name(tn))
                                } else {
                                    clean_name(name)
                                };
                                agent.tools.entry(tool_name.clone()).or_default().0 += 1;
                                if name == "invoke_subagent" {
                                    if let Some(tn) = args
                                        .and_then(|a| a.get("TypeName"))
                                        .and_then(Value::as_str)
                                        .filter(|s| !s.is_empty())
                                    {
                                        *agent.spawned.entry(clean_name(tn)).or_default() += 1;
                                    }
                                }
                                if name == "read_file" {
                                    if let Some(p) =
                                        args.and_then(|a| a.get("Path")).and_then(Value::as_str)
                                    {
                                        if let Some(sk) = skill_name_from_path(p) {
                                            *agent.skills.entry(sk.clone()).or_default() += 1;
                                            skill = Some(sk);
                                        }
                                    }
                                }
                                let detail = args
                                    .map(|a| serde_json::to_string_pretty(a).unwrap_or_default())
                                    .unwrap_or_default();
                                push_event(
                                    &mut events,
                                    last_ts,
                                    Level::Info,
                                    "tool_use",
                                    format!("call {tool_name}"),
                                    detail,
                                    Some(tool_name),
                                    skill,
                                    mcp,
                                    "tool call",
                                );
                            }
                        }
                    }
                    "GENERIC" => {
                        let status = v.get("status").and_then(Value::as_str).unwrap_or("");
                        let is_err = status.eq_ignore_ascii_case("ERROR")
                            || status.eq_ignore_ascii_case("FAILED");
                        if is_err {
                            agent.errors += 1;
                        }
                        let content = v.get("content").and_then(Value::as_str).unwrap_or("");
                        let summary = content
                            .lines()
                            .find(|l| !l.trim().is_empty())
                            .unwrap_or("tool output")
                            .to_string();
                        push_event(
                            &mut events,
                            last_ts,
                            if is_err { Level::Error } else { Level::Debug },
                            "tool_result",
                            summary,
                            content.into(),
                            None,
                            None,
                            None,
                            if is_err { "tool error" } else { "tool output" },
                        );
                    }
                    _ => {}
                }
            }
        }
        Err(_) => agent.state = AgentState::Missing,
    }
    log.agents.push(agent);
    log.lower = events
        .iter()
        .map(|e| format!("{} {} {}", e.kind, e.summary, e.detail).to_lowercase())
        .collect();
    log.events = events;
    progress(Progress { done: 1, total: 1 });
    log
}
