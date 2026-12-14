#!/usr/bin/env python3
"""PostToolUse hook (matcher Edit|Write|MultiEdit): format the edited .rs file with rustfmt.

The file is formatted through stdin, so only that file can change (never the modules it declares),
and it is replaced atomically, and only if nobody changed it meanwhile. The file is also noted in
the session's marker, so the Stop hook (`rust_lint.py`) knows which files to report lints for.
Always exits 0 and prints nothing: a half-written file must not block Claude.
"""
import os
import shutil
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import rust_hook_common as common  # noqa: E402

RUSTFMT_TIMEOUT = 10  # seconds


def edited_rust_file(data, project):
    """The real path of the edited .rs file inside the project, or None when it does not count."""
    path = (data.get("tool_input") or {}).get("file_path")
    if not isinstance(path, str) or not path.endswith(".rs"):
        return None
    real = os.path.realpath(path)
    if not os.path.isfile(real) or not common.inside(real, project):
        return None
    if os.path.relpath(real, project).split(os.sep)[0] == "target":
        return None  # build output, not source
    return real


def format_file(real):
    """Replace `real` by its rustfmt output; changes nothing when rustfmt fails or the file moved on."""
    if not os.access(real, os.W_OK):
        return  # read-only on purpose: replacing the file would get around that
    before = os.stat(real)
    with open(real, "rb") as f:
        source = f.read()
    cmd = ["rustfmt", "--edition", common.edition_for(real)]
    first_newline = source.find(b"\n")
    if first_newline > 0 and source[first_newline - 1:first_newline] == b"\r":
        cmd += ["--config", "newline_style=Windows"]  # on stdin rustfmt would turn CRLF into LF
    code, out, _ = common.run_group(cmd, RUSTFMT_TIMEOUT, cwd=os.path.dirname(real), stdin_bytes=source, merge=False)
    if code != 0 or not out or out == source:
        return
    now = os.stat(real)
    if (now.st_mtime_ns, now.st_size) != (before.st_mtime_ns, before.st_size):
        return  # edited again while rustfmt ran: that edit has its own hook
    tmp = f"{real}.kk-fmt-{os.getpid()}"
    try:
        with open(tmp, "wb") as f:
            f.write(out)
        shutil.copymode(real, tmp)
        os.replace(tmp, real)
    finally:
        if os.path.exists(tmp):
            os.remove(tmp)


def main():
    """Format the file and remember it; every failure is swallowed."""
    if not common.enabled():
        return
    data = common.read_input()
    project = common.project_dir()
    real = edited_rust_file(data, project)
    if real is None:
        return
    try:
        format_file(real)
    except Exception:
        pass  # rustfmt missing, timed out or failed: the file stays as it is
    common.append_marker(common.marker_path(data.get("session_id")), real)


if __name__ == "__main__":
    try:
        main()
    except Exception:
        pass
    sys.exit(0)
