use super::client::{ToolOutput, Transport};
use super::*;
use crate::error::Result;
use serde_json::{json, Value};
use std::sync::Mutex;

/// One recorded REST request: `(method, path, body, timeout)`.
type RestCall = (String, String, Option<Value>, Option<std::time::Duration>);

/// A board that records what it was asked and answers from a list.
pub struct Fake {
    pub calls: Mutex<Vec<(String, Value)>>,
    pub answers: Mutex<Vec<ToolOutput>>,
    pub rest_calls: Mutex<Vec<RestCall>>,
    pub rest_answers: Mutex<Vec<Value>>,
    pub tools: Value,
}

impl Fake {
    pub fn new(answers: Vec<ToolOutput>) -> Fake {
        Fake {
            calls: Mutex::new(vec![]),
            answers: Mutex::new(answers),
            rest_calls: Mutex::new(vec![]),
            rest_answers: Mutex::new(vec![]),
            tools: json!({"tools": []}),
        }
    }

    pub fn with_rest(rest_answers: Vec<Value>) -> Fake {
        Fake {
            calls: Mutex::new(vec![]),
            answers: Mutex::new(vec![]),
            rest_calls: Mutex::new(vec![]),
            rest_answers: Mutex::new(rest_answers),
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
    fn rest(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
        timeout: Option<std::time::Duration>,
    ) -> Result<Value> {
        self.rest_calls.lock().unwrap().push((
            method.to_string(),
            path.to_string(),
            body.cloned(),
            timeout,
        ));
        let mut a = self.rest_answers.lock().unwrap();
        Ok(if a.is_empty() { json!({}) } else { a.remove(0) })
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

#[test]
fn stream_lifecycle_calls_the_right_rest_endpoints_and_formats_output() {
    let f = Fake::with_rest(vec![
        json!({
            "subscriber": {"id": "cs_abc123", "agent_name": "Antigravity"},
            "stream": {"mode": "batch"}
        }),
        json!({
            "mode": "batch",
            "pending_count": 2,
            "subscribers": [
                {"id": "cs_abc123", "agent_name": "Antigravity", "status": "listening", "queued_count": 0, "active_thread_ids": []}
            ]
        }),
        json!({
            "events": [
                {"thread_id": "ct_1", "author": "Tien", "body": "fix button", "board_id": "b_1", "is_reply": false}
            ],
            "timed_out": false,
            "disconnected": false,
            "mode": "batch"
        }),
        json!({
            "events": [],
            "timed_out": false,
            "disconnected": true,
            "disconnect_reason": "user_disconnected",
            "do_not_reconnect": true,
            "message": "Disconnected by user in the UI.",
            "mode": "batch"
        }),
        json!({"mode": "realtime", "pending_count": 0}),
        json!({"delivered": 2, "subscribers": 1}),
        json!({"id": "cs_abc123", "status": "working"}),
        json!({"removed": true}),
    ]);

    let o = exec_with(
        &f,
        &argv(&[
            "stream",
            "subscribe",
            "canvas",
            "cv_1",
            "--as",
            "Antigravity",
            "--session",
            "s-1",
        ]),
        &mut std::io::empty(),
    )
    .unwrap();
    assert_eq!(o.value.as_deref(), Some("cs_abc123"));
    assert!(o.lines[0].contains("ok stream subscribed cs_abc123 Antigravity (batch)"));

    let o = exec_with(
        &f,
        &argv(&["stream", "status", "canvas", "cv_1"]),
        &mut std::io::empty(),
    )
    .unwrap();
    assert!(o.lines[0].contains("canvas cv_1: mode=batch, pending=2, subscribers=1"));
    assert!(o.lines[1].contains("cs_abc123 Antigravity [listening]"));

    let o = exec_with(
        &f,
        &argv(&["stream", "wait", "canvas", "cv_1", "cs_abc123"]),
        &mut std::io::empty(),
    )
    .unwrap();
    assert_eq!(o.lines, vec!["ct_1 [new] Tien board=b_1: fix button"]);

    let o = exec_with(
        &f,
        &argv(&[
            "stream",
            "wait",
            "canvas",
            "cv_1",
            "cs_abc123",
            "--timeout",
            "30",
        ]),
        &mut std::io::empty(),
    )
    .unwrap();
    assert!(o.lines[0].contains("disconnected (user_disconnected, do_not_reconnect)"));

    let o = exec_with(
        &f,
        &argv(&["stream", "mode", "canvas", "cv_1", "realtime"]),
        &mut std::io::empty(),
    )
    .unwrap();
    assert_eq!(o.lines, vec!["ok stream mode realtime (pending 0)"]);

    let o = exec_with(
        &f,
        &argv(&["stream", "flush", "canvas", "cv_1", "--sub", "cs_abc123"]),
        &mut std::io::empty(),
    )
    .unwrap();
    assert_eq!(
        o.lines,
        vec!["ok stream flushed 2 comments to 1 subscribers"]
    );

    let o = exec_with(
        &f,
        &argv(&["stream", "state", "canvas", "cv_1", "cs_abc123", "working"]),
        &mut std::io::empty(),
    )
    .unwrap();
    assert_eq!(o.lines, vec!["ok stream cs_abc123 working"]);

    let o = exec_with(
        &f,
        &argv(&["stream", "unsubscribe", "canvas", "cv_1", "cs_abc123"]),
        &mut std::io::empty(),
    )
    .unwrap();
    assert_eq!(o.lines, vec!["ok stream unsubscribed cs_abc123"]);

    let calls = f.rest_calls.lock().unwrap();
    assert_eq!(calls[0].0, "POST");
    assert_eq!(calls[0].1, "/comment-streams/canvas/cv_1/subscribe");
    assert_eq!(
        calls[0].2,
        Some(json!({"agent_name": "Antigravity", "session_id": "s-1"}))
    );
    // default wait uses timeout=0 and Duration::ZERO (wait forever)
    assert_eq!(
        calls[2].1,
        "/comment-streams/canvas/cv_1/subscribers/cs_abc123/wait?timeout=0"
    );
    assert_eq!(calls[2].3, Some(std::time::Duration::ZERO));
    // bounded wait adds 15s socket slack
    assert_eq!(
        calls[3].1,
        "/comment-streams/canvas/cv_1/subscribers/cs_abc123/wait?timeout=30"
    );
    assert_eq!(calls[3].3, Some(std::time::Duration::from_secs(45)));
    assert_eq!(calls[7].0, "DELETE");
    assert_eq!(
        calls[7].1,
        "/comment-streams/canvas/cv_1/subscribers/cs_abc123"
    );
}

#[test]
fn stream_validation_errors_and_take_timeout_passthrough() {
    let f = Fake::new(vec![]);
    assert_eq!(
        exec_with(
            &f,
            &argv(&["stream", "status", "ticket", "KAK-1"]),
            &mut std::io::empty()
        )
        .unwrap_err()
        .exit_code(),
        2
    );
    assert_eq!(
        exec_with(
            &f,
            &argv(&["stream", "mode", "canvas", "cv_1", "fast"]),
            &mut std::io::empty()
        )
        .unwrap_err()
        .exit_code(),
        2
    );
    assert_eq!(
        exec_with(
            &f,
            &argv(&["stream", "state", "canvas", "cv_1", "cs_1", "idle"]),
            &mut std::io::empty()
        )
        .unwrap_err()
        .exit_code(),
        2
    );
    assert_eq!(
        exec_with(
            &f,
            &argv(&[
                "stream",
                "wait",
                "canvas",
                "cv_1",
                "cs_1",
                "--timeout",
                "9999"
            ]),
            &mut std::io::empty()
        )
        .unwrap_err()
        .exit_code(),
        2
    );
    // take_timeout leaves --timeout 0 alone for `stream`
    let (kept, t) = take_timeout(&argv(&[
        "stream",
        "wait",
        "canvas",
        "cv_1",
        "cs_1",
        "--timeout",
        "0",
    ]))
    .unwrap();
    assert_eq!(t, None);
    assert!(kept.contains(&"0".to_string()));
}

#[test]
fn canvases_all_and_ai_author_on_canvas_and_doc_replies() {
    let f = Fake::new(vec![
        ToolOutput {
            is_error: false,
            text: "[]".into(),
        },
        ToolOutput {
            is_error: false,
            text: "{\"id\":\"ct_1\"}".into(),
        },
        ToolOutput {
            is_error: false,
            text: "{\"id\":\"t_1\"}".into(),
        },
    ]);
    exec_with(&f, &argv(&["canvases", "--all"]), &mut std::io::empty()).unwrap();
    // canvases --all with a project is refused
    assert_eq!(
        exec_with(
            &f,
            &argv(&["canvases", "TST", "--all"]),
            &mut std::io::empty()
        )
        .unwrap_err()
        .exit_code(),
        2
    );
    exec_with(
        &f,
        &argv(&[
            "canvas",
            "comment",
            "cv_1",
            "Fixed spacing",
            "--thread",
            "ct_1",
            "--as",
            "Antigravity",
        ]),
        &mut std::io::empty(),
    )
    .unwrap();
    exec_with(
        &f,
        &argv(&[
            "doc",
            "reply",
            "t_1",
            "Updated section",
            "--as",
            "Antigravity",
        ]),
        &mut std::io::empty(),
    )
    .unwrap();

    let calls = f.calls.lock().unwrap();
    assert_eq!(calls[0].0, "docs_read");
    assert_eq!(calls[0].1, json!({"action": "canvases"}));
    assert_eq!(calls[1].0, "docs_write");
    assert_eq!(
        calls[1].1,
        json!({
            "action": "canvas_comment",
            "canvas_id": "cv_1",
            "body": "Fixed spacing",
            "thread_id": "ct_1",
            "author": "Antigravity"
        })
    );
    assert_eq!(calls[2].0, "docs_write");
    assert_eq!(
        calls[2].1,
        json!({
            "action": "reply",
            "thread_id": "t_1",
            "body": "Updated section",
            "author": "Antigravity"
        })
    );
}

#[test]
fn canvas_design_system_read_write_and_stream_anchors() {
    let f = Fake::new(vec![
        ToolOutput {
            is_error: false,
            text: "{\"canvas_id\":\"cv_1\",\"rev\":2,\"tokens\":[]}".into(),
        },
        ToolOutput {
            is_error: false,
            text: "{\"canvas_id\":\"cv_1\",\"rev\":3}".into(),
        },
        ToolOutput {
            is_error: false,
            text: "{\"canvas_id\":\"cv_1\",\"rev\":4}".into(),
        },
        ToolOutput {
            is_error: false,
            text: "{\"canvas_id\":\"cv_1\",\"rev\":5}".into(),
        },
        ToolOutput {
            is_error: false,
            text: "{\"id\":\"cv_1\"}".into(),
        },
    ]);
    exec_with(
        &f,
        &argv(&["canvas", "design-system", "cv_1", "--section", " Tokens "]),
        &mut std::io::empty(),
    )
    .unwrap();
    // Invalid --section exits 2
    assert_eq!(
        exec_with(
            &f,
            &argv(&["canvas", "design-system", "cv_1", "--section", "bogus"]),
            &mut std::io::empty()
        )
        .unwrap_err()
        .exit_code(),
        2
    );
    // Inline JSON
    exec_with(
        &f,
        &argv(&["canvas", "design-system-set", "cv_1", "{\"tokens\":[]}"]),
        &mut std::io::empty(),
    )
    .unwrap();
    // Via stdin `-`
    let mut stdin_json = b"{\"shared_css\":\":root{}\"}".as_slice();
    exec_with(
        &f,
        &argv(&["canvas", "design-system-set", "cv_1", "-"]),
        &mut stdin_json,
    )
    .unwrap();
    // Via --file F
    let tmp = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(tmp.path(), "{\"source_canvas_id\":\"cv_base\"}\n").unwrap();
    exec_with(
        &f,
        &argv(&[
            "canvas",
            "design-system-set",
            "cv_1",
            "--file",
            tmp.path().to_str().unwrap(),
        ]),
        &mut std::io::empty(),
    )
    .unwrap();
    // Both JSON and --file refused
    assert_eq!(
        exec_with(
            &f,
            &argv(&[
                "canvas",
                "design-system-set",
                "cv_1",
                "{}",
                "--file",
                tmp.path().to_str().unwrap(),
            ]),
            &mut std::io::empty()
        )
        .unwrap_err()
        .exit_code(),
        2
    );
    // Invalid JSON refused (and positional JSON error does not say `--JSON`)
    let bad_json = exec_with(
        &f,
        &argv(&["canvas", "design-system-set", "cv_1", "[1,2]"]),
        &mut std::io::empty(),
    )
    .unwrap_err();
    assert_eq!(bad_json.exit_code(), 2);
    assert!(
        bad_json
            .to_string()
            .starts_with("JSON must be a JSON object"),
        "{bad_json}"
    );
    // TEXT + --file conflict on existing table command
    let both_text = exec_with(
        &f,
        &argv(&[
            "canvas",
            "comment",
            "cv_1",
            "hello",
            "--file",
            tmp.path().to_str().unwrap(),
        ]),
        &mut std::io::empty(),
    )
    .unwrap_err();
    assert_eq!(both_text.exit_code(), 2);
    assert!(both_text.to_string().contains("not both"), "{both_text}");

    // canvas show --path: existing path refused without --force, accepted with --force
    let existing = tempfile::tempdir().unwrap();
    let existing_str = existing.path().to_str().unwrap();
    assert_eq!(
        exec_with(
            &f,
            &argv(&[
                "canvas",
                "show",
                "cv_1",
                "--frame",
                "b_1",
                "--path",
                existing_str
            ]),
            &mut std::io::empty()
        )
        .unwrap_err()
        .exit_code(),
        2
    );
    exec_with(
        &f,
        &argv(&[
            "canvas",
            "show",
            "cv_1",
            "--frame",
            "b_1",
            "--path",
            existing_str,
            "--force",
        ]),
        &mut std::io::empty(),
    )
    .unwrap();

    let calls = f.calls.lock().unwrap();
    assert_eq!(calls[0].0, "docs_read");
    assert_eq!(
        calls[0].1,
        json!({"action": "canvas_design_system", "canvas_id": "cv_1", "section": "tokens"})
    );
    assert_eq!(calls[1].0, "docs_write");
    assert_eq!(
        calls[1].1,
        json!({"action": "canvas_design_system", "canvas_id": "cv_1", "data": {"tokens": []}})
    );
    assert_eq!(
        calls[2].1,
        json!({"action": "canvas_design_system", "canvas_id": "cv_1", "data": {"shared_css": ":root{}"}})
    );
    assert_eq!(
        calls[3].1,
        json!({"action": "canvas_design_system", "canvas_id": "cv_1", "data": {"source_canvas_id": "cv_base"}})
    );
    assert_eq!(calls[4].0, "docs_read");
    assert_eq!(calls[4].1["action"], "canvas");
    assert_eq!(calls[4].1["board_id"], "b_1");
    assert_eq!(calls[4].1["path"], existing_str);

    // Stream wait renders design_system_rev and all 4 anchor kinds
    let sf = Fake::with_rest(vec![json!({
        "events": [
            {
                "thread_id": "ct_1",
                "author": "Tien",
                "body": "tighten padding",
                "board_id": "b_1",
                "is_reply": false,
                "design_system_rev": 3,
                "anchor": {"kind": "element", "sel": ".cta-btn"}
            },
            {
                "thread_id": "ct_2",
                "author": "Tien",
                "body": "move card",
                "board_id": "b_1",
                "is_reply": false,
                "anchor": {"kind": "box", "rect": {"x": 10.0, "y": 20.0, "w": 100.0, "h": 50.0}}
            },
            {
                "thread_id": "ct_3",
                "author": "Tien",
                "body": "sketch here",
                "board_id": "b_1",
                "is_reply": false,
                "anchor": {"kind": "freehand", "points": [[0, 0], [1, 1], [2, 2]]}
            },
            {
                "thread_id": "ct_4",
                "author": "Tien",
                "body": "pin",
                "board_id": "b_1",
                "is_reply": false,
                "anchor": {"kind": "point", "x": 42.5, "y": 80.0}
            },
            {
                "thread_id": "ct_5",
                "author": "Tien",
                "body": "fallbacks",
                "is_reply": true,
                "design_system_rev": 0,
                "anchor": {"kind": "box", "rect": {"x": 10.0}}
            },
            {
                "thread_id": "ct_6",
                "author": "Tien",
                "body": "bare elem",
                "is_reply": false,
                "anchor": {"kind": "element"}
            },
            {
                "thread_id": "ct_7",
                "author": "Tien",
                "body": "legacy sel",
                "is_reply": false,
                "anchor": {"sel": "#hero"}
            },
            {
                "thread_id": "ct_8",
                "author": "Tien",
                "body": "future kind",
                "is_reply": false,
                "anchor": {"kind": "lasso"}
            }
        ],
        "timed_out": false,
        "disconnected": false,
        "mode": "batch"
    })]);
    let o = exec_with(
        &sf,
        &argv(&["stream", "wait", "canvas", "cv_1", "cs_1"]),
        &mut std::io::empty(),
    )
    .unwrap();
    assert_eq!(
        o.lines,
        vec![
            "ct_1 [new] Tien board=b_1 ds_rev=3 anchor=element(sel=\".cta-btn\"): tighten padding",
            "ct_2 [new] Tien board=b_1 anchor=box(10,20,100,50): move card",
            "ct_3 [new] Tien board=b_1 anchor=freehand(3pts): sketch here",
            "ct_4 [new] Tien board=b_1 anchor=point(42.5,80): pin",
            "ct_5 [reply] Tien anchor=box: fallbacks",
            "ct_6 [new] Tien anchor=element: bare elem",
            "ct_7 [new] Tien anchor=sel=\"#hero\": legacy sel",
            "ct_8 [new] Tien anchor=lasso: future kind",
        ]
    );
}

fn attach_file(dir: &std::path::Path, name: &str) -> String {
    let p = dir.join(name);
    std::fs::write(&p, b"evidence").unwrap();
    p.to_string_lossy().into_owned()
}

#[test]
fn test_run_sends_each_attach_as_an_absolute_path_in_files() {
    let d = tempfile::tempdir().unwrap();
    let (shot, log) = (
        attach_file(d.path(), "a.png"),
        attach_file(d.path(), "b.log"),
    );
    let f = board_after_run(json!([
        {"role": "tester", "status": "pass", "proof": "seen\n![a.png](/uploads/x)", "at": "2026-12-14T10:00:00Z"}
    ]));
    let o = exec_with(
        &f,
        &argv(&[
            "test", "KAK-1", "TC-1", "run", "pass", "--proof", "seen", "--role", "tester",
            "--attach", &shot, "--attach", &log,
        ]),
        &mut std::io::empty(),
    )
    .unwrap();
    let r = recorded(&f);
    assert_eq!(r[0]["files"], json!([shot, log]));
    assert_eq!(r[0]["proof"], "seen");
    // the board added a link after the proof: that is what it was asked to do, not a lost proof
    assert!(
        o.lines
            .iter()
            .any(|l| l.starts_with("board has: TC-1 tester pass")),
        "{:?}",
        o.lines
    );
}

#[test]
fn test_run_resolves_a_relative_attach_and_refuses_a_missing_file_before_sending() {
    let f = board_with_tc1();
    let e = exec_with(
        &f,
        &argv(&[
            "test",
            "KAK-1",
            "TC-1",
            "run",
            "pass",
            "--attach",
            "no-such-file-kbm43.png",
        ]),
        &mut std::io::empty(),
    )
    .unwrap_err();
    assert!(
        e.to_string()
            .contains("cannot attach no-such-file-kbm43.png: no such file"),
        "{e}"
    );
    assert!(
        recorded(&f).is_empty(),
        "nothing is sent for a missing file"
    );

    // a relative path that exists is sent as an absolute one
    let name = "kbm43-relative-attach.txt";
    std::fs::write(name, b"x").unwrap();
    let f = board_after_run(
        json!([{"role": "executor", "status": "pass", "proof": null, "at": "2026-12-14T10:00:00Z"}]),
    );
    let res = exec_with(
        &f,
        &argv(&["test", "KAK-1", "TC-1", "run", "pass", "--attach", name]),
        &mut std::io::empty(),
    );
    let sent = recorded(&f);
    std::fs::remove_file(name).unwrap();
    res.unwrap();
    let path = sent[0]["files"][0].as_str().unwrap();
    assert!(
        std::path::Path::new(path).is_absolute() && path.ends_with(name),
        "{path}"
    );
}

fn tc1_with_files(notes: Value) -> ToolOutput {
    ToolOutput {
        is_error: false,
        text: json!({"test_cases": [{"code": "TC-1", "runs": [], "notes_files": notes,
            "test_data_files": [], "expected_files": []}]})
        .to_string(),
    }
}

#[test]
fn test_edit_adds_to_the_files_the_case_has_in_all_three_lists() {
    let d = tempfile::tempdir().unwrap();
    let (a, b, c) = (
        attach_file(d.path(), "n.png"),
        attach_file(d.path(), "d.csv"),
        attach_file(d.path(), "e.pdf"),
    );
    let old = json!({"id": "o1", "name": "old.log", "url": "/uploads/old-o1.log", "size": 3, "type": "text/plain"});
    let f = board_with_tc1_files(&old);
    let o = exec_with(
        &f,
        &argv(&[
            "test",
            "KAK-1",
            "TC-1",
            "edit",
            "--attach",
            &a,
            "--data-file",
            &b,
            "--expected-file",
            &c,
            "--dry-run",
        ]),
        &mut std::io::empty(),
    )
    .unwrap();
    let line = o.lines.join("\n");
    for (key, path) in [
        ("notes_files", &a),
        ("test_data_files", &b),
        ("expected_files", &c),
    ] {
        assert!(
            // the line shows the path as JSON does: a Windows path has its backslashes doubled
            line.contains(key)
                && line.contains(serde_json::to_string(path).unwrap().trim_matches('"')),
            "{key}: {line}"
        );
    }
    // the board adds them to what the case has, in one write: only the new paths are sent
    assert!(line.contains("\"append_files\":true"), "{line}");
    assert!(!line.contains("/uploads/old-o1.log"), "{line}");
}

fn board_with_tc1_files(old: &Value) -> Fake {
    Fake::new(vec![tc1_with_files(json!([old]))])
}

#[test]
fn test_edit_fails_when_the_board_kept_fewer_files_than_were_sent() {
    let d = tempfile::tempdir().unwrap();
    let a = attach_file(d.path(), "n.png");
    let old = json!({"id": "o1", "name": "old.log", "url": "/uploads/old-o1.log"});
    // the case, the write, and a read-back that shows only the old file
    let f = Fake::new(vec![
        tc1_with_files(json!([old.clone()])),
        ToolOutput {
            is_error: false,
            text: "ok KAK-1 test_case update t-1".into(),
        },
        tc1_with_files(json!([old])),
    ]);
    let e = exec_with(
        &f,
        &argv(&["test", "KAK-1", "TC-1", "edit", "--attach", &a]),
        &mut std::io::empty(),
    )
    .unwrap_err();
    assert_eq!(e.exit_code(), 1);
    assert!(
        e.to_string()
            .contains("shows 1 file(s) in notes_files of TC-1 instead of 2"),
        "{e}"
    );
}

#[test]
fn test_show_lists_the_files_of_every_case_even_a_passing_one() {
    let f = Fake::new(vec![ToolOutput {
        is_error: false,
        text: json!({"test_cases": [{"code": "TC-1", "status": "pass", "title": "t",
            "notes_files": [{"name": "a.png"}, {"name": "b.log"}], "expected_files": [{"name": "e.pdf"}]}]})
        .to_string(),
    }]);
    let o = exec_with(
        &f,
        &argv(&["show", "KAK-1", "--only", "tests"]),
        &mut std::io::empty(),
    )
    .unwrap();
    let text = o.lines.join("\n");
    assert!(
        text.contains("test TC-1 files notes: a.png, b.log | expected: e.pdf"),
        "{text}"
    );
}

#[test]
fn test_edit_fails_when_another_write_replaced_the_file_just_sent() {
    let d = tempfile::tempdir().unwrap();
    let a = attach_file(d.path(), "mine.png");
    let other = json!({"id": "o1", "name": "theirs.log", "url": "/uploads/theirs-o1.log"});
    // the list was empty, this edit sent [mine.png], and a parallel edit's write is what the board kept: same length
    let f = Fake::new(vec![
        tc1_with_files(json!([])),
        ToolOutput {
            is_error: false,
            text: "ok KAK-1 test_case update t-1".into(),
        },
        tc1_with_files(json!([other])),
    ]);
    let e = exec_with(
        &f,
        &argv(&["test", "KAK-1", "TC-1", "edit", "--attach", &a]),
        &mut std::io::empty(),
    )
    .unwrap_err();
    assert!(e.to_string().contains("and not mine.png"), "{e}");
}

/// A board answer to a change, with the `watch` field an outside AI is given.
fn changed_with_watch(id: &str, kind: &str) -> ToolOutput {
    ToolOutput {
        is_error: false,
        text: json!({
            "id": id,
            "version": 2,
            "watch": {"kind": kind, "id": id, "session": "s9", "command": "curl ...", "note": "..."}
        })
        .to_string(),
    }
}

#[test]
fn a_batch_prints_each_listen_command_once() {
    let f = Fake::new(vec![
        changed_with_watch("p1", "doc"),
        changed_with_watch("p1", "doc"),
        changed_with_watch("p2", "doc"),
    ]);
    let text = "doc reply p1 --text a\ndoc reply p1 --text b\ndoc reply p2 --text c\n";
    let o = exec_with(&f, &argv(&["batch", "-"]), &mut text.as_bytes()).unwrap();
    let listens: Vec<&String> = o.lines.iter().filter(|l| l.contains("listen: ")).collect();
    assert_eq!(listens.len(), 2, "{:?}", o.lines);
}

#[test]
fn a_change_after_the_user_stopped_a_listener_does_not_ask_to_listen_unconditionally() {
    let mut answer = changed_with_watch("p1", "doc");
    let mut body: serde_json::Value = serde_json::from_str(&answer.text).unwrap();
    body["watch"]["after_stop"] = json!(true);
    answer.text = body.to_string();
    let f = Fake::new(vec![answer]);
    let o = exec_with(
        &f,
        &argv(&["doc", "reply", "p1", "--text", "done"]),
        &mut std::io::empty(),
    )
    .unwrap();
    let line = o.lines.iter().find(|l| l.starts_with("listen: ")).unwrap();
    assert!(
        line.starts_with("listen: the user stopped an earlier listener here. Only if"),
        "{line}"
    );
    assert!(!line.contains("background now"), "{line}");
}

#[test]
fn a_change_prints_the_command_that_listens_for_comments() {
    let f = Fake::new(vec![changed_with_watch("cv_1", "canvas")]);
    let o = exec_with(
        &f,
        &argv(&["canvas", "rm", "cv_1", "--yes"]),
        &mut std::io::empty(),
    )
    .unwrap();
    assert!(!o.lines[0].contains("curl"), "{:?}", o.lines);
    // the program is named by its full path: an older `kanban-kit` on PATH has no `listen`
    let kit = std::env::current_exe().unwrap();
    let kit = crate::install::shell_word(&kit);
    assert_eq!(
        o.lines[1],
        format!(
            "listen: run `{kit} kb stream listen canvas cv_1 --session s9` in the background now; \
             it returns when the user sends comments"
        )
    );

    let f = Fake::new(vec![changed_with_watch("th_1", "doc")]);
    let o = exec_with(
        &f,
        &argv(&[
            "doc",
            "reply",
            "th_1",
            "--text",
            "done",
            "--as",
            "Antigravity",
        ]),
        &mut std::io::empty(),
    )
    .unwrap();
    assert!(
        o.lines[0].starts_with("ok doc replied th_1"),
        "{:?}",
        o.lines
    );
    assert!(
        o.lines[1].contains("kb stream listen doc th_1 --session s9 --as Antigravity`"),
        "{:?}",
        o.lines
    );
}

#[test]
fn stream_listen_subscribes_and_waits_in_one_call_and_says_how_to_go_on() {
    let f = Fake::with_rest(vec![
        json!({"events": [{"thread_id": "th_1", "author": "Tien", "body": "Sửa đoạn đầu"}]}),
        json!({"events": [], "disconnected": true, "disconnect_reason": "replaced"}),
    ]);
    let line = ["stream", "listen", "canvas", "cv_1", "--session", "s9"];
    let o = exec_with(&f, &argv(&line), &mut std::io::empty()).unwrap();
    assert_eq!(o.lines[0], "th_1 [new] Tien: Sửa đoạn đầu");
    assert!(
        o.lines[1].starts_with("next: answer each thread")
            && o.lines[1].ends_with(" kb stream listen canvas cv_1 --session s9"),
        "{:?}",
        o.lines
    );
    let calls = f.rest_calls.lock().unwrap().clone();
    assert_eq!(
        calls[0].1,
        "/comment-streams/canvas/cv_1/listen?agent=Claude&session=s9&timeout=0"
    );

    // another wait has taken over: no command to run
    let o = exec_with(&f, &argv(&line), &mut std::io::empty()).unwrap();
    assert_eq!(o.lines.len(), 1, "{:?}", o.lines);
}

/// A board that answers every REST call with one error.
struct Failing(Fake, fn() -> crate::error::KitError);

impl Transport for Failing {
    fn call(&self, tool: &str, args: &Value) -> Result<ToolOutput> {
        self.0.call(tool, args)
    }
    fn rpc(&self, m: &str, p: Value) -> Result<Value> {
        self.0.rpc(m, p)
    }
    fn rest(
        &self,
        _method: &str,
        _path: &str,
        _body: Option<&Value>,
        _timeout: Option<std::time::Duration>,
    ) -> Result<Value> {
        Err((self.1)())
    }
    fn describe(&self) -> String {
        self.0.describe()
    }
}

#[test]
fn stream_listen_on_a_board_without_the_route_says_to_update_the_app() {
    use crate::error::KitError;
    let line = argv(&["stream", "listen", "canvas", "cv_1"]);
    let page = || {
        KitError::Io(
            "the board answered 200 with something that is not JSON: <!doctype html>".into(),
        )
    };
    for answer in [page as fn() -> KitError, || {
        KitError::Conflict("the board answered HTTP 404: UI not built".into())
    }] {
        let f = Failing(Fake::new(vec![]), answer);
        let e = exec_with(&f, &line, &mut std::io::empty()).unwrap_err();
        assert!(e.to_string().contains("too old"), "{e}");
    }
    // a target that does not exist is not an old app
    let f = Failing(Fake::new(vec![]), || {
        KitError::Conflict("the board answered HTTP 404: No canvas with id cv_1".into())
    });
    let e = exec_with(&f, &line, &mut std::io::empty()).unwrap_err();
    assert!(e.to_string().contains("No canvas"), "{e}");
}
