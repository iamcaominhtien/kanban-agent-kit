# 09 Kanban MCP and REST inventory (R1)

Facts only, for the work of making the `kanban-ticket` skill cover the MCP honestly (KAK-6 follow-up). Checked 2026-12-12.

## How this was checked

- MCP side: the tool schemas Claude Code lists for the `kanban` server (13 tools).
- REST side: the route declarations in the board source (`iamcaominhtien/kanban-board-mcp`, files `server/crates/kb-board/src/api/**` and `kb-docs/src/api/docs.rs`, read with `gh api`) and `docs/specs/api-contract.md`. Request bodies were read only for tickets (`kb-board/src/tickets/schemas.rs`: `TicketCreateBody`, `TicketUpdate`).
- Live app, GET only: port 10001 (`~/.kanban-board/config.json`). Nothing was written to the real board.
- **Not read:** the request bodies of comments, work log, criteria, sub-tasks, test cases, links, blocks, branches, pending, reopen and docs; the route file for test cases (the routes answer 200 on GET and `kb.py` already uses `POST /tickets/{id}/test-cases` and `/test-cases/{id}/runs`); the error shapes. Each is marked "body?" below.

## Findings that change the design

1. **`GET /projects/{id}/tickets` returns whole tickets** (51 keys each), not summaries like the MCP's `list_tickets`. On the KAK project: 11 tickets = 978,981 characters (KAK-6 alone is most of it, with 242 test cases); `?q=skill` = 649,017 characters for 7 tickets. A skill `list` must reduce each ticket to one line itself, or it would cost more than the MCP.
2. **Create has no criteria.** `TicketCreateBody` is `title, description, type, priority, status, estimate, due_date, start_date, tags, parent_id, assignee`. The MCP's `create` takes `acceptance_criteria`; over REST each one is a separate `POST .../acceptance-criteria`. A skill `new --ac` costs one call per criterion.
3. **`PATCH /tickets/{id}` takes a partial body** (fields listed below); a field sent as null clears it; the description is replaced as a whole (the MCP says the same).
4. **Docs, drawings and uploads are all on REST** (the web app is built on it). My first pass missed routes declared as `.add("METHOD", "path", ...)`; the corrected list is in the section "Docs, drawings, uploads over REST" below. A page is created with `POST /projects/{id}/docs/pages`, saved as a draft with `PUT /docs/pages/{id}/draft` (body: `markdown` or `content`, `title`, `base_version`) and published with `POST /docs/pages/{id}/publish` (`markdown` or `content`, `base_version`, `note`). `PATCH /docs/pages/{id}` is only a **rename** (`title`, `rewrite_links`).
5. **`ai_run`** works only inside a board-started run with a per-run bearer token (its own description says so); `ai_schedules`, `knowledge` and `board_wait` are served by other crates (golden route files exist), bodies not read.

6. **The MCP server does not call REST.** `kb-mcp` (`operations/*.rs`) calls the board's Rust libraries (`kb_docs::docs`, ...) with its own database session. So the logic of `docs_write` `edit` (find a section or block, turn Markdown with block markers into blocks, suggestions for AI), `upload`, drawings and the rest lives in the MCP server, not behind a REST route. Re-implementing it in a Python script would copy that logic and drift from it.
7. **The MCP server binary can be driven by a script.** Probed read-only on this machine (`/Applications/Kanban Board.app/.../kanban-mcp-stdio`, the path in `~/.claude.json`): JSON-RPC over stdio, `initialize` 0.09 s, `tools/list` 13 tools (57,621 characters of schema: the cost the model pays in context when the server is on), `tools/call get_projects` 0.01 s (5,089 characters). Any of the 13 tools can be called this way, with the same arguments and rules as from Claude Code. Not checked: whether it works with the board app closed (the earlier note says it opens the database itself), and the exact error shape of a failed call.

8. **The board serves the whole MCP over plain HTTP at `http://127.0.0.1:<port>/mcp/`** (JSON-RPC, answers as server-sent events). Read-only probe, no secret, no binary: `initialize` and `tools/call get_projects` answered 200 with the data. Source (`kb-base/src/api_secret.rs`): the desktop app's secret guards POST, PUT, PATCH and DELETE, **except** the prefixes `/mcp`, `/logs/client`, `/ai/hooks`, `/internal/ai/`. So a client of this endpoint is not stopped by the secret, with the web build or the desktop app. These are the same tools and code the MCP uses, so there is no logic to copy (docs edits keep block ids, `response=id` shortens answers). **Not verified:** a write through `/mcp/` (a probe write was blocked by the permission check and needs the user's OK); that the desktop app answers the same way.
9. **"Full control over MCP" (`mcp_full_control`, on in this setup)** only gates what touches the AI team (members, approvals, safety settings, audit log), per `ui/src/components/McpFullControl.tsx`. It does not gate tickets, items or docs.
10. **Corrections to earlier notes:** the board's database is PostgreSQL (`config.json`: host, port, name, user; no password there, the code uses the OS keychain), not SQLite. `GET /docs/pages/{id}` returns `content`, a rich JSON document in which every block has a `blockId`; the advisor's statement that REST has no block ids is wrong (checked on a real page). `.add("METHOD", ...)` routes were missed in the first route list (see the docs, drawings, uploads rows).

11. **Checked end to end on an isolated server** (the same `kanban-server` binary, a temporary SQLite database and config folder, port 18123, the API secret given on standard input exactly as the desktop app does; stopped afterwards; the real board was not touched; script kept in the session scratchpad):
    - REST write without the secret: **403**; with the secret: 201. So a REST-only skill cannot write under the desktop app.
    - Over `/mcp/` with **no secret**: create ticket, comment, criterion, sub-task, test case, work log, status update all work; with `response=id` each answers one line (`ok ZZZ-1 comment add <id> status=backlog`).
    - Author: `comment add` and `work_log add` **require `author`** over this door (there is no run identity); with it the board records it (`Claude`); the activity log shows `Claude` and `agent`, not `user`.
    - Docs: `docs_write create`, `docs_read get` (annotated Markdown with `<!-- #b-xxxxxx -->` markers), `edit` by section and by `block_id` all work and the other blocks keep their ids; `docs_read block`, `docs_read search`, `docs_write tickets` work.
    - REST `POST /docs/pages/{id}/publish` with `markdown` **re-ids every block** (checked: ids changed); with `content` JSON the ids are kept.
    - `diagram_create` (preview is plain boxes), `upload` (base64), `canvas_create` (a folder with an `index.html` per frame), `sketch_create` (PNG) all work; `ai_schedules list`, `knowledge index`, `board_wait`, `ticket_branches add`, `manage_project create` work.
    - `ai_run` answers "ai_run is for a run the board started; you are not in one": by design, nothing to cover.
    - Not run: the desktop app's own window. The secret mechanism is the same code, started the same way.

## MCP action to REST route

`ok` = route declared in the source; `body?` = body not read; `?` = no route found.

### Reading

| MCP | REST | Status |
|---|---|---|
| `get_projects` | `GET /projects`, `GET /projects/{id}`, `GET /projects/{id}/members` | ok |
| `list_tickets` (status, priority, q, type, parent, pending, reopened, paging) | `GET /projects/{id}/tickets` with query | ok; contract lists `status`, `priority`, `q` only; the other filters and paging are not confirmed; answer is whole tickets (finding 1) |
| `get_ticket` | `GET /tickets/{id}`; `GET /tickets/{id}/docs`; `GET /tickets/{id}/graph` | ok (51 keys, about 10k characters for a normal ticket) |
| `docs_read` list / get / search / versions / version / comments / templates | `GET /projects/{id}/docs/tree`, `GET /docs/pages/{id}`, `GET /projects/{id}/docs/search`, `GET /docs/pages/{id}/versions[/{n}]`, `GET /docs/pages/{id}/comments`, `GET /docs/templates` | ok |
| `docs_read` block / highlights / export / recycle_bin / check_links / diagrams / sketches / canvases / guides | highlights `GET /docs/pages/{id}/highlights`, recycle bin `GET /projects/{id}/docs/recycle-bin`, export `POST /projects/{id}/docs/exports`; block, check_links (`POST .../docs/resolve`?), drawings: not confirmed; the guides are MCP text | partly |

### Projects and members

| MCP | REST | Status |
|---|---|---|
| `manage_project` create / update | `POST /projects`, `PATCH /projects/{id}` | ok, body? |
| `manage_project` add_member / remove_member | `POST /projects/{id}/members`, `DELETE /projects/{id}/members/{mid}` | ok, body? |

### Tickets

| MCP `manage_ticket` | REST | Status |
|---|---|---|
| create | `POST /projects/{id}/tickets` | ok; body read (finding 2) |
| update | `PATCH /tickets/{id}`: `title, description, type, status, priority, estimate, due_date, start_date, tags, parent_id, wont_do_reason, assignee, block_done_if_acs_incomplete, block_done_if_tcs_incomplete, block_done_if_tester_incomplete, repo_path, wave_pin, review_requested_from` | ok; body read; `PATCH /tickets/{id}/status` for a status move |
| delete | `DELETE /tickets/{id}` | ok |
| reopen / undo | `POST /tickets/{id}/reopen`, `POST /tickets/{id}/reopen/undo` | ok, body? |
| pend / resume | `PUT /tickets/{id}/pending`, `DELETE /tickets/{id}/pending`, `POST /tickets/{id}/resume` | ok, body? |
| workspace | `GET/POST /tickets/{id}/workspace`, `/workspace/init`, `/workspace/folders`, `/workspace/file`, ... | ok (the MCP gives a path; REST has more) |
| block / unblock | `POST/DELETE /tickets/{id}/blocks/{target}` | ok |
| link / unlink | `POST /tickets/{id}/links`, `DELETE /tickets/{id}/links/{lid}` | ok, body? |
| link_doc / unlink_doc | `POST /tickets/{id}/docs`, `DELETE /tickets/{id}/docs/{page}` | ok, body? |

### Ticket items

| MCP `ticket_items` | REST | Status |
|---|---|---|
| comment add / update / delete / restore | `POST /tickets/{id}/comments`, `PATCH`/`DELETE .../comments/{cid}`, `POST .../comments/{cid}/restore` | ok; add is used by `kb.py` |
| work_log add / update / delete | `POST /tickets/{id}/work-log`, `PATCH`/`DELETE .../work-log/{lid}` | ok; add is used by `kb.py` |
| criterion add / toggle / delete | `POST /tickets/{id}/acceptance-criteria`, `PATCH .../{cid}/toggle`, `DELETE .../{cid}` | ok; add and toggle used by `kb.py` |
| sub_task add / toggle / delete | `POST /tickets/{id}/sub-tasks`, `PATCH .../{sid}/toggle`, `DELETE .../{sid}` | ok; add and toggle used by `kb.py` |
| test_case add / update / record_run / delete | `POST /tickets/{id}/test-cases`, `PATCH .../test-cases/{tcid}`, `POST .../test-cases/{tcid}/runs`, `DELETE` | ok (probed GET 200); add and runs used by `kb.py`; note the contract says update of a missing `tcId` silently does nothing |
| attachment add | not found | ? |
| branches (`ticket_branches` add / update / delete / checkout) | `GET/POST /tickets/{id}/branches`, `PATCH`/`DELETE .../branches/{bid}`, `POST .../branches/{bid}/checkout`, `GET .../branches/base` | ok, body? |

### Docs writing

| MCP `docs_write` | REST | Status |
|---|---|---|
| create | `POST /projects/{id}/docs/pages` (read from source: `post_page`, body not read); `POST /projects/{id}/docs/pages/from-template` | ok, body? |
| update (whole page) | `PUT /docs/pages/{id}/draft` then `POST /docs/pages/{id}/publish`, body `markdown`, `base_version` (read from source) | ok |
| edit (one block or section) | no REST route: the script reads the page (`GET`, Markdown with block markers), changes the text itself and publishes the whole page | the logic of find / section / block / mode is the script's to write (small on text; its exact rules live in `kb-mcp/src/operations/docs*.rs`) |
| move / duplicate / delete / restore / restore_version | `POST /docs/pages/{id}/move`, `/duplicate`, `DELETE /docs/pages/{id}`, `POST .../restore`, `POST .../versions/{n}/restore` | ok |
| comment / reply / resolve / reopen / edit_comment / delete_comment | `POST /docs/pages/{id}/comments`, `.../threads/{tid}/replies`, `/resolve`, `/reopen`, `PATCH`/`DELETE /docs/comments/{cid}` | ok |
| settings, assign, tickets, import | `PATCH /docs/pages/{id}/settings`, `POST .../assign`, `POST /tickets/{id}/docs/...`, `POST /projects/{id}/docs/import` | ok, body? |
| upload | `POST /projects/{id}/docs/uploads`, `POST /uploads/images`, `POST /uploads/files` | ok, multipart? |
| diagrams | `POST /projects/{id}/diagrams`, `PUT /diagrams/{id}` (`base_version`), `GET .../svg`, `.../download`, `.../versions`, `DELETE`, `POST .../restore` | ok (contract documents the bodies) |
| sketches | `POST /sketches`, `PUT /sketches/{id}`, `GET .../png`, `.../source`, `POST .../copy`, `.../restore`, `DELETE` | ok, body? |
| canvases | `POST /canvases`, `PATCH /canvases/{id}`, boards: `POST .../boards`, `PUT .../boards/{b}/content`, `POST .../replace`, comments/threads, versions, `POST .../import` | ok, body? |

### Not REST for an outside caller

| MCP | Note |
|---|---|
| `ai_run` | only inside a board-started run (bearer token) |
| `ai_schedules` | routes exist in `kb-ai-api` (golden files `ai_schedule_routes`); body not read |
| `knowledge` | routes exist (`knowledge_routes.json`); body not read |
| `board_wait` | not found |

## Open items for R2

- Read the bodies of the "body?" rows before a command is built on them.
- Read the bodies of docs create / draft / publish / import / uploads, sketches and canvases (multipart or JSON?).
- Write down the exact rules of `edit` (find, section, block, modes) from `kb-mcp/src/operations/docs*.rs`, since the script has to apply them to the page text.
- Check the error shape once with a deliberately wrong GET (404 and 422 look like `{detail: {code, message}}` in the contract).
