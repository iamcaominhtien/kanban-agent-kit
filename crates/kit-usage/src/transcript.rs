//! One transcript, read incrementally by byte offset.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Reads an optional number, where null counts as 0.
fn u64_or_null<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    Ok(Option::<u64>::deserialize(d)?.unwrap_or(0))
}

/// Token counts of one model. In JSON, `cache_write_5m` and `cache_write_1h` are `null` ("not
/// recorded") when the transcript's version did not split cache writes: the whole amount is then in
/// `cache_write_unsplit`, never shown as a zero split.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ModelTotals {
    /// Input tokens that were not read from the cache.
    pub input: u64,
    /// Generated tokens, from the usage `output_tokens` field; `total` adds them once.
    pub output: u64,
    /// Thinking tokens, from the output token details.
    pub thinking: u64,
    /// Tokens read from the prompt cache.
    pub cache_read: u64,
    /// Tokens written to the 5-minute cache.
    #[serde(default, deserialize_with = "u64_or_null")]
    pub cache_write_5m: u64,
    /// Tokens written to the 1-hour cache.
    #[serde(default, deserialize_with = "u64_or_null")]
    pub cache_write_1h: u64,
    /// Cache writes of a version that did not split them by lifetime.
    pub cache_write_unsplit: u64,
    /// Assistant messages counted, one per message id.
    pub messages: u64,
}

impl Serialize for ModelTotals {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let no_split =
            self.cache_write_unsplit > 0 && self.cache_write_5m == 0 && self.cache_write_1h == 0;
        let mut st = s.serialize_struct("ModelTotals", 8)?;
        st.serialize_field("input", &self.input)?;
        st.serialize_field("output", &self.output)?;
        st.serialize_field("thinking", &self.thinking)?;
        st.serialize_field("cache_read", &self.cache_read)?;
        st.serialize_field(
            "cache_write_5m",
            &(!no_split).then_some(self.cache_write_5m),
        )?;
        st.serialize_field(
            "cache_write_1h",
            &(!no_split).then_some(self.cache_write_1h),
        )?;
        st.serialize_field("cache_write_unsplit", &self.cache_write_unsplit)?;
        st.serialize_field("messages", &self.messages)?;
        st.end()
    }
}

impl ModelTotals {
    /// Sums saturate: a transcript with absurd counts must not panic the reader.
    pub fn add(&mut self, o: &ModelTotals) {
        self.input = self.input.saturating_add(o.input);
        self.output = self.output.saturating_add(o.output);
        self.thinking = self.thinking.saturating_add(o.thinking);
        self.cache_read = self.cache_read.saturating_add(o.cache_read);
        self.cache_write_5m = self.cache_write_5m.saturating_add(o.cache_write_5m);
        self.cache_write_1h = self.cache_write_1h.saturating_add(o.cache_write_1h);
        self.cache_write_unsplit = self
            .cache_write_unsplit
            .saturating_add(o.cache_write_unsplit);
        self.messages = self.messages.saturating_add(o.messages);
    }
    /// All cache writes, of any lifetime.
    pub fn cache_write(&self) -> u64 {
        self.cache_write_5m
            .saturating_add(self.cache_write_1h)
            .saturating_add(self.cache_write_unsplit)
    }
    /// All tokens counted: input, output, cache reads and cache writes.
    pub fn total(&self) -> u64 {
        self.input
            .saturating_add(self.output)
            .saturating_add(self.cache_read)
            .saturating_add(self.cache_write())
    }
}

/// True for a record Claude Code wrote for a failed API call.
fn is_api_error(v: &Value) -> bool {
    let m = v.get("message");
    v.get("isApiErrorMessage").and_then(Value::as_bool) == Some(true)
        || (m.and_then(|m| m.get("model")).and_then(Value::as_str) == Some("<synthetic>")
            && m.and_then(|m| m.get("content"))
                .and_then(Value::as_array)
                .is_some_and(|c| {
                    c.iter().any(|b| {
                        b.get("text")
                            .and_then(Value::as_str)
                            .is_some_and(|t| t.starts_with("API Error"))
                    })
                }))
}

/// The ids of the tool calls an assistant record makes (ids only, never the input).
fn tool_use_ids(v: &Value) -> Vec<String> {
    v.get("message")
        .and_then(|m| m.get("content"))
        .and_then(Value::as_array)
        .map(|c| {
            c.iter()
                .filter(|b| b.get("type").and_then(Value::as_str) == Some("tool_use"))
                .map(|b| {
                    b.get("id")
                        .and_then(Value::as_str)
                        .unwrap_or("?")
                        .chars()
                        .take(80)
                        .collect()
                })
                .collect()
        })
        .unwrap_or_default()
}

/// One `cost-state` record. The values are cumulative for the session so far.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CostState {
    /// Id of the session the record belongs to.
    pub session_id: String,
    /// Cumulative cost of the session so far, in USD.
    pub total_cost_usd: f64,
    /// Lines added so far; None when the version did not record them.
    pub lines_added: Option<u64>,
    /// Lines removed so far; None when the version did not record them.
    pub lines_removed: Option<u64>,
    /// Duration of the session so far, in milliseconds.
    pub duration_ms: Option<u64>,
    /// `startTime` of the session, epoch milliseconds.
    #[serde(default)]
    pub start_time_ms: Option<u64>,
    /// `hasUnknownModelCost` of the record: Claude Code itself had no price for a model.
    #[serde(default)]
    pub has_unknown_model_cost: bool,
    /// Cost per model in USD, from modelUsage.
    pub model_cost_usd: BTreeMap<String, f64>,
}

/// Everything the index keeps about one transcript file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SessionAgg {
    /// Session id, from the file name or the first records.
    pub session_id: String,
    /// Working folder of the first record that has one.
    pub cwd: Option<String>,
    /// Git branch of the last record that has one.
    pub git_branch: Option<String>,
    /// Claude Code version of the first record that has one.
    pub version: Option<String>,
    /// Timestamp of the first record.
    pub first_ts: Option<String>,
    /// Timestamp of the last record.
    pub last_ts: Option<String>,
    /// True for a subagent transcript.
    pub is_subagent: bool,
    /// Tokens per model, counted once per message id.
    pub models: BTreeMap<String, ModelTotals>,
    /// Tokens per UTC quarter hour (`utc_bucket`) and model.
    pub days: BTreeMap<String, BTreeMap<String, ModelTotals>>,
    /// Count of each effort level seen on assistant turns.
    pub effort: BTreeMap<String, u64>,
    /// How many times the context was compacted.
    pub compactions: u64,
    /// Tool calls made, each call id counted once.
    pub tool_calls: u64,
    /// Calls per tool name (`Bash`, `mcp__server__tool`, `Skill`, ...). Names only.
    pub tools: BTreeMap<String, u64>,
    /// Skill names called through the Skill tool, and subagent types called through Agent.
    pub skills_used: BTreeMap<String, u64>,
    /// Subagent types called through the Agent (or older Task) tool, with a count each.
    pub agent_types_used: BTreeMap<String, u64>,
    /// Tool results that were errors.
    pub tool_errors: u64,
    /// Prompts typed by the user (a user record that carries no tool result).
    pub user_turns: u64,
    /// Hooks that ran without error.
    pub hooks_ok: u64,
    /// Hooks that reported an error.
    pub hooks_failed: u64,
    /// Thinking time in milliseconds, summed over assistant turns.
    pub thinking_ms: u64,
    /// Tokens of the first request of a main session: input + cache read + cache write. The start context, measured.
    pub start_tokens: Option<u64>,
    /// The last cost-state of this file's own session, and the last one of an inherited prefix.
    pub cost: Option<CostState>,
    /// Cost-state of a parent session copied into this file, to subtract.
    pub inherited_cost: Option<CostState>,
    /// The cost-state of this session once went down (records are cumulative; the last one is kept).
    #[serde(default)]
    pub cost_decreased: bool,
    /// Lines of the file that were not readable records (not JSON, or nested too deep).
    #[serde(default)]
    pub skipped_lines: u64,
    /// Complete lines read so far (blank ones included), to name the first skipped line.
    #[serde(default)]
    pub lines_read: u64,
    /// The 1-based number of the first line that could not be read as a record.
    #[serde(default)]
    pub first_skipped_line: Option<u64>,
    /// The last record of this session's own is a cost-state: Claude Code writes one when a session
    /// ends, so a recent file that ends this way is not running (build decision 8, "end marker").
    #[serde(default)]
    pub ends_with_cost_state: bool,
    /// An assistant turn was written at least once.
    #[serde(default)]
    pub had_assistant: bool,
    /// The last turn is an API error, or after the last assistant turn came a tool error, an
    /// interrupt or a failed hook: the session did not end cleanly.
    #[serde(default)]
    pub pending_issue: bool,
    /// The ids of the tool calls that have no result yet (the process was killed mid-tool leaves some).
    #[serde(default)]
    pub open_tools: Vec<String>,
    /// The id of the message that opened the calls: later blocks of the same message do not close them.
    #[serde(default)]
    pub open_msg: Option<String>,
    /// The name set for the session (`custom-title` or `agent-name`): the last one written wins.
    #[serde(default)]
    pub title: Option<String>,
    /// The name Claude Code made up (`ai-title`), used only when no name was set.
    #[serde(default)]
    pub ai_title: Option<String>,
    /// Bytes of complete lines already read.
    pub offset: u64,
    /// Notable moments for the Session timeline: (ISO time, kind). Kinds: "hook", "hook_failed",
    /// "thinking", "compact". Time and kind only, never text. Capped at `MAX_EVENTS`.
    pub events: Vec<(String, String)>,
    /// Hashes of every message id seen. A message repeats its id, sometimes thousands of lines
    /// later (a real transcript repeated one 6,809 lines apart), so a window is not enough.
    pub seen_ids: std::collections::BTreeSet<u64>,
    /// Hashes of every tool-call id seen, so a record written twice counts its calls once.
    pub seen_tool_ids: std::collections::BTreeSet<u64>,
}

/// Most timeline events kept for one transcript.
pub const MAX_EVENTS: usize = 400;

/// FNV-1a: stable across runs and platforms, unlike `DefaultHasher`.
fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325, |h, b| {
        (h ^ b as u64).wrapping_mul(0x100000001b3)
    })
}

/// A session name from a record field: cleaned, trimmed, and None when empty or not text.
fn title_text(v: Option<&Value>) -> Option<String> {
    let t = clean_name(v?.as_str()?.trim());
    (!t.is_empty()).then_some(t)
}

/// A name from a transcript, safe to print: control characters (a terminal escape) become `?`, at most 64 characters.
pub fn clean_name(s: &str) -> String {
    s.chars()
        .take(64)
        .map(|c| if c.is_control() { '?' } else { c })
        .collect()
}

/// A number field of a JSON object as u64; None when absent or not a number.
fn u(v: &Value, k: &str) -> Option<u64> {
    v.get(k).and_then(Value::as_u64)
}

/// The UTC quarter hour a timestamp falls in, `YYYY-MM-DDTHH:MM` (minute 00, 15, 30 or 45).
/// The index stores usage by these buckets and cuts local days only when it reports, so a change
/// of time zone (or of daylight saving) never needs a rebuild. None for an unreadable timestamp.
pub fn utc_bucket(ts: &str) -> Option<String> {
    use chrono::Timelike;
    let t = chrono::DateTime::parse_from_rfc3339(ts)
        .ok()?
        .with_timezone(&chrono::Utc);
    Some(format!(
        "{}:{:02}",
        t.format("%Y-%m-%dT%H"),
        t.minute() / 15 * 15
    ))
}

/// The machine's local day (build decision 8, `YYYY-MM-DD`) of a bucket made by `utc_bucket`.
pub fn bucket_local_day(bucket: &str) -> String {
    match chrono::DateTime::parse_from_rfc3339(&format!("{bucket}:00Z")) {
        Ok(t) => t
            .with_timezone(&chrono::Local)
            .format("%Y-%m-%d")
            .to_string(),
        Err(_) => bucket.get(0..10).unwrap_or("unknown").to_string(),
    }
}

/// True when a local day (`YYYY-MM-DD`) is before 2000 or later than tomorrow: a clock that was wrong.
fn day_is_suspect(day: &str) -> bool {
    let tomorrow = (chrono::Local::now() + chrono::Duration::days(1))
        .format("%Y-%m-%d")
        .to_string();
    day < "2000-01-01" || day > tomorrow.as_str()
}

/// The label of the day of a bucket for reports: the local day, or `check date` when it is suspect
/// (such usage is not put on a real day).
pub fn bucket_day_label(bucket: &str) -> String {
    let d = bucket_local_day(bucket);
    if day_is_suspect(&d) {
        "check date".to_string()
    } else {
        d
    }
}

/// True when a timestamp is before 2000 or later than tomorrow (in the local time zone).
pub fn date_is_suspect(ts: &str) -> bool {
    local_day(ts).is_some_and(|d| day_is_suspect(&d))
}

/// The machine's local day of a timestamp, `YYYY-MM-DD`; None when it is not a valid timestamp.
pub fn local_day(ts: &str) -> Option<String> {
    utc_bucket(ts).map(|b| bucket_local_day(&b))
}

impl SessionAgg {
    /// Read every complete line of `chunk` (which starts at `self.offset`). A last line without
    /// a newline is left for the next call. Returns the bytes consumed.
    pub fn feed(&mut self, chunk: &[u8]) -> usize {
        let mut used = 0;
        while let Some(nl) = chunk[used..].iter().position(|b| *b == b'\n') {
            let mut line = &chunk[used..used + nl];
            if self.offset == 0 && used == 0 {
                line = line.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(line); // a byte order mark
            }
            used += nl + 1;
            self.lines_read += 1;
            match serde_json::from_slice::<Value>(line) {
                Ok(v) => self.record(&v),
                // an unreadable line is skipped, never fatal, and counted
                Err(_) if line.iter().all(|b| b.is_ascii_whitespace()) => {}
                Err(_) => {
                    self.skipped_lines += 1;
                    self.first_skipped_line.get_or_insert(self.lines_read);
                }
            }
        }
        self.offset += used as u64;
        used
    }

    /// True when a record's session id is this file's own, or none is known yet.
    fn own_session(&self, sid: &str) -> bool {
        self.session_id.is_empty() || self.session_id == sid
    }

    /// Adds one transcript line to the aggregate, by its record type.
    fn record(&mut self, v: &Value) {
        let ty = v.get("type").and_then(Value::as_str).unwrap_or("");
        let sid = v.get("sessionId").and_then(Value::as_str).unwrap_or("");
        if !sid.is_empty() && self.session_id.is_empty() && ty != "cost-state" {
            self.session_id = sid.to_string();
        }
        // A fork or resume copies the parent's history first. A main transcript is its own session
        // (named by its file); records of another session are inherited: they are not this
        // session's tokens, days, tools or time. Only the parent's cost record is kept, to subtract it.
        if !self.is_subagent && !sid.is_empty() && sid != self.session_id {
            if ty == "cost-state" {
                self.cost_state(v);
            }
            return;
        }
        if let Some(ts) = v.get("timestamp").and_then(Value::as_str) {
            if self.first_ts.is_none() {
                self.first_ts = Some(ts.to_string());
            }
            self.last_ts = Some(ts.to_string());
        }
        if let Some(s) = v.get("cwd").and_then(Value::as_str) {
            self.cwd.get_or_insert_with(|| s.to_string());
        }
        if let Some(s) = v.get("gitBranch").and_then(Value::as_str) {
            self.git_branch = Some(s.to_string());
        }
        if let Some(s) = v.get("version").and_then(Value::as_str) {
            self.version.get_or_insert_with(|| s.to_string());
        }
        if matches!(ty, "assistant" | "user" | "system" | "cost-state") {
            self.ends_with_cost_state = ty == "cost-state";
        }
        match ty {
            "assistant" => {
                self.had_assistant = true;
                // an API error is written as a synthetic assistant turn: the error itself
                self.pending_issue = is_api_error(v);
                let ids = tool_use_ids(v);
                let msg_id = v
                    .get("message")
                    .and_then(|m| m.get("id"))
                    .and_then(Value::as_str)
                    .map(str::to_string);
                if ids.is_empty() {
                    // a later message without a call: the earlier calls were answered
                    if msg_id.is_none() || msg_id != self.open_msg {
                        self.open_tools.clear();
                    }
                } else {
                    self.open_msg = msg_id;
                    for id in ids {
                        if self.open_tools.len() < 64 && !self.open_tools.contains(&id) {
                            self.open_tools.push(id);
                        }
                    }
                }
                self.assistant(v)
            }
            "user" => self.user(v),
            "cost-state" => self.cost_state(v),
            "system" => self.system(v),
            "custom-title" => self.set_title(v.get("customTitle")),
            "agent-name" => self.set_title(v.get("agentName")),
            "ai-title" => {
                if let Some(t) = title_text(v.get("aiTitle")) {
                    self.ai_title = Some(t);
                }
            }
            "USER_INPUT" | "PLANNER_RESPONSE" | "GENERIC" => {
                crate::antigravity::feed_record(self, v);
            }
            _ => {}
        }
    }

    /// Keeps a name the user or the app set for this session; an empty one is ignored.
    fn set_title(&mut self, v: Option<&Value>) {
        if let Some(t) = title_text(v) {
            self.title = Some(t);
        }
    }

    /// The name to show for this session: the set name, else the made-up one, else None.
    pub fn display_title(&self) -> Option<&str> {
        self.title.as_deref().or(self.ai_title.as_deref())
    }

    /// Counts one assistant record: its tokens, once per message id.
    fn assistant(&mut self, v: &Value) {
        let Some(msg) = v.get("message") else { return };
        let id = msg.get("id").and_then(Value::as_str).unwrap_or("");
        let model = clean_name(
            msg.get("model")
                .and_then(Value::as_str)
                .unwrap_or("unknown"),
        );
        if !id.is_empty() && self.seen_ids.contains(&fnv(id)) {
            // A streamed message repeats its id: its usage is counted once, and its blocks only
            // the first time they appear (each record carries different blocks).
            self.tools_of(msg);
            return;
        }
        self.tools_of(msg);
        if !id.is_empty() {
            self.seen_ids.insert(fnv(id));
        }
        if let Some(e) = v.get("effort").and_then(Value::as_str) {
            *self.effort.entry(clean_name(e)).or_default() += 1;
        }
        let think = u(v, "thinkingDurationMs").unwrap_or(0);
        if think >= 1000 {
            self.event(v, "thinking");
        }
        self.thinking_ms = self.thinking_ms.saturating_add(think);
        let Some(us) = msg.get("usage") else { return };
        let mut t = ModelTotals {
            messages: 1,
            ..Default::default()
        };
        t.input = u(us, "input_tokens").unwrap_or(0);
        t.output = u(us, "output_tokens").unwrap_or(0);
        t.thinking = us
            .get("output_tokens_details")
            .and_then(|d| u(d, "thinking_tokens"))
            .unwrap_or(0);
        t.cache_read = u(us, "cache_read_input_tokens").unwrap_or(0);
        let total_w = u(us, "cache_creation_input_tokens").unwrap_or(0);
        match us.get("cache_creation") {
            Some(cc) if cc.get("ephemeral_5m_input_tokens").is_some() => {
                // The total field is the authority. A split larger than it (seen on a streaming
                // placeholder record: total 0, split 313) is cut to it; a smaller one keeps the rest.
                t.cache_write_1h = u(cc, "ephemeral_1h_input_tokens").unwrap_or(0).min(total_w);
                t.cache_write_5m = u(cc, "ephemeral_5m_input_tokens")
                    .unwrap_or(0)
                    .min(total_w - t.cache_write_1h);
                t.cache_write_unsplit = total_w - t.cache_write_5m - t.cache_write_1h;
            }
            _ => t.cache_write_unsplit = total_w,
        }
        if self.start_tokens.is_none()
            && !self.is_subagent
            && v.get("isSidechain").and_then(Value::as_bool) != Some(true)
        {
            self.start_tokens = Some(t.input + t.cache_read + t.cache_write());
        }
        self.models.entry(model.clone()).or_default().add(&t);
        if let Some(d) = v
            .get("timestamp")
            .and_then(Value::as_str)
            .and_then(utc_bucket)
        {
            self.days
                .entry(d)
                .or_default()
                .entry(model)
                .or_default()
                .add(&t);
        }
    }

    /// Count the tool calls of one record. Only names are kept; of the Skill and Agent tools also
    /// the skill name or subagent type, which is a name and not prompt text.
    fn event(&mut self, v: &Value, kind: &str) {
        if self.events.len() < MAX_EVENTS {
            if let Some(ts) = v.get("timestamp").and_then(Value::as_str) {
                self.events.push((ts.to_string(), kind.to_string()));
            }
        }
    }

    /// Counts the tool calls of one message: names, skill names and subagent types.
    fn tools_of(&mut self, msg: &Value) {
        let Some(c) = msg.get("content").and_then(Value::as_array) else {
            return;
        };
        for b in c
            .iter()
            .filter(|b| b.get("type").and_then(Value::as_str) == Some("tool_use"))
        {
            let name = clean_name(b.get("name").and_then(Value::as_str).unwrap_or("unknown"));
            if let Some(tid) = b.get("id").and_then(Value::as_str) {
                if !self.seen_tool_ids.insert(fnv(tid)) {
                    continue;
                }
            }
            self.tool_calls += 1;
            *self.tools.entry(name.clone()).or_default() += 1;
            let inp = b.get("input");
            let pick = |k: &str| {
                inp.and_then(|i| i.get(k))
                    .and_then(Value::as_str)
                    .map(String::from)
            };
            match name.as_str() {
                "Skill" => {
                    if let Some(sk) = pick("skill").map(|x| clean_name(&x)) {
                        *self.skills_used.entry(sk).or_default() += 1;
                    }
                }
                "Agent" | "Task" => {
                    *self
                        .agent_types_used
                        .entry(
                            pick("subagent_type")
                                .map(|x| clean_name(&x))
                                .unwrap_or_else(|| "general-purpose".into()),
                        )
                        .or_default() += 1;
                }
                _ => {}
            }
        }
    }

    /// Counts one user record: prompts, tool errors and interrupts.
    fn user(&mut self, v: &Value) {
        let Some(c) = v
            .get("message")
            .and_then(|m| m.get("content"))
            .and_then(Value::as_array)
        else {
            if v.get("message").is_some() && v.get("isMeta").is_none() {
                self.user_turns += 1; // a plain string prompt
            }
            if v.get("message")
                .and_then(|m| m.get("content"))
                .and_then(Value::as_str)
                .is_some_and(|t| t.contains("[Request interrupted"))
            {
                self.pending_issue = true;
            }
            return;
        };
        let results: Vec<&Value> = c
            .iter()
            .filter(|b| b.get("type").and_then(Value::as_str) == Some("tool_result"))
            .collect();
        let errs = results
            .iter()
            .filter(|b| b.get("is_error").and_then(Value::as_bool) == Some(true))
            .count() as u64;
        self.tool_errors += errs;
        // an interrupt is written as a user message; only its marker is looked at, never kept
        let marker = |t: &str| t.contains("[Request interrupted");
        let interrupted = c.iter().any(|b| {
            b.get("type").and_then(Value::as_str) == Some("text")
                && b.get("text").and_then(Value::as_str).is_some_and(marker)
        });
        for r in &results {
            match r.get("tool_use_id").and_then(Value::as_str) {
                Some(id) => {
                    let id: String = id.chars().take(80).collect();
                    self.open_tools.retain(|o| *o != id)
                }
                None => self.open_tools.clear(),
            }
        }
        if errs > 0 || interrupted {
            self.pending_issue = true;
        }
        if results.is_empty() && v.get("isMeta").is_none() {
            self.user_turns += 1;
        }
    }

    /// Keeps a cost-state record: an own one replaces the older ones, a parent's is kept apart.
    fn cost_state(&mut self, v: &Value) {
        let sid = v
            .get("sessionId")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let Some(total) = v.get("totalCostUSD").and_then(Value::as_f64) else {
            return; // no readable total: not a cost record
        };
        if !total.is_finite() || !(0.0..=1.0e9).contains(&total) {
            return; // a record that is not a cost: the session keeps its last good one
        }
        let mut c = CostState {
            session_id: sid.clone(),
            total_cost_usd: total,
            lines_added: u(v, "totalLinesAdded"),
            lines_removed: u(v, "totalLinesRemoved"),
            duration_ms: u(v, "totalDuration"),
            start_time_ms: u(v, "startTime"),
            has_unknown_model_cost: v.get("hasUnknownModelCost").and_then(Value::as_bool)
                == Some(true),
            model_cost_usd: BTreeMap::new(),
        };
        if let Some(m) = v.get("modelUsage").and_then(Value::as_object) {
            for (k, mv) in m {
                if let Some(x) = mv.get("costUSD").and_then(Value::as_f64) {
                    c.model_cost_usd.insert(clean_name(k), x);
                }
            }
        }
        // Records of the same session replace each other: they are cumulative, never summed.
        if self.own_session(&sid) {
            if self
                .cost
                .as_ref()
                .is_some_and(|p| c.total_cost_usd < p.total_cost_usd)
            {
                self.cost_decreased = true;
            }
            self.cost = Some(c);
        } else {
            self.inherited_cost = Some(c);
        }
    }

    /// Counts compactions and hook results from a system record.
    fn system(&mut self, v: &Value) {
        match v.get("subtype").and_then(Value::as_str) {
            Some("compact_boundary") => {
                self.compactions += 1;
                self.event(v, "compact");
            }
            Some("stop_hook_summary") => {
                let n = u(v, "hookCount").unwrap_or(0);
                let bad = v
                    .get("hookErrors")
                    .and_then(Value::as_array)
                    .map_or(0, |a| a.len() as u64);
                self.event(v, if bad > 0 { "hook_failed" } else { "hook" });
                if bad > 0 {
                    self.pending_issue = true; // a hook failed after the last assistant turn
                }
                self.hooks_failed = self.hooks_failed.saturating_add(bad);
                self.hooks_ok = self.hooks_ok.saturating_add(n.saturating_sub(bad));
            }
            _ => {}
        }
    }

    /// Cost of this file's own session: the last record, minus what was inherited from a parent.
    pub fn own_cost_usd(&self) -> Option<f64> {
        let c = self.cost.as_ref()?;
        let inh = self
            .inherited_cost
            .as_ref()
            .map_or(0.0, |i| i.total_cost_usd);
        Some((c.total_cost_usd - inh).max(0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asst(id: &str, out: u64) -> String {
        format!(
            r#"{{"type":"assistant","sessionId":"s1","timestamp":"2026-12-13T10:00:00Z","effort":"medium","message":{{"id":"{id}","model":"claude-sonnet-5-5","content":[],"usage":{{"input_tokens":2,"output_tokens":{out},"cache_read_input_tokens":10,"cache_creation_input_tokens":5,"cache_creation":{{"ephemeral_5m_input_tokens":0,"ephemeral_1h_input_tokens":5}}}}}}}}"#
        )
    }

    #[test]
    fn a_repeated_message_id_is_counted_once() {
        let mut a = SessionAgg::default();
        let text = format!("{}\n{}\n{}\n", asst("m1", 7), asst("m1", 7), asst("m2", 3));
        a.feed(text.as_bytes());
        let t = &a.models["claude-sonnet-5-5"];
        assert_eq!((t.output, t.messages, t.cache_write_1h), (10, 2, 10));
    }

    #[test]
    fn tool_names_skills_and_agent_types_are_counted_without_their_text() {
        let mut a = SessionAgg::default();
        let l = r#"{"type":"assistant","message":{"id":"x","model":"m","content":[{"type":"tool_use","name":"Skill","input":{"skill":"kk-ship","args":"SECRET"}},{"type":"tool_use","name":"mcp__kanban__ticket","input":{}},{"type":"tool_use","name":"Agent","input":{"subagent_type":"kk-advisor","prompt":"SECRET"}}],"usage":{"output_tokens":1}}}"#;
        a.feed(format!("{l}\n").as_bytes());
        assert_eq!(
            (
                a.tool_calls,
                a.skills_used["kk-ship"],
                a.agent_types_used["kk-advisor"],
                a.tools["mcp__kanban__ticket"]
            ),
            (3, 1, 1, 1)
        );
        assert!(!serde_json::to_string(&a).unwrap().contains("SECRET"));
    }

    #[test]
    fn a_message_id_repeated_thousands_of_lines_later_is_still_counted_once() {
        let mut a = SessionAgg::default();
        let mut t = asst("far", 7) + "\n";
        for i in 0..3000 {
            t += &(asst(&format!("m{i}"), 1) + "\n");
        }
        t += &(asst("far", 7) + "\n");
        a.feed(t.as_bytes());
        assert_eq!(a.models["claude-sonnet-5-5"].output, 7 + 3000);
    }

    #[test]
    fn a_cache_split_that_misses_tokens_keeps_the_total() {
        let mut a = SessionAgg::default();
        let l = r#"{"type":"assistant","message":{"id":"x","model":"m","usage":{"cache_creation_input_tokens":100,"cache_creation":{"ephemeral_5m_input_tokens":10,"ephemeral_1h_input_tokens":60}}}}"#;
        a.feed(format!("{l}\n").as_bytes());
        let t = &a.models["m"];
        assert_eq!((t.cache_write(), t.cache_write_unsplit), (100, 30));
    }

    #[test]
    fn a_cache_split_larger_than_the_total_is_cut_to_the_total() {
        let mut a = SessionAgg::default();
        let l = r#"{"type":"assistant","message":{"id":"x","model":"m","usage":{"cache_creation_input_tokens":0,"cache_creation":{"ephemeral_5m_input_tokens":0,"ephemeral_1h_input_tokens":313}}}}"#;
        a.feed(format!("{l}\n").as_bytes());
        assert_eq!(a.models["m"].cache_write(), 0);
    }

    #[test]
    fn user_turns_and_tool_errors_are_counted() {
        let mut a = SessionAgg::default();
        let t = concat!(
            r#"{"type":"user","message":{"role":"user","content":"hello"}}"#,
            "\n",
            r#"{"type":"user","message":{"role":"user","content":[{"type":"tool_result","is_error":true,"content":"x"}]}}"#,
            "\n",
            r#"{"type":"user","message":{"role":"user","content":[{"type":"tool_result","content":"x"}]}}"#,
            "\n",
            r#"{"type":"user","message":{"role":"user","content":[{"type":"text","text":"x"}]}}"#,
            "\n",
        );
        a.feed(t.as_bytes());
        assert_eq!((a.user_turns, a.tool_errors), (2, 1));
    }

    #[test]
    fn timeline_events_keep_time_and_kind_only_and_are_capped() {
        let mut a = SessionAgg::default();
        let t = concat!(
            r#"{"type":"system","subtype":"compact_boundary","timestamp":"2026-12-13T10:00:00Z","content":"SECRET"}"#,
            "\n",
            r#"{"type":"system","subtype":"stop_hook_summary","timestamp":"2026-12-13T10:01:00Z","hookCount":2,"hookErrors":["boom"]}"#,
            "\n",
            r#"{"type":"assistant","timestamp":"2026-12-13T10:02:00Z","thinkingDurationMs":4000,"message":{"id":"a","model":"m","usage":{"output_tokens":1}}}"#,
            "\n",
        );
        a.feed(t.as_bytes());
        let kinds: Vec<&str> = a.events.iter().map(|e| e.1.as_str()).collect();
        assert_eq!(kinds, vec!["compact", "hook_failed", "thinking"]);
        assert!(!serde_json::to_string(&a).unwrap().contains("SECRET"));
        for i in 0..(MAX_EVENTS + 50) {
            a.feed(format!("{{\"type\":\"system\",\"subtype\":\"compact_boundary\",\"timestamp\":\"2026-12-13T11:00:{:02}Z\"}}\n", i % 60).as_bytes());
        }
        assert_eq!(a.events.len(), MAX_EVENTS);
    }

    #[test]
    fn a_half_written_last_line_waits_for_the_next_read() {
        let mut a = SessionAgg::default();
        let full = format!("{}\n", asst("m1", 7));
        let half = &full.as_bytes()[..full.len() - 20];
        assert_eq!(a.feed(half), 0);
        assert_eq!(a.offset, 0);
        assert_eq!(a.feed(full.as_bytes()), full.len());
        assert_eq!(a.models["claude-sonnet-5-5"].output, 7);
    }

    #[test]
    fn cost_state_records_replace_each_other() {
        let mut a = SessionAgg::default();
        let t = concat!(
            r#"{"type":"cost-state","sessionId":"s1","totalCostUSD":1.0}"#,
            "\n",
            r#"{"type":"cost-state","sessionId":"s1","totalCostUSD":2.5}"#,
            "\n",
        );
        a.feed(t.as_bytes());
        assert_eq!(a.own_cost_usd(), Some(2.5));
    }

    #[test]
    fn a_forked_file_does_not_count_the_parent_twice() {
        let mut a = SessionAgg::default();
        let t = concat!(
            r#"{"type":"user","sessionId":"child"}"#,
            "\n",
            r#"{"type":"cost-state","sessionId":"parent","totalCostUSD":905.0}"#,
            "\n",
            r#"{"type":"cost-state","sessionId":"child","totalCostUSD":910.5}"#,
            "\n",
        );
        a.feed(t.as_bytes());
        assert!((a.own_cost_usd().unwrap() - 5.5).abs() < 1e-9);
    }

    #[test]
    fn a_bad_line_is_skipped_and_a_missing_cost_is_none() {
        let mut a = SessionAgg::default();
        a.feed(b"not json\n{\"type\":\"user\",\"sessionId\":\"s\"}\n");
        assert_eq!(a.own_cost_usd(), None);
        assert_eq!(a.session_id, "s");
    }

    #[test]
    fn an_old_version_without_the_cache_split_keeps_the_total() {
        let mut a = SessionAgg::default();
        let l = r#"{"type":"assistant","message":{"id":"x","model":"m","usage":{"output_tokens":1,"cache_creation_input_tokens":9}}}"#;
        a.feed(format!("{l}\n").as_bytes());
        assert_eq!(a.models["m"].cache_write_unsplit, 9);
    }

    #[test]
    fn control_bytes_in_names_become_question_marks_and_names_are_cut_at_64() {
        // TC-92
        assert_eq!(clean_name("a\u{1b}[31mb\nc"), "a?[31mb?c");
        assert_eq!(clean_name(&"x".repeat(200)).chars().count(), 64);
        let mut a = SessionAgg::default();
        let line = r#"{"type":"assistant","sessionId":"s1","timestamp":"2026-12-13T10:00:00Z","message":{"id":"m1","model":"claude-sonnet-5-5\u001b[2J","content":[{"type":"tool_use","id":"t1","name":"Bad\u0007Tool","input":{}}],"usage":{"input_tokens":1,"output_tokens":1}}}"#;
        a.feed(format!("{line}\n").as_bytes());
        assert!(
            a.tools.keys().all(|k| !k.chars().any(char::is_control)),
            "{:?}",
            a.tools
        );
        assert!(
            a.models.keys().all(|k| !k.chars().any(char::is_control)),
            "{:?}",
            a.models
        );
    }

    #[test]
    fn a_fork_with_the_parents_records_first_costs_only_its_own_part() {
        // the session is the file's own (set from the file name), not the first record's
        let mut a = SessionAgg {
            session_id: "child".into(),
            ..Default::default()
        };
        let text = [
            asst("m1", 1).replace("\"s1\"", "\"parent\""),
            r#"{"type":"cost-state","sessionId":"parent","totalCostUSD":905.0}"#.to_string(),
            asst("m2", 1).replace("\"s1\"", "\"child\""),
            r#"{"type":"cost-state","sessionId":"child","totalCostUSD":910.5}"#.to_string(),
        ]
        .join("\n");
        a.feed(format!("{text}\n").as_bytes());
        assert!((a.own_cost_usd().unwrap() - 5.5).abs() < 1e-9);
    }

    #[test]
    fn absurd_counts_saturate_and_a_negative_or_infinite_cost_is_not_a_cost() {
        let mut a = SessionAgg::default();
        let big = r#"{"type":"assistant","sessionId":"s1","timestamp":"2026-12-13T10:00:00Z","message":{"id":"MID","model":"m","content":[],"usage":{"input_tokens":18446744073709551615,"output_tokens":5}}}"#;
        a.feed(format!("{}\n{}\n", big.replace("MID", "a"), big.replace("MID", "b")).as_bytes());
        assert_eq!(a.models["m"].input, u64::MAX);
        assert_eq!(a.models["m"].total(), u64::MAX);
        a.feed(
            br#"{"type":"cost-state","sessionId":"s1","totalCostUSD":-3}
{"type":"cost-state","sessionId":"s1","totalCostUSD":1e999}
"#,
        );
        assert!(a.cost.is_none(), "{:?}", a.cost);
    }

    #[test]
    fn a_byte_order_mark_on_the_first_line_and_an_absurd_cost_do_not_lose_the_record() {
        let mut a = SessionAgg::default();
        let mut text = vec![0xEF, 0xBB, 0xBF];
        text.extend_from_slice(asst("m1", 4).as_bytes());
        text.push(b'\n');
        text.extend_from_slice(br#"{"type":"cost-state","sessionId":"s1","totalCostUSD":1e308}"#);
        text.push(b'\n');
        a.feed(&text);
        assert_eq!(a.models["claude-sonnet-5-5"].output, 4);
        assert!(a.cost.is_none());
    }

    #[test]
    fn usage_is_bucketed_by_utc_quarter_hour_and_an_invalid_date_has_no_bucket() {
        assert_eq!(
            utc_bucket("2026-10-14T23:44:59Z").unwrap(),
            "2026-10-14T23:30"
        );
        assert_eq!(
            utc_bucket("2026-10-15T00:15:00.123Z").unwrap(),
            "2026-10-15T00:15"
        );
        // an offset is converted to UTC first
        assert_eq!(
            utc_bucket("2026-10-15T06:10:00+07:00").unwrap(),
            "2026-10-14T23:00"
        );
        assert!(utc_bucket("2026-02-30T10:00:00Z").is_none());
        assert!(utc_bucket("not a time").is_none());
    }

    #[test]
    fn session_title_is_the_last_set_name_else_the_made_up_one() {
        let mut agg = SessionAgg::default();
        let lines = [
            r#"{"type":"user","sessionId":"s1","message":{"role":"user","content":"hi"}}"#,
            r#"{"type":"ai-title","sessionId":"s1","aiTitle":"Made up"}"#,
        ];
        for l in lines {
            agg.feed(format!("{l}\n").as_bytes());
        }
        assert_eq!(agg.display_title(), Some("Made up"));
        for l in [
            r#"{"type":"custom-title","sessionId":"s1","customTitle":"First name"}"#,
            r#"{"type":"agent-name","sessionId":"s1","agentName":"Second name"}"#,
            r#"{"type":"custom-title","sessionId":"s1","customTitle":"   "}"#,
        ] {
            agg.feed(format!("{l}\n").as_bytes());
        }
        assert_eq!(agg.display_title(), Some("Second name"));
        // a title copied from a parent session (another id) is not this session's
        agg.feed(
            b"{\"type\":\"custom-title\",\"sessionId\":\"parent\",\"customTitle\":\"Parent\"}\n",
        );
        assert_eq!(agg.display_title(), Some("Second name"));
        // a terminal escape in a name does not reach the screen
        agg.feed(
            b"{\"type\":\"custom-title\",\"sessionId\":\"s1\",\"customTitle\":\"a\\u001b[31mb\"}\n",
        );
        assert_eq!(agg.display_title(), Some("a?[31mb"));
    }
}
