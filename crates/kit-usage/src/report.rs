//! Totals from the index: per project, session, agent, subagent type, model and day.
//! Cost comes from `cost-state`; without one it falls back to a dated price table and is marked estimated.

use crate::index::{Entry, Index};
use crate::transcript::ModelTotals;
use serde::Serialize;
use std::collections::BTreeMap;

/// Price per million tokens, valid from `from` (YYYY-MM-DD) on. Matched by model-name prefix.
pub struct Price {
    /// Model-name prefix this row prices; the longest matching prefix wins.
    pub prefix: &'static str,
    /// Sort key for rows of one prefix: the latest from on or before the day wins.
    pub from: &'static str,
    /// Price of input tokens, in USD per million.
    pub input: f64,
    /// Price of output tokens, in USD per million.
    pub output: f64,
    /// Price of tokens read from the cache, in USD per million.
    pub cache_read: f64,
    /// Price of 5-minute cache writes, in USD per million.
    pub cache_write_5m: f64,
    /// Price of 1-hour cache writes, in USD per million.
    pub cache_write_1h: f64,
}

/// Rates used only when a session has no cost-state. They are an estimate and say so.
///
/// Source: https://platform.claude.com/docs/en/about-claude/pricing, read on 2026-12-14 (the page
/// shows no date of its own). USD per million tokens, standard (not batch, not fast mode) rates.
/// - The longest matching model prefix wins, so `claude-sonnet-5-5` beats `claude-sonnet`.
/// - Haiku 5.5 is tiered by prompt length: the table holds the rate for prompts up to 100,000 tokens;
///   a request above that pays 5x as much, which the per-model totals cannot show, so such a session
///   is estimated low (a session with a cost-state record is exact and does not use this table).
/// - The `from` dates below are not valid-from dates read from the page (it shows none): they only order
///   rows of one model, so do not read them as the day a price began.
/// - `claude-opus-4-20250514` style names (Opus 4 and 4.1) cost $15 / $75.
pub const PRICES: &[Price] = &[
    Price {
        prefix: "claude-opus-4-1",
        from: "2024-01-01",
        input: 15.0,
        output: 75.0,
        cache_read: 1.5,
        cache_write_5m: 18.75,
        cache_write_1h: 30.0,
    },
    Price {
        prefix: "claude-opus-4-0",
        from: "2024-01-01",
        input: 15.0,
        output: 75.0,
        cache_read: 1.5,
        cache_write_5m: 18.75,
        cache_write_1h: 30.0,
    },
    Price {
        prefix: "claude-opus-4-2025",
        from: "2024-01-01",
        input: 15.0,
        output: 75.0,
        cache_read: 1.5,
        cache_write_5m: 18.75,
        cache_write_1h: 30.0,
    },
    Price {
        prefix: "claude-opus",
        from: "2024-01-01",
        input: 5.0,
        output: 25.0,
        cache_read: 0.5,
        cache_write_5m: 6.25,
        cache_write_1h: 10.0,
    },
    Price {
        prefix: "claude-opus-5-5",
        from: "2026-01-01",
        input: 4.0,
        output: 20.0,
        cache_read: 0.2,
        cache_write_5m: 5.0,
        cache_write_1h: 8.0,
    },
    Price {
        prefix: "claude-sonnet",
        from: "2024-01-01",
        input: 3.0,
        output: 15.0,
        cache_read: 0.3,
        cache_write_5m: 3.75,
        cache_write_1h: 6.0,
    },
    Price {
        prefix: "claude-sonnet-5",
        from: "2026-01-01",
        input: 2.0,
        output: 10.0,
        cache_read: 0.2,
        cache_write_5m: 2.5,
        cache_write_1h: 4.0,
    },
    Price {
        prefix: "claude-sonnet-5-5",
        from: "2026-01-01",
        input: 2.0,
        output: 10.0,
        cache_read: 0.1,
        cache_write_5m: 2.5,
        cache_write_1h: 4.0,
    },
    Price {
        prefix: "claude-haiku",
        from: "2024-01-01",
        input: 1.0,
        output: 5.0,
        cache_read: 0.1,
        cache_write_5m: 1.25,
        cache_write_1h: 2.0,
    },
    Price {
        prefix: "claude-haiku-5",
        from: "2026-01-01",
        input: 0.1,
        output: 0.5,
        cache_read: 0.01,
        cache_write_5m: 0.125,
        cache_write_1h: 0.2,
    },
];

/// The newest price row of the model's longest matching prefix that is valid on `day`
/// (`YYYY-MM-DD`). None when the model is unknown or no row is valid yet on that day: such a
/// session is "not priced", never priced with a rate that did not exist.
pub fn price_for_in<'a>(table: &'a [Price], model: &str, day: &str) -> Option<&'a Price> {
    // a day that is not a date (`check date`, a clock gone wrong) has no price
    if !day.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let longest = table
        .iter()
        .filter(|p| model.starts_with(p.prefix))
        .map(|p| p.prefix.len())
        .max()?;
    let mut rows: Vec<&Price> = table
        .iter()
        .filter(|p| model.starts_with(p.prefix) && p.prefix.len() == longest)
        .collect();
    rows.sort_by_key(|p| p.from);
    rows.iter().rev().find(|p| p.from <= day).copied()
}

/// Gemini API standard paid-tier rates for Antigravity / Gemini models (USD per million tokens).
///
/// Source: https://ai.google.dev/gemini-api/docs/pricing, read on 2026-12-19.
/// - Gemini 4 models (Carbon, Neon, Hydrogen): 95% cache read discount, 1.25x cache write.
/// - Gemini 3.7/3.8 Flash introductory rates ($0.75/$3.75) transition to $1.50/$7.50 on 2027-01-01.
/// - Tiered context models (e.g. Gemini 3.1 Pro) hold the standard rate up to 200K tokens.
pub const GEMINI_PRICES: &[Price] = &[
    Price {
        prefix: "gemini-4-carbon",
        from: "2026-01-01",
        input: 4.0,
        output: 20.0,
        cache_read: 0.2,
        cache_write_5m: 5.0,
        cache_write_1h: 5.0,
    },
    Price {
        prefix: "gemini-4-neon",
        from: "2026-01-01",
        input: 3.0,
        output: 15.0,
        cache_read: 0.15,
        cache_write_5m: 3.75,
        cache_write_1h: 3.75,
    },
    Price {
        prefix: "gemini-4-hydrogen",
        from: "2026-01-01",
        input: 1.5,
        output: 7.5,
        cache_read: 0.075,
        cache_write_5m: 1.875,
        cache_write_1h: 1.875,
    },
    Price {
        prefix: "gemini-3.8-flash",
        from: "2026-01-01",
        input: 0.75,
        output: 3.75,
        cache_read: 0.075,
        cache_write_5m: 0.0,
        cache_write_1h: 0.0,
    },
    Price {
        prefix: "gemini-3.8-flash",
        from: "2027-01-01",
        input: 1.5,
        output: 7.5,
        cache_read: 0.15,
        cache_write_5m: 0.0,
        cache_write_1h: 0.0,
    },
    Price {
        prefix: "gemini-3.7-flash",
        from: "2026-01-01",
        input: 0.75,
        output: 3.75,
        cache_read: 0.075,
        cache_write_5m: 0.0,
        cache_write_1h: 0.0,
    },
    Price {
        prefix: "gemini-3.7-flash",
        from: "2027-01-01",
        input: 1.5,
        output: 7.5,
        cache_read: 0.15,
        cache_write_5m: 0.0,
        cache_write_1h: 0.0,
    },
    Price {
        prefix: "gemini-3.5-flash-lite",
        from: "2025-01-01",
        input: 0.3,
        output: 2.5,
        cache_read: 0.03,
        cache_write_5m: 0.0,
        cache_write_1h: 0.0,
    },
    Price {
        prefix: "gemini-3.5-flash",
        from: "2025-01-01",
        input: 1.5,
        output: 9.0,
        cache_read: 0.15,
        cache_write_5m: 0.0,
        cache_write_1h: 0.0,
    },
    Price {
        prefix: "gemini-3.1-pro",
        from: "2025-01-01",
        input: 2.0,
        output: 12.0,
        cache_read: 0.2,
        cache_write_5m: 0.0,
        cache_write_1h: 0.0,
    },
    Price {
        prefix: "gemini-3.1-flash-lite",
        from: "2025-01-01",
        input: 0.25,
        output: 1.5,
        cache_read: 0.025,
        cache_write_5m: 0.0,
        cache_write_1h: 0.0,
    },
    Price {
        prefix: "gemini-2.5-pro",
        from: "2025-01-01",
        input: 1.25,
        output: 10.0,
        cache_read: 0.125,
        cache_write_5m: 0.0,
        cache_write_1h: 0.0,
    },
    Price {
        prefix: "gemini-2.5-flash-lite",
        from: "2025-01-01",
        input: 0.1,
        output: 0.4,
        cache_read: 0.01,
        cache_write_5m: 0.0,
        cache_write_1h: 0.0,
    },
    Price {
        prefix: "gemini-2.5-flash",
        from: "2025-01-01",
        input: 0.3,
        output: 2.5,
        cache_read: 0.03,
        cache_write_5m: 0.0,
        cache_write_1h: 0.0,
    },
];

/// The price row for a model on a day (YYYY-MM-DD), or None when none matches.
pub fn price_for(model: &str, day: &str) -> Option<&'static Price> {
    price_for_in(PRICES, model, day).or_else(|| price_for_in(GEMINI_PRICES, model, day))
}

/// Where the rates of `PRICES` come from and the day they were read (shown with every estimate).
pub const PRICE_TABLE_URL: &str = "https://platform.claude.com/docs/en/about-claude/pricing";
/// The day the rates in PRICES were read, as YYYY-MM-DD.
pub const PRICE_TABLE_DATE: &str = "2026-12-14";
/// Where the rates of `GEMINI_PRICES` come from.
pub const GEMINI_PRICE_TABLE_URL: &str = "https://ai.google.dev/gemini-api/docs/pricing";
/// The day the rates in `GEMINI_PRICES` were read, as YYYY-MM-DD.
pub const GEMINI_PRICE_TABLE_DATE: &str = "2026-12-19";

/// Estimated cost in USD of a model's tokens on a day; None when it has no price.
pub fn estimate_usd(model: &str, day: &str, t: &ModelTotals) -> Option<f64> {
    let p = price_for(model, day)?;
    let m = 1_000_000.0;
    Some(
        (t.input as f64 * p.input
            + t.output as f64 * p.output
            + t.cache_read as f64 * p.cache_read
            + t.cache_write_5m as f64 * p.cache_write_5m
            + (t.cache_write_1h + t.cache_write_unsplit) as f64 * p.cache_write_1h)
            / m,
    )
}

/// What a screen prints for a session whose model is not in the price table (never 0).
pub const NOT_PRICED: &str = "not priced";

/// What a session cost, and where the number came from.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Cost {
    /// Why the number needs a word, when it does (a cost-state that went down).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<&'static str>,
    /// For an estimate: the price table used (its vendor page) and the day it was read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price_table: Option<&'static str>,
    /// The day the price table was read, for an estimate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price_table_date: Option<&'static str>,
    /// The cost in USD; None when it is not known (see source).
    pub usd: Option<f64>,
    /// "cost-state", "estimate" (price table), "pending" (a running session), "unknown" (no price) or "no-usage".
    pub source: &'static str,
}

/// One session as the usage sessions view shows it: tokens, cost and state.
#[derive(Debug, Clone, Serialize)]
pub struct SessionRow {
    /// Id of the main session.
    pub session_id: String,
    /// The folder under projects, an encoded path.
    pub project_dir: String,
    /// Working folder recorded in the transcript, if any.
    pub cwd: Option<String>,
    /// Timestamp of the first record, if any.
    pub first_ts: Option<String>,
    /// Timestamp of the last record, if any.
    pub last_ts: Option<String>,
    /// Claude Code version recorded in the transcript, if any.
    pub version: Option<String>,
    /// Models with usage in the main transcript, sorted; a row whose main is gone lists its subagents'.
    pub models: Vec<String>,
    /// The effort level used most often in the session, if recorded.
    pub effort: Option<String>,
    /// The main transcript plus its subagents.
    pub tokens: ModelTotals,
    /// The main transcript alone.
    pub tokens_main: ModelTotals,
    /// Tokens of the first request: the start context, measured. None when not recorded.
    pub start_tokens: Option<u64>,
    /// Cost in USD and its source: cost-state, estimate, pending, unknown or no-usage.
    pub cost: Cost,
    /// The main agent plus its subagent files.
    pub agents: usize,
    /// Lines of the main transcript that were not readable records.
    pub skipped_lines: u64,
    /// The last assistant turn was not an API error, not a call that never got its result, and not
    /// followed by a tool error, an interrupt or a failed hook (build decision 10). None while the
    /// session runs, when its last line is cut off, or when it has no assistant turn: not counted, not "failed".
    pub ended_cleanly: Option<bool>,
    /// The main transcript is gone; only its subagent files are left (cost-state included).
    pub orphan: bool,
    /// The session dates from a clock that was wrong (before 2000 or after tomorrow).
    pub date_suspect: bool,
    /// Models with real usage that the price table does not know. Without a cost-state the session
    /// then has no estimate at all ("not priced"); with one, its cost is exact and includes them.
    pub unpriced_models: usize,
    /// A model of this session has no price: Claude Code said so in its cost-state
    /// (`hasUnknownModelCost`), or the price table does not know it (`unpriced_models > 0`).
    pub has_unknown_model_cost: bool,
    /// When the session started: the cost-state's `startTime` (epoch ms) as a UTC timestamp, else
    /// the first record's timestamp, else None ("not recorded"). A start before 2000 or after
    /// tomorrow is flagged by `date_suspect`.
    pub started_at: Option<String>,
    /// None when the version did not record them (never shown as 0).
    pub lines_added: Option<u64>,
    /// Lines removed, as the version recorded them; None when not recorded.
    pub lines_removed: Option<u64>,
    /// How many times the context was compacted.
    pub compactions: u64,
    /// True when the transcript file was deleted.
    pub deleted: bool,
    /// True while the session is still being written.
    pub running: bool,
    /// True when the session ran in a temporary or scratch folder.
    pub sandbox: bool,
    /// The session's name (set by the user or the app, else the one Claude Code made up); None
    /// when the transcript has none. A session whose main transcript is gone has none.
    pub title: Option<String>,
}

/// All models of one main transcript, added together.
fn main_total(e: &Entry) -> ModelTotals {
    let mut t = ModelTotals::default();
    for m in e.agg.models.values() {
        t.add(m);
    }
    t
}

/// The cost of one main transcript: the cost-state record when there is one, else the price table
/// over the main transcript and its subagents (the cost-state already includes the subagents).
fn session_cost(main: &Entry, subs: &[&Entry], running: bool) -> Cost {
    let a = &main.agg;
    if running {
        return Cost {
            note: Some("the session is still running: its cost is not final yet"),
            price_table: None,
            price_table_date: None,
            usd: None,
            source: "pending",
        };
    }
    if a.cost.is_some() {
        return Cost {
            note: a
                .cost_decreased
                .then_some("the cost-state went down; the last record is used"),
            price_table: None,
            price_table_date: None,
            usd: a.own_cost_usd(),
            source: "cost-state",
        };
    }
    let files = || std::iter::once(main).chain(subs.iter().copied());
    // no cost-state and nothing written: there is nothing to price (never a bare $0)
    if files().all(|e| e.agg.models.values().all(|t| t.total() == 0)) {
        return Cost {
            note: None,
            price_table: None,
            price_table_date: None,
            usd: None,
            source: "no-usage",
        };
    }
    let est = estimate_files(files());
    Cost {
        note: (est.is_none()).then_some("a model has no price in the table for its day"),
        price_table: est.map(|_| PRICE_TABLE_URL),
        price_table_date: est.map(|_| PRICE_TABLE_DATE),
        usd: est,
        source: if est.is_some() { "estimate" } else { "unknown" },
    }
}

/// A model that wrote nothing (`<synthetic>` placeholders, zero usage) has no price and needs none.
fn skip_unpriced(m: &str, t: &ModelTotals) -> bool {
    m == "<synthetic>" || t.total() == 0
}

/// Price-table estimate over some transcripts; None once a model with real usage has no price.
fn estimate_files<'a>(files: impl Iterator<Item = &'a Entry>) -> Option<f64> {
    let mut sum = Some(0.0);
    estimate_all(files, |d, m, t| {
        sum = match (sum, estimate_usd(m, d, t)) {
            (Some(a), Some(b)) => Some(a + b),
            _ => None,
        };
    });
    sum
}

/// Did the session end cleanly (build decision 10)? None while it runs, when its last line is cut
/// off, or when it has no assistant turn. The one rule for `usage sessions` and `usage insights`.
pub(crate) fn ended_cleanly(e: &Entry, running: bool) -> Option<bool> {
    let a = &e.agg;
    (!running && a.had_assistant && e.size <= a.offset)
        .then_some(!a.pending_issue && a.open_tools.is_empty())
}

/// The session's start: `startTime` of its cost-state (epoch ms), else its first record.
fn session_start(a: &crate::transcript::SessionAgg) -> Option<String> {
    a.cost
        .as_ref()
        .and_then(|c| c.start_time_ms)
        .and_then(|ms| i64::try_from(ms).ok())
        .and_then(chrono::DateTime::<chrono::Utc>::from_timestamp_millis)
        .map(|t| t.format("%Y-%m-%dT%H:%M:%SZ").to_string())
        .or_else(|| a.first_ts.clone())
}

/// The earliest first timestamp among some transcript files.
fn first_ts_of(files: &[&Entry]) -> Option<String> {
    files.iter().filter_map(|f| f.agg.first_ts.clone()).min()
}

/// True when written to within window_s seconds before now_iso and not ended.
pub(crate) fn is_running(e: &Entry, now_iso: &str, window_s: i64) -> bool {
    !e.deleted
        && !e.agg.ends_with_cost_state
        && e.agg
            .last_ts
            .as_deref()
            .is_some_and(|l| secs_between(l, now_iso).is_some_and(|d| d >= 0 && d <= window_s))
}

/// One row per main transcript (and per subagent folder whose main transcript is gone), newest first.
/// A session is running when its last record is not older than `window_s` seconds before `now_iso`
/// and it did not end with a cost-state (the clock is a parameter so tests need no real time).
pub fn sessions(idx: &Index, now_iso: &str, window_s: i64) -> Vec<SessionRow> {
    let mut agents: BTreeMap<&str, usize> = BTreeMap::new();
    let mut sub_tokens: BTreeMap<&str, ModelTotals> = BTreeMap::new();
    let mut sub_files: BTreeMap<&str, Vec<&Entry>> = BTreeMap::new();
    for e in idx.files.values().filter(|e| e.agg.is_subagent) {
        if let Some(p) = &e.parent_session {
            sub_files.entry(p.as_str()).or_default().push(e);
            *agents.entry(p.as_str()).or_default() += 1;
            sub_tokens
                .entry(p.as_str())
                .or_default()
                .add(&main_total(e));
        }
    }
    let mut rows = Vec::new();
    for e in idx.files.values().filter(|e| !e.agg.is_subagent) {
        let a = &e.agg;
        if a.session_id.is_empty() || a.offset == 0 {
            continue; // a file with nothing read (zero bytes, or unreadable): no session
        }
        let running = is_running(e, now_iso, window_s);
        let tokens_main = main_total(e);
        let mut tokens = tokens_main.clone();
        if let Some(sub) = sub_tokens.get(a.session_id.as_str()) {
            tokens.add(sub);
        }
        let cost = session_cost(
            e,
            sub_files.get(a.session_id.as_str()).map_or(&[][..], |v| v),
            running,
        );
        let lines = if running { None } else { a.cost.as_ref() };
        let effort = a
            .effort
            .iter()
            .max_by_key(|(_, n)| **n)
            .map(|(k, _)| k.clone());
        rows.push(SessionRow {
            session_id: a.session_id.clone(),
            project_dir: e.project_dir.clone(),
            cwd: a.cwd.clone(),
            first_ts: a.first_ts.clone(),
            last_ts: a.last_ts.clone(),
            version: a.version.clone(),
            models: a.models.keys().cloned().collect(),
            effort,
            tokens,
            tokens_main,
            start_tokens: a.start_tokens,
            cost,
            agents: 1 + agents.get(a.session_id.as_str()).copied().unwrap_or(0),
            lines_added: lines.and_then(|c| c.lines_added),
            lines_removed: lines.and_then(|c| c.lines_removed),
            compactions: a.compactions,
            deleted: e.deleted,
            running,
            sandbox: is_sandbox(a.cwd.as_deref()),
            title: a.display_title().map(str::to_string),
            skipped_lines: a.skipped_lines,
            ended_cleanly: ended_cleanly(e, running),
            orphan: false,
            date_suspect: session_start(a)
                .as_deref()
                .is_some_and(crate::transcript::date_is_suspect),
            has_unknown_model_cost: a.cost.as_ref().is_some_and(|c| c.has_unknown_model_cost),
            started_at: session_start(a),
            unpriced_models: {
                let mut set = std::collections::BTreeSet::new();
                for f in std::iter::once(e).chain(
                    sub_files
                        .get(a.session_id.as_str())
                        .into_iter()
                        .flatten()
                        .copied(),
                ) {
                    for (m, t) in &f.agg.models {
                        if !skip_unpriced(m, t) && price_for(m, "9999-12-31").is_none() {
                            set.insert(m.clone());
                        }
                    }
                }
                set.len()
            },
        });
    }
    // Subagent files whose main transcript is gone: one row per parent session, marked as deleted.
    let mains: std::collections::BTreeSet<&str> = idx
        .files
        .values()
        .filter(|e| !e.agg.is_subagent && e.agg.offset > 0)
        .map(|e| e.agg.session_id.as_str())
        .collect();
    for (parent, files) in &sub_files {
        if mains.contains(parent) {
            continue;
        }
        let first = files[0];
        let mut tokens = ModelTotals::default();
        for f in files {
            tokens.add(&main_total(f));
        }
        let orphan_running = files
            .iter()
            .any(|f| is_running(f, now_iso, window_s) && f.finished != Some(true));
        let first_ts = files.iter().filter_map(|f| f.agg.first_ts.clone()).min();
        let last_ts = files.iter().filter_map(|f| f.agg.last_ts.clone()).max();
        let mut models = std::collections::BTreeSet::new();
        for f in files {
            models.extend(f.agg.models.keys().cloned());
        }
        rows.push(SessionRow {
            session_id: parent.to_string(),
            project_dir: first.project_dir.clone(),
            cwd: first.agg.cwd.clone(),
            first_ts,
            last_ts,
            version: first.agg.version.clone(),
            models: models.into_iter().collect(),
            effort: None,
            tokens_main: ModelTotals::default(),
            tokens,
            start_tokens: None,
            cost: if orphan_running {
                Cost {
                    note: Some("the session is still running: its cost is not final yet"),
                    price_table: None,
                    price_table_date: None,
                    usd: None,
                    source: "pending",
                }
            } else {
                Cost {
                    note: Some("the main transcript was deleted: its cost-state is gone"),
                    price_table: None,
                    price_table_date: None,
                    usd: None,
                    source: "unknown",
                }
            },
            agents: files.len(),
            lines_added: None,
            lines_removed: None,
            compactions: 0,
            deleted: true,
            // a subagent still writing, and not marked finished, is running even without its main file
            running: orphan_running,
            sandbox: is_sandbox(first.agg.cwd.as_deref()),
            title: None,
            skipped_lines: 0,
            ended_cleanly: None,
            orphan: true,
            date_suspect: false,
            unpriced_models: 0,
            has_unknown_model_cost: false,
            started_at: first_ts_of(files),
        });
    }
    for r in rows.iter_mut() {
        r.has_unknown_model_cost |= r.unpriced_models > 0;
    }
    rows.sort_by(|x, y| y.last_ts.cmp(&x.last_ts));
    rows
}

/// Subagent transcripts whose main transcript is not in the index (it was deleted, or never copied).
pub fn orphan_subagents(idx: &Index) -> usize {
    let mains: std::collections::BTreeSet<&str> = idx
        .files
        .values()
        .filter(|e| !e.agg.is_subagent && e.agg.offset > 0)
        .map(|e| e.agg.session_id.as_str())
        .collect();
    idx.files
        .values()
        .filter(|e| {
            e.agg.is_subagent
                && e.parent_session
                    .as_deref()
                    .is_some_and(|p| !mains.contains(p))
        })
        .count()
}

/// A sandbox session ran in a throw-away place: the OS temp area or a Claude desktop scratch folder.
pub fn is_sandbox(cwd: Option<&str>) -> bool {
    let Some(c) = cwd else { return false };
    [
        "/tmp/",
        "/private/tmp/",
        "/var/folders/",
        "/private/var/folders/",
    ]
    .iter()
    .any(|p| c.starts_with(p))
        || c == "/tmp"
        || c.contains("/Library/Application Support/Claude/")
}

/// Seconds from `a` to `b` for `YYYY-MM-DDTHH:MM:SS` prefixes (UTC). None when either is unreadable.
pub fn secs_between(a: &str, b: &str) -> Option<i64> {
    Some(epoch(b)? - epoch(a)?)
}

/// Unix seconds of a YYYY-MM-DDTHH:MM:SS prefix, read as UTC; None when unreadable.
fn epoch(s: &str) -> Option<i64> {
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let (y, m, d, h, mi, se) = (
        n(0..4)?,
        n(5..7)?,
        n(8..10)?,
        n(11..13)?,
        n(14..16)?,
        n(17..19)?,
    );
    // days from civil (Howard Hinnant)
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some((era * 146097 + doe - 719468) * 86400 + h * 3600 + mi * 60 + se)
}

/// The project a transcript belongs to: the repository folder it ran in (the recorded `cwd`, with a
/// Claude worktree `<repo>/.claude/worktrees/<name>` counted as its repository), else the
/// transcript's folder name. Two repositories whose encoded folder names collide stay apart.
pub fn project_key(e: &Entry) -> String {
    match e.agg.cwd.as_deref() {
        Some(c) if !c.is_empty() => match c.find("/.claude/worktrees/") {
            Some(i) if i > 0 => c[..i].to_string(),
            _ => c.to_string(),
        },
        _ => e.project_dir.clone(),
    }
}

/// Group tokens (main sessions and their subagents) by project / model / day, and by agent type.
#[derive(Debug, Default, Serialize)]
pub struct Totals {
    /// Tokens per model.
    pub by_model: BTreeMap<String, ModelTotals>,
    /// Tokens per local day, YYYY-MM-DD; a suspect date gets a label instead.
    pub by_day: BTreeMap<String, ModelTotals>,
    /// Tokens per project.
    pub by_project: BTreeMap<String, ModelTotals>,
    /// Tokens per agent type; the main agent is under main.
    pub by_agent: BTreeMap<String, ModelTotals>,
}

/// Token totals over all sessions read; nothing counts as running.
pub fn totals(idx: &Index, include_sandbox: bool) -> Totals {
    // nothing is running at the end of time
    totals_at(idx, include_sandbox, "9999-12-31T00:00:00Z", 0)
}

/// The session ids that are running at `now_iso`, with the sandbox filter applied.
fn running_ids<'a>(
    idx: &'a Index,
    include_sandbox: bool,
    now_iso: &str,
    window_s: i64,
) -> std::collections::BTreeSet<&'a str> {
    let mains: std::collections::BTreeSet<&str> = idx
        .files
        .values()
        .filter(|e| !e.agg.is_subagent && e.agg.offset > 0)
        .map(|e| e.agg.session_id.as_str())
        .collect();
    let mut out: std::collections::BTreeSet<&str> = idx
        .files
        .values()
        .filter(|e| {
            !e.agg.is_subagent
                && e.agg.offset > 0
                && (include_sandbox || !is_sandbox(e.agg.cwd.as_deref()))
                && is_running(e, now_iso, window_s)
        })
        .map(|e| e.agg.session_id.as_str())
        .collect();
    // a subagent still writing without its main file (and not marked finished) is a running orphan
    for e in idx.files.values().filter(|e| e.agg.is_subagent) {
        if let Some(p) = e.parent_session.as_deref() {
            if !mains.contains(p)
                && (include_sandbox || !is_sandbox(e.agg.cwd.as_deref()))
                && is_running(e, now_iso, window_s)
                && e.finished != Some(true)
            {
                out.insert(p);
            }
        }
    }
    out
}

/// How many running sessions a report leaves out (their usage is not final).
pub fn running_excluded(idx: &Index, include_sandbox: bool, now_iso: &str, window_s: i64) -> usize {
    running_ids(idx, include_sandbox, now_iso, window_s).len()
}

/// Totals without the sessions that are running at `now_iso` (a running session is not final), and
/// with the sandbox filter decided by the session's main transcript (its subagents follow it).
pub fn totals_at(idx: &Index, include_sandbox: bool, now_iso: &str, window_s: i64) -> Totals {
    let mut t = Totals::default();
    // a subagent belongs to its main session's project and sandbox status; an orphan keeps its own
    let mains: BTreeMap<&str, &Entry> = idx
        .files
        .values()
        .filter(|e| !e.agg.is_subagent && e.agg.offset > 0)
        .map(|e| (e.agg.session_id.as_str(), e))
        .collect();
    let running = running_ids(idx, true, now_iso, window_s);
    for e in idx.files.values() {
        let owner = e
            .parent_session
            .as_deref()
            .and_then(|p| mains.get(p).copied())
            .unwrap_or(e);
        let sid = if e.agg.is_subagent {
            e.parent_session.as_deref().unwrap_or("")
        } else {
            e.agg.session_id.as_str()
        };
        if (!include_sandbox && is_sandbox(owner.agg.cwd.as_deref())) || running.contains(sid) {
            continue;
        }
        let key = if e.agg.is_subagent {
            e.agent_type.clone().unwrap_or_else(|| "unknown".into())
        } else {
            "main".into()
        };
        let pk = project_key(owner);
        for (m, mt) in &e.agg.models {
            t.by_model.entry(m.clone()).or_default().add(mt);
            t.by_agent.entry(key.clone()).or_default().add(mt);
            // the project's tokens include its subagents, as its cost does
            t.by_project.entry(pk.clone()).or_default().add(mt);
        }
        for (bucket, ms) in &e.agg.days {
            let d = crate::transcript::bucket_day_label(bucket);
            for mt in ms.values() {
                t.by_day.entry(d.clone()).or_default().add(mt);
            }
        }
    }
    t
}

/// Cost of one group in `usage report`: a number (None when no part of it could be priced)
/// and where it came from (`cost-state`, `estimate`, `pending`, `unknown`, or `mixed` when parts differ).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GroupCost {
    /// The group's cost in USD; None when no part of it could be priced.
    pub cost_usd: Option<f64>,
    /// Where the cost came from: one source, or mixed when they differ.
    pub cost_source: String,
    /// How many sessions (model-session pairs in a model group) of the group have no price: `cost_usd` leaves them out.
    pub unpriced: usize,
}

/// Running sum of the costs of one group while it is built.
#[derive(Debug, Default)]
struct Acc {
    /// Sum of the priced parts, in USD.
    usd: f64,
    /// True once one part had a price.
    priced: bool,
    /// Number of parts whose cost is unknown.
    unpriced: usize,
    /// Every source seen, so one source can be told from mixed.
    sources: std::collections::BTreeSet<&'static str>,
}

impl Acc {
    /// Adds one part with its cost and its source.
    fn add(&mut self, usd: Option<f64>, source: &'static str) {
        if let Some(u) = usd {
            self.usd += u;
            self.priced = true;
        }
        if source == "unknown" {
            self.unpriced += 1;
        }
        self.sources.insert(source);
    }
    /// Turns the running sum into a GroupCost.
    fn done(self) -> GroupCost {
        let cost_source = match self.sources.len() {
            0 => "unknown".to_string(),
            1 => self.sources.iter().next().unwrap().to_string(),
            _ => "mixed".to_string(),
        };
        GroupCost {
            cost_usd: self.priced.then_some(self.usd),
            cost_source,
            unpriced: self.unpriced,
        }
    }
}

/// Cost of each group shown by usage report.
#[derive(Debug, Default)]
pub struct CostTotals {
    /// Cost per model.
    pub by_model: BTreeMap<String, GroupCost>,
    /// Cost per local day.
    pub by_day: BTreeMap<String, GroupCost>,
    /// Cost per project.
    pub by_project: BTreeMap<String, GroupCost>,
    /// Cost per agent type.
    pub by_agent: BTreeMap<String, GroupCost>,
}

/// Calls keep for each model-day with tokens in files (synthetic skipped), priced or not.
fn estimate_all<'a>(
    files: impl Iterator<Item = &'a Entry>,
    mut keep: impl FnMut(&str, &str, &ModelTotals),
) {
    for e in files {
        for (bucket, ms) in &e.agg.days {
            let d = crate::transcript::bucket_day_label(bucket);
            for (m, t) in ms {
                if !skip_unpriced(m, t) {
                    keep(&d, m, t);
                }
            }
        }
    }
}

/// Cost per project, model, day and agent type. Cost-state is one number per session, so the
/// other groupings split it (rules in KAK-28 step 2b):
/// - project: the sum of the project's session costs;
/// - model: the cost-state `modelUsage` cost of that model, else the price-table estimate of its tokens;
/// - day: the session cost times the day's share of the session's priced tokens;
/// - agent: each subagent type gets the estimate of its tokens, `main` gets the rest, never below 0.
pub fn cost_totals(idx: &Index, now_iso: &str, window_s: i64, include_sandbox: bool) -> CostTotals {
    let mut subs: BTreeMap<&str, Vec<&Entry>> = BTreeMap::new();
    for e in idx.files.values().filter(|e| e.agg.is_subagent) {
        if let Some(p) = &e.parent_session {
            subs.entry(p.as_str()).or_default().push(e);
        }
    }
    let mut project: BTreeMap<String, Acc> = BTreeMap::new();
    let mut model: BTreeMap<String, Acc> = BTreeMap::new();
    let mut day: BTreeMap<String, Acc> = BTreeMap::new();
    let mut agent: BTreeMap<String, Acc> = BTreeMap::new();
    for e in idx.files.values().filter(|e| !e.agg.is_subagent) {
        let a = &e.agg;
        if a.session_id.is_empty()
            || a.offset == 0 // nothing read: no session (its subagents are orphans)
            || (!include_sandbox && is_sandbox(a.cwd.as_deref()))
        {
            continue;
        }
        if is_running(e, now_iso, window_s) {
            continue; // a running session is left out of every report (its usage is not final)
        }
        let sub_list: &[&Entry] = subs.get(a.session_id.as_str()).map_or(&[][..], |v| v);
        let cost = session_cost(e, sub_list, false);
        let pending = cost.source == "pending"; // a running session has no cost anywhere, not even by model
        let own: Vec<&Entry> = std::iter::once(e).chain(sub_list.iter().copied()).collect();
        project
            .entry(project_key(e))
            .or_default()
            .add(cost.usd, cost.source);

        // model
        let cs_models: BTreeMap<String, f64> = match (&a.cost, cost.source) {
            (Some(c), "cost-state") if !c.model_cost_usd.is_empty() => c
                .model_cost_usd
                .iter()
                .map(|(m, v)| {
                    let inh = a
                        .inherited_cost
                        .as_ref()
                        .and_then(|i| i.model_cost_usd.get(m))
                        .copied()
                        .unwrap_or(0.0);
                    (m.clone(), (v - inh).max(0.0))
                })
                .collect(),
            _ => BTreeMap::new(),
        };
        if pending {
            estimate_all(own.iter().copied(), |_, m, _| {
                model.entry(m.to_string()).or_default().add(None, "pending");
            });
        } else if cs_models.is_empty() {
            // None once any day of the model has no price
            let mut per: BTreeMap<String, Option<f64>> = BTreeMap::new();
            estimate_all(own.iter().copied(), |d, m, t| {
                let x = per.entry(m.to_string()).or_insert(Some(0.0));
                *x = match (*x, estimate_usd(m, d, t)) {
                    (Some(a), Some(b)) => Some(a + b),
                    _ => None,
                };
            });
            // A session with a cost-state but no per-model costs: the table gives the shares, the
            // cost-state the total, so the models still add up to the session (source `estimate`).
            let zero_cost_state = a.cost.is_some() && cost.usd == Some(0.0);
            let scale = match (&a.cost, cost.usd) {
                (Some(_), Some(c)) => {
                    let w: f64 = per.values().map(|x| x.unwrap_or(0.0)).sum();
                    (w > 0.0).then_some(c / w)
                }
                _ => None,
            };
            for (m, est) in per {
                if zero_cost_state {
                    continue; // a cost-state of $0 with no per-model costs (a fork with no work of its own): no fake zero per model
                }
                let est = est.map(|x| x * scale.unwrap_or(1.0));
                let src = if est.is_some() { "estimate" } else { "unknown" };
                model.entry(m).or_default().add(est, src);
            }
        } else {
            for (m, v) in cs_models {
                model.entry(m).or_default().add(Some(v), "cost-state");
            }
        }

        // day
        let mut weights: BTreeMap<String, f64> = BTreeMap::new();
        estimate_all(own.iter().copied(), |d, m, t| {
            *weights.entry(d.to_string()).or_default() += estimate_usd(m, d, t).unwrap_or(0.0);
        });
        let wsum: f64 = weights.values().sum();
        match (cost.usd, wsum > 0.0) {
            (Some(c), true) => {
                for (d, w) in weights {
                    day.entry(d)
                        .or_default()
                        .add(Some(c * w / wsum), cost.source);
                }
            }
            (Some(c), false) => {
                let d = weights
                    .keys()
                    .next()
                    .cloned()
                    .or_else(|| a.first_ts.as_deref().and_then(crate::transcript::local_day))
                    .unwrap_or_else(|| "unknown".into());
                // nothing was done and nothing was spent: no day to put it on
                if c != 0.0 {
                    day.entry(d).or_default().add(Some(c), cost.source);
                }
            }
            (None, _) => {
                for d in weights.keys() {
                    day.entry(d.clone()).or_default().add(None, cost.source);
                }
            }
        }

        // agent
        let mut sub_sum = 0.0;
        for se in sub_list {
            let est = estimate_files(std::iter::once(*se));
            let (usd, src) = match (pending, est) {
                (true, _) => (None, "pending"),
                (false, Some(x)) => (Some(x), "estimate"),
                (false, None) => (None, "unknown"),
            };
            let key = se.agent_type.clone().unwrap_or_else(|| "unknown".into());
            agent.entry(key).or_default().add(usd, src);
            sub_sum += usd.unwrap_or(0.0);
        }
        agent
            .entry("main".into())
            .or_default()
            .add(cost.usd.map(|c| (c - sub_sum).max(0.0)), cost.source);
    }
    // Subagent folders whose main transcript is gone: their tokens are in the token groups, and
    // their cost is unknown (the main cost-state went with the transcript): never a bare zero.
    let mains: std::collections::BTreeSet<&str> = idx
        .files
        .values()
        .filter(|e| !e.agg.is_subagent && e.agg.offset > 0)
        .map(|e| e.agg.session_id.as_str())
        .collect();
    for (parent, files) in &subs {
        if mains.contains(parent) || (!include_sandbox && is_sandbox(files[0].agg.cwd.as_deref())) {
            continue;
        }
        if files
            .iter()
            .any(|f| is_running(f, now_iso, window_s) && f.finished != Some(true))
        {
            continue;
        }
        project
            .entry(project_key(files[0]))
            .or_default()
            .add(None, "unknown");
        for f in files {
            let key = f.agent_type.clone().unwrap_or_else(|| "unknown".into());
            agent.entry(key).or_default().add(None, "unknown");
        }
        estimate_all(files.iter().copied(), |d, m, _| {
            model.entry(m.to_string()).or_default().add(None, "unknown");
            day.entry(d.to_string()).or_default().add(None, "unknown");
        });
    }
    let fin = |m: BTreeMap<String, Acc>| m.into_iter().map(|(k, v)| (k, v.done())).collect();
    CostTotals {
        by_model: fin(model),
        by_day: fin(day),
        by_project: fin(project),
        by_agent: fin(agent),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_price_table_picks_the_row_valid_on_that_day() {
        assert_eq!(
            price_for("claude-sonnet-5-5", "2026-12-13").unwrap().input,
            2.0
        );
        assert!(price_for("gpt-x", "2026-12-13").is_none());
        // the longest prefix wins: Sonnet 5.5 is cheaper than the generic Sonnet row
        assert_eq!(
            price_for("claude-sonnet-5-5-x", "2026-12-13")
                .unwrap()
                .input,
            2.0
        );
        assert_eq!(
            price_for("claude-sonnet-4-6", "2026-12-13").unwrap().input,
            3.0
        );
        assert_eq!(
            price_for("claude-haiku-4-5-20251001", "2026-12-13")
                .unwrap()
                .input,
            1.0
        );
        assert_eq!(
            price_for("claude-haiku-5-5", "2026-12-13").unwrap().input,
            0.1
        );
    }

    #[test]
    fn the_price_table_names_its_vendor_page_and_the_day_it_was_read() {
        let src = include_str!("report.rs");
        let doc = &src[..src.find("pub const PRICES").unwrap()];
        assert!(doc.contains("https://platform.claude.com/docs/en/about-claude/pricing"));
        assert!(doc.contains("read on 2026-12-14"));
    }

    #[test]
    fn sandbox_means_temp_or_claude_scratch() {
        assert!(is_sandbox(Some("/private/tmp/claude-1/x")));
        assert!(is_sandbox(Some(
            "/Users/a/Library/Application Support/Claude/scratch/x"
        )));
        assert!(!is_sandbox(Some("/Users/a/coder/proj")));
        assert!(!is_sandbox(None));
    }

    #[test]
    fn time_difference_in_seconds() {
        assert_eq!(
            secs_between("2026-12-13T10:00:00Z", "2026-12-13T10:01:30Z"),
            Some(90)
        );
        assert_eq!(
            secs_between("2026-12-13T23:59:59Z", "2026-12-14T00:00:01Z"),
            Some(2)
        );
        assert_eq!(secs_between("bad", "2026-12-14T00:00:01Z"), None);
    }
}
