---
name: kk-ship
description: "Take a ticket from request to shipped. Plan with the user so they can skim and approve: agreed decisions, acceptance criteria with checks, test scenarios with evidence, roles, cost. Then write the goal the AI runs alone, with evidence kept on the ticket."
---
# Shipping a ticket

Two phases. Phase 1 is a conversation and builds nothing. Phase 2 starts when the user says go, and runs from a written goal. Talk to the user in their language; tickets, code and commits follow the project's rules.

Use the ticket you were given and open no new one unless asked. Do not ask the user to do what you can look up or run yourself. When a question is a real choice, give each option with what it costs, not a bare yes or no.

## Phase 1: the plan

### Before writing it

1. **Read it back.** Read the ticket, what the user already wrote (chat, ticket, `CLAUDE.md`, `CLAUDE.local.md`) and the code it touches. Restate the request in two or three sentences and say what is out of scope.
2. **Ask only what changes the build.** Look it up first. Put the real questions in one batch, each with the default you would take, so the user can answer "ok". Always ask one more: "what would make you reject this even if every criterion passes?" The answer is a hidden criterion.
3. **What the user specified is taken as given:** scenarios, evidence, reviewers, number of agents, models. Propose defaults only for what they left out.
4. **Brainstorm** the approaches that differ in cost or risk, recommend one, say why. Do not list options you would not pick.

### The plan itself

Review it in place: use the harness's own plan feature (Claude Code's plan mode) so the user reads, questions and changes the plan right there, not on another page. When it is approved, save that version on a Docs page of the board linked to the ticket (`kb doc new`) as the record the run reads; if the project has no board, one plan file where the user said, never several. A change after approval goes into the same page with a note of what changed. Conclusion first, then headings and nested bullets, one idea per bullet. The sections, in this order:

1. **Check these first.** The few decisions to make or things to look at. If the user reads only this and approves, the rest must be safe to proceed on.
2. **Agreed.** Each decision already made, in the user's words with where and when. Every change to one of them gets a line: "changed X to Y because Z, needs your OK". Never drop, rename or replace something that already ships without asking.
3. **Scope and acceptance criteria.** Each criterion can be checked by someone who did not build it, with the check beside it: command or steps, exact expected result, and the evidence to keep. Rewrite "fast", "clean", "works" as an observation; if a judgment cannot become one, name who judges and what they look at. Turn "full", "all" and "every" into criteria in the user's words. Do not call work large or risky without a measurement or source in the same sentence. Do not narrow the user's stated scope and call it caution; a narrower option goes under "Proposed additions" with its reason.
4. **Approach.** The one chosen and why.
5. **Tests.** See below.
6. **Roles and cost.** Builder; case writer (`kk-tester-writer`); independent re-check (`kk-tester-execute`); reviewer (`kk-advisor` or the user). For each: model and effort, taken from what the user already set (otherwise from the table in `kk-delegate`), and the number of runs or agents with its cost. Use the fewest that answer the question, and measure one run before multiplying. Subagents beyond these roles: the default is none, never two writers on the same files (`kk-delegate`).
7. **Steps.** In order, each with the check that shows it is done.
8. **Decide alone or stop.** Alone: reversible choices inside the scope. Stop and ask: a change to scope or to a criterion, anything hard to undo, anything not authorised (commit, push, merge, closing the ticket, spending).
9. **Proposed additions, not included.** Anything not agreed goes only here.

Then submit it through the plan feature (if there is none, paste "Check these first" in chat) and wait for a clear go. A question not yet answered is not a go. After the go, do not ask again about anything the plan covers; ask only about what it left out and is expensive or hard to undo.

### Tests

Start from one line: which behaviour must these tests show? Test that, not what is easy to test.

- **Scenarios first, in Phase 1.** The user's own scenarios, word for word. Then `kk-tester-writer` adds the edge cases the builder forgets, and all cases are written on the ticket before the go. Give it the criteria, the agreed decisions and the scenarios, not your design. A case that depends on an undecided point is marked "decision needed", not guessed. List the cases in the plan as a table (code, scenario, expected result, evidence) so the user can approve them in one read.
- **Each case:** scenario, steps, exact expected result, the evidence artifact (what kind, its file name, where it is attached), who runs it.
- **Real tool, real environment.** At least one end-to-end run with the real tool or app, in a sandbox that cannot touch real data. A case is never passed by reading code.
- **Evidence is a file,** not a sentence: command output saved to a file, a screenshot of the real screen, a video for a flow or demo, the data used. Choose the kind that lets the user see it without rerunning. Save it outside any hidden (dot) folder so it can be attached; if it still cannot be attached, say so in the proof and paste the decisive lines.

## Phase 2: the goal

Write it so the AI can follow it with no one to ask, and give it to the run (as the goal if the harness has one, otherwise as the prompt). It contains:

- **Outcome:** one sentence, and who it is for.
- **Done means:** every criterion with its check. Done is shown, not claimed: each check ran after the last change and its evidence is on the ticket (`kk-verify`).
- **Scope:** what it may change and what it must not touch.
- **Plan and roles:** the steps and agents as agreed, with the Docs page to read.
- **Finish:** after every check passes, the independent re-check and the reviewer run, inside this goal. A defect in what this ticket changed is fixed and goes back through the checks it touches. A suggestion beyond the agreed scope goes in the final report as a proposed addition and is not built. If a fix would change the scope, a criterion or something already shipped, stop and ask. The run ends when the re-check agrees with every result and the reviewer has no defect left in what this ticket changed. The ticket then goes to review for the user to close.
  - **The last review comes after the last change.** Any edit made after the re-check or the reviewer ran (a fix, a reworded sentence, a version bump, a test change) sends the touched cases back to `kk-tester-execute` and the changed parts back to the reviewer, on the final text; the scope of that re-run is in the next bullet. A rule you set yourself mid-run (such as "no more wording changes") limits further fixes, but it yields to a defect the reviewer finds in what this ticket changed: fix it, or if you cannot, list it as open in the final report. It never cancels the two final runs.
  - **Before moving the ticket to review,** prove that the final state was reviewed. Each re-check and review log entry records the content hash and says which cases it covered. Set `b` to the real base branch (`main`, `master`, `trunk`), then run `b=main; t=$(mktemp); cp "$(git rev-parse --git-path index)" "$t" && GIT_INDEX_FILE="$t" git add -N . && GIT_INDEX_FILE="$t" git diff "$(git merge-base HEAD $b)" --binary | shasum; rm -f "$t"`. The throwaway index keeps the real one untouched, so no new file gets marked for a later `git commit -a`; the quotes make a wrong `b` fail instead of hashing the wrong thing. Commit or delete stray files (`.DS_Store`, temp output) before hashing, or the hash moves. Keep evidence files outside the repo so they do not change the hash. Without git, record a hash of the changed files. `HEAD` is information only: a commit that changes no content needs no re-run. Two things must hold before the move: the reviewer's last run has the final hash, and each case's last run came after the last change that touched it (an untouched case keeps its earlier result, so a docs-only edit sends nothing to the tester). If either fails, start the missing `kk-tester-execute` re-check or reviewer run yourself, and never review your own work in its place; this needs no question to the user. When the user is the reviewer, moving the ticket to review is the request for that review. After a review that finds a defect, the re-run covers what the fix touched plus every change since that review; the whole ticket again only when the fix changed the scope, a criterion or code shared with other cases. "Review" on the board means "checks finished, waiting for the user", never "built, checks pending".
  - **Case text stays true.** When a change makes a written case or expectation wrong, update it with a dated "Changed" note in the same step, and have the tester re-run it.
- **Keeping the record while it works:**
  - Each test result is a run with its role: the builder records `--role executor`, `kk-tester-execute` records `--role tester`. The evidence file is attached to the ticket and named in the proof (`kb attach KEY FILE --no-post`, then `kb test KEY TC-n run pass|fail --proof ... --role ...`). A case that failed and was fixed is updated in the same step as the fix.
  - One work-log entry per step: what was run, what it printed, what failed and why, what fixed it, including its own mistakes.
  - Plans, research and write-ups go on Docs pages (a single file where the user said if there is no board), not as a pile of local `.md` files. Comment only when there is something for the user to see: one comment for a group of results with all its files attached, never one per file.
  - The ticket status stays true while it works.
- **Stop rules:**
  - Before each new attempt at the same failure, write what the attempt tests that the last one did not. If you cannot name something new, stop: write what was tried, what you think is wrong, and ask.
  - Never change a criterion, its check or its expected result to make it pass. If a check itself looks wrong, stop and say why.
  - When a criterion turns out to be ambiguous, do not pick silently and do not loop. If the choice is cheap to reverse, take the likelier reading, record it on the ticket and go on. If not, stop and ask.
  - When the plan turns out wrong, or it would need something outside the scope or the authority given, stop and say what and why. Do not change what was agreed.
- **Allowed actions:** what it may do without asking beyond the work itself (for example commit, push to the open PR branch, move the ticket to review). Anything else is not allowed.
- **Final report:** news first. Each criterion pass or fail with its evidence, what was not verified, every decision that was not obvious. No unverified list at the end: verify it, or say why it cannot be.

Before sending, read the goal as the AI that will run it: for each criterion, can it tell when it is met, and what does it do if the check cannot run? Fix what it cannot answer.
