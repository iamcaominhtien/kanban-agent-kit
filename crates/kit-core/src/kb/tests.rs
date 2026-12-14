use super::client::{ToolOutput, Transport};
use super::*;
use crate::error::Result;
use serde_json::{json, Value};
use std::sync::Mutex;

/// A board that records what it was asked and answers from a list.
pub struct Fake {
    pub calls: Mutex<Vec<(String, Value)>>,
    pub answers: Mutex<Vec<ToolOutput>>,
    pub tools: Value,
}

impl Fake {
    pub fn new(answers: Vec<ToolOutput>) -> Fake {
        Fake {
            calls: Mutex::new(vec![]),
            answers: Mutex::new(answers),
            tools: json!({"tools": []}),
        }
    }
}

impl Transport for Fake {
    fn call(&self, tool: &str, args: &Value) -> Result<ToolOutput> {
        self.calls
            .lock()
            .unwrap()
            .push((tool.to_string(), args.clone()));
        let mut a = self.answers.lock().unwrap();
        Ok(if a.is_empty() {
            ToolOutput {
                is_error: false,
                text: "ok".into(),
            }
        } else {
            a.remove(0)
        })
    }
    fn rpc(&self, _m: &str, _p: Value) -> Result<Value> {
        Ok(self.tools.clone())
    }
    fn describe(&self) -> String {
        "fake".into()
    }
}

fn argv(s: &[&str]) -> Vec<String> {
    s.iter().map(|x| x.to_string()).collect()
}

#[test]
fn call_sends_the_arguments_untouched() {
    let f = Fake::new(vec![ToolOutput {
        is_error: false,
        text: "[1]\n".into(),
    }]);
    let o = exec_with(
        &f,
        &argv(&["call", "get_projects", "{\"project_id\":\"x\"}"]),
        &mut std::io::empty(),
    )
    .unwrap();
    assert_eq!(o.lines, vec!["[1]".to_string()]);
    assert_eq!(
        f.calls.lock().unwrap()[0],
        ("get_projects".into(), json!({"project_id":"x"}))
    );
}

#[test]
fn call_reads_json_from_stdin_and_refuses_non_objects() {
    let f = Fake::new(vec![]);
    let mut input: &[u8] = b"{\"a\":1}";
    exec_with(&f, &argv(&["call", "t", "-"]), &mut input).unwrap();
    assert_eq!(f.calls.lock().unwrap()[0].1, json!({"a":1}));
    assert_eq!(
        exec_with(&f, &argv(&["call", "t", "[1]"]), &mut std::io::empty())
            .unwrap_err()
            .exit_code(),
        2
    );
    assert_eq!(
        exec_with(&f, &argv(&["call", "t", "{bad"]), &mut std::io::empty())
            .unwrap_err()
            .exit_code(),
        2
    );
    assert_eq!(
        exec_with(&f, &argv(&["call"]), &mut std::io::empty())
            .unwrap_err()
            .exit_code(),
        2
    );
}

#[test]
fn call_dry_run_calls_nothing() {
    let f = Fake::new(vec![]);
    let o = exec_with(
        &f,
        &argv(&["call", "t", "{\"a\":1}", "--dry-run"]),
        &mut std::io::empty(),
    )
    .unwrap();
    assert!(o.lines[0].starts_with("would call t"));
    assert!(f.calls.lock().unwrap().is_empty());
}

#[test]
fn a_tool_error_becomes_exit_2_or_3() {
    let f = Fake::new(vec![
        ToolOutput {
            is_error: true,
            text: "Error executing tool x: x(item='a') requires author".into(),
        },
        ToolOutput {
            is_error: true,
            text: "Ticket KAK-1 is locked".into(),
        },
    ]);
    assert_eq!(
        exec_with(&f, &argv(&["call", "x"]), &mut std::io::empty())
            .unwrap_err()
            .exit_code(),
        2
    );
    assert_eq!(
        exec_with(&f, &argv(&["call", "x"]), &mut std::io::empty())
            .unwrap_err()
            .exit_code(),
        3
    );
}

#[test]
fn json_flag_drops_empty_fields() {
    let f = Fake::new(vec![ToolOutput {
        is_error: false,
        text: "{\"a\":null,\"b\":1,\"c\":[]}".into(),
    }]);
    let o = exec_with(&f, &argv(&["call", "t", "--json"]), &mut std::io::empty()).unwrap();
    assert_eq!(o.lines, vec!["{\"b\":1}".to_string()]);
}

#[test]
fn tools_and_tool_print_short_lines() {
    let mut f = Fake::new(vec![]);
    f.tools = json!({"tools":[
        {"name":"ticket_items","description":"Work on the lists.\nMore.","inputSchema":{"required":["ticket_id"],"properties":{
            "action":{"enum":["add","update"],"type":"string"},
            "ticket_id":{"type":"string","description":"Ticket ID such as IAM-12"},
            "limit":{"anyOf":[{"type":"integer"},{"type":"null"}],"description":"Page size."}}}},
        {"name":"board_wait","description":"Wait for the board.","inputSchema":{"properties":{}}}]});
    let o = exec_with(&f, &argv(&["tools"]), &mut std::io::empty()).unwrap();
    assert_eq!(o.lines[0], "ticket_items: add|update");
    assert_eq!(o.lines[1], "board_wait: Wait for the board.");
    let o = exec_with(&f, &argv(&["tool", "ticket_items"]), &mut std::io::empty()).unwrap();
    assert!(
        o.lines
            .iter()
            .any(|l| l == "  ticket_id* (string): Ticket ID such as IAM-12"),
        "{:?}",
        o.lines
    );
    assert!(
        o.lines.iter().any(|l| l == "  limit (integer): Page size."),
        "{:?}",
        o.lines
    );
    let e = exec_with(&f, &argv(&["tool", "nope"]), &mut std::io::empty()).unwrap_err();
    assert_eq!(e.exit_code(), 2);
    assert!(e.to_string().contains("ticket_items"), "{e}");
}

#[test]
fn unknown_commands_point_to_help_and_call() {
    let f = Fake::new(vec![]);
    let e = exec_with(&f, &argv(&["frobnicate"]), &mut std::io::empty()).unwrap_err();
    assert_eq!(e.exit_code(), 2);
    assert!(e.to_string().contains("kb call"), "{e}");
}

/// A board that has one test case, TC-1, on KAK-1 (`get_ticket` answers first).
fn board_with_tc1() -> Fake {
    Fake::new(vec![tc1(json!([]))])
}

fn tc1(runs: Value) -> ToolOutput {
    ToolOutput {
        is_error: false,
        text: json!({"test_cases": [{"code": "TC-1", "runs": runs}]}).to_string(),
    }
}

/// A board that has TC-1, takes the run, and then shows `runs` when it is read back.
fn board_after_run(runs: Value) -> Fake {
    Fake::new(vec![
        tc1(json!([])),
        ToolOutput {
            is_error: false,
            text: "ok KAK-1 test_case record_run r-1".into(),
        },
        tc1(runs),
    ])
}

fn recorded(f: &Fake) -> Vec<Value> {
    f.calls
        .lock()
        .unwrap()
        .iter()
        .filter(|(t, a)| t == "ticket_items" && a["action"] == "record_run")
        .map(|(_, a)| a.clone())
        .collect()
}

fn proof_file(text: &str) -> tempfile::NamedTempFile {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    std::io::Write::write_all(&mut f, text.as_bytes()).unwrap();
    f
}

#[test]
fn test_run_takes_its_proof_from_file_and_says_what_the_board_kept() {
    // KAK-20: `--file F` was accepted and silently dropped, so 62 tester runs lost their proof.
    let f = board_after_run(json!([
        {"role": "tester", "status": "pass", "proof": "R1: PASS\nevidence: tc1.txt", "at": "2026-12-14T10:00:00Z"}
    ]));
    let p = proof_file("R1: PASS\nevidence: tc1.txt\n");
    let path = p.path().to_str().unwrap();
    let o = exec_with(
        &f,
        &argv(&[
            "test", "KAK-1", "TC-1", "run", "pass", "--file", path, "--role", "tester",
        ]),
        &mut std::io::empty(),
    )
    .unwrap();
    let r = recorded(&f);
    assert_eq!(r.len(), 1);
    assert_eq!(r[0]["role"], "tester");
    assert_eq!(r[0]["proof"], "R1: PASS\nevidence: tc1.txt");
    assert!(
        o.lines
            .iter()
            .any(|l| l == "board has: TC-1 tester pass, proof 26 chars"),
        "{:?}",
        o.lines
    );
}

#[test]
fn test_run_fails_when_the_board_did_not_keep_the_proof() {
    let f = board_after_run(json!([
        {"role": "tester", "status": "pass", "proof": null, "at": "2026-12-14T10:00:00Z"}
    ]));
    let e = exec_with(
        &f,
        &argv(&[
            "test", "KAK-1", "TC-1", "run", "pass", "--proof", "seen", "--role", "tester",
        ]),
        &mut std::io::empty(),
    )
    .unwrap_err();
    assert_eq!(e.exit_code(), 1);
    let m = e.to_string();
    // The write went out: say so, keep its ok line, and point at a check, not at a blind retry.
    assert!(m.contains("ok KAK-1 test_case record_run r-1"), "{m}");
    assert!(
        m.contains("the run was recorded, but the board now shows tester pass with no proof"),
        "{m}"
    );
    assert!(m.contains("kb show KAK-1 --only tests --full"), "{m}");
}

#[test]
fn test_run_without_a_runs_list_says_it_was_not_checked() {
    let f = Fake::new(vec![
        tc1(json!([])),
        ToolOutput {
            is_error: false,
            text: "ok".into(),
        },
        ToolOutput {
            is_error: false,
            text: "{\"test_cases\":[{\"code\":\"TC-1\"}]}".into(),
        },
    ]);
    let o = exec_with(
        &f,
        &argv(&["test", "KAK-1", "TC-1", "run", "fail", "--proof", "x"]),
        &mut std::io::empty(),
    )
    .unwrap();
    assert!(
        o.lines.iter().any(|l| l.contains("not checked")),
        "{:?}",
        o.lines
    );
}

#[test]
fn test_run_refuses_a_proof_twice_an_empty_proof_or_a_missing_file() {
    let p = proof_file("from the file");
    let path = p.path().to_str().unwrap();
    let cases: Vec<(Vec<&str>, &str)> = vec![
        (vec!["--proof", "x", "--file", path], "not both"),
        (vec!["--proof", "  "], "empty"),
        (vec!["--file", "/no/such/proof.txt"], "/no/such/proof.txt"),
        (vec!["--file", ""], "needs the path"),
        (vec!["--file", "-"], "--proof -"),
    ];
    for (extra, says) in cases {
        let f = board_with_tc1();
        let mut v = vec!["test", "KAK-1", "TC-1", "run", "pass"];
        v.extend(extra);
        let e = exec_with(&f, &argv(&v), &mut std::io::empty()).unwrap_err();
        assert_eq!(e.exit_code(), 2, "{v:?}");
        assert!(e.to_string().contains(says), "{e}");
        assert!(recorded(&f).is_empty(), "{v:?} recorded a run");
    }
    let empty = proof_file(" \n");
    let f = board_with_tc1();
    let e = exec_with(
        &f,
        &argv(&[
            "test",
            "KAK-1",
            "TC-1",
            "run",
            "fail",
            "--file",
            empty.path().to_str().unwrap(),
        ]),
        &mut std::io::empty(),
    )
    .unwrap_err();
    assert_eq!(e.exit_code(), 2);
    assert!(e.to_string().contains("empty"), "{e}");
    assert!(recorded(&f).is_empty());
}

#[test]
fn test_run_and_rm_refuse_flags_they_would_drop() {
    for v in [
        vec![
            "test",
            "KAK-1",
            "TC-1",
            "run",
            "pass",
            "--proof",
            "p",
            "--notes",
            "Tester R1",
        ],
        vec![
            "test", "KAK-1", "TC-1", "run", "pass", "--proof", "p", "--status", "fail",
        ],
        vec!["test", "KAK-1", "TC-1", "rm", "--notes", "x"],
        vec![
            "test", "KAK-1", "TC-1", "run", "pass", "fail", "--proof", "p",
        ],
        vec![
            "test", "KAK-1", "TC-1", "edit", "--status", "pass", "--role", "tester",
        ],
    ] {
        let f = board_with_tc1();
        let e = exec_with(&f, &argv(&v), &mut std::io::empty()).unwrap_err();
        assert_eq!(e.exit_code(), 2, "{v:?}");
        let m = e.to_string();
        assert!(
            m.contains("does not take") || m.contains("takes no more words"),
            "{m}"
        );
        assert!(f
            .calls
            .lock()
            .unwrap()
            .iter()
            .all(|(t, _)| t != "ticket_items"));
    }
}

#[test]
fn test_run_proof_from_stdin_still_works() {
    let f = board_after_run(json!([
        {"role": "executor", "status": "pass", "proof": "from stdin", "at": "2026-12-14T10:00:00Z"}
    ]));
    exec_with(
        &f,
        &argv(&["test", "KAK-1", "TC-1", "run", "pass", "--proof", "-"]),
        &mut "from stdin\n".as_bytes(),
    )
    .unwrap();
    let r = recorded(&f);
    assert_eq!(r[0]["proof"], "from stdin");
    assert_eq!(r[0]["role"], "executor");
}

#[test]
fn test_edit_notes_read_from_stdin() {
    let f = board_with_tc1();
    exec_with(
        &f,
        &argv(&["test", "KAK-1", "TC-1", "edit", "--notes", "-"]),
        &mut "cannot check because X\n".as_bytes(),
    )
    .unwrap();
    let calls = f.calls.lock().unwrap();
    assert_eq!(calls.last().unwrap().1["notes"], "cannot check because X");
}

#[test]
fn test_edit_refuses_file_instead_of_dropping_it() {
    let p = proof_file("x");
    let f = board_with_tc1();
    let e = exec_with(
        &f,
        &argv(&[
            "test",
            "KAK-1",
            "TC-1",
            "edit",
            "--notes",
            "kept",
            "--file",
            p.path().to_str().unwrap(),
        ]),
        &mut std::io::empty(),
    )
    .unwrap_err();
    assert_eq!(e.exit_code(), 2);
    assert!(e.to_string().contains("--proof"), "{e}");
    assert!(f
        .calls
        .lock()
        .unwrap()
        .iter()
        .all(|(t, _)| t != "ticket_items"));
}

#[test]
fn test_run_proof_file_with_windows_line_ends_keeps_no_trailing_cr() {
    let f = board_after_run(json!([
        {"role": "executor", "status": "pass", "proof": "line one\r\nline two", "at": "2026-12-14T10:00:00Z"}
    ]));
    let p = proof_file("line one\r\nline two\r\n");
    exec_with(
        &f,
        &argv(&[
            "test",
            "KAK-1",
            "TC-1",
            "run",
            "pass",
            "--file",
            p.path().to_str().unwrap(),
        ]),
        &mut std::io::empty(),
    )
    .unwrap();
    assert_eq!(recorded(&f)[0]["proof"], "line one\r\nline two");
}

#[test]
fn test_edit_title_reads_from_stdin() {
    let f = board_with_tc1();
    exec_with(
        &f,
        &argv(&["test", "KAK-1", "TC-1", "edit", "--title", "-"]),
        &mut "a title from stdin\n".as_bytes(),
    )
    .unwrap();
    assert_eq!(
        f.calls.lock().unwrap().last().unwrap().1["title"],
        "a title from stdin"
    );
}

#[test]
fn test_run_whose_read_back_fails_says_the_run_was_recorded() {
    let f = Fake::new(vec![
        tc1(json!([])),
        ToolOutput {
            is_error: false,
            text: "ok KAK-1 test_case record_run r-1".into(),
        },
        ToolOutput {
            is_error: true,
            text: "Error executing tool get_ticket: timed out".into(),
        },
    ]);
    let e = exec_with(
        &f,
        &argv(&["test", "KAK-1", "TC-1", "run", "pass", "--proof", "seen"]),
        &mut std::io::empty(),
    )
    .unwrap_err();
    assert_eq!(e.exit_code(), 1);
    let m = e.to_string();
    assert!(m.contains("ok KAK-1 test_case record_run r-1"), "{m}");
    assert!(
        m.contains("the run was recorded, but reading it back failed"),
        "{m}"
    );
    assert!(m.contains("kb show KAK-1 --only tests --full"), "{m}");
}
