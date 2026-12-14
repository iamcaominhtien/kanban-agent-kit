#!/usr/bin/env python3
"""Stop hook: when Claude finishes a reply that edited Rust, run one plain clippy check.

Exit 2 (stderr goes back to Claude, which then fixes it; the messages about the edited files come
first) only when clippy reports a problem in a file this session edited, in a `Cargo.toml`, or when
`Cargo.lock` is out of date. Everything else (lints in the user's other files, no cargo, a
timeout) exits 0. `clippy --fix` is not used: it costs 15 to 60 s and could rewrite files behind
Claude's back. Clippy runs in the cargo workspace of the edited files, found from the files
themselves, so a worktree Claude entered mid-session is checked, not the main checkout.
"""
import os
import re
import subprocess
import sys
import time

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import rust_hook_common as common  # noqa: E402

CLIPPY = ["cargo", "clippy", "--workspace", "--all-targets", "--locked", "-q", "--", "-D", "warnings"]
CLIPPY_TIMEOUT = 45  # seconds in all; the Stop hook entry in .claude/settings.json allows 60
MAX_LINES = 40  # lines of clippy output sent back to Claude
LOCK_MESSAGE = (
    "Cargo.lock is out of date: run cargo check once without --locked to update it "
    "(cargo generate-lockfile makes a new one and may upgrade every dependency)."
)
LOCK_ERROR = re.compile(r"^error: .*--locked was passed", re.M)  # cargo's own line, not a source snippet
DIAGNOSTIC = re.compile(r"^\s*--> (.+?):\d+:\d+", re.M)


def reported_paths(output, root):
    """Real paths of the files clippy names in its ` --> path:line:col` lines (relative to `root`)."""
    return {os.path.realpath(os.path.join(root, p)) for p in DIAGNOSTIC.findall(output)}


def counts(path, edited):
    """True when a problem reported in `path` is one Claude should hear about: a file it edited, or any Cargo.toml."""
    return path in edited or os.path.basename(path) == "Cargo.toml"


def edited_blocks(output, root, edited):
    """The clippy messages (blocks separated by a blank line) that name a file that `counts`."""
    blocks = [b for b in output.split("\n\n") if any(counts(p, edited) for p in reported_paths(b, root))]
    return "\n\n".join(blocks)


def check_root(root, edited, deadline):
    """Run clippy in `root`; returns the text to send to Claude, or None when there is nothing to send.
    Raises subprocess.TimeoutExpired or OSError when the check could not finish."""
    env = {**os.environ, "CARGO_TERM_COLOR": "never"}  # colour codes would hide the ` --> ` lines
    code, raw, _ = common.run_group(CLIPPY, max(1, deadline - time.monotonic()), cwd=root, env=env)
    if code == 0:
        return None
    output = raw.decode("utf-8", "replace")
    if LOCK_ERROR.search(output):
        return LOCK_MESSAGE
    reported = reported_paths(output, root)
    if any(counts(p, edited) for p in reported):
        # The messages about the edited files first, so 40 lines cannot be all other files' lints.
        return edited_blocks(output, root, edited) or output
    print("rust_lint: clippy reports problems only in files this session did not edit; not sent"
          if reported else "rust_lint: clippy failed without naming a file; not sent", file=sys.stderr)
    return None


def consume_marker(marker, size):
    """Remove what the hook read (the first `size` bytes) from the marker; paths added after that point
    (a parallel agent's edit, or a second edit of a file already listed) stay for the next check."""
    try:
        with open(marker, "rb") as f:
            rest = f.read()[size:]
        if rest.strip():
            tmp = f"{marker}.{os.getpid()}"
            fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_EXCL | getattr(os, "O_NOFOLLOW", 0), 0o600)
            with os.fdopen(fd, "wb") as f:
                f.write(rest)
            os.replace(tmp, marker)
        else:
            os.remove(marker)
    except OSError:
        pass  # cannot rewrite it (read-only tempdir): still report what clippy found


def main():
    """Returns the hook's exit code (0 or 2); prints what Claude should read on stderr."""
    data = common.read_input()
    project = common.project_dir()
    marker = common.marker_path(data.get("session_id"))
    if (
        not common.enabled()
        or data.get("stop_hook_active") is True
        or not os.path.isfile(marker)
        or os.path.islink(marker)
        or not os.path.isfile(os.path.join(project, "Cargo.toml"))
    ):
        return 0
    with open(marker, "rb") as f:
        marker_bytes = f.read()
    edited = {line.strip() for line in marker_bytes.decode("utf-8", "replace").splitlines() if line.strip()}
    roots = sorted({r for r in (common.cargo_root(p) for p in edited if os.path.exists(p)) if r}) or [project]
    deadline = time.monotonic() + CLIPPY_TIMEOUT
    messages = []
    try:
        for root in roots:
            text = check_root(root, edited, deadline)
            if text:
                messages.append(text if len(roots) == 1 else f"[{root}]\n{text}")  # say which workspace
    except (subprocess.TimeoutExpired, OSError) as err:
        print(f"rust_lint: clippy did not finish ({type(err).__name__}); will try after the next reply",
              file=sys.stderr)
        return 0  # the marker stays
    consume_marker(marker, len(marker_bytes))
    if not messages:
        return 0
    print("\n".join("\n\n".join(messages).splitlines()[:MAX_LINES]), file=sys.stderr)
    return 2


if __name__ == "__main__":
    try:
        code = main()
    except Exception as err:  # a hook must never fail Claude's work because of itself
        print(f"rust_lint: skipped ({type(err).__name__}: {err})", file=sys.stderr)
        code = 0
    sys.exit(code)
