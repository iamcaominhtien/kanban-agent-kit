//! What the Session page does with a `SessionLog`: the query language of the log, the filter that
//! combines it with the level chips and the timeline range, and the timeline axes (idle gaps of
//! the subagent focus compressed, the Token scale).

use crate::session_log::{Event, Level, SessionLog};

/// The keys a query term can have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// `agent:` the agent's name, its key (`kk-advisor#07`) or an id prefix.
    Agent,
    /// `level:` error, warning, info or debug.
    Level,
    /// `kind:` the kind of event (assistant, tool_use, hook, ...).
    Kind,
    /// `tool:` the tool name.
    Tool,
    /// `skill:` the skill name.
    Skill,
    /// `mcp:` the MCP server name.
    Mcp,
}

impl Key {
    /// Every key, in the order the help names them.
    pub const ALL: [Key; 6] = [
        Key::Agent,
        Key::Level,
        Key::Kind,
        Key::Tool,
        Key::Skill,
        Key::Mcp,
    ];

    /// The word before the colon.
    pub fn name(self) -> &'static str {
        match self {
            Key::Agent => "agent",
            Key::Level => "level",
            Key::Kind => "kind",
            Key::Tool => "tool",
            Key::Skill => "skill",
            Key::Mcp => "mcp",
        }
    }

    /// The key with this name, or None.
    pub fn from_name(s: &str) -> Option<Key> {
        Key::ALL
            .into_iter()
            .find(|k| k.name().eq_ignore_ascii_case(s))
    }
}

/// A query that cannot be used, with what is wrong and what to type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueryError {
    /// What is wrong, in the page's language.
    pub message: String,
}

/// A parsed query: `key:value` terms and free-text words.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    /// The `key:value` terms in the order typed.
    pub terms: Vec<(Key, String)>,
    /// Free words; an event must contain each (any case) in its summary, kind or text.
    pub words: Vec<String>,
}

/// Splits a query on spaces, keeping quoted text together; Err when a quote is left open.
fn tokens(s: &str) -> Result<Vec<(String, bool)>, QueryError> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut any = false;
    let mut quote_first = false;
    let mut colon_seen = false;
    for c in s.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                any = true;
                quote_first |= !colon_seen;
            }
            c if c.is_whitespace() && !quoted => {
                if any || !cur.is_empty() {
                    out.push((std::mem::take(&mut cur), quote_first));
                    any = false;
                    quote_first = false;
                    colon_seen = false;
                }
            }
            c => {
                colon_seen |= c == ':';
                cur.push(c);
            }
        }
    }
    if quoted {
        return Err(QueryError {
            message: "Dấu \" chưa đóng: thêm dấu \" ở cuối hoặc bỏ nó đi".into(),
        });
    }
    if any || !cur.is_empty() {
        out.push((cur, quote_first));
    }
    Ok(out)
}

/// Reads a query (keys agent, level, kind, tool, skill, mcp); a bad one is an error, never empty.
pub fn parse(s: &str) -> Result<Query, QueryError> {
    let mut q = Query::default();
    for (t, quote_first) in tokens(s)? {
        let colon = t.find(':').filter(|_| !quote_first);
        let keyish = colon.filter(|&i| i > 0 && t[..i].chars().all(|c| c.is_ascii_alphabetic()));
        let Some(i) = keyish else {
            if !t.is_empty() {
                q.words.push(t);
            }
            continue;
        };
        let (k, v) = (&t[..i], &t[i + 1..]);
        let Some(key) = Key::from_name(k) else {
            return Err(QueryError {
                message: format!(
                    "Khóa `{k}:` không có. Dùng agent:, level:, kind:, tool:, skill: hoặc mcp: (đặt chữ thường trong dấu \" nếu muốn tìm nguyên văn)"
                ),
            });
        };
        if v.is_empty() {
            return Err(QueryError {
                message: format!("`{k}:` cần một giá trị, ví dụ {k}:Bash"),
            });
        }
        if key == Key::Level && Level::from_name(v).is_none() {
            return Err(QueryError {
                message: format!("level:{v} không có. Dùng error, warning, info hoặc debug"),
            });
        }
        q.terms.push((key, v.to_string()));
    }
    Ok(q)
}

impl Query {
    /// The query as text, with each term as `key:value` (quoted when it holds a space).
    pub fn to_text(&self) -> String {
        let mut parts: Vec<String> = self
            .terms
            .iter()
            .map(|(k, v)| {
                if v.contains(' ') {
                    format!("{}:\"{v}\"", k.name())
                } else {
                    format!("{}:{v}", k.name())
                }
            })
            .collect();
        parts.extend(self.words.iter().map(|w| {
            if w.contains(' ') || w.contains(':') {
                format!("\"{w}\"")
            } else {
                w.clone()
            }
        }));
        parts.join(" ")
    }

    /// True when there is nothing to filter by.
    pub fn is_empty(&self) -> bool {
        self.terms.is_empty() && self.words.is_empty()
    }

    /// The query without its n-th term (what clicking the x of a chip does).
    pub fn without_term(&self, n: usize) -> Query {
        let mut q = self.clone();
        if n < q.terms.len() {
            q.terms.remove(n);
        }
        q
    }

    /// The query with one more term (the same key and value is not added twice).
    pub fn with_term(&self, k: Key, v: &str) -> Query {
        let mut q = self.clone();
        if !q
            .terms
            .iter()
            .any(|(a, b)| *a == k && b.eq_ignore_ascii_case(v))
        {
            q.terms.push((k, v.to_string()));
        }
        q
    }
}

/// Everything that narrows the log: the query, a timeline range, the debug switch, an agent lock.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filter {
    /// The parsed query.
    pub query: Query,
    /// A range of the timeline in ms (inclusive), if one is selected.
    pub range: Option<(i64, i64)>,
    /// Whether internal (debug) records are listed.
    pub show_debug: bool,
    /// The log is locked to this agent (the Agent page).
    pub lock_agent: Option<usize>,
}

/// Whether an event passes one `key:value` term.
fn term_matches(log: &SessionLog, e: &Event, k: Key, v: &str) -> bool {
    let eq = |s: &str| s.eq_ignore_ascii_case(v);
    match k {
        Key::Agent => {
            let a = &log.agents[e.agent];
            eq(&a.name) || eq(&a.key) || (!a.id.is_empty() && a.id.starts_with(v))
        }
        Key::Level => Level::from_name(v) == Some(e.level),
        Key::Kind => eq(&e.kind),
        Key::Tool => e.tool.as_deref().is_some_and(eq),
        Key::Skill => e.skill.as_deref().is_some_and(eq),
        Key::Mcp => {
            e.mcp.as_deref().is_some_and(eq)
                || e.tool
                    .as_deref()
                    .is_some_and(|t| t.starts_with("mcp__") && eq(t))
        }
    }
}

/// Whether an event passes the filter (terms of one key are alternatives, keys are all required).
fn passes(log: &SessionLog, i: usize, e: &Event, f: &Filter) -> bool {
    if let Some(a) = f.lock_agent {
        if e.agent != a {
            return false;
        }
    }
    if let Some((a, b)) = f.range {
        if e.ts < a || e.ts > b {
            return false;
        }
    }
    let asks_debug = f
        .query
        .terms
        .iter()
        .any(|(k, v)| *k == Key::Level && Level::from_name(v) == Some(Level::Debug));
    if e.level == Level::Debug && !f.show_debug && !asks_debug {
        return false;
    }
    for key in Key::ALL {
        let vals: Vec<&String> = f
            .query
            .terms
            .iter()
            .filter(|(k, _)| *k == key)
            .map(|(_, v)| v)
            .collect();
        if !vals.is_empty() && !vals.iter().any(|v| term_matches(log, e, key, v)) {
            return false;
        }
    }
    for w in &f.query.words {
        let w = w.to_lowercase();
        // the lower-case text is made once when the log is read; a hand-built log has none
        let hit = match log.lower.get(i) {
            Some(t) => t.contains(&w),
            None => {
                e.summary.to_lowercase().contains(&w)
                    || e.kind.to_lowercase().contains(&w)
                    || e.detail.to_lowercase().contains(&w)
            }
        };
        if !hit {
            return false;
        }
    }
    true
}

/// The indices of the events (in time order) that pass the filter.
pub fn apply(log: &SessionLog, f: &Filter) -> Vec<usize> {
    log.events
        .iter()
        .enumerate()
        .filter(|(i, e)| passes(log, *i, e, f))
        .map(|(i, _)| i)
        .collect()
}

/// Counts of a result per level, in `Level::ALL` order.
pub fn level_counts(log: &SessionLog, hits: &[usize]) -> [usize; 4] {
    let mut c = [0; 4];
    for &i in hits {
        c[log.events[i].level as usize] += 1;
    }
    c
}

/// How many events the log lists with debug hidden and with it shown, for the lock (or all).
pub fn totals(log: &SessionLog, lock: Option<usize>) -> (usize, usize) {
    let (mut shown, mut all) = (0, 0);
    for e in &log.events {
        if lock.is_some_and(|a| a != e.agent) {
            continue;
        }
        all += 1;
        if e.level != Level::Debug {
            shown += 1;
        }
    }
    (shown, all)
}

// ---------------------------------------------------------------- timeline axes

/// One stretch of the axis where time runs linearly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seg {
    /// Start time in ms.
    pub t0: i64,
    /// End time in ms.
    pub t1: i64,
    /// Where it starts on the axis, 0..1.
    pub x0: f32,
    /// Where it ends on the axis, 0..1.
    pub x1: f32,
}

/// A compressed idle gap: its place on the axis and the real time it stands for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Break {
    /// Where the break starts on the axis, 0..1.
    pub x0: f32,
    /// Where the break ends on the axis, 0..1.
    pub x1: f32,
    /// Real start of the gap in ms.
    pub from: i64,
    /// Real end of the gap in ms.
    pub to: i64,
}

/// A timeline axis: linear stretches joined by breaks.
#[derive(Clone, Debug, PartialEq)]
pub struct Axis {
    /// The linear stretches, left to right.
    pub segs: Vec<Seg>,
    /// The compressed gaps between them.
    pub breaks: Vec<Break>,
}

/// Width of one break as a share of the axis.
pub const BREAK_W: f32 = 0.0707;
/// Width of a break in px on the page; the share of an axis `w` px wide is `BREAK_PX / w`.
pub const BREAK_PX: f32 = 28.0;
/// Shortest stretch of the axis (a share), so a very short run stays visible.
pub const MIN_SEG_W: f32 = 0.02;

impl Axis {
    /// First time on the axis in ms.
    pub fn start(&self) -> i64 {
        self.segs.first().map(|s| s.t0).unwrap_or(0)
    }

    /// Last time on the axis in ms.
    pub fn end(&self) -> i64 {
        self.segs.last().map(|s| s.t1).unwrap_or(0)
    }

    /// Where a time falls on the axis, 0..1 (a time inside a break is clamped to the break).
    pub fn x(&self, t: i64) -> f32 {
        let Some(first) = self.segs.first() else {
            return 0.0;
        };
        if t <= first.t0 {
            return first.x0;
        }
        for (i, s) in self.segs.iter().enumerate() {
            if t <= s.t1 {
                let w = (s.t1 - s.t0).max(1) as f32;
                return s.x0 + (s.x1 - s.x0) * ((t - s.t0) as f32 / w);
            }
            if let Some(n) = self.segs.get(i + 1) {
                if t < n.t0 {
                    // inside a break: the nearer side
                    return if t - s.t1 < n.t0 - t { s.x1 } else { n.x0 };
                }
            }
        }
        self.segs.last().map(|s| s.x1).unwrap_or(0.0)
    }

    /// The time at a place of the axis (0..1), in ms.
    pub fn t(&self, x: f32) -> i64 {
        let x = x.clamp(0.0, 1.0);
        for (i, s) in self.segs.iter().enumerate() {
            if x <= s.x1 {
                let w = (s.x1 - s.x0).max(f32::EPSILON);
                return s.t0 + ((s.t1 - s.t0) as f32 * ((x - s.x0) / w).clamp(0.0, 1.0)) as i64;
            }
            if let Some(n) = self.segs.get(i + 1) {
                if x < n.x0 {
                    return if x - s.x1 < n.x0 - x { s.t1 } else { n.t0 };
                }
            }
        }
        self.end()
    }
}

/// The axis of the whole session: one linear stretch, no breaks.
pub fn whole_axis(span: (i64, i64)) -> Axis {
    let t1 = span.1.max(span.0 + 1);
    Axis {
        segs: vec![Seg {
            t0: span.0,
            t1,
            x0: 0.0,
            x1: 1.0,
        }],
        breaks: Vec::new(),
    }
}

/// Context kept on each side of a break, in ms.
const BREAK_PAD_MS: i64 = 2 * 60_000;

/// Grid a break starts and ends on, in ms.
const BREAK_SNAP_MS: i64 = 5 * 60_000;

/// `t` rounded up to a multiple of `m`.
fn ceil_to(t: i64, m: i64) -> i64 {
    (t + m - 1).div_euclid(m) * m
}

/// `t` rounded down to a multiple of `m`.
fn floor_to(t: i64, m: i64) -> i64 {
    t.div_euclid(m) * m
}

/// The subagent-focus axis: only the time subagents ran, long idle gaps as fixed-width breaks.
pub fn focus_axis(intervals: &[(i64, i64)], min_gap_ms: i64) -> Option<Axis> {
    focus_axis_w(intervals, min_gap_ms, BREAK_W)
}

/// `focus_axis` with the break width as a share of the axis (`BREAK_PX / width`).
pub fn focus_axis_w(intervals: &[(i64, i64)], min_gap_ms: i64, break_w: f32) -> Option<Axis> {
    let mut v: Vec<(i64, i64)> = intervals.iter().map(|&(a, b)| (a, b.max(a))).collect();
    if v.is_empty() {
        return None;
    }
    v.sort();
    let lo = v[0].0;
    let hi = v.iter().map(|x| x.1).max().unwrap_or(lo);
    let gap_limit = min_gap_ms.max((hi - lo) / 5);
    // merge intervals into runs; a gap above the limit separates two runs
    let mut runs: Vec<(i64, i64)> = Vec::new();
    for (a, b) in v {
        match runs.last_mut() {
            Some(last) if a - last.1 <= gap_limit => last.1 = last.1.max(b),
            _ => runs.push((a, b)),
        }
    }
    // a break keeps two minutes of context on each side and starts and ends on a five-minute mark
    for i in 1..runs.len() {
        let from = ceil_to(runs[i - 1].1 + BREAK_PAD_MS, BREAK_SNAP_MS);
        let to = floor_to(runs[i].0 - BREAK_PAD_MS, BREAK_SNAP_MS);
        if from < to {
            runs[i - 1].1 = from;
            runs[i].0 = to;
        }
    }
    let n_breaks = runs.len() - 1;
    let linear = 1.0 - n_breaks as f32 * break_w;
    // each run gets its share of the linear width, but not less than MIN_SEG_W: the short ones are
    // fixed at the minimum and the rest share what is left
    let dur: Vec<f64> = runs.iter().map(|r| (r.1 - r.0).max(1) as f64).collect();
    let mut fixed = vec![false; runs.len()];
    let mut widths = vec![0.0f32; runs.len()];
    loop {
        let free: f64 = dur
            .iter()
            .zip(&fixed)
            .filter(|(_, f)| !**f)
            .map(|(d, _)| d)
            .sum();
        let left = linear - fixed.iter().filter(|f| **f).count() as f32 * MIN_SEG_W;
        let mut changed = false;
        for i in 0..runs.len() {
            if fixed[i] {
                widths[i] = MIN_SEG_W;
                continue;
            }
            widths[i] = (dur[i] / free) as f32 * left;
            if widths[i] < MIN_SEG_W {
                fixed[i] = true;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let scale = 1.0;
    let mut x = 0.0f32;
    let (mut segs, mut breaks) = (Vec::new(), Vec::new());
    for (i, r) in runs.iter().enumerate() {
        let w = widths[i] * scale;
        segs.push(Seg {
            t0: r.0,
            t1: r.1.max(r.0 + 1),
            x0: x,
            x1: x + w,
        });
        x += w;
        if let Some(next) = runs.get(i + 1) {
            breaks.push(Break {
                x0: x,
                x1: x + break_w,
                from: r.1,
                to: next.0,
            });
            x += break_w;
        }
    }
    if let Some(l) = segs.last_mut() {
        l.x1 = 1.0;
    }
    Some(Axis { segs, breaks })
}

/// Round tick values (1, 2 or 5 times a power of ten) strictly inside a Token scale ending at `max`.
pub fn token_ticks(max: u64) -> Vec<u64> {
    if max == 0 {
        return Vec::new();
    }
    let mut step = 1u64;
    loop {
        for m in [1u64, 2, 5] {
            let s = step * m;
            if max / s <= 3 {
                return (1..).map(|i| i * s).take_while(|t| *t < max).collect();
            }
        }
        step *= 10;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session_log::{load, Agent};
    use std::io::Write;

    /// A fixture session on disk: `lines` of the main transcript.
    fn log_of(lines: &[String]) -> (tempfile::TempDir, SessionLog) {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("s.jsonl");
        let mut f = std::fs::File::create(&p).unwrap();
        for l in lines {
            writeln!(f, "{l}").unwrap();
        }
        let log = load(&p, &mut |_| {});
        (d, log)
    }

    /// Lines of a tool call and its result.
    fn pair(id: &str, tool: &str, out: &str, err: bool, sec: u32) -> Vec<String> {
        vec![
            format!(
                r#"{{"type":"assistant","timestamp":"2026-12-16T10:00:{sec:02}Z","message":{{"id":"m{id}","model":"claude-opus-5-5","content":[{{"type":"tool_use","id":"{id}","name":"{tool}","input":{{"command":"ls"}}}}]}}}}"#
            ),
            format!(
                r#"{{"type":"user","timestamp":"2026-12-16T10:00:{sec:02}Z","message":{{"content":[{{"type":"tool_result","tool_use_id":"{id}","is_error":{err},"content":{}}}]}}}}"#,
                serde_json::to_string(out).unwrap()
            ),
        ]
    }

    /// A log with a Bash warning, a Read, a WebFetch error and a debug record.
    fn sample() -> (tempfile::TempDir, SessionLog) {
        let mut l = Vec::new();
        l.extend(pair("a", "Bash", "Exit code 1\nfail", true, 1));
        l.extend(pair("b", "Read", "ok text", false, 2));
        l.extend(pair("c", "WebFetch", "404", true, 3));
        l.push(r#"{"type":"api-request","timestamp":"2026-12-16T10:00:04Z"}"#.into());
        log_of(&l)
    }

    /// Texts of the summaries of the hits.
    fn kinds(log: &SessionLog, f: &Filter) -> Vec<String> {
        apply(log, f)
            .iter()
            .map(|&i| format!("{}:{}", log.events[i].level.name(), log.events[i].kind))
            .collect()
    }

    /// A filter for a query text.
    fn q(s: &str) -> Filter {
        Filter {
            query: parse(s).unwrap(),
            ..Filter::default()
        }
    }

    #[test]
    fn level_key_filters_by_level() {
        let (_d, log) = sample();
        assert_eq!(kinds(&log, &q("level:error")), vec!["error:tool_result"]);
        assert_eq!(
            kinds(&log, &q("level:warning")),
            vec!["warning:tool_result"]
        );
    }

    #[test]
    fn tool_key_and_level_key_combine_as_the_ticket_example() {
        let (_d, log) = sample();
        let hits = apply(&log, &q("tool:Bash level:warning"));
        assert_eq!(hits.len(), 1);
        assert_eq!(log.events[hits[0]].tool.as_deref(), Some("Bash"));
        assert!(apply(&log, &q("tool:Bash level:error")).is_empty());
    }

    #[test]
    fn agent_kind_skill_and_mcp_keys_filter() {
        let (_d, log) = sample();
        assert_eq!(apply(&log, &q("agent:main kind:tool_use")).len(), 3);
        assert!(apply(&log, &q("agent:nobody")).is_empty());
        assert!(apply(&log, &q("skill:x")).is_empty());
        assert!(apply(&log, &q("mcp:x")).is_empty());
    }

    #[test]
    fn free_text_and_a_key_combine() {
        let (_d, log) = sample();
        assert_eq!(apply(&log, &q("fail level:warning")).len(), 1);
        assert!(apply(&log, &q("zzz")).is_empty());
    }

    #[test]
    fn two_values_of_one_key_are_alternatives() {
        let (_d, log) = sample();
        assert_eq!(apply(&log, &q("level:error level:warning")).len(), 2);
    }

    #[test]
    fn debug_is_hidden_until_shown_or_asked_for() {
        let (_d, log) = sample();
        assert!(apply(&log, &Filter::default())
            .iter()
            .all(|&i| log.events[i].level != Level::Debug));
        let shown = Filter {
            show_debug: true,
            ..Filter::default()
        };
        assert!(apply(&log, &shown)
            .iter()
            .any(|&i| log.events[i].level == Level::Debug));
        assert_eq!(apply(&log, &q("level:debug")).len(), 1);
    }

    #[test]
    fn the_range_and_the_lock_narrow_the_result() {
        let (_d, log) = sample();
        let t =
            |s: u32| crate::session_log::parse_ms(&format!("2026-12-16T10:00:{s:02}Z")).unwrap();
        let f = Filter {
            range: Some((t(2), t(2))),
            ..Filter::default()
        };
        assert_eq!(apply(&log, &f).len(), 2);
        let none = Filter {
            lock_agent: Some(0),
            range: Some((t(9), t(9))),
            ..Filter::default()
        };
        assert!(apply(&log, &none).is_empty());
    }

    #[test]
    fn three_malformed_queries_give_a_message() {
        for bad in ["level:loud", "agent:", "colour:red", "\"open quote"] {
            let e = parse(bad).unwrap_err();
            assert!(!e.message.is_empty(), "{bad}");
        }
    }

    #[test]
    fn free_text_finds_vietnamese_in_any_case_through_the_text_made_at_load() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("s.jsonl");
        let line = r#"{"type":"user","uuid":"u1","timestamp":"2026-12-16T10:00:00Z","message":{"content":"Sửa Đường dẫn trong CÀI ĐẶT"}}"#;
        std::fs::write(&p, format!("{line}\n")).unwrap();
        let log = crate::session_log::load(&p, &mut |_| {});
        assert_eq!(log.lower.len(), log.events.len());
        for word in ["đường", "ĐƯỜNG", "cài đặt", "sửa"] {
            let f = Filter {
                query: parse(word).unwrap(),
                ..Default::default()
            };
            assert_eq!(apply(&log, &f), vec![0], "{word}");
        }
        let f = Filter {
            query: parse("không có").unwrap(),
            ..Default::default()
        };
        assert!(apply(&log, &f).is_empty());
    }

    #[test]
    fn the_mcp_key_takes_a_server_or_the_full_tool_name_the_tools_card_shows() {
        let (_d, log) = log_of(&[
            r#"{"type":"assistant","uuid":"a1","timestamp":"2026-12-16T10:00:00Z","message":{"id":"m1","model":"claude-sonnet-5-5","content":[{"type":"tool_use","id":"t1","name":"mcp__kanban__ticket","input":{}}]}}"#.to_string(),
        ]);
        for v in ["kanban", "mcp__kanban__ticket"] {
            let f = Filter {
                query: parse(&format!("mcp:{v}")).unwrap(),
                ..Default::default()
            };
            assert_eq!(apply(&log, &f).len(), 1, "mcp:{v}");
        }
        let f = Filter {
            query: parse("mcp:other").unwrap(),
            ..Default::default()
        };
        assert!(apply(&log, &f).is_empty());
    }

    #[test]
    fn a_quoted_word_with_a_colon_is_free_text_and_round_trips() {
        for text in [
            "\"warning: unused\"",
            "\"https://github.com\"",
            "\"Note: x\" level:error",
        ] {
            let q = parse(text).unwrap_or_else(|e| panic!("{text}: {}", e.message));
            assert!(q.words.iter().all(|w| w.contains(':')), "{text}: {q:?}");
            assert_eq!(parse(&q.to_text()).unwrap(), q, "{text} round trip");
        }
        // an unquoted word with a colon that is no key is still the error that says to quote it
        assert!(parse("https://github.com").is_err());
        // a quoted value after the key stays a term
        assert_eq!(
            parse("agent:\"my agent\"").unwrap().terms,
            [(Key::Agent, "my agent".to_string())]
        );
    }

    #[test]
    fn a_quoted_value_keeps_its_space_and_round_trips() {
        let q = parse(r#"agent:"my agent" fail"#).unwrap();
        assert_eq!(q.terms, vec![(Key::Agent, "my agent".to_string())]);
        assert_eq!(q.words, vec!["fail".to_string()]);
        assert_eq!(parse(&q.to_text()).unwrap(), q);
    }

    #[test]
    fn unicode_and_cjk_queries_parse() {
        let q = parse("agent:审查者 tiếng").unwrap();
        assert_eq!(q.terms[0].1, "审查者");
        assert_eq!(q.words, vec!["tiếng".to_string()]);
    }

    #[test]
    fn counts_and_totals_follow_the_result() {
        let (_d, log) = sample();
        let hits = apply(&log, &Filter::default());
        let c = level_counts(&log, &hits);
        assert_eq!(c, [1, 1, 4, 0]);
        assert_eq!(totals(&log, None), (6, 7));
    }

    #[test]
    fn the_focus_axis_covers_only_the_subagent_period() {
        // 40 subagents of 1 minute each in a 31 hour main session: the axis covers only their run
        let min = 60_000i64;
        let ivs: Vec<(i64, i64)> = (0..40)
            .map(|i| (1_000_000 + i * 2 * min, 1_000_000 + i * 2 * min + min))
            .collect();
        let ax = focus_axis(&ivs, 10 * min).unwrap();
        assert_eq!(ax.start(), 1_000_000);
        assert_eq!(ax.end(), 1_000_000 + 39 * 2 * min + min);
        assert!(ax.end() - ax.start() < 3 * 60 * min);
        assert!(ax.breaks.is_empty());
    }

    #[test]
    fn a_break_between_odd_times_still_lies_inside_the_idle_gap() {
        let min = 60_000i64;
        // the Session board: a run ends 2:58:40 and the next starts 3:52:10 (as minutes from 2:00)
        let end = 58 * min + 40_000;
        let start = 112 * min + 10_000;
        let ivs = vec![(10 * min, end), (start, start + 15 * min), (0, 5 * min)];
        let ax = focus_axis(&ivs, 10 * min).unwrap();
        let b = &ax.breaks[0];
        assert_eq!((b.from, b.to), (65 * min, 110 * min));
        assert!(b.from >= end && b.to <= start);
    }

    #[test]
    fn a_long_idle_gap_becomes_a_break_on_five_minute_marks() {
        let min = 60_000i64;
        let ivs = vec![(0, 20 * min), (65 * min, 85 * min)];
        let ax = focus_axis(&ivs, 10 * min).unwrap();
        assert_eq!(ax.breaks.len(), 1);
        // two minutes of context on each side, edges on a five-minute mark: 25 to 60
        assert_eq!((ax.breaks[0].from, ax.breaks[0].to), (25 * min, 60 * min));
        assert!((ax.breaks[0].x1 - ax.breaks[0].x0 - BREAK_W).abs() < 1e-5);
        assert_eq!(ax.x(ax.end()), 1.0);
        assert_eq!(ax.x(ax.start()), 0.0);
        // a time converts back
        let t = ax.t(ax.x(70 * min));
        assert!((t - 70 * min).abs() < 2_000, "{t}");
    }

    #[test]
    fn a_very_short_run_keeps_a_visible_stretch() {
        let min = 60_000i64;
        let ax = focus_axis(&[(0, 100 * min), (200 * min, 200 * min + 1000)], 10 * min).unwrap();
        let last = ax.segs.last().unwrap();
        assert!(last.x1 - last.x0 >= MIN_SEG_W - 1e-4);
    }

    #[test]
    fn no_intervals_has_no_axis() {
        assert!(focus_axis(&[], 1).is_none());
        let w = whole_axis((5, 5));
        assert!(w.end() > w.start());
    }

    #[test]
    fn token_ticks_are_round_and_inside_the_scale() {
        assert_eq!(token_ticks(28_400_000), vec![10_000_000, 20_000_000]);
        assert!(token_ticks(0).is_empty());
        assert!(token_ticks(999).iter().all(|t| *t < 999));
        let _ = Agent::cost;
    }
}
