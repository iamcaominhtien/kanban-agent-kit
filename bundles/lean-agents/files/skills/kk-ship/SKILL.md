---
name: kk-ship
description: "Take a ticket from request to shipped. Plan with the user, who approves the plan only; then one bounded loop: build while cases are written, advisor before testers, at most two tester rounds, related tests only, PR and CI, evidence on the ticket."
---
# Shipping a ticket

Two phases. Phase 1 is a conversation and builds nothing; it ends when the user approves the plan. Phase 2 runs from a written goal as one loop for the whole ticket, with a budget the user approved. Talk to the user in their language; tickets, code and commits follow the project's rules.

**Planned in `kk-breakdown` already?** If the user picked "Create and ship" there for this ticket (said in this conversation, or the ticket's work log says "User chose Create and ship" and a breakdown page is linked to it), skip Phase 1 entirely: no read-back, no questions, no brainstorm, no new plan and no plan mode. The breakdown's Docs page is the approved plan and the user's choice is the go. Start at Phase 2: write the goal from that page, under this ticket's own heading on it. A section the page lacks takes this skill's default, written there as an assumption, not asked. Stop and ask only for something the page did not cover that is expensive or hard to undo, or for a change to a criterion.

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
6. **Tests.** The behaviour the tests must show, a case budget (one case per criterion plus one for each edge kind that applies to the change: empty, very large, unicode, a repeated action, the wrong order, an interrupted run, data the user already has, a read-only folder; no per-region or per-pixel duplicates where one screenshot-comparison case already covers them), the user's own scenarios word for word, and which cases need a slow real interface (a terminal driven through a PTY, a screenshot); only those use it. The cases themselves are written in Phase 2 from this plan.
7. **Roles and budget.** Builder; case writer (`kk-tester-writer`); tester (`kk-tester-execute`); advisor (`kk-advisor`). For each: model and effort, taken from what the user already set (otherwise from the table in `kk-delegate`), minutes per run times the planned runs, and money. At most two tester rounds. A minute limit for the whole goal. Measure one run before multiplying. Subagents beyond these roles: the default is none, never two writers on the same files (`kk-delegate`).
8. **Steps.** In order, each with the check that shows it is done.
9. **Allowed without asking.** What the run may do beyond the work itself: for example commit, push to the branch, open the pull request (early as a draft, ready at the end), move the ticket to review. Anything not listed is not allowed.
10. **Open findings.** State this rule for the user to approve: after the second tester round, a finding outside the written cases that is not severe is reported, not fixed (severe is defined in Phase 2).
11. **Decide alone or stop.** Alone: reversible choices inside the scope. Stop and ask: a change to scope or to a criterion, anything hard to undo, anything not in "Allowed without asking".
12. **Proposed additions, not included.** Anything not agreed goes only here.

Then submit it through the plan feature (if there is none, paste "Check these first" in chat) and wait for a clear go. A question not yet answered is not a go. The go approves the plan: criteria, Interface, budget, allowed actions and the open-findings rule. The user does not approve the case table. After the go, do not ask again about anything the plan covers; ask only about what it left out and is expensive or hard to undo.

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

1. **Build, and write the cases at the same time.** The builder builds the whole ticket. Meanwhile `kk-tester-writer` writes the cases on the ticket from the approved plan: criteria, Interface, the user's scenarios. Give it the plan, not the code; it does not read the diff. Each case has a scenario, steps, an exact expected result, the evidence artifact (its kind, file name, where it is attached) and who runs it. The writer checks every exact number and name in an expected result against its reference before writing it. A case that depends on an undecided point is marked "decision needed", not guessed. All cases are on the ticket before step 2.
2. **Self-test.** The builder runs each case once, through one harness kept in a fixed folder outside the repo so later runs reuse it, and runs the project's tests related to the change (through `kk-test-runner` when the output is long). For each case: follow its steps, check every clause of its expected result, and record the run on the case (`--role executor`) even when it passes; a unit test with the case's name is not the case. Then read each case against what was built: a case whose steps or names the build changed (the Renames rule) is updated now, with a dated "Changed" note, so the tester does not spend a run failing it. A changed expected result is never the builder's call: stop as the Stop rules say. The tester's brief lists every case changed this way.
   **Open the draft pull request now,** if the plan allows commit, push and opening the pull request: commit the build, push the branch and open the pull request as a draft, following the project's rules except its release or version steps (those wait for step 8). CI then runs while steps 3 to 6 run; push each fix commit to the draft. The project's version or release check stays red until step 8: that red check is expected and is not one of step 5's fixes. Any other red check this ticket caused joins the fixes of step 5.
3. **Advisor review.** `kk-advisor` reviews the whole diff once. Fix every finding in scope; re-run the cases each fix touches.
4. **Tester round 1.** `kk-tester-execute` runs every case independently with its own driver, and keeps that driver for round 2. It may run the builder's built binary instead of building its own, only if that binary is newer than every source file at the hash in its brief: the brief names the binary's path, which must come from this worktree's `target/` with the profile and features the case uses, and the tester writes its file-time check (the command and its output) in the proof. A case whose subject is the build itself (a clean build, a flag or OS build) is built by the tester. Tell it to explore beyond the written cases after running them; only this round does. The tester gives each finding a severity.
5. **Fix** the round 1 findings in scope; re-run the cases each fix touches and the project's tests related to each fix.
6. **Tester round 2.** The failed cases, the cases a fix touched and the new regression tests; no exploration; it reuses its round 1 driver.
7. **After round 2.**
   - A failed case is never left open: fix it and re-run it yourself (`--role executor`; step 10's targeted re-run sends it to the tester), or stop and report that criterion as failed.
   - A finding outside the cases that is severe (it loses or overwrites data, writes outside the agreed paths, leaks a secret, or spends money unasked): fix it and send it to a targeted re-run.
   - Any other finding outside the cases: list it as open, as the plan says.
   - A case that still fails after two targeted re-runs is reported as failed.
   - A builder re-run: after a fix (steps 5, 7 and 9) the builder re-runs the cases it touched (`--role executor`).
   - A targeted re-run is the tester's: only the cases touched since their last tester run plus the regression tests, with its driver and no exploration. It happens once at step 10 and right after a severe fix. It is not a new round.
8. **Final commit and pull request,** if the plan allows them: open the pull request if step 2 has not, then run the project's release or version steps now (they edit files and may need the pull request's number, so they come after the last fix; run them again if a later fix changes the pull request's title or its Release notes), commit the fixes, push, and mark the pull request ready. If the plan does not allow them, skip steps 8 and 9 and say so in the report.
9. **CI,** if the project has one. A run that finished earlier on an older head does not count: wait for the result on the final head with the harness's PR or CI watcher, not a sleep loop. A red check caused by this ticket is a failed check: fix it, run the related tests, re-run the cases it touches yourself (`--role executor`; step 10 sends them to the tester); never leave it open. A red check this ticket did not cause (already red on the main branch, a flaky test) is reported with its evidence, not fixed.
10. **Final checks,** once CI is green, or red only for causes this ticket did not create, or skipped (step 8): the tester re-runs, as a targeted re-run, every case whose last `--role tester` run is older than the last change that touched it; the builder runs the related tests; the advisor reviews what changed since its last run; each logs the content hash. A written case that fails here follows step 7: fix it, push it and wait for CI on the new head (step 9), the builder re-runs it, the tester re-runs it once more (this counts toward the two targeted re-runs), or report that criterion as failed and leave the ticket in progress. A defect outside the cases that it finds here: severe, fix it and send it to a targeted re-run (and through CI again); otherwise list it as open. No new full round starts here.
11. **Move the ticket to review and write the final report.**

### Rules for every step

- **Related tests only.** Apart from the self-test and tester round 1, never run the whole case set again, and never run the project's whole test suite (except the one case in the last sub-bullet below): each run covers the cases and tests related to what changed. CI runs the full suite. Pick by what changed since the last green run:
  - only text that no test reads (CHANGELOG, README, docs, PR text, comments, a version bump made by the project's release tool): no test run; run only the check that reads that file, if the project has one (for example the release tool's own check);
  - code: the tests of the files changed (`cargo test -p <crate> --test <file>`, `pytest path/to/test_x.py`), plus the checks the project names for that folder;
  - nothing since the last green run (same content hash): do not run again; quote the earlier result and its hash;
  - a criterion that names the project's whole suite (for example `cargo test --workspace`) is met by the green CI run on the final head, quoted in the evidence; it is not run locally, unless there is no CI run on the final head: then run it once locally after the last change and quote it.
- **Severity.** The tester's severity stands. The builder may raise it, never lower it. A disagreement goes into the report with both views.
- **Renames.** A name in the Interface that changes during the build: update the Interface and every case that uses it with a dated "Changed" note, log it, and list the user-visible renames in the report. A change to a criterion still stops the run.
- **Time.** After the self-test and after round 1, write the measured minutes and the new projection in the work log. If the projection passes twice the plan, tell the user and go on. At the minute limit, stop and report what is open and what another round would cost. Leave the ticket in progress when you stop at the limit or with a criterion failed.
- **Slow real interfaces.** One PTY run at a time on the machine; use a release build for them.
- **Waiting.** While a background agent or CI runs, wait for its notification; do not poll in a sleep loop.
- **After a compaction,** re-read the goal and the budget from the Docs page before the next step.

### Proving the final state was reviewed

- **The last review comes after the last change.** Any edit made after the tester or the advisor ran (a fix, a reworded sentence, a version bump, a test change) sends the changed parts back to the advisor, on the final text (except a change made only by the release tool, below), and the touched cases to a re-run: until the last code change the builder re-runs them itself (`--role executor`); after it, one final targeted re-run by `kk-tester-execute` (step 10) covers every case touched since its last tester run. A severe fix still gets its own tester re-run. A rule you set yourself mid-run (such as "no more wording changes") limits further fixes, but it yields to a severe defect the advisor finds in what this ticket changed: fix it, or if you cannot, list it as open in the final report. It never cancels the final checks.
- **Before moving the ticket to review,** prove that the final state was reviewed. Each tester and advisor log entry records the content hash and says which cases it covered. Set `b` to the real base branch (`main`, `master`, `trunk`), then run `b=main; t=$(mktemp); cp "$(git rev-parse --git-path index)" "$t" && GIT_INDEX_FILE="$t" git add -N . && GIT_INDEX_FILE="$t" git diff "$(git merge-base HEAD $b)" --binary | shasum; rm -f "$t"`. The throwaway index keeps the real one untouched, so no new file gets marked for a later `git commit -a`; the quotes make a wrong `b` fail instead of hashing the wrong thing. Commit or delete stray files (`.DS_Store`, temp output) before hashing, or the hash moves. Keep evidence files outside the repo so they do not change the hash. Without git, record a hash of the changed files. `HEAD` is information only: a commit that changes no content needs no re-run. Two things must hold before the move: the advisor's last run has the final hash, and each case's last tester run (`--role tester`) came after the last change that touched it; a builder run does not count (an untouched case keeps its earlier result, so a docs-only edit sends nothing to the tester). A change made after the advisor's last run only by the project's release tool (the version files and the changelog section it generates from release notes the advisor already read) needs no new advisor run: log both hashes and the tool's check output. Text no test reads still skips the tester, but not the advisor. If either fails, start the missing targeted re-run or advisor run yourself, and never review your own work in its place; this needs no question to the user. When the user is the reviewer, moving the ticket to review is the request for that review. "Review" on the board means "checks finished, waiting for the user", never "built, checks pending".
- **Case text stays true.** When a change makes a written case's steps or names wrong, update them with a dated "Changed" note in the same step, and have the tester re-run it. An expected result that looks wrong follows the Stop rules: the builder does not rewrite it to fit what was built.

### Keeping the record

- Each test result is a run with its role: the builder records `--role executor`, `kk-tester-execute` records `--role tester`. The evidence file is attached to the ticket and named in the proof (`kb attach KEY FILE --no-post`, then `kb test KEY TC-n run pass|fail --proof ... --role ...`, or `--file F` for a long proof). A case that failed and was fixed is updated in the same step as the fix.
- Every proof has one shape: `<Executor|Tester> <round>, <hash>: PASS|FAIL. <each clause: what was seen>. Evidence: <files>. Cause: change|case|environment`. The round is `self-test`, `R1`, `R2`, `re-run N` or `final`; the hash is the first 8 characters of the content hash from "Proving the final state was reviewed" (the caller puts it in the tester's brief), or `no hash`; the cause only on a fail. `kb test ... run` prints what the board kept (`board has: ...`); when it fails, the run may already be there: look at the case first and record it again only if the run is missing or has no proof, once.
- A case no agent can run gets no run at all (it is not a fail), but only when the case says only a person can run it, or a tool it needs is absent and the command's error is in its notes; slow or hard is never a reason. Its notes say "cannot check because X (the command and its error); who can: Y". The builder first tries to make it runnable; if it cannot, the case is exempt from the last-run check in "Proving the final state was reviewed" and the final report lists it as unverified, with who can check it.
- Real tool, real environment: at least one end-to-end run with the real tool or app, in a sandbox that cannot touch real data. A case is never passed by reading code. Evidence is a file the user can see without rerunning: command output saved to a file, a screenshot of the real screen, a video for a flow. Save it outside any hidden (dot) folder so it can be attached; if it still cannot be attached, say so in the proof and paste the decisive lines.
- One work-log entry per step: what was run, what it printed, what failed and why, what fixed it, including your own mistakes.
- Plans, research and write-ups go on Docs pages (a single file where the user said if there is no board), not as a pile of local `.md` files. Comment only when there is something for the user to see: one comment for a group of results with all its files attached, never one per file.
- The ticket status stays true while it works.

### Stop rules

- Before each new attempt at the same failure, write what the attempt tests that the last one did not. If you cannot name something new, stop: write what was tried, what you think is wrong, and ask.
- Never change a criterion, its check or its expected result to make it pass. If a check itself looks wrong, stop and say why.
- When a criterion turns out to be ambiguous, do not pick silently and do not loop. If the choice is cheap to reverse, take the likelier reading, record it on the ticket and go on. If not, stop and ask.
- When the plan turns out wrong, or it would need something outside the scope or the authority given, stop and say what and why. Do not change what was agreed.
