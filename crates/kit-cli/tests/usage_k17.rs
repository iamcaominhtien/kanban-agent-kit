//! CLI regression tests for the gaps the KAK-17 cases found (KAK-28, tester round findings). Sandbox HOME only.
mod common;
use common::*;
use std::process::Output;

fn line(sid: &str, ts: &str) -> String {
    format!(
        r#"{{"type":"assistant","sessionId":"{sid}","cwd":"/work/p","timestamp":"{ts}","message":{{"id":"m-{sid}","model":"claude-sonnet-4-6","content":[],"usage":{{"input_tokens":1000,"output_tokens":1}}}}}}"#
    )
}

fn projects() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("-p")).unwrap();
    std::fs::write(
        d.path().join("-p/a.jsonl"),
        format!("{}\n", line("a", "2026-11-01T10:00:00Z")),
    )
    .unwrap();
    d
}

fn run(sb: &Sb, args: &[&str]) -> Output {
    sb.run(args)
}

/// TC-21: the day report says which time zone its days are cut in.
#[test]
fn the_day_report_states_its_time_zone() {
    let sb = Sb::new();
    let d = projects();
    let v = sb.json(&[
        "usage",
        "--projects",
        d.path().to_str().unwrap(),
        "--no-index",
        "--json",
        "report",
        "--by",
        "day",
    ]);
    assert!(v["timezone"]["utc_offset_minutes"].is_i64());
    assert!(v["timezone"]["name"].is_string());
}

/// TC-50: an index from a newer kanban-kit is refused (exit 2) and left alone; an unreadable one is
/// rebuilt with a warning that names the file and the loss.
#[test]
fn a_newer_index_is_refused_and_an_unreadable_one_is_announced() {
    let sb = Sb::new();
    let d = projects();
    let idx = sb.dir.path().join("idx.json");
    let root = d.path().to_str().unwrap();
    std::fs::write(&idx, r#"{"version":9999,"files":{}}"#).unwrap();
    let o = run(
        &sb,
        &[
            "usage",
            "--projects",
            root,
            "--index",
            idx.to_str().unwrap(),
            "--json",
            "sessions",
        ],
    );
    assert_eq!(o.status.code(), Some(2), "{}", se(&o));
    assert!(
        se(&o).contains("newer kanban-kit") && se(&o).contains("idx.json"),
        "{}",
        se(&o)
    );
    assert_eq!(
        std::fs::read_to_string(&idx).unwrap(),
        r#"{"version":9999,"files":{}}"#
    );
    assert!(!sb.dir.path().join("idx.json.bad").exists());
    std::fs::write(&idx, "{ half").unwrap();
    let o = run(
        &sb,
        &[
            "usage",
            "--projects",
            root,
            "--index",
            idx.to_str().unwrap(),
            "--json",
            "sessions",
        ],
    );
    assert!(o.status.success(), "{}", se(&o));
    let e = se(&o);
    assert!(
        e.contains("idx.json") && e.contains("idx.json.bad") && e.contains("cannot be rebuilt"),
        "{e}"
    );
}

/// TC-90: nothing found is said, a dangling link and an unreadable folder are errors that name the path.
#[cfg(unix)]
#[test]
fn nothing_found_a_dangling_link_and_an_unreadable_folder_are_said() {
    use std::os::unix::fs::PermissionsExt;
    let sb = Sb::new();
    let empty = sb.dir.path().join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let o = run(
        &sb,
        &[
            "usage",
            "--projects",
            empty.to_str().unwrap(),
            "--no-index",
            "sessions",
        ],
    );
    assert!(o.status.success());
    assert!(
        se(&o).contains("no transcripts found at") && se(&o).contains("empty"),
        "{}",
        se(&o)
    );
    // a link to a folder that is not there
    let dangling = sb.dir.path().join("link");
    std::os::unix::fs::symlink(sb.dir.path().join("gone"), &dangling).unwrap();
    let o = run(
        &sb,
        &[
            "usage",
            "--projects",
            dangling.to_str().unwrap(),
            "--no-index",
            "sessions",
        ],
    );
    assert_eq!(o.status.code(), Some(2), "{}", se(&o));
    assert!(
        se(&o).contains("link") && se(&o).contains("does not exist"),
        "{}",
        se(&o)
    );
    // a folder we may not list
    let locked = sb.dir.path().join("locked");
    std::fs::create_dir_all(&locked).unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    let o = run(
        &sb,
        &[
            "usage",
            "--projects",
            locked.to_str().unwrap(),
            "--no-index",
            "sessions",
        ],
    );
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(o.status.code(), Some(1), "{}", se(&o));
    assert!(
        se(&o).contains("cannot read") && se(&o).contains("locked"),
        "{}",
        se(&o)
    );
}

/// TC-52: an unreadable file and an unreadable project folder are named with what to do; the report still prints.
#[cfg(unix)]
#[test]
fn unreadable_files_and_folders_are_named_with_a_hint() {
    use std::os::unix::fs::PermissionsExt;
    let sb = Sb::new();
    let d = projects();
    std::fs::create_dir_all(d.path().join("-q")).unwrap();
    std::fs::write(
        d.path().join("-q/b.jsonl"),
        format!("{}\n", line("b", "2026-11-01T11:00:00Z")),
    )
    .unwrap();
    let hidden = d.path().join("-q");
    std::fs::create_dir_all(d.path().join("-r")).unwrap();
    std::fs::set_permissions(d.path().join("-r"), std::fs::Permissions::from_mode(0o000)).unwrap();
    std::fs::set_permissions(&hidden, std::fs::Permissions::from_mode(0o000)).unwrap();
    let o = run(
        &sb,
        &[
            "usage",
            "--projects",
            d.path().to_str().unwrap(),
            "--no-index",
            "--json",
            "sessions",
        ],
    );
    std::fs::set_permissions(&hidden, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::set_permissions(d.path().join("-r"), std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(o.status.success(), "{}", se(&o));
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["unreadable_files"], 2);
    assert_eq!(v["total"], 1);
    let e = se(&o);
    assert!(
        e.contains("chmod u+r") && e.contains("-q") && e.contains("-r"),
        "{e}"
    );
    // a folder that cannot be written for the index
    let ro = sb.dir.path().join("ro");
    std::fs::create_dir_all(&ro).unwrap();
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o555)).unwrap();
    let o = run(
        &sb,
        &[
            "usage",
            "--projects",
            d.path().to_str().unwrap(),
            "--index",
            ro.join("i.json").to_str().unwrap(),
            "--json",
            "sessions",
        ],
    );
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(o.status.success());
    assert!(
        se(&o).contains("Make the folder writable") && se(&o).contains("--no-index"),
        "{}",
        se(&o)
    );
}

/// TC-55, TC-92: skipped lines are reported, in the JSON and on stderr.
#[test]
fn skipped_lines_are_reported() {
    let sb = Sb::new();
    let d = projects();
    let p = d.path().join("-p/a.jsonl");
    let text = format!("{}not json\n\u{0}\n", std::fs::read_to_string(&p).unwrap());
    std::fs::write(&p, text).unwrap();
    let o = run(
        &sb,
        &[
            "usage",
            "--projects",
            d.path().to_str().unwrap(),
            "--no-index",
            "--json",
            "sessions",
        ],
    );
    assert!(o.status.success());
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["skipped_lines"], 2);
    assert_eq!(v["sessions"][0]["skipped_lines"], 2);
    assert!(se(&o).contains("2 line(s)"), "{}", se(&o));
    // the original file has `n` lines; the first bad one is the next
    let n = std::fs::read_to_string(&p).unwrap().lines().count() - 2;
    assert_eq!(v["warnings"][0]["first_line"], n + 1);
    assert!(
        se(&o).contains(&format!("the first is line {}", n + 1)),
        "{}",
        se(&o)
    );
}

/// TC-13: report groups carry the count of parts without a price.
#[test]
fn report_groups_have_an_unpriced_count() {
    let sb = Sb::new();
    let d = projects();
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
    assert_eq!(v["groups"]["claude-sonnet-4-6"]["unpriced"], 0);
}

/// TC-70: comparing needs two saved runs and says so.
#[test]
fn compare_with_a_missing_run_says_a_second_run_is_needed() {
    let sb = Sb::new();
    let o = run(&sb, &["usage", "context", "--compare", "1", "2"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(se(&o).contains("two saved runs"), "{}", se(&o));
}

/// An index that exists but cannot be read is not replaced.
#[cfg(unix)]
#[test]
fn an_index_that_cannot_be_read_is_left_alone() {
    use std::os::unix::fs::PermissionsExt;
    let sb = Sb::new();
    let d = projects();
    let idx = sb.dir.path().join("idx.json");
    let root = d.path().to_str().unwrap();
    let ok = run(
        &sb,
        &[
            "usage",
            "--projects",
            root,
            "--index",
            idx.to_str().unwrap(),
            "--json",
            "sessions",
        ],
    );
    assert!(ok.status.success());
    let before = std::fs::read(&idx).unwrap();
    std::fs::set_permissions(&idx, std::fs::Permissions::from_mode(0o000)).unwrap();
    let o = run(
        &sb,
        &[
            "usage",
            "--projects",
            root,
            "--index",
            idx.to_str().unwrap(),
            "--json",
            "sessions",
        ],
    );
    std::fs::set_permissions(&idx, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(o.status.code(), Some(1), "{}", se(&o));
    assert!(se(&o).contains("cannot read the index"), "{}", se(&o));
    assert_eq!(std::fs::read(&idx).unwrap(), before);
}

/// TC-37, TC-55: running sessions are left out of the report and counted; skipped lines name their file.
#[cfg(unix)]
#[test]
fn the_report_counts_running_sessions_it_leaves_out_and_warnings_name_the_file() {
    let sb = Sb::new();
    let d = projects();
    // a session written just now: it runs
    let now = {
        let s = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let o = std::process::Command::new("date")
            .args(["-u", "-r", &s.to_string(), "+%Y-%m-%dT%H:%M:%SZ"])
            .output();
        match o {
            Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim().to_string(),
            _ => String::from_utf8_lossy(
                &std::process::Command::new("date")
                    .args(["-u", "-d", &format!("@{s}"), "+%Y-%m-%dT%H:%M:%SZ"])
                    .output()
                    .unwrap()
                    .stdout,
            )
            .trim()
            .to_string(),
        }
    };
    std::fs::create_dir_all(d.path().join("-live")).unwrap();
    std::fs::write(
        d.path().join("-live/live.jsonl"),
        format!("{}\nnot json\n", line("live", &now)),
    )
    .unwrap();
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
    assert_eq!(v["running_excluded"], 1);
    // only the finished session's 1000 tokens are in the totals
    assert_eq!(v["groups"]["claude-sonnet-4-6"]["input"], 1000);
    let s = sb.json(&[
        "usage",
        "--projects",
        d.path().to_str().unwrap(),
        "--no-index",
        "--json",
        "sessions",
    ]);
    assert_eq!(s["warnings"][0]["file"], "-live/live.jsonl");
    assert_eq!(s["warnings"][0]["lines"], 1);
}
