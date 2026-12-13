//! Turning an MCP server of `~/.claude.json` off for every project: Claude Code has no
//! user-wide switch, so the kit takes the entry out of `mcpServers` and keeps its definition in
//! its manifest until the server is turned on again.
mod common;
use common::*;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use kit_cli::tui::App;
use kit_core::{Engine, Env, Scope};
use serde_json::{json, Value};

const BIG: &str = "{\n  \"numStartups\": 7,\n  \"mcpServers\": {\n    \"kanban\": {\"command\": \"kb-mcp\", \"args\": [\"--port\", \"10001\"], \"env\": {\"K\": \"v\"}},\n    \"other\": {\"type\": \"http\", \"url\": \"https://example.test/mcp\"}\n  },\n  \"theme\": \"dark\"\n}\n";

fn sb() -> Sb {
    let sb = Sb::new();
    sb.write(&sb.claude_json(), BIG);
    sb
}

fn cj(sb: &Sb) -> Value {
    serde_json::from_str(&sb.read(&sb.claude_json())).unwrap()
}

fn manifest(sb: &Sb) -> Value {
    serde_json::from_str(&sb.read(&sb.home().join(".claude/kanban-kit/manifest.json"))).unwrap()
}

fn stash_records(sb: &Sb) -> Vec<Value> {
    manifest(sb)["owned"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e["rule"].as_str().unwrap_or("").starts_with("mcp-stash:"))
        .collect()
}

fn item(sb: &Sb, scope: &str, name: &str) -> Value {
    let v = sb.json(&["list", "--scope", scope, "--json"]);
    v["items"]
        .as_array()
        .or(v.as_array())
        .unwrap()
        .iter()
        .find(|i| i["kind"] == "mcp" && i["name"] == name)
        .cloned()
        .unwrap_or(Value::Null)
}

#[test]
fn turning_a_user_server_off_takes_it_out_of_mcp_servers_and_keeps_its_definition() {
    let sb = sb();
    let before = cj(&sb);
    let out = sb.ok(&["disable", "mcp", "kanban", "--scope", "user"]);
    assert!(out.contains("enable mcp kanban --scope user"), "{out}");
    let after = cj(&sb);
    assert!(after["mcpServers"].get("kanban").is_none(), "{after}");
    assert_eq!(after["mcpServers"]["other"], before["mcpServers"]["other"]);
    assert_eq!(after["numStartups"], 7);
    assert_eq!(after["theme"], "dark");
    // every other byte stays: the file is the old one minus the kanban line
    let text = sb.read(&sb.claude_json());
    assert!(text.contains("\"other\": {\"type\": \"http\""), "{text}");
    assert!(text.starts_with("{\n  \"numStartups\": 7,\n"), "{text}");
    assert!(!sb.backups().is_empty());
    let rec = stash_records(&sb);
    assert_eq!(rec.len(), 1, "{rec:?}");
    assert_eq!(rec[0]["prev"], before["mcpServers"]["kanban"]);
}

#[test]
fn turning_it_on_puts_the_same_definition_back_and_drops_the_record() {
    let sb = sb();
    let before = cj(&sb);
    sb.ok(&["disable", "mcp", "kanban", "--scope", "user"]);
    sb.ok(&["enable", "mcp", "kanban", "--scope", "user"]);
    assert_eq!(cj(&sb), before);
    assert!(stash_records(&sb).is_empty());
}

#[test]
fn the_list_shows_a_server_that_is_off_for_every_project() {
    let sb = sb();
    let on = item(&sb, "user", "kanban");
    assert_eq!(on["enabled"], true, "{on}");
    assert_eq!(on["controllable"], "yes", "{on}");
    sb.ok(&["disable", "mcp", "kanban", "--scope", "user"]);
    let off = item(&sb, "user", "kanban");
    assert_eq!(off["enabled"], false, "{off}");
    assert_eq!(off["controllable"], "yes", "{off}");
    // a project sees it too, as off and not switchable there
    let p = item(&sb, "project", "kanban");
    assert_eq!(p["enabled"], false, "{p}");
    assert_eq!(p["controllable"], "no", "{p}");
    assert!(p["note"].as_str().unwrap().contains("user"), "{p}");
}

#[test]
fn a_server_that_is_not_in_the_user_file_is_refused_and_says_where_it_is_switched() {
    let sb = sb();
    let o = sb.run(&["disable", "mcp", "nope", "--scope", "user"]);
    assert_eq!(o.status.code(), Some(2), "{}", se(&o));
    assert!(se(&o).contains("--scope project"), "{}", se(&o));
    assert_eq!(sb.read(&sb.claude_json()), BIG);
    // not one for the project either: a server of this project's own list
    let o = sb.run(&["enable", "mcp", "nope", "--scope", "user"]);
    assert_eq!(o.status.code(), Some(2), "{}", se(&o));
    assert_eq!(sb.read(&sb.claude_json()), BIG);
}

#[test]
fn doing_it_twice_changes_nothing_the_second_time() {
    let sb = sb();
    sb.ok(&["disable", "mcp", "kanban", "--scope", "user"]);
    let once = sb.read(&sb.claude_json());
    let out = sb.ok(&["disable", "mcp", "kanban", "--scope", "user"]);
    assert!(out.contains("no change"), "{out}");
    assert_eq!(sb.read(&sb.claude_json()), once);
    assert_eq!(stash_records(&sb).len(), 1);
    sb.ok(&["enable", "mcp", "kanban", "--scope", "user"]);
    let out = sb.ok(&["enable", "mcp", "kanban", "--scope", "user"]);
    assert!(out.contains("no change"), "{out}");
}

#[test]
fn a_dry_run_writes_nothing() {
    let sb = sb();
    sb.ok(&["--dry-run", "disable", "mcp", "kanban", "--scope", "user"]);
    assert_eq!(sb.read(&sb.claude_json()), BIG);
    assert!(!sb.home().join(".claude/kanban-kit/manifest.json").exists());
}

#[test]
fn claude_code_putting_the_server_back_is_noticed_and_the_newer_definition_is_kept() {
    let sb = sb();
    sb.ok(&["disable", "mcp", "kanban", "--scope", "user"]);
    // Claude Code rewrote the file with the server again, changed (an old copy was in memory)
    let mut v = cj(&sb);
    v["mcpServers"]["kanban"] = json!({"command": "kb-mcp", "args": ["--port", "10002"]});
    sb.write(
        &sb.claude_json(),
        &serde_json::to_string_pretty(&v).unwrap(),
    );
    // the list says it is on, and turning it on only drops the stale record
    assert_eq!(item(&sb, "user", "kanban")["enabled"], true);
    let out = sb.ok(&["enable", "mcp", "kanban", "--scope", "user"]);
    assert!(out.contains("no change"), "{out}");
    assert!(stash_records(&sb).is_empty());
    assert_eq!(cj(&sb)["mcpServers"]["kanban"]["args"][1], "10002");
    // turning it off again keeps the definition that is there now
    sb.ok(&["disable", "mcp", "kanban", "--scope", "user"]);
    assert_eq!(
        stash_records(&sb)[0]["prev"]["args"][1],
        "10002",
        "the record holds the definition that was removed"
    );
}

#[test]
fn the_tui_turns_a_user_server_off_with_space_and_writes_it() {
    let sb = sb();
    let key = |c: KeyCode| KeyEvent::new(c, KeyModifiers::NONE);
    let mut app = App::new(Engine::new(Env::new(sb.home(), &sb.proj())), Scope::User);
    app.on_key(key(KeyCode::Tab)); // MCP: 'all connectors' first, then kanban and other by name
    app.on_key(key(KeyCode::Down));
    app.on_key(key(KeyCode::Char(' ')));
    assert_eq!(app.pending_count(), 1);
    app.on_key(key(KeyCode::Char('w')));
    app.on_key(key(KeyCode::Char('y')));
    let v = cj(&sb);
    let servers = v["mcpServers"].as_object().unwrap();
    assert_eq!(servers.len(), 1, "one server was taken out: {v}");
    assert_eq!(stash_records(&sb).len(), 1);
}
