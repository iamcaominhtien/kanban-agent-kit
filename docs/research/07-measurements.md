# 07b. Measured on real transcripts: Kanban results, subagent start cost, delegation

Run date: 2026-12-12. Source: the user's own Claude Code transcripts (`~/.claude/projects`, 371 main sessions, about 1,125 subagent transcripts). Script: `docs/research/07-transcript-stats.py` (read-only; `kanban`, `subagents`, `delegation`). Reproduce with `python3 -I docs/research/07-transcript-stats.py kanban` and the other two modes. The numbers change as new sessions are written; a small drift between runs is expected.

## How these numbers were checked

Three counts existed: the advisor's, mine, and an independent recount by a separate Sonnet agent that did not see mine. They disagreed at first, and each disagreement had a cause:

1. **The advisor's and my first figures were too high.** My first script read `message.content` of every record, including `api-request-blob` records, which repeat earlier messages, so each call was counted again (5,739 results instead of 3,875). The advisor's 5,763 calls and its medians (add comment 11.2k, add sub_task 13.0k, get_ticket 8.2k) came from the same kind of double count and should not be used.
2. **Forked and resumed sessions copy history**, so the same tool call sits in several files: 491 Kanban call ids appear in more than one file (737 extra copies). Every figure below counts each `tool_use` id once.
3. **`run_in_background` is stored as a boolean in some records and as the string `"true"` in others** (181 vs 237 of the Agent calls). The recount that only looked for the boolean got 181; both together are 418.

After these fixes my script and the independent recount gave the same medians for all six Kanban groups (3,009 vs 3,012 unique calls; the small gap is calls written during the run). Tokens below are the API's own usage numbers; characters are exact. Characters per token for this content was not measured.

## 1. Kanban MCP: result size in characters (each call counted once)

| Call | n | median | p90 |
|---|---|---|---|
| `ticket_items` add work_log | 171 | 8,326 | 22,855 |
| `get_ticket` | 177 | 6,432 | 20,289 |
| `ticket_items` add comment | 138 | 8,089 | 27,777 |
| `ticket_items` add sub_task | 98 | 10,985 | 38,991 |
| `ticket_items` add criterion | 153 | 7,519 | 23,439 |
| `manage_ticket` update | 134 | 4,343 | 14,452 |
| all 3,009 Kanban calls | 3,009 | 1,646 | 14,474 |

- All Kanban results together are 15.8 million characters over the period.
- A write returns the whole ticket (the REST API does the same: `POST /tickets/{id}/work-log` returns a `TicketRead`; `GET /tickets/KAK-6` is 51 keys, 10,059 characters). So a script that calls REST must filter the answer itself.
- A ticket workflow of about 8 calls (read the ticket, start, 3 work-log notes, 2 criteria, move to review) reads back roughly 55,000 characters (6.4k + 4.3k + 3 x 8.3k + 2 x 7.5k + 4.3k). Converting to tokens needs a characters-per-token figure that was not measured here; at 3.5-4 it would be about 14-16k tokens, which is an estimate.
- These results sit in the context and are re-read on every later turn (cheap if cached, not free).

## 2. Subagent first request (input + cache_creation + cache_read tokens)

| Agent type | n | median | p90 |
|---|---|---|---|
| general-purpose | 494 | 55,638 | 63,947 |
| Explore | 21 | 36,675 | 37,816 |
| custom plugin agents | mostly 8k-27k per type | | |
| no agent type in meta | 46 | 56,503 | 64,567 |

- A general-purpose subagent starts at about 56k tokens in this setup, the same order as the main session's own first request (87k median in `01`). Most of it is cache read (cheap per token), but it is the fixed price of every delegation, before any work.
- Custom agents defined by plugins start much lower (8k-27k), which fits "inherit less, pay less". What exactly makes up the 56k (inherited MCP, tools, CLAUDE.md, skills) was **not** broken down here; that needs the `06` method on a subagent transcript and is left for M7.

## 3. Delegation in main sessions (each call once)

- 52,072 tool calls; 1,010 are `Agent`/`Task` (1.9%).
- 794 of the 1,010 (79%) name a model explicitly; 418 (41%) run in the background.
- So delegation does happen and is mostly given a model on purpose. Whether the main agent **should** have delegated more, or picked a cheaper model more often, is not measurable from these numbers alone.

## What this changes in the plan

- The Kanban saving is real and large (a 6-11k-character echo per write), but the advisor's headline numbers were about 30-40% too high. Use the table above.
- A shipped subagent's start cost is dominated by what it inherits. The M4 design (no pinned tools) accepts that cost on purpose; the TUI should show the user the measured start cost per agent type, and M7 must measure the shipped agents against it.

## 4. The board's REST contract (for the M3 script)

Checked 2026-12-12 against the board source (`gh api` on kanban-board-mcp) and the running app:

- Port: `KANBAN_PORT` if set, else the port saved in `config.json`, else a free one. `config.json` is `~/.kanban-board/config.json` (`KANBAN_CONFIG_DIR` picks another folder); here it holds `"port": 10001`. The app keeps the port across restarts (board CHANGELOG hotfix). The server listens on 127.0.0.1 only.
- `GET http://127.0.0.1:<port>/tickets/<KEY>` returns JSON (51 keys). `/api/tickets/...` is not the API: it returns the web page. No authentication was needed on localhost (a token option exists for web use; its rules were not read).
- Routes seen in source: tickets `core.rs` (`GET /tickets/{id}`, `PATCH /tickets/{id}/status`, `GET /projects/{id}/tickets`), `POST /tickets/{id}/work-log`, comments, test cases, checklists, branches.
- Needs the desktop app running. The MCP server (`kanban-mcp-stdio`) opens the SQLite file itself and works without the app; REST does not.
- Not checked: request bodies of each write, error shapes, the web token rules.

## 5. The Kanban skill (M3): what it saves

Measured 2026-12-12 with `docs/research/06-first-request-breakdown.py` on this session's own first request and with the fake-board suite (`tools/test_kb.py`).

| | Kanban MCP | `kanban-ticket` skill |
|---|---|---|
| In context at the start of every session | server instructions 1,470 tokens (4,124 chars, measured) plus its tool names in the deferred-tool list | one listing line, 264 characters (about 94 tokens at 2.81 chars/token) |
| Loaded when the ticket is worked | the tool schemas fetched through tool search (5 tools, long descriptions; not measured here) | SKILL.md once: 1,442 characters (was 1,306 when measured; the file grew), about 515 tokens |
| Result text of a standard 8-step workflow (start, 3 log entries, 1 criterion added and ticked, 1 test result, finish) | about 55,000 characters (6.4k + 4.3k + 3 x 8.3k + 2 x 7.5k + 4.3k, from section 1) | **2,346 characters** (the start view 2,179, every write 14-30) on a ticket with 7 criteria, 7 sub-tasks and 50 test cases |

So the workflow's results shrink by about 96% (55,000 to 2,346 characters; the tokens-per-character ratio for each was not measured). The fixed cost at start is lower too, but only when the MCP server is switched off in that project, which `kanban-kit kanban skill` does.

What the skill costs: the board app must be running (REST), a Python 3 on PATH, and the model must follow a short SKILL.md instead of typed tool schemas. Whether a model follows it as reliably as the typed tools was not measured here (the tester's 56 cases test the script, not the model). If the board returns short write answers one day, the gap closes and the MCP server becomes the simpler choice.

## First request with the kit's pieces installed (KAK-6, M7)

Command: `claude -p --model haiku --output-format json "say ok" < /dev/null` in temp git projects;
number = input + cache-creation + cache-read tokens of the result's `usage`.

| Project | Tokens | Runs |
| --- | --- | --- |
| empty | 44,981 | 2, identical |
| `lean-agents` (3 agents) | 45,226 (+245) | 3, identical |
| `lean-agents` + `kanban-ticket` skill | 45,249 (+268) | 3, identical |

- An earlier first attempt gave 47,027 for `lean-agents` once (45,235 on the next run); the skill was not
  installed in it (project scope needs `--shared` for skills and agents, and the command hid the error).
  That 47,027 was not reproduced in five later runs, so it is treated as noise.
- The skill adds 23 tokens at start (only its description is loaded); the agents add about 80 each.
  The skill's body (1,442 chars) is read only when the skill is used.

## Correction for board 5.6.0 (KAK-6)

The sizes in sections 1 and 5 were measured on sessions before board 5.6.0. Measured later in the same work (a single session, small samples; the version is inferred from the shape of the answer, a short ticket plus the item): a single MCP write answers in 500 to 900 characters (work log 822 median of 8, comment 769 of 2, tick 527 to 870, create 917, add sub-task 1,792 of 1); batches of 25 test-case runs answer about 30,000 characters because each case echoes its whole history. `response: id` gives one line (about 70 characters, checked on an isolated server). The server's instructions are 9,712 characters (were 4,124); the 13 tool schemas total 57,545 characters, of which manage_ticket 10,154, ticket_items 7,063, get_ticket 2,554. The 55,000 to 2,346 comparison above no longer describes the installed version.
