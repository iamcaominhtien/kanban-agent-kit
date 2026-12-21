//! Calling a model without giving it anything to act with.
//!
//! One call is `claude -p` started with every customisation off: no tools, safe mode, no MCP
//! servers, no saved session (so a learner never reads its own calls), one turn, a JSON schema
//! for the answer, a budget cap, the data on stdin. The model can answer; it cannot read or
//! write a file, run a command or reach the network. The kit does all input and output.
//!
//! When the call fails (billing, login, anything) the caller logs it and stops: this module
//! does not retry and does not look for another way in.
use crate::jobs::Budget;
use serde_json::Value;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The inputs of one model call: the model, the instructions, the data and the caps.
pub struct Call<'a> {
    /// The program to start, normally `claude`.
    pub binary: PathBuf,
    /// The model to ask, by alias or full id.
    pub model: &'a str,
    /// What the model is asked to do. Fixed text of the kit, never user data.
    pub instructions: &'a str,
    /// The JSON schema the answer must follow.
    pub schema: &'a Value,
    /// The data: everything the model may read.
    pub stdin: &'a str,
    /// Highest cost this call may reach, in US dollars.
    pub max_budget_usd: f64,
    /// How long the program may run before it is killed, in seconds.
    pub timeout_secs: u64,
}

/// The answer of a successful call and what it cost.
#[derive(Debug)]
pub struct Reply {
    /// The answer, as the JSON object the schema describes.
    pub value: Value,
    /// What the model program reported for this call, if it reported one.
    pub cost_usd: Option<f64>,
}

/// Why a model call did not give an answer.
#[derive(Debug)]
pub enum CallError {
    /// The program failed to start, exited non-zero or timed out. Carries the first line of
    /// its error text.
    Failed(String),
    /// The program failed after it had done (and billed) some work: the message and the cost it
    /// reported.
    Billed(String, f64),
    /// The program ran but printed something that is not the answer we asked for.
    Malformed(String),
    /// The program's own budget cap stopped it; carries the cost it reported.
    BudgetStop(Option<f64>),
}

impl std::fmt::Display for CallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CallError::Failed(s) | CallError::Billed(s, _) => {
                write!(f, "the model call failed: {s}")
            }
            CallError::Malformed(s) => write!(f, "the model call returned something unusable: {s}"),
            CallError::BudgetStop(c) => write!(
                f,
                "the model call hit its budget cap{}",
                c.map(|c| format!(" (reported cost ${c:.5})"))
                    .unwrap_or_default()
            ),
        }
    }
}

/// The program to start: `KANBAN_KIT_CLAUDE` (tests) or `claude`.
pub fn claude_binary() -> PathBuf {
    std::env::var_os("KANBAN_KIT_CLAUDE")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("claude"))
}

/// A folder outside every project for the child to start in.
fn neutral_dir() -> PathBuf {
    let d = std::env::temp_dir().join("kanban-kit-work");
    let _ = std::fs::create_dir_all(&d);
    d
}

/// The program to start for Antigravity: `KANBAN_KIT_AGY` (tests) or `agy`.
pub fn agy_binary() -> PathBuf {
    std::env::var_os("KANBAN_KIT_AGY")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("agy"))
}

/// The model-runner binary for the chosen harness (`claude` or `agy`).
pub fn binary_for(harness: crate::paths::Harness) -> PathBuf {
    match harness {
        crate::paths::Harness::Claude => claude_binary(),
        crate::paths::Harness::Antigravity => agy_binary(),
    }
}

/// Pick a valid `agy --model` id from `agy models` output for an alias (`haiku`/`flash_lite`, etc.).
fn pick_agy_model(alias: &str, models_output: &str) -> Option<String> {
    let ids: Vec<&str> = models_output
        .lines()
        .filter_map(|l| l.split_whitespace().next())
        .filter(|id| !id.is_empty() && id.contains('-'))
        .collect();
    if let Some(&exact) = ids.iter().find(|id| id.eq_ignore_ascii_case(alias)) {
        return Some(exact.to_string());
    }
    let find_first = |preds: &[fn(&str) -> bool]| -> Option<String> {
        for pred in preds {
            if let Some(&id) = ids.iter().find(|id| pred(&id.to_ascii_lowercase())) {
                return Some(id.to_string());
            }
        }
        None
    };
    match alias {
        "haiku" | "flash_lite" => find_first(&[
            |s| s.contains("flash-lite") || s.contains("flash_lite"),
            |s| s.starts_with("gemini-") && s.ends_with("-low") && !s.contains("carbon"),
            |s| s.ends_with("-low"),
        ]),
        "sonnet" | "flash" => find_first(&[
            |s| s.contains("flash") && !s.contains("lite"),
            |s| s.starts_with("gemini-") && s.ends_with("-medium") && !s.contains("carbon"),
            |s| s.ends_with("-medium"),
        ]),
        "opus" | "pro" => find_first(&[
            |s| s.contains("pro") && !s.contains("orchestrator"),
            |s| s.starts_with("gemini-") && s.ends_with("-high"),
            |s| s.ends_with("-high"),
        ]),
        other => Some(other.to_string()),
    }
}

/// Resolve an alias to a model id supported by `binary` via `<binary> models`, or `None` to use default.
fn resolve_agy_model(binary: &std::path::Path, model: &str) -> Option<String> {
    let is_alias = matches!(
        model,
        "haiku" | "flash_lite" | "sonnet" | "flash" | "opus" | "pro"
    );
    if !is_alias {
        return Some(model.to_string());
    }
    let out = Command::new(binary)
        .arg("models")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    pick_agy_model(model, &String::from_utf8_lossy(&out.stdout))
}

/// The exact argument list for `harness` (`claude -p` or `agy`), without the `-p=...` prompt on `agy`.
pub fn args_for(harness: crate::paths::Harness, c: &Call) -> Vec<String> {
    match harness {
        crate::paths::Harness::Claude => args(c),
        crate::paths::Harness::Antigravity => {
            let mut v = vec![
                "--output-format".into(),
                "json".into(),
                "--json-schema".into(),
                c.schema.to_string(),
                "--disable-slash-commands".into(),
                "--print-timeout".into(),
                format!("{}s", c.timeout_secs),
            ];
            if let Some(m) = resolve_agy_model(&c.binary, c.model) {
                v.push("--model".into());
                v.push(m);
            }
            v
        }
    }
}

/// Runs one model call using the chosen harness (`claude -p` or `agy -p=...`).
pub fn call_for(harness: crate::paths::Harness, c: &Call) -> Result<Reply, CallError> {
    if harness == crate::paths::Harness::Claude {
        return call(c);
    }
    let prompt = format!("{}\n\n---\n\n{}", c.instructions, c.stdin);
    let mut cmd = Command::new(&c.binary);
    cmd.args(args_for(harness, c))
        .arg(format!("-p={prompt}"))
        .current_dir(neutral_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| CallError::Failed(format!("could not start {}: {e}", c.binary.display())))?;
    let drain = |mut r: Box<dyn std::io::Read + Send>| {
        std::thread::spawn(move || {
            let mut kept = Vec::new();
            let mut over = false;
            let mut buf = [0u8; 16 * 1024];
            loop {
                match r.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if kept.len() < MAX_OUTPUT {
                            let take = n.min(MAX_OUTPUT - kept.len());
                            kept.extend_from_slice(&buf[..take]);
                            over |= take < n;
                        } else {
                            over = true;
                        }
                    }
                }
            }
            (kept, over)
        })
    };
    let out_t = drain(Box::new(child.stdout.take().expect("piped")));
    let err_t = drain(Box::new(child.stderr.take().expect("piped")));
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {}
            Err(e) => return Err(CallError::Failed(e.to_string())),
        }
        if start.elapsed() > Duration::from_secs(c.timeout_secs) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(CallError::Failed(format!(
                "timed out after {} s",
                c.timeout_secs
            )));
        }
        std::thread::sleep(Duration::from_millis(15));
    };
    let (out_bytes, out_over) = out_t.join().unwrap_or_default();
    let (err_bytes, _) = err_t.join().unwrap_or_default();
    let stdout = String::from_utf8_lossy(&out_bytes).into_owned();
    let stderr = String::from_utf8_lossy(&err_bytes).into_owned();
    if out_over && status.success() {
        return Err(CallError::Malformed(format!(
            "the program printed more than {} MB",
            MAX_OUTPUT / (1024 * 1024)
        )));
    }
    if !status.success() {
        let line = stderr
            .lines()
            .find(|l| !l.trim().is_empty())
            .or_else(|| stdout.lines().find(|l| !l.trim().is_empty()))
            .unwrap_or("no message");
        return Err(CallError::Failed(format!(
            "exit {}: {}",
            status.code().unwrap_or(-1),
            line.trim()
        )));
    }
    parse_agy_envelope(&stdout)
}

/// Read what `agy -p --output-format json` printed (envelope or direct structured JSON).
pub fn parse_agy_envelope(text: &str) -> Result<Reply, CallError> {
    if text.trim().is_empty() {
        return Err(CallError::Malformed("the program printed nothing".into()));
    }
    // Try standard Claude-like envelope first; fall back to direct JSON object/array from agy.
    if let Ok(r) = parse_envelope(text) {
        return Ok(r);
    }
    let v: Value = serde_json::from_str(text.trim())
        .map_err(|e| CallError::Malformed(format!("not JSON ({e})")))?;
    if v.get("is_error").and_then(Value::as_bool).unwrap_or(false)
        || v.get("status").and_then(Value::as_str) == Some("ERROR")
    {
        let msg = v
            .get("error")
            .or_else(|| v.get("result"))
            .and_then(Value::as_str)
            .unwrap_or("error");
        return Err(CallError::Failed(
            msg.lines().next().unwrap_or("error").into(),
        ));
    }
    let value = v
        .get("structured_output")
        .or_else(|| v.get("response"))
        .or_else(|| v.get("output"))
        .or_else(|| v.get("content"))
        .and_then(|x| {
            if x.is_object() || x.is_array() {
                Some(x.clone())
            } else {
                x.as_str()
                    .and_then(|s| serde_json::from_str::<Value>(s).ok())
            }
        })
        .unwrap_or(v);
    Ok(Reply {
        value,
        cost_usd: None,
    })
}

/// The exact argument list (also what tests and `jobs show` display).
pub fn args(c: &Call) -> Vec<String> {
    let mut v: Vec<String> = vec![
        "-p".into(),
        "--safe-mode".into(),
        "--tools".into(),
        String::new(),
        "--strict-mcp-config".into(),
        "--mcp-config".into(),
        r#"{"mcpServers":{}}"#.into(),
        "--no-session-persistence".into(),
        "--model".into(),
        c.model.into(),
        "--output-format".into(),
        "json".into(),
        "--json-schema".into(),
        c.schema.to_string(),
        "--max-turns".into(),
        "1".into(),
        "--max-budget-usd".into(),
        format!("{:.5}", c.max_budget_usd),
        "--system-prompt".into(),
        c.instructions.into(),
    ];
    // keep the order stable for readers
    v.shrink_to_fit();
    v
}

/// The most output of one model call the kit keeps (the answer is a small JSON object).
const MAX_OUTPUT: usize = 4 * 1024 * 1024;

/// Runs one model call and returns its answer, or why it failed.
pub fn call(c: &Call) -> Result<Reply, CallError> {
    let mut cmd = Command::new(&c.binary);
    cmd.args(args(c))
        .current_dir(neutral_dir())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| CallError::Failed(format!("could not start {}: {e}", c.binary.display())))?;
    // write the data on a thread so a child that does not read cannot block us
    let mut stdin = child.stdin.take().expect("piped");
    let data = c.stdin.as_bytes().to_vec();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(&data);
    });
    // read both streams while the child runs, so output bigger than a pipe cannot make it wait
    // for us while we wait for it; what is read is capped, the rest is thrown away
    let drain = |mut r: Box<dyn std::io::Read + Send>| {
        std::thread::spawn(move || {
            let mut kept = Vec::new();
            let mut over = false;
            let mut buf = [0u8; 16 * 1024];
            loop {
                match r.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if kept.len() < MAX_OUTPUT {
                            let take = n.min(MAX_OUTPUT - kept.len());
                            kept.extend_from_slice(&buf[..take]);
                            over |= take < n;
                        } else {
                            over = true;
                        }
                    }
                }
            }
            (kept, over)
        })
    };
    let out_t = drain(Box::new(child.stdout.take().expect("piped")));
    let err_t = drain(Box::new(child.stderr.take().expect("piped")));
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {}
            Err(e) => return Err(CallError::Failed(e.to_string())),
        }
        if start.elapsed() > Duration::from_secs(c.timeout_secs) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(CallError::Failed(format!(
                "timed out after {} s",
                c.timeout_secs
            )));
        }
        std::thread::sleep(Duration::from_millis(15));
    };
    let _ = writer.join();
    let (out_bytes, out_over) = out_t.join().unwrap_or_default();
    let (err_bytes, _) = err_t.join().unwrap_or_default();
    let stdout = String::from_utf8_lossy(&out_bytes).into_owned();
    let stderr = String::from_utf8_lossy(&err_bytes).into_owned();
    if out_over && status.success() {
        return Err(CallError::Malformed(format!(
            "the program printed more than {} MB",
            MAX_OUTPUT / (1024 * 1024)
        )));
    }
    if !status.success() {
        let line = stderr
            .lines()
            .find(|l| !l.trim().is_empty())
            .or_else(|| stdout.lines().find(|l| !l.trim().is_empty()))
            .unwrap_or("no message");
        return Err(CallError::Failed(format!(
            "exit {}: {}",
            status.code().unwrap_or(-1),
            line.trim()
        )));
    }
    parse_envelope(&stdout)
}

/// Read what `claude -p --output-format json` printed.
pub fn parse_envelope(text: &str) -> Result<Reply, CallError> {
    if text.trim().is_empty() {
        return Err(CallError::Malformed("the program printed nothing".into()));
    }
    let v: Value = serde_json::from_str(text.trim())
        .map_err(|e| CallError::Malformed(format!("not JSON ({e})")))?;
    // a usable cost is a non-negative number (or a string holding one); anything else is unknown
    let cost = v
        .get("total_cost_usd")
        .and_then(|c| {
            c.as_f64()
                .or_else(|| c.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
        })
        .filter(|c| c.is_finite() && *c >= 0.0);
    let subtype = v.get("subtype").and_then(Value::as_str).unwrap_or("");
    if subtype == "error_max_budget_usd" {
        return Err(CallError::BudgetStop(cost));
    }
    if v.get("is_error").and_then(Value::as_bool).unwrap_or(false)
        || (!subtype.is_empty() && subtype != "success")
    {
        let msg = v.get("result").and_then(Value::as_str).unwrap_or(subtype);
        let mut first = msg.lines().next().unwrap_or("error").to_string();
        if !subtype.is_empty() && subtype != "success" && !first.contains(subtype) {
            first = format!("{first} ({subtype})");
        }
        return Err(match cost {
            Some(c) if c > 0.0 => CallError::Billed(first, c),
            _ => CallError::Failed(first),
        });
    }
    let value = match v.get("structured_output") {
        Some(s) if s.is_object() || s.is_array() => s.clone(),
        _ => v
            .get("result")
            .and_then(Value::as_str)
            .and_then(|s| serde_json::from_str::<Value>(s).ok())
            .ok_or_else(|| CallError::Malformed("no structured answer in the output".into()))?,
    };
    Ok(Reply {
        value,
        cost_usd: cost,
    })
}

/// Keeps a run, and a day, inside their caps. The kit enforces this itself: the caps of the
/// model program only stop a call after it has run (a test with a $0.0001 cap spent $0.00031).
pub struct Budgeter {
    /// The most this run may spend, in US dollars.
    per_run: f64,
    /// The most the day may spend, this run included, in US dollars.
    per_day: f64,
    /// What this run has spent so far, in US dollars.
    spent_run: f64,
    /// What the day had spent before this run started, in US dollars.
    spent_day_before: f64,
    /// How many calls reported no cost and were counted by estimate.
    pub unknown_costs: u32,
}

impl Budgeter {
    /// A budget for one run, given what the day has already spent.
    pub fn new(b: &Budget, spent_today_before: f64) -> Budgeter {
        Budgeter {
            per_run: b.per_run_usd,
            per_day: b.per_day_usd,
            spent_run: 0.0,
            spent_day_before: spent_today_before,
            unknown_costs: 0,
        }
    }
    /// Money left for the next call, or None when a cap is reached (do not call).
    pub fn next_cap(&self) -> Option<f64> {
        let left = (self.per_run - self.spent_run)
            .min(self.per_day - self.spent_day_before - self.spent_run);
        (left > 1e-9).then_some(left)
    }
    /// What a call with `input_chars` of input is counted at when its cost is not reported.
    pub fn estimate(input_chars: usize) -> f64 {
        // about 3 characters a token, priced at $5 per million tokens in, plus a margin for the
        // fixed overhead of a call (system prompt, the answer): until a real run has measured
        // it, a call counts as at least $0.004
        (input_chars as f64 / 3.0) * 5e-6 + 0.004
    }
    /// Money left for a call with this much input, or why it must not start: the model
    /// program's own cap only stops a call after it ran, so a call whose estimate is above what
    /// is left is not started.
    pub fn cap_for(&self, input_chars: usize) -> std::result::Result<f64, String> {
        let left = self.next_cap().ok_or_else(|| self.stop_reason())?;
        let est = Budgeter::estimate(input_chars);
        if est > left {
            return Err(format!(
                "the next call is estimated at ${est:.4} and only ${left:.4} is left under the {} cap (${:.4} spent in this run, ${:.4} today)",
                if self.per_run - self.spent_run <= self.per_day - self.spent_day_before - self.spent_run {
                    "per-run"
                } else {
                    "per-day"
                },
                self.spent_run,
                self.spent_day_before + self.spent_run
            ));
        }
        Ok(left)
    }
    /// Which cap stops the run and the figures behind it, for the message.
    pub fn stop_reason(&self) -> String {
        if self.per_run - self.spent_run <= 1e-9 {
            format!(
                "per-run budget (${:.4} spent in this run, the cap is ${:.4})",
                self.spent_run, self.per_run
            )
        } else {
            format!(
                "per-day budget (${:.4} spent today including this run, the cap is ${:.4}: `kanban-kit jobs budget ID --per-day USD` changes it)",
                self.spent_day_before + self.spent_run,
                self.per_day
            )
        }
    }
    /// Add what a call cost. When the program did not say, use a cautious estimate from the
    /// size of the input and count it as unknown.
    pub fn add(&mut self, reported: Option<f64>, input_chars: usize) -> f64 {
        let cost = match reported {
            Some(c) => c,
            None => {
                self.unknown_costs += 1;
                Budgeter::estimate(input_chars)
            }
        };
        self.spent_run += cost;
        cost
    }
    /// What this run has spent so far, in US dollars.
    pub fn spent_run(&self) -> f64 {
        self.spent_run
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn envelope_with_structured_output() {
        let r = parse_envelope(r#"{"type":"result","subtype":"success","is_error":false,"total_cost_usd":0.0003,"structured_output":{"word":"apple"},"result":"{\"word\":\"apple\"}"}"#).unwrap();
        assert_eq!(r.value, json!({"word":"apple"}));
        assert_eq!(r.cost_usd, Some(0.0003));
    }

    #[test]
    fn envelope_falls_back_to_the_result_text() {
        let r = parse_envelope(r#"{"subtype":"success","is_error":false,"result":"{\"a\":1}"}"#)
            .unwrap();
        assert_eq!(r.value, json!({"a":1}));
        assert_eq!(r.cost_usd, None);
    }

    #[test]
    fn bad_envelopes_are_refused() {
        assert!(matches!(parse_envelope(""), Err(CallError::Malformed(_))));
        assert!(matches!(
            parse_envelope(r#"{"result": {"#),
            Err(CallError::Malformed(_))
        ));
        assert!(matches!(
            parse_envelope(r#"{"subtype":"success","is_error":false,"result":"not json"}"#),
            Err(CallError::Malformed(_))
        ));
        assert!(matches!(
            parse_envelope(r#"{"subtype":"error_max_budget_usd","total_cost_usd":0.00031}"#),
            Err(CallError::BudgetStop(Some(_)))
        ));
        assert!(matches!(
            parse_envelope(
                r#"{"subtype":"error_during_execution","is_error":true,"result":"credit balance too low"}"#
            ),
            Err(CallError::Failed(_))
        ));
    }

    #[test]
    fn arguments_disable_every_capability_and_keep_data_off_argv() {
        let schema = json!({"type":"object"});
        let c = Call {
            binary: "claude".into(),
            model: "haiku",
            instructions: "Extract.",
            schema: &schema,
            stdin: "SECRET-DATA-IN-STDIN",
            max_budget_usd: 0.02,
            timeout_secs: 5,
        };
        let a = args(&c);
        let has = |f: &str| a.iter().any(|x| x == f);
        assert!(
            has("-p")
                && has("--safe-mode")
                && has("--strict-mcp-config")
                && has("--no-session-persistence")
        );
        let i = a.iter().position(|x| x == "--tools").unwrap();
        assert_eq!(a[i + 1], "");
        let i = a.iter().position(|x| x == "--max-turns").unwrap();
        assert_eq!(a[i + 1], "1");
        assert!(a.iter().any(|x| x == "--json-schema"));
        assert!(a.iter().any(|x| x == "0.02000"));
        assert!(!a.iter().any(|x| x.contains("SECRET-DATA")));
        assert!(!a
            .iter()
            .any(|x| x == "--allowedTools" || x == "--dangerously-skip-permissions"));
    }

    #[test]
    fn budgeter_stops_before_a_call_that_would_pass_a_cap() {
        let b = Budget {
            per_run_usd: 0.010,
            per_day_usd: 0.012,
        };
        let mut g = Budgeter::new(&b, 0.0);
        assert!((g.next_cap().unwrap() - 0.010).abs() < 1e-9);
        g.add(Some(0.006), 100);
        assert!((g.next_cap().unwrap() - 0.004).abs() < 1e-9);
        g.add(Some(0.004), 100);
        assert!(g.next_cap().is_none());
        assert!(g.stop_reason().starts_with("per-run budget"));
        // the day's earlier spending counts
        let g = Budgeter::new(&b, 0.012);
        assert!(g.next_cap().is_none());
        assert!(g.stop_reason().starts_with("per-day budget"));
    }

    #[test]
    fn calls_with_no_reported_cost_stop_a_small_cap_after_a_few_calls() {
        let b = Budget {
            per_run_usd: 0.010,
            ..Budget::default()
        };
        let mut g = Budgeter::new(&b, 0.0);
        let mut calls = 0;
        while g.next_cap().is_some() && calls < 10 {
            g.add(None, 600);
            calls += 1;
        }
        assert!(calls <= 3, "{calls} calls fit under a $0.010 cap");
    }

    #[test]
    fn an_error_envelope_keeps_the_cost_it_reports() {
        let e = parse_envelope(
            r#"{"subtype":"error_max_turns","is_error":true,"total_cost_usd":0.03,"result":"ran out of turns"}"#,
        )
        .unwrap_err();
        match e {
            CallError::Billed(m, c) => {
                assert_eq!(c, 0.03);
                assert!(m.contains("error_max_turns"), "{m}");
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            parse_envelope(r#"{"is_error":true,"result":"x"}"#).unwrap_err(),
            CallError::Failed(_)
        ));
    }

    #[test]
    fn a_call_is_not_started_when_its_estimate_is_above_what_is_left() {
        let b = Budget {
            per_run_usd: 0.05,
            per_day_usd: 0.25,
        };
        let g = Budgeter::new(&b, 0.0);
        assert!(g.cap_for(1_000).is_ok());
        // 200,000 characters are about $0.34 of input: more than the whole run may spend
        let why = g.cap_for(200_000).unwrap_err();
        assert!(why.contains("estimated"), "{why}");
    }

    #[test]
    fn unknown_cost_is_estimated_and_counted() {
        let b = Budget::default();
        let mut g = Budgeter::new(&b, 0.0);
        let c = g.add(None, 30_000);
        assert!(c > 0.0);
        assert_eq!(g.unknown_costs, 1);
    }

    #[test]
    fn antigravity_args_pick_models_dynamically_and_parse_structured_output() {
        let sample_models = "\
gemini-4-neon-medium          Gemini Neon (Medium)\n\
gemini-4-carbon-high          Gemini Carbon (High)\n\
gemini-4-hydrogen-low         Gemini Hydrogen (Low)\n";
        assert_eq!(
            pick_agy_model("flash_lite", sample_models).as_deref(),
            Some("gemini-4-hydrogen-low")
        );
        assert_eq!(
            pick_agy_model("flash", sample_models).as_deref(),
            Some("gemini-4-neon-medium")
        );
        assert_eq!(
            pick_agy_model("pro", sample_models).as_deref(),
            Some("gemini-4-carbon-high")
        );
        assert_eq!(pick_agy_model("flash_lite", ""), None);

        let schema = json!({"type": "object", "properties": {"ok": {"type": "boolean"}}});
        let c = Call {
            binary: PathBuf::from("/nonexistent/agy"),
            model: "flash_lite",
            instructions: "check",
            schema: &schema,
            stdin: "{}",
            max_budget_usd: 0.05,
            timeout_secs: 25,
        };
        let a = args_for(crate::paths::Harness::Antigravity, &c);
        assert!(!a.iter().any(|x| x == "-p"), "prompt is passed via -p=...");
        assert!(
            !a.iter().any(|x| x == "--model"),
            "unresolved alias omits --model so agy uses its default"
        );

        // agy returns status=SUCCESS + structured_output even when response has multiple JSON lines
        let ok = parse_agy_envelope(
            r#"{"status":"SUCCESS","response":"{\"ok\":false}\n{\"ok\":false}\n","structured_output":{"ok":false,"reason":"finish it"}}"#,
        )
        .unwrap();
        assert_eq!(ok.value["ok"], json!(false));
        assert_eq!(ok.value["reason"], json!("finish it"));

        // agy returns status=ERROR on model/invocation failure
        let err = parse_agy_envelope(r#"{"status":"ERROR","error":"bad model"}"#).unwrap_err();
        assert!(matches!(err, CallError::Failed(m) if m == "bad model"));
    }
}
