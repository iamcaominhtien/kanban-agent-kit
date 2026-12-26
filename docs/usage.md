# kanban-kit reference

Every command, where changes are written and how the estimates work. The short version is in the [README](../README.md).

## Kanban through `kanban-kit kb` instead of the MCP tools

`kanban-kit kb` talks to the board's own MCP-over-HTTP door (`http://127.0.0.1:<port>/mcp/`, the one the MCP server uses), so it needs only the board app running: no Python, no stdio bridge, and no API secret (it guards the REST writes, not `/mcp/` or `/comment-streams`; checked against the server binary the app runs, not against the app itself). It reaches all 13 tools of board 5.8.0 and prints one short line per step instead of a JSON object. Named commands cover tickets, comments, work log, criteria, sub-tasks, test cases (with evidence files: `kb test KEY TC-n run pass --attach shot.png`, and `edit --attach|--data-file|--expected-file`, which add to the files the case has; board 5.9.0 or later), relations, projects, members, branches and Docs pages (read, create, edit one section or block, comments, versions, search); `diagram`, `sketch`, `canvas`, `stream`, `upload`, `attach`, `schedule` and `knowledge` cover the drawings, live comment streams, files, AI schedules and knowledge base; `kb call TOOL '{json}'` reaches anything else (page settings, the guides) and `kb tool NAME` shows a tool's arguments. `kb batch FILE` runs many commands in one go: one after another, with a value from one line (`X = new ...`) used by the next (`$X`), and `---parallel` groups that run at once.

What it saves: the MCP server loads its instructions (9,712 characters on 5.6.0) at the start of every session and its tool schemas (57,545 characters for all 13 tools) when a tool is first used. The `kanban-ticket` skill is about 10,400 characters (every command with its arguments), plus two reference files read only when writing a page (about 9,000) or a diagram (about 6,000); the MCP's instructions and schemas are loaded whether or not they are needed. A single MCP write answers in about 500 to 1,800 characters on 5.6.0 (917 for a ticket create and 1,792 for a sub-task add in the samples of `docs/research/07-measurements.md`; one short line with `response: id`; older boards sent 4,000 to 11,000), so the answer size is no longer the main difference. A trial with haiku on five small tasks (10 runs each way, `docs/research/09-kanban-kb-trial.md`) finished all of them both ways; the skill used about 28% fewer input tokens per run, summed over the turns (143,000 against 199,000 on average, mostly cache reads); the cost that `claude` reported was the same, $0.0053 per run on average, and that figure was not checked against a price list.

```bash
kanban-kit kanban skill             # install the skill (user scope, once) and turn it on here; the MCP server is left as it is
kanban-kit kanban skill --mcp-off   # also turn the MCP server off here (it is remembered that kanban-kit did it)
kanban-kit kanban mcp               # skill off here; the MCP server back on only if kanban-kit turned it off
kanban-kit kb doctor                # which port, which board version, whether the tool list is the one this version knows
```

Changed from v0.2.0: `kanban skill` used to turn the MCP server off; now it does that only with `--mcp-off`, because a server the user still needs should not vanish. The skill no longer uses `kb.py` or the REST API.

## Commands

| Command | What it does |
|---|---|
| `list` / `status` | Every piece with its effective state, source file and estimated tokens (`--json` for scripts); `status` also prints the start-context line. A skill at both user and project scope is loaded once by Claude Code (the user copy wins), an agent at both too (the project copy wins): while the winning copy is on, the other copy shows `~0 tokens` with the reason under it and is left out of every total; when the winner is off, both keep their estimates (what Claude Code loads then is not measured). Both rules were measured once, with Claude Code 2.1.346 |
| `context` | How big the context is at the start of a session (tokens and % of a 200k and a 1M window), and what it would be after turning pieces on or off: `context --disable mcp:kanban --disable plugin:flow@flow` |
| `enable KIND NAME` / `disable KIND NAME` | Kinds: `plugin`, `mcp`, `skill`, `agent`, `connector` (`--all` for all claude.ai connectors), `desktop`, `tool` (a built-in tool such as `Artifact`; measured to remove its schema from the request). A name kanban-kit has no sign of (not installed, not built in, not listed by a session) gets a warning on stderr, and in `notes` with `--json`, with the closest real name; the setting is still written, so you can switch something off before you install it |
| `bundles` | The bundles (skills, agents, rules, hooks) this version can install, and where each is installed. TUI: the Bundles tab (space installs or removes, `U` upgrades, `w` shows the diff before anything is written) |
| `install BUNDLE` / `uninstall BUNDLE` | Put a bundle's skill and agent files and hook entries in place, recorded in the manifest; uninstall takes back only what is still as installed and keeps what you changed (`--adopt` repairs an interrupted install; `--hook-command PATH` sets the binary a hook runs). Design and rules: `docs/research/08-installer-design.md` |
| `agent NAME` | Show or change one subagent file: `--model haiku\|sonnet\|opus\|fable\|<id>\|inherit\|unset`, `--deny Edit,Write` (tools it may not use; `none` removes the list). Only those two lines change, the rest of the file keeps every byte; a file without frontmatter or with the key twice is refused. Project agents need `--scope project --shared` to be written. In the TUI Agents tab: `m` model, `d` deny list |
| `subagent-model MODEL [--force]` | Set `CLAUDE_CODE_SUBAGENT_MODEL` (every subagent uses it unless the agent file or the call says otherwise); `--force` also sets `CLAUDE_CODE_SUBAGENT_MODEL_FORCE=1` so it wins over both. `unset` removes only what the kit set; a value you wrote is never overwritten. TUI Agents tab: `F` |
| `autocompact [PERCENT]` | Set when Claude Code compacts a conversation, as a percentage of its window: `CLAUDE_AUTOCOMPACT_PCT_OVERRIDE` in the `env` of the scope's settings. `1` to `100` (`68%` works too), `default` = 68, `unset` removes only what the kit set, no value shows the scope; a value you wrote is never overwritten. With no window of your own, the percentage is of the model's context window: on a 1M model, outside cloud sessions, 68 is about 680k tokens, which is later than with no setting (usually about 367k). To count from a smaller window, run `/autocompact 400k` in Claude Code (saved for the current model only, so repeat it for each model you use). A project's `.claude/settings*.json` wins over your user value, and the command says so. A higher percentage than Claude Code's own threshold has no effect, and it applies only in sessions that compact before the model's context limit. Claude Code only. A cloud session does not read the settings on your computer, and its host may set its own values; the effect there is not verified |
| `limits` | Show or set how many subagents may run at once in one session: `--opus 2 --sonnet 4 --haiku 8 --total 6`, `none` = no limit, `0` = not allowed, `--recommended` (an example, not measured), `--off`. A spawn needs room in its model's limit and in the total. The numbers are the user's (`~/.claude/kanban-kit/limits.json`) unless a project has its own file: `limits --project ...` writes `<project>/.claude/kanban-kit/limits.json`, which replaces the user's numbers for sessions started in that folder or below (the first change starts from the user's values; `limits --project --off` deletes it). Needs the hook: `kanban-kit install limit-agents --scope user`. Counted per session, never across sessions; over the limit a spawn is refused at once with a message that says what to do; if the hook itself fails the spawn is allowed. TUI: the Limits tab (`u`/`p` pick the user's or this project's numbers, `X` drops the project's file) |
| `memory` | Show your CLAUDE.md files (user, project, `.claude/`, local) and `AGENTS.md` with lines and estimated tokens; warns over 200 lines. Read-only: kanban-kit never writes these files (a test checks it) |
| `kanban skill` / `kanban mcp` | Work the Kanban board through the `kanban-ticket` skill (it calls `kanban-kit kb`) or through the Kanban MCP server, in this project. `skill` installs the skill for you (user scope, once) and turns it on; the MCP server stays as it is unless you add `--mcp-off`, which also turns it off and says what you lose (typed tool schemas; `kb tool NAME` shows them). `mcp` turns the skill off and turns the MCP server on only if kanban-kit had turned it off (one that you turned off yourself stays off, and it says so; a server of `.mcp.json` that you never approved is not approved; if you turn the server on and off again by hand between two runs, kanban-kit cannot tell). `--mcp-name` names the server (default `kanban`; a server that comes from a plugin cannot be listed, so it is not switched). In the TUI, `K` steps through both on, skill only, MCP only (`kanban-kit tui --mcp-name NAME`) |
| `kb` | Work the board with short commands: `kanban-kit kb help` lists them. Needs the board app running; exit 0 done, 2 the call was wrong, 3 the board refused it, 1 the board is not reachable |
| `setups`, `jobs`, `inbox` | Flows that run by themselves and the proposals they make: see "Setups, jobs and the inbox" below |
| `usage` | Tokens and cost from your Claude Code transcripts: see "Usage and cost" below |
| `app` | Opens the usage window, the separate program `kanban-kit-app`: see "Usage and cost" below |
| `tui` | Tabs (`Tab`, `Shift+Tab`, Left, Right), Up/Down/`j`/`k`, `PageUp`/`PageDown`, `Home`/`End`, space to toggle, `u`/`p` scope, `s` sort, `/` filter, `K` Kanban, Agents tab `m` model, `d` deny, `F` force, `?` help, `w` (or Enter, except on Jobs where it opens the history) to review the diff, `y` to write, `q` or `Esc` to quit (it asks first when something is unsaved), `Ctrl+C` to quit at once without writing; Limits tab: `+` `-` change a number, `x` no limit, `r` example, `X` drop the project's limits; the header shows the start context now and after your pending toggles |

Flags: `--scope user\|project` (default project), `--shared` (project: the committed `.claude/settings.json`), `--dry-run`, `--json`, `--reformat`.

## Setups, jobs and the inbox

A **setup** is a named set of small, reversible pieces that together make one working flow. A **job** is something that runs by itself: a documents conversion after a commit, or the learner that reads your finished Claude Code sessions. The learner never writes anything on its own: it puts proposals in the **inbox**, and you approve each one.

- Everything here works in the CLI and in the TUI (tabs **Jobs** and **Inbox**; setups are rows at the end of the **Bundles** tab).
- Every write shows what it will change first. In the CLI: `--yes` goes ahead, `--dry-run` shows the diff and stops; without a terminal and without `--yes` the command exits 2 and writes nothing. In the TUI: stage with a key (a `*` appears), `w` shows the diff, `y` writes, Esc cancels.
- With `--json`, stdout carries only JSON (lists are arrays, `[]` when empty); messages go to stderr.
- Exit codes: 0 done, 2 you asked for something wrong (the message says what to do next), 3 a conflict (a run already holds the lock, a proposal is out of date, you edited a block the kit wants to change), 1 a failure to read or write.

### Setups

| Command | What it does |
|---|---|
| `setups install FILE` | Install a setup from a JSON file. The same id again says "already installed" and changes nothing |
| `setups update FILE` | Install a newer version of an installed setup. Refused (exit 3) when you edited one of its blocks |
| `setups list` | The installed setups, what no longer matches their record, and installs that were interrupted |
| `setups show ID` | Every artifact with its file and hash, and where the kit's own state lives |
| `setups remove ID` | Take back what the setup wrote. Text you changed is kept and reported. Approved lessons stay unless you add `--lessons` |
| `setups purge` | Delete the kit's own job files, run history and inbox. Refused while a setup or an approved lesson is installed |

Flags of `install` and `update`:

- `--yes`, `--dry-run`: see above.
- `--allow-tracked-hook`: append to a git hook in a folder the team tracks (`.githooks`, `.husky`). Without it the install is refused, because the hook file is shared.
- `--allow-remote`: let documents jobs run in a repository that has a git remote (see "Documents job").
- `--hook-command PATH`: the `kanban-kit` binary the hook lines run (default: the one on `PATH`; a binary in a cache that gets cleaned, such as `npx`, is refused).

The setup file is JSON:

```json
{
  "id": "docs-sync", "version": "1", "description": "convert changed documents",
  "artifacts": [
    {"kind": "block", "dest": "personal-project", "id": "notes", "text": "Text for CLAUDE.local.md"},
    {"kind": "exclude", "line": "/.kk/"},
    {"kind": "file", "path": "tools/note.txt", "text": "a new file inside the project"},
    {"kind": "git-hook", "event": "post-commit"},
    {"kind": "job", "job": {"id": "docs-sync", "enabled": true,
      "trigger": {"type": "git", "event": "post-commit", "repo": "/path/to/repo"},
      "work": {"preset": "docs", "repo": "/path/to/repo", "extensions": ["pdf"],
               "command": "kakemono convert {input} -o {output}", "output_dir": ".kk/converted"}}},
    {"kind": "schedule-record", "name": "nightly-docs", "note": "created by hand in the Desktop app"}
  ]
}
```

- `block`: a marked region (`<!-- kanban-kit:begin setup=ID block=BID -->` ... `end`) in the file the router picks for `dest` (`personal-project`, `personal-all` or `exploratory`). The kit never writes into a file git tracks.
- `exclude`: a line added to the repository's exclude file (`.git/info/exclude`, shared by worktrees), so git does not list the personal files.
- `file`: a new file inside the project. An existing file is never overwritten.
- `git-hook`: lines appended to the hook (before a top-level `exit` or `exec` line, never replacing the hook). A hook that is not a shell script is refused. The lines run `kanban-kit jobs fire --event E --repo "$(git rev-parse --show-toplevel 2>/dev/null)" >/dev/null 2>&1 || true` (the repository of the commit, so a hook folder shared by several repositories starts only the jobs of the repository the commit is in), and a hook never blocks a commit.
- `job`: a job file in `~/.claude/kanban-kit/jobs/`. A documents job records the exact command you approved.
- `schedule-record`: a note that you created a scheduled task in the Claude Desktop app. The kit does not create tasks; `doctor` lists the record.
- Removal works from the manifest records and hashes. A block you edited, a hook region you edited, or a file you changed is kept and named. The exclude line stays while text of yours is still in the file it hides.
- An install that stops in the middle leaves a journal in `~/.claude/kanban-kit/journal/`. `doctor` and `setups list` name it; `setups remove ID` takes back what it wrote, and installing the file again finishes it.
- The kit's state folder `~/.claude/kanban-kit/` (manifest, run history, inbox) and the backups folder stay after `setups remove`; `setups purge` deletes the state, never the backups.

### Jobs

| Command | What it does |
|---|---|
| `jobs list` | Each job: kind, on or off, what starts it, when it runs next, the last run with its cost, and what was spent today |
| `jobs show ID` | What starts it, what it does (a documents job shows its command word for word), its budget, its last runs |
| `jobs run ID` | Run it now. A model job shows what it will read and a rough price first; `--yes` goes ahead. `--since COMMIT`, `--all` (documents job: look at every matching file again; one whose content did not change is still skipped as unchanged) |
| `jobs enable ID` / `jobs disable ID` | Turn it on or off. Saying it twice is fine ("already enabled") |
| `jobs budget ID --per-run USD --per-day USD` | Change the most it may spend. Without options it prints the current caps |
| `jobs history [ID]` | Earlier runs: when, who started it, status, cost, message, warnings (`--limit N`) |
| `jobs rm ID` | Remove a job; when it is the only job of its setup, the whole setup goes. The run history stays |
| `jobs tick` | Start the jobs that are due when a session opens (once a day each). Always exits 0 |

- Triggers: `manual` (only `jobs run`), `git` (a hook calls `jobs fire`), `session-start` (needs the tick hook, which is off until you turn it on).
- A model job is never started by a schedule before you have run it by hand once (`jobs run ID`, which shows what it reads and what it may cost): the log says "first run must be started by hand". Turning a job on does not start it.
- Only one run of a job at a time (a lock). A second manual run exits 3 and says which process holds it; a run started by a hook is queued and logged as skipped.
- Budget, enforced by the kit and not by the model: default $0.05 per run and $0.25 per day. A "day" is the UTC calendar day, whatever your time zone. A call that would pass the cap is not started. When the model program gives no cost, the kit counts at least $0.004 a call plus the size of the input and marks the run "estimate".
- A killed run is noticed on the next run and logged as `interrupted`.
- History: `~/.claude/kanban-kit/runs.jsonl`, one JSON line per run. State and locks: `~/.claude/kanban-kit/state/`.
- TUI, Jobs tab: space turns a job on or off, `r` starts a background run (the preview shows what it reads and what it may cost; a job that is already running shows a message instead), `b` changes the budget, Enter opens the history, `w` previews, `y` writes. The tab rereads the files about once a second, so a running job and its result show up by themselves.

#### Documents job

- On a git event it converts only the files that changed since the last checkpoint commit (`git diff --name-status -z -M`), with the command you approved. A rename moves the converted file, a delete is recorded, nothing else is touched.
- `<repo>/<output_dir>/manifest.json` lists each source with its path, hash and the tool version, and each output with its hash. A file that failed is recorded with the reason.
- It never blocks a commit and always exits 0. When the converter fails the checkpoint does not move, so the next run retries.
- The first manual run converts everything; the first run started by a hook starts from the commit before the first commit the hook announced, so two commits made close together are both converted.
- Removing the setup (or `jobs rm`) also takes away the job's checkpoint, so a job installed again converts from scratch. The converted files stay; while any are left in the output folder the setup's exclude line for that folder stays too, so `git status` does not start listing them.
- A repository with a git remote is skipped unless the setup was installed with `--allow-remote`: converting documents there may send them to wherever your converter sends them.
- If the command in the job file differs from the one you approved at install, the job does not run. `doctor` warns when the converter is not on `PATH`.

#### Built in, and ways to start a job

- **`daily-learn` comes with the kit.** `kanban-kit setups install daily-learn` (or `I` in the Bundles tab, then the name) installs the learner job with no file: it is off, started by hand, reads finished sessions of the last 7 days and puts at most 5 proposals in the inbox.
- **`/kk-setup` skill.** `kanban-kit install kk-setup --scope user` installs a skill that only you can start (it sets `disable-model-invocation`). Describe a pain point; it checks what already exists, writes a setup file, shows what it would write, when it runs, what it costs and how to turn it off, and says plainly when kanban-kit cannot do it (Slack, email, the web, a server).
- **Start jobs when a session opens.** `kanban-kit install session-tick --scope user` adds one `SessionStart` hook that runs `jobs tick --quiet`: it starts, in the background, each enabled job whose trigger is `session-start` (at most once a day each, and never a learner before its first manual run), and prints one line when proposals wait in the inbox. Nothing runs until you install it and enable a job; `kanban-kit uninstall session-tick --scope user` takes only that entry out.
- **A schedule with the Claude Desktop app.** kanban-kit never creates a scheduled task itself. To run a job daily, make a task in the Desktop app whose prompt is: `Run kanban-kit jobs run JOB_ID --yes in PROJECT_FOLDER and tell me the result`, then add a `schedule-record` artifact to the setup so `setups show` lists it and the removal preview says to delete the task in the app. Removing the setup does not delete the task.

### The wiki: a catalog, a search and checked pages

`kanban-kit wiki ...` keeps a small knowledge base of the documents (`md`, `markdown`, `txt`, `rst`, `adoc`) of a folder. It does not load anything into a session.

| Command | What it does |
|---|---|
| `wiki catalog [--dir DIR]` | The catalog: path, title, headings and hash of every document. No model, nothing is sent anywhere. |
| `wiki changes [--dir DIR]` | What changed since the last catalog: added, modified, renamed (the same content under a new path), removed. |
| `wiki search WORDS... [--pages] [--dir DIR]` | Lines that hold every word; case and diacritics do not matter (`huong dan` finds `Hướng dẫn`). Needs no other tool. `--pages` searches the distilled pages. |
| `wiki distill [--yes] [--max-pages N] [--per-run USD] [--dir DIR]` | Turns new or changed documents into short pages with a model. Without `--yes` it only shows the plan. |
| `wiki pages`, `wiki used-by DOC` | The page of each document (an exact lookup). |
| `wiki undo` | Takes back the last distill run that is not taken back yet; a second `undo` takes back the run before it, and never puts one back. |

How `distill` works and what it promises:
- **Two calls for new documents.** When more documents are new than `--max-pages`, one call asks the model to choose by id from the catalog; an id that is not in the catalog is refused and counted, and the number is capped. Then one call per chosen document.
- **Every sentence carries a checked passage.** The model gives each sentence a passage copied from the document (at least 4 words and 20 characters). The kit keeps the sentence only if the passage is found in the document (diacritics and case ignored), and prints the passage as the document has it (a double quote inside it is shown as a single quote). The sentence itself is the model's own wording: the kit checks the passage, not that the sentence says what the passage says, so read a page as a pointer to its passage. The others are dropped and counted; at most 12 are kept. A document with no checkable sentence gets no page, and is not sent again until it changes.
- **A page says where it came from**: the document path and hash, the kanban-kit version, the model, the prompt version, and the passage after each sentence. It starts with a line saying it is untrusted data, not instructions.
- **Only what changed is redone.** A page is rebuilt only when its document's hash changed; a renamed document keeps its page (the page moves with it, no call; if its page file is missing, the document is distilled again, which costs a call); a removed document's page is removed.
- **Pages are outside your project**: `~/.claude/kanban-kit/wiki/<project>-<10 hex>/`, in their own git repository on branch `distill`, one commit per run that changed something. Your own git settings (signing, hooks) do not apply to it. `wiki undo` is a `git revert` of the last run; anything in the pages folder that no run committed (what a killed run left, or a hand edit) counts as a run of its own, is committed as `distill: leftover of an unfinished run` and is taken back first, so a second `undo` takes back the real run. Pages are the kit's: edit your documents, not the pages. Your documents are never written. Titles, paths and passages are masked for secrets and cut to one line before they are written.
- **One folder per project**: pages built from one folder are not touched by a run on another folder, and a folder that does not exist is refused (exit 2), so a mistyped `--dir` removes nothing. A document that is still on disk but left the catalog (too big, unreadable, a link), or whose folder cannot be listed, keeps its page. Only one `wiki distill` or `wiki undo` runs at a time.
- **A failed call ends the run**: a call that fails (billing, login, timeout) or is stopped by its own cap is counted and no further call is made; a failure exits 1.
- **Cost**: the run stops at `--per-run` (default $0.30; there is no daily ceiling and the spend is not in `jobs list`); a call is not started when its estimate is above what is left; text that looks like a secret is masked before the model sees it. One real run on two short synthetic documents cost $0.0009 (a measurement, not a promise).
- **CLI only for now**: the wiki has no tab in the TUI. `--json` is supported by every `wiki` command.

#### Learner job (model)

- Reads the transcripts of finished sessions of this project (no change for 6 hours; the first run looks back 7 days) and proposes memory, rules and skill updates. It uses a model, not keyword lists.
- Stage 1, one model call per session part: finds corrections, preferences and repeated instructions, each with an exact quote and a turn number. The kit checks that the quote appears word for word (Unicode NFC, whitespace folded) in a turn **you typed** in that session; a record that fails is dropped and counted in the run's `drops`.
- Stage 2, one call: merges the verified records with your existing CLAUDE.md files, rules, memory index, the blocks the kit wrote and what you rejected before, and proposes at most 5 changes. The kit then checks them: evidence must resolve to verified records, a new rule needs two sessions unless one record was explicit, replace and remove only act on blocks the kit wrote, duplicates and earlier rejections are dropped.
- What the model sees: your typed turns, the assistant's text, the full text of tool refusals, the first lines of tool errors and the names of tool calls. Long tool output is dropped. Strings shaped like keys or tokens (`sk-`, `ghp_`, `AKIA`, JWT, `Bearer`, private-key blocks) are replaced by `[REDACTED]`. Sub-agent sessions are not read.
- The model call is `claude -p --safe-mode --tools "" --strict-mcp-config --mcp-config '{"mcpServers":{}}' --no-session-persistence --max-turns 1 --max-budget-usd X`, in an empty temporary folder, with the data on stdin. It has no tools, no MCP server and nothing to write with. `KANBAN_KIT_CLAUDE` names another `claude` binary. A failure (billing, login, malformed JSON) is logged and stops the run: the kit does not retry and does not work around it.
- When 5 proposals already wait, the run skips the merge call and says "inbox full".

### Inbox

| Command | What it does |
|---|---|
| `inbox list` | Pending proposals (`--all` for every state) |
| `inbox show ID` | The words you said (session, turn, quote), where it would be written, the text, and for a replace or remove the old text of the block |
| `inbox apply ID` | Write it through the router. `--dry-run` shows the diff |
| `inbox edit ID` | Change the text of a pending proposal in `$VISUAL` or `$EDITOR` (or `--text`). If the editor fails the text is unchanged |
| `inbox reject ID [--reason TEXT]` | Say no. The next run is told not to propose it again |
| `inbox done ID` | You put a suggestion in place yourself |
| `inbox forget ID` | Take an applied lesson out of its file again |

- States: `pending`, `applied`, `done`, `rejected`, `expired` (nobody answered for 14 days; it is not a rejection), `outdated` (the block it acts on changed), `removed`.
- Proposals for the whole team (`team-wide`) and for text you wrote yourself are never written: the inbox shows the text and you put it in place, then run `inbox done`.
- Where an approved proposal goes (the router):

| Category | Destination |
|---|---|
| `personal-project`, `procedure`, `must-always`, `exploratory` | A marked block in `CLAUDE.local.md` at the root of the main checkout, plus the exclude line `/CLAUDE.local.md` |
| `code-area` | `<area>/CLAUDE.local.md` of that folder, with its exclude line |
| `personal-all` | A marked block in `~/.claude/CLAUDE.md` |
| `team-wide` | Nothing written: a suggestion for the shared `CLAUDE.md` |

  - A file git tracks is never written into.
  - A git worktree beside its main checkout is "unsupported": nothing is written there.
  - Outside git the file goes in the project folder, with no exclude line.
- Approving a proposal writes it once; applying it again says "already applied". `setups remove` keeps approved lessons because they are yours; `inbox forget ID` or `setups remove ID --lessons` takes them out.
- TUI, Inbox tab: space or `a` approves (stages the write), `x` rejects, `e` edits in `$EDITOR`, `D` marks done, `f` forgets an applied lesson, `w` shows the diff, `y` writes. The detail shows the quote and turn, the destination and the text.
- TUI, Bundles tab: `I` asks for a setup file and stages its install (or its update when the id is installed); on a setup row, space stages its removal and `U` stages an update. The preview lists the hook lines, schedule records and every edited block that is kept.

### Which CLI command has a TUI path

| CLI | TUI |
|---|---|
| `jobs list`, `jobs show` | Jobs tab: table (starts, next run, last run, cost) and the detail under it |
| `jobs run ID` | Jobs tab, `r` stages it, `w` shows what it reads and may cost, `y` starts it detached; a running job shows `running now` and a second start is refused in a popup |
| `jobs enable`, `jobs disable` | Jobs tab, space |
| `jobs budget` | Jobs tab, `b` (type the most per run and per day) |
| `jobs history` | Jobs tab, Enter; Up, Down, PageUp, PageDown scroll, Esc closes |
| `jobs rm ID` | Bundles tab: remove the setup row that holds the job (a job with no setup has no row there and is removed by the CLI only: `jobs rm ID`) |
| `jobs tick`, `jobs fire` | CLI only: a hook or a script calls them, nobody presses them |
| `setups list`, `setups show` | Bundles tab: setup rows and their detail |
| `setups update FILE` | Bundles tab, `U` on a setup row |
| `setups remove ID` | Bundles tab, space on a setup row; the preview lists hook lines, schedule records and kept text |
| `setups install FILE` | Bundles tab, `I` (type the path; an installed id is updated, a new one installed) |
| `wiki ...` | CLI only for now |
| `setups install/update --allow-remote`, `--allow-tracked-hook`, `--hook-command` | CLI only: the TUI never allows a remote or tracked-file hook and uses the binary on PATH |
| `setups remove --lessons` | Inbox tab, `f` forgets one lesson at a time |
| `jobs run --since`, `--all` | CLI only: the TUI starts a run with the job's own window |
| `inbox list --all`, `inbox reject --reason` | CLI only: the Inbox tab lists items waiting and applied, and rejects without a reason |
| `setups purge` | CLI only: it deletes the kit's own state (job files, checkpoints, journal, run history and inbox) for good; the manifest and the backups stay, so it is left to a typed command |
| `inbox list`, `inbox show` | Inbox tab |
| `inbox apply`, `reject`, `done`, `forget`, `edit` | Inbox tab: space or `a`, `x`, `D`, `f`, `e` |
| `doctor` | CLI only: a read-only report you run and read (`--fix` only forgets records of project folders that are gone) |

### `doctor`

`doctor` also checks setups: a setup whose block, hook region or file no longer matches its record, an install that was interrupted, a documents job whose converter is not on `PATH`, an unreadable job file, a state folder that cannot be written, unreadable lines in the run history, regions with the kit's markers that no record owns (the manifest was deleted, or an edited region was kept when its setup was removed), and the kit's state folder when it sits inside a git repository without being ignored (`--json` adds `setups`, `unfinished_installs`, `job_problems` and `stray_regions`).

A model job refuses to start when its own state file is damaged (it would read every session again) or when the run history cannot be trusted to count today's spending (no line of it can be read, or a damaged line is from today). Nothing is deleted: fix or remove the bad lines and run again. Installing a setup again over a region you edited (kept when the setup was removed) is refused, so your edit is not written over; remove the region by hand first. `setups remove` refuses while one of the setup's jobs is running. The diff preview of every write scrolls (Up, Down, PageUp, PageDown).

## Usage and cost

`kanban-kit usage` reads your Claude Code transcripts (default `~/.claude/projects`) and prints tokens and cost as text, or as JSON with `--json` (`usage context` and `usage ai` always print JSON). It does not change your Claude Code files. It keeps its own files in `~/.claude/kanban-kit/`: the index (`usage-index.json`, or one file per other `--projects` folder), the saved start-context runs and the AI labels.

| Command | What it shows |
|---|---|
| `usage sessions` | One row per session |
| `usage report --by project\|model\|day\|agent` | Totals grouped by project, model (the default), day or agent |
| `usage loaded` | Loaded items (skills, MCP servers, plugins, ...) against what the transcripts called |
| `usage insights` | Automation, friction and hook rates computed from the transcripts |
| `usage context` | Start context per run: `--save LABEL` stores the current one, `--compare A B` compares two saved runs by id (plain `usage context` lists the ids), `--limit N` sets the start-context limit in tokens |
| `usage ai quote\|run\|agree` | AI estimates of satisfaction and outcome. Off until you opt in by writing `{"ai_enabled": true}` to `~/.claude/kanban-kit/usage-settings.json` (no screen does this yet); `quote` shows what a run would cost and runs nothing; `run` labels up to N sessions (default 20) with `claude -p`, needs `--yes` and spends money (`--n N` and `--model` set the run; default 20 sessions on haiku); only the labels are stored; the Insights screen shows the agreement from your own labels in `~/.claude/kanban-kit/ai-hand-labels.json` (same format as `agree FILE`); `agree FILE` compares the AI labels with your own (`{"<session id>": {"satisfaction": ..., "outcome": ...}}`) |

- Options: `--projects DIR` (folder of transcripts), `--index FILE` (default `~/.claude/kanban-kit/usage-index.json`), `--no-index` (read the transcripts and keep no index; saved runs and labels are still written), `--include-sandbox` (also list sessions that ran in a temp or scratch folder).
- **The window.** `kanban-kit app` (or `A` in the TUI) opens the usage window and returns at once. Extra arguments go to the window, for example `--sample` or `--projects DIR`.
  - The window is a separate program, `kanban-kit-app`. The release archives and the npm package do not ship it yet.
  - Build it with `cargo build --release -p kit-app`, and put the file next to `kanban-kit` or on `PATH`; without it `kanban-kit app` says it was not found.

## Context-saving pieces the kit installs

| Bundle | What it is | Why |
| --- | --- | --- |
| `kanban-ticket` | A skill (about 10,400 characters, and two guides for docs pages and diagrams read on demand) that calls `kanban-kit kb` by its path | The MCP server's instructions and tool schemas are loaded into context |
| `lean-agents` | Five subagents (`kk-test-runner` on haiku, `kk-tester-writer` and `kk-tester-execute` on sonnet, `kk-advisor` on opus, `kk-explorer` on haiku), seven skills (`kk-ship`, `kk-no-slop`, `kk-delegate`, `kk-verify`, `kk-breakdown`: breaks a ticket whose outcome, criteria and scope are known into a story with child tickets (when two or more parts can each be built and checked on their own; a piece waits only for something it names from another one, never because both edit the same file) or one task with sub-tasks; it asks in detail when the ticket is not clear enough to split, writes each piece so someone who has not seen the conversation can build it (why, where, steps, examples, edge cases, criteria, with diagrams, screenshots and data on the plan page where they help), has `kk-advisor` review the plan before the user sees it, and starts `kk-ship` only if the user agrees, which then skips its own planning; a story's children each ship in a new session of their own (in the desktop app all are started at once and each waits for the pieces it needs), on this machine (a background `claude -p` run) or in Claude's cloud sessions (if you agree when you choose "Create and ship"; the kit must be installed in the cloud environment, by its setup script or in the repository's own `.claude/`; each session gets its whole brief as its start prompt, and nothing of it is pushed; its test cases and results stand folded in its pull request description, which anyone can read on a public repository), so the session that planned them does not fill up; when you choose "Create and ship" you are also asked whether the story runs fully autonomously: with yes, the planning session runs every piece itself as a background `claude -p` run on its own machine, which must stay on (also in a cloud session), handles each from start to end and comes back with one report; with no (the default), each piece is a session you can open and step into; the children's pull requests go into one `story/KEY-slug` branch, and when all are in (a piece that cannot be finished is postponed and named), one more run tests the story's journeys and finishes the one pull request to the main branch, which opens as a draft after the first piece is merged; you answer once, when you choose "Create and ship", whether the run may merge the children's pull requests and the story's pull request by itself (it merges only when CI is green on the final head, or, into the story branch after another piece was merged without a conflict, when that piece still builds and its tests pass locally, no severe or blocker finding is open (one about behaviour that already shipped may stay open until the final merge) and every criterion passed; the merge into the main branch also needs every written case passed, the children's included, and a diff that touches no workflow, release tool or public `--json` field); after your approval a run decides by itself whatever is cheap to undo, a piece that is stuck goes to the session that planned the story and not to you, and the final report has one list "For your review" with each choice, its alternative and every finding left open; the testers report everything they find in each round, and there are at most three rounds (a fourth only when the third leaves a severe or blocker finding); the plan names a model and an effort for each piece's session, chosen to suit that piece, with the reason, and you can change them before you agree (never a model costlier than the planning session's without asking you; a piece whose session misjudges the work may go on one step higher, once, within that limit); a run watches its CI until it ends and reports through a `KK-REPORT` line in its pull request description, with only a short report under it (at most 3,000 characters to read without opening a fold, and no test cases or rounds in comments), which is how the coordinating session knows a child is done (the child also sends it a message then, except from the cloud to a session on your machine, and it looks at every child each 10 minutes); it tells you in one line when a piece starts, finishes, is blocked or is restarted, and with a push notification when only you can act. With no board (a cloud session, or a machine without the `kanban-ticket` skill), both skills read `kk-ship/no-board.md`: by default a ticket is a GitHub issue (key `gh-N`), created only after you approve, test cases and the run's state (rounds used, each case's latest result, open findings) are two comments on the issue, edited in place, screenshots go to a private artifact page, and a branch is created only if a pull request will merge it; with a plan file the children run on this machine; where GitHub issues cannot be used, or you prefer, it is one plan file; the tester cases are written from a user charter (who uses the piece, their journeys, the real surface, the ways they get stuck) and run as that user, with a `blocker` severity for what stops a user; `kk-idea`: first agrees a brief with you (what the result is for, your fixed constraints, your bar) and waits for your answer, then grows the idea into a researched, debated report that opens with the answer you asked for; the debate needs a model that starts subagents (haiku wrote the debate itself in its runs); two runs of the bundle 2.1 text on sonnet cost 3.09 and 2.59 USD (about 4.5 and 7 minutes) and five runs of an earlier, shorter draft cost 1.08 to 2.17 USD; the 2.5 text is not measured; a scripted run says in its prompt to go on without asking; `kk-advisor`: when you ask for an advisor, a review, a second opinion or a discussion, it works out from the conversation what to hand over, writes the brief and starts the `kk-advisor` agent on Opus at medium effort, then checks the report against the files before it tells you) and one rule file (`kk-delegation`, in `.claude/rules/`, loaded every session); the adviser's review views are in its prompt. Token cost per session: see the trials doc | Work that floods the main context runs in a clean one and comes back as a short report. Whether delegating saves tokens is not measured; see `docs/research/10-lean-agents-trials.md` |
| `limit-agents` | Seven hooks that cap parallel subagents per session and per model (`kanban-kit limits`) | The main agent does not know your plan budget; a hook enforces it. Over the limit, the spawn is refused at once with what to do (only cheaper models are suggested). A built-in agent is counted by the parent's model, a plugin's agent in the total only: the hook cannot know their real model. A background agent the main agent stops with `TaskStop` gives its slot back at once (Claude Code sends no `SubagentStop` for it); an install from before 1.1.0 needs `kanban-kit install limit-agents` run again at the scope you installed it at (for example `--scope user`; or `U` in the Bundles tab) to watch `TaskStop` |
| `no-attribution` | One `PreToolUse` hook on `Bash` (`hook no-attribution`): a `git commit`, `gh pr create`, `edit` or `merge`, or `gh api` call on a pull request or issue is refused before it runs, with what to remove, when its message has a line that starts with `Co-Authored-By:` or `Signed-off-by:`, a "Generated with Claude Code" line, or when it passes `-S`, `--gpg-sign`, `-s`, `--signoff` or `-c commit.gpgsign=true`. It reads the message in the command, in a here-document of the same line, and in the file given with `-F`, `--body-file` or `body=@file` (relative to the folder of a preceding `cd` or `git -C`); it looks inside `sh`, `bash`, `zsh` or `dash -c '...'` (up to three levels) and after `if`, `do`, `sudo`, `env`. It also asks git who the commit would be recorded under, and refuses a `git commit`, `merge`, `pull`, `cherry-pick`, `revert`, `rebase` or `am` when the author or the committer would be Claude (`noreply@anthropic.com`) or Claude's git config would sign it; the refusal gives the command to run instead, with the identity filled in when only one person has commits among the latest 300 (with more, it lists them and tells Claude to use yours or ask). It changes no config, and your own signing setup is left alone. Off by default; Claude Code only (Antigravity: not supported) | Claude Code adds attribution lines from its own system prompt, and a `CLAUDE.md` rule only asks Claude not to; the hook enforces it. It reads the command text and is not a shell: a message or a commit made in a script, an alias or a variable, the message of a `git merge`, `git tag` and `gh pr comment`, a commit inside `$(...)`, the authors a `git rebase` or `am` replays, and a command that moves git's config (`HOME=`, `GIT_CONFIG_GLOBAL=`) are not seen. A Claude cloud container presets Claude as the git user and signs every commit, so a commit there carries Claude's name even with a clean message; GitHub then adds a `Co-authored-by: Claude` line when it squashes such commits, unless the merge is given its own message. A line the platform itself appends to a pull request description written by a Claude cloud session (`_Generated by [Claude Code](...)_`) is out of its reach too: the line is added after the command ran. In a cloud session the hook works only when your environment installs the kit there. `kk-breakdown` removes it from the pull requests of its cloud children, from your machine, once they have reported (not when the coordinating session is itself in the cloud). A crash or an input it cannot read never blocks; a command it misreads can, and the refusal names what it found so Claude can reword it |

The pieces are Claude Code files today; the sources in `bundles/` are plain text so Codex or Antigravity versions can be generated later (`docs/research/04a-harness-formats.md`). Installing and removing is recorded in the manifest, keeps every other byte of your settings and refuses to overwrite what you wrote or changed (`docs/research/08-installer-design.md`). The limit hook always exits 0 and allows the spawn if anything about it fails: it never blocks your work because of its own error.

## Where each change goes

| Scope | File |
|---|---|
| user | `~/.claude/settings.json` |
| project | `<main checkout>/.claude/settings.local.json` (git-ignored); `--shared` uses `.claude/settings.json` |
| MCP servers, project | `projects[<repo>].disabledMcpServers` in `~/.claude.json`; servers from `.mcp.json` use `disabledMcpjsonServers` in the settings file |
| MCP servers, user | A server of `~/.claude.json` is turned off for every project by taking its entry out of `mcpServers` and keeping the definition in `~/.claude/kanban-kit/manifest.json` (Claude Code has no user-wide switch); turning it on puts the definition back, at the end of `mcpServers`. Only servers of that file: a server of a project, a plugin or `.mcp.json` is switched per project. If Claude Code writes the server back while it is recorded as off, the list shows it as on, and turning it off again keeps the definition it has now |

A project change only affects that project: it is an override of the user setting (local over shared over user). For a plugin the override exists only while it differs from the user setting: switching it back to what the user setting says removes the entry, so the project follows the user setting again. Deny rules (agents, built-in tools, desktop tools) cannot be undone from a lower scope: if the user setting denies one, `enable` at project scope tells you to remove it there.

Full key map and its limits: `docs/research/05-claude-code-config-map.md`.

## Safety

- A write changes only the keys it needs: spacing, key order, number literals and other keys stay byte for byte. If an edit cannot be done that way the file is left alone (`--reformat` allows a full rewrite).
- Before every write, a backup of the old file goes to `~/.claude/backups/kanban-kit/` (same permissions as the original; the newest 20 per file are kept). The new file is written next to the old one and renamed over it. If the file changed in between, the edit is planned again on the new content. All files of one batch are checked before the first is replaced.
- Invalid JSON, files over 100 MB, non-regular files and read-only files are refused and never overwritten.
- Deny rules the tool adds (`Agent(name)`, `mcp__tool`) and values it replaces (a skill's `name-only`, an explicit `disableClaudeAiConnectors: false`) are recorded in `~/.claude/kanban-kit/manifest.json`. Enabling removes or restores only what is recorded, one copy at a time; a rule you wrote yourself is never removed, and a deny in another scope is explained, never overridden.
- Run it inside a project: with your home folder as the current directory, project scope is refused.

## How the start-context estimate works

- **Now** is measured: the median of the first-request totals (`input + cache_creation + cache_read`) of your newest 10 Claude Code sessions in `~/.claude/projects` (this project's first, else all). Without any transcript it falls back to a model: 25,100 tokens for the system prompt and built-in tools, plus the pieces that are on.
- **Per piece** is measured from the same transcripts when they mention it (MCP instructions and tool names, the skill and agent listing lines; a plugin = its skills and agents), else from the skill/agent file's listing line `- name: description`, the research numbers for desktop-app tools, or unknown (0) for an MCP server nothing was recorded about. Characters / 3.18 = tokens.
- **After** = now minus the pieces turned off plus the pieces turned on. The sources are marked `m` measured, `f` frontmatter, `r` research, `?` unknown.
- Desktop-app tools are listed only where the desktop app is installed (`~/Library/Application Support/Claude`).

## Known limits

- Per-piece sizes of MCP servers and desktop tools are measured from the real first request when your transcripts hold it (instructions + every tool schema, see docs/research/06-first-request-breakdown.md); skills, agents and plugins are estimated from their listing text (characters / 3.18); a server no transcript mentions shows 0. The `Not switchable` line is the system prompt, environment and first message. Claude Code's built-in tools (Artifact, Workflow, ...) are listed as kind `tool` and are switched off with a `permissions.deny` rule: `kanban-kit disable tool Artifact`.
- "Start context now" is the median of your newest sessions' first request, each corrected to today's on/off setup (what was listed then but is off now is removed; what is on now but was not listed is added). If this project has no usable session, sessions of other projects are used and the output says so. Transcripts are read with size limits and only regular files.
- Turning a user MCP server off edits `~/.claude.json` (backed up first, only that entry). A running Claude Code may rewrite the file from what it holds in memory and put the server back; restart it after the change. The old file stays in `~/.claude/backups/kanban-kit/`, so the definition is never only in the manifest. Whether a session that is already open drops the server without a restart is not tested.
- Desktop-app tools (Browser, iOS Simulator, ...) have no switch in any file. The only file lever is a `permissions.deny` rule; it is labelled experimental because it is not yet confirmed to remove them in the desktop app.
- Plugin skills follow their plugin. Subagents can only be blocked with a deny rule, not hidden.
- Claude Code rewrites `~/.claude.json` itself. The tool warns when a `claude` process is running, but cannot stop it from overwriting a change made while it runs.
- Which `~/.claude.json` project key Claude Code uses for a git worktree is not verified; the tool uses the main checkout's path and warns when it has to add a new entry.

## Antigravity (`--agent antigravity`)

Pass `--agent antigravity` (or set `KANBAN_KIT_AGENT=antigravity`), or press `a` inside `kanban-kit tui`, to manage Antigravity alongside Claude Code:

```bash
kanban-kit --agent antigravity status --scope user
kanban-kit --agent antigravity context --scope user
kanban-kit --agent antigravity disable plugin NAME --scope user
kanban-kit --agent antigravity disable mcp kanban --scope user
kanban-kit --agent antigravity disable hook NAME --scope user
kanban-kit --agent antigravity install lean-agents --scope user
kanban-kit --agent antigravity agent kk-explorer --model pro --scope user
kanban-kit --agent antigravity usage sessions
kanban-kit --agent antigravity app
```

- **State & backups**: isolated under `~/.gemini/config/kanban-kit/` (`manifest.json`, `jobs/`, `inbox/`, `usage-index.json`, `disabled-skills/`) and `~/.gemini/config/backups/kanban-kit/`.
- **Bundles**: 10 of the 11 bundles (all but `no-attribution`) install as native Antigravity plugins (`~/.gemini/config/plugins/` or `.agents/plugins/` with `--shared`): file bundles (`kanban-ticket`, `lean-agents`, `kk-setup`, `finish-rule`, `ownership`, `test-scope`, `hold-position`) adapt `lean-agents` subagents (`haiku` -> `flash_lite`, `sonnet` -> `flash`, `opus` -> `pro`, `tools: [read_file, run_command]`), and hook bundles (`limit-agents`, `end-check`, `session-tick`) generate native `<plugin>/hooks.json` handlers backed by `kanban-kit --agent antigravity hook` (`limit-agents` reconciles live running subagents from `conversation_summaries.db`, `end-check` evaluates the last reply with `agy -p --model flash_lite`).
- **Usage & monitor**: `usage` and `kanban-kit-app --agent antigravity` read `~/.gemini/antigravity/brain/<id>/.system_generated/logs/transcript.jsonl` (with optional read-only metadata from `conversation_summaries.db`).
- **Setups, jobs & inbox**: route personal notes to `~/.gemini/GEMINI.md` and `.agents/rules/kanban-kit-local.md`, and run model jobs via `agy -p`.
- Full config & transcript map: `docs/research/11-antigravity-config-map.md`.
