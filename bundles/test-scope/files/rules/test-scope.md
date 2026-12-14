# Test scope

Run the smallest set of tests that shows the change works, then stop.

- Changed code: run the tests of what changed (a file, a module, a crate). A shared interface (a public function, a file format, a flag) counts as every place that uses it.
- Changed only text no test reads (a changelog, docs, pull request text, comments, a release-tool version bump): run no tests, only a check that reads that file, if any. Doc examples that doctests run count as code.
- A green run stays valid until something it covers changes. If nothing changed since (the same diff or content hash), quote that run instead of running it again.
- After a failure, re-run the test that failed, then the tests of what the fix touched.
- The whole suite is CI's job. With no CI, run it once at the end, before you report the work done or open a pull request, not after each edit.
- Long output goes to a test-runner subagent (`kk-test-runner` if installed) that reports only failures.

This rule limits how much you run, not whether you check: every claim about the work still needs a run that covers it.
