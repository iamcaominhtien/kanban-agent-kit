"""Tests for the Claude Code hooks in .claude/hooks (rust_format.py and rust_lint.py).

Each test builds a throw-away cargo project and a private TMPDIR (where the hooks keep their marker
files), so nothing outside the temp folders is touched. Skipped on Windows and without cargo or
rustfmt.
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

HOOKS = Path(__file__).resolve().parent.parent / ".claude" / "hooks"
UNFORMATTED = "pub fn a( )->i32{ 1 }\n"
BOOL_LINT = "pub fn f(x: bool) { if x == true {} }\n"  # clippy::bool_comparison, no other lint
SKIP = sys.platform == "win32" or not (shutil.which("cargo") and shutil.which("rustfmt"))


def run_hook(script, project, tmp, stdin, env=None):
    """Run a hook script in `project` with `stdin` (a dict or a string); returns the finished process."""
    text = stdin if isinstance(stdin, str) else json.dumps(stdin)
    inherited = {k: v for k, v in os.environ.items() if k != "KANBAN_KIT_RUST_HOOKS"}  # a user's own switch must not leak in
    full_env = {**inherited, "CLAUDE_PROJECT_DIR": str(project), "TMPDIR": str(tmp), **(env or {})}
    return subprocess.run(
        [sys.executable, str(HOOKS / script)],
        input=text, capture_output=True, text=True, cwd=project, env=full_env, timeout=120,
    )


@unittest.skipIf(SKIP, "needs cargo and rustfmt, not run on Windows")
class RustHooksTest(unittest.TestCase):
    def setUp(self):
        """A cargo project (with a lock file) and an empty TMPDIR for the markers."""
        self.dir = Path(tempfile.mkdtemp()).resolve()
        self.addCleanup(shutil.rmtree, self.dir, True)
        self.project = self.dir / "proj"
        self.tmp = self.dir / "tmp"
        self.tmp.mkdir()
        subprocess.run(["cargo", "init", "--lib", "--name", "t", "--vcs", "none", "-q", str(self.project)],
                       check=True, capture_output=True)
        subprocess.run(["cargo", "generate-lockfile", "-q"], cwd=self.project, check=True, capture_output=True)
        self.lib = self.project / "src" / "lib.rs"

    def marker(self, session):
        """Path of the marker file for a session id."""
        return self.tmp / f"kanban-kit-rust-dirty-{session}"

    def edit(self, path, session="s1", script="rust_format.py", **kw):
        """Run the format hook as if Claude had edited `path`."""
        return run_hook(script, self.project, self.tmp,
                        {"session_id": session, "tool_input": {"file_path": str(path)}}, **kw)

    def write_marker(self, session, *paths):
        """Pretend the format hook saw edits to `paths`."""
        self.marker(session).write_text("".join(f"{os.path.realpath(p)}\n" for p in paths))

    def lint(self, session="s1", **extra):
        """Run the lint hook for a session id."""
        env = extra.pop("env", None)
        return run_hook("rust_lint.py", self.project, self.tmp, {"session_id": session, **extra}, env=env)

    # --- format hook -------------------------------------------------------------------------

    def test_format_formats_and_leaves_marker(self):
        self.lib.write_text(UNFORMATTED)
        r = self.edit(self.lib)
        self.assertEqual((r.returncode, r.stdout, r.stderr), (0, "", ""))
        self.assertEqual(self.lib.read_text(), "pub fn a() -> i32 {\n    1\n}\n")
        self.assertEqual(self.marker("s1").read_text().split(), [str(self.lib)])

    def test_format_two_edits_one_marker(self):
        self.lib.write_text(UNFORMATTED)
        other = self.project / "src" / "other.rs"
        other.write_text(UNFORMATTED)
        for path in (self.lib, other):
            r = self.edit(path)
            self.assertEqual((r.returncode, r.stdout, r.stderr), (0, "", ""))
        self.assertEqual(self.marker("s1").read_text().split(), [str(self.lib), str(other)])  # in edit order
        self.assertEqual(self.lib.read_text(), "pub fn a() -> i32 {\n    1\n}\n")
        self.assertEqual(other.read_text(), "pub fn a() -> i32 {\n    1\n}\n")

    def test_format_leaves_other_files_alone(self):
        notes = self.project / "notes.md"
        notes.write_text("a  b\n")
        outside = self.dir / "outside.rs"
        outside.write_text(UNFORMATTED)
        built = self.project / "target" / "x.rs"
        built.parent.mkdir()
        built.write_text(UNFORMATTED)
        for n, path in enumerate([notes, self.project / "missing.rs", outside, built]):
            r = self.edit(path, session=f"s{n}")
            self.assertEqual((r.returncode, r.stdout, r.stderr), (0, "", ""), path)
            self.assertFalse(self.marker(f"s{n}").exists(), path)
        self.assertEqual(outside.read_text(), UNFORMATTED)
        self.assertEqual(built.read_text(), UNFORMATTED)

    def test_format_unparsable_file_unchanged_exit_0(self):
        self.lib.write_text("pub fn a( {\n")
        r = self.edit(self.lib)
        self.assertEqual((r.returncode, r.stdout, r.stderr), (0, "", ""))
        self.assertEqual(self.lib.read_text(), "pub fn a( {\n")

    def test_format_path_with_spaces_and_symlinked_project(self):
        spaced = self.project / "src" / "a b.rs"
        spaced.write_text(UNFORMATTED)
        self.edit(spaced)
        self.assertEqual(spaced.read_text(), "pub fn a() -> i32 {\n    1\n}\n")
        link = self.dir / "link"
        link.symlink_to(self.project)
        self.lib.write_text(UNFORMATTED)
        run_hook("rust_format.py", link, self.tmp,  # project is the link, the file path is under the real dir
                 {"session_id": "s9", "tool_input": {"file_path": str(self.lib)}})
        self.assertEqual(self.lib.read_text(), "pub fn a() -> i32 {\n    1\n}\n")
        self.lib.write_text(UNFORMATTED)
        run_hook("rust_format.py", self.project, self.tmp,  # project is the real dir, the path goes through the link
                 {"session_id": "s9", "tool_input": {"file_path": str(link / "src" / "lib.rs")}})
        self.assertEqual(self.lib.read_text(), "pub fn a() -> i32 {\n    1\n}\n")

    def test_format_changes_only_the_edited_file_not_its_modules(self):
        (self.project / "src" / "m.rs").write_text(UNFORMATTED)
        self.lib.write_text("mod m;\n" + UNFORMATTED)
        self.edit(self.lib)
        self.assertEqual(self.lib.read_text(), "mod m;\npub fn a() -> i32 {\n    1\n}\n")
        self.assertEqual((self.project / "src" / "m.rs").read_text(), UNFORMATTED)

    def test_format_long_or_odd_session_ids_still_get_a_marker(self):
        self.lib.write_text(UNFORMATTED)
        for n, sid in enumerate(["x" * 300, "../escape", "a/b", "", "é"]):
            self.edit(self.lib, session=sid)
        self.assertEqual(sorted(p.name for p in self.dir.iterdir()), ["proj", "tmp"])  # nothing outside tmp
        self.assertEqual(len(list(self.tmp.iterdir())), 5)
        self.assertTrue(self.marker("é").exists())  # readable ids are kept as they are

    def test_format_keeps_crlf_line_endings(self):
        formatted = b"pub fn a() -> i32 {\r\n    1\r\n}\r\n"
        self.lib.write_bytes(formatted)
        self.edit(self.lib)
        self.assertEqual(self.lib.read_bytes(), formatted)  # already formatted: not one byte changes
        self.lib.write_bytes(b"pub fn a( )->i32{ 1 }\r\n")
        self.edit(self.lib)
        self.assertEqual(self.lib.read_bytes(), formatted)  # formatted, still CRLF

    def test_format_leaves_a_read_only_file_alone(self):
        self.lib.write_text(UNFORMATTED)
        self.lib.chmod(0o444)
        r = self.edit(self.lib)
        self.lib.chmod(0o644)
        self.assertEqual((r.returncode, r.stdout, r.stderr), (0, "", ""))
        self.assertEqual(self.lib.read_text(), UNFORMATTED)

    def test_format_garbage_stdin_and_switch(self):
        for text in ["", "not json", "[1]", "{}"]:
            r = run_hook("rust_format.py", self.project, self.tmp, text)
            self.assertEqual((r.returncode, r.stdout, r.stderr), (0, "", ""), text)
        self.lib.write_text(UNFORMATTED)
        r = self.edit(self.lib, env={"KANBAN_KIT_RUST_HOOKS": "0"})
        self.assertEqual(r.returncode, 0)
        self.assertEqual(self.lib.read_text(), UNFORMATTED)
        self.assertFalse(self.marker("s1").exists())

    # --- lint hook ---------------------------------------------------------------------------

    def test_lint_lint_in_edited_file_exit_2(self):
        self.lib.write_text(BOOL_LINT)
        self.write_marker("s4", self.lib)
        r = self.lint("s4")
        self.assertEqual(r.returncode, 2)
        self.assertIn("bool_comparison", r.stderr)
        self.assertIn("src/lib.rs", r.stderr)
        self.assertEqual(self.lib.read_text(), BOOL_LINT)
        self.assertFalse(self.marker("s4").exists())

    def test_lint_clean_code_exit_0_and_marker_gone(self):
        self.write_marker("s1", self.lib)
        r = self.lint("s1")
        self.assertEqual((r.returncode, r.stderr), (0, ""))
        self.assertFalse(self.marker("s1").exists())

    def test_lint_lint_in_unedited_file_exit_0(self):
        (self.project / "src" / "other.rs").write_text(BOOL_LINT)
        self.lib.write_text("mod other;\n")
        self.write_marker("s5", self.lib)
        r = self.lint("s5")
        self.assertEqual(r.returncode, 0)
        self.assertIn("did not edit", r.stderr)
        self.assertNotIn("bool_comparison", r.stderr)
        self.assertFalse(self.marker("s5").exists())

    def test_lint_edited_files_lint_is_not_cut_off_by_others(self):
        """Many lints in an unedited file must not push the edited file's lint out of the 40 lines."""
        (self.project / "src" / "other.rs").write_text(BOOL_LINT.replace("fn f", "fn g") * 1 + "".join(
            f"pub fn h{i}(x: bool) {{ if x == true {{}} }}\n" for i in range(30)))
        self.lib.write_text("mod other;\n" + BOOL_LINT)
        self.write_marker("s5", self.lib)
        r = self.lint("s5")
        self.assertEqual(r.returncode, 2)
        self.assertIn("src/lib.rs", r.stderr)
        self.assertNotIn("src/other.rs", r.stderr)
        self.assertLessEqual(len(r.stderr.splitlines()), 40)

    def test_lint_colour_setting_does_not_hide_the_lint(self):
        self.lib.write_text(BOOL_LINT)
        self.write_marker("s4", self.lib)
        r = self.lint("s4", env={"CARGO_TERM_COLOR": "always"})
        self.assertEqual(r.returncode, 2)
        self.assertIn("bool_comparison", r.stderr)

    def test_lint_stop_hook_active_does_nothing(self):
        self.lib.write_text(BOOL_LINT)
        self.write_marker("s6", self.lib)
        r = self.lint("s6", stop_hook_active=True)
        self.assertEqual((r.returncode, r.stderr), (0, ""))
        self.assertTrue(self.marker("s6").exists())

    def fake_cargo(self):
        """A cargo on PATH that only records that it ran; returns (env for the hook, the record file)."""
        bin_dir = self.dir / "bin"
        bin_dir.mkdir(exist_ok=True)
        ran = self.dir / "cargo-ran"
        (bin_dir / "cargo").write_text(f"#!/bin/sh\necho ran >> {ran}\nexit 0\n")
        (bin_dir / "cargo").chmod(0o755)
        return {"PATH": f"{bin_dir}:{os.environ['PATH']}"}, ran

    def test_lint_no_marker_or_switch_or_no_cargo_toml_start_no_cargo(self):
        env, ran = self.fake_cargo()
        self.lib.write_text(BOOL_LINT)
        self.assertEqual(self.lint("none", env=env).returncode, 0)  # no marker
        self.write_marker("s1", self.lib)
        r = self.lint("s1", env={**env, "KANBAN_KIT_RUST_HOOKS": "0"})
        self.assertEqual((r.returncode, r.stderr), (0, ""))
        self.assertTrue(self.marker("s1").exists())
        (self.project / "Cargo.toml").rename(self.project / "Cargo.toml.off")
        self.assertEqual(self.lint("s1", env=env).returncode, 0)
        self.assertFalse(ran.exists(), "cargo must not start in any of these cases")

    def test_lint_stale_lock_exit_2_with_message(self):
        (self.project / "Cargo.lock").unlink()
        self.write_marker("s7", self.lib)
        r = self.lint("s7")
        self.assertEqual(r.returncode, 2)
        self.assertTrue(r.stderr.startswith("Cargo.lock is out of date"))
        self.assertIn("cargo generate-lockfile", r.stderr)

    def test_lint_broken_manifest_exit_2(self):
        manifest = self.project / "Cargo.toml"
        manifest.write_text(manifest.read_text() + '\nbad = "unclosed\n')
        self.write_marker("s8", self.lib)
        r = self.lint("s8")
        self.assertEqual(r.returncode, 2)
        self.assertIn("Cargo.toml", r.stderr)

    def test_lint_lock_words_in_an_unedited_file_are_not_a_lock_error(self):
        (self.project / "src" / "other.rs").write_text(
            'pub fn f(x: bool) { if x == true { let _ = "this cache needs to be updated"; } }\n')
        self.lib.write_text("mod other;\n")
        self.write_marker("s5", self.lib)
        r = self.lint("s5")
        self.assertEqual(r.returncode, 0)
        self.assertNotIn("Cargo.lock", r.stderr)

    def test_lint_stale_lock_after_adding_a_dependency(self):
        dep = self.dir / "dep"
        subprocess.run(["cargo", "init", "--lib", "--name", "dep", "--vcs", "none", "-q", str(dep)], check=True)
        manifest = self.project / "Cargo.toml"
        manifest.write_text(manifest.read_text().replace("[dependencies]\n", f'[dependencies]\ndep = {{ path = "{dep}" }}\n'))
        self.write_marker("s7", self.lib)
        r = self.lint("s7")
        self.assertEqual(r.returncode, 2)
        self.assertTrue(r.stderr.startswith("Cargo.lock is out of date"))
        self.assertIn("cargo generate-lockfile", r.stderr)

    def test_lint_checks_the_worktree_the_edited_file_is_in(self):
        """CLAUDE_PROJECT_DIR stays at the main checkout when Claude enters a worktree mid-session."""
        wt = self.project / ".claude" / "worktrees" / "wt"
        subprocess.run(["cargo", "init", "--lib", "--name", "wt", "--vcs", "none", "-q", str(wt)], check=True)
        subprocess.run(["cargo", "generate-lockfile", "-q"], cwd=wt, check=True)
        (wt / "src" / "lib.rs").write_text(BOOL_LINT)
        self.write_marker("s8", wt / "src" / "lib.rs")
        r = self.lint("s8")
        self.assertEqual(r.returncode, 2)
        self.assertIn("bool_comparison", r.stderr)

    def test_lint_an_edit_added_while_clippy_runs_stays_in_the_marker(self):
        bin_dir = self.dir / "slowbin"
        bin_dir.mkdir()
        started = self.dir / "cargo-started"
        (bin_dir / "cargo").write_text(f"#!/bin/sh\ntouch '{started}'\nsleep 2\nexit 0\n")
        (bin_dir / "cargo").chmod(0o755)
        self.write_marker("s1", self.lib)
        env = {**{k: v for k, v in os.environ.items() if k != "KANBAN_KIT_RUST_HOOKS"},
               "CLAUDE_PROJECT_DIR": str(self.project), "TMPDIR": str(self.tmp),
               "PATH": f"{bin_dir}:{os.environ['PATH']}"}
        proc = subprocess.Popen([sys.executable, str(HOOKS / "rust_lint.py")], stdin=subprocess.PIPE,
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE, cwd=self.project, env=env)
        proc.stdin.write(b'{"session_id":"s1"}')
        proc.stdin.close()
        proc.stdin = None  # so communicate() below does not flush a closed pipe
        for _ in range(100):  # wait until the hook is really inside its clippy run (a loaded machine is slow)
            if started.exists():
                break
            time.sleep(0.1)
        with open(self.marker("s1"), "a") as f:  # a parallel agent's edit, and a second edit of a listed file
            f.write(str(self.project / "src" / "later.rs") + "\n" + os.path.realpath(self.lib) + "\n")
        proc.communicate()
        self.assertEqual(self.marker("s1").read_text().split(),
                         [str(self.project / "src" / "later.rs"), os.path.realpath(self.lib)])

    def test_lint_leaves_other_sessions_markers_alone(self):
        self.lib.write_text(BOOL_LINT)
        self.write_marker("s1", self.lib)
        self.write_marker("s1b", self.lib)  # an id that starts with the first one's
        self.write_marker("s2", self.project / "src" / "later.rs")
        self.assertEqual(self.lint("s1").returncode, 2)
        self.assertFalse(self.marker("s1").exists())
        self.assertTrue(self.marker("s1b").exists())
        self.assertEqual(self.marker("s2").read_text(), os.path.realpath(self.project / "src" / "later.rs") + "\n")

    def test_lint_output_is_cut_to_40_lines(self):
        self.lib.write_text("".join(f"pub fn f{i}(x: bool) {{ if x == true {{}} }}\n" for i in range(30)))
        self.write_marker("s1", self.lib)
        r = self.lint("s1")
        self.assertEqual(r.returncode, 2)
        self.assertEqual(len(r.stderr.splitlines()), 40)

    def test_lint_says_which_workspace_when_there_are_several(self):
        inner = self.project / "inner"
        subprocess.run(["cargo", "init", "--lib", "--name", "inner", "--vcs", "none", "-q", str(inner)], check=True)
        (inner / "Cargo.toml").write_text((inner / "Cargo.toml").read_text() + "\n[workspace]\n")
        (self.project / "Cargo.toml").write_text(
            (self.project / "Cargo.toml").read_text() + '\n[workspace]\nexclude = ["inner"]\n')
        subprocess.run(["cargo", "generate-lockfile", "-q"], cwd=self.project, check=True)
        subprocess.run(["cargo", "generate-lockfile", "-q"], cwd=inner, check=True)
        self.lib.write_text(BOOL_LINT)
        (inner / "src" / "lib.rs").write_text(BOOL_LINT)
        self.write_marker("s1", self.lib, inner / "src" / "lib.rs")
        r = self.lint("s1")
        self.assertEqual(r.returncode, 2)
        self.assertIn(f"[{os.path.realpath(self.project)}]", r.stderr)
        self.assertIn(f"[{os.path.realpath(inner)}]", r.stderr)

    def test_lint_cargo_missing_keeps_marker(self):
        self.write_marker("s1", self.lib)
        r = self.lint("s1", env={"PATH": str(self.dir)})
        self.assertEqual(r.returncode, 0)
        self.assertTrue(self.marker("s1").exists())


if __name__ == "__main__":
    unittest.main()
