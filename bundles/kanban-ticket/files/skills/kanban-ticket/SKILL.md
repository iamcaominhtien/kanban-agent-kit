---
name: kanban-ticket
description: "Work the Kanban board with short commands: tickets (key like KAK-6), comments, work log, criteria, test cases, docs pages, projects, drawings, batches. Use when asked to create, find, start, log or finish a ticket or write a doc. Not for AI-team runs."
---

Run `{{KANBAN_KIT}} kb <command>` (the board app must be running). Below, `kb` stands for `{{KANBAN_KIT}} kb`. Write the full path each time, or a one-word `K={{KANBAN_KIT}}` then `$K kb ...`; never put the two words `... kb` in one variable (zsh does not split it).

- Several steps where a later one needs an earlier one's output (create a ticket, then log, link or tick it), or many reads: one `kb batch -` call, not several Bash calls. See **Batch** below.
- `kb help` lists the commands; `kb help WORD` or `kb COMMAND --help` prints a command's arguments and an example.
- `kb tools` lists the board's tools, `kb tool NAME` shows one tool's arguments, `kb call TOOL '{json}'` calls any tool (for what has no command here). `kb doctor` says which port and board version answered.
- Flags: `--json` compact JSON, `--full` the raw answer, `--dry-run` prints the call without sending it, `--timeout SECONDS` (default 120).
- Exit codes: 0 done, 2 called wrong (the message says what to type), 3 the board refused (conflict, rule), 1 the board is not reachable.
- A ticket key is `PREFIX-N` (`KAK-6`, any case). A project is its prefix (`KAK`), name or id; with one project on the board, leave it out.
- Writes are signed `Claude`, role `Developer`; `--as NAME` and `--role ROLE` change that.

## Read

- `kb show KEY [--only desc,ac,tasks,tests,comments,log,links] [--cut N] [--full] [--json]`
  Default: header, description, criteria, sub-tasks, test summary, then what it left out. Items are numbered: `ac 2 [ ] text` is criterion 2. `--only links`: blockers, what it blocks, linked tickets and docs.
- `kb list [PROJECT] [--status S] [--type T] [--priority P] [--parent KEY] [--q WORDS] [--limit N] [--offset N] [--pending] [--reopened] [--all]`
  One line per ticket: key, status, priority, title. 50 per call; the last line says `N more: --offset M`. `wont_do` tickets only with `--all`. Status: backlog, todo, in-progress, review, testing, done, wont_do. Type: bug, feature, task, chore, story. Priority: low, medium, high, critical. Any case.
- `kb projects [PROJECT]` the projects, or one with its members.
- `kb search WORDS [--project P] [--scope space|all|tickets]` pages and tickets.
- `kb docs [PROJECT]` the page tree with ids; `kb doc PAGE [--section S | --block ID] [--outline] [--blocks] [--full]` reads a page. PAGE is an id, or a title with `--project P`.

## Tickets

- `kb new PROJECT "title" [--type T] [--priority P] [--desc TEXT | --file F] [--ac "criterion" ...] [--parent KEY] [--tag T ...] [--status S] [--estimate N] [--due YYYY-MM-DD] [--start YYYY-MM-DD] [--assignee ID]`
  Prints `ok KEY ...`: that key is the new ticket. Example: `kb new KAK "Fix login" --priority high --ac "form validates" --ac "error shown"`.
- `kb start KEY` (in-progress, then shows it), `kb finish KEY` (review), `kb status KEY STATUS`, `kb status KEY wont_do --reason "why"`. `done` needs `--force`: the user closes tickets, not you.
- `kb edit KEY [--title T] [--priority P] [--type T] [--status S] [--desc TEXT | --file F | --append-desc TEXT] [--tags a,b] [--assignee ID] [--estimate N] [--due D] [--start D] [--parent KEY] [--clear due,start,estimate,assignee,parent]`
  `--desc` replaces the description (empty is refused), `--append-desc` adds a paragraph; use one of `--desc`, `--file`, `--append-desc`.
- `kb rel KEY block TARGET`: KEY waits until TARGET is done (`unblock` undoes). `kb rel KEY link TARGET [--type relates_to|causes|caused_by|duplicates|duplicated_by]` (`unlink`). `kb rel KEY doc PAGE` links a page (`undoc`).
- `kb reopen KEY [--reason R] [--reset-ac] [--reset-tests]`; `kb pend KEY (--ticket T | --person MEMBER | --party TEXT) [--note N]` marks it waiting; `kb resume KEY`.
- `kb rm KEY --yes` deletes a ticket for good, with its items, links and workspace.
- `kb workspace KEY` the folder the board keeps for the ticket's files.

## Items: comments, work log, criteria, sub-tasks, test cases

`kb NOUN KEY add TEXT` prints one `ok` line with the id.

- `kb log KEY add "text" [--kind investigation|fix_attempt|root_cause|blocked|resolved] [--role PM|Developer|BA|Tester|Designer|Other] [--pin]`: what you tried, what was wrong, the fix, your own mistakes.
- `kb comment KEY add "text" [--role R]`. `kb comment KEY N edit "new text"`, `kb comment KEY N rm`; the same for `log` (`rm` needs `--yes`).
- `kb ac KEY add "criterion" ["another" ...]`, `kb task KEY add "step" ["another" ...]`: criteria and sub-tasks, several sent together. A text already there is skipped (`--again` adds it anyway).
- `kb ac KEY N done|open|rm`, same for `task`. N is the number `kb show` prints or the id `add` printed. Add `--is "start of its text"` when the list may have changed: it refuses if item N is no longer that one. No edit: `rm`, then `add`.
- `kb test KEY add "title" [--steps T] [--expected T]` adds `TC-n`. `kb test KEY TC-n run pass|fail [--proof T | --file F] [--role executor|tester]` records a run (default executor) and prints what the board kept (`board has: ...`); a long proof goes in a file. A result is `run pass|fail`; `edit` changes the notes and the case text and records no run. `kb test KEY TC-n edit|rm ...`.
- Text with quotes, newlines or `$`: `--file F`, or `-` as the text and pipe it (not inside a batch). Quote a text of several words.

## Batch: chained steps in one call

Use it when a later step needs an earlier one's output (a new key, an item id, a TC code): one Bash call, no copying the key by hand. No file needed:

```
{{KANBAN_KIT}} kb batch - <<'EOF'
T = new KAK "Fix login" --priority high --ac "form validates"
log $T add "started design"
rel $T block KAK-2
ac $T 1 done
finish $T
EOF
```

- One command per line without `kb`; `#` lines are comments. Quote `'EOF'` so the shell leaves `$T` alone. `kb batch FILE` reads a file instead.
- `NAME = command` keeps the line's value (new key, item id, TC code) in `$NAME`; `$last` is the previous line's value; `\$` is a literal dollar.
- Checked before anything runs: an undefined `$NAME`, an unknown command, a line reading stdin (`-`: use `--file F`), a batch inside a batch.
- Stops at the first error and prints the lines not run as a ready batch (`--keep-going` goes on). Nothing is rolled back.
- `---parallel` starts a group run at once (`--parallel N`, 1 to 16, default 4); `---` ends it. Inside: no `NAME =`, no `$last`, no two writes to one ticket; variables from before the group are fine. Good for many `show KEY` lines or unrelated tickets.
- `--dry-run` prints every call without sending. `--as NAME` sets the author of item lines, `--role ROLE` the role of `log` lines, unless a line names its own.

## Docs pages

Before writing a page, read `docs-guide.md`; before drawing a diagram, read `diagram-guide.md` (both in this skill's folder, next to this file; read them with your file tool, not with `kb`): page syntax (highlights `==text==`, callouts, tables, links), editing rules, diagram XML.

- `kb doc new PROJECT "title" [--text T | --file F | --template ID] [--parent PAGE]`; the body starts at `##` headings (no title).
- `kb doc edit PAGE (--section "Heading" | --find "exact text, once on the page" | --block b-xxxxxx) [--mode replace|append|prepend|before|after|delete|attrs] (--text T | --file F | --attrs '{"align":"center"}') [--base N] [--note N]`
  Changes one part, keeps every other block. `--mode append` with no target adds at the end; `delete` removes a block (`--block` only; an empty text is refused); `--draft` saves it unpublished. Exit 3 means another writer got there first: read the page again before repeating (a repeated append adds twice).
- `kb doc update PAGE --base N (--text T | --file F)` rewrites the whole page from the version you read; only for a page you write from scratch.
- `kb doc comment PAGE --quote "exact words of one paragraph" --text T` (no `--quote`: on the page); `kb doc comments PAGE [--state open|resolved]`; `kb doc reply THREAD --text T [--as NAME]`; `kb doc resolve|reopen THREAD`.
- `kb doc move PAGE --parent P [--after SIBLING]`, `kb doc copy PAGE [--title T] [--children]`, `kb doc rm PAGE --yes` (recycle bin), `kb doc restore PAGE`, `kb doc versions PAGE`, `kb doc restore-version PAGE N`, `kb doc import PROJECT PATH` (Markdown file or folder).
- `kb diagram new PROJECT FILE.drawio --title T` from a draw.io XML file. Put the `[Name](diagram:dg_...)` line it prints on its own line in a page: `kb doc edit PAGE --section S --mode append --text '[Name](diagram:dg_...)'`. `kb diagram save ID FILE.drawio --base N`, `kb diagram show ID --path OUT.drawio [--force]`, `kb diagrams [PROJECT]`, `kb diagram rm ID --yes`, `kb diagram restore ID`.
- `kb upload FILE (--page PAGE [--section S | --find T | --block ID] | --ticket KEY [--body T]) [--alt T]` (not from a hidden `.folder`); `kb attach KEY FILE [--no-post]`. `kb sketch new|save|show`, `kb canvases [PROJECT | --all]`, `kb canvas new|update|comment|show|design-system|design-system-set|rm|restore` (`comment` takes `--thread T --as NAME`; `design-system` takes `--section all|tokens|components|catalog`): arguments in `kb help diagram`.
- **After you change a Docs page or a canvas, listen for comments on it.** The command prints a `listen:` line: run that command in the background (your harness's background run, with its longest timeout), add `--as YOUR-NAME` if you are not Claude, and carry on with the user. It returns when they send comments. Answer each thread (`kb doc reply THREAD --text T`, or `kb canvas comment ID TEXT --thread T`), then run the `next:` command it printed. Stop when it says `do_not_reconnect` or `closed`, and do not restart a run that was stopped with no output: comments are kept for the next one. After the user stopped you, a later `listen:` line says when you may listen again: do what it says. No `listen:` line means you are already listening there, or the app is older.
- Other stream commands: `kb stream listen (canvas|doc) ID [--as NAME]` (subscribe and wait in one call), `kb stream status|subscribe|wait|mode|flush|state|unsubscribe ...` (`kb help stream`).
- Highlights readers made on a page cannot be created or changed by you.

## Projects, members, branches, schedules, knowledge

- `kb project new NAME PREFIX [--color #rrggbb]`, `kb project edit PROJECT [--name N] [--color C] [--repo-path P] [--worktree-template T] [--worktree-default true|false]`.
- `kb member add PROJECT NAME`, `kb member rm PROJECT MEMBER --yes`.
- `kb branch KEY add NAME [--from B] [--status S] [--pr URL] [--worktree PATH]`, `kb branch KEY update|rm|checkout NAME`.
- `kb schedule list|get|new|edit|preview|pause|resume|run|rm ...` (AI schedules; needs an AI team), `kb knowledge index|search WORDS|read DOC|memory|remember TEXT|forget NOTE [--project P]`, `kb wait [PROJECT] [--since N] [--timeout S]` waits for board news.
- `ai_run` works only inside runs the board starts; `kb call` reaches it but the board refuses it elsewhere.

## Rules

- Do what the user asks, including a status they name.
- On your own, move a ticket to `review` when the work and its tests are done; never to `done` (the user closes it).
- Log what you tried and what failed in the work log, your own mistakes too. Record test results on the test case, not only in chat. Tick a criterion only when it is really met.
- Do not open new tickets unless asked. Read a ticket before you change it. When a command is refused, read its message: it names the next command.
