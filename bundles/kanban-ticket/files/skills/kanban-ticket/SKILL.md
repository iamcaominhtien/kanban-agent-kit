---
name: kanban-ticket
description: Work the Kanban board with short commands: tickets (key like KAK-6), comments, work log, criteria, test cases, docs pages, projects, drawings, batches. Use when asked to create, find, start, log or finish a ticket or write a doc. Not for AI-team runs.
---
Run `kanban-kit kb <command>` (the board app must run; if kanban-kit is not found, tell the user to put it on PATH). `kb help [WORD]` lists the commands; `kb tool NAME` shows the arguments of any board tool, and `kb call TOOL '{json}'` calls any of them (drawings, uploads, schedules, knowledge have commands too). Output is a few short lines; `--json` is compact JSON, `--full` the raw answer; `--timeout S` for a slow board.

- `list [PROJECT] [--status S] [--q WORDS]`, `show KEY [--only desc,ac,tasks,tests,comments,log,links]`, `search WORDS`
- `new PROJECT "title" [--desc ..] [--ac "one" --ac "two"]`, `edit KEY --title/--priority/--desc ..`, `start KEY`, `finish KEY` (review), `status KEY STATUS`
- `log KEY add "text" [--kind investigation|fix_attempt|root_cause|blocked|resolved]`, `comment KEY add "text"`
- `ac KEY add "text"`, `ac KEY N done|open|rm`; the same with `task`; `test KEY add "title" --steps .. --expected ..`, `test KEY TC-n run pass|fail --proof ..`
- `rel KEY block TARGET` (KEY waits for TARGET), `rel KEY doc PAGE`, `pend KEY ..`, `reopen KEY`
- `doc PAGE`, `doc new|edit|comment ..` (edit one part: `--section`, `--find`, `--block`). Read `kb call docs_read '{"action":"docs_guide"}'` (or `diagram_guide`) before writing pages or diagrams
- Many steps: `kb batch FILE` (a line each; `X = new ..` then `$X`; `---parallel` starts a group run at once)

Long text: `--file F` (`-` is stdin, not in a batch). Do what the user asks, including a status they name. On your own, move a ticket to `review` when the work and its tests are done, never to `done` (the user closes it). Log what you tried and what failed, your own mistakes too. Tick a criterion only when really met.
