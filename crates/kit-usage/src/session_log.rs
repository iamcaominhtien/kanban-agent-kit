//! One session read in full for the Session page: the main transcript and every subagent file merged
//! into one event stream with a level per event, the tools, skills, MCP servers, hooks and subagents
//! used, and tokens and cost per agent. Unlike the index it keeps the text of each event (capped).

use crate::report::estimate_usd;
use crate::transcript::ModelTotals;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Characters of an event's full text that are kept; `Event::detail_chars` has the true length.
pub const DETAIL_CAP: usize = 20_000;
/// Characters of a one-line summary.
pub const SUMMARY_CAP: usize = 160;
/// The row text of a thinking block that the transcript has no text for.
pub const THINKING_DROPPED: &str =
    "Thinking đã bị bỏ khỏi transcript (Claude Code không ghi lại phần này).";

/// How serious an event is: error, warning, info, or debug (internal records, hidden by default).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Level {
    /// A failure: blocked or invalid tool input, a failed tool, an API error, a hook that stopped the turn.
    Error,
    /// Something to look at: a non-zero Bash exit, a rejected permission, a hook with stderr, a compaction.
    Warning,
    /// An ordinary event the user sees.
    Info,
    /// An internal record of Claude Code (api-request, data-flow-records, snapshots); hidden by default.
    Debug,
}

impl Level {
    /// The four levels, most serious first.
    pub const ALL: [Level; 4] = [Level::Error, Level::Warning, Level::Info, Level::Debug];

    /// The word the page and the `level:` query key use.
    pub fn name(self) -> &'static str {
        match self {
            Level::Error => "error",
            Level::Warning => "warning",
            Level::Info => "info",
            Level::Debug => "debug",
        }
    }

    /// The level with this name (any case), or None.
    pub fn from_name(s: &str) -> Option<Level> {
        Level::ALL
            .into_iter()
            .find(|l| l.name().eq_ignore_ascii_case(s))
    }
}

/// How an agent ended up: still running, finished, or its file is missing or was cut off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentState {
    /// The agent is still working (its file is still being written).
    Running,
    /// The agent finished.
    Done,
    /// The agent's file is missing: it is listed, with no events.
    Missing,
    /// The last line of the agent's file was cut off.
    CutOff,
}

/// The usage a parent transcript records for a subagent in its task-notification.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notified {
    /// Tokens the notification reports.
    pub tokens: Option<u64>,
    /// Tool calls the notification reports.
    pub tool_uses: Option<u64>,
    /// Duration in ms the notification reports.
    pub duration_ms: Option<u64>,
}

/// One agent of the session: `main` or a subagent.
#[derive(Clone, Debug)]
pub struct Agent {
    /// Unique name inside the session: `main`, or `kk-advisor#07` (spawn order, two digits).
    pub key: String,
    /// The agent type, as the lane shows it (`kk-advisor`), or `main`.
    pub name: String,
    /// The agent id of the subagent file (`agent-<id>.jsonl`); empty for main.
    pub id: String,
    /// 1-based spawn order among subagents; 0 for main.
    pub seq: usize,
    /// The model name of its last answer, if any.
    pub model: Option<String>,
    /// First and last event time in ms since the epoch, if it has events.
    pub span: Option<(i64, i64)>,
    /// How the agent ended up.
    pub state: AgentState,
    /// Token counts per model.
    pub tokens: BTreeMap<String, ModelTotals>,
    /// Tool calls per tool name: (calls, errors).
    pub tools: BTreeMap<String, (u64, u64)>,
    /// Skills it called, per skill name.
    pub skills: BTreeMap<String, u64>,
    /// MCP tool calls per server: (calls, errors).
    pub mcp: BTreeMap<String, (u64, u64)>,
    /// Hook runs per hook name: (runs, problems).
    pub hooks: BTreeMap<String, (u64, u64)>,
    /// Subagents it spawned, per agent type.
    pub spawned: BTreeMap<String, u64>,
    /// What the parent's task-notification says about this subagent.
    pub notified: Notified,
    /// Tokens of its last request (input, output, cache): what a task notice reports as its tokens.
    pub last_request_tokens: u64,
    /// Events of this agent that are errors.
    pub errors: u64,
    /// The day of its last event, `YYYY-MM-DD`, for pricing.
    pub day: String,
}

impl Agent {
    /// All tokens of the agent (input, output, cache reads and writes).
    pub fn total_tokens(&self) -> u64 {
        self.tokens.values().map(ModelTotals::total).sum()
    }

    /// The sum of all model totals.
    pub fn totals(&self) -> ModelTotals {
        let mut t = ModelTotals::default();
        for m in self.tokens.values() {
            t.add(m);
        }
        t
    }

    /// Estimated cost in USD from the price table; None when a model is unpriced or there are no tokens.
    pub fn cost(&self) -> Option<f64> {
        if self.tokens.is_empty() {
            return None;
        }
        let mut sum = 0.0;
        for (m, t) in &self.tokens {
            sum += estimate_usd(m, &self.day, t)?;
        }
        Some(sum)
    }

    /// Tool calls of the agent (every tool, skills and MCP included).
    pub fn tool_calls(&self) -> u64 {
        self.tools.values().map(|t| t.0).sum()
    }

    /// Duration in ms from its first to its last event.
    pub fn duration_ms(&self) -> Option<i64> {
        self.span.map(|(a, b)| b - a)
    }
}

/// One event of the merged stream.
#[derive(Clone, Debug)]
pub struct Event {
    /// Time in ms since the epoch (the previous event's time when the record has none).
    pub ts: i64,
    /// Index into `SessionLog::agents`.
    pub agent: usize,
    /// The level the rules gave.
    pub level: Level,
    /// The kind: assistant, thinking, tool_use, tool_result, hook, user, api-request, ...
    pub kind: String,
    /// One line of text for the row.
    pub summary: String,
    /// The full text (first `DETAIL_CAP` characters).
    pub detail: String,
    /// The true length of the full text in characters.
    pub detail_chars: usize,
    /// The tool the event belongs to, if any.
    pub tool: Option<String>,
    /// The skill the event calls, if any.
    pub skill: Option<String>,
    /// The MCP server the event belongs to, if any.
    pub mcp: Option<String>,
    /// The id that ties a tool call to its result, if any.
    pub tool_use_id: Option<String>,
    /// Why the event has its level (shown when the row is open).
    pub reason: String,
}

/// A whole session read.
#[derive(Clone, Debug, Default)]
pub struct SessionLog {
    /// The session id (file stem of the main transcript).
    pub id: String,
    /// The project folder name or working directory name, if known.
    pub project: String,
    /// Main first, then subagents in spawn order.
    pub agents: Vec<Agent>,
    /// Every event of every agent, sorted by time (stable).
    pub events: Vec<Event>,
    /// Lines that could not be read as JSON, in all files.
    pub corrupt_lines: usize,
    /// Whether the main transcript exists.
    pub has_main: bool,
    /// Per event, its summary, kind and text in lower case (the free-text search reads this).
    pub lower: Vec<String>,
}

/// Progress of a read: files done and files in all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    /// Files read so far.
    pub done: usize,
    /// Files to read in all (main plus subagents).
    pub total: usize,
}

/// First `n` chars of `s`, with `…` when cut.
pub fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let mut o: String = s.chars().take(n.saturating_sub(1)).collect();
        o.push('…');
        o
    }
}

/// The first non-empty line of `s`, clipped to the summary length.
fn first_line(s: &str) -> String {
    let l = s
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    clip(l, SUMMARY_CAP)
}

/// Milliseconds since the epoch of an RFC 3339 time, or None.
pub fn parse_ms(ts: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(ts)
        .ok()
        .map(|d| d.timestamp_millis())
}

/// The `YYYY-MM-DD` of a time in ms.
fn day_of(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

/// A tool result's text: a plain string, or the texts of its blocks joined.
fn result_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a
            .iter()
            .filter_map(|b| b.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// The text a tool call is summarised by.
fn tool_summary(name: &str, input: &Value) -> String {
    let s = |k: &str| input.get(k).and_then(Value::as_str).map(str::to_string);
    let main = match name {
        "Bash" => s("command"),
        "Read" | "Edit" | "Write" | "NotebookEdit" => s("file_path"),
        "Grep" | "Glob" => s("pattern"),
        "WebFetch" => s("url"),
        "WebSearch" => s("query"),
        "Agent" | "Task" => s("description"),
        "Skill" => s("skill"),
        _ => None,
    };
    let body = main
        .or_else(|| {
            input
                .as_object()
                .and_then(|o| o.values().find_map(|v| v.as_str().map(str::to_string)))
        })
        .unwrap_or_default();
    format!("{name} {}", first_line(&body)).trim().to_string()
}

/// The MCP server of a `mcp__server__tool` name.
fn mcp_server(tool: &str) -> Option<String> {
    let rest = tool.strip_prefix("mcp__")?;
    Some(rest.split("__").next().unwrap_or(rest).to_string())
}

/// The agent key for a subagent: type and spawn order.
fn agent_key(name: &str, seq: usize) -> String {
    format!("{name}#{seq:02}")
}

/// A fresh agent.
fn new_agent(key: &str, name: &str, id: &str, seq: usize) -> Agent {
    Agent {
        key: key.into(),
        name: name.into(),
        id: id.into(),
        seq,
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
    }
}

/// Reads the records of one transcript into the event list and the agent's counts.
struct Reader<'a> {
    /// Index of the agent in the session.
    idx: usize,
    /// The agent being filled.
    agent: &'a mut Agent,
    /// Events found so far.
    events: &'a mut Vec<Event>,
    /// Tool name per tool_use id, to name a result's tool.
    tool_names: BTreeMap<String, String>,
    /// Last time seen, for records without one.
    last_ts: i64,
    /// Message ids whose usage is counted already.
    seen_msg: BTreeMap<String, String>,
    /// Notifications of subagents found in this file: task id to usage.
    notices: &'a mut Vec<(String, Notified)>,
    /// Lines that were not JSON.
    corrupt: usize,
}

impl Reader<'_> {
    /// Pushes an event for the current agent.
    #[allow(clippy::too_many_arguments)]
    fn push(
        &mut self,
        ts: i64,
        level: Level,
        kind: &str,
        full: &str,
        summary: Option<String>,
        reason: &str,
    ) -> usize {
        let cap = if level == Level::Debug {
            2_000
        } else {
            DETAIL_CAP
        };
        let chars = full.chars().count();
        let detail: String = if chars > cap {
            full.chars().take(cap).collect()
        } else {
            full.to_string()
        };
        let summary = summary.unwrap_or_else(|| first_line(full));
        self.events.push(Event {
            ts,
            agent: self.idx,
            level,
            kind: kind.into(),
            summary,
            detail,
            detail_chars: chars,
            tool: None,
            skill: None,
            mcp: None,
            tool_use_id: None,
            reason: reason.into(),
        });
        self.events.len() - 1
    }

    /// Reads one JSON record.
    fn record(&mut self, v: &Value) {
        let ts = v
            .get("timestamp")
            .and_then(Value::as_str)
            .and_then(parse_ms)
            .unwrap_or(self.last_ts);
        if ts > 0 {
            self.last_ts = ts;
        }
        let ty = v.get("type").and_then(Value::as_str).unwrap_or("?");
        match ty {
            "user" => self.user(v, ts),
            "assistant" => self.assistant(v, ts),
            "system" => self.system(v, ts),
            "attachment" => self.attachment(v, ts),
            other => {
                let sub = compact_json(v);
                self.push(
                    ts,
                    Level::Debug,
                    other,
                    &sub,
                    Some(debug_summary(other, v)),
                    "bản ghi nội bộ của Claude Code",
                );
            }
        }
    }

    /// A user record: a prompt, a task notification or tool results.
    fn user(&mut self, v: &Value, ts: i64) {
        let content = v.get("message").and_then(|m| m.get("content"));
        match content {
            Some(Value::String(s)) => self.user_text(s, ts),
            Some(Value::Array(blocks)) => {
                for b in blocks {
                    match b.get("type").and_then(Value::as_str) {
                        Some("text") => {
                            let t = b.get("text").and_then(Value::as_str).unwrap_or("");
                            self.user_text(t, ts);
                        }
                        Some("tool_result") => self.tool_result(b, ts),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    /// A user text: a prompt, a system reminder or a task notification.
    fn user_text(&mut self, s: &str, ts: i64) {
        if s.contains("<task-notification>") {
            let id = tag(s, "task-id").unwrap_or_default();
            let n = Notified {
                tokens: tag(s, "subagent_tokens")
                    .or_else(|| tag(s, "total_tokens"))
                    .or_else(|| tag(s, "totalTokens"))
                    .and_then(|t| t.trim().parse().ok()),
                tool_uses: tag(s, "tool_uses")
                    .or_else(|| tag(s, "toolUses"))
                    .and_then(|t| t.trim().parse().ok()),
                duration_ms: tag(s, "duration_ms")
                    .or_else(|| tag(s, "durationMs"))
                    .and_then(|t| t.trim().parse().ok()),
            };
            self.notices.push((id, n));
            let summary = tag(s, "summary").unwrap_or_else(|| first_line(s));
            self.push(
                ts,
                Level::Info,
                "notification",
                s,
                Some(clip(&summary, SUMMARY_CAP)),
                "thông báo của một task",
            );
        } else if s.trim_start().starts_with("<system-reminder>") {
            self.push(
                ts,
                Level::Debug,
                "reminder",
                s,
                None,
                "nhắc nhở Claude Code tự thêm vào prompt",
            );
        } else if !s.trim().is_empty() {
            self.push(ts, Level::Info, "user", s, None, "lời của người dùng");
        }
    }

    /// A tool result: the level rules for errors live here.
    fn tool_result(&mut self, b: &Value, ts: i64) {
        let id = b.get("tool_use_id").and_then(Value::as_str).unwrap_or("");
        let tool = self.tool_names.get(id).cloned();
        let text = result_text(b.get("content").unwrap_or(&Value::Null));
        let is_error = b.get("is_error").and_then(Value::as_bool) == Some(true);
        let tname = tool.clone().unwrap_or_else(|| "tool".into());
        // only a result the tool marked as an error can be one: a file that merely quotes the tag is info
        let (level, kind, reason): (Level, &str, String) =
            if is_error && text.trim_start().starts_with("<tool_use_error>") {
                (
                    Level::Error,
                    "tool_use_error",
                    "tool_use_error: lệnh bị chặn hoặc đầu vào không hợp lệ".into(),
                )
            } else if is_error && is_rejected(&text) {
                (
                    Level::Warning,
                    "permission",
                    "người dùng từ chối cấp quyền".into(),
                )
            } else if is_error && tname == "Bash" {
                match exit_code(&text) {
                    Some(n) if n != 0 => (
                        Level::Warning,
                        "tool_result",
                        format!("Bash thoát với mã {n} (khác 0)"),
                    ),
                    Some(_) => (Level::Info, "tool_result", "Bash thoát với mã 0".into()),
                    None => (
                        Level::Error,
                        "tool_result",
                        "is_error của Bash không có mã thoát".into(),
                    ),
                }
            } else if is_error {
                (
                    Level::Error,
                    "tool_result",
                    "is_error của tool không phải Bash".to_string(),
                )
            } else {
                (Level::Info, "tool_result", "kết quả của một tool".into())
            };
        let summary = match kind {
            "permission" => clip(&format!("Permission rejected: {tname}"), SUMMARY_CAP),
            _ if is_error => clip(
                &format!("{tname}: {}", first_line(&strip_tags(&text))),
                SUMMARY_CAP,
            ),
            _ => clip(&format!("{tname}: {}", first_line(&text)), SUMMARY_CAP),
        };
        let i = self.push(ts, level, kind, &text, Some(summary), &reason);
        let mcp = mcp_server(&tname);
        let e = &mut self.events[i];
        e.tool = tool.clone();
        e.mcp = mcp.clone();
        e.tool_use_id = Some(id.to_string());
        if let Some(t) = tool {
            if level == Level::Error || level == Level::Warning {
                if let Some(c) = self.agent.tools.get_mut(&t) {
                    c.1 += 1;
                }
                if let Some(s) = &mcp {
                    self.agent.mcp.entry(s.clone()).or_default().1 += 1;
                }
            }
        }
        if level == Level::Error {
            self.agent.errors += 1;
        }
    }

    /// An assistant record: text, thinking, tool calls, usage, API errors.
    fn assistant(&mut self, v: &Value, ts: i64) {
        let m = v.get("message");
        let api_error = v.get("isApiErrorMessage").and_then(Value::as_bool) == Some(true);
        if let Some(model) = m.and_then(|m| m.get("model")).and_then(Value::as_str) {
            if model != "<synthetic>" {
                self.agent.model = Some(model.to_string());
            }
        }
        if let Some(u) = m.and_then(|m| m.get("usage")) {
            let id = m
                .and_then(|m| m.get("id"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let model = m
                .and_then(|m| m.get("model"))
                .and_then(Value::as_str)
                .map(crate::transcript::clean_name)
                .unwrap_or_else(|| "unknown".to_string());
            // the size of the last request is what the parent's task notice reports as tokens
            let g = |k: &str| u.get(k).and_then(Value::as_u64).unwrap_or(0);
            if model != "<synthetic>" {
                self.agent.last_request_tokens = g("input_tokens")
                    + g("output_tokens")
                    + g("cache_read_input_tokens")
                    + g("cache_creation_input_tokens");
            }
            // a message is written once per content block: count its usage once
            let first_time = id.is_empty() || self.seen_msg.insert(id, model.clone()).is_none();
            if first_time && model != "<synthetic>" {
                {
                    let t = self.agent.tokens.entry(model).or_default();
                    t.input += g("input_tokens");
                    t.output += g("output_tokens");
                    t.cache_read += g("cache_read_input_tokens");
                    // the total field is the authority: a split above it is cut to it
                    let total_w = g("cache_creation_input_tokens");
                    match u.get("cache_creation") {
                        Some(cc) if cc.get("ephemeral_5m_input_tokens").is_some() => {
                            let one_h = cc
                                .get("ephemeral_1h_input_tokens")
                                .and_then(Value::as_u64)
                                .unwrap_or(0)
                                .min(total_w);
                            let five_m = cc
                                .get("ephemeral_5m_input_tokens")
                                .and_then(Value::as_u64)
                                .unwrap_or(0)
                                .min(total_w - one_h);
                            t.cache_write_1h += one_h;
                            t.cache_write_5m += five_m;
                            t.cache_write_unsplit += total_w - one_h - five_m;
                        }
                        _ => t.cache_write_unsplit += total_w,
                    }
                    t.messages += 1;
                }
            }
        }
        let blocks = m
            .and_then(|m| m.get("content"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for b in &blocks {
            match b.get("type").and_then(Value::as_str) {
                Some("text") => {
                    let t = b.get("text").and_then(Value::as_str).unwrap_or("");
                    if api_error || t.starts_with("API Error") {
                        self.push(
                            ts,
                            Level::Error,
                            "api_error",
                            t,
                            None,
                            "isApiErrorMessage: lệnh gọi API thất bại",
                        );
                        self.agent.errors += 1;
                    } else if !t.trim().is_empty() {
                        self.push(ts, Level::Info, "assistant", t, None, "lời của assistant");
                    }
                }
                Some("thinking") => {
                    let t = b.get("thinking").and_then(Value::as_str).unwrap_or("");
                    if t.trim().is_empty() {
                        self.push(
                            ts,
                            Level::Info,
                            "thinking",
                            THINKING_DROPPED,
                            Some(THINKING_DROPPED.into()),
                            "transcript không có phần thinking",
                        );
                    } else {
                        self.push(
                            ts,
                            Level::Info,
                            "thinking",
                            t,
                            None,
                            "suy nghĩ của assistant",
                        );
                    }
                }
                Some("tool_use") => self.tool_use(b, ts),
                _ => {}
            }
        }
        if api_error && blocks.is_empty() {
            self.push(
                ts,
                Level::Error,
                "api_error",
                "API error",
                None,
                "isApiErrorMessage: lệnh gọi API thất bại",
            );
            self.agent.errors += 1;
        }
    }

    /// A tool call: counts per tool, skill, MCP server and spawned agent type.
    fn tool_use(&mut self, b: &Value, ts: i64) {
        let name = b
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("?")
            .to_string();
        let id = b
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let input = b.get("input").cloned().unwrap_or(Value::Null);
        // a call seen before (the same id written twice) is one call
        if !id.is_empty() && self.tool_names.contains_key(&id) {
            return;
        }
        let name = crate::transcript::clean_name(&name);
        self.tool_names.insert(id.clone(), name.clone());
        // the hand-back of a subagent's report is the harness's, not a tool call of the agent
        if name != "SubagentHandback" {
            self.agent.tools.entry(name.clone()).or_default().0 += 1;
        }
        let mcp = mcp_server(&name);
        if let Some(s) = &mcp {
            self.agent.mcp.entry(s.clone()).or_default().0 += 1;
        }
        let skill = (name == "Skill")
            .then(|| {
                input
                    .get("skill")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .flatten();
        if let Some(s) = &skill {
            *self.agent.skills.entry(s.clone()).or_default() += 1;
        }
        if name == "Agent" || name == "Task" {
            let t = input
                .get("subagent_type")
                .and_then(Value::as_str)
                .unwrap_or("general-purpose");
            *self.agent.spawned.entry(t.to_string()).or_default() += 1;
        }
        let full = serde_json::to_string_pretty(&input).unwrap_or_default();
        let i = self.push(
            ts,
            Level::Info,
            "tool_use",
            &full,
            Some(clip(&tool_summary(&name, &input), SUMMARY_CAP)),
            "một lệnh gọi tool",
        );
        let e = &mut self.events[i];
        e.tool = Some(name);
        e.mcp = mcp;
        e.skill = skill;
        e.tool_use_id = Some(id);
    }

    /// A system record: compaction, hook summaries, notices.
    fn system(&mut self, v: &Value, ts: i64) {
        let sub = v.get("subtype").and_then(Value::as_str).unwrap_or("system");
        match sub {
            "compact_boundary" => {
                let t = v
                    .get("content")
                    .and_then(Value::as_str)
                    .unwrap_or("Conversation compacted");
                self.push(
                    ts,
                    Level::Warning,
                    "compact",
                    t,
                    None,
                    "compact_boundary: cuộc trò chuyện đã được nén",
                );
            }
            "stop_hook_summary" => self.hook_summary(v, ts),
            "subagent_file_changes" => {
                self.push(
                    ts,
                    Level::Debug,
                    sub,
                    &compact_json(v),
                    Some(sub.into()),
                    "bản ghi nội bộ của Claude Code",
                );
            }
            _ => {
                let t = v.get("content").and_then(Value::as_str).unwrap_or(sub);
                self.push(ts, Level::Info, "system", t, None, "thông báo hệ thống");
            }
        }
    }

    /// A hook summary: error when it stopped the turn, warning when a hook wrote to stderr or failed.
    fn hook_summary(&mut self, v: &Value, ts: i64) {
        let event = v
            .get("hookEvent")
            .and_then(Value::as_str)
            .unwrap_or("Stop")
            .to_string();
        let infos = v
            .get("hookInfos")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let errors: Vec<String> = v
            .get("hookErrors")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|e| e.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        let prevented = v.get("preventedContinuation").and_then(Value::as_bool) == Some(true);
        let ms: u64 = infos
            .iter()
            .filter_map(|i| i.get("durationMs").and_then(Value::as_u64))
            .sum();
        let first = infos
            .first()
            .and_then(|i| i.get("command").and_then(Value::as_str))
            .map(|c| clip(c.rsplit('/').next().unwrap_or(c), 40))
            .unwrap_or_default();
        let (level, tail, reason) = if prevented {
            (
                Level::Error,
                "dừng lượt".to_string(),
                "preventedContinuation: hook đã dừng lượt",
            )
        } else if !errors.is_empty() {
            (
                Level::Warning,
                format!("{} lỗi, không dừng lượt", errors.len()),
                "hook ghi ra stderr hoặc thoát khác 0 và không dừng lượt",
            )
        } else {
            (
                Level::Info,
                "không chặn".to_string(),
                "hook chạy bình thường",
            )
        };
        let summary = format!(
            "{event} · {first} · {} hook · {:.1} s ({tail})",
            infos.len(),
            ms as f64 / 1000.0
        );
        let mut full = summary.clone();
        for e in &errors {
            full.push('\n');
            full.push_str(e);
        }
        if let Some(r) = v.get("stopReason").and_then(Value::as_str) {
            full.push('\n');
            full.push_str(r);
        }
        self.push(
            ts,
            level,
            "hook",
            &full,
            Some(clip(&summary, SUMMARY_CAP)),
            reason,
        );
        let h = self.agent.hooks.entry(event).or_default();
        h.0 += infos.len().max(1) as u64;
        if level != Level::Info {
            h.1 += 1;
        }
        if level == Level::Error {
            self.agent.errors += 1;
        }
    }

    /// An attachment: hook results are events, the rest are debug records.
    fn attachment(&mut self, v: &Value, ts: i64) {
        let a = v.get("attachment").cloned().unwrap_or(Value::Null);
        let ty = a
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("attachment");
        if let Some(rest) = ty.strip_prefix("hook_") {
            let name = a
                .get("hookEvent")
                .or_else(|| a.get("hookName"))
                .and_then(Value::as_str)
                .unwrap_or("hook")
                .to_string();
            let exit = a.get("exitCode").and_then(Value::as_i64);
            let stderr = a.get("stderr").and_then(Value::as_str).unwrap_or("");
            let blocking = rest.contains("blocking") && !rest.contains("non_blocking");
            let (level, reason) = if blocking {
                (Level::Error, "hook đã chặn lệnh gọi")
            } else if rest.contains("error") || !stderr.is_empty() || exit.is_some_and(|c| c != 0) {
                (
                    Level::Warning,
                    "hook ghi ra stderr hoặc thoát khác 0 và không dừng lượt",
                )
            } else {
                (Level::Info, "hook chạy bình thường")
            };
            let cmd = a.get("command").and_then(Value::as_str).unwrap_or("");
            let ms = a.get("durationMs").and_then(Value::as_u64).unwrap_or(0);
            let summary = format!(
                "{name} · {} · exit {} · {:.1} s",
                cmd.rsplit('/').next().unwrap_or(cmd),
                exit.map(|c| c.to_string()).unwrap_or_else(|| "?".into()),
                ms as f64 / 1000.0
            );
            let mut full = summary.clone();
            if !stderr.is_empty() {
                full.push('\n');
                full.push_str(stderr);
            }
            self.push(
                ts,
                level,
                "hook",
                &full,
                Some(clip(&summary, SUMMARY_CAP)),
                reason,
            );
            let h = self.agent.hooks.entry(name).or_default();
            h.0 += 1;
            if level != Level::Info {
                h.1 += 1;
            }
            if level == Level::Error {
                self.agent.errors += 1;
            }
        } else {
            self.push(
                ts,
                Level::Debug,
                "attachment",
                &compact_json(v),
                Some(format!("attachment {ty}")),
                "bản ghi nội bộ của Claude Code",
            );
        }
    }
}

/// The text between `<name>` and `</name>`, if both are there.
fn tag(s: &str, name: &str) -> Option<String> {
    let a = s.find(&format!("<{name}>"))? + name.len() + 2;
    let b = s[a..].find(&format!("</{name}>"))?;
    Some(s[a..a + b].to_string())
}

/// `s` without `<tool_use_error>` tags.
fn strip_tags(s: &str) -> String {
    s.replace("<tool_use_error>", "")
        .replace("</tool_use_error>", "")
}

/// The N of a leading `Exit code N`, if the text starts so.
fn exit_code(text: &str) -> Option<i64> {
    let r = text.trim_start().strip_prefix("Exit code ")?;
    let n: String = r
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '-')
        .collect();
    n.parse().ok()
}

/// Whether a result says the user rejected the tool call.
fn is_rejected(text: &str) -> bool {
    let t = text.trim_start();
    t.starts_with("The user doesn't want to proceed")
        || t.starts_with("Permission to use")
        || t.starts_with("Permission rejected")
}

/// A record as one compact JSON string (cut: internal records can be big).
fn compact_json(v: &Value) -> String {
    let s = v.to_string();
    if s.chars().count() > 4_000 {
        s.chars().take(4_000).collect()
    } else {
        s
    }
}

/// The one-line text of an internal record.
fn debug_summary(kind: &str, v: &Value) -> String {
    if kind == "api-request" {
        let g = |k: &str| {
            v.get(k)
                .map(|x| x.to_string().trim_matches('"').to_string())
        };
        let mut s = String::from("POST /v1/messages");
        if let Some(m) = g("model") {
            s.push_str(&format!(" · {m}"));
        }
        return clip(&s, SUMMARY_CAP);
    }
    clip(&format!("{kind} {}", compact_json(v)), SUMMARY_CAP)
}

/// The meta file of a subagent: type, description, model, tool id, finished.
#[derive(Default)]
struct Meta {
    /// The agent type (`kk-advisor`).
    agent_type: Option<String>,
    /// The tool_use id that spawned it.
    tool_use_id: Option<String>,
    /// Whether the agent finished, if the file says.
    finished: Option<bool>,
}

/// Reads `agent-<id>.meta.json`; an unreadable file is an empty meta.
fn read_meta(path: &Path) -> Meta {
    let Ok(s) = std::fs::read_to_string(path) else {
        return Meta::default();
    };
    let Ok(v) = serde_json::from_str::<Value>(&s) else {
        return Meta::default();
    };
    Meta {
        agent_type: v
            .get("agentType")
            .and_then(Value::as_str)
            .map(str::to_string),
        tool_use_id: v
            .get("toolUseId")
            .and_then(Value::as_str)
            .map(str::to_string),
        finished: v.get("finished").and_then(Value::as_bool),
    }
}

/// Reads one transcript file into the agent and the event list. Returns (corrupt lines, cut off).
fn read_file(
    path: &Path,
    idx: usize,
    agent: &mut Agent,
    events: &mut Vec<Event>,
    notices: &mut Vec<(String, Notified)>,
) -> std::io::Result<(usize, bool)> {
    let bytes = std::fs::read(path)?;
    let text = String::from_utf8_lossy(&bytes);
    let ends_with_newline = text.ends_with('\n');
    let first = events.len();
    let mut r = Reader {
        idx,
        agent,
        events,
        tool_names: BTreeMap::new(),
        last_ts: 0,
        seen_msg: BTreeMap::new(),
        notices,
        corrupt: 0,
    };
    let lines: Vec<&str> = text.lines().collect();
    let mut cut = false;
    // a resumed or compacted session replays records it already wrote, with the same uuid
    let mut seen_uuid: std::collections::HashSet<String> = std::collections::HashSet::new();
    for (n, line) in lines.iter().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        match serde_json::from_str::<Value>(line) {
            Ok(v) => {
                if let Some(u) = v.get("uuid").and_then(Value::as_str) {
                    if !seen_uuid.insert(u.to_string()) {
                        continue;
                    }
                }
                r.record(&v)
            }
            Err(_) => {
                let last = n + 1 == lines.len();
                if last && !ends_with_newline {
                    // a line being written right now: wait for its end, it is not a corrupt line
                    cut = true;
                    continue;
                }
                r.corrupt += 1;
                let ts = r.last_ts;
                r.push(
                    ts,
                    Level::Debug,
                    "corrupt",
                    &clip(line, 500),
                    Some(format!("line {} is not JSON{}", n + 1, "")),
                    "dòng không đọc được; việc đọc vẫn tiếp tục",
                );
            }
        }
    }
    let corrupt = r.corrupt;
    // records written before the first timestamp take that first time, not 1970
    if let Some(t0) = r.events[first..].iter().map(|e| e.ts).find(|t| *t > 0) {
        for e in r.events[first..].iter_mut().take_while(|e| e.ts == 0) {
            e.ts = t0;
        }
    }
    // the agent's span
    let evs = &r.events[first..];
    let ts: Vec<i64> = evs.iter().map(|e| e.ts).filter(|t| *t > 0).collect();
    if let (Some(a), Some(b)) = (ts.iter().min(), ts.iter().max()) {
        r.agent.span = Some((*a, *b));
        r.agent.day = day_of(*b);
    }
    Ok((corrupt, cut))
}

/// The subagent files of a session: `<session>/subagents/agent-<id>.jsonl`, sorted by name.
fn subagent_files(main: &Path) -> Vec<(String, PathBuf, PathBuf)> {
    let dir = main.with_extension("").join("subagents");
    let mut v = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if let Some(id) = n.strip_prefix("agent-") {
                let id = id
                    .strip_suffix(".jsonl")
                    .or_else(|| id.strip_suffix(".meta.json"));
                if let Some(id) = id {
                    if !ids.contains(&id.to_string()) {
                        ids.push(id.to_string());
                    }
                }
            }
        }
    }
    ids.sort();
    for id in ids {
        v.push((
            id.clone(),
            dir.join(format!("agent-{id}.jsonl")),
            dir.join(format!("agent-{id}.meta.json")),
        ));
    }
    v
}

/// How many files `load` will read for this main transcript (main plus subagent files).
pub fn count_files(main: &Path) -> usize {
    1 + subagent_files(main).len()
}

/// Reads a session in full, calling `progress` after each file.
pub fn load(main: &Path, progress: &mut dyn FnMut(Progress)) -> SessionLog {
    if crate::antigravity::is_agy_transcript_path(main) {
        return crate::antigravity::load_session_log(main, progress);
    }
    let subs = subagent_files(main);
    let total = 1 + subs.len();
    let mut log = SessionLog {
        id: main
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default(),
        project: main
            .parent()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default(),
        ..SessionLog::default()
    };
    let mut notices: Vec<(String, Notified)> = Vec::new();
    let mut events: Vec<Event> = Vec::new();
    let mut main_agent = new_agent("main", "main", "", 0);
    match read_file(main, 0, &mut main_agent, &mut events, &mut notices) {
        Ok((c, cut)) => {
            log.has_main = true;
            log.corrupt_lines += c;
            if cut {
                main_agent.state = AgentState::CutOff;
            }
        }
        Err(_) => main_agent.state = AgentState::Missing,
    }
    log.agents.push(main_agent);
    progress(Progress { done: 1, total });
    // spawn order: by the time of the first event, then by id
    struct Sub {
        /// The agent id.
        id: String,
        /// The agent after reading.
        agent: Agent,
        /// The events of its file.
        events: Vec<Event>,
    }
    let mut read: Vec<Sub> = Vec::new();
    for (i, (id, jsonl, meta)) in subs.iter().enumerate() {
        let m = read_meta(meta);
        let name = m
            .agent_type
            .clone()
            .unwrap_or_else(|| format!("agent-{}", clip(id, 8)));
        let mut a = new_agent("", &name, id, 0);
        let mut evs = Vec::new();
        match read_file(jsonl, 0, &mut a, &mut evs, &mut notices) {
            Ok((c, cut)) => {
                log.corrupt_lines += c;
                // the meta says so, or (no `finished` field) the file was written a moment ago and
                // the parent has sent no completion notice for it
                let live = m.finished == Some(false)
                    || (m.finished.is_none()
                        && log.has_main
                        && recently_written(jsonl)
                        && a.span.is_some_and(|(_, last)| now_ms() - last < 120_000)
                        && !notices.iter().any(|(t, _)| t == id));
                a.state = if live {
                    AgentState::Running
                } else if cut {
                    AgentState::CutOff
                } else {
                    AgentState::Done
                };
            }
            Err(_) => a.state = AgentState::Missing,
        }
        let _ = m.tool_use_id;
        read.push(Sub {
            id: id.clone(),
            agent: a,
            events: evs,
        });
        progress(Progress { done: 2 + i, total });
    }
    // an agent named in a notification whose file is missing is listed too
    for (tid, note) in &notices {
        // a background command also sends a task notification: it is not an agent
        let agent_like = is_agent_id(tid) || note.tokens.is_some() || note.tool_uses.is_some();
        if agent_like
            && !tid.is_empty()
            && !read.iter().any(|s| &s.id == tid)
            && !subs.iter().any(|(i, _, _)| i == tid)
        {
            let mut a = new_agent("", &format!("agent-{}", clip(tid, 8)), tid, 0);
            a.state = AgentState::Missing;
            read.push(Sub {
                id: tid.clone(),
                agent: a,
                events: Vec::new(),
            });
        }
    }
    read.sort_by(|a, b| {
        let ta = a.agent.span.map(|s| s.0).unwrap_or(i64::MAX);
        let tb = b.agent.span.map(|s| s.0).unwrap_or(i64::MAX);
        ta.cmp(&tb).then(a.id.cmp(&b.id))
    });
    for (n, mut s) in read.into_iter().enumerate() {
        let idx = log.agents.len();
        s.agent.seq = n + 1;
        s.agent.key = agent_key(&s.agent.name, n + 1);
        if let Some((_, nt)) = notices.iter().find(|(t, _)| *t == s.id) {
            s.agent.notified = nt.clone();
        }
        for e in s.events.iter_mut() {
            e.agent = idx;
        }
        events.extend(s.events);
        log.agents.push(s.agent);
    }
    events.sort_by_key(|e| e.ts);
    log.lower = events
        .iter()
        .map(|e| format!("{}\n{}\n{}", e.summary, e.kind, e.detail).to_lowercase())
        .collect();
    log.events = events;
    log
}

/// The time now in ms since the epoch.
fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// Whether the file was written within the last two minutes.
fn recently_written(path: &Path) -> bool {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|d| d < std::time::Duration::from_secs(120))
}

/// Whether a task id has the shape of a subagent's (`a` and 16 hex digits), not a background command's.
fn is_agent_id(id: &str) -> bool {
    id.len() == 17 && id.starts_with('a') && id[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// Counts of the page's "Tools used" card, for the whole session or one agent.
#[derive(Clone, Debug, Default)]
pub struct Used {
    /// Tool name: (calls, errors), most called first.
    pub tools: Vec<(String, u64, u64)>,
    /// Skill name: calls.
    pub skills: Vec<(String, u64)>,
    /// Hook name: (runs, problems).
    pub hooks: Vec<(String, u64, u64)>,
    /// MCP tool name (`mcp__server__tool`): (calls, errors).
    pub mcp: Vec<(String, u64, u64)>,
    /// Subagent type: spawned.
    pub subagents: Vec<(String, u64)>,
}

/// Sorts a (name, a, b) list: most first, then by name.
fn sorted3(m: &BTreeMap<String, (u64, u64)>) -> Vec<(String, u64, u64)> {
    let mut v: Vec<_> = m.iter().map(|(k, (a, b))| (k.clone(), *a, *b)).collect();
    v.sort_by(|x, y| y.1.cmp(&x.1).then(y.0.cmp(&x.0)));
    v
}

/// Sorts a (name, n) list: most first, then by name.
fn sorted2(m: &BTreeMap<String, u64>) -> Vec<(String, u64)> {
    let mut v: Vec<_> = m.iter().map(|(k, a)| (k.clone(), *a)).collect();
    v.sort_by(|x, y| y.1.cmp(&x.1).then(y.0.cmp(&x.0)));
    v
}

impl SessionLog {
    /// What was used by every agent (`only` = None) or by one; MCP, Skill and Agent get their own lists.
    pub fn used(&self, only: Option<usize>) -> Used {
        let mut tools: BTreeMap<String, (u64, u64)> = BTreeMap::new();
        let mut skills: BTreeMap<String, u64> = BTreeMap::new();
        let mut hooks: BTreeMap<String, (u64, u64)> = BTreeMap::new();
        let mut mcp: BTreeMap<String, (u64, u64)> = BTreeMap::new();
        let mut sub: BTreeMap<String, u64> = BTreeMap::new();
        for (i, a) in self.agents.iter().enumerate() {
            if only.is_some_and(|o| o != i) {
                continue;
            }
            for (k, (c, e)) in &a.tools {
                if k.starts_with("mcp__") || k == "Skill" || k == "Agent" || k == "Task" {
                    continue;
                }
                let t = tools.entry(k.clone()).or_default();
                t.0 += c;
                t.1 += e;
            }
            for (k, c) in &a.skills {
                *skills.entry(k.clone()).or_default() += c;
            }
            for (k, (c, e)) in &a.hooks {
                let t = hooks.entry(k.clone()).or_default();
                t.0 += c;
                t.1 += e;
            }
            for (k, (c, e)) in a.tools.iter().filter(|(k, _)| k.starts_with("mcp__")) {
                let t = mcp.entry(k.clone()).or_default();
                t.0 += c;
                t.1 += e;
            }
            for (k, c) in &a.spawned {
                *sub.entry(k.clone()).or_default() += c;
            }
        }
        Used {
            tools: sorted3(&tools),
            skills: sorted2(&skills),
            hooks: sorted3(&hooks),
            mcp: sorted3(&mcp),
            subagents: sorted2(&sub),
        }
    }

    /// Events per level over every agent, counting every event.
    pub fn level_counts(&self) -> [usize; 4] {
        let mut c = [0usize; 4];
        for e in &self.events {
            c[e.level as usize] += 1;
        }
        c
    }

    /// First and last event time of the whole session in ms.
    pub fn span(&self) -> Option<(i64, i64)> {
        let evs = self.events.iter().map(|e| e.ts).filter(|t| *t > 0);
        let spans = self
            .agents
            .iter()
            .filter_map(|a| a.span)
            .flat_map(|(a, b)| [a, b]);
        let all: Vec<i64> = evs.chain(spans).collect();
        Some((*all.iter().min()?, *all.iter().max()?))
    }

    /// Tokens of all agents.
    pub fn total_tokens(&self) -> u64 {
        self.agents.iter().map(Agent::total_tokens).sum()
    }

    /// Estimated cost of all agents; None when any agent with tokens cannot be priced.
    pub fn total_cost(&self) -> Option<f64> {
        let mut s = 0.0;
        let mut any = false;
        for a in &self.agents {
            if a.tokens.is_empty() {
                continue;
            }
            s += a.cost()?;
            any = true;
        }
        any.then_some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// Writes `lines` to `path`, creating folders.
    fn put(path: &Path, lines: &[&str]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut f = std::fs::File::create(path).unwrap();
        for l in lines {
            writeln!(f, "{l}").unwrap();
        }
    }

    /// A tool_use record of the assistant.
    fn tool_use(id: &str, name: &str, input: &str, ts: &str) -> String {
        format!(
            r#"{{"type":"assistant","timestamp":"{ts}","message":{{"id":"m{id}","model":"claude-opus-5-5","content":[{{"type":"tool_use","id":"{id}","name":"{name}","input":{input}}}],"usage":{{"input_tokens":10,"output_tokens":5,"cache_read_input_tokens":100,"cache_creation_input_tokens":20}}}}}}"#
        )
    }

    /// A tool_result record of the user.
    fn result(id: &str, content: &str, err: bool, ts: &str) -> String {
        format!(
            r#"{{"type":"user","timestamp":"{ts}","message":{{"content":[{{"type":"tool_result","tool_use_id":"{id}","is_error":{err},"content":{}}}]}}}}"#,
            serde_json::to_string(content).unwrap()
        )
    }

    /// Level of the one result event after a call of `tool` with `content`.
    fn level_of(tool: &str, content: &str, err: bool) -> (Level, String) {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("s.jsonl");
        let a = tool_use("t1", tool, "{}", "2026-12-16T10:00:00Z");
        let b = result("t1", content, err, "2026-12-16T10:00:01Z");
        put(&p, &[&a, &b]);
        let log = load(&p, &mut |_| {});
        let e = log.events.iter().find(|e| e.kind != "tool_use").unwrap();
        (e.level, e.kind.clone())
    }

    #[test]
    fn tool_use_error_is_an_error() {
        let (l, k) = level_of(
            "Edit",
            "<tool_use_error>File has not been read yet.</tool_use_error>",
            true,
        );
        assert_eq!((l, k.as_str()), (Level::Error, "tool_use_error"));
    }

    #[test]
    fn is_error_of_a_tool_that_is_not_bash_is_an_error() {
        assert_eq!(level_of("WebFetch", "404 Not Found", true).0, Level::Error);
    }

    #[test]
    fn bash_exit_not_zero_is_a_warning() {
        assert_eq!(
            level_of("Bash", "Exit code 1\ncargo test failed", true).0,
            Level::Warning
        );
    }

    #[test]
    fn a_rejected_permission_is_a_warning() {
        let (l, k) = level_of(
            "Bash",
            "The user doesn't want to proceed with this tool use.",
            true,
        );
        assert_eq!((l, k.as_str()), (Level::Warning, "permission"));
    }

    #[test]
    fn a_normal_result_is_info() {
        assert_eq!(level_of("Read", "fn main() {}", false).0, Level::Info);
    }

    /// Level and kind of the first event of a one-record transcript.
    fn one(line: &str) -> (Level, String) {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("s.jsonl");
        put(&p, &[line]);
        let log = load(&p, &mut |_| {});
        let e = &log.events[0];
        (e.level, e.kind.clone())
    }

    #[test]
    fn an_api_error_is_an_error() {
        let l = r#"{"type":"assistant","timestamp":"2026-12-16T10:00:00Z","isApiErrorMessage":true,"message":{"model":"<synthetic>","content":[{"type":"text","text":"API Error: 529 overloaded"}]}}"#;
        assert_eq!(one(l), (Level::Error, "api_error".into()));
    }

    #[test]
    fn a_hook_that_stopped_the_turn_is_an_error() {
        let l = r#"{"type":"system","subtype":"stop_hook_summary","timestamp":"2026-12-16T10:00:00Z","hookCount":1,"hookInfos":[{"command":"rust_lint.py","durationMs":900}],"hookErrors":["clippy"],"preventedContinuation":true}"#;
        assert_eq!(one(l), (Level::Error, "hook".into()));
    }

    #[test]
    fn a_hook_with_stderr_that_did_not_stop_the_turn_is_a_warning() {
        let l = r#"{"type":"system","subtype":"stop_hook_summary","timestamp":"2026-12-16T10:00:00Z","hookCount":1,"hookInfos":[{"command":"lint.py","durationMs":900}],"hookErrors":["warn"],"preventedContinuation":false}"#;
        assert_eq!(one(l), (Level::Warning, "hook".into()));
    }

    #[test]
    fn a_compact_boundary_is_a_warning() {
        let l = r#"{"type":"system","subtype":"compact_boundary","timestamp":"2026-12-16T10:00:00Z","content":"Conversation compacted"}"#;
        assert_eq!(one(l), (Level::Warning, "compact".into()));
    }

    #[test]
    fn a_normal_assistant_text_is_info() {
        let l = r#"{"type":"assistant","timestamp":"2026-12-16T10:00:00Z","message":{"id":"m1","model":"claude-opus-5-5","content":[{"type":"text","text":"Hello"}]}}"#;
        assert_eq!(one(l), (Level::Info, "assistant".into()));
    }

    #[test]
    fn internal_records_are_debug() {
        for ty in [
            "api-request",
            "api-request-blob",
            "data-flow-records",
            "queue-operation",
        ] {
            let l = format!(r#"{{"type":"{ty}","timestamp":"2026-12-16T10:00:00Z"}}"#);
            assert_eq!(one(&l), (Level::Debug, ty.into()), "{ty}");
        }
    }

    #[test]
    fn thinking_without_text_says_so_and_with_text_shows_it() {
        let none = r#"{"type":"assistant","timestamp":"2026-12-16T10:00:00Z","message":{"id":"m1","model":"claude-opus-5-5","content":[{"type":"thinking","thinking":"","signature":"abc"}]}}"#;
        let some = r#"{"type":"assistant","timestamp":"2026-12-16T10:00:00Z","message":{"id":"m2","model":"claude-opus-5-5","content":[{"type":"thinking","thinking":"Let me think about the range."}]}}"#;
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("s.jsonl");
        put(&p, &[none, some]);
        let log = load(&p, &mut |_| {});
        assert_eq!(log.events[0].summary, THINKING_DROPPED);
        assert_eq!(log.events[1].summary, "Let me think about the range.");
        assert!(log
            .events
            .iter()
            .all(|e| e.level == Level::Info && e.kind == "thinking"));
    }

    #[test]
    fn a_corrupt_line_is_a_debug_row_and_reading_goes_on() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("s.jsonl");
        let a = tool_use("t1", "Read", "{}", "2026-12-16T10:00:00Z");
        let b = tool_use("t2", "Read", "{}", "2026-12-16T10:00:01Z");
        put(&p, &[&a, "{not json", &b]);
        let log = load(&p, &mut |_| {});
        assert_eq!(log.corrupt_lines, 1);
        assert_eq!(
            log.events
                .iter()
                .filter(|e| e.kind == "corrupt" && e.level == Level::Debug)
                .count(),
            1
        );
        assert_eq!(
            log.events.iter().filter(|e| e.kind == "tool_use").count(),
            2
        );
    }

    /// A session with a main transcript and subagent files.
    fn session_with_subs(d: &Path) -> PathBuf {
        let main = d.join("sess1.jsonl");
        let spawn = tool_use(
            "toolu_A",
            "Agent",
            r#"{"subagent_type":"kk-advisor","description":"review"}"#,
            "2026-12-16T10:00:00Z",
        );
        let note = r#"{"type":"user","timestamp":"2026-12-16T10:09:00Z","message":{"content":"<task-notification>\n<task-id>aa11</task-id>\n<status>completed</status>\n<summary>Agent finished</summary>\n<usage><subagent_tokens>1234</subagent_tokens><tool_uses>2</tool_uses><duration_ms>480000</duration_ms></usage>\n</task-notification>"}}"#;
        put(&main, &[&spawn, note]);
        let sub = d.join("sess1/subagents");
        let r1 = tool_use("u1", "Read", "{}", "2026-12-16T10:01:00Z");
        let r2 = tool_use("u2", "Read", "{}", "2026-12-16T10:08:00Z");
        put(&sub.join("agent-aa11.jsonl"), &[&r1, &r2]);
        std::fs::write(
            sub.join("agent-aa11.meta.json"),
            r#"{"agentType":"kk-advisor","toolUseId":"toolu_A","finished":true}"#,
        )
        .unwrap();
        main
    }

    #[test]
    fn main_and_subagent_events_are_merged_by_time() {
        let d = tempfile::tempdir().unwrap();
        let main = session_with_subs(d.path());
        let log = load(&main, &mut |_| {});
        assert_eq!(log.agents.len(), 2);
        assert_eq!(log.agents[1].key, "kk-advisor#01");
        let ts: Vec<i64> = log.events.iter().map(|e| e.ts).collect();
        assert!(ts.windows(2).all(|w| w[0] <= w[1]));
        assert!(log.events.iter().any(|e| e.agent == 1));
        assert!(log.events.iter().any(|e| e.agent == 0));
    }

    #[test]
    fn a_subagent_notification_is_read_as_usage() {
        let d = tempfile::tempdir().unwrap();
        let main = session_with_subs(d.path());
        let log = load(&main, &mut |_| {});
        let n = &log.agents[1].notified;
        assert_eq!(
            (n.tokens, n.tool_uses, n.duration_ms),
            (Some(1234), Some(2), Some(480_000))
        );
    }

    #[test]
    fn a_subagent_file_that_is_missing_is_listed_not_skipped() {
        let d = tempfile::tempdir().unwrap();
        let main = d.path().join("s.jsonl");
        let note = r#"{"type":"user","timestamp":"2026-12-16T10:09:00Z","message":{"content":"<task-notification>\n<task-id>a0123456789abcdef</task-id>\n<summary>x</summary>\n</task-notification>"}}"#;
        put(&main, &[note]);
        let log = load(&main, &mut |_| {});
        assert_eq!(log.agents.len(), 2);
        assert_eq!(log.agents[1].state, AgentState::Missing);
    }

    #[test]
    fn a_record_replayed_with_the_same_uuid_is_listed_once() {
        let d = tempfile::tempdir().unwrap();
        let main = d.path().join("s.jsonl");
        let a = r#"{"type":"user","uuid":"u1","timestamp":"2026-12-16T10:09:00Z","message":{"content":"làm đi"}}"#;
        let b = r#"{"type":"user","uuid":"u2","timestamp":"2026-12-16T10:09:05Z","message":{"content":"và cái này"}}"#;
        put(&main, &[a, b, a]);
        let log = load(&main, &mut |_| {});
        let users: Vec<&str> = log
            .events
            .iter()
            .filter(|e| e.kind == "user")
            .map(|e| e.summary.as_str())
            .collect();
        assert_eq!(users, ["làm đi", "và cái này"]);
    }

    #[test]
    fn a_zero_byte_transcript_and_an_empty_subagents_folder_give_an_empty_main() {
        let d = tempfile::tempdir().unwrap();
        let main = d.path().join("s.jsonl");
        std::fs::write(&main, "").unwrap();
        std::fs::create_dir_all(d.path().join("s/subagents")).unwrap();
        let log = load(&main, &mut |_| {});
        assert_eq!(log.agents.len(), 1);
        assert!(log.events.is_empty());
        assert_eq!(log.agents[0].state, AgentState::Done);
        assert_eq!(log.total_cost(), None, "no usage is not a cost of 0");
    }

    #[cfg(unix)]
    #[test]
    fn an_unreadable_subagent_file_and_an_unreadable_transcript_are_listed_not_fatal() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let main = session_with_subs(d.path());
        let f = d.path().join("sess1/subagents/agent-aa11.jsonl");
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o000)).unwrap();
        // a process that may read it anyway (root) cannot show the case
        if std::fs::read(&f).is_ok() {
            return;
        }
        let log = load(&main, &mut |_| {});
        assert_eq!(log.agents[1].state, AgentState::Missing);
        assert!(log.agents.len() >= 2 && log.has_main);
        std::fs::set_permissions(&main, std::fs::Permissions::from_mode(0o000)).unwrap();
        let log = load(&main, &mut |_| {});
        assert!(!log.has_main);
        assert_eq!(log.agents[0].state, AgentState::Missing);
    }

    #[test]
    fn a_tag_quoted_in_a_normal_result_and_a_permission_phrase_are_not_errors() {
        let d = tempfile::tempdir().unwrap();
        let main = d.path().join("s.jsonl");
        let call = r#"{"type":"assistant","timestamp":"2026-12-16T10:00:00Z","message":{"role":"assistant","model":"claude-sonnet-5-5","id":"m1","content":[{"type":"tool_use","id":"t1","name":"Read","input":{}},{"type":"tool_use","id":"t2","name":"Read","input":{}}]}}"#;
        let r1 = r#"{"type":"user","timestamp":"2026-12-16T10:00:01Z","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":"if text.contains(\"<tool_use_error>\") { x }"}]}}"#;
        let r2 = r#"{"type":"user","timestamp":"2026-12-16T10:00:02Z","message":{"content":[{"type":"tool_result","tool_use_id":"t2","content":"Permission to use Bash is described in the docs"}]}}"#;
        put(&main, &[call, r1, r2]);
        let log = load(&main, &mut |_| {});
        let results: Vec<_> = log
            .events
            .iter()
            .filter(|e| e.kind == "tool_result" || e.kind == "tool_use_error")
            .collect();
        assert_eq!(results.len(), 2);
        assert!(
            results.iter().all(|e| e.level == Level::Info),
            "{:?}",
            results
                .iter()
                .map(|e| (e.level, &e.kind))
                .collect::<Vec<_>>()
        );
        assert_eq!(log.agents[0].errors, 0);
    }

    #[test]
    fn a_subagent_file_without_a_finished_field_that_was_just_written_is_running() {
        let d = tempfile::tempdir().unwrap();
        let main = session_with_subs(d.path());
        let meta = d.path().join("sess1/subagents/agent-aa11.meta.json");
        std::fs::write(&meta, r#"{"agentType":"x"}"#).unwrap();
        // the fixture's parent sent a completion notice for aa11: done, however fresh the file is
        let log = load(&main, &mut |_| {});
        assert_eq!(log.agents[1].state, AgentState::Done);
        // without the notice a fresh file is still being written
        let plain = d.path().join("sess1.jsonl");
        std::fs::write(
            &plain,
            r#"{"type":"user","timestamp":"2026-12-16T10:00:00Z","message":{"content":"hi"}}"#
                .to_string()
                + "\n",
        )
        .unwrap();
        let f = d.path().join("sess1/subagents/agent-aa11.jsonl");
        // a just-copied old session has fresh files but old record times: done
        let log = load(&plain, &mut |_| {});
        assert_eq!(log.agents[1].state, AgentState::Done);
        // an agent whose last record is from this minute and whose file was just written is running
        let now = chrono::Utc::now().to_rfc3339();
        std::fs::write(
            &f,
            format!(r#"{{"type":"user","timestamp":"{now}","message":{{"content":"go"}}}}"#) + "\n",
        )
        .unwrap();
        let log = load(&plain, &mut |_| {});
        assert_eq!(log.agents[1].state, AgentState::Running);
        // the same file written an hour ago is done
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        std::fs::File::options()
            .write(true)
            .open(&f)
            .unwrap()
            .set_modified(old)
            .unwrap();
        let log = load(&plain, &mut |_| {});
        assert_eq!(log.agents[1].state, AgentState::Done);
    }

    #[test]
    fn a_subagent_matches_the_figures_in_the_parents_task_notice() {
        // as written by Claude Code: tokens = size of the last request, tool_uses = calls without the
        // hand-back, duration = first to last record of the agent's file (checked on a real session)
        let d = tempfile::tempdir().unwrap();
        let main = d.path().join("s.jsonl");
        let note = r#"{"type":"user","timestamp":"2026-12-16T10:09:00Z","message":{"content":"<task-notification>\n<task-id>a0123456789abcdef</task-id>\n<status>completed</status>\n<usage><subagent_tokens>1330</subagent_tokens><tool_uses>2</tool_uses><duration_ms>120000</duration_ms></usage>\n</task-notification>"}}"#;
        put(&main, &[note]);
        let sub = d.path().join("s/subagents");
        std::fs::create_dir_all(&sub).unwrap();
        let line = |ts: &str, id: &str, name: &str, cr: u64, out: u64| {
            format!(
                r#"{{"type":"assistant","timestamp":"{ts}","message":{{"id":"m{id}","model":"claude-sonnet-5-5","content":[{{"type":"tool_use","id":"{id}","name":"{name}","input":{{}}}}],"usage":{{"input_tokens":5,"output_tokens":{out},"cache_read_input_tokens":{cr},"cache_creation_input_tokens":100}}}}}}"#
            )
        };
        let lines = [
            line("2026-12-16T10:07:00Z", "t1", "Read", 500, 20),
            line("2026-12-16T10:08:00Z", "t2", "Bash", 900, 30),
            line("2026-12-16T10:09:00Z", "t3", "SubagentHandback", 1195, 30),
        ];
        std::fs::write(
            sub.join("agent-a0123456789abcdef.jsonl"),
            lines.join("\n") + "\n",
        )
        .unwrap();
        std::fs::write(
            sub.join("agent-a0123456789abcdef.meta.json"),
            r#"{"agentType":"x","finished":true}"#,
        )
        .unwrap();
        let log = load(&main, &mut |_| {});
        let a = &log.agents[1];
        assert_eq!(a.last_request_tokens, 5 + 30 + 1195 + 100);
        assert_eq!(Some(a.last_request_tokens), a.notified.tokens);
        assert_eq!(Some(a.tool_calls()), a.notified.tool_uses);
        assert_eq!(a.duration_ms().map(|d| d as u64), a.notified.duration_ms);
    }

    #[test]
    fn records_before_the_first_timestamp_take_the_first_time_not_1970() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("s.jsonl");
        let early = r#"{"type":"api-request","message":"x"}"#;
        let first = r#"{"type":"user","uuid":"u1","timestamp":"2026-12-16T10:00:00Z","message":{"content":"hi"}}"#;
        put(&p, &[early, first]);
        let log = load(&p, &mut |_| {});
        assert!(
            log.events.iter().all(|e| e.ts >= 1_700_000_000_000),
            "{:?}",
            log.events.iter().map(|e| e.ts).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_half_written_last_line_waits_and_is_not_counted_as_a_corrupt_line() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("s.jsonl");
        let a = tool_use("t1", "Read", "{}", "2026-12-16T10:00:00Z");
        std::fs::write(&p, format!("{a}\n{{\"type\":\"assistant\",\"timest")).unwrap();
        let log = load(&p, &mut |_| {});
        assert_eq!(log.corrupt_lines, 0);
        assert!(log.events.iter().all(|e| e.kind != "corrupt"));
        assert_eq!(log.agents[0].state, AgentState::CutOff);
        // the same bytes with the line finished and broken are a corrupt line
        std::fs::write(&p, format!("{a}\n{{\"type\":\"assistant\",\"timest\n")).unwrap();
        let log = load(&p, &mut |_| {});
        assert_eq!(log.corrupt_lines, 1);
    }

    #[cfg(unix)]
    #[test]
    fn without_a_readable_main_a_fresh_subagent_file_is_not_called_running() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let main = session_with_subs(d.path());
        let meta = d.path().join("sess1/subagents/agent-aa11.meta.json");
        std::fs::write(&meta, r#"{"agentType":"x"}"#).unwrap();
        std::fs::set_permissions(&main, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::read(&main).is_ok() {
            return;
        }
        let log = load(&main, &mut |_| {});
        assert!(!log.has_main);
        assert!(
            log.agents
                .iter()
                .skip(1)
                .all(|a| a.state != AgentState::Running),
            "no notices can be read, so no agent is judged by its file time"
        );
    }

    #[test]
    fn a_background_command_notification_is_not_an_agent() {
        let d = tempfile::tempdir().unwrap();
        let main = d.path().join("s.jsonl");
        let bg = r#"{"type":"user","timestamp":"2026-12-16T10:09:00Z","message":{"content":"<task-notification>\n<task-id>b8pqvrc56</task-id>\n<tool-use-id>toolu_01</tool-use-id>\n<status>completed</status>\n<summary>Background command \"cargo test\" completed (exit code 0)</summary>\n</task-notification>"}}"#;
        let sub = r#"{"type":"user","timestamp":"2026-12-16T10:10:00Z","message":{"content":"<task-notification>\n<task-id>x77</task-id>\n<summary>done</summary>\n<usage><subagent_tokens>99</subagent_tokens><tool_uses>1</tool_uses><duration_ms>5000</duration_ms></usage>\n</task-notification>"}}"#;
        put(&main, &[bg, sub]);
        let log = load(&main, &mut |_| {});
        // main, and the one agent that reports usage; the background command is only a row of the log
        assert_eq!(
            log.agents.len(),
            2,
            "{:?}",
            log.agents.iter().map(|a| &a.name).collect::<Vec<_>>()
        );
        assert_eq!(log.agents[1].notified.tokens, Some(99));
        assert_eq!(
            log.events
                .iter()
                .filter(|e| e.kind == "notification")
                .count(),
            2
        );
    }

    #[test]
    fn a_cut_off_subagent_file_is_marked_and_the_rest_is_read() {
        let d = tempfile::tempdir().unwrap();
        let main = session_with_subs(d.path());
        let f = d.path().join("sess1/subagents/agent-aa11.jsonl");
        let mut s = std::fs::read_to_string(&f).unwrap();
        s.push_str(r#"{"type":"assistant","timestamp":"2026-12-16T10:08:30Z","mess"#);
        std::fs::write(&f, s).unwrap();
        let log = load(&main, &mut |_| {});
        assert_eq!(log.agents[1].state, AgentState::CutOff);
        assert_eq!(log.agents[1].tool_calls(), 2);
    }

    #[test]
    fn a_subagent_still_being_written_is_running() {
        let d = tempfile::tempdir().unwrap();
        let main = session_with_subs(d.path());
        std::fs::write(
            d.path().join("sess1/subagents/agent-aa11.meta.json"),
            r#"{"agentType":"kk-advisor","finished":false}"#,
        )
        .unwrap();
        let log = load(&main, &mut |_| {});
        assert_eq!(log.agents[1].state, AgentState::Running);
    }

    #[test]
    fn no_subagents_gives_only_main() {
        let d = tempfile::tempdir().unwrap();
        let main = d.path().join("s.jsonl");
        put(
            &main,
            &[&tool_use("t", "Read", "{}", "2026-12-16T10:00:00Z")],
        );
        let log = load(&main, &mut |_| {});
        assert_eq!(log.agents.len(), 1);
        assert!(log.has_main);
    }

    #[test]
    fn unknown_cost_is_none_never_zero() {
        let d = tempfile::tempdir().unwrap();
        let main = d.path().join("s.jsonl");
        let l = r#"{"type":"assistant","timestamp":"2026-12-16T10:00:00Z","message":{"id":"m1","model":"mystery-model","content":[{"type":"text","text":"x"}],"usage":{"input_tokens":5,"output_tokens":5}}}"#;
        put(&main, &[l]);
        let log = load(&main, &mut |_| {});
        assert_eq!(log.agents[0].total_tokens(), 10);
        assert_eq!(log.agents[0].cost(), None);
        assert_eq!(log.total_cost(), None);
    }

    #[test]
    fn used_counts_tools_skills_mcp_and_subagents_with_errors() {
        let d = tempfile::tempdir().unwrap();
        let main = d.path().join("s.jsonl");
        let a = tool_use("t1", "Bash", r#"{"command":"ls"}"#, "2026-12-16T10:00:00Z");
        let b = result("t1", "Exit code 2\nboom", true, "2026-12-16T10:00:01Z");
        let c = tool_use(
            "t2",
            "Skill",
            r#"{"skill":"kk-ship"}"#,
            "2026-12-16T10:00:02Z",
        );
        let m = tool_use("t3", "mcp__kanban__ticket", "{}", "2026-12-16T10:00:03Z");
        let g = tool_use(
            "t4",
            "Agent",
            r#"{"subagent_type":"kk-advisor"}"#,
            "2026-12-16T10:00:04Z",
        );
        put(&main, &[&a, &b, &c, &m, &g]);
        let log = load(&main, &mut |_| {});
        let u = log.used(None);
        assert_eq!(u.tools, vec![("Bash".to_string(), 1, 1)]);
        assert_eq!(u.skills, vec![("kk-ship".to_string(), 1)]);
        assert_eq!(u.mcp, vec![("mcp__kanban__ticket".to_string(), 1, 0)]);
        assert_eq!(u.subagents, vec![("kk-advisor".to_string(), 1)]);
    }

    #[test]
    fn long_text_keeps_its_true_length() {
        let d = tempfile::tempdir().unwrap();
        let main = d.path().join("s.jsonl");
        let big = "x".repeat(25_000);
        let l = format!(
            r#"{{"type":"assistant","timestamp":"2026-12-16T10:00:00Z","message":{{"id":"m1","model":"claude-opus-5-5","content":[{{"type":"text","text":"{big}"}}]}}}}"#
        );
        put(&main, &[&l]);
        let log = load(&main, &mut |_| {});
        assert_eq!(log.events[0].detail_chars, 25_000);
        assert_eq!(log.events[0].detail.chars().count(), DETAIL_CAP);
        assert!(log.events[0].summary.chars().count() <= SUMMARY_CAP);
    }

    #[test]
    fn cjk_and_long_agent_names_are_kept() {
        let d = tempfile::tempdir().unwrap();
        let main = session_with_subs(d.path());
        let long = "审查者".repeat(30);
        std::fs::write(
            d.path().join("sess1/subagents/agent-aa11.meta.json"),
            format!(r#"{{"agentType":"{long}","finished":true}}"#),
        )
        .unwrap();
        let log = load(&main, &mut |_| {});
        assert_eq!(log.agents[1].name, long);
    }
}
