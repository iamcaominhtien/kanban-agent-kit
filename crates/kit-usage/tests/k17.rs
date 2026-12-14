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
    assert_eq!(t.by_day["2026-11-01"].input, 10);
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
