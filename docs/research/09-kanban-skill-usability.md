# 09 Using the Kanban skill well: what the AI needs, not only fewer tokens (R3)

Status: **checklist drafted; the measured trial is not run** (it needs your OK to run `claude -p --model haiku`, see the end). Nothing here is built.

## What is known about how the skill is used today

- A scan of this repository's own session transcripts (the main session and its 19 subagent files) found about 13 real `kb.py` calls (`log`, `show`, `ac`, `task`), **all typed by me, the builder**, who wrote the script. No model has yet found the skill by itself from its listing line, read `SKILL.md` and used it on a task.
- So there is no evidence either way on whether a model follows the skill as well as it follows the typed MCP schemas. The earlier statement "56 test cases pass" says the script is right, not that it is easy to use.
- The 56 cases also did not include one question that matters for an AI: what happens on the **second** call when the first one was wrong or repeated.

## Checklist the skill must meet (each item becomes a test case)

Where the MCP gives something for free (a typed schema, an enum, a required field), the skill has to give the same by other means.

**Finding and choosing**
1. The skill's one-line listing says what it can do and what it cannot (`create, edit, find, read, record on tickets; docs, branches and AI runs: MCP`), so a model does not try the skill for docs.
2. `kb.py help` prints every command on one screen, under 25 lines. An unknown command prints "did you mean X" and that same short help, not an error dump.

**Shape of the commands**
3. One grammar: the same words in the same order for comment, log, criterion, sub-task and test case (`NOUN KEY add|N done|N rm`). A model that has seen one can guess the others.
4. Enums are checked and listed in the error (`--kind` takes: investigation, fix_attempt, ...; status takes: backlog, todo, ...). Nothing is silently accepted.
5. The project can be given by prefix (`KAK`) or by id; a ticket by key (`KAK-6`, also `kak-6`).
6. Long or odd text (quotes, newlines, backticks) goes through `--file F` or stdin, never needs shell escaping. Every text command has it.

**Output**
7. A write prints one line with the key and the id of what it made or changed (`ok KAK-6 ac 4 added`), enough for the next call without a `show`.
8. A read prints what a decision needs and nothing else; a list says how many were left out and the flag to see them.
9. Numbers (`N`) are the ones the last `show` printed. If the list changed since (someone added an item), the command refuses with "ac 4 is now 'xxx', not 'yyy'" when the text was given, instead of ticking the wrong one.

**Errors and retries**
10. An error says what went wrong, then the command that would work. Exit code 2 = the call was wrong, 3 = the board refused (conflict, status rule), 1 = the board is not reachable (and it says "start the board app").
11. A repeated call is safe: `start` on an in-progress ticket, `ac N done` on a done one, `status` to the same status print "no change" and exit 0. `add` twice with the same text on the same ticket warns "already there" and adds nothing unless `--again`.
12. A refused action names the rule (`done` is not set by the skill; the user closes the ticket).

**Honesty**
13. Every command in `SKILL.md` exists, and every command in the script is in `SKILL.md` or `help` (a test reads both).
14. `SKILL.md` stays short: target at most 2,000 characters now (1,442 today); the long rules live in `help`, which costs nothing until it is asked for.

## Trial (not run): can a cheap model use it?

Needs your OK: it runs `claude -p --model haiku` in a temp project on a **fake board** (the `tools/test_kb.py` fake, extended), never on your real board, as in the earlier measurement.

- 5 tasks: (1) create a ticket with two criteria, (2) log progress and tick one, (3) fix a criterion written wrongly, (4) find a ticket by two words and read it, (5) finish it.
- The MCP cannot be tried offline against a fake board, so the comparison is **the skill before and after** the changes (today's skill cannot do tasks 1, 3 and 4: that is the baseline).
- Record per run: finished or not, number of commands, number that failed or were repeated, result characters, input tokens. 2 runs per task; a result is written down only if both runs agree on finished or not.
- Not measured: the real MCP on the real board (it would write to it), and models other than haiku.

## Decisions this checklist asks of you

- Item 3 (rename to one grammar, old names kept as aliases) and item 11 (`add` twice is refused unless `--again`) change today's behaviour. Both are in the questions of `09-kanban-skill-mapping.md`.
