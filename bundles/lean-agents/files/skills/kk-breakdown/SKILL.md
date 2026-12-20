---
name: kk-breakdown
description: "Break a ready ticket into pieces a newcomer can build without asking: a story with child tickets when it needs more than one pull request, else one task with sub-tasks. An advisor reviews; kk-ship ships it if the user agrees. Not for an idea not worked out yet."
license: MIT
---
# Break a ticket down and ship it

The result is work on the board that can be built in order, and a plan the user approved. This skill does not build anything itself: building is `kk-ship`, and it starts only when the user says so.

Use the board's `kb` commands from the `kanban-ticket` skill. If that skill is not installed or the board does not answer, write the breakdown to one plan file where the user says, and keep the same steps. Talk to the user in their language; tickets follow the project's rules.

## 1. Check that the ticket is ready

Read the ticket, its linked tickets and pages, what the user wrote in chat, the project's `CLAUDE.md` files, and the code the work touches. Read what was already broken down (`kb list PROJECT --parent KEY`, `kb show KEY --only tasks,ac`): break down only what is missing, never create a piece twice.

The ticket is ready when you can write down all four:

- **Outcome:** what changes, and for whom.
- **Criteria:** how someone who did not build it can check that it is done.
- **Scope:** what is in, and what is out.
- **Where:** the parts of the code or the docs the work touches.

The plan must also be clear enough to split: you know where one piece ends and the next begins, which part comes first, and what "done" means for each part.

If any of this is missing or vague and you cannot look it up, stop and ask, in detail, before you break anything down:

- Name each gap: which item is missing, or which sentence can be read two ways and what the two readings are.
- Ask one concrete question per gap, all in one message, each with the answer you would take by default and what that default changes.
- Read the answers and check the list again. If a gap is still open, or an answer opened a new one, ask again. Go on only when every item is clear.
- If the user tells you to take your defaults, take them and list each one as an assumption in the plan; that is not a guess.

Never fill a gap with a guess, and never split the work to find out what it is. An idea that is not worked out yet goes to `kk-idea` first.

## 2. Choose the shape

- **Story:** only when one pull request would mix parts that must be merged separately, or one part must be merged before another can start. The ticket becomes the story (`kb edit KEY --type story`); each part becomes a child ticket (`kb new PROJECT "title" --parent KEY`).
- **One task with sub-tasks:** everything else. The ticket stays one ticket (`kb edit KEY --type task` unless it is a bug); its build steps are sub-tasks on it (`kb task KEY add ...`) and its criteria stay on it.

Say which shape you chose, and give the reason in one sentence that names the parts or the pull requests. Words like "large" or "complex" are not a reason.

## 3. Split the work

For a story, each child ticket:

- **Delivers something checkable** on its own: a command that works, a screen that shows, a test that passes. "Write the models" is not a child; it is a step inside one.
- **Has its own criteria**, each with its check: the command or steps, and the exact result to expect.
- **Fits in one pull request.**
- **Names what it waits for.** If B needs A merged first, B is blocked by A (`kb rel B block A`).

For one task, the sub-tasks are the build steps in order; each is small enough to finish and check before the next.

Keep it to as few pieces as do the job. A child that only one other child needs folds into that one.

## 4. Write each piece so anyone can build it

The bar: someone who has seen neither this conversation nor the code can build the piece from its ticket alone, without asking and without guessing. Write the full text of each ticket now, as one draft file per ticket in the original ticket's board folder (`kb workspace KEY` prints its path; without a board, the folder of the plan file). That folder survives to a later session; write a work-log line naming it. Each draft has these parts, in this order; a part that does not apply says "None" in one word:

- **Why:** the problem and who it is for, in two or three sentences, so the builder makes the small choices right.
- **Where:** the exact files, commands, screens or pages to change, with their paths, and what to read first.
- **Steps:** numbered, in order. Each says what to change and how to see that it worked. For one task, each step's title is one sub-task, so the two lists cannot drift.
- **Examples:** a real input and the exact output or screen it gives. Data longer than a few lines goes in a sample file attached to the ticket.
- **Edge cases:** for each that applies, what must happen: empty or wrong input, a very large one, a run interrupted halfway, a second run, no permission, the user's own data in the way.
- **Do not touch:** what is out of scope for this piece, and what another piece does.
- **Criteria:** each with its check: the command or steps, and the exact result to expect.
- **Links:** the plan page and this piece's section on it (where its pictures are), the tickets it waits for, the docs it relies on.

Add a picture where words are hard to follow, beside the words, never instead of them. Pictures live on the plan's Docs page, in a section named after the piece; the ticket links to that section. Only data files are attached to the ticket itself.

- **A diagram** for a flow, an order, branches, states or more than three parts that talk to each other. Read the `kanban-ticket` skill's `diagram-guide.md` first; draw it as a `.drawio` file next to the draft.
- **A screenshot** for anything the user sees on a screen: the current screen, marked where it changes. For a screen that does not exist yet, a text sketch of its layout is enough.
- **A sample data file** for input, output or a config, next to the draft.
- **A longer text** (a design, a reference, a decision) goes in the piece's section of the plan page, not in the ticket.

Write plainly:

- Define each term the first time it appears.
- Name the thing: no "it", "as discussed", "the usual way", "etc." or "and so on".
- One idea per bullet. A number is measured or comes with its source, never guessed.

Then read each draft as that newcomer: can they start, finish, and tell they are done, without asking anyone? Fix every place where they would have to ask.

## 5. Write the plan

Write the plan, next to the drafts:

- **One `##` section per piece,** titled with the piece's name; its pictures and longer text go there.
- **The shape and why.**
- **The pieces, in order:** title, criteria with checks, what each waits for, and its draft.
- **Interface:** for each piece, what the user will see or type (commands, flags, keys, files, output fields) with their names. `kk-ship`'s test cases are written against these names.
- **The tests:** for each piece, the behaviour its tests must show.
- **Out of scope:** what you left out on purpose.
- **Open questions,** each with your default.
- **For shipping,** what `kk-ship` needs approved before it builds, so the user decides it once here:
  - the answer to "what would make you reject this even if every criterion passes?" (ask it with the open questions);
  - roles with model and effort, minutes per run times the planned runs, money, and the minute limit per piece;
  - what the run may do without asking (commit, push, open the pull request, move the ticket to review);
  - the open-findings rule from `kk-ship`;
  - **Fast mode** (only when the user asks to ship with fewer checks; never choose it yourself): write `Mode: fast`, the steps it skips and what that risks, builder and advisor only under roles, and for each piece the edge kinds from `kk-ship` section 6 that apply (plus the user's scenarios word for word). Require a project with CI and a draft pull request in allowed actions. Do not plan fast mode for a piece that writes settings or configuration outside the project or in `~/.claude*`, touches CI workflows or release tooling (not version files and changelog), renames or removes a `--json` field or any other public interface, or whose main behaviour is something a person sees (a screen, a terminal UI, an animation) that the builder's tests cannot show; offer the normal loop for that piece instead.

## 6. Have it reviewed before the user sees it

You wrote the plan, so you cannot see its gaps. Start `kk-advisor` on it before you show it to the user. Give it the ticket key, the plan and every draft with its attachments; not this conversation, and not your opinion of the plan. Ask it to read each draft once as the newcomer of step 4, then check:

- **Gaps:** a step, a file, a term, an example or an edge case a builder would have to ask about.
- **Ambiguity:** a sentence that can be read two ways; give both readings.
- **Checks:** a criterion without a command and an exact expected result, or one that would pass when the work is wrong.
- **Coverage:** something the original ticket asks for that no piece does, and something a piece does that nobody asked for.
- **Order and overlap:** a piece that needs another one first but is not blocked by it, two pieces that change the same thing.
- **Pictures:** where a diagram, screenshot or data sample would remove a question.

Fix every finding in the drafts and the plan. A finding that needs a fact only the user has becomes an open question. If the fixes added, removed or reordered pieces, or changed a criterion, send the changed parts back to the same advisor once. What that second pass still finds is fixed if you can, and otherwise listed as open in what you show the user.

## 7. Ask the user

Show the user the plan and the drafts, in chat or in the harness's plan feature, with a short list of what the review found and how each finding was fixed. Then ask one question with these choices:

- **Create and ship:** create the pieces on the board, then run `kk-ship`.
- **Create only:** create the pieces and stop.
- **Change it:** the user says what to change; fix it, send a change to the pieces or the criteria back to the advisor, and show the plan again.

A question that is not answered yet is not a yes. Picking one of the first two takes the defaults of the open questions that were not answered. Do not create tickets, items or pages on the board before the user picks one of the first two. The step-4 work-log line naming the drafts folder is the one exception.

## 8. Put it on the board

Create everything in one `kb batch -` call, so new keys flow into the later lines. Write a literal `$` in a batch line as `\$`. For a story: the type change, each child with its draft as the description (`--file`), its criteria and `--parent`, then the blockers. For one task: the type change, its sub-tasks and any missing criteria. Its description is replaced whole by `--desc` or `--file`, so never put the draft in alone: write one file with the user's text unchanged under a heading "Original request", then the draft below it, and set it with `kb edit KEY --file F`. Copy that text from the `description` field of `kb show KEY --full`: the default view cuts it short and joins its lines. After the edit, read it back the same way and check the original is there unchanged. If the batch stops, run only the lines it printed as not run; never run the whole batch again. Then:

- Save the plan on one Docs page linked to the ticket (`kb doc new`, `kb rel KEY doc PAGE`). In a story it belongs to the story, and is linked to each child too (`kb rel CHILD doc PAGE`), so a later session finds it from the child.
- Put each piece's pictures in its section of that page: a diagram with `kb diagram new`, then its link line with `kb doc edit PAGE --section S --mode append`; a screenshot with `kb upload FILE --page PAGE --section S`. Attach data files to the ticket (`kb attach KEY FILE`).
- Write a work-log line on the ticket, and on each child of a story: the shape, the pieces, the order, the plan page, and the user's choice with the date ("User chose Create and ship on YYYY-MM-DD"). That line records the approval on the ticket for the handoff to `kk-ship`.
- Read back and check against the plan and the drafts: `kb list PROJECT --parent KEY` (story), for each ticket `kb show KEY --full` (its whole description against the draft) and `kb show KEY --only ac,tasks,links`, and `kb doc PAGE --section S` for each piece's section with its pictures.

## 9. Ship, if the user chose it

This plan is `kk-ship`'s Phase 1, done once, here: the questions, the read-back and the approval all happen in this skill. `kk-ship` itself always runs Phase 1 unless this handoff tells it to skip it. "Create and ship" is the go, so `kk-ship` skips its Phase 1 and starts at Phase 2 when handed off from here: no read-back, no questions, no brainstorm, no new plan and no plan mode. Read the whole breakdown Docs page (or the plan file when there is no board) — `For shipping`, `Interface`, `The tests`, `Out of scope`, `Open questions`, and the piece's own `##` section — as the approved plan, and write the Phase 2 goal from it (including `Mode: fast` if `For shipping` lists it for the piece). Only items with an explicit default in `kk-ship` (model and effort from `kk-delegate`, at most two tester rounds, no extra subagents, the standard open-findings rule) may be filled in as assumptions without asking; if `Allowed without asking` or the budget is missing, stop and ask. Stop and ask as `kk-ship`'s Stop rules say (and for anything the page did not cover that is expensive or hard to undo, or not in `Allowed without asking`). A change to a piece's criteria still stops it.

- **One task:** run `kk-ship` on that ticket, in this conversation. Skip Phase 1 and start at Phase 2 with the handoff rule above.
- **Story:** this conversation only coordinates; it does not build the children. Building every child here would fill this conversation until it is compacted, again and again, and details are lost at each compaction. Each child is written to be built from its ticket alone (step 4) and carries its own go (step 8), so a new session can ship it without this conversation.
  - **Ready children:** children not started yet (not in progress, not in review) whose blockers are all merged. A child starts only when every ticket it waits for is merged. The user merges and closes tickets, not you. Start every ready child. When none is ready and some wait on pull requests that are not merged, tell the user which pull requests to merge and which tickets to close (closing clears the board's blocker), and wait until they say so. A child in progress is not ready: it goes to the in-progress rule below.
  - **Base:** before starting a child, run `git fetch origin` and start it from the up-to-date main branch (`origin/main`, or the project's own), and check that the merge of each ticket it waits for is in that base. Do not switch or pull a checkout that has changes: if this checkout is not a clean, up-to-date main, start from a clean one (`git worktree add DIR origin/main`) or tell the user.
  - **At the same time or one after another:** children may run at the same time only when they change none of the same files. Count as shared each piece's Where, the files the project's release or version step writes (a version bump, a changelog), and slow cases that drive a real interface (a PTY, a browser); children that share any of these run one after another.
  - **The brief** each child's session gets, whole: "Run `kk-ship` on CHILD, skipping Phase 1 entirely (no read-back, no questions, no brainstorm, no new plan and no plan mode) and starting directly at Phase 2. For this run, this brief overrides `kk-ship`'s Phase 1 approval gate: Phase 1 was already completed and approved by the user in `kk-breakdown` ("Create and ship", recorded in the ticket's work log). Read the whole Docs page PAGE (`For shipping`, `Interface`, `The tests`, `Out of scope`, `Open questions`, plus section S named after this piece) as the approved plan, and write the Phase 2 goal from it (honour `Mode: fast` if `For shipping` lists it for this piece). Only items with an explicit default in `kk-ship` (model and effort from `kk-delegate`, at most two tester rounds, no extra subagents, the standard open-findings rule) may be filled in as assumptions without asking; if `Allowed without asking` or the budget is missing, stop and ask. Stop and ask as `kk-ship`'s Stop rules say (and for anything the page did not cover that is expensive or hard to undo, or not in `Allowed without asking`). Do not merge, close tickets, force-push or push to the main branch: those are the user's. When the pull request is open, log it: `kb log CHILD add 'PR: URL'`. Report back: the pull request, its CI state, each criterion with pass or fail, and any finding left open."
  - **In the desktop app** (a tool that starts a session, `start_session`): one session per ready child, with a fresh context (not a copy of this conversation), its own worktree from the base above, auto permissions and a note back to you when it ends. Not a subagent: `kk-ship` starts its own subagents (testers, advisor), which a subagent cannot. A session cannot start in a more permissive mode than this one: if this session is not in auto mode, tell the user, who switches it or approves the child's actions in its window. Its last message is its report; send it a problem with the tool that messages a session.
  - **In a terminal** (no such tool): each ready child is a headless run in the background (`run_in_background`). Do not build the child here. Keep its files in the story's folder, which outlives this conversation: WS below is the `path` that `kb workspace STORY` prints, written out in full in each command (a shell variable does not last from one command to the next).

    ```bash
    BASH_DEFAULT_TIMEOUT_MS=1800000 BASH_MAX_TIMEOUT_MS=7200000 CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS=7200000 \
      claude -p --worktree CHILD --permission-mode auto --permission-prompts none \
      --output-format json < "WS/CHILD-brief.md" > "WS/CHILD-run.json"
    ```

    - `CHILD-brief.md` holds the brief above (a file, so its quotes and backticks reach the run unchanged) plus: "No one can answer a question in this run. Where `kk-ship` would stop and ask the user, stop there and put the question in your report."
    - `BASH_DEFAULT_TIMEOUT_MS` is the time limit of a command in the run that sets none (30 minutes); `BASH_MAX_TIMEOUT_MS` is the most a command may ask for (2 hours); `CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS` is how long the run waits for its own background work after its last turn (2 hours, so a server left running cannot hold it forever).
    - `--permission-mode auto` lets the run work alone while still refusing risky commands; `--permission-prompts none` refuses anything that would wait for an answer. Use `bypassPermissions` only when the user asked for it.
    - `--worktree CHILD` makes the folder `.claude/worktrees/CHILD` on the branch `worktree-CHILD`. Run the command from a checkout that is on the base above. A headless run does not remove its worktree: tell the user its path once the child is merged.
    - When it ends, read only its `result` (`jq -r .result "WS/CHILD-run.json"`). If the command failed or the file has no `result` (an older `claude` without these flags, auto mode not available, a login or billing failure), tell the user what its error says; do not work around it.
    - Log where the run lives, so a later session finds it: when it starts, `kb log CHILD add "headless run started, worktree .claude/worktrees/CHILD"`; when it ends, `kb log CHILD add "headless run: session SESSION_ID, worktree PATH"`.
    - A question in the result goes to the user. Send their answer back in the background (`run_in_background`), like the first run, from the child's worktree, without `--worktree`, to a new output file, and read the `session_id` again from that file:

      ```bash
      cd WORKTREE && BASH_DEFAULT_TIMEOUT_MS=1800000 BASH_MAX_TIMEOUT_MS=7200000 CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS=7200000 \
        claude -p --resume SESSION_ID --permission-mode auto --permission-prompts none \
        --output-format json < "WS/CHILD-answer.md" > "WS/CHILD-run-2.json"
      ```

    - With no `claude` command either, stop and give the user, for each ready child, the line to paste into a new session: the filled-in brief above (with CHILD, S and PAGE filled in), so the new session skips Phase 1 and keeps every rule of the brief. Go on when they say a child is done.
  - **When a child's session reports:** its report is not proof. Check it here with short reads only: `kb show CHILD --only ac,log` (every criterion ticked, the "PR:" line logged), the pull request's state (`gh pr view URL --json state,url` where `gh` is installed), and the ticket in review. Do not read its diff or its logs in this conversation; the review belongs to that session's `kk-ship`. A child that reports a failure or an open finding stays with its own session: send the problem back to it, or tell the user when it cannot be reached.
  - **A child already in progress** (its run stopped at a limit or on a failed criterion): send it back to the session that ran it if that session still exists (its work log names a headless run's session and worktree; resume it as above). Otherwise start a new session in the child's existing worktree, not a new one (a headless run: `cd` into it and run without `--worktree`; the desktop app: that folder, without a new worktree), with a brief that overrides `kk-ship`'s Phase 1 approval gate (skip Phase 1: no read-back, no questions, no brainstorm, no new plan and no plan mode, starting in Phase 2); the new session re-reads the whole Docs page PAGE (`For shipping`, `Interface`, `The tests`, `Out of scope`, `Open questions`, and its heading S), its work log and the existing diff, and continues that run; do not write a new plan for it.
  - Move the story to review when its last child is in review.
