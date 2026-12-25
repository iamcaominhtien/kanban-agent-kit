# Testing by affected area

How a tester tests each area is in its own file, `kk-tester-execute`. In fast mode the builder runs every case (`fast-mode.md`), the related unit tests and the scripts of the affected areas; nothing is marked P0 or `severe`, and Triage does not apply.

## The self-test, in this order

1. **Every P0 case** (one that other cases need before they can start). A P0 case that fails is fixed before anything else is run, its own regression test apart.
2. The unit tests related to the change.
3. The existing scripts of every affected area.
4. One check per criterion. A case or script that already ran and shows it counts.
5. Every case the writer marked `severe` (Severity in `SKILL.md`).

The other cases are the tester's. Do not start step 3 while one of these fails because of this change; one you cannot fix is stuck (Stop rules). One that fails the same way on the merge-base commit, or cannot run here, does not hold it: log the run that shows it and name it in the tester's brief.

## The affected areas

At step 2, and again after the advisor's fixes, list every path the change touches (`git diff --name-only` against the merge base, plus new files) with the areas its row in the map names; a path no row matches gets `no area` (only in a project with a map), a test or script has the area it tests, and a file no program or test reads gets `text only`. Then one line per area: the behaviour this change alters, or `shares changed code`; its script with the command and your result, or `no script`. A story's own run lists only the areas its own fixes touch. The list, the path of `docs/testing.md` and whether CI runs the E2E scripts go in the brief of tester round 1; with several testers each area and each `no area` path goes to one of them, and a P0 case to every tester whose cases need it.

## The project's test map

This is `docs/testing.md` in the project; its `CLAUDE.md` holds only one line that points to it. It fits any tool: Playwright with tags, Maestro, pytest markers, CLI tests that run the real binary. Its sections:

- **Tool:** the end-to-end (E2E) tool and its folder.
- **Commands:** for one area, for everything, and for `@smoke`: the project's standing set, its main journeys and what could lose data, whatever the tool calls it. A ticket's P0 case does not join it by itself.
- **CI:** whether CI runs the E2E scripts on a pull request.
- **Areas:** a table: code path, the areas that use it (shared code has several), the script of each or `none`.
- **Triage:** three lists, `blocks`, `later` and `not a bug`; each line is a rule with a real example.

**The file lacks a section** (Triage apart, see below): add it at step 2 from what the repository shows, keep every line that is there, and list it under "For your review"; a story's child only lists the text. **There is no file:** do not create it. Take the affected areas from the plan's neighbours and from what uses the changed files, and have the tester run every case live. Under "For your review" propose the file and the `CLAUDE.md` line, filled in from what this run looked up.

## Triage: what is sent back

The tester writes the rule it used beside each finding. `blocks` counts as a blocker. `later` and `not a bug` are not fixed, start no round and hold no gate, whatever their severity: log them at once and list them under "For your review" with severity and rule. With no matching line, steps 5 and 7 decide by severity. A case that failed keeps its FAIL, so a merge into the main branch is then the user's.

**No line lowers a severe finding, a failed criterion or a main journey that cannot be finished.** Check that yourself before you leave a finding out; when a line tries, fix the finding and name the line in the report.

- **First use** (the file exists without Triage lines and no earlier run proposed any): name a few old bugs of the project in one tester's brief (closed tickets, fix commits) and ask it to grade them. List its grades and the lines they suggest under "For your review" for the user to correct; until then they decide nothing.
- **The user corrects those lines, or grades a finding differently in a review:** put the new line, with that finding as its example, in the next pull request that is opened anyway, not in one of its own.
