# 09 Design: `kanban-kit kb`, the Kanban skill in Rust (approved plan)

This replaces the REST design of the earlier `09-*` notes (those stay as the record of how we got here). Facts behind it: `09-kanban-inventory.md` (findings 7 to 11, the end-to-end check on an isolated server).

## What it is

- A subcommand of the existing binary: `kanban-kit kb ...`. No Python, no `kb.py`, no helper process.
- Each command is a JSON-RPC `tools/call` POST to `http://127.0.0.1:<port>/mcp/` (answers come as `event: message` / `data: {...}`). The board's own tool code runs, so the rules, block ids and audit stay the board's. The API secret does not guard `/mcp` (source and isolated test).
- Port: `KANBAN_PORT`, else `port` in `config.json` (`KANBAN_CONFIG_DIR` respected). Needs the board server running.
- Every write sends `author` (default `Claude`, `--as NAME`) and `role` (default `Developer`) because the tools require them over this door.
- The skill (`kanban-ticket`) is `SKILL.md` only; the rest is `kanban-kit kb help`.

## Commands (one grammar)

Names resolve a project by prefix (`KAK`) or id, a ticket by key (any case).

| Area | Commands |
|---|---|
| Read | `projects`, `list [PROJECT] [--status --type --parent --q --limit --offset]`, `show KEY [--only parts] [--fields f,g]`, `docs [PROJECT]`, `doc PAGE [--section S \| --block ID]`, `search QUERY [--project P]` |
| Ticket | `new PROJECT "title" [--type --priority --desc/--file --parent --ac TEXT... --tag...]`, `edit KEY [...]`, `status KEY S`, `start KEY`, `finish KEY` (review), `rm KEY --yes`, `reopen`, `pend`, `resume`, `block KEY TARGET`, `unblock`, `link`, `unlink` |
| Items | `comment`, `log`, `ac`, `task`, `test` with `KEY add TEXT...`, `KEY N edit TEXT`, `KEY N rm [--is TEXT]`, `KEY N done\|open` (ac, task), `KEY TC-n run pass\|fail [--proof --role]` (test). Old names `ac-add`, `task-add`, `test-add`, `test-run` stay as aliases |
| Project | `project new\|edit`, `member add\|rm`, `branch add\|update\|rm\|checkout` |
| Docs | `doc-new`, `doc-edit PAGE (--section S \| --find T \| --block ID) [--mode] (--text \| --file)`, `doc-update`, `doc-move`, `doc-copy`, `doc-rm`, `doc-restore`, `doc-comment` and the thread verbs, `import` |
| Drawings, files | `diagram`, `sketch`, `canvas`, `upload` (`--file F` or base64) |
| Other | `schedule`, `knowledge`, `wait` |
| Anything | `call TOOL '{json}'` (any of the 13 tools), `tools`, `tool NAME` (schema of one tool, on demand), `doctor` |

`call` makes coverage complete by construction; named commands are shortcuts and are added until the parity test (below) lists nothing without one or a stated reason. `ai_run` is the one tool with nothing to cover: the board refuses it outside a run it started.

## Output and filters

- A write prints one line (`response=id`): `ok KAK-6 ac add <id>`.
- `list` and `show` print compact text, one line per item. Filters: `--status`, `--q`, `--only`, `--fields`, `--limit`, `--offset` with a last line `N more: --offset M`; `--cut N` shortens long text with a marker; `--full` gives the tool's whole answer; `--json` gives JSON with empty fields dropped.
- A long page is cut by section with a `--section` hint.

## Batch

- **Sequential**: `kb batch FILE|-` runs lines in order. `NAME = command` stores the result (a key or an id) in `$NAME`; `$last` is the previous result. Stops at the first error (`--keep-going` goes on); a report says which lines wrote. `--dry-run` prints the planned calls. No transaction across lines.
- **Parallel**: a `---parallel` block runs its lines at once (`--parallel N`, default 4). A line that uses a variable defined in the same block is refused before anything runs. Output is in line order.
- **One call, many items**: `ac KEY add "a" "b" "c"` uses the tool's `items` (up to 25; each item reports ok or its error).
- Measured on an isolated server: 25 writes in a row 0.01 s, 32 writes in parallel 0.06 s with no error; the server rejects a JSON-RPC array in one POST (400), so batching is done by the client.

## Errors and safety

- Exit codes: 2 the call was wrong (says the right form), 3 the board refused (names the rule), 1 not reachable (says to start the board and shows the port tried).
- A repeated call is safe: same status, `done` on a done item: "no change", exit 0; the same `add` twice on one ticket: "already there", nothing added unless `--again`.
- `rm`, `edit` of an item check the number against the text (`--is`) so a moved list cannot hit the wrong item.
- `rm KEY`, `doc-rm`, and anything permanent need `--yes`.
- `doctor` prints the port, the server version, whether the tool list is the one this kit was built for, and what the switch will do.

## The switch

`kanban-kit kanban skill` installs the skill and turns it on; the MCP server stays on. `--mcp-off` turns the server off and prints what changes: typed schemas are not loaded (`kb tool NAME` gives them), and `ai_run` is only for board runs. It also handles a server at user, local or plugin scope, and a server the user had already turned off (not turned back on by `kanban mcp`). TUI `K` does the same.

## Tests

1. Unit: SSE parsing, port discovery, argument building for each command (golden JSON), filters, variables, exit codes.
2. A small HTTP server inside the test records every request: exact tool and arguments per command, error mapping.
3. **Real board server, isolated** (the recipe of the earlier check: temporary SQLite or a temporary PostgreSQL database `kb_iso_test`, temporary config folder, own port, the secret on stdin). The whole command matrix runs against it, with parallel writes, docs edits that must keep block ids, drawings and uploads. The helper refuses any port or folder that is not its own.
4. Parity test from the installed server's `tools/list`: each tool, action and parameter has a named command or is covered by `call`.
5. A haiku trial on the isolated server: 5 tasks, 2 runs, the typed MCP against the skill: finished or not, calls, failed calls, tokens.
6. Process: a Sonnet tester writes cases first (from the MCP tool list and the old behaviour, not the code); I build and record runs as executor; a fresh Sonnet tester re-runs everything; an Opus advisor reviews the design and, at the end, the diff; a Haiku check re-runs the commands written in README, `SKILL.md` and `help`. A regression test is seen failing before its fix.

## Order (by dependency)

0. Correct the Kanban numbers in README and the PR for board 5.6.0. 1. client, `doctor`, `call`, `tools`. 2. ticket and item commands, filters, `batch`. 3. project, members, branches, relations, the other tools. 4. docs text. 5. diagrams, sketches, canvases, uploads. 6. the switch, the bundle, README. 7. tester, trial, reviews, PR.

## Changes after the advisor's design review (checked on an isolated server)

- **Transport:** no session or `initialize` needed; `Accept` must list both `application/json` and `text/event-stream`; `Host` must carry the port; the path is `/mcp/`; answers are chunked with CRLF and may carry `: ping` comment lines every 15 s; a stream that ends with no event means the server failed on that call (exit 1). Dropping the connection cancels the server's work, so only an idle read timeout is used. Read `content[].text` only. Paths given to the board (`--file` for upload, import, diagram) are opened by the server, so they are made absolute. The board may offer 18 tools instead of 13 (Idea Space); `doctor` reports extra tools without failing.
- **Who writes:** `author` goes only where the tool takes it: comment add (author; role is free text), work log add (author and a role from PM, Developer, BA, Tester, Designer, Other), test run (role `executor` default or `tester`; author optional). Nothing else takes author or role (the board refuses extras). `response` only goes to `manage_ticket`, `ticket_items`, `ticket_branches`.
- **Keys and ids:** keys are upper-cased; projects are resolved to the UUID through `get_projects`; `unlink` and item commands resolve ids from one read of the ticket; `clear_fields` clears a value (sending null does nothing); `wont_do` needs a reason; `pend` needs `reason_type` and a target.
- **Criteria and sub-tasks** have only add, toggle and delete: no `edit` (it would lose id, place and state). `done`/`open` read the state first and say "no change" when it already is that; a repeated `status` also needs a read.
- **`items` batches** answer with `isError:false` even when some rows failed: the kit prints each failed row, exits 3 when `failed > 0`, and splits more than 25 texts into several calls itself.
- **Batch:** sequential and `---parallel` groups both stay (asked for). Rules: lines of a parallel group cannot use variables defined in the same group; two writes to the same ticket in one parallel group are refused (their lists would be reordered, which breaks N numbers); `$NAME` holds the key for `new`, the id for an item add (the TC code for `test add`, the first one for a multi-add); an undefined `$x` is an error and `\$` is a literal dollar; with `--keep-going` a line that uses a failed definition is "not run"; when a batch stops, the report prints the lines not yet run as a ready batch. Documented use: `kb batch - <<'EOF'` with the delimiter quoted.
- **Guards:** "already there" only for criteria, sub-tasks and test titles (a repeated comment or log entry is legitimate). `--is TEXT` matches the start of the item's text, case-insensitively, from the same read that gave N. Short ids are printed by `show` and accepted wherever N is.
- **Smaller command set:** `doc <verb> ...` is one group (`doc PAGE` reads), `rel KEY block|unblock|link|unlink TARGET`; old forms stay as aliases and out of `help`. Diagrams, sketches, canvases, schedules and knowledge are reached with `call` (all checked on an isolated server; `tool NAME` gives the arguments); named shortcuts for them come last and only if used.
- **The switch:** plain `kanban skill` does not touch the MCP server in either direction (a change from v0.2.0, said in the release notes); `--mcp-off` records in the manifest that the kit turned it off, and `kanban mcp` turns on only a server the kit turned off (otherwise it says it was off before and how to enable it). The TUI `K` has three states (MCP only, both, skill only) and accepts `--mcp-name`. A server that comes from a plugin cannot be listed by the kit today: it is said, not guessed.
- **Open, checked in the isolated runs:** the desktop app itself (same code and secret mechanism, window not run); parallel writes on PostgreSQL.
