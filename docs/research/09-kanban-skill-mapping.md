# 09 Proposed mapping: Kanban MCP to the `kanban-ticket` skill (R2)

A proposal for you to approve or change before any code. Source of every route: `09-kanban-inventory.md`. Nothing here is built.

## Principles

1. **The skill takes what an agent does every day** on tickets: find, read, create, edit, move, record. It leaves rare or heavy work to the MCP server on purpose.
2. **A skill command never costs more than the MCP call it replaces.** The REST list returns whole tickets (979k characters for 11 tickets), so `list` prints one line per ticket and nothing else.
3. **One grammar for every list inside a ticket** (comment, log, criterion, sub-task, test case): the same words in the same order, so a model that has seen one can guess the others.
4. **What is not in the skill is said, in the skill and in the switch.** The "what you lose" list printed by `kanban-kit kanban skill --mcp-off` is generated from this table (a constant in the code, tested against it), not written by hand.
5. **The default of the switch keeps the MCP server on.** Turning it off is a second, explicit step.

## Update after your answer: "full coverage"

You said the skill should have no limit: full, and you lean to REST only (F1). A second look at the board source supports it: the web app is built on REST, so **docs, drawings and uploads are on REST too** (inventory, finding 4; my first pass missed routes declared as `.add(...)`). What the MCP server adds on top is helper logic, mainly `docs_write edit` (find a section or block in the page and change it), which the script can do on the page text: read the page (Markdown with block markers), change the text, save and publish with `base_version`.

- **F1 (chosen direction):** every MCP function that REST offers becomes a skill command, built in order: tickets and items first, then project and members, branches, docs text, then diagrams, sketches, canvases and uploads. Nothing is dropped for being large; a part is only delayed, and the order is written in the plan.
- **Fallback only if a part proves impossible over REST:** `kb.py mcp TOOL '{json}'` runs the same `kanban-mcp-stdio` the MCP config names (probed read-only: 0.09 s to start, all 13 tools). It would cover that part alone, and the switch's note would say so. Not needed unless R1 finds such a part.
- **Not coverable at all:** `ai_run` (only valid inside a run the board started) and, until a route is found, `board_wait`, attachments and the knowledge base (bodies not read).

Risks to say plainly: `edit`'s exact rules are only in the MCP source and must be copied for what the script supports (find, section, block id, mode); drift if the board changes them (a test per mode against a fake board, and a note in the doc); multipart uploads and the canvas folder format are unread.

## The table

Tier 1 = in the skill (now partly there). Tier 2 = add if the request bodies (marked "body?" in the inventory) turn out simple. Tier 3 = stays on the MCP on purpose.

### Tickets and projects

| MCP | Proposed skill command | Tier | Note |
|---|---|---|---|
| `get_projects` | `projects` | 1 | one line per project: prefix, name, id; the other commands also accept the prefix (`KAK`), so a model rarely needs the UUID |
| `list_tickets` | `list [PROJECT] [--status S] [--type T] [--parent KEY] [-q TEXT]` | 1 | one line per ticket: `KEY status priority title`; first 50, then "N more: add --offset" ; REST answer is cut by the script |
| `get_ticket` | `show KEY [--only ...]` | 1 (exists) | default view short; `--only` for a part |
| `manage_ticket` create | `new PROJECT "title" [--type] [--priority] [--desc TEXT or --desc-file F] [--parent KEY] [--ac TEXT]...` | 1 | one extra call per criterion (finding 2); prints the new key |
| `manage_ticket` update | `edit KEY [--title] [--desc \| --desc-file \| --append-desc] [--type] [--priority] [--tags] [--assignee] [--estimate] [--due]` | 1 | REST replaces the description; `--append-desc` reads, appends, writes |
| status moves | `start KEY`, `finish KEY` (review), `status KEY S` | 1 (exists) | `done` is refused by the script, as the skill rule says |
| `manage_ticket` delete | `delete KEY --yes` | 2 | permanent; refuses without `--yes` |
| `manage_ticket` reopen / pend / resume | `reopen KEY [--reason]`, `pend KEY ...`, `resume KEY` | 2 | bodies? |
| `manage_ticket` block / unblock / link / unlink | `block KEY TARGET`, `unblock`, `link KEY TARGET TYPE`, `unlink` | 2 | block bodies are in the URL; link body? |
| `manage_ticket` link_doc / unlink_doc / workspace | | 3 | docs-related; workspace is a folder, not tickets |
| `manage_project` (create, update, members) | | 3 | rare; admin work |

### Inside a ticket (one grammar)

Grammar: `NOUN KEY add TEXT`, `NOUN KEY N done|open` (criteria, sub-tasks), `NOUN KEY N rm`, where N is the number the last `show` printed. Existing names stay as aliases (`ac-add`, `task-add`, `test-add`, `test-run`) so nothing that works today breaks.

| MCP `ticket_items` | Proposed skill command | Tier | Note |
|---|---|---|---|
| comment add / update / delete | `comment KEY add TEXT`, `comment KEY N edit TEXT`, `comment KEY N rm` | 1 (add exists) | long text: `--file F` |
| work_log add / update / delete | `log KEY add TEXT [--kind K]`, `log KEY N edit TEXT`, `log KEY N rm` | 1 (add exists) | an edit never replaces an old "resolved" entry silently: the skill says to add a new one (the MCP says the same) |
| criterion add / toggle / delete | `ac KEY add TEXT`, `ac KEY N done\|open`, `ac KEY N rm` | 1 (add, toggle exist) | |
| sub_task add / toggle / delete | `task KEY add TEXT`, `task KEY N done\|open`, `task KEY N rm` | 1 (add, toggle exist) | |
| test_case add / update / delete | `test KEY add TITLE [--steps] [--expected]`, `test KEY TC-n edit [--status --proof --notes]`, `test KEY TC-n rm` | 1 (add exists) | |
| test_case record_run | `test KEY TC-n run pass\|fail [--proof] [--role executor\|tester]` | 1 (exists as `test-run`) | the role matters: it separates the builder's and the tester's result |
| attachment add | | 3 | no REST route found |
| comment restore | | 3 | rare |

### Everything else

| MCP | Tier | Why it stays |
|---|---|---|
| `ticket_branches` (add, update, delete, checkout) | 3 | REST exists, rarely used by an agent; it also runs git |
| `docs_read`, `docs_write` (pages, blocks, comments, drawings, upload, import, export) | 3 | versioned block edits with `base_version`, drawings and files; a different size of job. If later wanted: `doc-get PAGE`, `doc-append PAGE` only |
| `ai_schedules`, `ai_run`, `knowledge`, `board_wait` | 3 | `ai_run` needs a per-run token; the rest are outside the ticket loop |
| `get_ticket` extras (activity log, branches, links, docs) | 3 | `show --only` covers the parts a model needs; the rest by MCP |

## What the switch does (proposal, F1)

- `kanban-kit kanban skill` installs the skill and turns it on; the MCP server stays on until you say `--mcp-off`. It prints what the skill covers and how to turn the server off.
- `kanban-kit kanban skill --mcp-off` also turns the server off and prints what is **not** covered (the list comes from a constant in the code that a test compares with the MCP tool list: today `ai_run`, plus any part still unbuilt, so the text shrinks as the work lands). Until every part is built, `--mcp-off` is refused with "not yet covered: ..." unless `--force`.
- `kanban-kit kanban mcp` is unchanged. TUI `K` stages the same.
- Honest saving: with the server off the skill saves the start cost (the server's instructions, 1,470 tokens measured, and its tool names) and the result size. Not measured: how well a model uses the longer command set (the trial in R3).

## Questions for you

1. F1 is the direction (answered). Docs, diagrams, sketches, canvases and uploads come last in the order, each with its own test cases.
2. Rename the item commands to one grammar, keeping the old names as aliases: yes (answered).
3. Tier 2 commands (delete, reopen, pend, block, link) as short commands, or only through the bridge? Recommended: only through the bridge until they are asked for.
