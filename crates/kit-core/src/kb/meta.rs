//! Commands about the tools themselves: `call`, `tools`, `tool`, `doctor`, `help`.

use super::args::Args;
use super::client::{classify, discover_port, Board, ToolOutput, Transport};
use super::render::{compact, first_line};
use super::Outcome;
use crate::error::{KitError, Result};
use serde_json::{json, Value};
use std::io::Read;

/// Keywords of the JSON Schema the board publishes for each tool (not fields of a ticket).
mod schema {
    /// What a property or tool is for.
    pub const DESCRIPTION: &str = "description";
    /// The kind of value a property holds.
    pub const TYPE: &str = "type";
}

/// The tools of the board this kit was written against (board 5.8.0, MCP server 1.27).
pub const EXPECTED_TOOLS: [&str; 13] = [
    "get_projects",
    "list_tickets",
    "get_ticket",
    "docs_read",
    "manage_project",
    "manage_ticket",
    "ticket_items",
    "ticket_branches",
    "docs_write",
    "ai_schedules",
    "knowledge",
    "board_wait",
    "ai_run",
];

/// The help text of kb: its commands grouped by what they work on (not every verb is listed).
pub const HELP: &str = "\
kanban-kit kb: work the Kanban board with short commands (the board must be running).
  read     projects [P] | list [P] | show KEY | docs [P] | doc PAGE | search WORDS
  ticket   new | edit | status | start | finish | rm | reopen | pend | resume | workspace KEY
           rel KEY block|unblock|link|unlink TARGET (KEY waits until TARGET is done)
           rel KEY doc|undoc PAGE
  items    comment | log | ac | task | test     KEY add TEXT.. | KEY N done|open|rm
           (N is the number `show` prints, or the id `add` printed; --is TEXT checks N is still that item)
           comment/log/test: KEY N edit TEXT (ac, task: rm, then add)
  docs     doc new|edit|update|move|copy|rm|restore|comment|reply|resolve|reopen|import|versions
           doc comments PAGE
  other    project new|edit | member add|rm | branch KEY add|update|rm|checkout NAME | wait
           stream status|subscribe|wait|mode|flush|state|unsubscribe (canvas|doc) ID ...
  files    diagram new|save|show|rm|restore | sketch new|save|show | upload FILE | attach KEY FILE
           canvas new|update|comment|show|rm|restore | diagrams | sketches | canvases [--all]
           canvas design-system ID [--section S] | canvas design-system-set ID JSON|--file F|-
  board    schedule list|get|new|edit|preview|pause|resume|rm|run
           knowledge index|search|read|memory|remember|forget
  rest     page settings and the guides: call TOOL '{json}' (kb tool NAME shows the arguments)
  anything call TOOL '{json}'   tools   tool NAME   doctor   batch FILE|-
Flags: --as NAME --role ROLE --json --full --yes --dry-run --timeout SECONDS (default 120).
Long text: --file F, or - for stdin. ai_run only works inside runs the board starts.
Exit codes: 0 done, 2 the call was wrong, 3 the board refused it, 1 the board is not reachable.";

/// `help`, or `help WORD`: only the lines of the help that mention WORD (the whole help when none does).
pub fn help_for(word: Option<&str>) -> String {
    let Some(w) = word.filter(|w| !w.is_empty()) else {
        return HELP.to_string();
    };
    let w = w.to_ascii_lowercase();
    if let Some(u) = super::usage::for_word(&w) {
        return format!("{u}\n(`kanban-kit kb help` lists every command.)");
    }
    let lines: Vec<&str> = HELP
        .lines()
        .enumerate()
        .filter(|(i, l)| *i > 0 && l.to_ascii_lowercase().contains(&w))
        .map(|(_, l)| l)
        .collect();
    if lines.is_empty() {
        HELP.to_string()
    } else {
        let mut out = vec![format!("kanban-kit kb help {w}:")];
        out.extend(lines.iter().map(|l| l.to_string()));
        out.push("`kanban-kit kb help` lists everything.".to_string());
        out.join("\n")
    }
}

/// `call TOOL [JSON | - | --file F]`: any tool, any arguments.
pub fn call(t: &dyn Transport, a: &Args, stdin: &mut dyn Read) -> Result<Outcome> {
    let tool = a.pos.get(1).ok_or_else(|| {
        KitError::User(
            "call needs a tool name: `kb call TOOL '{\"action\":...}'` (see `kb tools`)".into(),
        )
    })?;
    let raw = match (a.get("file"), a.pos.get(2).map(String::as_str)) {
        (Some(f), _) => std::fs::read_to_string(f)
            .map_err(|e| KitError::User(format!("cannot read {f}: {e}")))?,
        (None, Some("-")) => read_all(stdin)?,
        (None, Some(j)) => j.to_string(),
        (None, None) => "{}".to_string(),
    };
    let args: Value = serde_json::from_str(&raw).map_err(|e| {
        KitError::User(format!(
            "the arguments are not JSON ({e}): write one object, e.g. '{{\"action\":\"list\"}}'; `kb tool {tool}` shows them"
        ))
    })?;
    if !args.is_object() {
        return Err(KitError::User(
            "the arguments must be one JSON object".into(),
        ));
    }
    if a.has("dry-run") {
        return Ok(Outcome::text(format!(
            "would call {tool} {}",
            serde_json::to_string(&args).unwrap_or_default()
        )));
    }
    let out = t.call(tool, &args)?;
    answer(out, a).map_err(|e| match e {
        KitError::User(m) if m.to_lowercase().contains("unknown tool") => {
            KitError::User(format!("{m}; `kb tools` lists the tools the board has"))
        }
        KitError::User(m) if !m.contains("kb tool ") => {
            KitError::User(format!("{m} (the arguments of {tool}: `kb tool {tool}`)"))
        }
        other => other,
    })
}

/// Turn a tool's answer into output: an error becomes the right exit code; `--json` compacts.
pub fn answer(out: ToolOutput, a: &Args) -> Result<Outcome> {
    if out.is_error {
        return Err(classify(out.text.trim()));
    }
    if a.has("json") && !a.has("full") {
        if let Ok(v) = serde_json::from_str::<Value>(&out.text) {
            return Ok(Outcome::text(
                serde_json::to_string(&compact(&v)).unwrap_or(out.text),
            ));
        }
    }
    Ok(Outcome::text(out.text.trim_end().to_string()))
}

/// The text of a tool answer, or the exit code its error deserves.
pub fn answer_text(out: ToolOutput) -> Result<String> {
    if out.is_error {
        return Err(classify(out.text.trim()));
    }
    Ok(out.text)
}

/// Reads all of a text from a reader, as an I/O error when it cannot.
pub fn read_all(r: &mut dyn Read) -> Result<String> {
    let mut s = String::new();
    r.read_to_string(&mut s)
        .map_err(|e| KitError::Io(format!("cannot read standard input: {e}")))?;
    Ok(s)
}

/// The tools the board lists, from its tools/list answer.
fn tool_list(t: &dyn Transport) -> Result<Vec<Value>> {
    let r = t.rpc("tools/list", json!({}))?;
    Ok(r.get("tools")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default())
}

/// The action names a tool takes, from the enum of its action argument.
fn actions_of(tool: &Value) -> Vec<String> {
    tool.pointer("/inputSchema/properties/action/enum")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// What doctor compares: for each tool its argument names and the values of its enum arguments.
fn signature(tool: &Value) -> Value {
    let mut props: Vec<String> = Vec::new();
    let mut enums = serde_json::Map::new();
    if let Some(o) = tool
        .pointer("/inputSchema/properties")
        .and_then(Value::as_object)
    {
        for (k, p) in o {
            props.push(k.clone());
            if let Some(e) = enum_of(p) {
                let mut vals: Vec<&str> = e.split('|').collect();
                vals.sort();
                enums.insert(k.clone(), json!(vals));
            }
        }
    }
    props.sort();
    json!({"props": props, "enums": enums})
}

/// `tools`: one line per tool with its actions. `--snapshot` prints what doctor compares with.
pub fn tools(t: &dyn Transport, a: &Args) -> Result<Outcome> {
    if a.has("snapshot") {
        let mut m = serde_json::Map::new();
        for tool in tool_list(t)? {
            if let Some(n) = tool.get("name").and_then(Value::as_str) {
                m.insert(n.to_string(), signature(&tool));
            }
        }
        return Ok(Outcome::text(
            serde_json::to_string_pretty(&Value::Object(m)).unwrap_or_default(),
        ));
    }
    let mut lines = Vec::new();
    for tool in tool_list(t)? {
        let name = tool.get("name").and_then(Value::as_str).unwrap_or("?");
        let acts = actions_of(&tool);
        if acts.is_empty() {
            lines.push(format!(
                "{name}: {}",
                first_line(
                    tool.get(schema::DESCRIPTION)
                        .and_then(Value::as_str)
                        .unwrap_or(""),
                    90
                )
            ));
        } else {
            lines.push(format!("{name}: {}", acts.join("|")));
        }
    }
    lines.push(
        "`kb tool NAME` shows the arguments of one tool; `kb call NAME '{json}'` calls it.".into(),
    );
    Ok(Outcome::lines(lines))
}

/// The JSON type of an argument; the first non-null type when it is one of several.
fn type_of(p: &Value) -> String {
    if let Some(t) = p.get(schema::TYPE).and_then(Value::as_str) {
        return t.to_string();
    }
    p.get("anyOf")
        .and_then(Value::as_array)
        .and_then(|a| {
            a.iter().find_map(|x| {
                x.get(schema::TYPE)
                    .and_then(Value::as_str)
                    .filter(|t| *t != "null")
                    .map(str::to_string)
            })
        })
        .unwrap_or_else(|| "any".into())
}

/// The allowed values of an argument joined with bars, or None when it has no list.
fn enum_of(p: &Value) -> Option<String> {
    let direct = p.get("enum").and_then(Value::as_array);
    let nested = p.get("anyOf").and_then(Value::as_array).and_then(|a| {
        a.iter()
            .find_map(|x| x.get("enum").and_then(Value::as_array))
    });
    direct.or(nested).map(|e| {
        e.iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("|")
    })
}

/// `tool NAME`: its description's first line and one line per argument.
pub fn tool(t: &dyn Transport, a: &Args) -> Result<Outcome> {
    let name = a
        .pos
        .get(1)
        .ok_or_else(|| KitError::User("tool needs a name: see `kb tools`".into()))?;
    let list = tool_list(t)?;
    let tool = list
        .iter()
        .find(|x| x.get("name").and_then(Value::as_str) == Some(name.as_str()))
        .ok_or_else(|| {
            let names: Vec<&str> = list
                .iter()
                .filter_map(|x| x.get("name").and_then(Value::as_str))
                .collect();
            KitError::User(format!(
                "no tool named {name:?}; the board has: {}",
                names.join(", ")
            ))
        })?;
    if a.has("json") {
        return Ok(Outcome::text(
            serde_json::to_string(tool).unwrap_or_default(),
        ));
    }
    let mut lines = vec![first_line(
        tool.get(schema::DESCRIPTION)
            .and_then(Value::as_str)
            .unwrap_or(""),
        160,
    )];
    let required: Vec<&str> = tool
        .pointer("/inputSchema/required")
        .and_then(Value::as_array)
        .map(|r| r.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    if let Some(props) = tool
        .pointer("/inputSchema/properties")
        .and_then(Value::as_object)
    {
        for (k, p) in props {
            let star = if required.contains(&k.as_str()) {
                "*"
            } else {
                ""
            };
            let en = enum_of(p).map(|e| format!(" [{e}]")).unwrap_or_default();
            let d = first_line(
                p.get(schema::DESCRIPTION)
                    .and_then(Value::as_str)
                    .unwrap_or(""),
                110,
            );
            lines.push(format!("  {k}{star} ({}){en}: {d}", type_of(p)));
        }
    }
    if a.has("full") {
        lines.push(String::new());
        lines.push(
            tool.get(schema::DESCRIPTION)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
        );
    }
    Ok(Outcome::lines(lines))
}

/// `doctor`: what was tried and what answered. Needs no working board.
/// The tools as this kit knows them: `kb tools --snapshot` of board 5.8.0.
const BASELINE: &str = include_str!("expected_tools.json");

/// What is different between the tool list the board gave and the one this kit was written for.
fn drift(have: &[Value]) -> Vec<String> {
    let base: Value = serde_json::from_str(BASELINE).unwrap_or(Value::Null);
    let mut out = Vec::new();
    let names = |v: &Value| -> Vec<String> {
        v.as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    };
    for tool in have {
        let Some(n) = tool.get("name").and_then(Value::as_str) else {
            continue;
        };
        let Some(b) = base.get(n) else {
            out.push(format!("new tool {n}"));
            continue;
        };
        let sig = signature(tool);
        let (bp, hp) = (names(&b["props"]), names(&sig["props"]));
        for x in hp.iter().filter(|x| !bp.contains(x)) {
            out.push(format!("{n}: new argument {x}"));
        }
        for x in bp.iter().filter(|x| !hp.contains(x)) {
            out.push(format!("{n}: argument {x} is gone"));
        }
        if let Some(be) = b["enums"].as_object() {
            for (k, bv) in be {
                let hv = names(&sig["enums"][k]);
                let bv = names(bv);
                for x in hv.iter().filter(|x| !bv.contains(x)) {
                    out.push(format!("{n}.{k}: new value {x}"));
                }
                for x in bv.iter().filter(|x| !hv.contains(x)) {
                    out.push(format!("{n}.{k}: value {x} is gone"));
                }
            }
        }
        if let Some(he) = sig["enums"].as_object() {
            for k in he.keys().filter(|k| b["enums"].get(k.as_str()).is_none()) {
                out.push(format!("{n}.{k}: now has a list of values"));
            }
        }
    }
    for n in names(&json!(base
        .as_object()
        .map(|o| o.keys().cloned().collect::<Vec<_>>())
        .unwrap_or_default()))
    {
        if !have
            .iter()
            .any(|t| t.get("name").and_then(Value::as_str) == Some(n.as_str()))
        {
            out.push(format!("tool {n} is gone"));
        }
    }
    out
}

/// Checks the board connection and its tool list against what this kit expects.
pub fn doctor(board: Result<Board>, source: String, as_json: bool) -> Result<Outcome> {
    let fail = |lines: Vec<String>, why: String, code: i32| Outcome {
        lines,
        value: None,
        failed: Some((code, why)),
    };
    let board = match board {
        Ok(b) => b,
        Err(e) => {
            let msg = format!("port: not found ({e})");
            return Ok(fail(
                if as_json {
                    vec![json!({"ok": false, "error": msg}).to_string()]
                } else {
                    vec![msg]
                },
                e.to_string(),
                e.exit_code(),
            ));
        }
    };
    let init = board.rpc(
        "initialize",
        json!({"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"kanban-kit","version":env!("CARGO_PKG_VERSION")}}),
    );
    let r = match init {
        Err(e) => {
            let msg = format!("board: not reachable at port {} ({e})", board.port);
            return Ok(fail(
                if as_json {
                    vec![json!({"ok": false, "port": board.port, "source": source, "error": e.to_string()}).to_string()]
                } else {
                    vec![format!("port: {} ({source})", board.port), msg]
                },
                e.to_string(),
                e.exit_code(),
            ));
        }
        Ok(r) => r,
    };
    let name = r
        .pointer("/serverInfo/name")
        .and_then(Value::as_str)
        .unwrap_or("?")
        .to_string();
    let ver = r
        .pointer("/serverInfo/version")
        .and_then(Value::as_str)
        .unwrap_or("?")
        .to_string();
    let list = tool_list(&board)?;
    let have: Vec<String> = list
        .iter()
        .filter_map(|x| x.get("name").and_then(Value::as_str).map(str::to_string))
        .collect();
    let missing: Vec<&str> = EXPECTED_TOOLS
        .iter()
        .copied()
        .filter(|n| !have.iter().any(|h| h == n))
        .collect();
    let new: Vec<&String> = have
        .iter()
        .filter(|h| !EXPECTED_TOOLS.contains(&h.as_str()))
        .collect();
    let d = drift(&list);
    if as_json {
        return Ok(Outcome::text(
            json!({
                "ok": true,
                "port": board.port,
                "source": source,
                "board": {"name": name, "version": ver},
                "tools": have.len(),
                "expected": EXPECTED_TOOLS.len(),
                "missing": missing,
                "new": new,
                "drift": d,
            })
            .to_string(),
        ));
    }
    let mut lines = vec![
        format!("port: {} ({source})", board.port),
        format!("board: {name} {ver} answers at {}", board.describe()),
    ];
    if missing.is_empty() && new.is_empty() {
        lines.push(format!("tools: {} as this kit expects", have.len()));
    } else {
        lines.push(format!(
            "tools: {} (this kit expects {}); missing: {}; new: {}. `kb call` reaches any tool; named commands may be out of date",
            have.len(),
            EXPECTED_TOOLS.len(),
            if missing.is_empty() { "none".into() } else { missing.join(", ") },
            if new.is_empty() { "none".into() } else { new.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ") }
        ));
    }
    if d.is_empty() {
        lines.push("arguments: the same as this kit was written for".into());
    } else {
        lines.push(format!(
            "arguments differ from what this kit was written for ({}): {}. Named commands may miss them; `kb tool NAME` shows the arguments and `kb call` reaches them",
            d.len(),
            d.join("; ")
        ));
    }
    Ok(Outcome::lines(lines))
}

/// Where the port came from, for `doctor`.
pub fn port_source() -> String {
    if std::env::var("KANBAN_PORT")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
    {
        "from KANBAN_PORT".into()
    } else {
        "from the board's config.json".into()
    }
}

/// The board found from its port, with a 10 second timeout for the doctor check.
pub fn board_for_doctor() -> Result<Board> {
    Ok(Board {
        port: discover_port()?,
        timeout: std::time::Duration::from_secs(10),
    })
}

#[cfg(test)]
mod drift_tests {
    use super::*;

    fn tool(name: &str, props: Value) -> Value {
        json!({"name": name, "inputSchema": {"properties": props}})
    }

    #[test]
    fn a_new_enum_value_a_dropped_argument_and_a_new_tool_are_all_reported() {
        let base: Value = serde_json::from_str(BASELINE).unwrap();
        // the baseline itself has no drift
        let same: Vec<Value> = base
            .as_object()
            .unwrap()
            .iter()
            .map(|(n, s)| {
                let mut props = serde_json::Map::new();
                for p in s["props"].as_array().unwrap() {
                    let k = p.as_str().unwrap();
                    let mut def = json!({schema::TYPE: "string"});
                    if let Some(e) = s["enums"].get(k) {
                        def = json!({schema::TYPE: "string", "enum": e});
                    }
                    props.insert(k.to_string(), def);
                }
                tool(n, Value::Object(props))
            })
            .collect();
        assert!(drift(&same).is_empty(), "{:?}", drift(&same));
        let mut changed = same.clone();
        let items = changed
            .iter_mut()
            .find(|t| t["name"] == "ticket_items")
            .unwrap();
        let props = items["inputSchema"]["properties"].as_object_mut().unwrap();
        props.remove("response");
        let mut en: Vec<Value> = props["item"]["enum"].as_array().unwrap().clone();
        en.push(json!("foo"));
        props["item"]["enum"] = Value::Array(en);
        changed.push(tool("brand_new", json!({})));
        changed.retain(|t| t["name"] != "board_wait");
        let d = drift(&changed).join("; ");
        assert!(d.contains("ticket_items: argument response is gone"), "{d}");
        assert!(d.contains("ticket_items.item: new value foo"), "{d}");
        assert!(d.contains("new tool brand_new"), "{d}");
        assert!(d.contains("tool board_wait is gone"), "{d}");
    }
}
