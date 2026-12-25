---
name: kk-breakdown
description: "Break a ready ticket into pieces a newcomer can build without asking: a story with child tickets, or one task with sub-tasks. An advisor reviews; kk-ship then ships it by itself if the user agrees. Not for an idea not worked out yet."
license: MIT
---
# Break a ticket down and ship it

The result is work on the board that can be built in order, and a plan the user approved. This skill does not build anything itself: building is `kk-ship`, and it starts only when the user says so. The user decides everything that needs a decision once, in step 7; after "Create and ship" the run needs no further click: it opens the pull requests, watches and fixes CI, merges what the gates allow and reports. A session that builds a piece decides by itself what is cheap to undo; what it cannot settle comes to this conversation, not to the user, who reviews once at the end.

Use the board's `kb` commands from the `kanban-ticket` skill. If that skill is not installed or the board does not answer, read `no-board.md` in the `kk-ship` skill's folder and follow it wherever this skill says `kb`, "the board" or "Docs page": the tickets become GitHub issues, or one plan file where the user says, and the steps stay the same. Talk to the user in their language; tickets follow the project's rules.

Steps 1 to 8 are in this file, step 9 for a story in `story.md`. After a compaction, or in a new session, while a story runs, read again this file, the plan page, the story's work log, `story.md`, the run file it names, `watch.md`, and `kk-ship`'s `no-board.md` when there is no board.

## 1. Check that the ticket is ready

Read the ticket, its linked tickets and pages, what the user wrote in chat, the project's `CLAUDE.md` files, and the code the work touches. Read what was already broken down (`kb list PROJECT --parent KEY`, `kb show KEY --only tasks,ac`): break down only what is missing, never create a piece twice.

When the work comes from a design, a mock-up or an older spec, compare it with what ships before you split it: for each action, number and promise it shows, find the command, the data field or the past decision (code, git log, closed tickets) behind it. Group the mismatches by cause. Where the answer changes what the user gets, put one question per cause in the plan's open questions, with the shipped behaviour or the later decision as the default; list the rest in the plan as differences.

The ticket is ready when you can write down all four:

- **Outcome:** what changes, and for whom.
- **Criteria:** how someone who did not build it can check that it is done.
- **Scope:** what is in, and what is out.
- **Where:** the parts of the code or the docs the work touches.

The plan must also be clear enough to split: you know where one piece ends and the next begins, which part comes first, and what "done" means for each part.

Then follow items 1 to 4 of "Before writing it" in `kk-ship`'s `plan.md` (read them now; "the plan" there is the plan of step 5). They say what to look up, how to state the goal, that it stands on top of the one batch of questions, and when a raw idea goes to `kk-idea` instead.

If any of this is missing or vague and you cannot look it up, stop and ask, in detail, before you break anything down:

- Name each gap: which item is missing, or which sentence can be read two ways and what the two readings are.
- Ask one concrete question per gap, all in that batch, each with its default and what that default changes.
- Read the answers and check the list again. If a gap is still open, or an answer opened a new one, ask again. Go on only when every item is clear.
- If the user tells you to take your defaults, take them and list each one as an assumption in the plan; that is not a guess.

Never fill a gap with a guess, and never split the work to find out what it is.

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
- **How a user will try it:** the tester's part, written from the user's side and not from the code (the edge cases above are the builder's tests). It has: who uses this piece and what they want done, in one line; one to three journeys in their words, from the starting state to done, including a first run; the real surface and how to reach it in a sandbox (a server URL, a binary and a temporary home, the screenshot command and the design reference); the three to five ways this piece could leave that user stuck, misled or losing work; the existing features it could break; which of `kk-ship`'s test kinds ("Definitions" in its `SKILL.md`) apply (API, CLI, UI, data, journey, neighbours, exploratory), each other kind with "n/a: reason"; one exploratory charter, "explore X to find Y", with its minutes; and what only a person can judge.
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

- **The goal** of step 1 opens it.
- **One `##` section per piece,** titled with the piece's name; its pictures and longer text go there.
- **The shape and why.**
- **The pieces, in order:** title, criteria with checks, what each waits for, and its draft.
- **Interface:** for each piece, what the user will see or type (commands, flags, keys, files, output fields) with their names. `kk-ship`'s test cases are written against these names.
- **The tests:** for each piece, two lists. Dev tests (the builder's): the behaviour its unit and integration tests must show and the edge kinds its inputs have. Acceptance (the tester's): the piece's "How a user will try it", as written in its draft; one case per named risk unless a journey or kind case already covers it. For a story, also **Story journeys**: one to three journeys across the pieces once they are merged together, which the story's own run (`story.md`) tests.
- **Out of scope:** what you left out on purpose.
- **Open questions,** each with your default.
- **For shipping,** what `kk-ship` needs approved before it builds, so the user decides it once here:
  - the answer to "what would make you reject this even if every criterion passes?" (asked in the batch of step 1; with no batch, ask it with the open questions);
  - roles with model and effort, minutes per run times the planned runs, money, and the minute limit per piece and for the story's own run. The builder is a session with this conversation's model and effort, both written down by name (the effort from `$CLAUDE_EFFORT` or the harness's session details; when neither shows it, `high`, listed as an assumption), unless the user named others;
  - what the project's CI runs on a pull request and which suites it does not ("Definitions" in `kk-ship`'s `SKILL.md`);
  - what the run may do without asking (commit, push, open the pull request, move the ticket to review), and what it may merge: each child's pull request into the story branch, and the story's (or the single task's) pull request into the main branch, which may publish a release; the merge gates are step 11 of `kk-ship`'s `finish.md` (read it now), which are lighter for the story branch than for the main branch; and that this conversation may extend, split or postpone a piece, open the ticket for a part it splits off, and close the pull request of a postponed piece (its branch stays), delete the `kk/` run-files branch, and with `Run: autonomous` start the headless runs and remove the worktrees they made;
  - the open-findings rule (section 10 of `kk-ship`'s `plan.md`, read it now) and "Deciding without the user" (its `SKILL.md`), with its step 7 rule (same file) for severe behaviour that the plan or design asks for (the safe choice is built and listed) and its step 11 exception (`finish.md`) for what already ships. List what the story will leave for the final review: choices made, differences from the design, open findings;
  - **Fast mode** (only when the user asks to ship with fewer checks; never choose it yourself): write `Mode: fast`, the steps it skips and what that risks (`kk-ship`'s `fast-mode.md`), builder and advisor only under roles, and for each piece the edge kinds from "Definitions" in `kk-ship`'s `SKILL.md` that apply (plus the user's scenarios word for word). Require a project with CI and a draft pull request in allowed actions. Do not plan fast mode for a piece that writes settings or configuration outside the project or in `~/.claude*`, touches CI workflows or release tooling (not version files and changelog), renames, removes or changes the type or meaning of a `--json` field or any other public interface, or whose main behaviour is something a person sees (a screen, a terminal UI, an animation) that the builder's tests cannot show; offer the normal loop for that piece instead.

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

- **Create and ship:** create the pieces on the board, then run `kk-ship`. Ask the questions below in the same message, each with its default, so the user decides once and the run never asks again:
  - **Merge:** may the run merge each child's pull request into the story branch by itself when `kk-ship`'s merge gates (step 11 of its `finish.md`) hold (default: yes)? May it also merge the story's (or, for one task, the task's) pull request into the main branch by itself under `kk-ship`'s stricter gates for the main branch (default: no; say that this may publish a release)? Without the second yes the run stops at a ready pull request and the user merges it.
  - **Fully autonomous** (only for a story, and only when `claude --version` works here; otherwise say why it is not offered)? Say what each answer means. **Yes**: I run every piece myself in the background on this machine, answer and restart them, merge what you allow below, and come back once with the final report. You cannot watch or approve a piece while it runs; a risky command is refused, not asked. This machine and this conversation must stay on (in a cloud session, work not pushed yet can be lost if the machine is taken back). **No** (the default): each piece is its own session, which you can open, watch and step into. Yes does not widen what may be merged. With yes, do not ask Where. Write `Run: autonomous` or `Run: watched` in `For shipping`.
  - **Where** (when not autonomous): on this machine (a new session per ready child, its own worktree), or in Claude's cloud sessions (nothing runs here, but the sessions share the plan's usage limits, have no board, and a piece whose cases need an image or video attached as evidence still runs here; on a public repository also say that the plan text is published on GitHub in a branch while it runs (`run-cloud.md` has the visibility check); default: this machine). One yes covers every session of this story, a restarted one included; do not show a count or an estimate, and do not ask again.
- **Create only:** create the pieces and stop.
- **Change it:** the user says what to change; fix it, send a change to the pieces or the criteria back to the advisor, and show the plan again.

With no board, also say where the tickets will go, and what a public repository publishes (`kk-ship`'s `no-board.md`, "Where the record goes").

A question that is not answered yet is not a yes. Picking one of the first two takes the defaults of the open questions and of the questions above that were not answered. Do not create tickets, items or pages on the board before the user picks one of the first two. The step-4 work-log line naming the drafts folder is the one exception.

## 8. Put it on the board

With no board, create the tickets as `kk-ship`'s `no-board.md` says, after the same answer, and skip the `kb` commands below.

Create everything in one `kb batch -` call, so new keys flow into the later lines. Write a literal `$` in a batch line as `\$`. For a story: the type change, each child with its draft as the description (`--file`), its criteria and `--parent`, then the blockers. For one task: the type change, its sub-tasks and any missing criteria. Its description is replaced whole by `--desc` or `--file`, so never put the draft in alone: write one file with the user's text unchanged under a heading "Original request", then the draft below it, and set it with `kb edit KEY --file F`. Copy that text from the `description` field of `kb show KEY --full`: the default view cuts it short and joins its lines. After the edit, read it back the same way and check the original is there unchanged. If the batch stops, run only the lines it printed as not run; never run the whole batch again. Then:

- Save the plan on one Docs page linked to the ticket (`kb doc new`, `kb rel KEY doc PAGE`). In a story it belongs to the story, and is linked to each child too (`kb rel CHILD doc PAGE`), so a later session finds it from the child.
- Put each piece's pictures in its section of that page: a diagram with `kb diagram new`, then its link line with `kb doc edit PAGE --section S --mode append`; a screenshot with `kb upload FILE --page PAGE --section S`. Attach data files to the ticket (`kb attach KEY FILE`).
- Write a work-log line on the ticket, and on each child of a story: the shape, the pieces, the order, the plan page, and the user's choice with the date ("User chose Create and ship on YYYY-MM-DD") with the answers to the merge and where questions in the same line; write the same answers into `For shipping` on the plan page. That line records the approval on the ticket for the handoff to `kk-ship`.
- Read back and check against the plan and the drafts: `kb list PROJECT --parent KEY` (story), for each ticket `kb show KEY --full` (its whole description against the draft) and `kb show KEY --only ac,tasks,links`, and `kb doc PAGE --section S` for each piece's section with its pictures.

## 9. Ship, if the user chose it

This plan is `kk-ship`'s Phase 1, done once, here: the questions, the read-back and the approval all happen in this skill. `kk-ship` itself always runs Phase 1 unless this handoff tells it to skip it. "Create and ship" is the go, so `kk-ship` skips its Phase 1 and starts at Phase 2 when handed off from here: no read-back, no questions, no brainstorm, no new plan and no plan mode; its `plan.md` is opened only to look up section 10. Read the whole breakdown Docs page (or the plan file when there is no board) — `For shipping`, `Interface`, `The tests`, `Out of scope`, `Open questions`, and the piece's own `##` section — as the approved plan, and write the Phase 2 goal from it (including `Mode: fast` if `For shipping` lists it for the piece). Only items with an explicit default in `kk-ship` (model and effort as "Roles and budget" in its `SKILL.md` says, at most three tester rounds and the fourth it allows, no extra subagents, the standard open-findings rule, section 10 of its `plan.md`) may be filled in as assumptions without asking; if `Allowed without asking` or the budget is missing, stop and ask. That check comes before anything is built; after it, nothing is asked: decide as `kk-ship`'s "Deciding without the user" says (its `SKILL.md`). A piece's criteria are never changed (a split moves them unchanged).

- **One task:** run `kk-ship` on that ticket, in this conversation. Skip Phase 1 and start at Phase 2 with the handoff rule above. Its pull request goes against the main branch, and `kk-ship` merges it itself only if the user said yes to the story-or-task merge into the main branch in step 7.
- **Story:** read `story.md` beside this file now and follow it. It names the file for the way the children run (`run-desktop.md`, `run-terminal.md` or `run-cloud.md`), and `watch.md` for waiting.
