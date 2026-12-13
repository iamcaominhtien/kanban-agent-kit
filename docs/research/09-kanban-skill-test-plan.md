# 09 Test and review plan for the Kanban skill work (R4)

Written before any code. It applies what went wrong last round (tests that checked the script but not coverage; results stored as plain status; fixes never re-checked) and the KAK-11 idea: start from what the old thing could do.

## What "done" means here

1. **Parity**: for every row of `09-kanban-skill-mapping.md`, Tier 1 has a command that works, and Tier 3 is named as "stays on MCP" in `SKILL.md`, in `kb.py help` and in the switch's output. The mapping table is the source; a test reads it (or its constant in the code) and fails if a row has no command and no "stays on MCP" line.
2. **Safe switch**: turning the skill on never removes a function without saying so.
3. **Usable by an AI**: the 14 items of `09-kanban-skill-usability.md` hold, each as a case.
4. **No regression**: the existing 56 kb cases and the kanban switch cases still pass.

## Who does what

| Step | Who | Notes |
|---|---|---|
| Review of the mapping and checklist, before building | Opus advisor (read-only) | brief: the MCP tool list and the REST inventory, not my conclusions; asks "what can the MCP do that this cannot, and is each gap on purpose" |
| Test cases written first | Sonnet tester | gets the MCP tool list, the old behaviour and the checklist, not the code and not my plan; writes `test_case`s on KAK-6 (code, steps, expected), including edge cases and "try to break it" |
| Build and self-test | me | every case run with `record_run` role executor and the proof (command and output); no plain status updates |
| Independent re-run | fresh Sonnet tester | runs every case from scratch without reading my results; `record_run` role tester; a disagreement comes back to me, I fix and add a regression test, it re-runs those cases |
| Final review | Opus advisor | the diff, the tests, the coverage table, README and `SKILL.md` claims; reports, I fix, the tester re-runs what changed |
| Claims check | Haiku (cheap) | re-runs every command written in README, `SKILL.md`, `help` and the docs on a sandbox and reports the ones that differ |

Rules: subagents never edit `crates/` or `bundles/`; at most 2 agents at a time; briefs are self-contained (a finished agent cannot always be resumed).

## Case groups

| Group | Examples | Where it runs |
|---|---|---|
| Parity | every Tier 1 row has a command; every Tier 3 row is named; the lists in `SKILL.md`, `help` and the switch output are equal | unit test + tester |
| Switch | default keeps the MCP server on; `--mcp-off` turns it off and prints the Tier 3 list; `mcp` mode restores; TUI `K` does the same; nothing is written outside the project's settings; `--dry-run` shows it | `crates/kit-cli/tests/kanban.rs`, `tests/tui*.rs`, tester with a pty |
| Each new command | good input; missing, wrong or hostile input (quotes, newlines, very long text, unicode); prefix vs UUID; board app not running; board answers 404 / 422 / 500; repeated call | `tools/test_kb.py` (fake board extended with the new routes) |
| AI usage | the 14 checklist items; the haiku trial on the fake board (if you allow it) | fake board; trial script kept under `docs/research/` |
| Safety | no test writes to the real board or the real `~/.claude*`; the fake board refuses a real port | all |
| Real board | create, edit, delete a throwaway ticket in a throwaway project to check the bodies and error shapes the contract does not show | **only with your OK**; otherwise every new command is marked "verified against a fake board only" in the PR |

## Proof rules

- **Each regression test is run against the old code first and seen failing** (a note with the failing output on the case). Last round this was done for one test only.
- A case is `pass` on the board only through `record_run` (executor, then tester). A fixed case waits for a tester run before it is called checked.
- Numbers (characters, tokens) come from a script run twice, with the command written next to them.
- Anything not measured is written as not measured in the PR, README and the ticket.

## Order and gates

1. R1, R2, R3, R4 written (this folder). **Gate: you approve the mapping (R2) and the checklist (R3).**
2. Opus review of R2 and R3. Tester writes the cases.
3. Build: switch first, then the commands, then docs. Self-test.
4. Tester re-run, Opus final review, Haiku claims check.
5. Four checks (`fmt`, `clippy`, `cargo test`, `unittest`), update the PR, KAK-6 to `review` with the work log (including mistakes). No merge.
