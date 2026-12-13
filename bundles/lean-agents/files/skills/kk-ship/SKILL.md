---
name: kk-ship
description: "Take a ticket from request to shipped. First plan with the user: requirements, acceptance criteria with their checks, tests and evidence, who builds and reviews, subagents. Then write the goal the AI runs alone. Use when the user hands you a ticket to ship."
---
# Shipping a ticket

Two phases. Phase 1 is a conversation and builds nothing. Phase 2 starts only when the user says go, and runs on its own from a written goal.

## Phase 1: plan with the user

Do these in order. Keep what is agreed on the ticket (description, criteria, test cases, a plan comment), not only in chat.

1. **Read it back.** Read the ticket and the code it touches. Restate the request in two or three sentences and say what is out of scope.
2. **Ask only what changes the build.** Look it up in the repo first. Put the real questions in one batch, each with the default you would take, so the user can answer "ok". Always ask one more: "what would make you reject this even if every criterion passes?" The answer is a hidden criterion. What the user already specified (scenarios, evidence, reviewers, number of subagents, models) is taken as given; propose defaults only for what they left out.
3. **Brainstorm.** Give the approaches that differ in what they cost or risk, recommend one, and say why. Do not list options you would not pick.
4. **Write the acceptance criteria.** Each one is something a person who did not build it can check, and the check is written next to it: the command or steps, the exact expected result, and the evidence to keep (output block, screenshot, file). Rewrite "fast", "clean", "works", "intuitive" as an observation. If a judgment cannot be turned into one, name who judges it and what they look at.
5. **Plan the tests.** The user's scenarios come first, word for word. Then give `kk-tester-writer` the criteria and the scenarios (not your design) to add the edge cases the builder forgets, before building; it records them on the ticket. For each scenario say what evidence proves it and where it is recorded.
6. **Plan the work.** Steps in order, each with the check that shows it is done. Who builds. Who re-runs the cases independently (`kk-tester-execute`). Who reviews (`kk-advisor`, or the user). Any subagents beyond these roles, and why each one: the default is none. Use a subagent for verbose read-only work, an independent check, or mechanical work on a cheaper model. Never two agents writing the same files. See `kk-delegate` for the brief.
7. **Say where the AI may decide and where it must stop.** Decide alone: reversible choices inside the scope. Stop and ask: a change to scope or to a criterion, anything hard to undo, and anything the user did not authorise (commit, push, merge, closing the ticket, spending).
8. **Show the plan and wait for a clear go.** A question the user has not answered is not a go.

## Phase 2: the goal

Write the goal as text the AI can follow with no one to ask, and give it to the run (as the goal if the harness has one, otherwise as the prompt). It contains:

- **Outcome:** one sentence, and who it is for.
- **Done means:** every acceptance criterion with its check, and the rule that done is shown, not claimed: each check was run after the last change and its output is on the ticket (`kk-verify`).
- **Scope:** the files and areas it may change, and what it must not touch.
- **Plan and roles:** the steps, the agents, the reviewer, as agreed.
- **Finish:** after every check passes, the independent re-check (`kk-tester-execute`) and the reviewer run, inside this goal. A finding that fails a criterion is fixed and goes back through the checks it touches. A finding that breaks no criterion is listed in the final report and not fixed, unless it is a defect that loses data or breaks what used to work; then stop and ask. The run ends when the re-check agrees with every result and the reviewer has no finding that fails a criterion. The ticket then goes to review for the user to close.
- **Stop rules:**
  - Before each new attempt at the same failure, write what the attempt tests that the last one did not. If you cannot name something new, stop: write what was tried, what you think is wrong, and ask.
  - Never change a criterion, its check or its expected result to make it pass. If a check itself looks wrong, stop and say why.
  - When a criterion turns out to be ambiguous, do not pick silently and do not loop. If the choice is cheap to reverse, take the likelier reading, record it on the ticket and go on. If not, stop and ask.
  - When it would need something outside the scope or the authority given, stop.
- **Allowed actions:** besides changing files inside the scope, running the checks and using the agreed agents, what it may do without asking (for example commit, push, open a pull request, move the ticket to review). Anything else is not allowed.
- **Final report:** news first. Each criterion with pass or fail and its evidence, what was not verified, and every decision that was not obvious.

Before sending, read the goal as the AI that will run it: for each criterion, can it tell when it is met, and what it does if the check cannot run? Fix what it cannot answer.
