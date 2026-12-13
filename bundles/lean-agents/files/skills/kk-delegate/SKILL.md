---
name: kk-delegate
description: "How to hand a coding task to a subagent and what to take back: the brief, the report, isolation, and checking the result yourself. Read it before delegating work that changes files."
---
# Delegating a coding task

Delegate only work that stands on its own and whose result you can check. Keep work you must understand in detail, work that depends on what you are still deciding, and anything small enough that the brief would be as long as the work.

## The brief

The agent sees nothing of this conversation. Write down:
1. The goal in one or two sentences, and why it is wanted.
2. The files it may change, and what it must not touch. Never give two agents that write the same files at the same time.
3. How to know it is done: the commands to run and what they must show.
4. What you already ruled out or know, so it does not redo it.
5. What to report: what changed (files), what it ran and what it printed, what it could not do or did not verify, and any decision it made that was not obvious. A "not done" list is a report; say what is left and why.

Choose the model and effort for the task: a mechanical edit can use a cheaper model and low effort; a design-heavy or subtle change needs a stronger one and higher effort. If the edit could collide with your own, ask for an isolated worktree.

## When it comes back

The agent's summary says what it meant to do, not necessarily what it did. Look at the real diff and run the checks yourself. Read what it said it could not verify. A claim without a command's output behind it is not yet a result. If it is wrong, say what is wrong with the evidence and send it back, or fix it yourself; do not pass the claim on.

Do not commit, push or open a pull request on its behalf unless the user asked.
