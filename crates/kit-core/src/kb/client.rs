//! A small HTTP/1.1 client for the board's MCP endpoint on 127.0.0.1 (no TLS, no dependency).
//!
//! Every call is one `POST /mcp/` with a JSON-RPC body. The board answers either JSON or a
//! server-sent event (`event: message` / `data: {...}`). The server is stateless: `tools/call`
//! needs no `initialize` first.

use crate::error::{KitError, Result};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

/// What a tool answered: its text, and whether the board called it an error.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolOutput {
    /// Whether the board marked this answer as an error.
    pub is_error: bool,
    /// The answer text of the tool.
    pub text: String,
}

/// Anything that can call the board: the real one over HTTP, or a fake in a test.
pub trait Transport: Sync {
    /// Call one tool.
    fn call(&self, tool: &str, args: &Value) -> Result<ToolOutput>;
    /// Any JSON-RPC method (`tools/list`, `initialize`); returns the `result`.
    fn rpc(&self, method: &str, params: Value) -> Result<Value>;
    /// One REST request; `timeout = Some(Duration::ZERO)` waits indefinitely.
    fn rest(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
        timeout: Option<Duration>,
    ) -> Result<Value>;
    /// Where it talks to, for messages.
    fn describe(&self) -> String;
}

/// The board on this computer.
#[derive(Debug, Clone)]
pub struct Board {
    /// The port the board listens on, on 127.0.0.1.
    pub port: u16,
    /// How long to wait for an answer before giving up.
    pub timeout: Duration,
}

/// The folder of the board's `config.json`.
fn config_dir() -> Option<PathBuf> {
    match std::env::var_os("KANBAN_CONFIG_DIR") {
        Some(d) if !d.is_empty() => Some(PathBuf::from(d)),
        _ => crate::paths::home_dir().map(|h| h.join(".kanban-board")),
    }
}

/// The port the board listens on: `KANBAN_PORT`, else `port` in its `config.json`.
pub fn discover_port() -> Result<u16> {
    if let Ok(v) = std::env::var("KANBAN_PORT") {
        let v = v.trim();
        if !v.is_empty() {
            return v
                .parse::<u16>()
                .ok()
                .filter(|p| *p > 0)
                .ok_or_else(|| KitError::User(format!("KANBAN_PORT={v:?} is not a port number")));
        }
    }
    let dir = config_dir().ok_or_else(|| KitError::User("HOME is not set".into()))?;
    let file = dir.join("config.json");
    let text = std::fs::read_to_string(&file).map_err(|_| {
        KitError::Io(format!(
            "cannot read {}: start the Kanban board once, or set KANBAN_PORT",
            file.display()
        ))
    })?;
    let v: Value = serde_json::from_str(&text)
        .map_err(|e| KitError::User(format!("{}: invalid JSON: {e}", file.display())))?;
    v.get("port")
        .and_then(Value::as_u64)
        .and_then(|p| u16::try_from(p).ok())
        .filter(|p| *p > 0)
        .ok_or_else(|| {
            KitError::Io(format!(
                "{} has no port: start the Kanban board once, or set KANBAN_PORT",
                file.display()
            ))
        })
}

impl Board {
    /// The board on this computer, with its port found from the environment or the config.
    pub fn discover() -> Result<Board> {
        Ok(Board {
            port: discover_port()?,
            timeout: Duration::from_secs(120),
        })
    }

    /// The same board with another wait for an answer (`--timeout SECONDS`).
    pub fn with_timeout(mut self, secs: u64) -> Board {
        self.timeout = Duration::from_secs(secs);
        self
    }

    /// The error for a board that cannot be reached, with the reason and what to do next.
    fn unreachable(&self, why: &str) -> KitError {
        KitError::Io(format!(
            "the Kanban board is not reachable at 127.0.0.1:{} ({why}): start the board app or server, \
             or set KANBAN_PORT; `kanban-kit kb doctor` shows what was tried",
            self.port
        ))
    }

    /// One POST to `/mcp/`; returns the JSON-RPC message of the answer.
    pub fn post(&self, body: &Value) -> Result<Value> {
        let payload = serde_json::to_vec(body).map_err(|e| KitError::Io(e.to_string()))?;
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, self.port));
        let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(3))
            .map_err(|e| self.unreachable(&e.to_string()))?;
        s.set_read_timeout(Some(self.timeout)).ok();
        s.set_write_timeout(Some(Duration::from_secs(30))).ok();
        let head = format!(
            "POST /mcp/ HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\n\
             Accept: application/json, text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            self.port,
            payload.len()
        );
        s.write_all(head.as_bytes())
            .and_then(|_| s.write_all(&payload))
            .map_err(|e| self.unreachable(&e.to_string()))?;
        let is_call = body.get("method").and_then(Value::as_str) == Some("tools/call");
        let may = if is_call {
            "; if this was a write it may still have happened: look with `kb show KEY` before repeating it"
        } else {
            ""
        };
        // At most 64 MiB of answer: a larger one is a fault, not data to hold in memory.
        /// The most bytes of one answer that are read; a larger answer is refused.
        const CAP: u64 = 64 * 1024 * 1024;
        let mut raw = Vec::new();
        (&mut s).take(CAP + 1).read_to_end(&mut raw).map_err(|e| {
            KitError::Io(format!(
                "the board at 127.0.0.1:{} did not answer in time (--timeout SECONDS sets the wait, now {}) or closed the connection ({e}){may}",
                self.port,
                self.timeout.as_secs()
            ))
        })?;
        if raw.len() as u64 > CAP {
            return Err(KitError::Io(format!(
                "the board's answer is larger than 64 MB: not read{may}"
            )));
        }
        let io_hint = |e: KitError| match e {
            KitError::Io(m) if !may.is_empty() && !m.contains("may still have happened") => {
                KitError::Io(format!("{m}{may}"))
            }
            other => other,
        };
        let resp = parse_response(&raw).map_err(io_hint)?;
        let msg = message_of(&resp).map_err(io_hint);
        if !(200..300).contains(&resp.status) {
            // A JSON-RPC error body is the board's own answer; anything else is reported with
            // its status so that 401, 403, 422, 429 and 5xx can be told apart.
            match &msg {
                Ok(m) if m.get("error").is_some() || m.get("result").is_some() => {}
                _ => {
                    let m = format!(
                        "the board answered HTTP {}: {}{may}",
                        resp.status,
                        cut_text(resp.body.trim(), 160)
                    );
                    // 4xx: the board understood and refused (401, 403, 422, 429...); anything
                    // else is a fault of the board or of the road to it.
                    return Err(if (400..500).contains(&resp.status) {
                        KitError::Conflict(m)
                    } else {
                        KitError::Io(m)
                    });
                }
            }
        }
        msg
    }

    /// One REST request to `path`; `timeout = Some(Duration::ZERO)` waits indefinitely.
    pub fn rest_request(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
        timeout: Option<Duration>,
    ) -> Result<Value> {
        let payload = match body {
            Some(v) => serde_json::to_vec(v).map_err(|e| KitError::Io(e.to_string()))?,
            None => Vec::new(),
        };
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, self.port));
        let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(3))
            .map_err(|e| self.unreachable(&e.to_string()))?;
        let read_timeout = match timeout {
            Some(d) if d.is_zero() => None,
            Some(d) => Some(d),
            None => Some(self.timeout),
        };
        s.set_read_timeout(read_timeout).ok();
        s.set_write_timeout(Some(Duration::from_secs(30))).ok();
        let mut head = format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAccept: application/json\r\n",
            self.port
        );
        if body.is_some() {
            head.push_str(&format!(
                "Content-Type: application/json\r\nContent-Length: {}\r\n",
                payload.len()
            ));
        }
        head.push_str("Connection: close\r\n\r\n");
        s.write_all(head.as_bytes())
            .and_then(|_| {
                if payload.is_empty() {
                    Ok(())
                } else {
                    s.write_all(&payload)
                }
            })
            .map_err(|e| self.unreachable(&e.to_string()))?;
        /// The most bytes of one answer that are read; a larger answer is refused.
        const CAP: u64 = 64 * 1024 * 1024;
        let mut raw = Vec::new();
        (&mut s).take(CAP + 1).read_to_end(&mut raw).map_err(|e| {
            let wait_desc = match read_timeout {
                Some(d) => format!("{}s", d.as_secs()),
                None => "none".into(),
            };
            KitError::Io(format!(
                "the board at 127.0.0.1:{} did not answer in time (timeout {wait_desc}) or closed the connection ({e})",
                self.port
            ))
        })?;
        if raw.len() as u64 > CAP {
            return Err(KitError::Io(
                "the board's answer is larger than 64 MB: not read".into(),
            ));
        }
        let resp = parse_response(&raw)?;
        parse_rest_json(&resp)
    }
}

/// Extract a human-readable error message from a non-2xx REST response body.
fn rest_detail(body: &str) -> String {
    if let Ok(v) = serde_json::from_str::<Value>(body) {
        if let Some(d) = v.get("detail") {
            if let Some(s) = d.as_str() {
                return s.to_string();
            }
            if let Some(m) = d.get("message").and_then(Value::as_str) {
                return m.to_string();
            }
        }
        if let Some(m) = v.get("message").and_then(Value::as_str) {
            return m.to_string();
        }
    }
    cut_text(body.trim(), 160)
}

/// Turn a parsed HTTP REST response into JSON, or an error with the right exit code.
pub fn parse_rest_json(resp: &HttpResponse) -> Result<Value> {
    if !(200..300).contains(&resp.status) {
        let detail = rest_detail(&resp.body);
        let msg = if detail.is_empty() {
            format!("the board answered HTTP {}", resp.status)
        } else {
            format!("the board answered HTTP {}: {detail}", resp.status)
        };
        return Err(match resp.status {
            422 => KitError::User(msg),
            400..500 => KitError::Conflict(msg),
            _ => KitError::Io(msg),
        });
    }
    let text = resp.body.trim();
    if text.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(text).map_err(|_| {
        KitError::Io(format!(
            "the board answered {} with something that is not JSON: {}",
            resp.status,
            cut_text(text, 160)
        ))
    })
}

/// A parsed HTTP answer.
#[derive(Debug)]
pub struct HttpResponse {
    /// The HTTP status code, such as 200 or 404.
    pub status: u16,
    /// The Content-Type header in lower case, or empty when there is none.
    pub content_type: String,
    /// The body as text, with chunked transfer encoding already decoded.
    pub body: String,
}

/// Parse a whole HTTP/1.1 answer read until the connection closed.
pub fn parse_response(raw: &[u8]) -> Result<HttpResponse> {
    let cut = find(raw, b"\r\n\r\n")
        .ok_or_else(|| KitError::Io("the board's answer is not HTTP, or the connection closed before it came; if this was a write it may still have happened: look with `kb show KEY` before repeating it".into()))?;
    let head = String::from_utf8_lossy(&raw[..cut]).into_owned();
    let rest = &raw[cut + 4..];
    let mut lines = head.split("\r\n");
    let status_line = lines.next().unwrap_or("");
    let status = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse::<u16>().ok())
        .ok_or_else(|| {
            KitError::Io(format!("the board's answer has no status: {status_line:?}"))
        })?;
    let (mut ctype, mut chunked) = (String::new(), false);
    for l in lines {
        if let Some((k, v)) = l.split_once(':') {
            let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
            if k == "content-type" {
                ctype = v.to_ascii_lowercase();
            } else if k == "transfer-encoding" && v.to_ascii_lowercase().contains("chunked") {
                chunked = true;
            }
        }
    }
    let body_bytes = if chunked {
        dechunk(rest)?
    } else {
        rest.to_vec()
    };
    Ok(HttpResponse {
        status,
        content_type: ctype,
        body: String::from_utf8_lossy(&body_bytes).into_owned(),
    })
}

/// The position of the first occurrence of a byte pattern, if there is one.
fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Decode `Transfer-Encoding: chunked`.
pub fn dechunk(mut b: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let eol = find(b, b"\r\n")
            .ok_or_else(|| KitError::Io("the board's answer ends inside a chunk".into()))?;
        let size_text = String::from_utf8_lossy(&b[..eol]).into_owned();
        let size_hex = size_text.split(';').next().unwrap_or("").trim().to_string();
        let size = usize::from_str_radix(&size_hex, 16)
            .map_err(|_| KitError::Io(format!("bad chunk size {size_hex:?}")))?;
        b = &b[eol + 2..];
        if size == 0 {
            return Ok(out);
        }
        if b.len() < size {
            return Err(KitError::Io("the board's answer was cut off".into()));
        }
        out.extend_from_slice(&b[..size]);
        b = &b[size..];
        if b.starts_with(b"\r\n") {
            b = &b[2..];
        }
    }
}

/// The JSON-RPC message inside an answer (plain JSON or a server-sent event).
pub fn message_of(r: &HttpResponse) -> Result<Value> {
    let text = r.body.trim();
    let json_text = if r.content_type.contains("text/event-stream")
        || text.starts_with("event:")
        || text.starts_with("data:")
    {
        // Several `data:` lines of one event are joined; the last event wins.
        let mut last = String::new();
        let mut cur = String::new();
        for line in text.lines() {
            let line = line.trim_end_matches('\r');
            if let Some(d) = line.strip_prefix("data:") {
                cur.push_str(d.strip_prefix(' ').unwrap_or(d));
            } else if line.is_empty() && !cur.is_empty() {
                last = std::mem::take(&mut cur);
            }
        }
        if !cur.is_empty() {
            last = cur;
        }
        if last.is_empty() {
            return Err(KitError::Io(
                "the board answered with an empty event".into(),
            ));
        }
        last
    } else {
        text.to_string()
    };
    let v: Value = serde_json::from_str(&json_text).map_err(|_| {
        KitError::Io(format!(
            "the board answered {} with something that is not JSON: {}",
            r.status,
            cut_text(&json_text, 160)
        ))
    })?;
    Ok(v)
}

/// The first `n` characters of a text, followed by `...` when it was cut.
fn cut_text(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let t: String = s.chars().take(n).collect();
        format!("{t}...")
    }
}

/// Turn a JSON-RPC error into the right exit code: a call that was wrong is the user's (2), a
/// refusal by the board is a conflict (3).
pub fn classify(message: &str) -> KitError {
    let m = message.to_ascii_lowercase();
    // A stale page version is a conflict, whatever else its text says.
    if m.contains("base_version") && m.contains("the page is at") {
        return KitError::Conflict(message.to_string());
    }
    let wrong_call = m.contains("validation error")
        || m.contains("does not use")
        || m.contains("extra_forbidden")
        || m.contains("missing:")
        || m.contains("requires ")
        || m.contains("input should be")
        || m.contains("field required")
        || m.contains("unknown tool")
        || m.contains("invalid params")
        || m.contains("not a valid")
        || m.contains("takes ");
    if wrong_call {
        KitError::User(message.to_string())
    } else {
        KitError::Conflict(message.to_string())
    }
}

/// Take the `result` of a JSON-RPC message, or fail with the board's own words.
pub fn result_of(msg: &Value) -> Result<Value> {
    if let Some(e) = msg.get("error") {
        let text = e
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("the board refused the call");
        return Err(classify(text));
    }
    msg.get("result")
        .cloned()
        .ok_or_else(|| KitError::Io("the board's answer has neither result nor error".into()))
}

/// The text of a `tools/call` result.
pub fn tool_output(result: &Value) -> ToolOutput {
    let text = result
        .get("content")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|c| c.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("")
        })
        .unwrap_or_default();
    ToolOutput {
        is_error: result
            .get("isError")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        text,
    }
}

impl Transport for Board {
    fn call(&self, tool: &str, args: &Value) -> Result<ToolOutput> {
        let body = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":tool,"arguments":args}});
        let msg = self.post(&body)?;
        Ok(tool_output(&result_of(&msg)?))
    }
    fn rpc(&self, method: &str, params: Value) -> Result<Value> {
        let body = json!({"jsonrpc":"2.0","id":1,"method":method,"params":params});
        result_of(&self.post(&body)?)
    }
    fn rest(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
        timeout: Option<Duration>,
    ) -> Result<Value> {
        self.rest_request(method, path, body, timeout)
    }
    fn describe(&self) -> String {
        format!("127.0.0.1:{}", self.port)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sse_answer() {
        let raw = b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\n\r\nevent: message\r\ndata: {\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"content\":[{\"type\":\"text\",\"text\":\"hi\"}],\"isError\":false}}\r\n\r\n";
        let r = parse_response(raw).unwrap();
        assert_eq!(r.status, 200);
        let out = tool_output(&result_of(&message_of(&r).unwrap()).unwrap());
        assert_eq!(
            out,
            ToolOutput {
                is_error: false,
                text: "hi".into()
            }
        );
    }

    #[test]
    fn parses_chunked_json_answer() {
        let body = "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"content\":[{\"type\":\"text\",\"text\":\"ok\"}]}}";
        let mut raw = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\n\r\n".to_vec();
        let (a, b) = body.split_at(10);
        raw.extend_from_slice(
            format!("{:x}\r\n{a}\r\n{:x}\r\n{b}\r\n0\r\n\r\n", a.len(), b.len()).as_bytes(),
        );
        let r = parse_response(&raw).unwrap();
        assert_eq!(
            tool_output(&result_of(&message_of(&r).unwrap()).unwrap()).text,
            "ok"
        );
    }

    #[test]
    fn a_jsonrpc_error_is_classified() {
        let m = json!({"error":{"message":"Validation error: 1 validation error for x"}});
        assert_eq!(result_of(&m).unwrap_err().exit_code(), 2);
        let m = json!({"error":{"message":"Ticket KAK-1 is locked"}});
        assert_eq!(result_of(&m).unwrap_err().exit_code(), 3);
    }

    #[test]
    fn rejects_non_json_and_truncated_chunks() {
        let raw = b"HTTP/1.1 200 OK\r\n\r\n<html>hi</html>";
        let r = parse_response(raw).unwrap();
        assert!(message_of(&r).is_err());
        assert!(dechunk(b"5\r\nab").is_err());
        assert!(parse_response(b"garbage").is_err());
    }

    #[test]
    fn parses_rest_json_and_classifies_http_errors() {
        let ok = parse_response(b"HTTP/1.1 200 OK\r\n\r\n{\"mode\":\"batch\"}").unwrap();
        assert_eq!(parse_rest_json(&ok).unwrap(), json!({"mode": "batch"}));

        let bad_req = parse_response(
            b"HTTP/1.1 422 Unprocessable Entity\r\n\r\n{\"detail\":\"mode must be batch\"}",
        )
        .unwrap();
        let err = parse_rest_json(&bad_req).unwrap_err();
        assert_eq!(err.exit_code(), 2);
        assert!(err.to_string().contains("mode must be batch"));

        let missing =
            parse_response(b"HTTP/1.1 404 Not Found\r\n\r\n{\"detail\":\"Subscriber not found\"}")
                .unwrap();
        assert_eq!(parse_rest_json(&missing).unwrap_err().exit_code(), 3);

        let srv = parse_response(b"HTTP/1.1 500 Internal Server Error\r\n\r\nboom").unwrap();
        assert_eq!(parse_rest_json(&srv).unwrap_err().exit_code(), 1);
    }
}
