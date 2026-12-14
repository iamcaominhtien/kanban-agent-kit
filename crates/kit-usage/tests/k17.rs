//! Regression tests for the data-layer gaps the KAK-17 cases found (KAK-28, tester round findings).

use kit_usage::index::{Index, INDEX_VERSION};
use kit_usage::live::Follower;
use kit_usage::{report, ModelTotals, SessionAgg};
use std::path::Path;

fn refreshed(root: &Path) -> Index {
    let mut idx = Index {
        version: INDEX_VERSION,
        ..Default::default()
    };
    idx.refresh(root).unwrap();
    idx
}

fn rec(sid: &str, id: &str, ts: &str, model: &str, input: u64, cwd: &str) -> String {
    format!(
        r#"{{"type":"assistant","sessionId":"{sid}","cwd":"{cwd}","timestamp":"{ts}","message":{{"id":"{id}","model":"{model}","content":[],"usage":{{"input_tokens":{input},"output_tokens":0}}}}}}"#
    )
}

fn write(root: &Path, rel: &str, lines: &[String]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, format!("{}\n", lines.join("\n"))).unwrap();
}

/// TC-7: a cost-state that goes down keeps the last record and says so.
#[test]
fn a_cost_state_that_goes_down_is_flagged() {
    let d = tempfile::tempdir().unwrap();
    let cs = |usd: f64| format!(r#"{{"type":"cost-state","sessionId":"s1","totalCostUSD":{usd}}}"#);
    write(
        d.path(),
        "-p/s1.jsonl",
        &[
            rec(
                "s1",
                "m1",
                "2026-11-01T10:00:00Z",
                "claude-sonnet-4-6",
                1,
                "/w/p",
            ),
            cs(10.0),
            cs(14.0),
            cs(3.0),
        ],
    );
    let rows = report::sessions(&refreshed(d.path()), "2027-01-01T00:00:00Z", 120);
    assert_eq!(rows[0].cost.usd, Some(3.0));
    assert!(rows[0].cost.note.unwrap().contains("went down"));
}

/// TC-14, TC-31: an old version that did not split cache writes shows the split as null, never 0.
#[test]
fn an_unsplit_cache_write_has_a_null_split_in_json_and_round_trips() {
    let mut a = SessionAgg::default();
    let line = r#"{"type":"assistant","sessionId":"s","timestamp":"2026-11-01T10:00:00Z","message":{"id":"m","model":"claude-sonnet-4-6","content":[],"usage":{"input_tokens":1,"output_tokens":1,"cache_creation_input_tokens":500}}}"#;
    a.feed(format!("{line}\n").as_bytes());
    let t = &a.models["claude-sonnet-4-6"];
    assert_eq!(t.cache_write_unsplit, 500);
    let v = serde_json::to_value(t).unwrap();
    assert!(v["cache_write_5m"].is_null() && v["cache_write_1h"].is_null());
    assert_eq!(v["cache_write_unsplit"], 500);
    let back: ModelTotals = serde_json::from_value(v).unwrap();
    assert_eq!(back.cache_write_unsplit, 500);
    assert_eq!(back.cache_write_5m, 0);
    // a split record keeps real numbers
    let split = ModelTotals {
        cache_write_5m: 7,
        cache_write_1h: 0,
        ..Default::default()
    };
    assert_eq!(serde_json::to_value(split).unwrap()["cache_write_1h"], 0);
}

/// TC-16: nothing written and no cost-state is "no usage", not an estimated $0.00.
#[test]
fn a_session_with_no_usage_and_no_cost_state_has_no_cost() {
    let d = tempfile::tempdir().unwrap();
    write(
        d.path(),
        "-p/s1.jsonl",
        &[r#"{"type":"user","sessionId":"s1","cwd":"/w/p","timestamp":"2026-11-01T10:00:00Z","message":{"role":"user","content":"hi"}}"#.to_string()],
    );
    let rows = report::sessions(&refreshed(d.path()), "2027-01-01T00:00:00Z", 120);
    assert_eq!(rows[0].cost.usd, None);
    assert_eq!(rows[0].cost.source, "no-usage");
}

/// TC-26, TC-27: worktrees of one repository are one project; two repositories whose encoded
/// folder names collide are two.
#[test]
fn projects_are_repositories_not_folder_names() {
    let d = tempfile::tempdir().unwrap();
    let m = "claude-sonnet-4-6";
    write(
        d.path(),
        "-work-r1/a.jsonl",
        &[rec("a", "m1", "2026-11-01T10:00:00Z", m, 1000, "/work/r1")],
    );
    write(
        d.path(),
        "-work-r1--claude-worktrees-w1/b.jsonl",
        &[rec(
            "b",
            "m2",
            "2026-11-01T10:00:00Z",
            m,
            2000,
            "/work/r1/.claude/worktrees/w1",
        )],
    );
    // two repositories, one encoded folder name
    write(
        d.path(),
        "-work-a-b-c/c.jsonl",
        &[rec(
            "c",
            "m3",
            "2026-11-01T10:00:00Z",
            m,
            4000,
            "/work/a-b/c",
        )],
    );
    write(
        d.path(),
        "-work-a-b-c/d.jsonl",
        &[rec(
            "d",
            "m4",
            "2026-11-01T10:00:00Z",
            m,
            8000,
            "/work/a/b-c",
        )],
    );
    let t = report::totals(&refreshed(d.path()), true);
    assert_eq!(
        t.by_project["/work/r1"].input,
        3000,
        "{:?}",
        t.by_project.keys()
    );
    assert_eq!(t.by_project["/work/a-b/c"].input, 4000);
    assert_eq!(t.by_project["/work/a/b-c"].input, 8000);
    assert_eq!(t.by_project.len(), 3);
}

/// TC-25: `agents` counts the main agent and its subagent files.
#[test]
fn agents_counts_main_plus_subagent_files() {
    let d = tempfile::tempdir().unwrap();
    let m = "claude-sonnet-4-6";
    write(
        d.path(),
        "-p/s1.jsonl",
        &[rec("s1", "m1", "2026-11-01T10:00:00Z", m, 1, "/w/p")],
    );
    write(
        d.path(),
        "-p/s1/subagents/agent-a.jsonl",
        &[rec("s1", "m2", "2026-11-01T10:00:00Z", m, 1, "/w/p")],
    );
    write(
        d.path(),
        "-p/s1/subagents/agent-b.jsonl",
        &[rec("s1", "m3", "2026-11-01T10:00:00Z", m, 1, "/w/p")],
    );
    let rows = report::sessions(&refreshed(d.path()), "2027-01-01T00:00:00Z", 120);
    assert_eq!(rows[0].agents, 3);
}

/// TC-13: the report says how many parts have no price, so a total can say it leaves them out.
#[test]
fn a_group_counts_the_parts_without_a_price() {
    let d = tempfile::tempdir().unwrap();
    write(
        d.path(),
        "-p/s1.jsonl",
        &[rec(
            "s1",
            "m1",
            "2026-11-01T10:00:00Z",
            "gpt-weird-9",
            10,
            "/w/p",
        )],
    );
    write(
        d.path(),
        "-q/s2.jsonl",
        &[rec(
            "s2",
            "m2",
            "2026-11-01T10:00:00Z",
            "claude-sonnet-4-6",
            10,
            "/w/q",
        )],
    );
    let idx = refreshed(d.path());
    let rows = report::sessions(&idx, "2027-01-01T00:00:00Z", 120);
    let weird = rows.iter().find(|r| r.session_id == "s1").unwrap();
    assert_eq!(weird.unpriced_models, 1);
    let c = report::cost_totals(&idx, "2027-01-01T00:00:00Z", 120, true);
    assert_eq!(c.by_model["gpt-weird-9"].unpriced, 1);
    assert_eq!(c.by_model["claude-sonnet-4-6"].unpriced, 0);
}

/// TC-57: a clock gone wrong is flagged and its usage is kept off the real days.
#[test]
fn dates_before_2000_or_after_tomorrow_are_suspect() {
    let d = tempfile::tempdir().unwrap();
    let m = "claude-sonnet-4-6";
    write(
        d.path(),
        "-p/s1.jsonl",
        &[rec("s1", "m1", "2099-01-01T10:00:00Z", m, 10, "/w/p")],
    );
    write(
        d.path(),
        "-q/s2.jsonl",
        &[rec("s2", "m2", "1970-01-01T00:00:00Z", m, 10, "/w/q")],
    );
    write(
        d.path(),
        "-r/s3.jsonl",
        &[rec("s3", "m3", "2026-11-01T10:00:00Z", m, 10, "/w/r")],
    );
    let idx = refreshed(d.path());
    let rows = report::sessions(&idx, "2027-01-01T00:00:00Z", 120);
    let flag = |id: &str| {
        rows.iter()
            .find(|r| r.session_id == id)
            .unwrap()
            .date_suspect
    };
    assert!(flag("s1") && flag("s2") && !flag("s3"));
    let t = report::totals(&idx, true);
    assert_eq!(t.by_day["check date"].input, 20);
    let day = kit_usage::transcript::local_day("2026-11-01T10:00:00Z").unwrap();
    assert_eq!(t.by_day[&day].input, 10);
    assert!(!t.by_day.contains_key("2099-01-01"));
}

/// TC-42: another file of the same size in place of a transcript is read again, by the index and
/// by the live follower.
#[test]
fn a_same_size_replacement_is_read_again() {
    let d = tempfile::tempdir().unwrap();
    let m = "claude-sonnet-4-6";
    write(
        d.path(),
        "-p/s1.jsonl",
        &[rec("s1", "m1", "2026-11-01T10:00:00Z", m, 111, "/w/p")],
    );
    let mut idx = refreshed(d.path());
    let size = std::fs::metadata(d.path().join("-p/s1.jsonl"))
        .unwrap()
        .len();
    // a different file of exactly the same size
    write(
        d.path(),
        "-p/s1.jsonl",
        &[rec("s1", "m1", "2026-11-01T10:00:00Z", m, 222, "/w/p")],
    );
    assert_eq!(
        std::fs::metadata(d.path().join("-p/s1.jsonl"))
            .unwrap()
            .len(),
        size
    );
    let st = idx.refresh(d.path()).unwrap();
    assert!(st.bytes_read > 0);
    assert_eq!(report::totals(&idx, true).by_model[m].input, 222);

    let mut f = Follower::new(d.path().join("-p/s1.jsonl"));
    f.poll().unwrap();
    write(
        d.path(),
        "-p/s1.jsonl",
        &[rec("s1", "m1", "2026-11-01T10:00:00Z", m, 333, "/w/p")],
    );
    let delta = f.poll().unwrap();
    assert!(delta.restarted);
    assert_eq!(f.agg.models[m].input, 333);
}

/// TC-51: a temp file that a killed run left is removed on the next save, a fresh one is spared.
#[test]
fn stale_index_temp_files_are_cleaned_on_save() {
    let d = tempfile::tempdir().unwrap();
    let idx_path = d.path().join("usage-index.json");
    let stale = d.path().join("usage-index.tmp99999");
    let fresh = d.path().join("usage-index.tmp88888");
    std::fs::write(&stale, "x").unwrap();
    std::fs::write(&fresh, "x").unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    std::fs::OpenOptions::new()
        .write(true)
        .open(&stale)
        .unwrap()
        .set_modified(old)
        .unwrap();
    Index {
        version: INDEX_VERSION,
        ..Default::default()
    }
    .save(&idx_path)
    .unwrap();
    assert!(!stale.exists());
    assert!(fresh.exists());
}

/// TC-55, TC-92: lines that are not records are counted, blank lines are not.
#[test]
fn skipped_lines_are_counted() {
    let mut a = SessionAgg::default();
    let deep = format!("{}1{}", "[".repeat(10_000), "]".repeat(10_000));
    let text = format!(
        "{}\n\n   \nnot json\n{}\n\u{0}\n",
        rec(
            "s",
            "m1",
            "2026-11-01T10:00:00Z",
            "claude-sonnet-4-6",
            1,
            "/w/p"
        ),
        deep
    );
    a.feed(text.as_bytes());
    assert_eq!(a.skipped_lines, 3);
    assert_eq!(
        a.first_skipped_line,
        Some(4),
        "blank lines count in the line number"
    );
    assert_eq!(a.models["claude-sonnet-4-6"].input, 1);
}

/// TC-70: without a per-source breakdown in both runs there is no pieces_delta.
#[test]
fn compare_has_no_pieces_delta_without_a_breakdown() {
    let mut s = kit_usage::runs::RunStore::default();
    let a = s.add("t", "A", 100, "model", vec![]);
    let b = s.add("t", "B", 150, "model", vec![]);
    let c = s.compare(a, b).unwrap();
    assert_eq!(c.delta, 50);
    assert_eq!(c.pieces_delta, None);
}

/// TC-50: what a saved index file is.
#[test]
fn an_index_file_is_missing_ok_newer_or_unreadable() {
    use kit_usage::index::{inspect, IndexFile};
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("i.json");
    assert_eq!(inspect(&f), IndexFile::Missing);
    std::fs::write(&f, "{ nope").unwrap();
    assert_eq!(inspect(&f), IndexFile::Unreadable);
    std::fs::write(
        &f,
        format!(r#"{{"version":{},"files":{{}}}}"#, INDEX_VERSION + 5),
    )
    .unwrap();
    assert_eq!(inspect(&f), IndexFile::Newer(INDEX_VERSION + 5));
    Index {
        version: INDEX_VERSION,
        ..Default::default()
    }
    .save(&f)
    .unwrap();
    assert_eq!(inspect(&f), IndexFile::Ok);
}

/// TC-11: an estimate names the price table and the day it was read.
#[test]
fn an_estimate_names_its_price_table_and_date() {
    let d = tempfile::tempdir().unwrap();
    write(
        d.path(),
        "-p/s1.jsonl",
        &[rec(
            "s1",
            "m1",
            "2026-11-01T10:00:00Z",
            "claude-sonnet-4-6",
            1000,
            "/w/p",
        )],
    );
    let rows = report::sessions(&refreshed(d.path()), "2027-01-01T00:00:00Z", 120);
    let v = serde_json::to_value(&rows[0].cost).unwrap();
    assert_eq!(v["source"], "estimate");
    assert!(v["price_table"].as_str().unwrap().starts_with("https://"));
    assert_eq!(v["price_table_date"], report::PRICE_TABLE_DATE);
}

/// TC-12: the rate valid on the session's day is used; before the first row there is no price.
#[test]
fn the_price_row_valid_on_the_day_is_used_and_an_earlier_day_has_none() {
    use report::{price_for_in, Price};
    let row = |from: &'static str, input: f64| Price {
        prefix: "claude-x",
        from,
        input,
        output: 0.0,
        cache_read: 0.0,
        cache_write_5m: 0.0,
        cache_write_1h: 0.0,
    };
    let table = [row("2026-01-01", 3.0), row("2026-06-01", 2.0)];
    assert_eq!(
        price_for_in(&table, "claude-x-1", "2026-03-01")
            .unwrap()
            .input,
        3.0
    );
    assert_eq!(
        price_for_in(&table, "claude-x-1", "2026-06-01")
            .unwrap()
            .input,
        2.0
    );
    assert!(price_for_in(&table, "claude-x-1", "2025-12-31").is_none());
    // the real table: a session from before its first row is not priced
    let d = tempfile::tempdir().unwrap();
    write(
        d.path(),
        "-p/s1.jsonl",
        &[rec(
            "s1",
            "m1",
            "2019-05-01T10:00:00Z",
            "claude-sonnet-4-6",
            1000,
            "/w/p",
        )],
    );
    let rows = report::sessions(&refreshed(d.path()), "2027-01-01T00:00:00Z", 120);
    assert_eq!((rows[0].cost.usd, rows[0].cost.source), (None, "unknown"));
}

fn tool_error() -> String {
    r#"{"type":"user","sessionId":"s1","cwd":"/w/p","timestamp":"2026-11-01T10:00:10Z","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t","is_error":true,"content":"x"}]}}"#.to_string()
}

/// TC-36: ended cleanly (build decision 10): the last assistant turn is not followed by a tool error or an interrupt.
#[test]
fn ended_cleanly_follows_the_last_assistant_turn_and_leaves_running_sessions_out() {
    let d = tempfile::tempdir().unwrap();
    let m = "claude-sonnet-4-6";
    write(
        d.path(),
        "-p/clean.jsonl",
        &[rec("clean", "m1", "2026-11-01T10:00:00Z", m, 1, "/w/p")],
    );
    // an error in the middle is answered by the next assistant turn: still clean
    write(
        d.path(),
        "-p/recovered.jsonl",
        &[
            rec("recovered", "m2", "2026-11-01T10:00:00Z", m, 1, "/w/p"),
            tool_error().replace("s1", "recovered"),
            rec("recovered", "m3", "2026-11-01T10:00:20Z", m, 1, "/w/p"),
        ],
    );
    write(
        d.path(),
        "-p/failed.jsonl",
        &[
            rec("failed", "m4", "2026-11-01T10:00:00Z", m, 1, "/w/p"),
            tool_error().replace("s1", "failed"),
        ],
    );
    let interrupted = r#"{"type":"user","sessionId":"intr","cwd":"/w/p","timestamp":"2026-11-01T10:00:10Z","message":{"role":"user","content":[{"type":"text","text":"[Request interrupted by user]"}]}}"#;
    write(
        d.path(),
        "-p/intr.jsonl",
        &[
            rec("intr", "m5", "2026-11-01T10:00:00Z", m, 1, "/w/p"),
            interrupted.to_string(),
        ],
    );
    write(
        d.path(),
        "-p/noassistant.jsonl",
        &[r#"{"type":"user","sessionId":"noassistant","cwd":"/w/p","timestamp":"2026-11-01T10:00:00Z","message":{"role":"user","content":"hi"}}"#.to_string()],
    );
    write(
        d.path(),
        "-p/live.jsonl",
        &[
            rec("live", "m6", "2026-11-01T10:01:20Z", m, 1, "/w/p"),
            tool_error()
                .replace("s1", "live")
                .replace("10:00:10", "10:01:25"),
        ],
    );
    let idx = refreshed(d.path());
    // `live` was written a few seconds before `now`: it runs and is not counted
    let now = "2026-11-01T10:01:30Z";
    let rows = report::sessions(&idx, now, 60);
    let ec = |id: &str| {
        rows.iter()
            .find(|r| r.session_id == id)
            .unwrap()
            .ended_cleanly
    };
    assert_eq!(ec("noassistant"), None);
    // all of these were written within the window too, so a late `now` is used for the finished ones
    let late = report::sessions(&idx, "2027-01-01T00:00:00Z", 120);
    let ecl = |id: &str| {
        late.iter()
            .find(|r| r.session_id == id)
            .unwrap()
            .ended_cleanly
    };
    assert_eq!(ecl("clean"), Some(true));
    assert_eq!(ecl("recovered"), Some(true));
    assert_eq!(ecl("failed"), Some(false));
    assert_eq!(ecl("intr"), Some(false));
    assert_eq!(ecl("live"), Some(false));
    assert_eq!(
        ec("live"),
        None,
        "a running session is not counted as failed"
    );
    let i = kit_usage::insights::compute(&idx, true);
    assert_eq!((i.ended_cleanly, i.finished_sessions), (2, 5));
    assert!((i.ended_cleanly_rate.unwrap() - 0.4).abs() < 1e-9);
    let running = kit_usage::insights::compute_at(&idx, true, now, 120);
    assert_eq!(
        running.finished_sessions, 0,
        "everything was written within 120 s of `now`"
    );
}

/// TC-37: running means written in the last 120 s and no end marker (a cost-state as the last record).
#[test]
fn a_recent_session_that_ended_with_a_cost_state_is_not_running() {
    let d = tempfile::tempdir().unwrap();
    let m = "claude-sonnet-4-6";
    let cs = r#"{"type":"cost-state","sessionId":"done","totalCostUSD":1.5}"#.to_string();
    write(
        d.path(),
        "-p/done.jsonl",
        &[rec("done", "m1", "2026-11-01T10:00:00Z", m, 1, "/w/p"), cs],
    );
    write(
        d.path(),
        "-p/going.jsonl",
        &[rec("going", "m2", "2026-11-01T10:00:00Z", m, 1, "/w/p")],
    );
    let rows = report::sessions(&refreshed(d.path()), "2026-11-01T10:00:30Z", 120);
    let done = rows.iter().find(|r| r.session_id == "done").unwrap();
    assert!(!done.running);
    assert_eq!((done.cost.usd, done.cost.source), (Some(1.5), "cost-state"));
    let going = rows.iter().find(|r| r.session_id == "going").unwrap();
    assert!(going.running);
    assert_eq!(going.cost.source, "pending");
    assert!(going.cost.note.unwrap().contains("not final"));
}

/// TC-59: each row says in how many sessions the item was loaded and in how many it was used.
#[test]
fn loaded_rows_count_sessions() {
    use kit_core::{Item, Kind};
    let item = |name: &str| Item {
        kind: Kind::Skill,
        name: name.into(),
        source: String::new(),
        scope: "user".into(),
        enabled: true,
        est_tokens: 100,
        est_source: String::new(),
        controllable: "yes".into(),
        note: None,
    };
    let d = tempfile::tempdir().unwrap();
    let skill = |sid: &str, id: &str, name: &str| {
        format!(
            r#"{{"type":"assistant","sessionId":"{sid}","cwd":"/w/p","timestamp":"2026-11-01T10:00:00Z","message":{{"id":"{id}","model":"claude-sonnet-4-6","content":[{{"type":"tool_use","id":"t-{id}","name":"Skill","input":{{"skill":"{name}"}}}}],"usage":{{"input_tokens":1,"output_tokens":1}}}}}}"#
        )
    };
    write(
        d.path(),
        "-p/a.jsonl",
        &[skill("a", "m1", "kk-ship"), skill("a", "m2", "kk-ship")],
    );
    write(d.path(), "-p/b.jsonl", &[skill("b", "m3", "kk-ship")]);
    write(
        d.path(),
        "-p/c.jsonl",
        &[rec(
            "c",
            "m4",
            "2026-11-01T10:00:00Z",
            "claude-sonnet-4-6",
            1,
            "/w/p",
        )],
    );
    let rows =
        kit_usage::loaded::loaded_vs_used(&[item("kk-ship"), item("idle")], &refreshed(d.path()));
    assert_eq!(
        (
            rows[0].used,
            rows[0].used_in_sessions,
            rows[0].sessions_read
        ),
        (3, 2, 3)
    );
    assert_eq!(
        (
            rows[1].used,
            rows[1].used_in_sessions,
            rows[1].sessions_read
        ),
        (0, 0, 3)
    );
}

/// Advisor: a subagent whose cwd differs from its parent's is in its parent's project, in tokens as in cost.
#[test]
fn a_subagent_belongs_to_its_parents_project_in_tokens_and_cost() {
    let d = tempfile::tempdir().unwrap();
    let m = "claude-sonnet-4-6";
    write(
        d.path(),
        "-w-p/s1.jsonl",
        &[rec("s1", "m1", "2026-11-01T10:00:00Z", m, 1000, "/w/p")],
    );
    write(
        d.path(),
        "-w-p/s1/subagents/agent-a.jsonl",
        &[rec(
            "s1",
            "m2",
            "2026-11-01T10:00:00Z",
            m,
            500_000,
            "/w/p/sub",
        )],
    );
    let idx = refreshed(d.path());
    let t = report::totals(&idx, true);
    let c = report::cost_totals(&idx, "2027-01-01T00:00:00Z", 120, true);
    assert_eq!(
        t.by_project.keys().collect::<Vec<_>>(),
        c.by_project.keys().collect::<Vec<_>>()
    );
    assert_eq!(t.by_project["/w/p"].input, 501_000);
}

/// Advisor: only the files this tool writes (`<stem>.tmp<pid>`) are cleaned; a user's `.tmpl` survives.
#[test]
fn only_our_own_temp_files_are_cleaned() {
    let d = tempfile::tempdir().unwrap();
    let idx_path = d.path().join("notes.json");
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    let mut theirs = Vec::new();
    for n in ["notes.tmpl", "notes.tmp.backup", "notes.tmp"] {
        let p = d.path().join(n);
        std::fs::write(&p, "keep").unwrap();
        std::fs::OpenOptions::new()
            .write(true)
            .open(&p)
            .unwrap()
            .set_modified(old)
            .unwrap();
        theirs.push(p);
    }
    let ours = d.path().join("notes.tmp4242");
    std::fs::write(&ours, "x").unwrap();
    std::fs::OpenOptions::new()
        .write(true)
        .open(&ours)
        .unwrap()
        .set_modified(old)
        .unwrap();
    Index {
        version: INDEX_VERSION,
        ..Default::default()
    }
    .save(&idx_path)
    .unwrap();
    assert!(!ours.exists());
    assert!(theirs.iter().all(|p| p.exists()));
}

/// Advisor: an index that exists but cannot be read is reported as such, never as missing.
#[cfg(unix)]
#[test]
fn an_unreadable_index_file_is_not_missing() {
    use kit_usage::index::{inspect, IndexFile};
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("i.json");
    Index {
        version: INDEX_VERSION,
        ..Default::default()
    }
    .save(&f)
    .unwrap();
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o000)).unwrap();
    let r = inspect(&f);
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(r, IndexFile::Unreadable);
}

/// Advisor: a date near the edge is judged by its local day, in every time zone.
#[test]
fn the_date_flag_and_the_day_bucket_agree() {
    use kit_usage::transcript::{bucket_day_label, date_is_suspect, utc_bucket};
    for ts in [
        "2000-01-01T12:00:00Z",
        "1999-12-31T23:59:00Z",
        "2026-11-01T12:00:00Z",
        "2099-01-01T00:00:00Z",
    ] {
        let label = bucket_day_label(&utc_bucket(ts).unwrap());
        assert_eq!(date_is_suspect(ts), label == "check date", "{ts}");
    }
}

fn raw_assistant(sid: &str, id: &str, ts: &str, extra: &str, model: &str, content: &str) -> String {
    format!(
        r#"{{"type":"assistant",{extra}"sessionId":"{sid}","cwd":"/w/p","timestamp":"{ts}","message":{{"id":"{id}","model":"{model}","content":{content},"usage":{{"input_tokens":1,"output_tokens":1}}}}}}"#
    )
}

/// Advisor: an API error, a tool call that never got its result and a failed hook are not clean endings.
#[test]
fn an_api_error_a_dangling_tool_call_and_a_failed_hook_are_not_clean() {
    let d = tempfile::tempdir().unwrap();
    let m = "claude-sonnet-4-6";
    write(
        d.path(),
        "-p/ok.jsonl",
        &[rec("ok", "m1", "2026-11-01T10:00:00Z", m, 1, "/w/p")],
    );
    write(
        d.path(),
        "-p/apierr.jsonl",
        &[
            rec("apierr", "m2", "2026-11-01T10:00:00Z", m, 1, "/w/p"),
            raw_assistant(
                "apierr",
                "m3",
                "2026-11-01T10:00:10Z",
                r#""isApiErrorMessage":true,"#,
                "<synthetic>",
                r#"[{"type":"text","text":"API Error: 500"}]"#,
            ),
        ],
    );
    write(
        d.path(),
        "-p/dangling.jsonl",
        &[raw_assistant(
            "dangling",
            "m4",
            "2026-11-01T10:00:00Z",
            "",
            m,
            r#"[{"type":"tool_use","id":"t1","name":"Bash","input":{}}]"#,
        )],
    );
    let hook = r#"{"type":"system","subtype":"stop_hook_summary","sessionId":"hooked","timestamp":"2026-11-01T10:00:20Z","hookCount":1,"hookErrors":["x"]}"#;
    write(
        d.path(),
        "-p/hooked.jsonl",
        &[
            rec("hooked", "m5", "2026-11-01T10:00:00Z", m, 1, "/w/p"),
            hook.to_string(),
        ],
    );
    // a tool call that did get its result and then a final answer: clean
    let result = r#"{"type":"user","sessionId":"answered","cwd":"/w/p","timestamp":"2026-11-01T10:00:05Z","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t1","content":"x"}]}}"#;
    write(
        d.path(),
        "-p/answered.jsonl",
        &[
            raw_assistant(
                "answered",
                "m6",
                "2026-11-01T10:00:00Z",
                "",
                m,
                r#"[{"type":"tool_use","id":"t1","name":"Bash","input":{}}]"#,
            ),
            result.to_string(),
            rec("answered", "m7", "2026-11-01T10:00:10Z", m, 1, "/w/p"),
        ],
    );
    let rows = report::sessions(&refreshed(d.path()), "2027-01-01T00:00:00Z", 120);
    let ec = |id: &str| {
        rows.iter()
            .find(|r| r.session_id == id)
            .unwrap()
            .ended_cleanly
    };
    assert_eq!(ec("ok"), Some(true));
    assert_eq!(ec("answered"), Some(true));
    assert_eq!(ec("apierr"), Some(false));
    assert_eq!(ec("dangling"), Some(false));
    assert_eq!(ec("hooked"), Some(false));
}

/// TC-36: a file whose last line is cut off is not judged.
#[test]
fn a_cut_off_last_line_has_no_ended_cleanly() {
    let (_d, root) = {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("-p");
        std::fs::create_dir_all(&p).unwrap();
        let full = rec(
            "cut",
            "m1",
            "2026-11-01T10:00:00Z",
            "claude-sonnet-4-6",
            1,
            "/w/p",
        );
        std::fs::write(p.join("cut.jsonl"), format!("{full}\n{}", &full[..40])).unwrap();
        let r = d.path().to_path_buf();
        (d, r)
    };
    let rows = report::sessions(&refreshed(&root), "2027-01-01T00:00:00Z", 120);
    assert_eq!(rows[0].ended_cleanly, None);
}

/// Advisor: the sandbox filter and the project of a subagent follow its main transcript.
#[test]
fn a_subagent_follows_its_mains_sandbox_status_and_orphans_have_an_unknown_cost() {
    let d = tempfile::tempdir().unwrap();
    let m = "claude-sonnet-4-6";
    // a sandbox main whose subagent runs in a real-looking worktree
    write(
        d.path(),
        "-tmp-x/s1.jsonl",
        &[rec(
            "s1",
            "m1",
            "2026-11-01T10:00:00Z",
            m,
            1000,
            "/private/tmp/x",
        )],
    );
    write(
        d.path(),
        "-tmp-x/s1/subagents/agent-a.jsonl",
        &[rec(
            "s1",
            "m2",
            "2026-11-01T10:00:00Z",
            m,
            500,
            "/w/real/.claude/worktrees/a",
        )],
    );
    // a real project with an orphan subagent folder
    write(
        d.path(),
        "-w-p/s2.jsonl",
        &[rec("s2", "m3", "2026-11-01T10:00:00Z", m, 1000, "/w/p")],
    );
    write(
        d.path(),
        "-w-p/orph/subagents/agent-x.jsonl",
        &[rec("orph", "m4", "2026-11-01T10:00:00Z", m, 1000, "/w/p")],
    );
    write(
        d.path(),
        "-w-p/orph/subagents/agent-x.meta.json",
        &["{\"agentType\":\"Explore\"}".to_string()],
    );
    let idx = refreshed(d.path());
    let hidden = report::totals(&idx, false);
    assert_eq!(
        hidden.by_project.keys().collect::<Vec<_>>(),
        vec!["/w/p"],
        "no sandbox project in the default report"
    );
    let c = report::cost_totals(&idx, "2027-01-01T00:00:00Z", 120, false);
    assert_eq!(c.by_project.keys().collect::<Vec<_>>(), vec!["/w/p"]);
    // the orphan's tokens are in the group, and the group says a part has no price
    assert_eq!(hidden.by_project["/w/p"].input, 2000);
    assert_eq!(c.by_project["/w/p"].unpriced, 1);
    assert_eq!(c.by_agent["Explore"].unpriced, 1);
    assert!(c.by_agent["Explore"].cost_usd.is_none());
}

/// Advisor: a main transcript with nothing read does not make its subagents a priced ghost.
#[test]
fn a_zero_byte_main_with_subagents_is_an_orphan_row() {
    let d = tempfile::tempdir().unwrap();
    let m = "claude-sonnet-4-6";
    write(d.path(), "-w-q/zero.jsonl", &[]);
    std::fs::write(d.path().join("-w-q/zero.jsonl"), b"").unwrap();
    write(
        d.path(),
        "-w-q/zero/subagents/agent-y.jsonl",
        &[rec("zero", "m1", "2026-11-01T10:00:00Z", m, 1000, "/w/q")],
    );
    let rows = report::sessions(&refreshed(d.path()), "2027-01-01T00:00:00Z", 120);
    assert_eq!(rows.len(), 1);
    assert!(rows[0].orphan);
}

/// TC-70: without a breakdown in both runs there are no per-piece changes either.
#[test]
fn compare_without_a_breakdown_lists_no_pieces() {
    let mut s = kit_usage::runs::RunStore::default();
    let piece = |t| kit_usage::runs::Piece {
        kind: "mcp".into(),
        name: "k".into(),
        tokens: t,
    };
    let a = s.add("t", "A", 100, "model", vec![]);
    let b = s.add("t", "B", 107, "model", vec![piece(7)]);
    let c = s.compare(a, b).unwrap();
    assert_eq!(c.delta, 7);
    assert!(c.changes.is_empty() && c.biggest.is_none() && c.pieces_delta.is_none());
}

/// TC-13: a session says whether a model of it has no price; a date that is not a date has no price.
#[test]
fn unknown_model_and_check_date_flags() {
    let d = tempfile::tempdir().unwrap();
    write(
        d.path(),
        "-p/s1.jsonl",
        &[rec(
            "s1",
            "m1",
            "2026-11-01T10:00:00Z",
            "gpt-weird-9",
            10,
            "/w/p",
        )],
    );
    write(
        d.path(),
        "-q/s2.jsonl",
        &[rec(
            "s2",
            "m2",
            "1970-01-01T00:00:00Z",
            "claude-sonnet-4-6",
            10,
            "/w/q",
        )],
    );
    let rows = report::sessions(&refreshed(d.path()), "2027-01-01T00:00:00Z", 120);
    let s1 = rows.iter().find(|r| r.session_id == "s1").unwrap();
    assert!(s1.has_unknown_model_cost);
    // a clock gone wrong has no price row either
    let s2 = rows.iter().find(|r| r.session_id == "s2").unwrap();
    assert_eq!((s2.cost.usd, s2.cost.source), (None, "unknown"));
}

/// TC-57/TC-13: the cost-state's own `startTime` dates the session and `hasUnknownModelCost` is passed on.
#[test]
fn a_cost_state_start_time_and_unknown_model_flag_reach_the_row() {
    let d = tempfile::tempdir().unwrap();
    let m = "claude-sonnet-4-6";
    let cs = |sid: &str, start: u64, flag: bool| {
        format!(
            r#"{{"type":"cost-state","sessionId":"{sid}","totalCostUSD":1.5,"startTime":{start},"hasUnknownModelCost":{flag}}}"#
        )
    };
    write(
        d.path(),
        "-p/a.jsonl",
        &[
            rec("a", "m1", "2026-11-01T10:00:00Z", m, 1, "/w/p"),
            cs("a", 1795887199960, true),
        ],
    );
    write(
        d.path(),
        "-p/b.jsonl",
        &[
            rec("b", "m2", "2026-11-01T10:00:00Z", m, 1, "/w/p"),
            cs("b", 0, false),
        ],
    );
    write(
        d.path(),
        "-p/c.jsonl",
        &[
            rec("c", "m3", "2026-11-01T10:00:00Z", m, 1, "/w/p"),
            r#"{"type":"cost-state","sessionId":"c","totalCostUSD":1.5}"#.to_string(),
        ],
    );
    write(
        d.path(),
        "-p/d.jsonl",
        &[
            rec("d", "m4", "2026-11-01T10:00:00Z", m, 1, "/w/p"),
            cs("d", 4070908800000, false),
        ],
    );
    let rows = report::sessions(&refreshed(d.path()), "2026-11-02T10:00:30Z", 120);
    let c = rows.iter().find(|r| r.session_id == "c").unwrap();
    assert_eq!(
        c.started_at.as_deref(),
        Some("2026-11-01T10:00:00Z"),
        "falls back to the first record"
    );
    assert!(!c.date_suspect);
    let dd = rows.iter().find(|r| r.session_id == "d").unwrap();
    assert!(dd.date_suspect, "startTime in 2099");
    let a = rows.iter().find(|r| r.session_id == "a").unwrap();
    assert_eq!(a.started_at.as_deref(), Some("2026-11-28T17:33:19Z"));
    assert!(a.has_unknown_model_cost);
    let b = rows.iter().find(|r| r.session_id == "b").unwrap();
    assert!(b.date_suspect, "startTime 0 is 1970");
    assert!(!b.has_unknown_model_cost);
}

fn tool_use_line(sid: &str, id: &str, ts: &str, tool_id: &str) -> String {
    raw_assistant(
        sid,
        id,
        ts,
        "",
        "claude-sonnet-4-6",
        &format!(r#"[{{"type":"tool_use","id":"{tool_id}","name":"Bash","input":{{}}}}]"#),
    )
}

fn tool_result_line(sid: &str, ts: &str, tool_id: &str) -> String {
    format!(
        r#"{{"type":"user","sessionId":"{sid}","timestamp":"{ts}","message":{{"role":"user","content":[{{"type":"tool_result","tool_use_id":"{tool_id}","content":"ok"}}]}}}}"#
    )
}

/// Advisor round 3 (1 and 4): `sessions` and `insights` share one `ended_cleanly` rule, and every
/// parallel tool call needs its own result.
#[test]
fn insights_and_sessions_agree_and_parallel_calls_each_need_a_result() {
    let d = tempfile::tempdir().unwrap();
    // dangling call
    write(
        d.path(),
        "-p/dang.jsonl",
        &[tool_use_line("dang", "m1", "2026-11-01T10:00:00Z", "t1")],
    );
    // two parallel calls, only A answered
    write(
        d.path(),
        "-p/par.jsonl",
        &[
            tool_use_line("par", "m2", "2026-11-01T10:00:00Z", "ta"),
            tool_use_line("par", "m3", "2026-11-01T10:00:01Z", "tb"),
            tool_result_line("par", "2026-11-01T10:00:02Z", "ta"),
        ],
    );
    // both answered
    write(
        d.path(),
        "-p/ok.jsonl",
        &[
            tool_use_line("ok", "m4", "2026-11-01T10:00:00Z", "tc"),
            tool_use_line("ok", "m5", "2026-11-01T10:00:01Z", "td"),
            tool_result_line("ok", "2026-11-01T10:00:02Z", "tc"),
            tool_result_line("ok", "2026-11-01T10:00:03Z", "td"),
        ],
    );
    // cut-off last line
    let p = d.path().join("-p/cut.jsonl");
    std::fs::write(
        &p,
        format!(
            "{}\n{{\"type\":\"assistant\",\"sess",
            rec(
                "cut",
                "m6",
                "2026-11-01T10:00:00Z",
                "claude-sonnet-4-6",
                1,
                "/w/p"
            )
        ),
    )
    .unwrap();
    let idx = refreshed(d.path());
    let now = "2026-11-02T00:00:00Z";
    let rows = report::sessions(&idx, now, 120);
    let get = |s: &str| {
        rows.iter()
            .find(|r| r.session_id == s)
            .unwrap()
            .ended_cleanly
    };
    assert_eq!(get("dang"), Some(false));
    assert_eq!(get("par"), Some(false), "B has no result");
    assert_eq!(get("ok"), Some(true));
    assert_eq!(get("cut"), None);
    let ins = kit_usage::insights::compute_at(&idx, true, now, 120);
    assert_eq!(
        (ins.finished_sessions, ins.ended_cleanly),
        (3, 1),
        "dang, par and ok count; cut is left out"
    );
}

/// Advisor round 3 (2): an empty main is "no main" for every report, so its subagents are one orphan
/// group, never a priced one and an unpriced one at once.
#[test]
fn an_empty_main_is_no_main_in_every_report() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("-p")).unwrap();
    std::fs::write(d.path().join("-p/s1.jsonl"), b"").unwrap();
    write(
        d.path(),
        "-p/s1/subagents/agent-a1.jsonl",
        &[rec(
            "s1",
            "m1",
            "2026-11-01T10:00:00Z",
            "claude-sonnet-4-6",
            1_000_000,
            "/w/q",
        )],
    );
    write(
        d.path(),
        "-p/s1/subagents/agent-a1.meta.json",
        &["{\"agentType\":\"Explore\"}".to_string()],
    );
    let idx = refreshed(d.path());
    let c = report::cost_totals(&idx, "2027-01-01T00:00:00Z", 120, true);
    assert_eq!(
        c.by_project.keys().collect::<Vec<_>>(),
        vec!["/w/q"],
        "no phantom group"
    );
    assert!(c.by_project["/w/q"].cost_usd.is_none());
    assert_eq!(c.by_agent["Explore"].unpriced, 1);
    assert!(
        c.by_agent["Explore"].cost_usd.is_none(),
        "not priced and unpriced at once"
    );
    let t = report::totals(&idx, true);
    assert_eq!(t.by_project.keys().collect::<Vec<_>>(), vec!["/w/q"]);
    assert_eq!(
        report::orphan_subagents(&idx),
        1,
        "the same count as the orphan row"
    );
}

/// Advisor round 3 (3): an orphan subagent that is still writing is running: out of the totals, `pending`.
#[test]
fn a_running_orphan_subagent_is_left_out_and_pending() {
    let d = tempfile::tempdir().unwrap();
    write(
        d.path(),
        "-p/gone/subagents/agent-a1.jsonl",
        &[rec(
            "gone",
            "m1",
            "2026-11-01T10:00:00Z",
            "claude-sonnet-4-6",
            500,
            "/w/q",
        )],
    );
    let idx = refreshed(d.path());
    let now = "2026-11-01T10:00:30Z";
    assert_eq!(report::running_excluded(&idx, true, now, 120), 1);
    assert!(report::totals_at(&idx, true, now, 120)
        .by_project
        .is_empty());
    let rows = report::sessions(&idx, now, 120);
    assert!(rows[0].running && rows[0].cost.source == "pending");
    // once it is old, it is counted again
    let later = "2026-11-01T11:00:00Z";
    assert_eq!(report::running_excluded(&idx, true, later, 120), 0);
    assert_eq!(
        report::totals_at(&idx, true, later, 120).by_project["/w/q"].input,
        500
    );
}

/// Advisor round 3 (nits): `claude-opus-4-0` is Opus 4 ($15 in), a huge `startTime` is not a real date.
#[test]
fn opus_4_0_is_priced_as_opus_4() {
    let t = ModelTotals {
        input: 1_000_000,
        ..Default::default()
    };
    assert_eq!(
        report::estimate_usd("claude-opus-4-0", "2026-11-01", &t),
        Some(15.0)
    );
}

/// Advisor round 4: a text block of the same message, written after its tool_use, does not close the call.
#[test]
fn a_later_block_of_the_same_message_does_not_close_a_call() {
    let d = tempfile::tempdir().unwrap();
    let text = raw_assistant(
        "s",
        "m1",
        "2026-11-01T10:00:01Z",
        "",
        "claude-sonnet-4-6",
        r#"[{"type":"text","text":"x"}]"#,
    );
    write(
        d.path(),
        "-p/s.jsonl",
        &[tool_use_line("s", "m1", "2026-11-01T10:00:00Z", "t1"), text],
    );
    let rows = report::sessions(&refreshed(d.path()), "2026-11-02T00:00:00Z", 120);
    assert_eq!(rows[0].ended_cleanly, Some(false));
}

/// Advisor round 4: a tool id longer than 80 characters is closed by its result (both sides are cut alike).
#[test]
fn a_long_tool_id_is_closed_by_its_result() {
    let d = tempfile::tempdir().unwrap();
    let long = "x".repeat(100);
    let text = raw_assistant(
        "s",
        "m2",
        "2026-11-01T10:00:02Z",
        "",
        "claude-sonnet-4-6",
        r#"[{"type":"text","text":"done"}]"#,
    );
    write(
        d.path(),
        "-p/s.jsonl",
        &[
            tool_use_line("s", "m1", "2026-11-01T10:00:00Z", &long),
            tool_result_line("s", "2026-11-01T10:00:01Z", &long),
            text,
        ],
    );
    let rows = report::sessions(&refreshed(d.path()), "2026-11-02T00:00:00Z", 120);
    assert_eq!(rows[0].ended_cleanly, Some(true));
}

/// Advisor round 5: the first skipped line keeps its number across a saved and reloaded index.
#[test]
fn the_first_skipped_line_number_survives_a_reload_and_an_append() {
    let d = tempfile::tempdir().unwrap();
    let m = "claude-sonnet-4-6";
    let good = |i: u32| rec("s", &format!("m{i}"), "2026-11-01T10:00:00Z", m, 1, "/w/p");
    write(d.path(), "-p/s.jsonl", &[good(1), good(2), good(3)]);
    let idx_path = d.path().join("idx.json");
    let mut idx = refreshed(d.path());
    idx.save(&idx_path).unwrap();
    let mut idx = Index::load(&idx_path);
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(d.path().join("-p/s.jsonl"))
        .unwrap();
    writeln!(f, "{}", good(4)).unwrap();
    writeln!(f, "not json").unwrap();
    drop(f);
    idx.refresh(d.path()).unwrap();
    let a = &idx.files.values().next().unwrap().agg;
    assert_eq!((a.skipped_lines, a.first_skipped_line), (1, Some(5)));
}
