#!/usr/bin/env python3
"""Check that a built `kanban-kit-app` starts on this system, without opening a window.

    app_smoke.py PATH_TO_BINARY

It runs `kanban-kit-app --sample --dump-text`, which draws headless and prints the screen's
strings. Passes when it prints text (exit 0), or when it runs but finds no GPU adapter (exit 1
and "adapter" on stderr: CI runners have no GPU). Anything else fails, in particular a binary
the system cannot load (a missing shared library) or one that crashes.
"""

import subprocess
import sys


def check(binary, timeout=120):
    """Return (ok, message) for one run of the binary."""
    try:
        r = subprocess.run(
            [binary, "--sample", "--dump-text"],
            stdin=subprocess.DEVNULL,
            capture_output=True,
            encoding="utf-8",
            errors="replace",  # the screens print non-ASCII; a Windows console is not UTF-8
            timeout=timeout,
        )
    except OSError as e:
        return False, f"cannot run {binary}: {e}"
    except subprocess.TimeoutExpired:
        return False, f"{binary} did not finish in {timeout}s"
    if r.returncode == 0 and r.stdout.strip():
        return True, f"drew {len(r.stdout.splitlines())} strings"
    if r.returncode == 1 and "adapter" in r.stderr.lower():
        return True, "started; this machine has no GPU adapter, so nothing was drawn"
    return False, f"exit {r.returncode}: {(r.stderr or r.stdout).strip()[:500]}"


def main(argv):
    if len(argv) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    binary = argv[1]
    if sys.platform == "win32" and not binary.lower().endswith(".exe"):
        binary += ".exe"
    ok, msg = check(binary)
    print(f"app_smoke: {'ok' if ok else 'FAILED'}: {msg}")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
