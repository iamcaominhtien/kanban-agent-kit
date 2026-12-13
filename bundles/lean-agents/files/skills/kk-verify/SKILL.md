---
name: kk-verify
description: Before saying work is done, fixed or passing, run the command that proves it and report what it showed and what was not verified.
license: MIT
---
# Verify before claiming

Adapted from `verification-before-completion` in obra/superpowers (MIT, https://github.com/obra/superpowers), shortened.

A claim about the state of the work needs fresh evidence from this turn: a result from before your last change, or "should work", is not evidence.

1. Name the command that would prove the claim.
2. Run it in full and read the output and the exit code, including the count of failures.
3. Say what it showed. If it does not support the claim, state the real status instead.

| Claim | Needs | Not enough |
|---|---|---|
| Tests pass | the test command's own output, no failures | an earlier run, "should pass" |
| Build works | the build command, exit 0 | the linter passing |
| Bug fixed | the original symptom no longer happens | the code changed |
| Regression test is real | it fails with the fix removed and passes with it | it passes once |
| A subagent finished | the diff and the checks you ran yourself | its report |
| Requirements met | each requirement checked off against the original text | the tests passing |

Before reporting, also write down what you did not verify (a platform, a case, a command that needs credentials you do not have) and say it plainly. Do not report a step that has not run as done, and do not hide a failing check under a summary.
