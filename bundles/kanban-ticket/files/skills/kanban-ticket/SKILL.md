---
name: kanban-ticket
description: Work a Kanban board ticket (key like KAK-6) with short commands: read it, log progress, tick criteria and sub-tasks, record test results, move it to review. Use when the user names a ticket key or asks to start, log, comment on or finish a ticket.
---
Use this instead of the Kanban MCP tools (they answer every write with the whole ticket). Run `python3 -I ~/.claude/skills/kanban-ticket/kb.py <command>` (in a project install: `.claude/skills/kanban-ticket/kb.py`). Each command prints a few short lines. The board app must be running; the script says so if it is not.

- `show KEY [--only desc,ac,tasks,tests,comments,log]` (default: header, criteria, sub-tasks, a test summary with the cases not passing)
- `start KEY` (status in-progress, then the default view) / `finish KEY` (status review) / `status KEY STATUS`
- `log KEY "text" [--kind investigation|fix_attempt|root_cause|blocked|resolved]` / `comment KEY "text"`
- `ac-add KEY "text"` / `ac KEY N done|open`   (N = the number `show` prints)
- `task-add KEY "text"` / `task KEY N done|open`
- `test-add KEY "title" [--steps ".."] [--expected ".."]` / `test-run KEY TC-n pass|fail [--proof ".."] [--role executor|tester]`

Rules: move a ticket to `review` when the work and its tests are done; never to `done` (the user closes it). Log what you tried and what was wrong, including your own mistakes. Tick a criterion only when it is really met.
