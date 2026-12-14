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
  - the open-findings rule from `kk-ship`.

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
- Write a work-log line on the ticket, and on each child of a story: the shape, the pieces, the order, the plan page, and the user's choice with the date ("User chose Create and ship on YYYY-MM-DD"). That line is how `kk-ship` knows, in a later session, that the plan is approved.
- Read back and check against the plan and the drafts: `kb list PROJECT --parent KEY` (story), for each ticket `kb show KEY --full` (its whole description against the draft) and `kb show KEY --only ac,tasks,links`, and `kb doc PAGE --section S` for each piece's section with its pictures.

## 9. Ship, if the user chose it

This plan is `kk-ship`'s Phase 1, done once, here: the questions, the read-back and the approval all happen in this skill. "Create and ship" is the go, so `kk-ship` skips its Phase 1 and starts at Phase 2: it writes its goal from this page under the ticket's own heading (a story's children each get a heading) and builds. It asks only about something this plan did not cover that is expensive or hard to undo. A change to a piece's criteria still stops it.

- **One task:** run `kk-ship` on that ticket.
- **Story:** run `kk-ship` on each child ticket in the order of the plan, one at a time, starting from the first child that is not in review yet.
  - A child already in progress (its run stopped at a limit or on a failed criterion): re-read its heading on the Docs page and continue that run; do not write a new plan for it.
  - A child starts only when every ticket it waits for is merged. The user merges and closes tickets, not you: when the next child waits on a pull request that is not merged, stop, tell the user which pull request to merge and which ticket to close (closing clears the board's blocker), and go on when they say so.
  - Move the story to review when its last child is in review.
