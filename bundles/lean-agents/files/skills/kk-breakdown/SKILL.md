---
name: kk-breakdown
description: "Break a ready ticket into pieces a newcomer can build without asking: a story with child tickets, or one task with sub-tasks. An advisor reviews; kk-ship then ships it by itself if the user agrees. Not for an idea not worked out yet."
license: MIT
---
# Break a ticket down and ship it

The result is work on the board that can be built in order, and a plan the user approved. This skill does not build anything itself: building is `kk-ship`, and it starts only when the user says so. The user decides everything that needs a decision once, in step 7; after "Create and ship" the run needs no further click: it opens the pull requests, watches and fixes CI, merges what the gates allow and reports.

Use the board's `kb` commands from the `kanban-ticket` skill. If that skill is not installed or the board does not answer, read `no-board.md` in the `kk-ship` skill's folder and follow it wherever this skill says `kb`, "the board" or "Docs page": the tickets become GitHub issues, or one plan file where the user says, and the steps stay the same. Talk to the user in their language; tickets follow the project's rules.

## 1. Check that the ticket is ready

Read the ticket, its linked tickets and pages, what the user wrote in chat, the project's `CLAUDE.md` files, and the code the work touches. Read what was already broken down (`kb list PROJECT --parent KEY`, `kb show KEY --only tasks,ac`): break down only what is missing, never create a piece twice.

When the work comes from a design, a mock-up or an older spec, compare it with what ships before you split it: for each action, number and promise it shows, find the command, the data field or the past decision (code, git log, closed tickets) behind it. Group the mismatches by cause. Where the answer changes what the user gets, put one question per cause in the plan's open questions, with the shipped behaviour or the later decision as the default; list the rest in the plan as differences.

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
- **How a user will try it:** the tester's part, written from the user's side and not from the code (the edge cases above are the builder's tests). It has: who uses this piece and what they want done, in one line; one to three journeys in their words, from the starting state to done, including a first run; the real surface and how to reach it in a sandbox (a server URL, a binary and a temporary home, the screenshot command and the design reference); the three to five ways this piece could leave that user stuck, misled or losing work; the existing features it could break; which of `kk-ship`'s test kinds apply (API, CLI, UI, data, journey, neighbours, exploratory), each other kind with "n/a: reason"; one exploratory charter, "explore X to find Y", with its minutes; and what only a person can judge.
- **Do not touch:** what is out of scope for this piece, and what another piece does.
- **Criteria:** each with its check: the command or steps, and the exact result to expect. Say where each check can run: if the place chosen in step 7 lacks a tool it needs, name who runs it and when, or run that piece on this machine.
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
- **The tests:** for each piece, two lists. Dev tests (the builder's): the behaviour its unit and integration tests must show and the edge kinds its inputs have. Acceptance (the tester's): the piece's "How a user will try it", as written in its draft; one case per named risk unless a journey or kind case already covers it. For a story, also **Story journeys**: one to three journeys across the pieces once they are merged together, which the story's own run (step 9) tests.
- **Out of scope:** what you left out on purpose.
- **Open questions,** each with your default.
- **For shipping,** what `kk-ship` needs approved before it builds, so the user decides it once here:
  - the answer to "what would make you reject this even if every criterion passes?" (ask it with the open questions);
  - roles with model and effort, minutes per run times the planned runs, money, and the minute limit per piece;
  - what the run may do without asking (commit, push, open the pull request, move the ticket to review), and what it may merge: each child's pull request into the story branch, and the story's (or the single task's) pull request into the main branch, which may publish a release; the merge gates are `kk-ship`'s step 11;
  - the open-findings rule from `kk-ship`, with its step 7 rule for severe behaviour that the plan or design asks for (the safe choice is built and listed) and its step 11 exception for what already ships;
  - **Fast mode** (only when the user asks to ship with fewer checks; never choose it yourself): write `Mode: fast`, the steps it skips and what that risks, builder and advisor only under roles, and for each piece the edge kinds from `kk-ship` section 6 that apply (plus the user's scenarios word for word). Require a project with CI and a draft pull request in allowed actions. Do not plan fast mode for a piece that writes settings or configuration outside the project or in `~/.claude*`, touches CI workflows or release tooling (not version files and changelog), renames or removes a `--json` field or any other public interface, or whose main behaviour is something a person sees (a screen, a terminal UI, an animation) that the builder's tests cannot show; offer the normal loop for that piece instead.

## 6. Have it reviewed before the user sees it

You wrote the plan, so you cannot see its gaps. Start `kk-advisor` on it before you show it to the user. Give it the ticket key, the plan and every draft with its attachments; not this conversation, and not your opinion of the plan. Ask it to read each draft once as the newcomer of step 4, then check:

- **Gaps:** a step, a file, a term, an example or an edge case a builder would have to ask about.
- **Ambiguity:** a sentence that can be read two ways; give both readings.
- **Checks:** a criterion without a command and an exact expected result, or one that would pass when the work is wrong.
- **Coverage:** something the original ticket asks for that no piece does, and something a piece does that nobody asked for.
- **Design against product:** something a design or spec shows that the product cannot do, or that contradicts shipped behaviour or a past decision, and is neither a listed difference nor an open question.
- **Order and overlap:** a piece that needs another one first but is not blocked by it, two pieces that change the same thing.
- **Pictures:** where a diagram, screenshot or data sample would remove a question.
- **User view:** a journey a real user of the piece would take that is missing, a way to get stuck that the charter skips, a test kind marked applicable that the piece does not touch, or one marked "n/a" that it does.

Fix every finding in the drafts and the plan. A finding that needs a fact only the user has becomes an open question. If the fixes added, removed or reordered pieces, or changed a criterion, send the changed parts back to the same advisor once. What that second pass still finds is fixed if you can, and otherwise listed as open in what you show the user.

## 7. Ask the user

Show the user the plan and the drafts, in chat or in the harness's plan feature, with a short list of what the review found and how each finding was fixed. Then ask one question with these choices:

- **Create and ship:** create the pieces on the board, then run `kk-ship`. Ask the two questions below in the same message, each with its default, so the user decides once and the run never asks again:
  - **Merge:** may the run merge each child's pull request into the story branch by itself when `kk-ship`'s merge gates hold (default: yes)? May it also merge the story's (or, for one task, the task's) pull request into the main branch by itself under the same gates (default: no; say that this may publish a release)? Without the second yes the run stops at a ready pull request and the user merges it.
  - **Where:** on this machine (a new session per ready child, its own worktree), or in Claude's cloud sessions (nothing runs here, but the sessions share the plan's usage limits, have no board, and a piece whose cases need an image or video attached as evidence still runs here; on a public repository also say that the plan text is published on GitHub in a branch while it runs; default: this machine). One yes covers every session of this story, a restarted one included; do not show a count or an estimate, and do not ask again.
- **Create only:** create the pieces and stop.
- **Change it:** the user says what to change; fix it, send a change to the pieces or the criteria back to the advisor, and show the plan again.

With no board, also say where the tickets will go, and what a public repository publishes (`no-board.md`, "Where the record goes").

A question that is not answered yet is not a yes. Picking one of the first two takes the defaults of the open questions and of the two questions above that were not answered. Do not create tickets, items or pages on the board before the user picks one of the first two. The step-4 work-log line naming the drafts folder is the one exception.

## 8. Put it on the board

With no board, create the tickets as `no-board.md` says, after the same answer, and skip the `kb` commands below.

Create everything in one `kb batch -` call, so new keys flow into the later lines. Write a literal `$` in a batch line as `\$`. For a story: the type change, each child with its draft as the description (`--file`), its criteria and `--parent`, then the blockers. For one task: the type change, its sub-tasks and any missing criteria. Its description is replaced whole by `--desc` or `--file`, so never put the draft in alone: write one file with the user's text unchanged under a heading "Original request", then the draft below it, and set it with `kb edit KEY --file F`. Copy that text from the `description` field of `kb show KEY --full`: the default view cuts it short and joins its lines. After the edit, read it back the same way and check the original is there unchanged. If the batch stops, run only the lines it printed as not run; never run the whole batch again. Then:

- Save the plan on one Docs page linked to the ticket (`kb doc new`, `kb rel KEY doc PAGE`). In a story it belongs to the story, and is linked to each child too (`kb rel CHILD doc PAGE`), so a later session finds it from the child.
- Put each piece's pictures in its section of that page: a diagram with `kb diagram new`, then its link line with `kb doc edit PAGE --section S --mode append`; a screenshot with `kb upload FILE --page PAGE --section S`. Attach data files to the ticket (`kb attach KEY FILE`).
- Write a work-log line on the ticket, and on each child of a story: the shape, the pieces, the order, the plan page, and the user's choice with the date ("User chose Create and ship on YYYY-MM-DD") with the answers to the merge and where questions in the same line; write the same answers into `For shipping` on the plan page. That line records the approval on the ticket for the handoff to `kk-ship`.
- Read back and check against the plan and the drafts: `kb list PROJECT --parent KEY` (story), for each ticket `kb show KEY --full` (its whole description against the draft) and `kb show KEY --only ac,tasks,links`, and `kb doc PAGE --section S` for each piece's section with its pictures.

## 9. Ship, if the user chose it

This plan is `kk-ship`'s Phase 1, done once, here: the questions, the read-back and the approval all happen in this skill. `kk-ship` itself always runs Phase 1 unless this handoff tells it to skip it. "Create and ship" is the go, so `kk-ship` skips its Phase 1 and starts at Phase 2 when handed off from here: no read-back, no questions, no brainstorm, no new plan and no plan mode. Read the whole breakdown Docs page (or the plan file when there is no board) — `For shipping`, `Interface`, `The tests`, `Out of scope`, `Open questions`, and the piece's own `##` section — as the approved plan, and write the Phase 2 goal from it (including `Mode: fast` if `For shipping` lists it for the piece). Only items with an explicit default in `kk-ship` (model and effort from `kk-delegate`, at most two tester rounds, no extra subagents, the standard open-findings rule) may be filled in as assumptions without asking; if `Allowed without asking` or the budget is missing, stop and ask. Stop and ask as `kk-ship`'s Stop rules say (and for anything the page did not cover that is expensive or hard to undo, or not in `Allowed without asking`). A change to a piece's criteria still stops it.

- **One task:** run `kk-ship` on that ticket, in this conversation. Skip Phase 1 and start at Phase 2 with the handoff rule above. Its pull request goes against the main branch, and `kk-ship` merges it itself only if the user said yes to the story-or-task merge into the main branch in step 7.
- **Story:** this conversation only coordinates; it does not build the children. Building every child here would fill this conversation until it is compacted, again and again, and details are lost at each compaction. Each child is written to be built from its ticket alone (step 4) and carries its own go (step 8), so a new session can ship it without this conversation.
  - **The story branch:** before the first child, create `story/KEY-slug` from the up-to-date main branch and push it (`git fetch origin && git push origin origin/main:refs/heads/story/KEY-slug`), and log it (`kb log STORY add 'Story branch: story/KEY-slug'`). Every child's pull request goes against it, so nothing half done reaches the main branch. A child's title is of a kind the project's release check does not count (with this project's check: `chore(kak-12): title`, the key in lower case, because its scope allows only lower case), since the story ships as one release; only the story's pull request, at the end, carries the release step and a title that releases.
  - **Ready children:** children not started yet (not in progress, not in review) whose blockers are all merged into the story branch (check the branch, not the board's blocker marks). A child starts building only when every ticket it waits for is merged there. The run merges a child's pull request itself when the user allowed it in step 7 and `kk-ship`'s merge gates hold; it never closes a ticket (a ticket stays in review until the user closes it). Start every ready child. When none is ready and some wait on pull requests that are not merged, wait for their runs (see Waiting for a child); if a gate failed or the user did not allow the merge, tell the user which pull requests to merge. A child in progress is not ready: it goes to the in-progress rule below. In the desktop app, all children are started at once, the ones not ready yet included: see Waiting sessions.
  - **Base:** before starting a child, run `git fetch origin` and start it from the up-to-date story branch (`origin/story/KEY-slug`), and check that the merge of each ticket it waits for is in that base (a waiting session, below, does this itself when it wakes). Do not switch or pull a checkout that has changes: if this checkout is not clean and on the base, start from a clean worktree of the base (`git worktree add DIR origin/story/KEY-slug`) or tell the user.
  - **At the same time or one after another:** children may run at the same time only when they change none of the same files. Count as shared each piece's Where, the files the project's release or version step writes (a version bump, a changelog), and slow cases that drive a real interface (a PTY, a browser); children that share any of these run one after another.
  - **The brief** each child's session gets, whole. BASE is `origin/story/KEY-slug`, where `slug` is the story title in lower case words joined by hyphens, at most 30 characters; TITLE is the child's title; PAGE is the plan's Docs page and S its section for this piece: "Run `kk-ship` on CHILD, skipping Phase 1 entirely (no read-back, no questions, no brainstorm, no new plan and no plan mode) and starting directly at Phase 2. For this run, this brief overrides `kk-ship`'s Phase 1 approval gate: Phase 1 was already completed and approved by the user in `kk-breakdown` ("Create and ship", recorded in the ticket's work log). Read the whole Docs page PAGE (`For shipping`, `Interface`, `The tests`, `Out of scope`, `Open questions`, plus section S named after this piece) as the approved plan, and write the Phase 2 goal from it (honour `Mode: fast` if `For shipping` lists it for this piece). Only items with an explicit default in `kk-ship` (model and effort from `kk-delegate`, at most two tester rounds, no extra subagents, the standard open-findings rule) may be filled in as assumptions without asking; if `Allowed without asking` or the budget is missing, stop and ask. Stop and ask as `kk-ship`'s Stop rules say (and for anything the page did not cover that is expensive or hard to undo, or not in `Allowed without asking`). Open the pull request against BASE with the title `chore(CHILD-in-lower-case): TITLE`. Merge it into BASE only if the plan page's `For shipping` allows it, under `kk-ship`'s merge gates (step 11); otherwise leave it ready. Never close tickets, force-push, approve your own pull request, or push or merge to the main branch. When the pull request is open, log it: `kb log CHILD add 'PR: URL'`. Report back as `kk-ship` says: the pull request, its CI state, each criterion with pass or fail, and any finding left open, with a block of the pull request description starting with the `KK-REPORT` line."
  - **In the desktop app** (a tool that starts a session, `start_session`): one session per ready child, with a fresh context (not a copy of this conversation), its own worktree from the base above, auto permissions. Not a subagent: `kk-ship` starts its own subagents (testers, advisor), which a subagent cannot. A session cannot start in a more permissive mode than this one: if this session is not in auto mode, tell the user, who switches it or approves the child's actions in its window. Its report is the `KK-REPORT` line in its pull request description (Waiting for a child); send it a problem with the tool that messages a session.
  - **Waiting sessions (desktop app, local or cloud):** the app starts a session only on a turn that the user's own message began, so a turn that a watcher or another session woke cannot start the next child. In the turn where the user chose "Create and ship", write every brief, then start every child and the story's own run. One that is not ready gets this in front of its prompt: "Run in the background a loop that ends when the pull requests of BLOCKERS are merged into BASE, then end your turn; if a time limit stops the loop, start it again. When they are merged, run `git fetch origin`, bring your branch, which has no commits of yours yet, up to BASE, then read your brief and the descriptions of the pull requests merged into BASE before you (differences, open findings). Your minute limit starts then." BLOCKERS also names the child before it in the order when the two share files; the story's own run waits for every child, and in its prompt BASE is the story branch, which it then works on directly. Before you merge a blocker, add any new fact to the waiting brief; after the merge, send that session a message to go on (its loop may not wake it), and start its watcher only then. If a blocker stops unmerged, tell the user which sessions are waiting. A session that dies is messaged or resumed; a new one needs the user's turn. Waiting sessions need the app open and the machine awake.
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
  - **In Claude's cloud sessions** (only if the user chose it in step 7; a piece whose cases need an image or video attached as evidence runs on this machine instead). A cloud session clones the repository from GitHub at the branch you name. It reads that branch's `CLAUDE.md` and `.claude/`, not this machine's `~/.claude`, so the kit is not installed there, and it has no board and no `kb`. Everything it needs therefore travels in a file on a branch, which you build with shell commands, so the text never passes through your own output (when this run has no board either, "Cloud child sessions" in `no-board.md` replaces that branch):
    1. In a clean worktree of a separate branch `kk/KEY-slug` that no pull request targets (cut from `origin/main`: `git worktree add -b kk/KEY-slug DIR origin/main`), write `.kk/CHILD/brief.md` with `cat`: the header below; the brief above, filled in; the ticket's draft and the whole text of the plan page (`kb show CHILD --full`, `kb doc PAGE`), because it cannot read the board; then the installed `kk-ship`, `kk-delegate` and `kk-verify` skills and the `kk-tester-writer`, `kk-tester-execute`, `kk-advisor` and `kk-test-runner` agents, copied unchanged, each under its name (`~/.claude/skills/NAME/SKILL.md` and `~/.claude/agents/NAME.md`, or the same under the project's `.claude/`), so a later kit version reaches the cloud run too. Write the briefs of every child you are about to start before starting the first, in one commit with the story's key in lower case (`chore(STORY-in-lower-case): run files`), and push. A separate branch keeps the story branch still, so no running child has its base moved by it.
    2. Check the visibility of the repository (`gh api repos/OWNER/REPO --jq .visibility`). On a public one the plan text and the kit files are published on GitHub in that branch, and deleting the branch later does not unpublish what was fetched: step 7's Where question says so. Delete `kk/KEY-slug` (`gh api -X DELETE repos/OWNER/REPO/git/refs/heads/kk/KEY-slug`) when the story is merged.

    The header says, whole:
    - "The kit is not installed here. The skills and agents below are your instructions. Follow `kk-ship` as written. Where it starts a `kk-*` agent, start a general-purpose subagent with that agent's text below as its prompt and with its model and effort: `kk-advisor` opus, medium; `kk-tester-writer` sonnet, high; `kk-tester-execute` sonnet, medium; `kk-test-runner` haiku, low. Never two subagents on the same files."
    - "There is no board here. Wherever `kk-ship` says `kb`, write the same record in the pull request description under the headings Cases, Runs and Work log. Until the draft pull request exists, keep the cases in a file outside the repository and paste them into the description when you open it. Evidence that cannot be attached is described in the proof with its decisive output pasted."
    - "Use `gh api` (REST) for pull requests, merges and checks; `gh pr` and GraphQL are refused here. Arm the CI watcher as `kk-ship` step 9 says."
    - "This repository's `CLAUDE.md` wins over any default of this session: commit messages and pull request text follow it, attribution lines included. Push only the branch this session works on. Add no "Generated by" footer or attribution line yourself. The platform may append one to every description you write; whoever started this run removes it afterwards, so do not fight it. Open the pull request against BASE with the title TITLE; merge it only as `For shipping` allows."
    - "Report only on GitHub. Do not call `send_message`: it waits for a person to approve it."
    - "No one can answer a question in this run. Where `kk-ship` would stop and ask the user, stop there and put the question in the `KK-REPORT` block with `KK-REPORT: blocked`."

    Start the session with the tool that starts one (`create_session`, or `start_session` in the desktop app): the repository's GitHub URL at the story branch as its source (`source_revision`) and `claude/run-CHILD-in-lower-case` as its outcome branch (`outcome_branch`; without it the session works on the story branch itself), the model and effort of the plan's Roles and budget for the builder (a model alias: `sonnet`, `opus`, `haiku`), auto permissions, and this prompt: "Run `git fetch origin kk/KEY-slug && git show origin/kk/KEY-slug:.kk/CHILD/brief.md > ~/brief.md`, then read `~/brief.md` in full and follow it: it is your instructions and your task." Log it: `kb log CHILD add "cloud session started, SESSION_ID"`. Without such a tool, `claude --cloud "PROMPT" --name CHILD --model MODEL --effort EFFORT` starts one only from an interactive terminal: in a background run it stops with "--cloud requires an interactive terminal", so give the user that line to paste and wait for them; whether `--model` and `--effort` apply to a cloud session is not documented, so the prompt also asks it to say its model in its first message. From this machine there is no command that lists a cloud session's state or prints its result (a cloud coordinator has `get_session`): its report is the `KK-REPORT` block (Waiting for a child). `claude -p "MESSAGE" --cloud SESSION_ID` sends a message to one that exists.
  - **Waiting for a child.** Do not poll in this conversation. Which way you wait depends on where this conversation runs: on this machine, the script below; in a Claude cloud session, "A cloud coordinator" under it. A session started by a tool or a command cannot message you back (a message from a child to the session that started it waits for a person's approval), so the signal is on GitHub: the child's pull request is merged, or its description has a line `KK-REPORT:` newer than the last time you looked. Find it by its title, not its branch. The cloud platform may add a footer line after the text a session writes into a description, so `KK-REPORT` is not always the last line: the script looks for it anywhere. A coordinator on this machine starts this in the background (`run_in_background`, bash, with the command's timeout set to 7200000 ms) for each child; the harness calls you back when it ends, and a stop that printed no line means start it again with the same values. OWNER/REPO comes from `git remote get-url origin`; CHILD_LOWER is the key in lower case; `STARTED` is the epoch seconds at which the child was started, written as a number, logged with the line that says the child started, and kept the same every time you start the script again, so a restart gives the piece no more time; `since` is `0` the first time and, when you start it again after an answer or a message to the child, the epoch seconds of that moment (`date +%s`): a report counts only if the UTC time written on its `KK-REPORT` line is after `since`, and silence is measured from `since`, so an old report or an old silence is not taken for a new one; `idle` is how long the child may leave its pull request untouched (an hour, because it refreshes a `KK-STATUS` line at each step); `limit` is the plan's minute limit for the piece, times 60, which is how long the child has to open its pull request:

    ```bash
    repo=OWNER/REPO; key=CHILD_LOWER; since=0; idle=3600; limit=LIMIT_SECONDS; start=STARTED
    while :; do
      row=$(gh api "repos/$repo/pulls?state=all&per_page=100" --jq "[.[] | select(.title | test(\"\\\\($key\\\\)\"; \"i\"))] | first // empty | [.number, (.merged_at != null), ((.body // \"\") | test(\"(^|\\n)KK-REPORT:\")), ((((.body // \"\") | [capture(\"(^|\\n)KK-REPORT: [a-z]+ (?<t>[0-9T:Z-]+)\").t | fromdateiso8601] | first) // 0)), (.updated_at | fromdateiso8601), .html_url] | @tsv") || echo "gh api failed, trying again" >&2
      now=$(date +%s)
      if [ -n "$row" ]; then
        IFS=$'\t' read -r number merged has at updated url <<< "$row"
        [ "$merged" = true ] && { echo "ended: merged $url"; exit 0; }
        if [ "$has" = true ] && { [ "$at" -gt "$since" ] || { [ "$at" -eq 0 ] && [ "$since" -eq 0 ]; }; }; then echo "ended: report in $url"; exit 0; fi
        last=$(( updated > since ? updated : since ))
        [ $(( now - last )) -gt "$idle" ] && { echo "stalled: $url untouched for $(( now - last )) seconds"; exit 0; }
      elif [ $(( now - start )) -gt "$limit" ]; then
        echo "no pull request within the piece's minute limit"; exit 0
      fi
      sleep 60
    done
    ```

    - `ended` means read the report (below). `stalled` means the pull request has not changed for an hour: send the session a message to go on (`claude -p` for a cloud session, the tool that messages a session otherwise), or resume the headless run, then start the watcher again with a new `since`; restart a child at most twice, then report it to the user. "No pull request within the piece's minute limit" is a stalled child too.
    - If this conversation or the machine stops, the child keeps running; when you are back, read the pull request and its `KK-REPORT` line and go on from there. The child's work is safe, but nothing waited for it meanwhile.
  - **A cloud coordinator** (this conversation has `send_later` and `get_session`) runs no script: a container can be taken back with its background loop, and a child stuck on a permission prompt shows nothing on GitHub. Keep one `send_later` check-in for the whole story, `delay_minutes` 20, and tell the user the run is waiting and when it looks again. On each wake: arm the next one first; for each child still running, read its pull request, one from this repository's own branch and never a fork's (with no board, its issue's comments too), and judge it as the script would, `stalled` after an hour untouched and the piece's minute limit counted from when it was started; call `get_session` only for those not ended. `blocked`: give the user the session's link and the action it needs, once (log that you did), say the run goes on by itself after they answer, and send that session nothing; while every child left is blocked, check every 60 minutes. `failed`: resume it with a message, within the two restarts. A status of completed or review ready alone does not end a child. When no child is running, delete the armed check-in (`delete_trigger`).
  - **When a child's session reports:** its report is not proof. Check it here with short reads only: `kb show CHILD --only ac,log` (every criterion ticked, the "PR:" line logged), the pull request's state (`gh pr view URL --json state,url` where `gh pr` works, else `gh api repos/OWNER/REPO/pulls/N`), whether it is merged where the user allowed that, and the ticket in review. A cloud child has no board: copy its Cases, Runs and Work log from the description into the ticket (`kb test`, `kb log`) and attach nothing it could not. Do not read its diff or its logs in this conversation; the review belongs to that session's `kk-ship`. A child that reports a failure or an open finding stays with its own session: send the problem back to it, or tell the user when it cannot be reached. When this conversation merges the child's pull request, `kk-ship`'s step 11 gates apply here too, and it never tells a child to skip a finding or to stop reporting it.
  - **The platform's footer:** a cloud session's writes to a pull request description pass through a proxy that appends `_Generated by [Claude Code](https://claude.ai/code)_` after a `---` rule, and writing the description again does not stop it (probed: the answer to the write already carries it). The project's `CLAUDE.md` or the user may not want it, and the `no-attribution` hook cannot help: it runs before a command, in the session that has the hook, and the kit is not installed in the cloud. So remove it here, from this machine, whose `gh` does not pass through that proxy, once the child has reported (or stopped) and is no longer writing, for each pull request a cloud session wrote (a child's, the story's) before you merge or report it. Only that exact footer goes, wherever it stands (a child that rewrites a description it read back can leave older ones before its `KK-REPORT` block), and a trailing "Generated with Claude Code" line with its session link; the text before and after it is kept, and nothing is written when there is no footer or a read fails (a description is never replaced by an empty one):

    ```bash
    repo=OWNER/REPO; n=PR_NUMBER; f=$(mktemp)
    if gh api "repos/$repo/pulls/$n" --jq '.body // ""' > "$f.old" \
      && gh api "repos/$repo/pulls/$n" --jq '(.body // "") | gsub("(\\r?\\n)*---\\r?\\n(\\r?\\n)*_Generated by \\[Claude Code\\]\\(https://claude\\.ai/code\\)_[ \\t]*"; "") | sub("(\\r?\\n)+(🤖 )?Generated with \\[Claude Code\\]\\(https://claude\\.com/claude-code\\)(\\r?\\n)*(https://claude\\.ai/code/session_\\S+)?\\s*$"; "")' > "$f.new" \
      && [ -s "$f.new" ]; then
      [ "$(wc -c < "$f.new" | tr -d ' ')" -lt "$(wc -c < "$f.old" | tr -d ' ')" ] && gh api -X PATCH "repos/$repo/pulls/$n" -F body=@"$f.new" --jq '.html_url'
    else echo "could not read the description of pull request $n: nothing written" >&2; fi
    rm -f "$f" "$f.old" "$f.new"
    ```

    The footer goes only when the new text is shorter than the old, so a failed or odd read never writes. A cloud session that merges its own pull request has already merged by then: the description is edited after the merge all the same, which does not change a commit. Where the project squashes under the pull request description (not under the commit messages), the footer is already in the commit: do not let a cloud session merge there, merge from this machine after removing it. A description edited later by a cloud session gets the footer again, so run this last.
  - **A child already in progress** (its run stopped at a limit or on a failed criterion): send it back to the session that ran it if that session still exists (its work log names a headless run's session and worktree; resume it as above). Otherwise start a new session in the child's existing worktree, not a new one (a headless run: `cd` into it and run without `--worktree`; the desktop app: that folder, without a new worktree), with a brief that overrides `kk-ship`'s Phase 1 approval gate (skip Phase 1: no read-back, no questions, no brainstorm, no new plan and no plan mode, starting in Phase 2); the new session re-reads the whole Docs page PAGE (`For shipping`, `Interface`, `The tests`, `Out of scope`, `Open questions`, and its heading S), its work log and the existing diff, and continues that run; do not write a new plan for it.
  - **The story's own run:** this conversation does not build or fix the story's pull request. When every child's pull request is merged into the story branch and none is still open against it, message the story's waiting session to go on (desktop app), or else start one more session the way a child's is started (on this machine or in the cloud, as the user chose), and give it this brief, whole, with the same terms as the children's: "Run `kk-ship` on STORY, skipping Phase 1 as in the children's brief and starting at Phase 2. The head is the story branch `story/KEY-slug`: do not create another branch. The base is the main branch. Build nothing but the project's release or version step, the fixes the checks ask for, and fixes for the items logged open on the story ticket that this story caused (read them on the story ticket and in the reports of the children's pull requests). What shipped before the story is listed for the user, and the merge into the main branch waits for their word. Open one pull request from the story branch to the main branch with the title `KIND(STORY-in-lower-case): TITLE`, KIND being what the project's release rules need (`feat`, `fix`...), and Release notes written from the children's pull requests. The charter for the tester is the plan page's `Story journeys`: run them once, as the user, on the integrated branch, with one targeted tester run. Then the advisor on the whole story diff, CI on the final head, and `kk-ship`'s merge gates (step 11): merge into the main branch only if `For shipping` allows it, otherwise leave the pull request ready. Report as `kk-ship` says, ending with the `KK-REPORT` block." Wait for it as for a child. Its pull request is the one the user sees last.
  - Move the story to review when its last child is in review. Give the user, last, the story's pull request and what the run did: each child's pull request and merge, the story's merge, and every finding left open.
