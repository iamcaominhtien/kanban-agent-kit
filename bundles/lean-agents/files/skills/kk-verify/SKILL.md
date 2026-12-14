---
name: kk-verify
description: Before saying work is done, fixed or passing, run the command that proves it and report what it showed and what was not verified.
license: MIT
---
# Verify before claiming

Adapted from `verification-before-completion` in obra/superpowers (MIT, https://github.com/obra/superpowers), shortened.

A claim about the state of the work needs fresh evidence from after your last change: a result from before it, or "should work", is not evidence.

1. Name the command that would prove the claim.
2. Run it in full and read the output and the exit code, including the count of failures.
3. Say what it showed. If it does not support the claim, state the real status instead.

| Claim | Needs | Not enough |
|---|---|---|
| Tests pass | the test command's own output, no failures | a run from before your last change, "should pass" |
| Build works | the build command, exit 0 | the linter passing |
| Bug fixed | the original symptom no longer happens | the code changed |
| A test case passes | every clause of its expected result checked through the case's own steps, the evidence saved | a unit test with a similar name passing, reading the code |
| Regression test is real | it fails with the fix removed and passes with it | it passes once |
| A subagent finished | the diff and the checks you ran yourself | its report |
| Requirements met | each requirement checked off against the original text | the tests passing |

Fresh evidence is per change, not per sentence: if nothing changed since a green run (same content hash, or only a changelog, docs or PR text that no test reads), that run still stands. Quote it with its hash instead of running the whole suite again; after a code change, run the tests of what changed.

Before reporting, also write down what you did not verify (a platform, a case, a command that needs credentials you do not have) and say it plainly. Do not report a step that has not run as done, and do not hide a failing check under a summary.
