# Testing by affected area

The steps are in `SKILL.md`. How a tester tests each area and uses the Triage lines is in its own file, `kk-tester-execute`; which cases are P0 is marked by `kk-tester-writer`. In fast mode there is no tester: only "The self-test, in this order" and the map apply.

## The self-test, in this order

Record each run of a case as step 2 says.

1. **Every P0 case** (one that other cases need before they can start). A P0 case that fails is fixed before anything else is run.
2. The unit tests related to the change.
3. The existing scripts of every affected area.
4. One check per criterion. A case or script that already ran and shows the criterion is that check.
5. Every case the writer marked `severe` (its failure would lose data, leak a secret and the like).

The other cases are the tester's. Hand over nothing while one of these fails; one you cannot fix is stuck (Stop rules).

## The affected areas

Before step 4, after the advisor's fixes, list every path the change touches (`git diff --name-only` against the merge base), new files too, each with the areas its row in the map names; a path no row matches gets `no area`, and one that no program or test reads gets `text only`. Then one line per area: the behaviour this change alters, or `shares changed code`; its script with the command and your result, or `no script`. This list, the path of `docs/testing.md` and whether CI runs the E2E scripts go in every tester's brief; with several testers each P0 case goes to every tester whose cases need it.

## The project's test map

`docs/testing.md` in the project is its test map; the project's `CLAUDE.md` holds only one line that points to it. It fits whatever the project tests with: Playwright with tags, Maestro, pytest markers, CLI tests that run the real binary. It has these sections:

- **Tool:** the end-to-end (E2E) tool and the folder of its scripts.
- **Commands:** for one area, for everything, and for `@smoke`: the project's standing set, its main journeys and what could lose data, whatever the tool calls it. A ticket's P0 case does not join it by being P0.
- **CI:** whether CI runs the E2E scripts on a pull request.
- **Areas:** a table: code path, the areas that use it (shared code has several), the script of each or `none`.
- **Triage:** three lists, `blocks`, `later` and `not a bug`; each line is a rule with a real example from this project.

**The file lacks a section** (Triage apart, see below): add it from what the repository shows, keep every line that is there, and list it under "For your review". **There is no file:** do not create it. Take the affected areas from the plan's neighbours and from what uses the changed files, and have the tester run every case live. Under "For your review" propose the file, filled in from what this run looked up.

## Triage: what is sent back

The tester writes the rule it used beside each finding. `blocks` counts as a blocker. `later` and `not a bug` are not fixed and start no round: list them under "For your review" with their rule. With no matching line, steps 5 and 7 decide by severity. A case that failed keeps its FAIL, and the merge gates count it.

**No line lowers a severe finding, a failed criterion or a main journey that cannot be finished.** Check that yourself before you leave a finding out; when a line tries, fix the finding as its severity says and name the line in the report.

- **First use** (no Triage lines yet): name a few old bugs of the project in the tester's brief (closed tickets, fix commits) and ask it to grade them. List its grades and the lines they suggest under "For your review" for the user to correct; until then they decide nothing.
- **The user grades a finding differently in a review:** put the new line, with that finding as its example, in the next pull request that is opened anyway, not in one of its own.
