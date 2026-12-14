//! Tests on a sandbox HOME built from real transcripts (text and paths replaced, numbers kept).
//! `tools/build_fixture_home.py` made the fixtures and `expected.json` from the ORIGINAL files with the independent oracle.

use kit_usage::index::{Index, INDEX_VERSION};
use kit_usage::report;
use serde_json::Value;
use std::path::{Path, PathBuf};

fn fixture_home() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/home")
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (p, q) = (e.path(), to.join(e.file_name()));
        if p.is_dir() {
            copy_dir(&p, &q);
        } else {
            std::fs::copy(&p, &q).unwrap();
        }
    }
}

/// A copy in a temp dir: a test never touches the committed fixtures or the real ~/.claude.
fn sandbox() -> (tempfile::TempDir, PathBuf) {
    let d = tempfile::tempdir().unwrap();
    copy_dir(
        &fixture_home().join(".claude/projects"),
        &d.path().join("projects"),
    );
    let root = d.path().join("projects");
    (d, root)
}

fn expected() -> Value {
    serde_json::from_slice(&std::fs::read(fixture_home().join("expected.json")).unwrap()).unwrap()
}

fn refreshed(root: &Path) -> Index {
    let mut idx = Index {
        version: INDEX_VERSION,
        ..Default::default()
    };
    idx.refresh(root).unwrap();
    idx
}

#[test]
fn every_shape_gives_the_oracles_tokens_cost_and_compactions() {
    let (_d, root) = sandbox();
    let idx = refreshed(&root);
    let exp = expected();
    let mut checked = 0;
    for (sid, e) in exp.as_object().unwrap() {
        let entry = idx
            .files
            .values()
            .find(|f| &f.agg.session_id == sid && !f.agg.is_subagent)
            .unwrap_or_else(|| panic!("session {sid} missing"));
        for (model, m) in e["models"].as_object().unwrap() {
            let t = &entry.agg.models[model];
            assert_eq!(
                t.input,
                m["input"].as_u64().unwrap(),
                "{} input",
                e["shape"]
            );
            assert_eq!(
                t.output,
                m["output"].as_u64().unwrap(),
                "{} output",
                e["shape"]
            );
            assert_eq!(
                t.cache_read,
                m["cache_read"].as_u64().unwrap(),
                "{} cache_read",
                e["shape"]
            );
            assert_eq!(
                t.cache_write(),
                m["cache_write"].as_u64().unwrap(),
                "{} cache_write",
                e["shape"]
            );
            assert_eq!(t.messages, m["messages"].as_u64().unwrap());
        }
        assert_eq!(
            entry.agg.compactions,
            e["compactions"].as_u64().unwrap(),
            "{} compactions",
            e["shape"]
        );
        assert_eq!(
            entry.agg.tool_calls,
            e["tool_calls"].as_u64().unwrap(),
            "{} tool calls",
            e["shape"]
        );
        match e["cost_usd"].as_f64() {
            Some(c) => assert!(
                (entry.agg.own_cost_usd().unwrap() - c).abs() < 1e-9,
                "{} cost",
                e["shape"]
            ),
            None => assert_eq!(
                entry.agg.own_cost_usd(),
                None,
                "{} has no cost-state",
                e["shape"]
            ),
        }
        checked += 1;
    }
    assert_eq!(checked, 9);
}

#[test]
fn the_shapes_are_what_their_names_say() {
    let (_d, root) = sandbox();
    let idx = refreshed(&root);
    let exp = expected();
    let by = |shape: &str| {
        let sid = exp
            .as_object()
            .unwrap()
            .iter()
            .find(|(_, v)| v["shape"] == shape)
            .unwrap()
            .0
            .clone();
        idx.files
            .values()
            .find(|f| f.agg.session_id == sid && !f.agg.is_subagent)
            .unwrap()
            .clone()
    };
    assert!(
        by("nocost").agg.cost.is_none(),
        "no cost-state: the price table must be used"
    );
    assert!(by("compact").agg.compactions >= 1);
    // the real fork file starts with the parent's records but is named after, and priced as, its own session
    assert_eq!(by("fork").agg.own_cost_usd(), Some(0.0));
    // all its records are the parent's history: none of it is this session's usage
    assert!(by("fork").agg.models.is_empty() && by("fork").agg.first_ts.is_none());
    assert!(by("plain").agg.cost.is_some());
    // subagent files belong to the main session and carry their agent type, never the description
    let sub_sid = by("subagents").agg.session_id;
    let subs: Vec<_> = idx
        .files
        .values()
        .filter(|f| f.agg.is_subagent && f.parent_session.is_some())
        .collect();
    assert!(!subs.is_empty() && subs.iter().all(|f| f.agent_type.is_some()));
    assert!(
        subs.iter().any(|f| f
            .parent_session
            .as_deref()
            .is_some_and(|p| idx.files.values().any(|m| m.agg.session_id == p))),
        "{sub_sid}"
    );
}

#[test]
fn the_sandbox_session_is_hidden_by_default_and_counted() {
    let (_d, root) = sandbox();
    let idx = refreshed(&root);
    let all = report::sessions(&idx, "2099-01-01T00:00:00Z", 120);
    let shown: Vec<_> = all.iter().filter(|r| !r.sandbox).collect();
    assert_eq!(all.len(), 9);
    assert_eq!(
        all.len() - shown.len(),
        1,
        "exactly the sandbox fixture is hidden"
    );
}

#[test]
fn a_session_without_cost_state_gets_a_marked_estimate_and_a_running_one_is_pending() {
    let (_d, root) = sandbox();
    let idx = refreshed(&root);
    let rows = report::sessions(&idx, "2099-01-01T00:00:00Z", 120);
    assert!(rows.iter().any(|r| r.cost.source == "estimate"));
    assert!(
        rows.iter().all(|r| r.cost.source != "pending"),
        "nothing runs in 2099"
    );
    // the same data, "now" right after the last record of the first row: that session is running
    let last = rows[0].last_ts.clone().unwrap();
    let rows2 = report::sessions(&idx, &last, 120);
    let r = rows2
        .iter()
        .find(|r| r.session_id == rows[0].session_id)
        .unwrap();
    assert!(
        r.running && r.cost.source == "pending" && r.cost.usd.is_none() && r.lines_added.is_none()
    );
}

fn walk(v: &Value, key: &str, bad: &mut Vec<String>) {
    match v {
        Value::String(s) => {
            let text_key = matches!(key, "text" | "thinking" | "content");
            if text_key && s != "x" {
                bad.push(format!("{key}: {s}"));
            }
            if s.contains("/Users/") || s.contains("iamcaominhtien") {
                bad.push(format!("real path in {key}"));
            }
        }
        Value::Array(a) => a.iter().for_each(|x| walk(x, key, bad)),
        Value::Object(o) => o.iter().for_each(|(k, x)| walk(x, k, bad)),
        _ => {}
    }
}

#[test]
fn fixtures_hold_no_prompt_text_and_no_real_path() {
    fn files(d: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            if e.path().is_dir() {
                files(&e.path(), out);
            } else {
                out.push(e.path());
            }
        }
    }
    let mut all = Vec::new();
    files(&fixture_home(), &mut all);
    let mut bad = Vec::new();
    for f in all
        .iter()
        .filter(|f| f.extension().is_some_and(|e| e == "jsonl"))
    {
        let body = std::fs::read_to_string(f).unwrap();
        // A last line without a newline is a half-written record (the `running` fixture): it must hold no text either.
        let (whole, tail) = body
            .rsplit_once('\n')
            .map_or(("", body.as_str()), |(a, b)| (a, b));
        for l in whole.lines() {
            walk(&serde_json::from_str::<Value>(l).unwrap(), "", &mut bad);
        }
        if !tail.is_empty() && serde_json::from_str::<Value>(tail).is_err() {
            assert!(
                !tail.contains("/Users/") && tail.len() < 200,
                "cut line too long or with a path"
            );
        }
    }
    assert!(bad.is_empty(), "{:?}", &bad[..bad.len().min(5)]);
}

#[test]
fn a_planted_sentence_or_real_path_in_a_fixture_is_caught() {
    // Mutation: the same check must fail on a record that holds real text and a real path.
    let l = r#"{"type":"user","cwd":"/Users/someone/project","message":{"role":"user","content":[{"type":"text","text":"a real sentence"}]}}"#;
    let mut bad = Vec::new();
    walk(&serde_json::from_str::<Value>(l).unwrap(), "", &mut bad);
    assert_eq!(bad.len(), 2, "{bad:?}");
}

#[test]
fn an_old_version_shows_not_recorded_never_zero_and_a_running_one_is_pending() {
    let (_d, root) = sandbox();
    let idx = refreshed(&root);
    let exp = expected();
    let sid = |shape: &str| {
        exp.as_object()
            .unwrap()
            .iter()
            .find(|(_, v)| v["shape"] == shape)
            .unwrap()
            .0
            .clone()
    };
    let rows = report::sessions(&idx, "2099-01-01T00:00:00Z", 120);
    let old = rows.iter().find(|r| r.session_id == sid("oldver")).unwrap();
    assert_eq!(
        (old.lines_added, old.lines_removed),
        (None, None),
        "an old version records no lines: None, not 0"
    );
    assert_eq!(old.effort, None, "no effort recorded");
    assert_eq!(old.version.as_deref(), Some("2.0.10"));
    // the half line of the running fixture is not read, and its offset stays before it
    let run = idx
        .files
        .values()
        .find(|f| f.agg.session_id == sid("running"))
        .unwrap();
    assert!(
        run.agg.offset < run.size,
        "the cut last line waits for the next read"
    );
    let last = rows
        .iter()
        .find(|r| r.session_id == sid("running"))
        .unwrap()
        .last_ts
        .clone()
        .unwrap();
    let live = report::sessions(&idx, &last, 120);
    let r = live
        .iter()
        .find(|r| r.session_id == sid("running"))
        .unwrap();
    assert!(r.running && r.cost.usd.is_none() && r.cost.source == "pending");
}

/// A fork copies the parent's history first: the file name, not the first record, is the session.
#[test]
fn a_fork_that_starts_with_the_parents_records_is_priced_as_its_own_session() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("-p-fork");
    std::fs::create_dir_all(&dir).unwrap();
    let rec = |sid: &str, id: &str| {
        format!(
            r#"{{"type":"assistant","sessionId":"{sid}","cwd":"/work/p","timestamp":"2026-11-01T10:00:00Z","message":{{"id":"{id}","model":"claude-sonnet-5-5","content":[],"usage":{{"input_tokens":10,"output_tokens":5}}}}}}"#
        )
    };
    let cs = |sid: &str, usd: f64| {
        format!(r#"{{"type":"cost-state","sessionId":"{sid}","totalCostUSD":{usd}}}"#)
    };
    let text = [
        rec("parent", "m1"),
        cs("parent", 905.0),
        rec("child", "m2"),
        cs("child", 910.5),
    ]
    .join("\n");
    std::fs::write(dir.join("child.jsonl"), format!("{text}\n")).unwrap();
    let idx = refreshed(d.path());
    let rows = report::sessions(&idx, "2026-12-14T00:00:00Z", 120);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].session_id, "child");
    assert_eq!(rows[0].cost.source, "cost-state");
    assert!((rows[0].cost.usd.unwrap() - 5.5).abs() < 1e-9);
}

/// Without cost-state the estimate covers the subagents too, a `<synthetic>` message does not
/// make the session unpriced, and every `--by` agrees with the session.
#[test]
fn an_estimate_session_with_a_subagent_and_a_synthetic_message_is_priced_the_same_everywhere() {
    let d = tempfile::tempdir().unwrap();
    let main = d.path().join("-p-est/s1.jsonl");
    let sub = d.path().join("-p-est/s1/subagents/agent-a1.jsonl");
    std::fs::create_dir_all(sub.parent().unwrap()).unwrap();
    let line = |model: &str, id: &str, input: u64| {
        format!(
            r#"{{"type":"assistant","sessionId":"s1","cwd":"/work/p","timestamp":"2026-11-01T10:00:00Z","message":{{"id":"{id}","model":"{model}","content":[],"usage":{{"input_tokens":{input},"output_tokens":0}}}}}}"#
        )
    };
    std::fs::write(
        &main,
        format!(
            "{}\n{}\n",
            line("claude-sonnet-4-6", "m1", 1_000_000),
            line("<synthetic>", "m2", 0)
        ),
    )
    .unwrap();
    std::fs::write(
        &sub,
        format!("{}\n", line("claude-sonnet-4-6", "m3", 1_000_000)),
    )
    .unwrap();
    std::fs::write(
        sub.with_extension("meta.json"),
        r#"{"agentType":"Explore\u0007"}"#,
    )
    .unwrap();
    let idx = refreshed(d.path());
    let now = "2026-12-14T00:00:00Z";
    let rows = report::sessions(&idx, now, 120);
    assert_eq!(rows[0].cost.source, "estimate");
    assert!(
        (rows[0].cost.usd.unwrap() - 6.0).abs() < 1e-9,
        "{:?}",
        rows[0].cost
    );
    let c = report::cost_totals(&idx, now, 120, true);
    let sum = |m: &std::collections::BTreeMap<String, report::GroupCost>| -> f64 {
        m.values().map(|g| g.cost_usd.unwrap_or(0.0)).sum()
    };
    for (n, m) in [
        ("project", &c.by_project),
        ("model", &c.by_model),
        ("day", &c.by_day),
        ("agent", &c.by_agent),
    ] {
        assert!((sum(m) - 6.0).abs() < 1e-9, "{n}: {m:?}");
    }
    assert!(!c.by_model.contains_key("<synthetic>"));
    assert!(
        c.by_agent.keys().all(|k| !k.chars().any(char::is_control)),
        "{:?}",
        c.by_agent
    );
    assert!(c.by_agent.contains_key("Explore?"));
    // a running session is left out of every grouping, and counted as excluded
    let at = "2026-11-01T10:00:30Z";
    let run = report::cost_totals(&idx, at, 120, true);
    for (n, m) in [
        ("project", &run.by_project),
        ("model", &run.by_model),
        ("day", &run.by_day),
        ("agent", &run.by_agent),
    ] {
        assert!(m.is_empty(), "{n}: {m:?}");
    }
    let tot = report::totals_at(&idx, true, at, 120);
    assert!(tot.by_model.is_empty() && tot.by_project.is_empty());
    assert_eq!(report::running_excluded(&idx, true, at, 120), 1)
}

/// An index belongs to one projects folder; another folder is refused and nothing is cleared.
#[test]
fn an_index_refuses_another_projects_folder_and_keeps_its_deleted_history() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let line = r#"{"type":"assistant","sessionId":"x","cwd":"/work/p","timestamp":"2026-11-01T10:00:00Z","message":{"id":"m1","model":"claude-sonnet-5-5","content":[],"usage":{"input_tokens":1,"output_tokens":1}}}"#;
    std::fs::create_dir_all(a.path().join("-p")).unwrap();
    std::fs::write(a.path().join("-p/x.jsonl"), format!("{line}\n")).unwrap();
    std::fs::create_dir_all(b.path().join("-q")).unwrap();
    let mut idx = refreshed(a.path());
    // the transcript is deleted: the index still has its history
    std::fs::remove_file(a.path().join("-p/x.jsonl")).unwrap();
    idx.refresh(a.path()).unwrap();
    assert!(idx.refresh(b.path()).is_err());
    // the same folder spelled with a trailing slash is the same folder
    let slash = std::path::PathBuf::from(format!("{}/", a.path().display()));
    idx.refresh(&slash).unwrap();
    let rows = report::sessions(&idx, "2026-12-14T00:00:00Z", 120);
    assert_eq!(rows.len(), 1);
    assert!(rows[0].deleted);
}

/// A fork copies the parent's history: those records are not the fork's tokens, days or cost.
#[test]
fn a_fork_counts_only_what_it_did_itself_in_tokens_and_on_its_own_days() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("-p-fork2");
    std::fs::create_dir_all(&dir).unwrap();
    let rec = |sid: &str, id: &str, ts: &str, input: u64| {
        format!(
            r#"{{"type":"assistant","sessionId":"{sid}","cwd":"/work/p","timestamp":"{ts}","message":{{"id":"{id}","model":"claude-sonnet-4-6","content":[],"usage":{{"input_tokens":{input},"output_tokens":0}}}}}}"#
        )
    };
    let cs = |sid: &str, usd: f64| {
        format!(r#"{{"type":"cost-state","sessionId":"{sid}","totalCostUSD":{usd}}}"#)
    };
    let parent = [
        rec("parent", "m1", "2026-12-01T10:00:00Z", 1_000_000),
        cs("parent", 3.0),
    ]
    .join("\n");
    std::fs::write(dir.join("parent.jsonl"), format!("{parent}\n")).unwrap();
    let child = [
        rec("parent", "m1", "2026-12-01T10:00:00Z", 1_000_000),
        cs("parent", 3.0),
        rec("child", "m2", "2026-12-10T10:00:00Z", 100_000),
        cs("child", 3.3),
    ]
    .join("\n");
    std::fs::write(dir.join("child.jsonl"), format!("{child}\n")).unwrap();
    let idx = refreshed(d.path());
    let rows = report::sessions(&idx, "2027-01-01T00:00:00Z", 120);
    let c = rows.iter().find(|r| r.session_id == "child").unwrap();
    assert_eq!(c.tokens.input, 100_000);
    assert!((c.cost.usd.unwrap() - 0.3).abs() < 1e-9);
    let t = report::totals(&idx, true);
    assert_eq!(t.by_model["claude-sonnet-4-6"].input, 1_100_000);
    let cost = report::cost_totals(&idx, "2027-01-01T00:00:00Z", 120, true);
    // the days are local days: name them the way the data layer does, whatever the machine's zone
    let d1 = kit_usage::transcript::local_day("2026-12-01T10:00:00Z").unwrap();
    let d2 = kit_usage::transcript::local_day("2026-12-10T10:00:00Z").unwrap();
    assert!(
        (cost.by_day[&d1].cost_usd.unwrap() - 3.0).abs() < 1e-9,
        "{:?}",
        cost.by_day
    );
    assert!(
        (cost.by_day[&d2].cost_usd.unwrap() - 0.3).abs() < 1e-9,
        "{:?}",
        cost.by_day
    );
}

/// The name of a projects folder does not change when it appears, or when it is spelled through a symlink.
#[cfg(unix)]
#[test]
fn the_index_names_a_folder_the_same_before_and_after_it_exists() {
    let d = tempfile::tempdir().unwrap();
    let real = d.path().join("real");
    std::fs::create_dir_all(&real).unwrap();
    let link = d.path().join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let missing = link.join(".claude/projects");
    let before = Index::root_key(&missing);
    std::fs::create_dir_all(&missing).unwrap();
    assert_eq!(Index::root_key(&missing), before);
    assert_eq!(Index::root_key(&real.join(".claude/projects")), before);
    // an index with no history takes any folder; one with history refuses
    let mut idx = Index {
        version: INDEX_VERSION,
        ..Default::default()
    };
    idx.refresh(&missing).unwrap();
    let other = tempfile::tempdir().unwrap();
    idx.refresh(other.path()).unwrap();
}

/// Two different corrupt index files are both kept; the same one twice is kept once.
#[test]
fn a_corrupt_index_is_kept_once_per_content() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("idx.json");
    std::fs::write(&f, "{ one").unwrap();
    Index::load(&f);
    Index::load(&f);
    assert_eq!(
        std::fs::read(d.path().join("idx.json.bad")).unwrap(),
        b"{ one"
    );
    assert!(!d.path().join("idx.json.bad1").exists());
    std::fs::write(&f, "{ two").unwrap();
    Index::load(&f);
    assert_eq!(
        std::fs::read(d.path().join("idx.json.bad1")).unwrap(),
        b"{ two"
    );
    assert_eq!(
        std::fs::read(d.path().join("idx.json.bad")).unwrap(),
        b"{ one"
    );
}
