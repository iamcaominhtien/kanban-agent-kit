---
name: kk-delegate
description: "Read it before you start any subagent (edit, search, test run or review): how to brief it, which model and effort to pick and when you need the user's approval, and how to check what comes back."
---
# Delegating to a subagent

Delegate only work that stands on its own and whose result you can check. Keep work you must understand in detail, work that depends on what you are still deciding, and anything small enough that the brief would be as long as the work.

## The brief

The agent sees nothing of this conversation. Write down:
1. The goal in one or two sentences, and why it is wanted.
2. The files it may change, and what it must not touch. Never give two agents that write the same files in one worktree at the same time.
3. How to know it is done: the commands to run and what they must show.
4. What you already ruled out or know, so it does not redo it.
5. What to report: what changed (files), what it ran and what it printed, what it could not do or did not verify, and any decision it made that was not obvious. A "not done" list is a report; say what is left and why.

Choose the model and effort from the table in the next section. If the edit could collide with your own, ask for an isolated worktree.

## Choosing the model and effort

Use a kit agent when one fits: its model and effort are already set. A model or effort the user already named wins. For other work, pick from this table (Claude Code, Claude 5.5 models).

| Work | Model | Start at |
|---|---|---|
| Run tests or a build, summarise a log | haiku | low |
| Search many files | haiku | medium |
| Rename or another mechanical edit | sonnet | low |
| Build a well-specified feature, re-run written test cases | sonnet | medium |
| Write test cases before a build | sonnet | high |
| Review a finished change | opus | medium (high if subtle or risky) |
| Debug across files, plan a design | opus | high (xhigh only if high falls short, and with the user's approval) |

- At spawn, `model` takes an alias only (`haiku`, `sonnet`, `opus`, `fable`), not a full id or `inherit`. On the Anthropic API they mean Haiku 5.5, Sonnet 5.5, Opus 5.5 and Fable 5.2. On other providers `haiku` is Haiku 4.5, and on Amazon Bedrock `sonnet` is Sonnet 4.5; neither takes an effort level.
- Spawn `effort` (non-fork subagents, Claude Code v2.1.292 or later) overrides the agent file's `effort`, and `CLAUDE_CODE_EFFORT_LEVEL` overrides both. This section is the instruction to set `effort` at spawn, and only when the table's level differs from the agent file's (for example `high` for a risky review sent to `kk-advisor`).
- With no `CLAUDE_CODE_EFFORT_LEVEL` or `CLAUDE_CODE_SUBAGENT_EFFORT` set, an agent file with no `effort` follows your session's level only if it uses your model; on another model that level does not apply, so set `effort` at spawn.
- At spawn, never name a model costlier than your own (haiku < sonnet < opus < fable) without the user's approval. Any table row whose model costs more than yours needs it: for a haiku caller every sonnet and opus row, for a sonnet caller every opus row.
- `kk-advisor` (its file sets opus) needs no approval to review an existing change or plan, or to give a second opinion. Sending it to draft a plan, design or debug needs approval. The other kit agents need none for the work they are for.
- Do not set `max` unless the user asks: the vendor warns it may show diminishing returns and is prone to overthinking.
- Checked against the vendor pages on 2026-12-13. Model lines change: if the user names a model or level this table does not list, follow the user.

## When it comes back

The agent's summary says what it meant to do, not necessarily what it did. Look at the real diff and run the checks yourself. Read what it said it could not verify. A claim without a command's output behind it is not yet a result. If it is wrong, say what is wrong with the evidence and send it back, or fix it yourself; do not pass the claim on.

Do not commit, push or open a pull request on its behalf unless the user asked.
