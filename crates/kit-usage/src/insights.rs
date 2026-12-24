//! Rates computed from transcript fields. A rate that cannot be computed is `None`: shown as "not recorded", never 0.

use crate::index::Index;
use serde::Serialize;

/// Rates over the sessions read; each is None when it cannot be computed.
#[derive(Debug, Default, Clone, PartialEq, Serialize)]
pub struct Insights {
    /// Main sessions counted.
    pub sessions: usize,
    /// Tool calls per prompt typed: how much the agent did on its own for each thing asked.
    pub automation: Option<f64>,
    /// Tool errors and failed hooks per 100 tool calls.
    pub friction_per_100: Option<f64>,
    /// Sessions whose hooks never failed, over sessions that ran hooks at all.
    pub hooks_clean_rate: Option<f64>,
    /// Hooks that ran without error, over the main sessions counted (subagent files left out).
    pub hooks_ok: u64,
    /// Hooks that reported an error, over the main sessions counted (subagent files left out).
    pub hooks_failed: u64,
    /// Share of finished sessions that ended cleanly (build decision 10): the last assistant turn is not
    /// an API error, no tool call is left without a result, and no tool error, interrupt or failed hook
    /// came after it. Running sessions, cut-off files and sessions with no assistant turn are left out
    /// (the same rule as `ended_cleanly` in `usage sessions`).
    pub ended_cleanly_rate: Option<f64>,
    /// Finished sessions that ended cleanly.
    pub ended_cleanly: usize,
    /// Finished sessions with a clean-end verdict (not cut off, has an assistant turn); the rate base.
    pub finished_sessions: usize,
}

/// Insights over the main sessions read (subagent files left out), with nothing counted as running.
pub fn compute(idx: &Index, include_sandbox: bool) -> Insights {
    // nothing is running at the end of time
    compute_at(idx, include_sandbox, "9999-12-31T00:00:00Z", 0)
}

/// Insights as of now_iso; a session still running is left out of the clean-end rate.
pub fn compute_at(idx: &Index, include_sandbox: bool, now_iso: &str, window_s: i64) -> Insights {
    let (mut finished, mut clean_end) = (0usize, 0usize);
    let (mut calls, mut turns, mut errors) = (0u64, 0u64, 0u64);
    let (mut ok, mut bad) = (0u64, 0u64);
    let (mut with_hooks, mut clean) = (0usize, 0usize);
    let mut n = 0;
    for e in idx.files.values().filter(|e| {
        !e.agg.is_subagent && (include_sandbox || !crate::report::is_sandbox(e.agg.cwd.as_deref()))
    }) {
        let a = &e.agg;
        n += 1;
        if let Some(c) =
            crate::report::ended_cleanly(e, crate::report::is_running(e, now_iso, window_s))
        {
            finished += 1;
            clean_end += c as usize;
        }
        calls += a.tool_calls;
        turns += a.user_turns;
        errors += a.tool_errors + a.hooks_failed;
        ok += a.hooks_ok;
        bad += a.hooks_failed;
        if a.hooks_ok + a.hooks_failed > 0 {
            with_hooks += 1;
            clean += (a.hooks_failed == 0) as usize;
        }
    }
    Insights {
        sessions: n,
        automation: (turns > 0 && calls > 0).then_some(calls as f64 / turns as f64),
        friction_per_100: (calls > 0).then_some(errors as f64 * 100.0 / calls as f64),
        hooks_clean_rate: (with_hooks > 0).then_some(clean as f64 / with_hooks as f64),
        hooks_ok: ok,
        hooks_failed: bad,
        ended_cleanly_rate: (finished > 0).then_some(clean_end as f64 / finished as f64),
        ended_cleanly: clean_end,
        finished_sessions: finished,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::Entry;

    fn entry(calls: u64, turns: u64, errors: u64, hf: u64, ho: u64) -> Entry {
        let mut e = Entry::default();
        e.agg.tool_calls = calls;
        e.agg.user_turns = turns;
        e.agg.tool_errors = errors;
        e.agg.hooks_failed = hf;
        e.agg.hooks_ok = ho;
        e
    }

    #[test]
    fn rates_come_from_counts_and_an_empty_index_has_none() {
        assert_eq!(compute(&Index::default(), true).automation, None);
        let mut i = Index::default();
        i.files.insert("a".into(), entry(40, 4, 3, 1, 5));
        i.files.insert("b".into(), entry(10, 1, 0, 0, 2));
        let r = compute(&i, true);
        assert_eq!(r.automation, Some(10.0)); // 50 calls over 5 prompts
        assert_eq!(r.friction_per_100, Some(8.0)); // (3 + 1) errors over 50 calls
        assert_eq!(r.hooks_clean_rate, Some(0.5));
    }

    #[test]
    fn no_tool_calls_means_no_friction_figure_not_zero() {
        let mut i = Index::default();
        i.files.insert("a".into(), entry(0, 3, 0, 0, 0));
        let r = compute(&i, true);
        assert_eq!(
            (r.friction_per_100, r.automation, r.hooks_clean_rate),
            (None, None, None)
        );
    }
}
