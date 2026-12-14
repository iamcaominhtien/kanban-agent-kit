#!/usr/bin/env python3
"""PostToolUse hook (matcher Edit|Write|MultiEdit): format the edited .rs file with rustfmt.

Also records the file in the session's marker, so the Stop hook (`rust_lint.py`) knows which files
to report lints for. Always exits 0 and prints nothing: a half-written file must not block Claude.
"""
import os
import sys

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
        common.run_group(["rustfmt", "--edition", common.edition(project), real], RUSTFMT_TIMEOUT)
    except Exception:
        pass  # rustfmt missing, timed out or failed: the file stays as it is
    with open(common.marker_path(data.get("session_id")), "a", encoding="utf-8") as marker:
        marker.write(real + "\n")


if __name__ == "__main__":
    try:
        main()
    except Exception:
        pass
    sys.exit(0)
