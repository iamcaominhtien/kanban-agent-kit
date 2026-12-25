# Testing by affected area

How a tester tests each area is in its own file, `kk-tester-execute`. In fast mode the builder runs every case, the related unit tests and the scripts of the affected areas (`fast-mode.md`); nothing is marked P0 or `severe`, Triage does not apply and no flow becomes a script.

## The self-test, in this order

1. **Every P0 case** (one that other cases need before they can start). A P0 case that fails is fixed before anything else is run, its own regression test apart.
2. The unit tests related to the change.
3. The existing scripts of every affected area.
4. One check per criterion. A case or script that already ran and shows it counts.
5. Every case the writer marked `severe` (Severity in `SKILL.md`).

The other cases are the tester's. Do not start step 3 while one of these fails because of this change; one you cannot fix is stuck (Stop rules). One that fails the same way on the merge-base commit, or cannot run here, does not hold it: log that run and name it in the tester's brief.

## The affected areas

At step 2, and again after the advisor's fixes, list every path the change touches (`git diff --name-only` against the merge base, plus new files) with its row's areas in the map; a path no row matches gets `no area` (only in a project with a map), a test or script has the area it tests, and a file no program or test reads gets `text only`. Then one line per area: the behaviour this change alters, or `shares changed code`; its script with the command and your result, or `no script`. A story's own run lists only the areas its own fixes touch. The list, the path of `docs/testing.md` and whether CI runs the E2E scripts go in the brief of tester round 1; with several testers each area and `no area` path goes to one of them, and a P0 case to every tester whose cases need it.

## The project's test map

This is `docs/testing.md` in the project; its `CLAUDE.md` holds only one line that points to it. It fits any tool: Playwright with tags, Maestro, pytest markers, CLI tests that run the real binary. Its sections:

- **Tool:** the end-to-end (E2E) tool and its folder.
- **Commands:** for one area, for everything, and for `@smoke`: the project's standing set, its main journeys and what could lose data, whatever the tool calls it. A ticket's P0 case does not join it by itself.
- **CI:** whether CI runs the E2E scripts on a pull request.
- **Areas:** a table: code path, the areas that use it (shared code has several), the script of each or `none`.
- **Triage:** three lists, `blocks`, `later` and `not a bug`; each line is a rule with a real example.

**The file lacks a section** (not Triage): add it at step 2 from what the repository shows, keep every line that is there, and list it under "For your review"; a story's child only lists the text. **There is no file:** do not create it. Affected areas are then the plan's neighbours and what uses the changed files; have the tester run every case live. Under "For your review" propose the file and the `CLAUDE.md` line, filled in from what this run looked up.

## Passed flows become scripts

Do this at step 8 (`finish.md`), after the last batch of fixes and before the commit. It is not a tester round. Past the minute limit, skip it and say so. The scripts are part of the change, like its tests.

- **Which flows:** only one that a tester passed live in this run, that will be used again and that no script covers: a main journey, or an area the map lists as `none`. A project without scripts starts with its main journeys. In a story each child records its own flows, and the story's own run only those that cross children.
- **No `docs/testing.md`, or no E2E tool:** write no script and install nothing. Name the flows and propose what is missing under "For your review", and go on with step 8.
- **Who:** a tester of the last round, or a new one. Brief: "Record these flows", their cases and proofs, the content hash with its command, the merge-base commit, the minutes, and a folder outside the repository. Copy each script you keep into the project's E2E folder, run it once there and put its name in its row of the map's Areas table. Nothing else in the project changes. For a flow without a row, and for every flow of a story's child, list the row's text in the report instead; the story's own run writes its children's rows.
- **Keep a script** only when the report shows 3 passes in a row and a fail when it should fail. That is no proof: a script that fails one time in ten still passes three runs about 73% of the time. So watch its results in CI; when CI does not run the E2E scripts, say so under "For your review".
- **A script that sometimes passes and sometimes fails is a finding** with its rate (failures of runs): it can be a real fault of the product. Do not copy it until the cause is known and fixed, whatever its later runs show. Drop the finding only when the cause is known and is the script's. Once the script or the product is fixed, it starts again at 3 passes. One that fails after you copied it, there or in CI, comes out of the project and the map; do not re-run it until it is green.
- **A finding made here,** also a flow that fails every time, follows step 7 as after a clean round when it is severe or a blocker, and major ones are then fixed with it; list any other under "For your review".
- **What the added files need:** the runs above, CI, and the advisor's last look (step 10), which compares each expected result with its case. They touch no case and start no round: the clean round and earlier reviews still count. Log the content hash before and after.
- **Later, when the interface changes,** the builder may change how a script finds an element, never its expected result: a changed one goes to the writer, as step 2 says for a case.

## Triage: what is sent back

The tester writes the rule it used beside each finding. `blocks` counts as a blocker. `later` and `not a bug` are not fixed, start no round and hold no gate, whatever their severity: log them at once and list them under "For your review" with severity and rule. With no matching line, severity decides (steps 5 and 7). A case that failed keeps its FAIL, so a merge into the main branch is then the user's.

**No line lowers a severe finding, a failed criterion or a main journey that cannot be finished.** Check that yourself before you leave a finding out; when a line tries, fix the finding and name the line in the report.

- **First use** (the file exists without Triage lines and no earlier run proposed any): ask one tester in its brief to grade a few old bugs of the project (closed tickets, fix commits). List its grades and the lines they suggest under "For your review" for the user to correct; until then they decide nothing.
- **The user corrects those lines, or grades a finding differently in a review:** put the new line, with that finding as its example, in the next pull request that is opened anyway, not in one of its own.
