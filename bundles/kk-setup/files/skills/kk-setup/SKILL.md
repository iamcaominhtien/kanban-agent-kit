---
name: kk-setup
description: "Turn a pain point into a kanban-kit setup file (a note block, a git hook, a job), or say plainly that it cannot be done. Start it yourself with /kk-setup and describe the pain."
disable-model-invocation: true
---

The user describes something that keeps going wrong or that they keep forgetting. Your job: decide whether a **setup** fixes it, and if so write the setup file and show what it would do. A setup is one JSON file that `{{KANBAN_KIT}} setups install FILE` installs and `setups remove ID` takes back exactly.

## 1. Understand before you write

Ask only what changes the file, one batch, each with your default. Look first: read the project's CLAUDE.md, `CLAUDE.local.md`, rules and `{{KANBAN_KIT}} setups list` and `jobs list`.

- **It already exists** (a rule already says it, a setup already does it): say so, show where, and stop. Do not write a second copy.
- **One line is enough** (the pain is "Claude should always do X"): tell the user to add that one line to their own `CLAUDE.local.md` themselves, or offer a `block` setup if they want it removable. Do not build a job for a sentence.
- **It needs something kanban-kit cannot do**: Slack, email, a web page, an account, a server, anything that must be sent outside this machine, a trigger it does not have. Say "not supported" in plain words, name what is missing, and stop. Do not invent a workaround that sends data out.
- **Information is missing** and no default is safe (which folder, which converter command): ask once. Do not guess a path or a command.

## 2. What a setup can hold (artifacts)

| kind | fields | what it does |
|---|---|---|
| `block` | `dest`, `id`, `text` | a marked text block in a personal file. `dest` is `personal-project` (project `CLAUDE.local.md`) or `personal-all` (`~/.claude/CLAUDE.md`). Never a team file. |
| `exclude` | `line` | a line in `.git/info/exclude` |
| `file` | `path` (relative, inside the project), `text` | a file the setup owns |
| `git-hook` | `event` (`post-commit`, ...) | lines appended to the hook; never replaces it, never blocks a commit |
| `job` | `job` = `{id, enabled, trigger, work, budget}` | `trigger` is `{"type":"manual"}`, `{"type":"git","event":"post-commit","repo":"<abs path>"}` or `{"type":"session-start"}` (it runs when a Claude Code session starts, through the `session-tick` bundle); `work` is the learner (`{"preset":"learner","stage1_model":"haiku","stage2_model":"sonnet","window_days":7,"finished_hours":6,"max_proposals":5}`) or a documents job (`{"preset":"docs","repo":"<abs path>","extensions":["pdf"],"command":"<tool> {input} -o {output}","output_dir":".kk/converted"}`) |
| `schedule-record` | `name`, `note` | only a record: the kit cannot create a Desktop scheduled task; the user makes it in the Claude Desktop app |

`daily-learn` is built in: `{{KANBAN_KIT}} setups install daily-learn` learns lessons from the project's Claude sessions into an inbox the user approves one by one. Offer it before writing a new learner.

## 3. Show the plan, then the file

Before any command, give the user this in short plain words:
- **What it does**, in one sentence.
- **What it writes and where** (each artifact, the exact file).
- **When it runs** (trigger) and that a new job starts **off**.
- **What it can cost** (a model job: the per-run and per-day cap; a documents job: nothing).
- **What the user approves** (a model job: each proposal; a documents job: the exact command, word for word).
- **How to turn it off and remove it**: `jobs disable ID`, `setups remove ID`.
- **How to tell it works**: what the user will see (an inbox item, a converted file, a history line).

Then write the file outside any repository the team shares (the project's own folder is fine only if it is git-ignored), run `{{KANBAN_KIT}} setups install FILE --dry-run`, and show the user the output. Stop there: the user installs it themselves with `--yes` or in the TUI (Bundles tab, `I`). A setup with a git hook calls the kanban-kit binary found on PATH; `--hook-command` names another one.

## Rules

- Never write into a file the team shares (a tracked CLAUDE.md, a tracked hook folder).
- Never put personal data, tokens or passwords in a setup file.
- A documents job needs its own `output_dir` that holds only converted files and does not overlap its source folders.
- Do not run a model job yourself: it spends money and sends the project's sessions to a model. The user starts it.
