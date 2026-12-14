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

SWITCH_ENV = "KANBAN_KIT_RUST_HOOKS"  # set to "0" to turn both hooks off
DEFAULT_EDITION = "2021"  # used when Cargo.toml names none
MAX_INPUT = 8 * 1024 * 1024  # bytes of stdin we are willing to read
MAX_ID_BYTES = 100  # longest session id (in bytes) kept as it is in a marker file name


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


def edition(project):
    """Rust edition from the project's Cargo.toml (workspace or package), else the default."""
    try:
        with open(os.path.join(project, "Cargo.toml"), encoding="utf-8") as f:
            found = re.search(r'^\s*edition\s*=\s*"(\d{4})"', f.read(), re.M)
    except OSError:
        return DEFAULT_EDITION
    return found.group(1) if found else DEFAULT_EDITION


def run_group(cmd, timeout, cwd=None, env=None):
    """Run `cmd` in its own process group; (exit code, output). On timeout the whole group is killed
    (cargo and the rustc it started, or the child of a shell) and subprocess.TimeoutExpired is raised."""
    proc = subprocess.Popen(
        cmd, cwd=cwd, env=env, text=True, errors="replace",
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, start_new_session=True,
    )
    def stop_group(*_):
        """Kill the group; also used when the hook itself is told to stop."""
        try:
            os.killpg(proc.pid, signal.SIGKILL)
        except OSError:
            pass

    def on_terminate(*_):
        """SIGTERM/SIGINT for the hook: take the child group down with us, then exit."""
        stop_group()
        sys.exit(143)

    old = {s: signal.signal(s, on_terminate) for s in (signal.SIGTERM, signal.SIGINT)}
    try:
        out, _ = proc.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        stop_group()
        proc.communicate()
        raise
    finally:
        for s, handler in old.items():
            signal.signal(s, handler)
    return proc.returncode, out
