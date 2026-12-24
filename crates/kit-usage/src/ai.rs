//! AI estimates (satisfaction and task outcome). Opt-in, off by default, never silent.
//! The cost is shown before a run; only labels are stored, never the text that was analysed.

use crate::report::{estimate_usd, price_for};
use crate::transcript::ModelTotals;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How satisfied the user seemed with a session, as a label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Satisfaction {
    /// The user seemed pleased with the result.
    Satisfied,
    /// No clear feeling either way.
    Neutral,
    /// The user seemed let down by the result.
    Disappointed,
    /// The user seemed angry.
    Angry,
}

/// Whether a session reached its goal, as a label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// The task was done.
    Completed,
    /// Part of the task was done.
    Partial,
    /// The task was dropped.
    Abandoned,
}

/// What is stored per session: two labels and when. No text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Label {
    /// How satisfied the user seemed in the session, as the model judged it.
    pub satisfaction: Satisfaction,
    /// Whether the session task was completed, partly done or abandoned, as the model judged it.
    pub outcome: Outcome,
    /// The model that gave the labels.
    pub model: String,
    /// The day the labels were made, as a YYYY-MM-DD date.
    pub labelled_at: String,
}

/// All stored labels, keyed by session.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Labels {
    /// Key: session id.
    pub by_session: BTreeMap<String, Label>,
}

/// Settings for the opt-in AI estimates.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct AiSettings {
    /// Off until the user turns it on. Turning it on never runs anything.
    pub enabled: bool,
}

/// What a run would cost, shown before it starts.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RunQuote {
    /// Sessions a run would label.
    pub sessions: usize,
    /// Messages sent to the model, one per session.
    pub messages_sent: usize,
    /// Estimated input tokens the run would send.
    pub est_input_tokens: u64,
    /// Estimated output tokens the run would take.
    pub est_output_tokens: u64,
    /// Estimated cost in USD; None when the model has no price.
    pub est_usd: Option<f64>,
}

/// Input tokens one session's digest takes, about (8,000 characters).
pub const TOKENS_PER_SESSION: u64 = 2500;

/// What a run sends to the model, in words, shown in the dialog and by `usage ai quote`.
pub const WHAT_IS_SENT: &str = "For each session: your first 12 messages (400 characters each), the last 3 assistant replies (300 characters each) and the number of tool errors, at most 8,000 characters. Sent once to the model; not stored.";

/// Quote a run: about `tokens_per_session` input and 60 output tokens per session, on `model`.
pub fn quote(sessions: usize, tokens_per_session: u64, model: &str, day: &str) -> RunQuote {
    let t = ModelTotals {
        input: tokens_per_session * sessions as u64,
        output: 60 * sessions as u64,
        ..Default::default()
    };
    RunQuote {
        sessions,
        messages_sent: sessions,
        est_input_tokens: t.input,
        est_output_tokens: t.output,
        est_usd: price_for(model, day).and(estimate_usd(model, day, &t)),
    }
}

/// Fraction of sessions where the AI label equals the hand label, over the sessions that have both.
/// None when there is no overlap: no sample means no figure, never 0 %.
pub fn agreement(ai: &Labels, hand: &Labels) -> Option<(f64, usize)> {
    let mut same = 0usize;
    let mut n = 0usize;
    for (k, h) in &hand.by_session {
        if let Some(a) = ai.by_session.get(k) {
            n += 1;
            if a.satisfaction == h.satisfaction && a.outcome == h.outcome {
                same += 1;
            }
        }
    }
    (n > 0).then_some((same as f64 / n as f64, n))
}

/// A run needs the opt-in. Without it the answer is an error that says what to do.
pub fn require_opt_in(s: &AiSettings) -> Result<(), String> {
    if s.enabled {
        Ok(())
    } else {
        Err("AI analysis is off. Turn it on in Settings first; a run still asks you before it starts.".into())
    }
}

/// A short digest of a transcript for the model: the user's messages (trimmed) and the last assistant words.
/// It is built at run time from the transcript and sent once; it is never stored anywhere.
pub fn digest(transcript: &[u8], max_chars: usize) -> String {
    if let Some(agy) = crate::antigravity::digest_lines(transcript, max_chars) {
        return agy;
    }
    use serde_json::Value;
    let text_of = |c: &Value| -> String {
        match c {
            Value::String(s) => s.clone(),
            Value::Array(a) => a
                .iter()
                .filter_map(|b| {
                    (b.get("type")?.as_str()? == "text")
                        .then(|| b.get("text")?.as_str().map(String::from))
                        .flatten()
                })
                .collect::<Vec<_>>()
                .join(" "),
            _ => String::new(),
        }
    };
    let clip =
        |s: &str, n: usize| -> String { s.chars().take(n).collect::<String>().replace('\n', " ") };
    let (mut users, mut assistants, mut errors) = (Vec::new(), Vec::new(), 0usize);
    for line in transcript.split(|b| *b == b'\n') {
        let Ok(v) = serde_json::from_slice::<Value>(line) else {
            continue;
        };
        let msg = v.get("message");
        match v.get("type").and_then(Value::as_str) {
            Some("user") => {
                let t = msg
                    .and_then(|m| m.get("content"))
                    .map(text_of)
                    .unwrap_or_default();
                if !t.trim().is_empty() {
                    users.push(clip(&t, 400));
                }
                if let Some(a) = msg.and_then(|m| m.get("content")).and_then(Value::as_array) {
                    errors += a
                        .iter()
                        .filter(|b| b.get("is_error").and_then(Value::as_bool) == Some(true))
                        .count();
                }
            }
            Some("assistant") => {
                let t = msg
                    .and_then(|m| m.get("content"))
                    .map(text_of)
                    .unwrap_or_default();
                if !t.trim().is_empty() {
                    assistants.push(clip(&t, 300));
                }
            }
            _ => {}
        }
    }
    let mut out = format!("User messages: {}. Tool errors: {errors}.\n", users.len());
    for u in users.iter().take(12) {
        out.push_str(&format!("USER: {u}\n"));
    }
    for a in assistants.iter().rev().take(3).rev() {
        out.push_str(&format!("ASSISTANT: {a}\n"));
    }
    out.chars().take(max_chars).collect()
}

/// The instruction sent with one session's digest to ask for its two labels.
pub const PROMPT: &str = "You label one coding-assistant session from a short digest. Answer with ONE line of JSON and nothing else: {\"satisfaction\":\"satisfied|neutral|disappointed|angry\",\"outcome\":\"completed|partial|abandoned\"}. satisfaction is how the user seems to feel at the end; outcome is whether the task they asked for got done.\n\nDIGEST:\n";

/// Read the model's answer. Anything that is not exactly the two labels is refused (None), so garbage is never stored.
pub fn parse_labels(answer: &str) -> Option<(Satisfaction, Outcome)> {
    let start = answer.find('{')?;
    let end = answer.rfind('}')?;
    let v: serde_json::Value = serde_json::from_str(answer.get(start..=end)?).ok()?;
    let sat = serde_json::from_value(v.get("satisfaction")?.clone()).ok()?;
    let out = serde_json::from_value(v.get("outcome")?.clone()).ok()?;
    Some((sat, out))
}

/// One labelling call through `backend` (a closure, so tests use a stub and the CLI uses `claude -p`).
pub fn label_one(
    backend: &dyn Fn(&str) -> Result<String, String>,
    transcript: &[u8],
    model: &str,
    at: &str,
) -> Result<Label, String> {
    let d = digest(transcript, 8000);
    let answer = backend(&format!("{PROMPT}{d}"))?;
    let (satisfaction, outcome) = parse_labels(&answer).ok_or_else(|| {
        "The model's answer was not the two labels; nothing was stored.".to_string()
    })?;
    Ok(Label {
        satisfaction,
        outcome,
        model: model.into(),
        labelled_at: at.into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lab(s: Satisfaction, o: Outcome) -> Label {
        Label {
            satisfaction: s,
            outcome: o,
            model: "m".into(),
            labelled_at: "2026-12-14".into(),
        }
    }

    #[test]
    fn off_by_default_and_a_run_needs_the_opt_in() {
        let s = AiSettings::default();
        assert!(!s.enabled);
        assert!(require_opt_in(&s).is_err());
        assert!(require_opt_in(&AiSettings { enabled: true }).is_ok());
    }

    #[test]
    fn the_quote_has_a_count_and_a_cost_before_any_run() {
        let q = quote(112, 4000, "claude-haiku-5-5", "2026-12-14");
        assert_eq!((q.sessions, q.messages_sent), (112, 112));
        assert!(q.est_usd.unwrap() > 0.0);
        assert!(quote(3, 4000, "unknown-model", "2026-12-14")
            .est_usd
            .is_none());
    }

    #[test]
    fn agreement_counts_only_sessions_with_both_labels_and_is_none_without_overlap() {
        let mut ai = Labels::default();
        let mut hand = Labels::default();
        assert_eq!(agreement(&ai, &hand), None);
        ai.by_session
            .insert("a".into(), lab(Satisfaction::Satisfied, Outcome::Completed));
        ai.by_session
            .insert("b".into(), lab(Satisfaction::Angry, Outcome::Abandoned));
        hand.by_session
            .insert("a".into(), lab(Satisfaction::Satisfied, Outcome::Completed));
        hand.by_session
            .insert("b".into(), lab(Satisfaction::Neutral, Outcome::Abandoned));
        hand.by_session
            .insert("c".into(), lab(Satisfaction::Neutral, Outcome::Partial));
        assert_eq!(agreement(&ai, &hand), Some((0.5, 2)));
    }

    #[test]
    fn the_digest_is_built_from_text_and_the_label_keeps_none_of_it() {
        let t = concat!(
            r#"{"type":"user","message":{"role":"user","content":"please fix the build"}}"#,
            "\n",
            r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"done, tests pass"}]}}"#,
            "\n",
        );
        let d = digest(t.as_bytes(), 8000);
        assert!(d.contains("please fix the build") && d.contains("done, tests pass"));
        let stub = |p: &str| -> Result<String, String> {
            assert!(p.contains("please fix the build"));
            Ok("```json\n{\"satisfaction\":\"satisfied\",\"outcome\":\"completed\"}\n```".into())
        };
        let l = label_one(&stub, t.as_bytes(), "haiku", "2026-12-14").unwrap();
        assert!(!serde_json::to_string(&l).unwrap().contains("fix the build"));
        assert_eq!(
            (l.satisfaction, l.outcome),
            (Satisfaction::Satisfied, Outcome::Completed)
        );
    }

    #[test]
    fn a_garbage_or_failed_answer_stores_nothing() {
        assert!(parse_labels("I think they were happy").is_none());
        assert!(parse_labels(r#"{"satisfaction":"ecstatic","outcome":"completed"}"#).is_none());
        let bad = |_: &str| -> Result<String, String> { Ok("nope".into()) };
        assert!(label_one(&bad, b"", "m", "t").is_err());
        let down =
            |_: &str| -> Result<String, String> { Err("auth failed: log in with `claude`".into()) };
        assert_eq!(
            label_one(&down, b"", "m", "t").unwrap_err(),
            "auth failed: log in with `claude`"
        );
    }

    #[test]
    fn a_stored_label_holds_no_text_fields() {
        let j = serde_json::to_string(&lab(Satisfaction::Satisfied, Outcome::Completed)).unwrap();
        assert_eq!(
            j,
            r#"{"satisfaction":"satisfied","outcome":"completed","model":"m","labelled_at":"2026-12-14"}"#
        );
    }

    #[test]
    fn the_dialog_text_says_what_is_sent_and_how_much_one_session_takes() {
        // TC-81: the words the user reads match what the digest does
        assert!(WHAT_IS_SENT.contains("first 12 messages"));
        assert!(WHAT_IS_SENT.contains("400 characters"));
        assert!(WHAT_IS_SENT.contains("8,000 characters"));
        assert!(WHAT_IS_SENT.contains("not stored"));
        assert_eq!(TOKENS_PER_SESSION, 2500);
    }
}
