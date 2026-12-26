"""The release tool: the version a pull request must carry, from its title, and
notes made of the titles and "Release notes" sections of the pull requests.

Run with: python3 -m unittest discover -s tools -p 'test_*.py'
"""

import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import release

PR_BODY = """Adds the thing.

## Release notes

Disabling a tool now shows what it saves.

## Testing

cargo test
"""


class ReleaseTest(unittest.TestCase):
    def test_a_title_says_the_kind_and_whether_it_breaks(self):
        c = release.parse("feat(tui)!: a sixth tab", "", 12)
        self.assertEqual((c.kind, c.scope, c.breaking, c.subject, c.number), ("feat", "tui", True, "a sixth tab", 12))
        self.assertTrue(release.parse("fix: x", "BREAKING CHANGE: the CLI option is gone").breaking)
        self.assertEqual(release.parse("Update README").kind, "other")
        self.assertEqual(release.parse("docs: a squash commit (#7)").number, 7)

    def test_the_release_notes_section_is_taken_from_the_description(self):
        self.assertEqual(release.release_notes(PR_BODY), "Disabling a tool now shows what it saves.")
        self.assertEqual(release.release_notes("## Release notes\n\n<!-- what users see -->\nNone\n"), "")
        self.assertEqual(release.release_notes("no section"), "")

    def test_the_version_follows_the_kind_of_change(self):
        def want(released, title):
            return release.expected_version(released, release.parse(title))

        self.assertEqual(want("0.1.0", "fix: b"), "0.1.1")
        self.assertEqual(want("0.1.0", "perf: b"), "0.1.1")
        self.assertEqual(want("0.1.0", "feat: a"), "0.2.0")
        self.assertEqual(want("0.1.0", "feat!: d"), "0.2.0")  # 0.x: breaking bumps the minor
        self.assertEqual(want("1.4.2", "fix!: d"), "2.0.0")
        self.assertEqual(want("1.4.2", "docs: c"), "1.4.2")

    def test_a_pull_request_must_carry_the_version_of_its_title(self):
        feat = release.parse("feat: a")
        self.assertIsNone(release.verdict("0.1.0", "0.2.0", feat))
        self.assertIn("0.2.0", release.verdict("0.1.0", "0.1.0", feat))
        self.assertIsNone(release.verdict("0.1.0", "1.0.0", feat))  # a jump set by hand
        docs = release.parse("docs: c")
        self.assertIsNone(release.verdict("0.1.0", "0.1.0", docs))
        self.assertIn("stays 0.1.0", release.verdict("0.1.0", "0.2.0", docs))

    def test_the_notes_group_the_changes_breaking_first(self):
        changes = [
            release.parse("fix(core): a rule is kept", "", 3),
            release.parse("feat: built-in tools", PR_BODY, 2),
            release.parse("feat!: new config layout", "", 4),
            release.parse("ci: release workflow (#5)"),
        ]
        text = release.notes(changes, "o/r")
        order = [text.index(h) for h in ("### Breaking changes", "### Added", "### Fixed", "### Tests, build and CI")]
        self.assertEqual(order, sorted(order))
        self.assertIn("- New config layout ([#4](https://github.com/o/r/pull/4))", text)
        self.assertIn("- **core:** A rule is kept", text)
        self.assertIn("- Release workflow ([#5](https://github.com/o/r/pull/5))", text)
        self.assertIn("  Disabling a tool now shows what it saves.", text)
        self.assertEqual(release.notes([], "o/r"), "No user-facing change.\n")

    def test_the_changelog_puts_the_new_release_first_and_a_new_bump_replaces_the_old(self):
        first = release.changelog("", "0.1.0", "2026-11-22", "### Added\n\n- a\n")
        second = release.changelog(first, "0.2.0", "2026-12-01", "### Added\n\n- b\n", released="0.1.0")
        self.assertTrue(second.startswith(release.CHANGELOG_HEADER))
        self.assertLess(second.index("## [0.2.0] - 2026-12-01"), second.index("## [0.1.0] - 2026-11-22"))
        # the PR's title changed from feat to fix: its section is rewritten, not added
        third = release.changelog(second, "0.1.1", "2026-12-02", "### Fixed\n\n- b\n", released="0.1.0")
        self.assertNotIn("0.2.0", third)
        self.assertEqual(third.count("## ["), 2)
        self.assertEqual(release.section(third, "0.1.1"), "### Fixed\n\n- b\n")
        self.assertEqual(release.section(third, "0.1.0"), "### Added\n\n- a\n")
        self.assertIsNone(release.section(third, "9.9.9"))

    def test_the_version_is_written_in_cargo_toml_and_cargo_lock(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            for name in ("Cargo.toml", "Cargo.lock"):
                (root / name).write_text((release.ROOT / name).read_text(encoding="utf-8"), encoding="utf-8")
            release.set_version(root, "9.8.7")
            self.assertEqual(set(release.versions(root).values()), {"9.8.7"})
            lock = (root / "Cargo.lock").read_text(encoding="utf-8")
            # only the four workspace crates changed, no dependency
            self.assertEqual(len(re.findall(r'(?m)^version = "9\.8\.7"', lock)), 4)

    def test_the_files_agree_on_the_version_and_it_has_notes(self):
        found = release.versions(release.ROOT)
        self.assertEqual(len(set(found.values())), 1, found)
        changelog = (release.ROOT / release.CHANGELOG).read_text(encoding="utf-8")
        self.assertIsNotNone(release.section(changelog, release.current_version(release.ROOT)))
        self.assertTrue(re.search(r"(?m)^## \[", changelog))


class ReleaseWorkflowTest(unittest.TestCase):
    """The release must ship the window binary next to the CLI, and prove it starts."""

    wf = (Path(__file__).resolve().parent.parent / ".github/workflows/release.yml").read_text()
    #: What builds, packs and attaches one target.
    build = (Path(__file__).resolve().parent / "release_build.sh").read_text()

    def test_every_build_job_runs_that_script(self):
        self.assertNotIn("cargo build", self.wf)
        self.assertEqual(self.wf.count("bash tools/release_build.sh"), 5)

    @unittest.skipIf(sys.platform == "win32", "needs a POSIX shell and a stand-in gh")
    def test_a_target_the_release_holds_already_is_not_built_or_replaced(self):
        script = Path(__file__).resolve().parent / "release_build.sh"
        archive = "kanban-kit-v1.2.3-x86_64-unknown-linux-gnu.tar.gz"
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp) / "log"
            for name, body in {
                "gh": f'echo "gh $*" >> "{log}"\nprintf "%s\\n" {archive} {archive}.sha256',
                "cargo": f'echo cargo >> "{log}"\nexit 1',
            }.items():
                tool = Path(tmp) / name
                tool.write_text(f"#!/bin/sh\n{body}\n")
                tool.chmod(0o755)
            env = dict(os.environ, PATH=f"{tmp}{os.pathsep}{os.environ['PATH']}", VERSION="1.2.3")
            run = subprocess.run(
                ["bash", str(script), "x86_64-unknown-linux-gnu"], cwd=tmp, env=env, capture_output=True, text=True, check=False
            )
            self.assertEqual(run.returncode, 0, run.stderr)
            called = log.read_text()
            self.assertNotIn("cargo", called)
            self.assertNotIn("upload", called)

    @unittest.skipIf(sys.platform == "win32", "needs a POSIX shell and a stand-in gh")
    def test_a_released_apple_silicon_binary_is_run_when_the_processor_allows_it(self):
        script = Path(__file__).resolve().parent / "release_build.sh"
        name = "kanban-kit-v1.2.3-aarch64-apple-darwin"
        for processor, reports, code in (("arm64", "1.2.3", 0), ("arm64", "9.9.9", 1), ("x86_64", "9.9.9", 0)):
            with self.subTest(processor=processor, reports=reports), tempfile.TemporaryDirectory() as tmp:
                made = Path(tmp) / "made" / name
                made.mkdir(parents=True)
                for path, body in {
                    made / "kanban-kit": f"echo kanban-kit {reports}",
                    made / "kanban-kit-app": "echo text",
                    Path(tmp) / "uname": f"echo {processor}",
                    Path(tmp) / "cargo": "exit 1",
                    Path(tmp) / "gh": f'case "$2" in\n'
                    f'view) printf "%s\\n" {name}.tar.gz {name}.tar.gz.sha256 ;;\n'
                    f'download) mkdir released && tar -czf released/{name}.tar.gz -C made {name} ;;\n'
                    f"*) exit 1 ;;\nesac",
                }.items():
                    path.write_text(f"#!/bin/sh\n{body}\n")
                    path.chmod(0o755)
                (Path(tmp) / "tools").symlink_to(script.parent)
                env = dict(os.environ, PATH=f"{tmp}{os.pathsep}{os.environ['PATH']}", VERSION="1.2.3")
                run = subprocess.run(
                    ["bash", str(script), "aarch64-apple-darwin"], cwd=tmp, env=env, capture_output=True, text=True, check=False
                )
                self.assertEqual(run.returncode, code, run.stderr)

    def test_the_tests_run_on_macos_before_its_archives_are_attached(self):
        for job in ("macos", "macos-intel"):
            text = re.search(rf"(?ms)^  {job}:\n.*?(?=^  \S|\Z)", self.wf).group(0)
            tests = text.index("cargo test --workspace --locked")
            self.assertLess(tests, text.index("bash tools/release_build.sh"))
            self.assertIn("steps.tests.outcome == 'success'", text)

    def test_it_builds_the_window_binary_with_the_cli(self):
        self.assertRegex(self.build, r"cargo build --release --locked -p kit-cli -p kit-app ")

    def test_both_binaries_go_into_every_archive(self):
        self.assertIn("app=kanban-kit-app.exe", self.build)
        self.assertIn("app=kanban-kit-app;", self.build)
        self.assertIn('"target/$target/release/$app"', self.build)

    def test_the_window_binary_must_start_before_the_archive_is_attached(self):
        smoke = self.build.index("tools/app_smoke.py")
        self.assertLess(smoke, self.build.index("gh release upload"))

    def test_the_npm_tool_wants_what_the_workflow_ships(self):
        import npm_pack

        for p in npm_pack.PLATFORMS:
            self.assertIn(p["app"].replace(".exe", ""), self.build)


if __name__ == "__main__":
    unittest.main()
