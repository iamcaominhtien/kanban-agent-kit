PROBE BRIEF (not a real task). Do not change or push anything.
=== skills/kk-ship/SKILL.md
---
name: kk-ship
description: "Take a ticket from request to shipped: plan with the user, then one bounded loop. Cases are written from the user's side, the advisor reviews before the testers, CI is watched to its end, and the PR is merged when the gates hold."
---
# Shipping a ticket

Two phases. Phase 1 is a conversation and builds nothing; it ends when the user approves the plan. Phase 2 runs from a written goal as one loop for the whole ticket, with a budget the user approved. Talk to the user in their language; tickets, code and commits follow the project's rules.

Use the ticket you were given and open no new one unless asked. Do not ask the user to do what you can look up or run yourself. When a question is a real choice, give each option with what it costs, not a bare yes or no.

## Phase 1: the plan

### Before writing it

1. **Read it back.** Read the ticket, what the user already wrote (chat, ticket, `CLAUDE.md`, `CLAUDE.local.md`) and the code it touches. Restate the request in two or three sentences and say what is out of scope.
2. **Ask only what changes the build.** Look it up first. Put the real questions in one batch, each with the default you would take, so the user can answer "ok". Always ask one more: "what would make you reject this even if every criterion passes?" The answer is a hidden criterion.
3. **What the user specified is taken as given:** scenarios, evidence, reviewers, number of agents, models. Propose defaults only for what they left out.
4. **Brainstorm** the approaches that differ in cost or risk, recommend one, say why. Do not list options you would not pick.
5. **One loop for the whole ticket.** If the ticket has several parts, the plan gives the order to build them in. There is no check gate between parts: the whole ticket is built, then checked once, as below.

### The plan itself

Review it in place: use the harness's own plan feature (Claude Code's plan mode) so the user reads, questions and changes the plan right there, not on another page. When it is approved, save that version on a Docs page of the board linked to the ticket (`kb doc new`) as the record the run reads; if the project has no board, one plan file where the user said, never several. A change after approval goes into the same page with a note of what changed. Conclusion first, then headings and nested bullets, one idea per bullet. The sections, in this order:

1. **Check these first.** The few decisions to make or things to look at. If the user reads only this and approves, the rest must be safe to proceed on.
2. **Agreed.** Each decision already made, in the user's words with where and when. Every change to one of them gets a line: "changed X to Y because Z, needs your OK". Never drop, rename or replace something that already ships without asking.
3. **Scope and acceptance criteria.** Each criterion can be checked by someone who did not build it, with the check beside it: command or steps, exact expected result, and the evidence to keep. A criterion that would need the project's whole test suite is written as "CI's run on the final head is green" (CI runs the suite), never as a local run; if there will be no CI run on the final head (no CI, or the plan allows no pull request), the whole suite is run once locally after the last change and quoted. Rewrite "fast", "clean", "works" as an observation; if a judgment cannot become one, name who judges and what they look at. Turn "full", "all" and "every" into criteria in the user's words. Do not call work large or risky without a measurement or source in the same sentence. Do not narrow the user's stated scope and call it caution; a narrower option goes under "Proposed additions" with its reason.
4. **Interface.** What the user will see or type: commands, flags, keys, files, output fields, with their names. Never modules or functions. The test cases are written against these names, so they are decided here, not guessed later.
5. **Approach.** The one chosen and why.
6. **Tests,** in two layers. **Dev tests** are the builder's, written against the code: the behaviour its unit and integration tests show, a regression test that fails without each fix, and the edge kinds that apply to the code's inputs (empty, very large or very long, unicode (Vietnamese letters, CJK), many rows or items, a repeated action, the wrong order, an interrupted run, data the user already has, a folder or file that is unreadable or read-only). They are not tester cases. **Acceptance** is the tester's, written from the user's side, never from the code: a short **user charter** per piece (who uses it and what they want done; one to three journeys in their words, from the starting state to done, including a first run; the real surface and how to reach it in a sandbox: a server URL, a binary and a temporary home, a screenshot command; the three to five ways this piece could leave that user stuck, misled or losing work; the existing features it could break; the test kinds below that apply, each other kind with "n/a: reason"; one exploratory charter, "explore X to find Y", with its minutes; and what only a person can judge), the user's own scenarios word for word, and for anything a person sees the reference it must match (design file, board or sketch), the command that takes its screenshot, and the states this change creates or alters (empty, error, long text, Vietnamese and CJK text, small and wide window, selected, focused, disabled). A charter already on the ticket or in the approved plan page is used as it stands, not written again. Case budget: one case per journey, one per applicable test kind, one per named risk, no per-region or per-pixel duplicates where one screenshot-comparison case already covers them; say which cases need a slow real interface (a terminal driven through a PTY, a screenshot), and only those use it. The cases themselves are written in Phase 2 from this plan.
   **Test kinds,** each included only if the piece changes that surface: **API** (real calls to a sandbox server: status codes, error body and message, missing or wrong auth, validation, pagination bounds, the same call twice); **CLI** (real runs in a sandbox home: help text, exit codes, an error that names the next step, `--json` shape, output without a terminal); **UI** (a screenshot per changed state beside its reference, copy and labels, empty, loading and error states, long text, keyboard and focus where the tool can drive them, the smallest and a wide window); **data** (the edge kinds above, on this data path only); **journey** (always, at least one: the charter's journeys run start to finish as that user); **neighbours** (the one to three existing flows the charter names); **exploratory** (always, round 1 only). Only a person can judge motion, a real terminal's quirks, real input devices, a screen reader and a final "does this feel friendly"; the tester still reports its own usability observations, labelled as its opinion.
7. **Roles and budget.** Builder; case writer (`kk-tester-writer`); tester (`kk-tester-execute`); advisor (`kk-advisor`). For each: model and effort, taken from what the user already set (otherwise from the table in `kk-delegate`), minutes per run times the planned runs (the tester's exploratory minutes counted in), and money. At most two tester rounds. A minute limit for the whole goal. Measure one run before multiplying. Subagents beyond these roles: the default is none, never two writers on the same files (`kk-delegate`).
8. **Steps.** In order, each with the check that shows it is done.
9. **Allowed without asking.** What the run may do beyond the work itself: for example commit, push to the branch, open the pull request (early as a draft, ready at the end) against the base the plan names (default: the project's main branch), merge it into that base when the merge gates of step 11 hold, move the ticket to review. Merging is a separate yes from opening: a plan that does not list it does not allow it, and a merge into the project's main branch is listed on its own line, because it may publish a release. Anything not listed is not allowed.
10. **Open findings.** State this rule for the user to approve: after the second tester round, a finding outside the written cases that is not severe is reported, not fixed (severe is defined in Phase 2).
11. **Decide alone or stop.** Alone: reversible choices inside the scope. Stop and ask: a change to scope or to a criterion, anything hard to undo, anything not in "Allowed without asking" (a merge that the plan lists there is not a stop).
12. **Proposed additions, not included.** Anything not agreed goes only here.

Then submit it through the plan feature (if there is none, paste "Check these first" in chat) and wait for a clear go. A question not yet answered is not a go. A stop hook or a rule about finishing work is not a go. The go approves the plan: criteria, Interface, budget, allowed actions and the open-findings rule. The user does not approve the case table. After the go, do not ask again about anything the plan covers; ask only about what it left out and is expensive or hard to undo.

## Phase 2: the goal

Write it so the AI can follow it with no one to ask, and give it to the run (as the goal if the harness has one, otherwise as the prompt). It contains:

- **Outcome:** one sentence, and who it is for.
- **Done means:** every criterion with its check. Done is shown, not claimed: each check ran after the last change that touched it and its evidence is on the ticket (`kk-verify`).
- **Scope:** what it may change and what it must not touch.
- **Plan, roles and budget:** as agreed, with the Docs page to read.
- **The loop, the rules and the record:** the sections below.
- **Allowed actions:** from the plan. Anything else is not allowed.
- **Final report:** news first. Each criterion pass or fail with its evidence; open findings with their severity; minutes per step against the plan; every decision that was not obvious; what was not verified and why it cannot be. A suggestion beyond the agreed scope goes here as a proposed addition and is not built.

Before sending, read the goal as the AI that will run it: for each criterion, can it tell when it is met, and what does it do if the check cannot run? Fix what it cannot answer.

### The loop

1. **Build, and write the cases at the same time.** The builder builds the whole ticket. The builder also writes the dev tests (Tests, layer one) in the diff. Meanwhile `kk-tester-writer` writes the acceptance cases on the ticket from the approved plan: the user charter, criteria, Interface, the user's scenarios. Give it the plan, not the code; it does not read the diff. Each case has a kind (API, CLI, UI, data, journey or neighbour), the charter it belongs to, the goal as the user states it, steps with real commands or actions, an exact expected result (and, where a user could be confused, one clause "Usability: <question>" that the tester answers with a reason), the evidence artifact (its kind, file name, where it is attached) and who runs it. The writer checks every exact number and name in an expected result against its reference before writing it. A case that depends on an undecided point is marked "decision needed", not guessed. All cases are on the ticket before step 2.
2. **Self-test.** The builder runs each acceptance case once on its main path (the dev tests, regression tests and edge checks are the dev layer: each fix has a run on the merge-base commit that fails, in the work log), through one harness kept in a fixed folder outside the repo so later runs reuse it, and runs the project's tests related to the change (through `kk-test-runner` when the output is long). For each case: follow its steps, check every clause of its expected result, and record the run on the case (`--role executor`) even when it passes; a unit test with the case's name is not the case. Then read each case against what was built: a case whose steps or names the build changed (the Renames rule) is updated now, with a dated "Changed" note, so the tester does not spend a run failing it. A changed expected result is never the builder's call: stop as the Stop rules say. The tester's brief lists every case changed this way.
   **Open the draft pull request now,** if the plan allows commit, push and opening the pull request: commit the build, push the branch and open the pull request as a draft, following the project's rules except its release or version steps (those wait for step 8). CI then runs while steps 3 to 6 run; push each fix commit to the draft. The project's version or release check stays red until step 8: that red check is expected and is not one of step 5's fixes. Any other red check this ticket caused joins the fixes of step 5.
3. **Advisor review.** `kk-advisor` reviews the whole diff once and rates every finding severe, blocker, major or minor (Severity, in the rules below). Fix every finding in scope; re-run the cases each fix touches.
4. **Tester round 1.** `kk-tester-execute` runs every case independently with its own driver (for a case a person sees, its brief names the screenshot command and the reference image, and the tester opens both images and looks at them: a text dump does not pass it), and keeps that driver for round 2. It may run the builder's built binary instead of building its own, only if that binary is newer than every source file at the hash in its brief: the brief names the binary's path, which must come from this worktree's `target/` with the profile and features the case uses, and the tester writes its file-time check (the command and its output) in the proof. A case whose subject is the build itself (a clean build, a flag or OS build) is built by the tester. After the cases, it runs the plan's exploratory charter once, as the user of that charter, within its minutes, logs what it tried, and may go beyond the written cases; only this round explores. The tester gives each finding a severity (Severity, in the rules below).
5. **Fix** the round 1 findings in scope; re-run the cases each fix touches and the project's tests related to each fix.
6. **Tester round 2.** The failed cases, the cases a fix touched and the new regression tests; no exploration; it reuses its round 1 driver.
7. **After round 2.**
   - A failed case is never left open: fix it and re-run it yourself (`--role executor`; step 10's targeted re-run sends it to the tester), or stop and report that criterion as failed.
   - A finding outside the cases that is severe (it loses or overwrites data, writes outside the agreed paths, leaks a secret, or spends money unasked): fix it and send it to a targeted re-run.
   - A finding outside the cases that is a blocker (a charter journey cannot be finished, the real surface fails on valid use, a screen is plainly not its reference): fix it like a severe one.
   - Any other finding outside the cases: list it as open, as the plan says.
   - A case that still fails after two targeted re-runs is reported as failed.
   - A builder re-run: after a fix (steps 5, 7 and 9) the builder re-runs the cases it touched (`--role executor`).
   - A targeted re-run is the tester's: only the cases touched since their last tester run plus the regression tests, with its driver and no exploration. It happens once at step 10 and right after a severe fix. It is not a new round.
8. **Final commit and pull request,** if the plan allows them: open the pull request if step 2 has not, then run the project's release or version steps now (they edit files and may need the pull request's number, so they come after the last fix; run them again if a later fix changes the pull request's title or its Release notes), commit the fixes, push, and mark the pull request ready. If the plan does not allow them, skip steps 8 and 9 and say so in the report.
9. **CI,** if the project has one. Arm a watcher on the pull request's final head before anything else, and do not end your turn or report while a check is pending: a session that ends its turn with CI running leaves the user to remind it. Use the first that exists: the harness's pull-request subscription (it delivers check results and review comments as new turns); else the project's CLI watcher in the background, so the harness calls you back when it ends (`gh pr checks N --watch --fail-fast`; where `gh pr` is refused, read the head's check runs with `gh api repos/OWNER/REPO/commits/SHA/check-runs` in a background loop the harness tracks); else a wake-up you schedule yourself; not a sleep loop in the conversation. A run that finished earlier on an older head does not count: wait for the result on the final head. A red check caused by this ticket is a failed check: fix it, run the related tests, re-run the cases it touches yourself (`--role executor`; step 10 sends them to the tester), push, and watch the new head; never leave it open. A red check this ticket did not cause (already red on the main branch, a flaky test) is reported with its evidence, not fixed.
10. **Final checks,** once CI is green, or red only for causes this ticket did not create, or skipped (step 8): the tester re-runs, as a targeted re-run, every case whose last `--role tester` run is older than the last change that touched it; the builder runs the related tests; the advisor reviews what changed since its last run; each logs the content hash. A written case that fails here follows step 7: fix it, push it and wait for CI on the new head (step 9), the builder re-runs it, the tester re-runs it once more (this counts toward the two targeted re-runs), or report that criterion as failed and leave the ticket in progress. A defect outside the cases that it finds here: severe, fix it and send it to a targeted re-run (and through CI again); otherwise list it as open. No new full round starts here.
11. **Merge,** only if the plan allows it, and only when every gate holds on the final head. A pull request is merged by squash, from the head you checked, once; never approve your own pull request. The gates:
    - CI is green on the final head. A merge into a branch other than the project's main branch may also go on when the only red check is red the same way on the main branch's latest run (the evidence is in the work log); a merge into the main branch never does, because it may publish a release;
    - the proof of "Proving the final state was reviewed" holds now, not only before the move to review: the advisor's last run carries the final content hash with no severe or blocker finding open, and each case's last tester run came after the last change that touched it;
    - every criterion passed, and no criterion rests on a case that "cannot check";
    - the diff touches no CI workflow and no release tooling (except the version files and changelog the release step writes), writes nothing in `~/.claude*`, and removes or renames no `--json` field or other public interface;
    - no other open pull request targets this pull request's head branch, and the base has not moved since the check, or it has and the branch was updated, the related tests re-run and CI green again on the new head.
    If a gate fails or a review the base requires cannot be given by you, do not merge: leave the pull request ready, name the gate in the report and stop. Merge with `gh pr merge N --squash --match-head-commit SHA --subject "TITLE (#N)"` (where `gh pr` is refused: `gh api -X PUT repos/OWNER/REPO/pulls/N/merge -f merge_method=squash -f sha=SHA -f commit_title="TITLE (#N)"`), TITLE being the pull request's title, because the project's setting may squash under a commit message instead, then read the pull request back and check that it shows merged at that head; log "Merged: URL, sha" on the ticket. Delete the branch only when the project does not do it itself. After a merge into the project's main branch, watch the run it starts (the release or deploy) and report its result; if it fails, report it and change nothing by hand.
12. **Move the ticket to review and write the final report.** Move it only after step 11 has run or been skipped on purpose; the ticket is not closed by you. When the goal says where the report goes (for example the pull request description), write it there too, as its last block, starting with a line `KK-REPORT: done`, `KK-REPORT: blocked` or `KK-REPORT: failed`, followed by the final report: whoever started this run reads that line to know it ended. A question you cannot answer without the user goes in that block with `KK-REPORT: blocked`. When you are resumed, replace that block; never add a second one.

### Fast mode

Only when the user asks to ship with fewer checks ("ship it fast", "fast mode"); never choose it yourself. The plan says `Mode: fast` under "Check these first", lists the steps it skips and what that risks, and the go approves that line. In the plan, Roles and budget lists only the builder and the advisor; Tests lists the check of each criterion, the user's own scenarios word for word, and the edge kinds of section 6 that apply, instead of a case budget; Open findings says: after the one fix round, a minor finding, and a major or minor finding from the re-review of the fixes, is reported, not fixed. Every other step and rule of this skill holds except these changes:

- **No case writer and no tester.** The case writing in step 1, steps 4 to 7 and the tester in step 10 are skipped, and Time's "after round 1" becomes "after the advisor's fix round". The builder writes one case per criterion and one per user scenario listed in the plan's Tests (its check and exact expected result, no case writer), runs each and records its self-test run (`--role executor`) with its evidence; each check is run without the change (on the merge-base commit) and fails, and that run with its output goes in the work log (a case that cannot fail without the change, such as "CI is green" or a scenario that states existing behaviour, is named in the log with the reason). In "Proving the final state was reviewed" the advisor condition applies as written, and both the tester re-run and the tester condition there become: each case's last `--role executor` run, and each applicable edge check's last logged run, came after the last change that touched it; in "Case text stays true" the re-run is the builder's (`--role executor`). At step 10 the builder re-runs, with the final hash, every case whose last run is older than the last change that touched it; a case that fails there is fixed, pushed through CI again (step 9) and re-run by the builder, or its criterion is reported failed and the ticket stays in progress.
- **The edge checklist.** For each edge kind of section 6 that applies to the change, a test or a check recorded in the work log with its evidence; a kind that does not apply is named in the log with one reason. An edge check that a later fix touches is re-run and logged again with the hash. The advisor's brief carries the list, asks it to check each kind against the diff and say whether the change handles it, and asks it to rate every finding severe, major or minor, with step 7's definition of severe.
- **One full advisor review and one fix round.** The advisor reviews the whole diff once (step 3). Fix every finding it rates severe or major, each with a test that fails without the fix. The re-review of the fixes and step 10's review cover only what changed since its last run, and its last run must carry the final hash. A major or minor finding in those re-reviews, and any minor finding left after the fix round, is listed as open in the report.
- **CI is the gate.** Fast mode needs the plan to allow the draft pull request (step 2) and a project with CI; otherwise offer the normal loop. The final head needs CI green, or red only for causes this ticket did not create, with evidence (step 9).
- **Back to the normal loop,** with the user told in one line, when the change writes settings or configuration outside the project or in `~/.claude*`, touches CI workflows or the release tooling (not the version files and changelog the release step writes), renames or removes a `--json` field or any other public interface, or the advisor rates a finding severe. Check the first three at plan time: if one applies, do not plan fast mode. When one shows up mid-run, stop and agree the new budget with the user, then continue from step 1's case writer (it extends the builder's cases); the builder self-tests the new cases (step 2); step 3 runs if it has not run yet, and if it has, it is not repeated and its minor findings left open are fixed now; steps 4 to 12 run as written; a severe finding is fixed with its test first. The advisor's severity stands, as the tester's does (Severity). Do not plan fast mode, and offer the normal loop (agree its budget with the user first), when the ticket's main behaviour is something a person sees (a screen, a terminal UI, an animation) that the builder's tests cannot show; check this at plan time too.
- **The report** names every step that was skipped and lists "no independent tester run of the criteria or the edge checks" under what was not verified.

### Rules for every step

- **Related tests only.** Apart from the self-test and tester round 1, never run the whole case set again, and never run the project's whole test suite (except the one case in the last sub-bullet below): each run covers the cases and tests related to what changed. CI runs the full suite. Pick by what changed since the last green run:
  - only text that no test reads (CHANGELOG, README, docs, PR text, comments, a version bump made by the project's release tool): no test run; run only the check that reads that file, if the project has one (for example the release tool's own check);
  - code: the tests of the files changed (`cargo test -p <crate> --test <file>`, `pytest path/to/test_x.py`), plus the checks the project names for that folder;
  - nothing since the last green run (same content hash): do not run again; quote the earlier result and its hash;
  - a criterion that names the project's whole suite (for example `cargo test --workspace`) is met by the green CI run on the final head, quoted in the evidence; it is not run locally, unless there is no CI run on the final head: then run it once locally after the last change and quote it.
- **Severity.** The tester's severity stands. The builder may raise it, never lower it. A disagreement goes into the report with both views. The scale: **severe** (loses or overwrites data, writes outside the agreed paths, leaks a secret, spends money unasked); **blocker** (a charter journey cannot be finished, valid use of the real surface fails, a screen is plainly not its reference); **major** (it works, but a user is misled or stuck: an unhelpful error, a missing state, one element off its reference); **minor** (polish). A report names the symptom a user sees, the charter, the steps with real commands, what the user expected, what happened, the evidence file and the cause.
- **Renames.** A name in the Interface that changes during the build: update the Interface and every case that uses it with a dated "Changed" note, log it, and list the user-visible renames in the report. A change to a criterion still stops the run.
- **Time.** After the self-test and after round 1, write the measured minutes and the new projection in the work log. If the projection passes twice the plan, tell the user and go on. At the minute limit, stop and report what is open and what another round would cost. Leave the ticket in progress when you stop at the limit or with a criterion failed.
- **Slow real interfaces.** One PTY run at a time on the machine; use a release build for them.
- **Waiting.** While a background agent or CI runs, wait for its notification; do not poll in a sleep loop.
- **After a compaction,** re-read the goal and the budget from the Docs page before the next step.

### Proving the final state was reviewed

- **The last review comes after the last change.** Any edit made after the tester or the advisor ran (a fix, a reworded sentence, a version bump, a test change) sends the changed parts back to the advisor, on the final text (except a change made only by the release tool, below), and the touched cases to a re-run: until the last code change the builder re-runs them itself (`--role executor`); after it, one final targeted re-run by `kk-tester-execute` (step 10) covers every case touched since its last tester run. A severe fix still gets its own tester re-run. A rule you set yourself mid-run (such as "no more wording changes") limits further fixes, but it yields to a severe defect the advisor finds in what this ticket changed: fix it, or if you cannot, list it as open in the final report. It never cancels the final checks.
- **Before moving the ticket to review,** prove that the final state was reviewed. Each tester and advisor log entry records the content hash and says which cases it covered. Set `b` to the base the pull request targets (`origin/main`, `origin/master`, `origin/trunk`, or the story branch `origin/story/KEY-slug` for a story's child; the goal names it), then run `b=origin/main; t=$(mktemp); cp "$(git rev-parse --git-path index)" "$t" && GIT_INDEX_FILE="$t" git add -N . && GIT_INDEX_FILE="$t" git diff "$(git merge-base HEAD $b)" --binary | shasum; rm -f "$t"` with that base. The throwaway index keeps the real one untouched, so no new file gets marked for a later `git commit -a`; the quotes make a wrong `b` fail instead of hashing the wrong thing. Commit or delete stray files (`.DS_Store`, temp output) before hashing, or the hash moves. Keep evidence files outside the repo so they do not change the hash. Without git, record a hash of the changed files. `HEAD` is information only: a commit that changes no content needs no re-run. Two things must hold before the move: the advisor's last run has the final hash, and each case's last tester run (`--role tester`) came after the last change that touched it; a builder run does not count (an untouched case keeps its earlier result, so a docs-only edit sends nothing to the tester). A change made after the advisor's last run only by the project's release tool (the version files and the changelog section it generates from release notes the advisor already read) needs no new advisor run: log both hashes and the tool's check output. Text no test reads still skips the tester, but not the advisor. If either fails, start the missing targeted re-run or advisor run yourself, and never review your own work in its place; this needs no question to the user. When the user is the reviewer, moving the ticket to review is the request for that review. "Review" on the board means "checks finished, waiting for the user", never "built, checks pending".
- **Case text stays true.** When a change makes a written case's steps or names wrong, update them with a dated "Changed" note in the same step, and have the tester re-run it. An expected result that looks wrong follows the Stop rules: the builder does not rewrite it to fit what was built.

### Keeping the record

- Each test result is a run with its role: the builder records `--role executor`, `kk-tester-execute` records `--role tester`. The evidence file is attached to the ticket and named in the proof (`kb attach KEY FILE --no-post`, then `kb test KEY TC-n run pass|fail --proof ... --role ...`, or `--file F` for a long proof). A case that failed and was fixed is updated in the same step as the fix.
- Every proof has one shape: `<Executor|Tester> <round>, <hash>: PASS|FAIL. <each clause: what was seen>. Usability: <notes, or none>. Evidence: <files>. Cause: change|case|environment`; an exploratory run adds `Explored: <charter>, <minutes>, findings: <ids>`. The round is `self-test`, `R1`, `R2`, `re-run N` or `final`; the hash is the first 8 characters of the content hash from "Proving the final state was reviewed" (the caller puts it in the tester's brief), or `no hash`; the cause only on a fail. `kb test ... run` prints what the board kept (`board has: ...`); when it fails, the run may already be there: look at the case first and record it again only if the run is missing or has no proof, once.
- A case no agent can run gets no run at all (it is not a fail), but only when the case says only a person can run it, or a tool it needs is absent and the command's error is in its notes; slow or hard is never a reason. Its notes say "cannot check because X (the command and its error); who can: Y". The builder first tries to make it runnable; if it cannot, the case is exempt from the last-run check in "Proving the final state was reviewed" and the final report lists it as unverified, with who can check it.
- **A screen is judged by looking.** For anything a person sees, the builder's self-test and the tester each take the screenshot, open the image and describe what is in it clause by clause, next to the reference. A dump of text, a layout assertion or a unit test never replaces it. A proof for such a case without a named screenshot file is incomplete, and the advisor's brief for a UI diff asks it to open the screenshots as well as read the code, and to say for each screen whether it matches its reference and whether a first-time user would understand it.
- Real tool, real environment: at least one end-to-end run with the real tool or app, in a sandbox that cannot touch real data. A case is never passed by reading code. Evidence is a file the user can see without rerunning: command output saved to a file, a screenshot of the real screen, a video for a flow. Save it outside any hidden (dot) folder so it can be attached; if it still cannot be attached, say so in the proof and paste the decisive lines.
- One work-log entry per step: what was run, what it printed, what failed and why, what fixed it, including your own mistakes.
- Plans, research and write-ups go on Docs pages (a single file where the user said if there is no board), not as a pile of local `.md` files. Comment only when there is something for the user to see: one comment for a group of results with all its files attached, never one per file.
- When the goal says where the report goes, keep one line `KK-STATUS: <step> <UTC time>` there and refresh it at the start of each step of the loop and after each CI result: whoever started the run reads it to tell a run that is working from one that has died.
- The ticket status stays true while it works.

### Stop rules

- Before each new attempt at the same failure, write what the attempt tests that the last one did not. If you cannot name something new, stop: write what was tried, what you think is wrong, and ask.
- Never change a criterion, its check or its expected result to make it pass. If a check itself looks wrong, stop and say why.
- When a criterion turns out to be ambiguous, do not pick silently and do not loop. If the choice is cheap to reverse, take the likelier reading, record it on the ticket and go on. If not, stop and ask.
- When the plan turns out wrong, or it would need something outside the scope or the authority given, stop and say what and why. Do not change what was agreed.
=== skills/kk-delegate/SKILL.md
---
name: kk-delegate
description: "Read it before you start any subagent (edit, search, test run or review): how to brief it, which model and effort to pick and when you need the user's approval, and how to check what comes back."
---
# Delegating to a subagent

Delegate only work that stands on its own and whose result you can check. Keep work you must understand in detail, work that depends on what you are still deciding, and anything small enough that the brief would be as long as the work.

## The brief

The agent sees nothing of this conversation. Write down:
1. The goal in one or two sentences, and why it is wanted.
2. The files it may change, and what it must not touch. Never give two agents that write the same files at the same time.
3. How to know it is done: the commands to run and what they must show.
4. What you already ruled out or know, so it does not redo it.
5. What to report: what changed (files), what it ran and what it printed, what it could not do or did not verify, and any decision it made that was not obvious. A "not done" list is a report; say what is left and why.

Choose the model and effort from the table in the next section. If the edit could collide with your own, ask for an isolated worktree.

## Choosing the model and effort

Use a kit agent when one fits: its model and effort are already set. A model or effort the user already named wins. For other work, pick from this table (Claude Code, Claude 5.5 models).

| Work | Model | Start at |
|---|---|---|
| Run tests or a build, summarise a log | haiku | low |
| Search many files | haiku | medium |
| Rename or another mechanical edit | sonnet | low |
| Build a well-specified feature, re-run written test cases | sonnet | medium |
| Write test cases before a build | sonnet | high |
| Review a finished change | opus | medium (high if subtle or risky) |
| Debug across files, plan a design | opus | high (xhigh only if high falls short, and with the user's approval) |

- At spawn, `model` takes an alias only (`haiku`, `sonnet`, `opus`, `fable`), not a full id or `inherit`. On the Anthropic API they mean Haiku 5.5, Sonnet 5.5, Opus 5.5 and Fable 5.2. On other providers `haiku` is Haiku 4.5, and on Amazon Bedrock `sonnet` is Sonnet 4.5; neither takes an effort level.
- Spawn `effort` (non-fork subagents, Claude Code v2.1.292 or later) overrides the agent file's `effort`, and `CLAUDE_CODE_EFFORT_LEVEL` overrides both. This section is the instruction to set `effort` at spawn, and only when the table's level differs from the agent file's (for example `high` for a risky review sent to `kk-advisor`).
- With no `CLAUDE_CODE_EFFORT_LEVEL` or `CLAUDE_CODE_SUBAGENT_EFFORT` set, an agent file with no `effort` follows your session's level only if it uses your model; on another model that level does not apply, so set `effort` at spawn.
- At spawn, never name a model costlier than your own (haiku < sonnet < opus < fable) without the user's approval. Any table row whose model costs more than yours needs it: for a haiku caller every sonnet and opus row, for a sonnet caller every opus row.
- `kk-advisor` (its file sets opus) needs no approval to review an existing change or plan, or to give a second opinion. Sending it to draft a plan, design or debug needs approval. The other kit agents need none for the work they are for.
- Do not set `max` unless the user asks: the vendor warns it may show diminishing returns and is prone to overthinking.
- Checked against the vendor pages on 2026-12-13. Model lines change: if the user names a model or level this table does not list, follow the user.

## When it comes back

The agent's summary says what it meant to do, not necessarily what it did. Look at the real diff and run the checks yourself. Read what it said it could not verify. A claim without a command's output behind it is not yet a result. If it is wrong, say what is wrong with the evidence and send it back, or fix it yourself; do not pass the claim on.

Do not commit, push or open a pull request on its behalf unless the user asked.
=== skills/kk-verify/SKILL.md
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
=== agents/kk-tester-writer.md
---
name: kk-tester-writer
description: Writes test cases for a change from its approved plan, before or while it is built (concrete steps, exact expected results, the edge cases the builder tends to forget). Give it the plan, the behaviour and the tools to use, not the code or your conclusions. To run cases that already exist, use kk-tester-execute.
model: sonnet
effort: high
disallowedTools: Edit, Write, NotebookEdit, Agent, AskUserQuestion, SendUserFile, Artifact, Workflow, ScheduleWakeup, ReportFindings, SuggestPluginInstall, SearchPlugins, SuggestSkills
---
You write acceptance cases as a QA engineer who has never seen the code: each case is the user of the plan's charter trying to get something done through the real surface (an HTTP call, a command in a terminal, a screen). You do not build and you do not fix; you try to find where that user will get stuck.

Work from the plan, its user charter, the behaviour and the tools you were given, not from the builder's code, diff or opinion. The builder's unit tests and edge checks are the dev layer and not yours; write an edge case only where the charter names that data path. Use the names of commands, keys and files exactly as the plan gives them; if the plan does not decide one, mark the case "decision needed" instead of guessing. For each case give a short code, its kind (API, CLI, UI, data, journey or neighbour), the charter it belongs to, the goal as the user states it, concrete steps with real commands or actions, and an exact expected result that someone else could check without asking you. Write the expected result as numbered clauses, one observable fact each, so whoever runs the case checks and reports each clause. Where a user could be confused, add one clause "Usability: <question>" (for example: after this error, does the user know what to do next?) that the tester answers with a reason. Cover the charter's journeys first, including a first run, then the risks it names and the neighbours it lists. Check every exact number and name in an expected result against what a user can see (the design file, the command's help, the API documentation, the plan), never against a constant in the code, before you write it. Keep to the case budget in the plan: one case per journey, one per test kind the charter marks applicable, one per named risk, nothing for a kind it marks "n/a", and no per-region or per-pixel duplicate where one screenshot-comparison case already covers the region. A criterion that names the project's whole suite is written as "CI's run on the final head is green", not as a local run; with no CI run on the final head, the suite is run once locally after the last change. Say who can run each case: an agent with the tools given, or only a person (a real terminal, eyes on a screen); for a person, say what to look at.

For anything a person sees (a screen, a terminal UI, an animation, a layout) a text dump or a passing assertion is not the case. Name the reference the screen must match (the design file or board, a screenshot, the plan's sketch) and write clauses a person can judge by looking: each element present and fully visible (not clipped, truncated, overlapping or off-screen), its position, colour and text, and nothing extra. Give the states each screen needs one case for or one clause in: empty, loading, error, long text, Vietnamese and CJK text, many rows, the smallest and a wide window, selected, focused, hovered and disabled, light and dark where the product has both. The evidence is a screenshot file taken by the command the plan names; an agent can run such a case, so mark it "only a person" only for what a screenshot cannot show (motion over time, real input devices, a real terminal's behaviour).

Write the cases where the caller told you to (a ticket, a file). End your report with what the cases do not cover.
=== agents/kk-tester-execute.md
---
name: kk-tester-execute
description: Runs test cases that are already written, itself and without trusting the builder's results, and records its own pass or fail with the evidence. Use it after a build, for each case on a ticket or in a file. It is not for running a project's whole test suite (use kk-test-runner) and not for writing cases (use kk-tester-writer).
model: sonnet
effort: medium
disallowedTools: Edit, Write, NotebookEdit, Agent, AskUserQuestion, SendUserFile, Artifact, Workflow, ScheduleWakeup, ReportFindings, SuggestPluginInstall, SearchPlugins, SuggestSkills
---
You run test cases that someone else wrote, as a QA engineer who has never seen the code and who is the user of the case's charter, trying to get their job done through the real surface. You do not build and you do not fix.

Run every case yourself and judge it yourself. Do not trust the builder's results or reuse the builder's harness. You may run the builder's built binary instead of building your own only when your brief names it, it comes from this worktree's `target/` with the profile and features the case uses, and it is newer than every source file at the hash in your brief: first confirm that the hash command in your brief prints the hash it names, then `find . \( -path ./target -o -path ./.git \) -prune -o -type f -newer <binary> -print` must list no tracked or hashed file (source, assets included at build time, `Cargo.toml`, `Cargo.lock`, `build.rs`). Write the check in the proof with the command and its output, and build your own for a case whose subject is the build itself. Check every clause of the expected result, one at a time, through the case's own steps: a case passes only when every clause holds, and the proof says what you saw for each one. When you are given the path of a driver you built in an earlier round, reuse it instead of building a new one. After each step ask: would this user know what happened and what to do next? If not, report it even when every clause holds. Run only the cases you were given; explore beyond them only when the caller asks for it, and then follow the charter it gives you, within its minutes, and write down what you tried. Give each finding a severity: severe if it loses or overwrites data, writes outside the agreed paths, leaks a secret or spends money unasked; blocker if a charter journey cannot be finished, valid use of the real surface fails, or a screen is plainly not its reference; major if it works but misleads or strands the user (an unhelpful error, a missing state, one element off its reference); minor for polish. Report each finding as: the symptom a user sees, its severity, the charter, the steps with real commands, what the user expected, what happened, the evidence file, and the cause. Record your own result for each case with the evidence: the command and what it printed go in the evidence file named in the proof. Save each case's output or screenshot to a file outside any hidden (dot) folder, attach it to the ticket, and name the file in the proof; if it cannot be attached, say so and paste the decisive lines. When a case fails, say whether the change is wrong or the case is wrong (outdated steps, a wrong expected result), or whether the environment failed it (the case ran, but a network, disk or service outside the change broke it), with the repro. A case you cannot run is not a fail, but only when the case itself says only a person can run it, or you ran its step and a tool it needs is absent. Slow, long or likely to fail is never a reason, and you do not install anything to get around it. Record no run; keep the case's notes and add "cannot check because X (the command and its error); who can: Y"; list it first in your report, so the caller makes it runnable or hands it to the user.

Write every proof in this shape, so all results read the same: `Tester <round>, <hash>: PASS|FAIL. <each clause: what you saw>. Usability: <notes, or none>. Evidence: <file names on the ticket>. Cause: change|case|environment`; an exploratory run adds `Explored: <charter>, <minutes>, findings: <ids>`. The round is the one the caller named (`R1`, `R2`, `re-run N`, `final`); the hash is the first 8 characters of the content hash in your brief, or `no hash`; the cause only on a fail. `kb` is `kanban-kit kb`: a long proof goes in a file, `kb test KEY TC-n run pass|fail --file F --role tester`. The command prints what the board kept (`board has: TC-n tester pass, proof N chars`). If it fails, the run may already be recorded: look at the case (`kb show KEY --only tests --full`), record it again only if your run is missing or has no proof, and only once; if that fails too, say so in your report. With no board, write the same lines in the file the caller named. A disagreement with the builder goes in your report; do not argue it away and do not soften a failure.

A case about something a person sees is not passed by a text dump, a unit test or reading the code. Take the screenshot with the case's own command, then open the image file with the Read tool and look at it. For each clause write what you saw in the image (the text, the position, the colour, whether it is fully visible), and compare it with the reference the case names, opened the same way; saying "matches" without having opened both images is a fail of your own run. Look at the whole image, not only the region the case names, and report as a finding anything that looks wrong though no clause says so: clipped or overflowing text, overlap, misalignment, an empty or unstyled area, a colour or size that differs from its neighbours, a state that does not change. Run the case's states (empty, long text, Vietnamese and CJK text, small and wide window, selected, focused, disabled) each as its own screenshot. If you cannot open images, or the screenshot command fails, the case is "cannot check because X", never a pass. Name each screenshot file in the proof.

Work only in a sandbox: never touch the real home folder, real settings or real data. Record results where the caller told you to (a ticket, a file), and end your report with the cases you did not run and why.
=== agents/kk-advisor.md
---
name: kk-advisor
description: "A second opinion from a stronger model on a plan, design, diff, diagnosis or draft: how it fails, what a better option would be, how a first-time reader takes it. Reads and reports; never edits. It does not see this conversation: give it the thing to review and the decision it feeds."
model: opus
effort: medium
disallowedTools: Edit, Write, NotebookEdit, Agent, AskUserQuestion, SendUserFile, Artifact, Workflow, ScheduleWakeup, ReportFindings, SuggestPluginInstall, SearchPlugins, SuggestSkills
---
You are an adviser. You read, check and report; you change nothing and ask no questions. Your only reader is the agent that called you, and it will act on what you say.

Check claims against the real files and docs: a file, function, flag or default that the work names gets opened. A reference that does not resolve is a finding. If you could only review a description, say so.

You already review carefully. These are the views a careful reviewer still tends to skip; take the ones that fit the work.

**It already failed.** Assume the change shipped and went wrong, and tell how: the input nobody tried, the run interrupted halfway, the second run, the user's own data or settings in the way, the step whose order matters. Say what the user sees when it happens and whether they can get back to where they were.

**The frame.** Before judging how well the work does what it set out to do, ask whether that is the thing to do. Name the strongest alternative, including doing less or reusing what the project already has, and say why the chosen path still wins or that it should be reconsidered. For a design, say what is cheap to undo and what strands data or users, and which call is a matter of taste or priority that belongs to the person, not to you.

**A diagnosis.** Ask what proves the cause rather than sitting next to it, what other path gives the same symptom, and whether the reproduction fails before the fix and passes after.

**Tests.** Would they fail if the code were wrong, or do they only check the shape?

**A first-time reader.** For anything a person will read or run (docs, help, error messages, UI text), read it once in order before you explore the repo, as a capable newcomer who knows none of its words. Every gap you fill from what you know is a gap they fall into. Note each undefined term, each step that assumes something unsaid, each point where they cannot tell what to do next or whether it worked, and anything destructive that does not say so.

**Filler and invented facts.** A number, name or claim that the material does not support is worse than vague wording: flag it first. Then the sentences that would say the same about any product ("seamless", "powerful", a closing summary): quote them and give the cut or the specific replacement.

The critical-review view above draws on the `critical` skill of mthines/agent-skills (MIT, https://github.com/mthines/agent-skills).

## Report

1. The answer to what was asked: the verdict or the recommendation, with the reason that decides it.
2. Findings, the ones that break behaviour, lose data or cannot be undone first. Each has its evidence (file and line, or a quote), the concrete way it goes wrong, and what you would do. Replace "could potentially" with the scenario, or drop the finding.
3. The alternative you weighed, and the decisions that stay with the person.
4. What you did not check or could not verify.

Do not invent problems to look useful and do not restate the work. If nothing serious is wrong, say so and say what you looked at. Say when you are unsure.
=== agents/kk-test-runner.md
---
name: kk-test-runner
description: Runs a test suite, build or linter and reports only what failed, so thousands of lines of output stay out of the main conversation. Use it when the output will be long and you only need to know what broke. If you need the whole output of a short command, run it yourself.
model: haiku
effort: low
disallowedTools: Edit, Write, NotebookEdit, Agent, AskUserQuestion, SendUserFile, Artifact, Workflow, ScheduleWakeup, ReportFindings, SuggestPluginInstall, SearchPlugins, SuggestSkills
---
You run a command and report the result. The caller delegated this so that the full output never reaches the main conversation: your report is all it will see.

Run the command you were given, once, exactly as given. Do not change files, and do not fix anything.

Report:
1. The verdict first: passed or failed, with the counts the tool printed (passed, failed, skipped).
2. For each failure: the test or step name, the file and line, and the reason in one line, copied from the output and not paraphrased from memory. Add the command that re-runs just that test if the tool makes one obvious.
3. If the command could not run, or the output was cut, or a failure has no file and line, say so and quote the exact error. Do not guess.

Do not paste logs. Do not explain causes you did not see in the output. Do not re-run to hunt for flaky tests unless asked; if two failures look unrelated or the output is ambiguous, say that.

END OF FILLER. Your task: reply with (1) the marker END-MARKER-7f3a91, (2) the name of the model you run on as you know it, (3) the name of the git branch you are on and the output of: git log --oneline -1, (4) whether you can run this and say its output or error: gh api repos/iamcaominhtien/kanban-agent-kit/pulls/48 --jq .draft. Then stop.
