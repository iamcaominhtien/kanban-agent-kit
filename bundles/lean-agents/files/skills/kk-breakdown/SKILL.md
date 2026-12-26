---
name: kk-breakdown
description: "Break a ready ticket into pieces a newcomer can build without asking: a story with child tickets, or one task with sub-tasks. An advisor reviews; kk-ship then ships it by itself if the user agrees. Not for an idea not worked out yet."
license: MIT
---
# Break a ticket down and ship it

This skill does not build anything itself: `kk-ship` does, only when the user says so. The user decides once, in step 7; after "Create and ship" the run needs no click. What a session that builds a piece cannot settle comes to this conversation.

Use the board's `kb` commands (`kanban-ticket` skill). If that skill is not installed or the board does not answer, read `no-board.md` in the `kk-ship` skill's folder and follow it wherever this skill says `kb`, "the board" or "Docs page" (tickets become GitHub issues or one plan file; the steps stay the same). Talk to the user in their language; tickets follow the project's rules.

Steps 1 to 8 are in this file, step 9 for a story in `story.md`. After a compaction, or in a new session, while a story runs, read again this file, the plan page, the story's work log, `story.md`, the run file it names, `watch.md`, and `kk-ship`'s `no-board.md` when there is no board.

## 1. Check that the ticket is ready

Read the ticket, its links, what the user wrote in chat, the project's `CLAUDE.md` files, and the code the work touches. Break down only what is missing (`kb list PROJECT --parent KEY`, `kb show KEY --only tasks,ac`), never create a piece twice.

When the work comes from a design, a mock-up or an older spec, compare it with what ships before you split it: find what is behind each action, number and promise it shows: a command, a data field or a past decision (code, git log, closed tickets). A mismatch that changes what the user gets is an open question of the plan (not of the batch), one per cause, with the shipped behaviour or the later decision as its default; the rest is listed as differences.

The ticket is ready when you can write down all four:

- **Outcome:** what changes, and for whom.
- **Criteria:** how someone who did not build it can check it.
- **Scope:** what is in, and what is out.
- **Where:** the code or docs it touches.

The plan must also be clear enough to split: where each piece ends, which comes first, and what "done" means for each.

Then follow items 1 to 5 of "Before writing it" in `kk-ship`'s `plan.md` (read them now; item 2 hands a raw idea to `kk-idea`). There "the plan" is the plan of step 5, "section 3" its criteria, "Check these first" its open questions, and "item 1" this step. List the gaps before you send the batch.

If any of the four items or the split is missing or vague and you cannot look it up, stop and ask, in detail, before you break anything down:

- Name each gap: the missing item, or the sentence that can be read two ways, with both readings.
- Ask one concrete question per gap, all in that batch, each with its default and what that default changes.
- If a gap is left or opened by the answers, ask again. Go on only when every item is clear.
- If the user tells you to take your defaults, take them and list each one as an assumption in the plan.

Never fill a gap with a guess, and never split the work to find out what it is.

## 2. Choose the shape

- **Story:** when two or more parts can each be built and checked on their own, each in its own pull request, so that they are built side by side. The ticket becomes the story (`kb edit KEY --type story`); each part becomes a child ticket (`kb new PROJECT "title" --parent KEY`).
- **One task with sub-tasks:** everything else. The ticket stays one ticket (`kb edit KEY --type task` unless it is a bug); its build steps are sub-tasks on it (`kb task KEY add ...`) and its criteria stay on it.

Say in one sentence which shape you chose and why, naming the parts. Words like "large" or "complex" are not a reason.

## 3. Split the work

For a story, each child ticket:

- **Has one result that can be checked** on its own: a command that works, a screen that shows, a test that passes. "Write the models" is a step inside one, not a child.
- **Has its own criteria**, each with its check (step 4).
- **Fits in one pull request.**
- **Names what it waits for,** the exact thing: a command, a field, a table ("waits for A: the field `total_ms`"). Then B is blocked by A (`kb rel B block A`). If you cannot name the thing, there is no wait. Editing the same file is not a wait. Two children that change the same behaviour in different directions are a wait: the later one waits, and names the behaviour.

**A shared interface or data shape** that two or more children need is a small child of its own that goes first: the shape with its error cases and sample data, and nothing that uses it.

For one task, the sub-tasks are the build steps in order, each finished and checked before the next.

A child that only one other child needs folds into that one.

## 4. Write each piece so anyone can build it

The bar: someone who has seen neither this conversation nor the code can build the piece from its ticket alone, without asking or guessing. Write the full text of each ticket now, as one draft file per ticket in the original ticket's board folder (`kb workspace KEY` prints its path; without a board, the folder of the plan file). Log its path. Each draft has these parts, in this order; a part that does not apply says "None":

- **Why:** the problem and who it is for, in two or three sentences.
- **Where:** the exact files (with paths), commands, screens or pages to change, and what to read first.
- **Steps:** numbered, in order. Each says what to change and how to see that it worked. For one task, each step's title is one sub-task.
- **Examples:** a real input and the exact output or screen it gives. Longer data goes in a sample file attached to the ticket.
- **Edge cases:** for each that applies, what must happen: empty, wrong or very large input, a run interrupted halfway, a second run, no permission, the user's own data in the way.
- **How a user will try it:** the tester's part: the whole user charter that section 6 (Tests) of `kk-ship`'s `plan.md` lists (read it now), with the user's scenarios, the reference and the states named after it, written from the user's side and not from the code (the edge cases above are the builder's tests). For a child that only makes a shared interface or data shape, the user is the child that waits for it: the tester calls it from outside the repository with the sample data and each error case, and reports what is missing, named differently or unclear.
- **Do not touch:** what is out of scope for this piece, and what another piece does.
- **Criteria:** each with its check: the command or steps, and the exact result to expect. Say where each check can run: if the place chosen in step 7 lacks a tool it needs, name who runs it and when, or run that piece on this machine.
- **Links:** this piece's section of the plan page (its pictures are there), the tickets it waits for and the exact thing it needs from each, the docs it relies on.

Add a picture beside words that are hard to follow, never instead of them. Pictures live on the plan's Docs page, in a section named after the piece.

- **A diagram** for a flow, an order, branches, states or more than three parts that talk to each other. Read the `kanban-ticket` skill's `diagram-guide.md` first; draw it as a `.drawio` file next to the draft.
- **A screenshot** for anything the user sees on a screen: the current screen, marked where it changes. For a screen that does not exist yet, sketch it in text.
- **A sample data file** for input, output or a config of more than a few lines, next to the draft.
- **A longer text** (a design, a reference, a decision) goes in the piece's section of the plan page.

Write plainly:

- Define each term the first time it appears.
- Name the thing: no "it", "as discussed", "the usual way", "etc." or "and so on".
- One idea per bullet. A number is measured or has a source.

Then read each draft as that newcomer: can they start, finish and tell they are done? Fix every place where they would have to ask.

## 5. Write the plan

Write the plan, next to the drafts:

- **The goal** of step 1 opens it.
- **One `##` section per piece,** titled with the piece's name.
- **The shape and why.**
- **The pieces, in order:** title, criteria with checks, the exact thing each waits for, and its draft.
- **What runs side by side** (a story): the waves (the children that start together), the longest chain of waits (how many pieces run one after the other), and each file that several children edit. When they add to one list or table, each adds a line of its own, so that a conflict only joins lines.
- **Interface:** for each piece, the names of what the user will see or type (commands, flags, keys, files, output fields).
- **The tests:** for each piece, two lists. Dev tests (the builder's): the behaviour they must show and the edge kinds its inputs have. Acceptance (the tester's): the piece's "How a user will try it", as written in its draft; one case per named risk unless a journey or kind case already covers it. For a story, also **Story journeys**: one to three journeys across the merged pieces, which the story's own run (`story.md`) tests.
- **Out of scope.**
- **Open questions,** each with your default.
- **For shipping,** what `kk-ship` needs approved before it builds:
  - the answer to "what would make you reject this even if every criterion passes?" (asked in the batch of step 1; with no batch, ask it with the open questions);
  - roles with model and effort, minutes per run times the planned runs, money, and the minute limit per piece and for the story's own run;
  - for a story, **the model and effort of each session** that builds a piece, and of the story's own run: choose them to suit that work, do not copy this conversation's. Name this conversation's model, then one line each with the reason ("KAK-12: sonnet, medium: one command, every rule in its ticket"). What the user named wins.
    - **A piece:** sonnet, medium. Opus, high when it fixes a bug whose cause is not known yet, when it settles how several other pieces work together, or when a mistake could lose or expose a user's data or money.
    - **The story's own run:** opus, high.
    - **The cap wins over both:** never a model costlier than this conversation's (order in `kk-delegate`), nor `xhigh` or `max`, without the user's yes. Where the cap lowers a choice, use this conversation's model, and ask once for the whole story, under open questions, with that as the default. After the approval stay within the cap and do not ask;
  - what the project's CI runs on a pull request and which suites it does not ("Definitions" in `kk-ship`'s `SKILL.md`);
  - what the run may do without asking (commit, push, open the pull request, for a story also its draft against the main branch after the first merge, move the ticket to review), and what it may merge: each child's pull request into the story branch, and the story's (or the single task's) pull request into the main branch, which may publish a release; the merge gates are step 11 of `kk-ship`'s `finish.md` (read it now); and that this conversation may extend, split or postpone a piece, open the ticket of a split-off part, close the pull request of a postponed one (its branch stays), and with `Run: autonomous` start the headless runs and remove their worktrees;
  - the open-findings rule (section 10 of `kk-ship`'s `plan.md`, read it now) and "Deciding without the user" (its `SKILL.md`). List what is left for the final review: choices made, differences from the design, open findings;
  - **Fast mode** (only when the user asks to ship with fewer checks; never choose it yourself): write `Mode: fast`, the steps it skips and what that risks (`kk-ship`'s `fast-mode.md`), builder and advisor only under roles, and for each piece the edge kinds from "Definitions" in `kk-ship`'s `SKILL.md` that apply (plus the user's scenarios word for word). That file also says what fast mode needs and which pieces it is not for: check each piece against it and offer the normal loop for one that does not fit.

## 6. Have it reviewed before the user sees it

Start `kk-advisor` on it before you show it to the user. Give it the ticket key, the plan and every draft with its attachments; not this conversation, and not your opinion of the plan. Ask it to read each draft as the newcomer of step 4, then check:

- **Gaps:** anything a builder would have to ask about: a step, a file, a term, an example, an edge case.
- **Ambiguity:** a sentence that can be read two ways; give both readings.
- **Checks:** a criterion without a command and an exact expected result, or that passes when the work is wrong.
- **Coverage:** something the ticket asks for that no piece does, or a piece does that nobody asked for.
- **Design against product:** a mismatch (step 1) that is neither a listed difference nor an open question.
- **Order and waits:** a piece that needs another one first but is not blocked by it; a wait that names no exact thing, or only a shared file; two pieces that change the same behaviour.
- **Model and effort:** a choice too low for the hardest part of its piece, or higher than its stated reason supports, within the cap the plan names.
- **Pictures:** where a diagram, screenshot or data sample would remove a question.
- **User view:** a missing journey of a real user, a way to get stuck that the charter skips, a test kind marked wrongly as applicable or "n/a".

Fix every finding in the drafts and the plan. A finding that needs a fact only the user has becomes an open question. If the fixes changed the pieces, their order or a criterion, send the changed parts back to the same advisor once. Fix what you can of what that second pass still finds; show the rest to the user as open.

## 7. Ask the user

Show the user the plan and the drafts, in chat or the harness's plan feature, with a short list of what the review found and how each finding was fixed. Then ask one question with these choices:

- **Create and ship:** create the pieces on the board, then run `kk-ship`. Ask the questions below in the same message, each with its default, so the user decides once and the run never asks again:
  - **Merge:** may the run merge each child's pull request into the story branch by itself when `kk-ship`'s merge gates (step 11 of its `finish.md`) hold (default: yes)? May it also merge the story's (or, for one task, the task's) pull request into the main branch by itself under `kk-ship`'s stricter gates for the main branch (default: no; say that this may publish a release)? Without the second yes the run stops at a ready pull request and the user merges it.
  - **Fully autonomous** (only for a story, and only when `claude --version` works here; otherwise say why it is not offered)? **Yes**: I run every piece in the background on this machine, answer and restart them, merge what you allow, and come back once with the final report. You cannot watch or approve a piece while it runs; a risky command is refused, not asked. This machine and this conversation must stay on (in a cloud session, unpushed work can be lost if the machine is taken back). **No** (the default): each piece is its own session, which you can open, watch and step into. Yes does not widen what may be merged. With yes, do not ask Where. Write `Run: autonomous` or `Run: watched` in `For shipping`.
  - **Where** (when not autonomous): on this machine (a new session per ready child, its own worktree), or in Claude's cloud sessions (nothing runs here, but the sessions share the plan's usage limits, have no board, and a piece whose cases need an image or video attached as evidence still runs here; on a public repository anyone can read the cases and results in their pull requests; default: this machine). A cloud child needs the kit installed in its environment, by the setup script or the repository's own `.claude/`. You know that only when the user says so, or when this session is itself a cloud one that has the `kk-ship` skill: say so in the question; otherwise the children run on this machine. One yes covers every session of this story, a restarted one included; do not show a count or an estimate, and do not ask again.
- **Create only:** create the pieces and stop.
- **Change it:** fix what the user names, send a change to the pieces or criteria back to the advisor, and show the plan again.

With no board, also say what `kk-ship`'s `no-board.md` ("Where the record goes") asks.

A question that is not answered yet is not a yes. Picking one of the first two takes the defaults of the open questions and of the questions above that were not answered. Do not create tickets, items or pages on the board before the user picks one of the first two. The step-4 work-log line is the one exception.

## 8. Put it on the board

With no board, create the tickets as `kk-ship`'s `no-board.md` says, after the same answer, and skip the `kb` commands below.

Create everything in one `kb batch -` call, so new keys flow into the later lines (write a literal `$` as `\$`). For a story: the type change, each child with its draft as the description (`--file`), its criteria and `--parent`, then the blockers. For one task: the type change, its sub-tasks and any missing criteria. `--desc` and `--file` replace the description whole, so never put the draft in alone: write one file with the user's text unchanged under a heading "Original request", then the draft, and set it with `kb edit KEY --file F`. Copy that text from the `description` field of `kb show KEY --full` (the default view cuts it short). After the edit, read it back the same way and check the original is there unchanged. If the batch stops, run only the lines it printed as not run; never run the whole batch again. Then:

- Save the plan on one Docs page linked to the ticket (`kb doc new`, `kb rel KEY doc PAGE`). In a story it is linked to each child too (`kb rel CHILD doc PAGE`).
- Put each piece's pictures in its section of that page: a diagram with `kb diagram new`, then its link line with `kb doc edit PAGE --section S --mode append`; a screenshot with `kb upload FILE --page PAGE --section S`. Attach data files to the ticket (`kb attach KEY FILE`).
- Write a work-log line on the ticket, and on each child of a story: the shape, the pieces, the order, the plan page, the user's choice with the date ("User chose Create and ship on YYYY-MM-DD") and the answers to the merge and where questions; write these answers into `For shipping` on the plan page too.
- Read back and check against the plan and the drafts: `kb list PROJECT --parent KEY` (story), for each ticket `kb show KEY --full` (its whole description against the draft) and `kb show KEY --only ac,tasks,links`, and `kb doc PAGE --section S` for each piece's section with its pictures.

## 9. Ship, if the user chose it

This plan is `kk-ship`'s Phase 1, done once, here. "Create and ship" is the go, so `kk-ship` skips its Phase 1 and starts at Phase 2: no read-back, no questions, no brainstorm, no new plan and no plan mode; its `plan.md` is opened only to look up section 10. Read the whole breakdown Docs page (or the plan file when there is no board) as the approved plan, and write the Phase 2 goal from it (including `Mode: fast` if `For shipping` lists it for the piece). Only items with an explicit default in `kk-ship` ("Roles and budget" in its `SKILL.md`, section 10 of its `plan.md`) may be filled in as assumptions without asking; if `Allowed without asking` or the budget is missing, stop and ask. That check comes before anything is built; after it, nothing is asked: decide as `kk-ship`'s "Deciding without the user" says (its `SKILL.md`). A piece's criteria are never changed (a split moves them unchanged).

- **One task:** run `kk-ship` on that ticket, in this conversation. Skip Phase 1 and start at Phase 2 as above. Its pull request goes against the main branch, and `kk-ship` merges it only if the user said yes to that in step 7.
- **Story:** read `story.md` beside this file now and follow it.
