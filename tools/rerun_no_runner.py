#!/usr/bin/env python3
"""Re-run the jobs of a workflow run that GitHub cancelled because no runner took them.

`.github/workflows/rerun-no-runner.yml` runs this after `Release` or `ci` fails on main; it
needs `gh`, GITHUB_REPOSITORY and RUN_ID. A job that failed for any other reason is left
alone, and so is the whole run it belongs to.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
import time
from typing import Callable

# what GitHub writes on a job no hosted runner picked up
NO_RUNNER = "was not acquired by Runner"
# the run's first attempt and three more
MAX_ATTEMPTS = 4


def gh_api(args: list[str]) -> str:
    """Run `gh api` and return what it prints."""
    return subprocess.run(["gh", "api", *args], stdout=subprocess.PIPE, check=True, text=True).stdout


def verdict(repo: str, run_id: int, api: Callable[[list[str]], str]) -> str:
    """`rerun` when every job that did not succeed only lacked a runner, else why not."""
    run = json.loads(api([f"repos/{repo}/actions/runs/{run_id}"]))
    jobs = json.loads(api([f"repos/{repo}/actions/runs/{run_id}/jobs?per_page=100"]))["jobs"]
    failed = [job for job in jobs if job["conclusion"] not in ("success", "skipped")]
    if not failed:
        return "nothing failed"
    for job in failed:
        notes = json.loads(api([f"repos/{repo}/check-runs/{job['id']}/annotations"]))
        if not any(NO_RUNNER in note["message"] for note in notes):
            return f"{job['name']} failed for another reason"
    if run["run_attempt"] >= MAX_ATTEMPTS:
        return f"still no runner after {run['run_attempt']} attempts"
    return "rerun"


def main(
    repo: str,
    run_id: int,
    api: Callable[[list[str]], str] = gh_api,
    wait: Callable[[float], None] = time.sleep,
) -> str:
    """Re-run until the run succeeds, fails for real or uses up its attempts."""
    while True:
        said = verdict(repo, run_id, api)
        if said != "rerun":
            return said
        api(["-X", "POST", f"repos/{repo}/actions/runs/{run_id}/rerun-failed-jobs"])
        print("asked for the cancelled jobs again", flush=True)
        while True:
            wait(60)
            if json.loads(api([f"repos/{repo}/actions/runs/{run_id}"]))["status"] == "completed":
                break


if __name__ == "__main__":
    print(main(os.environ["GITHUB_REPOSITORY"], int(os.environ["RUN_ID"])))
    sys.exit(0)
