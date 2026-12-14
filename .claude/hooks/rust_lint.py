#!/usr/bin/env python3
"""Stop hook: when Claude finishes a reply that edited Rust, run one plain clippy check.

Exit 2 (stderr goes back to Claude, which then fixes it; the messages about the edited files come
first) only when clippy reports a problem in a file this session edited, in `Cargo.toml`, or when `Cargo.lock` is out of date. Everything else
(lints in the user's other files, no cargo, a timeout) exits 0. `clippy --fix` is not used: it
costs 15 to 60 s and could rewrite files behind Claude's back.
"""
import os
import re
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import rust_hook_common as common  # noqa: E402

CLIPPY = ["cargo", "clippy", "--workspace", "--all-targets", "--locked", "-q", "--", "-D", "warnings"]
CLIPPY_TIMEOUT = 45  # seconds; the Stop hook entry in .claude/settings.json allows 60
MAX_LINES = 40  # lines of clippy output sent back to Claude
LOCK_MESSAGE = (
    "Cargo.lock is out of date: run cargo generate-lockfile (or cargo update -p <crate>), "
    "then the check passes."
)
LOCK_MARKS = ("because --locked was passed", "needs to be updated")
DIAGNOSTIC = re.compile(r"^\s*--> (.+?):\d+:\d+", re.M)


def run_clippy(project):
    """(exit code, output) of the check; raises subprocess.TimeoutExpired or OSError."""
    env = {**os.environ, "CARGO_TERM_COLOR": "never"}  # colour codes would hide the ` --> ` lines
    return common.run_group(CLIPPY, CLIPPY_TIMEOUT, cwd=project, env=env)


def reported_paths(output, project):
    """Real paths of the files clippy names in its ` --> path:line:col` lines."""
    return {os.path.realpath(os.path.join(project, p)) for p in DIAGNOSTIC.findall(output)}


def counts(path, edited):
    """True when a problem reported in `path` is one Claude should hear about: a file it edited, or any Cargo.toml."""
    return path in edited or os.path.basename(path) == "Cargo.toml"


def edited_blocks(output, project, edited):
    """The clippy messages (blocks separated by a blank line) that name a file that `counts`."""
    blocks = [b for b in output.split("\n\n") if any(counts(p, edited) for p in reported_paths(b, project))]
    return "\n\n".join(blocks)


def main():
    """Returns the hook's exit code (0 or 2); prints what Claude should read on stderr."""
    data = common.read_input()
    project = common.project_dir()
    marker = common.marker_path(data.get("session_id"))
    if (
        not common.enabled()
        or data.get("stop_hook_active") is True
        or not os.path.isfile(marker)
        or not os.path.isfile(os.path.join(project, "Cargo.toml"))
    ):
        return 0
    with open(marker, encoding="utf-8") as f:
        edited = {line.strip() for line in f if line.strip()}
    try:
        code, output = run_clippy(project)
    except (subprocess.TimeoutExpired, OSError) as err:
        print(f"rust_lint: clippy did not finish ({type(err).__name__}); will try after the next reply",
              file=sys.stderr)
        return 0  # the marker stays
    try:
        os.remove(marker)
    except OSError:
        pass  # cannot delete it (read-only tempdir): still report what clippy found
    if code == 0:
        return 0
    if any(mark in output for mark in LOCK_MARKS):
        print(LOCK_MESSAGE, file=sys.stderr)
        return 2
    reported = reported_paths(output, project)
    if any(counts(p, edited) for p in reported):
        # Send the messages about the edited files first, so 40 lines cannot be all other files' lints.
        text = edited_blocks(output, project, edited) or output
        print("\n".join(text.splitlines()[:MAX_LINES]), file=sys.stderr)
        return 2
    if reported:
        print("rust_lint: clippy reports problems only in files this session did not edit; not sent",
              file=sys.stderr)
    else:
        print("rust_lint: clippy failed without naming a file; not sent", file=sys.stderr)
    return 0


if __name__ == "__main__":
    try:
        code = main()
    except Exception as err:  # a hook must never fail Claude's work because of itself
        print(f"rust_lint: skipped ({type(err).__name__}: {err})", file=sys.stderr)
        code = 0
    sys.exit(code)
