//! `kanban-kit usage`, `kanban-kit app` and the JSON the Turn off dialog reads. Sandbox HOME only.

mod common;
use common::*;
use std::path::PathBuf;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../kit-usage/tests/fixtures/home/.claude/projects")
}

#[test]
fn usage_sessions_json_reads_the_fixture_through_the_shared_data_layer() {
    let sb = Sb::new();
    let f = fixtures();
    let v = sb.json(&[
        "usage",
        "--projects",
        f.to_str().unwrap(),
        "--no-index",
        "--json",
        "sessions",
    ]);
    // 9 fixture sessions, one of them a sandbox session hidden by default
    assert_eq!(v["total"], 9);
    assert_eq!(v["shown"], 8);
    assert_eq!(v["hidden_sandbox"], 1);
    let all = sb.json(&[
        "usage",
        "--projects",
        f.to_str().unwrap(),
        "--no-index",
        "--include-sandbox",
        "--json",
        "sessions",
    ]);
    assert_eq!(all["shown"], 9);
    // an old version never shows 0 lines: null
    let old = all["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["version"] == "2.0.10")
        .unwrap();
    assert!(old["lines_added"].is_null());
    // --no-index wrote nothing under the sandbox HOME
    assert!(!sb
        .home()
        .join(".claude/kanban-kit/usage-index.json")
        .exists());
}

#[test]
fn usage_report_by_model_matches_the_sum_of_the_sessions() {
    let sb = Sb::new();
    let f = fixtures();
    let v = sb.json(&[
        "usage",
        "--projects",
        f.to_str().unwrap(),
        "--no-index",
        "--include-sandbox",
        "--json",
        "report",
        "--by",
        "model",
    ]);
    let total: u64 = v["groups"]
        .as_object()
        .unwrap()
        .values()
        .map(|m| {
            [
                "input",
                "output",
                "cache_read",
                "cache_write_5m",
                "cache_write_1h",
                "cache_write_unsplit",
            ]
            .iter()
            .map(|k| m[k].as_u64().unwrap_or(0))
            .sum::<u64>()
        })
        .sum();
    let s = sb.json(&[
        "usage",
        "--projects",
        f.to_str().unwrap(),
        "--no-index",
        "--include-sandbox",
        "--json",
        "sessions",
    ]);
    let main: u64 = s["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            [
                "input",
                "output",
                "cache_read",
                "cache_write_5m",
                "cache_write_1h",
                "cache_write_unsplit",
            ]
            .iter()
            .map(|k| r["tokens_main"][k].as_u64().unwrap_or(0))
            .sum::<u64>()
        })
        .sum();
    // by-model includes subagent files, sessions list the main files only
    assert!(total >= main && main > 0);
}

#[test]
fn the_index_is_written_only_when_asked_and_a_second_run_reads_nothing_new() {
    let sb = Sb::new();
    let f = fixtures();
    let idx = sb.home().join("idx.json");
    let args = [
        "usage",
        "--projects",
        f.to_str().unwrap(),
        "--index",
        idx.to_str().unwrap(),
        "--json",
        "sessions",
    ];
    let first = sb.json(&args);
    assert!(first["refresh"]["bytes_read"].as_u64().unwrap() > 0);
    assert!(idx.exists());
    let second = sb.json(&args);
    assert_eq!(second["refresh"]["bytes_read"], 0);
}

/// Run a command that may hit "Text file busy" (ETXTBSY) on Linux: a file this test has just written
/// can still be open in a child another test thread forked. Try again a few times.
fn output_retry(make: impl Fn() -> std::process::Command) -> std::process::Output {
    let mut last = None;
    for _ in 0..40 {
        match make().output() {
            Ok(o) if !String::from_utf8_lossy(&o.stderr).contains("Text file busy") => return o,
            Ok(o) => last = Some(o),
            Err(e) if e.raw_os_error() == Some(26) => {}
            Err(e) => panic!("{e}"),
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    last.expect("the command could not be started")
}

/// Criterion 7: a copy of kanban-kit alone in a folder, nothing on PATH.
#[test]
fn app_with_no_window_binary_beside_it_exits_2_with_a_message() {
    let d = tempfile::tempdir().unwrap();
    let kit = d.path().join("kanban-kit");
    std::fs::copy(bin(), &kit).unwrap();
    let o = output_retry(|| {
        let mut c = std::process::Command::new(&kit);
        c.arg("app").env("HOME", d.path()).env("PATH", "");
        c
    });
    assert_eq!(o.status.code(), Some(2), "{}", se(&o));
    let e = se(&o);
    assert!(
        e.contains("kanban-kit-app") && e.contains("was not found"),
        "{e}"
    );
    assert!(e.contains("install"), "{e}");
}

/// A symlinked kanban-kit finds the window binary next to the real file (TC-87).
#[cfg(unix)]
#[test]
fn a_symlinked_kanban_kit_finds_the_app_beside_the_real_file() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let real = d.path().join("real");
    let links = d.path().join("links");
    std::fs::create_dir_all(&real).unwrap();
    std::fs::create_dir_all(&links).unwrap();
    std::fs::copy(bin(), real.join("kanban-kit")).unwrap();
    let marker = d.path().join("started.txt");
    let stub = real.join("kanban-kit-app");
    std::fs::write(
        &stub,
        format!("#!/bin/sh\necho started > '{}'\n", marker.display()),
    )
    .unwrap();
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::os::unix::fs::symlink(real.join("kanban-kit"), links.join("kanban-kit")).unwrap();
    let o = output_retry(|| {
        let mut c = std::process::Command::new(links.join("kanban-kit"));
        c.arg("app").env("HOME", d.path()).env("PATH", "");
        c
    });
    assert!(o.status.success(), "{}", se(&o));
    for _ in 0..50 {
        if marker.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(marker.exists());
}

fn usage_json(sb: &Sb, extra: &[&str], tail: &[&str]) -> serde_json::Value {
    let f = fixtures();
    let mut a = vec!["usage", "--projects", f.to_str().unwrap(), "--no-index"];
    a.extend_from_slice(extra);
    a.push("--json");
    a.extend_from_slice(tail);
    sb.json(&a)
}

/// Step 2b: for each `--by`, the groups' cost adds up to the sessions' cost (0.01 USD).
#[test]
fn report_cost_of_every_grouping_adds_up_to_the_cost_of_the_sessions() {
    let sb = Sb::new();
    let s = usage_json(&sb, &[], &["sessions"]);
    let want: f64 = s["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["cost"]["usd"].as_f64().unwrap_or(0.0))
        .sum();
    assert!(want > 1.0, "the fixtures have cost");
    for by in ["project", "model", "day", "agent"] {
        let v = usage_json(&sb, &[], &["report", "--by", by]);
        assert_eq!(v["schema"], 1);
        assert_eq!(v["by"], by);
        let groups = v["groups"].as_object().unwrap();
        assert!(!groups.is_empty());
        let mut got = 0.0;
        for (k, g) in groups {
            assert!(g.get("input").is_some(), "{by} {k}: token fields stay");
            let src = g["cost_source"].as_str().unwrap();
            assert!(
                [
                    "cost-state",
                    "estimate",
                    "mixed",
                    "pending",
                    "unknown",
                    "no-usage"
                ]
                .contains(&src),
                "{by} {k}: {src}"
            );
            // null cost means nothing in the group could be priced
            if g["cost_usd"].is_null() {
                assert!(
                    ["unknown", "pending", "no-usage"].contains(&src),
                    "{by} {k}: {src}"
                );
            }
            got += g["cost_usd"].as_f64().unwrap_or(0.0);
        }
        assert!(
            (got - want).abs() < 0.01,
            "{by}: groups {got} sessions {want}"
        );
    }
}

/// Step 2b: a model that mixes cost-state and estimate says `mixed`; a project with one source says it.
#[test]
fn report_cost_source_is_mixed_when_the_parts_differ() {
    let sb = Sb::new();
    let m = usage_json(&sb, &[], &["report", "--by", "model"]);
    assert_eq!(m["groups"]["claude-sonnet-5-5"]["cost_source"], "mixed");
    let p = usage_json(&sb, &[], &["report", "--by", "project"]);
    assert_eq!(p["groups"]["/fixture/plain"]["cost_source"], "cost-state");
    assert_eq!(p["groups"]["/fixture/nocost"]["cost_source"], "estimate");
}

/// Criterion 5: a model that is not in the price table is "not priced", never 0.
#[test]
fn a_model_not_in_the_price_table_has_no_cost_and_is_not_priced() {
    assert_eq!(kit_usage::NOT_PRICED, "not priced");
    let sb = Sb::new();
    let d = tempfile::tempdir().unwrap();
    let proj = d.path().join("-p-unpriced");
    std::fs::create_dir_all(&proj).unwrap();
    let line = r#"{"type":"assistant","sessionId":"u1","cwd":"/work/p","timestamp":"2026-11-01T10:00:00Z","message":{"id":"m1","model":"gpt-unknown-1","content":[],"usage":{"input_tokens":10,"output_tokens":5,"cache_read_input_tokens":0,"cache_creation_input_tokens":0}}}"#;
    std::fs::write(proj.join("u1.jsonl"), format!("{line}\n")).unwrap();
    let v = sb.json(&[
        "usage",
        "--projects",
        d.path().to_str().unwrap(),
        "--no-index",
        "--json",
        "sessions",
    ]);
    let row = &v["sessions"][0];
    assert_eq!(row["cost"]["source"], "unknown");
    assert!(row["cost"]["usd"].is_null());
    let r = sb.json(&[
        "usage",
        "--projects",
        d.path().to_str().unwrap(),
        "--no-index",
        "--json",
        "report",
        "--by",
        "project",
    ]);
    assert!(r["groups"]["/work/p"]["cost_usd"].is_null());
    assert_eq!(r["groups"]["/work/p"]["cost_source"], "unknown");
}

/// Criterion 6: the sessions array has as many rows as the non-sandbox sessions of expected.json.
#[test]
fn sessions_count_equals_the_non_sandbox_sessions_of_expected_json() {
    let sb = Sb::new();
    let exp: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixtures().join("../../expected.json")).unwrap())
            .unwrap();
    let non_sandbox = exp
        .as_object()
        .unwrap()
        .values()
        .filter(|e| e["shape"] != "sandbox")
        .count();
    let v = usage_json(&sb, &[], &["sessions"]);
    assert_eq!(v["sessions"].as_array().unwrap().len(), non_sandbox);
}

#[cfg(unix)]
#[test]
fn app_starts_the_window_binary_that_sits_beside_it() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let kit = d.path().join("kanban-kit");
    std::fs::copy(bin(), &kit).unwrap();
    let marker = d.path().join("started.txt");
    let stub = d.path().join("kanban-kit-app");
    std::fs::write(
        &stub,
        format!("#!/bin/sh\necho \"$@\" > '{}'\n", marker.display()),
    )
    .unwrap();
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();
    let o = output_retry(|| {
        let mut c = std::process::Command::new(&kit);
        c.args(["--json", "app", "--sample"]).env("HOME", d.path());
        c
    });
    assert!(o.status.success(), "{}", se(&o));
    for _ in 0..50 {
        if marker.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert_eq!(std::fs::read_to_string(&marker).unwrap().trim(), "--sample");
}

#[test]
fn the_turn_off_dry_run_json_has_the_keys_the_dialog_reads() {
    let sb = Sb::new();
    sb.write(
        &sb.user_settings(),
        "{\n  \"enabledPlugins\": {\n    \"flow@flow\": true\n  }\n}\n",
    );
    let before = sb.read(&sb.user_settings());
    let v = sb.json(&[
        "disable",
        "plugin",
        "flow@flow",
        "--scope",
        "user",
        "--dry-run",
        "--json",
    ]);
    assert_eq!(v["changed"], true);
    assert_eq!(v["scope"], "user");
    let file = &v["files"][0];
    assert!(file["path"].as_str().unwrap().ends_with("settings.json"));
    let diff = file["diff"].as_str().unwrap();
    assert!(diff.contains("---") && diff.contains("+++") && diff.contains("@@"));
    assert!(v["notes"].is_array() && v["backup"].is_null());
    assert_eq!(
        sb.read(&sb.user_settings()),
        before,
        "a dry run writes nothing"
    );
    // confirm: the same command without --dry-run writes a minimal edit and keeps a backup
    let w = sb.json(&[
        "disable",
        "plugin",
        "flow@flow",
        "--scope",
        "user",
        "--json",
    ]);
    assert_eq!(w["changed"], true);
    assert!(sb
        .read(&sb.user_settings())
        .contains("\"flow@flow\": false"));
    assert!(!sb.backups().is_empty());
    // already off: changed is false and the kit says so itself
    let again = sb.json(&[
        "disable",
        "plugin",
        "flow@flow",
        "--scope",
        "user",
        "--dry-run",
        "--json",
    ]);
    assert_eq!(again["changed"], false);
    assert!(again["notes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n.as_str().unwrap().starts_with("no change")));
}

fn total_tokens(g: &serde_json::Value) -> u64 {
    [
        "input",
        "output",
        "cache_read",
        "cache_write_5m",
        "cache_write_1h",
        "cache_write_unsplit",
    ]
    .iter()
    .map(|k| g[k].as_u64().unwrap_or(0))
    .sum()
}

/// TC-94: the per-agent table adds up to the session total (main + subagents).
#[test]
fn the_agent_table_adds_up_to_the_sessions_total() {
    let sb = Sb::new();
    let r = usage_json(&sb, &["--include-sandbox"], &["report", "--by", "agent"]);
    let agents: u64 = r["groups"]
        .as_object()
        .unwrap()
        .values()
        .map(total_tokens)
        .sum();
    let s = usage_json(&sb, &["--include-sandbox"], &["sessions"]);
    let sessions: u64 = s["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| total_tokens(&x["tokens"]))
        .sum();
    assert_eq!(agents, sessions);
    assert!(r["groups"]["main"].is_object());
}

/// TC-75: the sandbox session is left out of every report and the insights unless asked for.
#[test]
fn the_sandbox_toggle_changes_report_and_insights_alike() {
    let sb = Sb::new();
    let without = usage_json(&sb, &[], &["report", "--by", "project"]);
    let with = usage_json(&sb, &["--include-sandbox"], &["report", "--by", "project"]);
    let n = |v: &serde_json::Value| v["groups"].as_object().unwrap().len();
    assert_eq!(n(&with), n(&without) + 1);
    let cost = |v: &serde_json::Value| -> f64 {
        v["groups"]
            .as_object()
            .unwrap()
            .values()
            .map(|g| g["cost_usd"].as_f64().unwrap_or(0.0))
            .sum()
    };
    assert!(cost(&with) >= cost(&without));
    let i0 = usage_json(&sb, &[], &["insights"]);
    let i1 = usage_json(&sb, &["--include-sandbox"], &["insights"]);
    assert_ne!(i0, i1, "insights follow the toggle");
}

/// TC-78 and TC-89: the schema key and the AI keys of the insights JSON; AI is off by default.
#[test]
fn insights_json_has_the_schema_and_the_ai_keys_and_ai_is_off() {
    let sb = Sb::new();
    for cmd in [
        &["insights"][..],
        &["sessions"][..],
        &["report", "--by", "day"][..],
    ] {
        let v = usage_json(&sb, &[], cmd);
        assert_eq!(v["schema"], 1, "{cmd:?}");
    }
    let v = usage_json(&sb, &[], &["insights"]);
    assert_eq!(v["ai"], "ai_off");
    assert!(v["satisfaction"].is_null() && v["outcome"].is_null());
    assert!(v.get("satisfaction").is_some() && v.get("outcome").is_some());
}

/// TC-90: no ~/.claude at all, and a projects path that is a file.
#[test]
fn an_empty_home_and_a_file_as_projects_path_give_clear_answers() {
    let sb = Sb::new();
    let empty = sb.dir.path().join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let v = sb.json(&[
        "usage",
        "--projects",
        empty.to_str().unwrap(),
        "--no-index",
        "--json",
        "sessions",
    ]);
    assert_eq!(v["projects_found"], 0);
    assert_eq!(v["sessions"].as_array().unwrap().len(), 0);
    // an explicit path that does not exist is a mistake: exit 2, names the path
    let missing = sb.dir.path().join("nope");
    let o = sb.run(&[
        "usage",
        "--projects",
        missing.to_str().unwrap(),
        "--no-index",
        "--json",
        "sessions",
    ]);
    assert_eq!(o.status.code(), Some(2));
    let e = se(&o);
    assert!(
        e.contains(missing.to_str().unwrap()) && e.contains("--projects"),
        "{e}"
    );
    // no ~/.claude at all (the default folder) is an empty answer, not an error
    let v = sb.json(&["usage", "--no-index", "--json", "sessions"]);
    assert_eq!(v["projects_found"], 0);
    let file = sb.dir.path().join("afile");
    std::fs::write(&file, "x").unwrap();
    let o = sb.run(&[
        "usage",
        "--projects",
        file.to_str().unwrap(),
        "--no-index",
        "--json",
        "sessions",
    ]);
    assert_eq!(o.status.code(), Some(2));
    let e = se(&o);
    assert!(
        e.contains(file.to_str().unwrap()) && e.contains("folder"),
        "{e}"
    );
}

/// TC-93: a subagent folder whose main transcript is missing is counted, not lost or crashing.
#[test]
fn an_orphan_subagent_is_counted_and_a_broken_meta_json_does_not_crash() {
    let sb = Sb::new();
    let d = tempfile::tempdir().unwrap();
    let sub = d.path().join("-p-orphan/gone-session/subagents");
    std::fs::create_dir_all(&sub).unwrap();
    let line = r#"{"type":"assistant","sessionId":"gone-session","isSidechain":true,"timestamp":"2026-11-01T10:00:00Z","message":{"id":"m1","model":"claude-sonnet-5-5","content":[],"usage":{"input_tokens":3,"output_tokens":2}}}"#;
    std::fs::write(sub.join("agent-a1.jsonl"), format!("{line}\n")).unwrap();
    std::fs::write(sub.join("agent-a1.meta.json"), "{ not json").unwrap();
    let v = sb.json(&[
        "usage",
        "--projects",
        d.path().to_str().unwrap(),
        "--no-index",
        "--json",
        "sessions",
    ]);
    assert_eq!(v["orphan_subagents"], 1);
    // the session whose transcript is gone is listed, marked as deleted and orphan
    let rows = v["sessions"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["session_id"], "gone-session");
    assert!(rows[0]["orphan"] == true && rows[0]["deleted"] == true);
}

/// Build decision 8: the day is the machine's local day. Three events around local midnight land
/// on different days in three time zones, and the days of the session's cost add up to the session.
#[cfg(unix)]
#[test]
fn days_follow_the_local_time_zone_and_their_cost_adds_up_to_the_session() {
    let d = tempfile::tempdir().unwrap();
    let proj = d.path().join("-p-tz");
    std::fs::create_dir_all(&proj).unwrap();
    let rec = |id: &str, ts: &str, input: u64| {
        format!(
            r#"{{"type":"assistant","sessionId":"tz1","cwd":"/work/p","timestamp":"{ts}","message":{{"id":"{id}","model":"claude-sonnet-4-6","content":[],"usage":{{"input_tokens":{input},"output_tokens":0}}}}}}"#
        )
    };
    let text = [
        rec("m1", "2026-10-14T23:30:00Z", 1_000_000),
        rec("m2", "2026-10-15T01:00:00Z", 2_000_000),
        rec("m3", "2026-10-15T07:30:00Z", 4_000_000),
    ]
    .join("\n");
    std::fs::write(proj.join("tz1.jsonl"), format!("{text}\n")).unwrap();
    let home = tempfile::tempdir().unwrap();
    let run = |tz: &str| -> serde_json::Value {
        let o = std::process::Command::new(bin())
            .args([
                "usage",
                "--projects",
                d.path().to_str().unwrap(),
                "--no-index",
                "--json",
                "report",
                "--by",
                "day",
            ])
            .env("HOME", home.path())
            .env("TZ", tz)
            .output()
            .unwrap();
        assert!(o.status.success(), "{}", se(&o));
        serde_json::from_slice(&o.stdout).unwrap()
    };
    let days = |v: &serde_json::Value| -> Vec<(String, f64)> {
        v["groups"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, g)| (k.clone(), g["cost_usd"].as_f64().unwrap()))
            .collect()
    };
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    // Vietnam, UTC+7: 06:30, 08:00 and 14:30 of the 15th
    let vn = days(&run("Asia/Ho_Chi_Minh"));
    assert_eq!(vn.len(), 1, "{vn:?}");
    assert!(vn[0].0 == "2026-10-15" && near(vn[0].1, 21.0), "{vn:?}");
    // Los Angeles, PDT UTC-7: 16:30 and 18:00 of the 14th, 00:30 of the 15th
    let la = days(&run("America/Los_Angeles"));
    assert_eq!(la.len(), 2, "{la:?}");
    assert!(la[0].0 == "2026-10-14" && near(la[0].1, 9.0), "{la:?}");
    assert!(la[1].0 == "2026-10-15" && near(la[1].1, 12.0), "{la:?}");
    // UTC
    let utc = days(&run("UTC"));
    assert!(utc[0].0 == "2026-10-14" && near(utc[0].1, 3.0), "{utc:?}");
    assert!(utc[1].0 == "2026-10-15" && near(utc[1].1, 18.0), "{utc:?}");
    for v in [&vn, &la, &utc] {
        assert!(near(v.iter().map(|x| x.1).sum::<f64>(), 21.0));
    }
}

/// A saved index is zone-free: read under another time zone its days follow that zone, and the
/// history of a deleted transcript survives a change of zone, of spelling of the folder, and of folder.
#[cfg(unix)]
#[test]
fn a_saved_index_serves_every_time_zone_and_never_loses_deleted_history() {
    let d = tempfile::tempdir().unwrap();
    let proj = d.path().join("-p-tz2");
    std::fs::create_dir_all(&proj).unwrap();
    let line = r#"{"type":"assistant","sessionId":"tz2","cwd":"/work/p","timestamp":"2026-10-14T23:30:00Z","message":{"id":"m1","model":"claude-sonnet-4-6","content":[],"usage":{"input_tokens":1000000,"output_tokens":0}}}"#;
    std::fs::write(proj.join("tz2.jsonl"), format!("{line}\n")).unwrap();
    let home = tempfile::tempdir().unwrap();
    let run = |root: &str, tz: &str, tail: &[&str]| -> serde_json::Value {
        let mut a = vec!["usage", "--projects", root, "--json"];
        a.extend_from_slice(tail);
        let o = std::process::Command::new(bin())
            .args(a)
            .env("HOME", home.path())
            .env("TZ", tz)
            .output()
            .unwrap();
        assert!(o.status.success(), "{}", se(&o));
        serde_json::from_slice(&o.stdout).unwrap()
    };
    let day_in = |tz: &str| -> String {
        let v = run(d.path().to_str().unwrap(), tz, &["report", "--by", "day"]);
        v["groups"]
            .as_object()
            .unwrap()
            .keys()
            .next()
            .unwrap()
            .clone()
    };
    assert_eq!(day_in("UTC"), "2026-10-14");
    assert_eq!(day_in("Asia/Ho_Chi_Minh"), "2026-10-15");
    assert_eq!(day_in("UTC"), "2026-10-14");
    // the transcript is deleted; the history stays through a zone change, a trailing slash and another folder
    std::fs::remove_file(proj.join("tz2.jsonl")).unwrap();
    let total = |v: &serde_json::Value| v["total"].as_u64().unwrap();
    assert_eq!(
        total(&run(d.path().to_str().unwrap(), "UTC", &["sessions"])),
        1
    );
    let slash = format!("{}/", d.path().display());
    assert_eq!(total(&run(&slash, "Asia/Ho_Chi_Minh", &["sessions"])), 1);
    let other = tempfile::tempdir().unwrap();
    assert_eq!(
        total(&run(other.path().to_str().unwrap(), "UTC", &["sessions"])),
        0
    );
    assert_eq!(
        total(&run(d.path().to_str().unwrap(), "UTC", &["sessions"])),
        1
    );
}

/// KAK-17 TC-50, TC-52, TC-89: a corrupt index is kept as `.bad`, an index that cannot be saved is a
/// warning and not a failure, and every `--json` answer of `usage` carries `schema`.
#[cfg(unix)]
#[test]
fn a_corrupt_index_is_kept_a_read_only_index_folder_only_warns_and_all_json_has_a_schema() {
    use std::os::unix::fs::PermissionsExt;
    let sb = Sb::new();
    let f = fixtures();
    let idx = sb.dir.path().join("idx.json");
    std::fs::write(&idx, "{ not json").unwrap();
    let v = sb.json(&[
        "usage",
        "--projects",
        f.to_str().unwrap(),
        "--index",
        idx.to_str().unwrap(),
        "--json",
        "sessions",
    ]);
    assert_eq!(v["schema"], 1);
    assert_eq!(
        std::fs::read(sb.dir.path().join("idx.json.bad")).unwrap(),
        b"{ not json"
    );
    // an index in a folder that cannot be written
    let ro = sb.dir.path().join("ro");
    std::fs::create_dir_all(&ro).unwrap();
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o555)).unwrap();
    let o = sb.run(&[
        "usage",
        "--projects",
        f.to_str().unwrap(),
        "--index",
        ro.join("i.json").to_str().unwrap(),
        "--json",
        "sessions",
    ]);
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(o.status.success(), "{}", se(&o));
    assert!(se(&o).contains("could not save the index"), "{}", se(&o));
    for cmd in [&["context"][..], &["ai", "quote"][..], &["loaded"][..]] {
        let mut a = vec![
            "usage",
            "--projects",
            f.to_str().unwrap(),
            "--no-index",
            "--json",
        ];
        a.extend_from_slice(cmd);
        let o = sb.run(&a);
        if o.status.success() {
            let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
            assert_eq!(v["schema"], 1, "{cmd:?}");
        }
    }
}

#[test]
fn project_tokens_include_subagents_and_agree_with_the_sessions() {
    let sb = Sb::new();
    let p = usage_json(&sb, &["--include-sandbox"], &["report", "--by", "project"]);
    let s = usage_json(&sb, &["--include-sandbox"], &["sessions"]);
    let by_project: u64 = p["groups"]
        .as_object()
        .unwrap()
        .values()
        .map(total_tokens)
        .sum();
    let sessions: u64 = s["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| total_tokens(&x["tokens"]))
        .sum();
    assert_eq!(by_project, sessions);
    let main: u64 = s["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| total_tokens(&x["tokens_main"]))
        .sum();
    assert!(
        main < sessions,
        "the fixtures have subagents, tokens_main stays the main file alone"
    );
}

#[test]
fn a_fork_with_no_own_cost_shows_no_fake_zero_in_the_model_groups() {
    let sb = Sb::new();
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("-p-f");
    std::fs::create_dir_all(&dir).unwrap();
    let a = r#"{"type":"assistant","sessionId":"parent","cwd":"/work/p","timestamp":"2026-11-01T10:00:00Z","message":{"id":"m1","model":"claude-sonnet-4-6","content":[],"usage":{"input_tokens":1000,"output_tokens":1}}}"#;
    let c = r#"{"type":"cost-state","sessionId":"child","totalCostUSD":0}"#;
    std::fs::write(dir.join("child.jsonl"), format!("{a}\n{c}\n")).unwrap();
    let v = sb.json(&[
        "usage",
        "--projects",
        d.path().to_str().unwrap(),
        "--no-index",
        "--json",
        "report",
        "--by",
        "model",
    ]);
    let g = v["groups"].as_object().unwrap();
    assert!(
        g.values()
            .all(|x| !(x["cost_usd"] == 0.0 && x["cost_source"] == "estimate")),
        "{g:?}"
    );
}

#[cfg(unix)]
#[test]
fn an_unreadable_transcript_is_counted_and_reported() {
    use std::os::unix::fs::PermissionsExt;
    let sb = Sb::new();
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("-p-u");
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("u1.jsonl");
    std::fs::write(&f, "{}\n").unwrap();
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o000)).unwrap();
    let args = [
        "usage",
        "--projects",
        d.path().to_str().unwrap(),
        "--no-index",
    ];
    let mut j = args.to_vec();
    j.extend(["--json", "sessions"]);
    let v = sb.json(&j);
    let mut t = args.to_vec();
    t.push("sessions");
    let text = sb.ok(&t);
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(v["unreadable_files"], 1);
    assert!(text.contains("could not be read"), "{text}");
    // the key is there (0) when everything reads
    let ok = usage_json(&sb, &[], &["sessions"]);
    assert_eq!(ok["unreadable_files"], 0);
}

/// `usage ai run` with a stub `claude` (no money): a transcript that cannot be read is skipped and
/// counted, and the label already paid for is stored (advisor finding 4).
#[cfg(unix)]
#[test]
fn ai_run_skips_an_unreadable_transcript_and_keeps_the_labels_already_made() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let home = d.path().join("home");
    std::fs::create_dir_all(home.join(".claude/kanban-kit")).unwrap();
    std::fs::write(
        home.join(".claude/kanban-kit/usage-settings.json"),
        r#"{"ai_enabled":true}"#,
    )
    .unwrap();
    let proj = d.path().join("projects/-p-ai");
    std::fs::create_dir_all(&proj).unwrap();
    let line = |sid: &str| {
        format!(
            r#"{{"type":"user","sessionId":"{sid}","cwd":"/work/p","timestamp":"2026-11-01T10:00:00Z","message":{{"role":"user","content":"hello"}}}}"#
        )
    };
    std::fs::write(proj.join("a.jsonl"), format!("{}\n", line("a"))).unwrap();
    std::fs::write(proj.join("b.jsonl"), format!("{}\n", line("b"))).unwrap();
    let bin_dir = d.path().join("bin");
    std::fs::create_dir_all(&bin_dir).unwrap();
    let stub = bin_dir.join("claude");
    std::fs::write(
        &stub,
        "#!/bin/sh\necho '{\"satisfaction\":\"satisfied\",\"outcome\":\"completed\"}'\n",
    )
    .unwrap();
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();
    // the scan sees b (its entry exists) but reading it fails
    let unreadable = proj.join("b.jsonl");
    // first scan while readable would index its content: make it unreadable only after an index exists
    let idx = d.path().join("idx.json");
    let scan = std::process::Command::new(bin())
        .args([
            "usage",
            "--projects",
            d.path().join("projects").to_str().unwrap(),
            "--index",
            idx.to_str().unwrap(),
            "--json",
            "sessions",
        ])
        .env("HOME", &home)
        .output()
        .unwrap();
    assert!(scan.status.success(), "{}", se(&scan));
    std::fs::set_permissions(&unreadable, std::fs::Permissions::from_mode(0o000)).unwrap();
    let o = output_retry(|| {
        let mut c = std::process::Command::new(bin());
        c.args([
            "usage",
            "--projects",
            d.path().join("projects").to_str().unwrap(),
            "--index",
            idx.to_str().unwrap(),
            "--json",
            "ai",
            "run",
            "--yes",
        ])
        .env("HOME", &home)
        .env("PATH", &bin_dir);
        c
    });
    std::fs::set_permissions(&unreadable, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert!(o.status.success(), "{} {}", so(&o), se(&o));
    let out = so(&o);
    assert!(
        out.contains("\"labelled\":1") || out.contains("\"labelled\": 1"),
        "{out}"
    );
    assert!(
        out.contains("\"unreadable_transcripts\":1")
            || out.contains("\"unreadable_transcripts\": 1"),
        "{out}"
    );
    let labels = std::fs::read_to_string(home.join(".claude/kanban-kit/ai-labels.json")).unwrap();
    assert!(
        labels.contains("\"a\"") && !labels.contains("\"b\""),
        "{labels}"
    );
}

/// The refusal message for an index made from another folder gives the command that gets it back (advisor finding B).
#[cfg(unix)]
#[test]
fn the_message_for_a_moved_projects_folder_gives_the_command_that_reads_the_history() {
    let d = tempfile::tempdir().unwrap();
    let home = d.path().join("home");
    let dot = home.join(".claude");
    std::fs::create_dir_all(&dot).unwrap();
    let (a, b) = (d.path().join("A"), d.path().join("B"));
    for x in [&a, &b] {
        std::fs::create_dir_all(x.join("-p")).unwrap();
    }
    let line = r#"{"type":"assistant","sessionId":"x","cwd":"/work/p","timestamp":"2026-11-01T10:00:00Z","message":{"id":"m1","model":"claude-sonnet-4-6","content":[],"usage":{"input_tokens":1,"output_tokens":1}}}"#;
    std::fs::write(a.join("-p/x.jsonl"), format!("{line}\n")).unwrap();
    std::os::unix::fs::symlink(&a, dot.join("projects")).unwrap();
    let run = |args: &[&str]| {
        std::process::Command::new(bin())
            .args(args)
            .env("HOME", &home)
            .output()
            .unwrap()
    };
    let first = run(&["usage", "--json", "sessions"]);
    assert!(first.status.success(), "{}", se(&first));
    std::fs::remove_file(a.join("-p/x.jsonl")).unwrap();
    std::fs::remove_file(dot.join("projects")).unwrap();
    std::os::unix::fs::symlink(&b, dot.join("projects")).unwrap();
    let refused = run(&["usage", "--json", "sessions"]);
    assert_eq!(refused.status.code(), Some(2));
    let msg = se(&refused);
    let idx = home.join(".claude/kanban-kit/usage-index.json");
    // follow the advice literally
    let a_real = a.canonicalize().unwrap();
    assert!(
        msg.contains(&format!("--projects {}", a_real.display())),
        "{msg}"
    );
    assert!(msg.contains(&format!("--index {}", idx.display())), "{msg}");
    let back = run(&[
        "usage",
        "--projects",
        a_real.to_str().unwrap(),
        "--index",
        idx.to_str().unwrap(),
        "--json",
        "sessions",
    ]);
    assert!(back.status.success(), "{}", se(&back));
    let v: serde_json::Value = serde_json::from_slice(&back.stdout).unwrap();
    assert_eq!(v["total"], 1);
}

/// The advice works when the old folder is really gone (moved away), and with spaces in the path.
#[cfg(unix)]
#[test]
fn the_advised_command_reads_the_history_of_a_folder_that_no_longer_exists() {
    let d = tempfile::tempdir().unwrap();
    let home = d.path().join("my home");
    let dot = home.join(".claude");
    std::fs::create_dir_all(&dot).unwrap();
    let (old, new) = (d.path().join("Old dir"), d.path().join("New dir"));
    std::fs::create_dir_all(old.join("-p")).unwrap();
    std::fs::create_dir_all(new.join("-q")).unwrap();
    let line = r#"{"type":"assistant","sessionId":"x","cwd":"/work/p","timestamp":"2026-11-01T10:00:00Z","message":{"id":"m1","model":"claude-sonnet-4-6","content":[],"usage":{"input_tokens":1,"output_tokens":1}}}"#;
    std::fs::write(old.join("-p/x.jsonl"), format!("{line}\n")).unwrap();
    std::os::unix::fs::symlink(&old, dot.join("projects")).unwrap();
    let run = |args: &[&str]| {
        std::process::Command::new(bin())
            .args(args)
            .env("HOME", &home)
            .output()
            .unwrap()
    };
    assert!(run(&["usage", "--json", "sessions"]).status.success());
    let old_real = old.canonicalize().unwrap();
    std::fs::remove_file(dot.join("projects")).unwrap();
    std::fs::remove_dir_all(&old).unwrap();
    std::os::unix::fs::symlink(&new, dot.join("projects")).unwrap();
    let refused = run(&["usage", "--json", "sessions"]);
    assert_eq!(refused.status.code(), Some(2));
    let msg = se(&refused);
    // the paths have spaces: they are quoted so the command can be pasted
    assert!(
        msg.contains(&format!("--projects '{}'", old_real.display())),
        "{msg}"
    );
    let idx = home.join(".claude/kanban-kit/usage-index.json");
    let back = run(&[
        "usage",
        "--projects",
        old_real.to_str().unwrap(),
        "--index",
        idx.to_str().unwrap(),
        "--json",
        "sessions",
    ]);
    assert!(back.status.success(), "{}", se(&back));
    let v: serde_json::Value = serde_json::from_slice(&back.stdout).unwrap();
    assert_eq!(v["total"], 1);
    assert_eq!(v["sessions"][0]["deleted"], true);
    // without the index naming it, a missing folder is still a mistake
    let o = run(&[
        "usage",
        "--projects",
        old_real.to_str().unwrap(),
        "--no-index",
        "--json",
        "sessions",
    ]);
    assert_eq!(o.status.code(), Some(2));
}
