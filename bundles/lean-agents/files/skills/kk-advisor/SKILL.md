---
name: kk-advisor
description: "When the user asks for an advisor, a review, a second opinion or a discussion (\"spawn advisor\", \"review nhé\", \"thảo luận\"): work out from this conversation what to hand over, write the brief and start the `kk-advisor` agent (Opus, medium)."
---
# Calling the advisor

The `kk-advisor` agent sees nothing of this conversation. This skill turns the request into a brief from what is already on the table, so the user does not have to say what to review.

## 1. Find the target

Take the first that fits. A target the user named wins.

| The user says or the context shows | Target |
|---|---|
| "review", "check what I built", code changed in this session | The diff: `git diff $(git merge-base HEAD <base>)` plus untracked files, or the files you changed. Hand over the command or the paths, not a summary |
| A plan, design or proposal was just written or agreed | Its full text (the file, or paste it) and the decision it feeds |
| "discuss", "thảo luận", "what do you think", two or more options on the table | The question, each option with its cost, and your lean if you have one |
| A bug, a cause you found or a number you measured | The claim, the evidence for it, and the command that reproduces it |
| A draft a person will read (docs, PR text, errors, UI copy) | The text itself, and who reads it |

If two targets fit and they differ much (the whole branch or only the last commit, the plan or the code), ask one short question. Otherwise pick the likelier one, say which in one line and go on: a wrong guess costs one run, a question costs the user a turn.

## 2. Write the brief

Follow the brief in `kk-delegate`, with these for the advisor:
- **The decision it feeds** (merge this, pick option B, ship the plan). Without it the report has no verdict to give.
- **Facts, not your conclusion.** Say what you checked and what you ruled out. If you hold a view, name it as yours and ask the advisor to try to break it; a brief that argues for the work gets a review that agrees with it.
- **What the user said that limits the answer:** constraints, things already decided, what they dislike. The advisor cannot see them and will otherwise re-open them.
- **Only the views that fit**, by name from its prompt: how it fails, the frame (a better option, doing less), a diagnosis, tests, a first-time reader, filler. For a diff, also the files outside it that use what changed.
- **One reader:** you. Ask for the report order its prompt already sets: verdict, findings with evidence, the alternative, what it did not check.

For a discussion, give it the options, your own position with its evidence, and the strongest case against you. Ask for its position, the best argument against that position, and what would change its mind. It cannot ask you anything, so expect to answer it in step 4.

## 3. Start it

Use the Agent tool with `subagent_type: kk-advisor`, `model: opus`, `effort: medium`, in the foreground: you need the report before you answer. These are the defaults; change them only when the user names another model or level, or the change is subtle or risky enough for `effort: high` (`kk-delegate` has the table). Do not use `xhigh` or `max` without the user's approval. A user who says "spawn the advisor" has approved Opus, also for a plan, design or diagnosis that you would not otherwise send it to draft.

To ask a follow-up in the same session, `SendMessage` to the same agent; it keeps what it read. A second opinion on new work is a new brief.

If `kk-advisor` is not installed, say so and stop; do not review your own work in its place.

## 4. When it comes back

Open the files and lines it cites before you repeat a finding: it can be wrong. Mark each finding accepted, rejected or disputed, with your reason; a report accepted whole, with nothing tested, has not been read. Before you accept one that changes the approach, look for the case against it.

When a finding that changes the approach is disputed, or the user asked for a debate, send your rebuttal to the same agent with `SendMessage`: your evidence, and what would change your mind. At most two rebuttals, and only while a reply brings something new. A new argument or fact changes a position; repeating one does not.

Then tell the user, in their language:
1. The verdict and the reason that decides it.
2. The findings that stand, worst first, each with what you will do about it.
3. What you checked and found wrong in the report, if anything.
4. Where you and the advisor still disagree: both sides, your position and what decides it.
5. The decisions that stay with the user.

Findings in your own work that are in scope you fix now, with the check that shows the fix (`kk-verify`); for a review of a plan, fix the plan. A choice that is costly to undo, or an action that is hard to undo, goes to the user as one question with your recommendation (when they approved a plan or told you to decide, take the safe option and list it); a choice that is cheap to undo you take yourself and list. A finding you decide not to act on is listed with the reason, not dropped.

## Not for

A test or build run (`kk-test-runner`), a search across files (`kk-explorer`), or the review inside `kk-ship`, which has its own brief. Something you can settle with one file read does not need an advisor.
