//! Live AI comment streams for Canvas and Docs (`/comment-streams/{canvas|doc}/{id}...`).

use super::args::Args;
use super::ctx::Cx;
use super::render::{compact, cut};
use super::{Outcome, Who};
use crate::error::{KitError, Result};
use serde_json::{json, Map, Value};
use std::time::Duration;

/// Refuses a flag the command does not take, and names the ones it takes.
fn check(a: &Args, known: &[&str]) -> Result<()> {
    match a.unknown(known) {
        Some(f) => Err(KitError::User(format!(
            "unknown flag --{f} (this command takes: {})",
            known.join(", ")
        ))),
        None => Ok(()),
    }
}

/// The positional word at index `i`, or an error naming what is missing.
fn need<'a>(a: &'a Args, i: usize, what: &str) -> Result<&'a String> {
    a.pos.get(i).ok_or_else(|| {
        KitError::User(format!(
            "{what} is missing: see `kanban-kit kb help stream`"
        ))
    })
}

/// Normalize a stream target kind (`canvas` or `doc`, with `page` accepted as `doc`).
fn kind_of(raw: &str) -> Result<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "canvas" => Ok("canvas"),
        "doc" | "page" => Ok("doc"),
        other => Err(KitError::User(format!(
            "stream target kind must be `canvas` or `doc`, not {other:?}"
        ))),
    }
}

/// Resolve the target id: a canvas id as given, or a doc page id/title via `docs::page_id`.
fn target_id(cx: &Cx, a: &Args, kind: &str) -> Result<String> {
    if kind == "doc" {
        super::docs::page_id(cx, a, a.pos.get(3))
    } else {
        Ok(need(a, 3, "the canvas id (cv_...)")?.clone())
    }
}

/// Percent-encode a single URL path segment.
fn encode_seg(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Base REST path for a target's comment stream.
fn base_path(kind: &str, id: &str) -> String {
    format!("/comment-streams/{kind}/{}", encode_seg(id))
}

/// Print raw or compact JSON when `--json` or `--full` was requested.
fn json_out(v: &Value, a: &Args) -> Option<Outcome> {
    if a.has("full") {
        Some(Outcome::text(serde_json::to_string(v).unwrap_or_default()))
    } else if a.has("json") {
        Some(Outcome::text(
            serde_json::to_string(&compact(v)).unwrap_or_default(),
        ))
    } else {
        None
    }
}

/// Print what a dry-run REST call would send.
fn dry_run(method: &str, path: &str, body: Option<&Value>) -> Outcome {
    match body {
        Some(b) => Outcome::text(format!("would {method} {path} {b}")),
        None => Outcome::text(format!("would {method} {path}")),
    }
}

/// Dispatch `kb stream VERB ...`.
pub fn run(cx: &Cx, a: &Args) -> Result<Outcome> {
    let verb = a.pos.get(1).map(String::as_str).unwrap_or("");
    match verb {
        "status" => status(cx, a),
        "subscribe" => subscribe(cx, a),
        "wait" => wait(cx, a),
        "listen" => listen(cx, a),
        "mode" => mode(cx, a),
        "flush" => flush(cx, a),
        "state" => state(cx, a),
        "unsubscribe" => unsubscribe(cx, a),
        "" => Err(KitError::User(
            "stream needs a verb: status, listen, subscribe, wait, mode, flush, state, unsubscribe"
                .into(),
        )),
        other => Err(KitError::User(format!(
            "stream has no verb {other:?}: status, listen, subscribe, wait, mode, flush, state, unsubscribe"
        ))),
    }
}

/// `kb stream status (canvas|doc) ID [--project P]`: inspect mode, pending count and subscribers.
fn status(cx: &Cx, a: &Args) -> Result<Outcome> {
    check(a, &["project", "json", "full", "dry-run"])?;
    let kind = kind_of(need(a, 2, "the target kind (canvas or doc)")?)?;
    let id = target_id(cx, a, kind)?;
    let path = base_path(kind, &id);
    if a.has("dry-run") {
        return Ok(dry_run("GET", &path, None));
    }
    let v = cx.t.rest("GET", &path, None, None)?;
    if let Some(o) = json_out(&v, a) {
        return Ok(o);
    }
    let mode = v.get("mode").and_then(Value::as_str).unwrap_or("batch");
    let pending = v.get("pending_count").and_then(Value::as_u64).unwrap_or(0);
    let subs = v
        .get("subscribers")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut lines = vec![format!(
        "{kind} {id}: mode={mode}, pending={pending}, subscribers={}",
        subs.len()
    )];
    for s in &subs {
        let sid = s.get("id").and_then(Value::as_str).unwrap_or("?");
        let name = s.get("agent_name").and_then(Value::as_str).unwrap_or("?");
        let st = s.get("status").and_then(Value::as_str).unwrap_or("?");
        let q = s.get("queued_count").and_then(Value::as_u64).unwrap_or(0);
        let active = s
            .get("active_thread_ids")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .unwrap_or_default();
        let active_part = if active.is_empty() {
            String::new()
        } else {
            format!(" active={active}")
        };
        lines.push(format!("  {sid} {name} [{st}] queued={q}{active_part}"));
    }
    Ok(Outcome::lines(lines))
}

/// `kb stream subscribe (canvas|doc) ID [--as NAME] [--session ID]`: subscribe and print sub id.
fn subscribe(cx: &Cx, a: &Args) -> Result<Outcome> {
    check(a, &["as", "session", "project", "json", "full", "dry-run"])?;
    let kind = kind_of(need(a, 2, "the target kind (canvas or doc)")?)?;
    let id = target_id(cx, a, kind)?;
    let who = Who::from(a)?;
    let mut body = Map::new();
    body.insert("agent_name".into(), json!(who.author));
    if let Some(sess) = a.get("session") {
        body.insert("session_id".into(), json!(sess));
    }
    let body = Value::Object(body);
    let path = format!("{}/subscribe", base_path(kind, &id));
    if a.has("dry-run") {
        return Ok(dry_run("POST", &path, Some(&body)));
    }
    let v = cx.t.rest("POST", &path, Some(&body), None)?;
    if let Some(o) = json_out(&v, a) {
        return Ok(o);
    }
    let sub_id = v
        .pointer("/subscriber/id")
        .and_then(Value::as_str)
        .unwrap_or("?")
        .to_string();
    let agent = v
        .pointer("/subscriber/agent_name")
        .and_then(Value::as_str)
        .unwrap_or(&who.author);
    let mode = v
        .pointer("/stream/mode")
        .and_then(Value::as_str)
        .unwrap_or("batch");
    Ok(Outcome {
        lines: vec![format!("ok stream subscribed {sub_id} {agent} ({mode})")],
        value: Some(sub_id),
        failed: None,
    })
}

/// `kb stream wait (canvas|doc) ID SUB_ID [--timeout S]`: long-poll for comment events (0 = forever).
fn wait(cx: &Cx, a: &Args) -> Result<Outcome> {
    check(a, &["timeout", "project", "json", "full", "dry-run"])?;
    let kind = kind_of(need(a, 2, "the target kind (canvas or doc)")?)?;
    let id = target_id(cx, a, kind)?;
    let sub_id = need(a, 4, "the subscriber id (cs_...)")?;
    let secs = a.number("timeout")?.unwrap_or(0);
    if secs > 3600 {
        return Err(KitError::User(
            "--timeout is from 0 (wait indefinitely) to 3600 seconds".into(),
        ));
    }
    let path = format!(
        "{}/subscribers/{}/wait?timeout={secs}",
        base_path(kind, &id),
        encode_seg(sub_id)
    );
    if a.has("dry-run") {
        return Ok(dry_run("GET", &path, None));
    }
    let socket_timeout = if secs == 0 {
        Duration::ZERO
    } else {
        Duration::from_secs(secs + 15)
    };
    let v = cx.t.rest("GET", &path, None, Some(socket_timeout))?;
    if let Some(o) = json_out(&v, a) {
        return Ok(o);
    }
    Ok(heard(&v))
}

/// What a wait or a listen returned, one line per comment.
fn heard(v: &Value) -> Outcome {
    if v.get("disconnected").and_then(Value::as_bool) == Some(true) {
        let reason = v
            .get("disconnect_reason")
            .and_then(Value::as_str)
            .unwrap_or("disconnected");
        let dnr = if v.get("do_not_reconnect").and_then(Value::as_bool) == Some(true) {
            ", do_not_reconnect"
        } else {
            ""
        };
        let msg = v
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("subscriber disconnected");
        return Outcome::text(format!("disconnected ({reason}{dnr}): {msg}"));
    }
    if v.get("timed_out").and_then(Value::as_bool) == Some(true) {
        let mode = v.get("mode").and_then(Value::as_str).unwrap_or("batch");
        return Outcome::text(format!("timed out (mode={mode})"));
    }
    let events = v
        .get("events")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if events.is_empty() {
        return Outcome::text("no new comments".into());
    }
    let lines = events
        .iter()
        .map(|ev| {
            let tid = ev.get("thread_id").and_then(Value::as_str).unwrap_or("?");
            let author = ev.get("author").and_then(Value::as_str).unwrap_or("?");
            let body = ev.get("body").and_then(Value::as_str).unwrap_or("");
            let tag = if ev.get("is_reply").and_then(Value::as_bool) == Some(true) {
                "reply"
            } else {
                "new"
            };
            let mut ctx = String::new();
            if let Some(b) = ev.get("board_id").and_then(Value::as_str) {
                ctx.push_str(&format!(" board={b}"));
            }
            if let Some(rev) = ev
                .get("design_system_rev")
                .and_then(Value::as_i64)
                .filter(|r| *r > 0)
            {
                ctx.push_str(&format!(" ds_rev={rev}"));
            }
            if let Some(anchor) = ev.get("anchor").and_then(format_anchor) {
                ctx.push_str(&format!(" anchor={anchor}"));
            }
            if let Some(q) = ev.get("quote").and_then(Value::as_str) {
                ctx.push_str(&format!(" quote={:?}", cut(q, 60)));
            }
            format!("{tid} [{tag}] {author}{ctx}: {body}")
        })
        .collect();
    Outcome::lines(lines)
}

/// How to run this very kanban-kit: its full path, so that the background run does not depend on
/// `PATH` or find an older copy there that has no `listen`.
fn this_kit() -> String {
    std::env::current_exe()
        .map(|p| crate::install::shell_word(&p))
        .unwrap_or_else(|_| "kanban-kit".to_string())
}

/// The command that listens to a target again, under the same session.
fn listen_command(kind: &str, id: &str, session: &str, name: Option<&str>) -> String {
    let name = match name {
        Some(n) if n.contains(char::is_whitespace) => format!(" --as \"{n}\""),
        Some(n) => format!(" --as {n}"),
        None => String::new(),
    };
    format!(
        "{} kb stream listen {kind} {id} --session {session}{name}",
        this_kit()
    )
}

/// The line that tells an AI how to hear the comments on what it has just changed, from the `watch`
/// field of the board's answer. None when the board asks for nothing (or is older).
pub(super) fn watch_line(v: &Value, a: &Args) -> Option<String> {
    let watch = v.get("watch")?;
    let field = |k: &str| watch.get(k).and_then(Value::as_str);
    let command = listen_command(field("kind")?, field("id")?, field("session")?, a.get("as"));
    // the board marks a session that follows the user's ×, so that a reply does not undo it
    let after_stop = watch.get("after_stop").and_then(Value::as_bool) == Some(true);
    let start = if after_stop {
        "the user stopped an earlier listener here. Only if this change is for a request they made \
         after that (not while you finish earlier comments), run"
    } else {
        "run"
    };
    let now = if after_stop { "" } else { " now" };
    Some(format!(
        "listen: {start} `{command}` in the background{now}; it returns when the user sends comments"
    ))
}

/// A session name for a `listen` that was not given one.
fn new_session() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    format!("kb-{:x}-{nanos:x}", std::process::id())
}

/// A board without the `listen` route answers it with its web page (or a bare 404 when it has
/// none); say what to do about it.
fn too_old(e: KitError) -> KitError {
    let old = match &e {
        KitError::Io(m) => m.contains("not JSON") && m.to_ascii_lowercase().contains("<!doctype"),
        KitError::Conflict(m) => m.starts_with("the board answered HTTP 404: UI not built"),
        _ => false,
    };
    if !old {
        return e;
    }
    KitError::User(
        "this Kanban app is too old for `kb stream listen`: update the app (or use \
         `kb stream subscribe`, then `kb stream wait`)"
            .into(),
    )
}

/// `kb stream listen (canvas|doc) ID [--as NAME] [--session ID] [--timeout S]`: subscribe and wait in
/// one call.
fn listen(cx: &Cx, a: &Args) -> Result<Outcome> {
    check(
        a,
        &[
            "as", "session", "timeout", "project", "json", "full", "dry-run",
        ],
    )?;
    let kind = kind_of(need(a, 2, "the target kind (canvas or doc)")?)?;
    let id = target_id(cx, a, kind)?;
    let who = Who::from(a)?;
    let session = a.get("session").map_or_else(new_session, str::to_string);
    let secs = a.number("timeout")?.unwrap_or(0);
    if secs > 3600 {
        return Err(KitError::User(
            "--timeout is from 0 (wait indefinitely) to 3600 seconds".into(),
        ));
    }
    let path = format!(
        "{}/listen?agent={}&session={}&timeout={secs}",
        base_path(kind, &id),
        encode_seg(&who.author),
        encode_seg(&session)
    );
    if a.has("dry-run") {
        return Ok(dry_run("GET", &path, None));
    }
    let socket_timeout = if secs == 0 {
        Duration::ZERO
    } else {
        Duration::from_secs(secs + 15)
    };
    let v =
        cx.t.rest("GET", &path, None, Some(socket_timeout))
            .map_err(too_old)?;
    if let Some(o) = json_out(&v, a) {
        return Ok(o);
    }
    let mut out = heard(&v);
    let stop = v.get("do_not_reconnect").and_then(Value::as_bool) == Some(true)
        || v.get("disconnect_reason").and_then(Value::as_str) == Some("replaced");
    if !stop {
        let answered = v
            .get("events")
            .and_then(Value::as_array)
            .is_some_and(|e| !e.is_empty());
        let reply = match (answered, kind) {
            (false, _) => "",
            (true, "doc") => "answer each thread (`kanban-kit kb doc reply THREAD TEXT`), then ",
            (true, _) => {
                "answer each thread (`kanban-kit kb canvas comment ID TEXT --thread THREAD`), then "
            }
        };
        out.lines.push(format!(
            "next: {reply}run in the background: {}",
            listen_command(kind, &id, &session, a.get("as"))
        ));
    }
    Ok(out)
}

/// Format a Canvas comment anchor JSON object concisely (`point`, `element`, `box`, `freehand`).
fn format_anchor(anchor: &Value) -> Option<String> {
    let o = anchor.as_object()?;
    let kind = o.get("kind").and_then(Value::as_str).unwrap_or("");
    let num = |v: Option<&Value>| -> Option<String> {
        let f = v?.as_f64()?;
        Some(if (f.fract()).abs() < 1e-6 {
            format!("{}", f as i64)
        } else {
            format!("{f:.1}")
        })
    };
    match kind {
        "element" => {
            if let Some(sel) = o.get("sel").and_then(Value::as_str) {
                Some(format!("element(sel={:?})", cut(sel, 40)))
            } else if let Some(txt) = o.get("text").and_then(Value::as_str) {
                Some(format!("element(text={:?})", cut(txt, 40)))
            } else {
                Some("element".into())
            }
        }
        "box" => {
            if let Some(r) = o.get("rect").and_then(Value::as_object) {
                let coords: Vec<String> = ["x", "y", "w", "h"]
                    .iter()
                    .filter_map(|k| num(r.get(*k)))
                    .collect();
                if coords.len() == 4 {
                    return Some(format!("box({})", coords.join(",")));
                }
            }
            Some("box".into())
        }
        "freehand" => {
            let n = o
                .get("points")
                .and_then(Value::as_array)
                .map(Vec::len)
                .unwrap_or(0);
            Some(format!("freehand({n}pts)"))
        }
        "point" => {
            if let (Some(x), Some(y)) = (num(o.get("x")), num(o.get("y"))) {
                Some(format!("point({x},{y})"))
            } else {
                Some("point".into())
            }
        }
        other if !other.is_empty() => Some(other.to_string()),
        _ => o
            .get("sel")
            .and_then(Value::as_str)
            .map(|sel| format!("sel={:?}", cut(sel, 40)))
            .or_else(|| {
                o.get("text")
                    .and_then(Value::as_str)
                    .map(|txt| format!("text={:?}", cut(txt, 40)))
            }),
    }
}

/// `kb stream mode (canvas|doc) ID (batch|realtime)`: switch delivery mode.
fn mode(cx: &Cx, a: &Args) -> Result<Outcome> {
    check(a, &["project", "json", "full", "dry-run"])?;
    let kind = kind_of(need(a, 2, "the target kind (canvas or doc)")?)?;
    let id = target_id(cx, a, kind)?;
    let raw = need(a, 4, "the delivery mode (batch or realtime)")?;
    let m = raw.trim().to_ascii_lowercase();
    if !matches!(m.as_str(), "batch" | "realtime") {
        return Err(KitError::User(format!(
            "mode must be `batch` or `realtime`, not {raw:?}"
        )));
    }
    let path = base_path(kind, &id);
    let body = json!({"mode": m});
    if a.has("dry-run") {
        return Ok(dry_run("PATCH", &path, Some(&body)));
    }
    let v = cx.t.rest("PATCH", &path, Some(&body), None)?;
    if let Some(o) = json_out(&v, a) {
        return Ok(o);
    }
    let mode = v.get("mode").and_then(Value::as_str).unwrap_or(&m);
    let pending = v.get("pending_count").and_then(Value::as_u64).unwrap_or(0);
    Ok(Outcome::text(format!(
        "ok stream mode {mode} (pending {pending})"
    )))
}

/// `kb stream flush (canvas|doc) ID [--sub SUB_ID]`: deliver queued batch comments to subscribers.
fn flush(cx: &Cx, a: &Args) -> Result<Outcome> {
    check(a, &["sub", "project", "json", "full", "dry-run"])?;
    let kind = kind_of(need(a, 2, "the target kind (canvas or doc)")?)?;
    let id = target_id(cx, a, kind)?;
    let mut body = Map::new();
    if let Some(sub) = a.get("sub") {
        body.insert("subscriber_id".into(), json!(sub));
    }
    let body = Value::Object(body);
    let path = format!("{}/flush", base_path(kind, &id));
    if a.has("dry-run") {
        return Ok(dry_run("POST", &path, Some(&body)));
    }
    let v = cx.t.rest("POST", &path, Some(&body), None)?;
    if let Some(o) = json_out(&v, a) {
        return Ok(o);
    }
    let delivered = v.get("delivered").and_then(Value::as_u64).unwrap_or(0);
    let subs = v.get("subscribers").and_then(Value::as_u64).unwrap_or(0);
    Ok(Outcome::text(format!(
        "ok stream flushed {delivered} comments to {subs} subscribers"
    )))
}

/// `kb stream state (canvas|doc) ID SUB_ID (listening|working)`: update a subscriber's status.
fn state(cx: &Cx, a: &Args) -> Result<Outcome> {
    check(a, &["project", "json", "full", "dry-run"])?;
    let kind = kind_of(need(a, 2, "the target kind (canvas or doc)")?)?;
    let id = target_id(cx, a, kind)?;
    let sub_id = need(a, 4, "the subscriber id (cs_...)")?;
    let raw = need(a, 5, "the status (listening or working)")?;
    let st = raw.trim().to_ascii_lowercase();
    if !matches!(st.as_str(), "listening" | "working") {
        return Err(KitError::User(format!(
            "status must be `listening` or `working`, not {raw:?}"
        )));
    }
    let path = format!(
        "{}/subscribers/{}",
        base_path(kind, &id),
        encode_seg(sub_id)
    );
    let body = json!({"status": st});
    if a.has("dry-run") {
        return Ok(dry_run("PATCH", &path, Some(&body)));
    }
    let v = cx.t.rest("PATCH", &path, Some(&body), None)?;
    if let Some(o) = json_out(&v, a) {
        return Ok(o);
    }
    let got = v.get("status").and_then(Value::as_str).unwrap_or(&st);
    Ok(Outcome::text(format!("ok stream {sub_id} {got}")))
}

/// `kb stream unsubscribe (canvas|doc) ID SUB_ID`: remove a subscriber from the stream.
fn unsubscribe(cx: &Cx, a: &Args) -> Result<Outcome> {
    check(a, &["project", "json", "full", "dry-run"])?;
    let kind = kind_of(need(a, 2, "the target kind (canvas or doc)")?)?;
    let id = target_id(cx, a, kind)?;
    let sub_id = need(a, 4, "the subscriber id (cs_...)")?;
    let path = format!(
        "{}/subscribers/{}",
        base_path(kind, &id),
        encode_seg(sub_id)
    );
    if a.has("dry-run") {
        return Ok(dry_run("DELETE", &path, None));
    }
    let v = cx.t.rest("DELETE", &path, None, None)?;
    if let Some(o) = json_out(&v, a) {
        return Ok(o);
    }
    let removed = v.get("removed").and_then(Value::as_bool).unwrap_or(false);
    Ok(Outcome::text(if removed {
        format!("ok stream unsubscribed {sub_id}")
    } else {
        format!("stream subscriber {sub_id} not found")
    }))
}
