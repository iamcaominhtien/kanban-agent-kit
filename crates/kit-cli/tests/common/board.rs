//! An ISOLATED board server for tests: the same `kanban-server` binary the app uses, with a
//! temporary SQLite database, a temporary config folder, its own port and the API secret on
//! standard input (as the desktop app does). It never touches the real board.
//!
//! Tests that need it skip when the binary is missing (set `KANBAN_TEST_SERVER` to point at one).
#![allow(dead_code)]
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::time::{Duration, Instant};
use tempfile::TempDir;

pub const SECRET: &str = "test-secret-for-the-isolated-board";

pub struct IsoBoard {
    /// With PostgreSQL: (admin URI, database name) of this board's own database, dropped with it.
    pg: Option<(String, String)>,
    child: Child,
    _stdin: ChildStdin,
    pub port: u16,
    pub dir: TempDir,
}

fn server_binary() -> Option<PathBuf> {
    let p = std::env::var_os("KANBAN_TEST_SERVER")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .map(|h| PathBuf::from(h).join(".kanban-board/web-live/bin/kanban-server"))
        })?;
    p.is_file().then_some(p)
}

/// Starts are one at a time, and each takes the next free port after the last one handed out, so
/// tests running side by side never pick the same port.
static START: std::sync::Mutex<u16> = std::sync::Mutex::new(18000);

/// A free port in the range reserved for tests, after `*last`.
fn free_port(last: &mut u16) -> u16 {
    for p in (*last + 1)..19000u16 {
        if TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, p))).is_ok() {
            *last = p;
            return p;
        }
    }
    panic!("no free port in 18000..19000");
}

fn psql(uri: &str, sql: &str) {
    let o = Command::new("psql")
        .args([uri, "-v", "ON_ERROR_STOP=1", "-qc", sql])
        .output()
        .expect("psql on PATH (needed with KB_TEST_DATABASE_URL)");
    assert!(
        o.status.success(),
        "psql {sql}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
}

impl IsoBoard {
    /// Start one, or `None` (the test then skips) when there is no server binary.
    pub fn start() -> Option<IsoBoard> {
        let Some(bin) = server_binary() else {
            // CI has no board server: the tests skip. Where one is expected, say so loudly.
            assert!(
                std::env::var_os("KB_REQUIRE_SERVER").is_none(),
                "KB_REQUIRE_SERVER is set but there is no kanban-server (set KANBAN_TEST_SERVER)"
            );
            return None;
        };
        let mut guard = START.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let t = dir.path();
        std::fs::create_dir_all(t.join("cfg")).unwrap();
        std::fs::create_dir_all(t.join("uploads")).unwrap();
        std::fs::create_dir_all(t.join("home")).unwrap();
        let port = free_port(&mut guard);
        // The guard that keeps tests away from a real board: its own port, its own folders.
        assert!((18000..19000).contains(&port));
        // With KB_TEST_DATABASE_URL (a PostgreSQL URL naming the database kb_iso_test) each board
        // gets its own database `kb_iso_test_<port>`, created here and dropped with the board, so
        // tests side by side never share data. Needs `psql` on PATH.
        let (db, pg) = match std::env::var("KB_TEST_DATABASE_URL") {
            Ok(u) if u.contains("kb_iso_test") && !u.contains('?') => {
                let (base, _) = u.rsplit_once('/').expect("a URL with a database name");
                let name = format!("kb_iso_test_{}_{port}", std::process::id());
                let admin = format!("{base}/postgres");
                psql(
                    &admin,
                    &format!("drop database if exists {name} with (force)"),
                );
                psql(&admin, &format!("create database {name}"));
                (format!("{base}/{name}"), Some((admin, name)))
            }
            Ok(u) => panic!("KB_TEST_DATABASE_URL must name the database kb_iso_test, got {u}"),
            Err(_) => (format!("sqlite:///{}/test.db", t.display()), None),
        };
        let mut cmd = Command::new(bin);
        cmd.args(["--port", &port.to_string()])
            .env_clear()
            .env("PATH", std::env::var("PATH").unwrap_or_default())
            .env("HOME", t.join("home"))
            .env("KANBAN_CONFIG_DIR", t.join("cfg"))
            .env("KANBAN_DATABASE_URL", db)
            .env("KANBAN_UPLOADS_DIR", t.join("uploads"))
            .env("KANBAN_API_SECRET_STDIN", "1")
            .env("KANBAN_PORT", port.to_string());
        if let Some(w) = chrome_without_keychain(t) {
            cmd.env("KANBAN_CHROME_PATH", &w).env("KANBAN_CHROME", &w);
        }
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("start the isolated board server");
        let mut stdin = child.stdin.take().unwrap();
        writeln!(stdin, "{SECRET}").unwrap();
        stdin.flush().unwrap();
        let b = IsoBoard {
            pg,
            child,
            _stdin: stdin,
            port,
            dir,
        };
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_secs(60) {
            if b.get("/projects").is_some() {
                return Some(b);
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        panic!("the isolated board server did not answer on port {port}");
    }

    /// A GET, for checks (status line and body).
    pub fn get(&self, path: &str) -> Option<String> {
        let mut s = TcpStream::connect_timeout(
            &SocketAddr::from((Ipv4Addr::LOCALHOST, self.port)),
            Duration::from_secs(2),
        )
        .ok()?;
        s.set_read_timeout(Some(Duration::from_secs(10))).ok();
        write!(
            s,
            "GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n"
        )
        .ok()?;
        let mut raw = String::new();
        s.read_to_string(&mut raw).ok()?;
        raw.split("\r\n\r\n").nth(1).map(str::to_string)
    }

    /// `kanban-kit kb ARGS` against this board: (exit code, stdout, stderr).
    pub fn kb(&self, args: &[&str]) -> (i32, String, String) {
        self.kb_in(args, "")
    }

    pub fn kb_in(&self, args: &[&str], input: &str) -> (i32, String, String) {
        let mut c = Command::new(env!("CARGO_BIN_EXE_kanban-kit"));
        c.arg("kb")
            .args(args)
            .env_clear()
            .env("PATH", std::env::var("PATH").unwrap_or_default())
            .env("HOME", self.dir.path().join("home"))
            .env("KANBAN_PORT", self.port.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut ch = c.spawn().unwrap();
        ch.stdin.take().unwrap().write_all(input.as_bytes()).ok();
        let o = ch.wait_with_output().unwrap();
        (
            o.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&o.stdout).into_owned(),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        )
    }

    /// `kb` that must succeed; returns stdout.
    pub fn ok(&self, args: &[&str]) -> String {
        let (c, o, e) = self.kb(args);
        assert_eq!(c, 0, "kb {args:?}\nstdout: {o}\nstderr: {e}");
        o
    }
}

impl Drop for IsoBoard {
    fn drop(&mut self) {
        // The server starts a `--runner` child that outlives it: stop that one first.
        let _ = Command::new("pkill")
            .args(["-P", &self.child.id().to_string()])
            .status();
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some((admin, name)) = &self.pg {
            let _ = Command::new("psql")
                .args([
                    admin,
                    "-qc",
                    &format!("drop database if exists {name} with (force)"),
                ])
                .output();
        }
    }
}

/// The server draws exports (PDF, diagram PNG) with the user's real Chrome. Under the sandbox HOME
/// that Chrome cannot find a login keychain and macOS shows "A keychain cannot be found to store
/// Chrome" on the user's screen. A wrapper that adds `--use-mock-keychain` keeps Chrome off the
/// keychain; other systems have no such dialog and keep the server's own browser lookup.
fn chrome_without_keychain(t: &std::path::Path) -> Option<std::path::PathBuf> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let chrome =
        std::path::Path::new("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome");
    if !chrome.exists() {
        return None;
    }
    let w = t.join("chrome-no-keychain.sh");
    std::fs::write(
        &w,
        format!(
            "#!/bin/sh\nexec '{}' --use-mock-keychain \"$@\"\n",
            chrome.display()
        ),
    )
    .ok()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&w, std::fs::Permissions::from_mode(0o755)).ok()?;
    }
    Some(w)
}
