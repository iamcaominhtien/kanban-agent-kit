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
