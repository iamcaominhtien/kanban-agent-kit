"""app_smoke: passes when the window binary draws or only lacks a GPU, fails otherwise.

Run with: python3 -m unittest discover -s tools -p 'test_*.py'
"""

import os
import stat
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import app_smoke


@unittest.skipIf(sys.platform == "win32", "the stand-in binaries are shell scripts")
class AppSmokeTest(unittest.TestCase):
    def fake(self, body):
        d = tempfile.mkdtemp()
        f = Path(d) / "kanban-kit-app"
        f.write_text("#!/bin/sh\n" + body + "\n")
        f.chmod(f.stat().st_mode | stat.S_IXUSR)
        return str(f)

    def test_a_binary_that_prints_its_screen_passes(self):
        self.assertTrue(app_smoke.check(self.fake("echo Overview"))[0])

    def test_a_machine_without_a_gpu_adapter_passes(self):
        self.assertTrue(app_smoke.check(self.fake("echo 'error: no suitable adapter' >&2; exit 1"))[0])

    def test_a_crash_or_a_silent_exit_fails(self):
        self.assertFalse(app_smoke.check(self.fake("exit 0"))[0])
        self.assertFalse(app_smoke.check(self.fake("echo boom >&2; exit 101"))[0])

    def test_a_binary_that_cannot_be_loaded_fails(self):
        self.assertFalse(app_smoke.check(os.path.join(tempfile.mkdtemp(), "missing"))[0])


if __name__ == "__main__":
    unittest.main()
