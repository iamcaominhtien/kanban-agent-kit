"""Tests for tools/rerun_no_runner.py. They call no network and no `gh`."""

import json
import unittest

import rerun_no_runner

LOST = "The job was not acquired by Runner of type hosted even after multiple attempts"


class Fake:
    """A run whose jobs end as `attempts` says, one list of (conclusion, note) per attempt."""

    def __init__(self, attempts):
        self.attempts, self.number, self.reruns = attempts, 1, 0

    def __call__(self, args):
        path = args[-1]
        jobs = self.attempts[min(self.number, len(self.attempts)) - 1]
        if args[:2] == ["-X", "POST"]:
            self.number += 1
            self.reruns += 1
            return ""
        if "/annotations" in path:
            note = jobs[int(path.split("/")[-2])][1]
            return json.dumps([{"message": note}] if note else [])
        if "/jobs" in path:
            listed = [{"id": i, "name": f"job{i}", "conclusion": c} for i, (c, _) in enumerate(jobs)]
            return json.dumps({"jobs": listed})
        return json.dumps({"run_attempt": self.number, "status": "completed"})


class Rerun(unittest.TestCase):
    def run_it(self, attempts):
        fake = Fake(attempts)
        return rerun_no_runner.main("o/r", 1, fake, lambda _: None), fake.reruns

    def test_a_job_with_no_runner_is_run_again_until_it_succeeds(self):
        lost = [("success", None), ("cancelled", LOST), ("skipped", None)]
        said = self.run_it([lost, lost, [("success", None)]])
        self.assertEqual(said, ("nothing failed", 2))

    def test_a_real_failure_is_left_alone(self):
        for note in [None, "Process completed with exit code 1.", "The run was canceled by @x."]:
            said = self.run_it([[("cancelled", LOST), ("failure", note)]])
            self.assertEqual(said, ("job1 failed for another reason", 0))

    def test_it_stops_after_the_last_attempt(self):
        said = self.run_it([[("cancelled", LOST)]])
        self.assertEqual(said, ("still no runner after 4 attempts", 3))


if __name__ == "__main__":
    unittest.main()
