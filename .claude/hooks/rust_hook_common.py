"""Shared helpers for the Rust hooks (`rust_format.py`, `rust_lint.py`).

Both hooks are small Claude Code hooks: they read one JSON object from stdin and must never make
Claude's work fail because of their own error, so callers wrap everything and exit 0 on a surprise.
"""
import hashlib
import json
import os
import re
import signal
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True  # do not leave __pycache__ folders in the user's checkout

SWITCH_ENV = "KANBAN_KIT_RUST_HOOKS"  # set to "0" to turn both hooks off
DEFAULT_EDITION = "2021"  # used when no Cargo.toml names one
MAX_INPUT = 8 * 1024 * 1024  # bytes of stdin we are willing to read
MAX_ID_BYTES = 100  # longest session id (in bytes) kept as it is in a marker file name
KILL_GRACE = 5  # seconds to wait for a killed child's pipes to close


def enabled():
    """False when the user switched the hooks off with KANBAN_KIT_RUST_HOOKS=0."""
    return os.environ.get(SWITCH_ENV) != "0"


def read_input():
    """The hook's JSON input as a dict; {} for empty, garbage or oversized stdin."""
    try:
        raw = sys.stdin.read(MAX_INPUT + 1)
        data = json.loads(raw)
    except Exception:
        return {}
    return data if isinstance(data, dict) else {}


def project_dir():
    """Real path of the project: $CLAUDE_PROJECT_DIR, else the current directory."""
    return os.path.realpath(os.environ.get("CLAUDE_PROJECT_DIR") or os.getcwd())


def inside(path, root):
    """True when the real path `path` is `root` or lies under it."""
    try:
        return os.path.commonpath([path, root]) == root
    except ValueError:  # different drives, or an empty path
        return False


def marker_path(session_id):
    """The file that remembers which .rs files this session edited (one real path per line)."""
    raw = str(session_id or "unknown")
    safe = re.sub(r"[\x00-\x1f/\\]", "_", raw)  # keep the id readable, but never a path separator
    if len(safe.encode("utf-8")) > MAX_ID_BYTES:  # keep the file name under the 255-byte limit
        digest = hashlib.sha1(raw.encode("utf-8", "replace")).hexdigest()[:12]
        safe = safe.encode("utf-8")[:MAX_ID_BYTES].decode("utf-8", "ignore") + digest
    return os.path.join(tempfile.gettempdir(), f"kanban-kit-rust-dirty-{safe}")


def append_marker(marker, line):
    """Append one path to the marker; never follows a symlink someone planted in a shared tempdir."""
    flags = os.O_WRONLY | os.O_APPEND | os.O_CREAT | getattr(os, "O_NOFOLLOW", 0)
    fd = os.open(marker, flags, 0o600)
    with os.fdopen(fd, "a", encoding="utf-8") as f:
        f.write(line + "\n")


def _manifest_dirs(path):
    """Directories above `path` (nearest first) that hold a Cargo.toml."""
    here = os.path.dirname(os.path.realpath(path))
    while True:
        if os.path.isfile(os.path.join(here, "Cargo.toml")):
            yield here
        parent = os.path.dirname(here)
        if parent == here:
            return
        here = parent


def _read(path):
    """Text of a file, "" when it cannot be read."""
    try:
        with open(path, encoding="utf-8", errors="replace") as f:
            return f.read()
    except OSError:
        return ""


def cargo_root(path):
    """The directory to run cargo in for a file: the nearest workspace root above it, else the
    nearest crate; None when no Cargo.toml lies above the file. (Found from the file itself, because
    CLAUDE_PROJECT_DIR does not follow Claude into a worktree it enters mid-session.)"""
    nearest = None
    for d in _manifest_dirs(path):
        nearest = nearest or d
        if re.search(r"^\s*\[workspace\]", _read(os.path.join(d, "Cargo.toml")), re.M):
            return d
    return nearest


def edition_for(path):
    """Rust edition for a file: the nearest Cargo.toml above it that names one (a workspace root's
    `[workspace.package]` counts), else the default."""
    for d in _manifest_dirs(path):
        found = re.search(r'^\s*edition\s*=\s*"(\d{4})"', _read(os.path.join(d, "Cargo.toml")), re.M)
        if found:
            return found.group(1)
    return DEFAULT_EDITION


def run_group(cmd, timeout, cwd=None, env=None, stdin_bytes=None, merge=True):
    """Run `cmd` in its own process group; returns (exit code, stdout bytes, stderr bytes).

    stderr is joined into stdout when `merge` is true. On timeout the whole group is killed (cargo
    and the rustc it started, or the child of a shell) and subprocess.TimeoutExpired is raised. If
    the hook itself gets SIGTERM, SIGINT or SIGHUP, the group is killed before the hook exits."""
    proc = subprocess.Popen(
        cmd, cwd=cwd, env=env,
        stdin=subprocess.PIPE if stdin_bytes is not None else subprocess.DEVNULL,
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT if merge else subprocess.PIPE,
        start_new_session=True,
    )

    def stop_group(*_):
        """Kill the child's whole group."""
        try:
            os.killpg(proc.pid, signal.SIGKILL)
        except OSError:
            pass

    def on_signal(*_):
        """The hook was told to stop: take the child group down with us, then exit."""
        stop_group()
        sys.exit(143)

    sigs = [s for s in (signal.SIGTERM, signal.SIGINT, getattr(signal, "SIGHUP", None)) if s]
    old = {s: signal.signal(s, on_signal) for s in sigs}
    try:
        out, err = proc.communicate(input=stdin_bytes, timeout=timeout)
    except subprocess.TimeoutExpired:
        stop_group()
        try:
            proc.communicate(timeout=KILL_GRACE)  # a grandchild may still hold the pipe: do not wait for it
        except subprocess.TimeoutExpired:
            pass
        raise
    finally:
        for s, handler in old.items():
            signal.signal(s, handler)
    return proc.returncode, out or b"", err or b""
