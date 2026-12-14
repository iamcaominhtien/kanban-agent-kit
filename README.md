# Kanban Agent Kit

`kanban-kit`: a terminal tool (CLI and TUI) for [Claude Code](https://claude.com/claude-code) that shows what a session loads at the start (plugins, MCP servers, skills, agents, desktop-app tools, built-in tools) and switches each one on or off, for you or for one project. It also installs context-saving skills, subagents and hooks, and works a [Kanban Board MCP](https://github.com/iamcaominhtien/kanban-board-mcp) board with short commands (`kanban-kit kb`).

> **Status:** early. Claude Code is the only supported agent. Codex, Antigravity and others are plans only; the bundle sources in `bundles/` are plain text so versions for them can be generated later.

## Why

A fresh Claude Code session spent about 87k tokens on what is loaded at start, about half of it MCP servers, plugins and desktop tools (measured from Claude Code's own session transcripts, see `docs/research/`). `kanban-kit` shows that and lets you cut it.

## Install

```bash
npm i -g kanban-kit      # macOS (arm64, x64), Linux x64, Windows x64; needs Node 18+
npx kanban-kit tui       # or just try it, without installing
```

Install it with `-g` before `kanban-kit install` adds a hook: `npx` keeps the binary in a cache it cleans, and `install` refuses to name a binary there. Without Node: download the archive for your system from the [releases](https://github.com/iamcaominhtien/kanban-agent-kit/releases) (a Windows archive comes with the first release after the Windows build is merged), or `cargo build --release` (`target/release/kanban-kit`).

## Use

```bash
kanban-kit tui                                       # the interactive screen (most people only need this)
kanban-kit list --scope project                      # what is on, with estimated tokens
kanban-kit disable plugin flow@flow --scope project  # turn one piece off for this project
kanban-kit bundles                                   # what the kit can install
kanban-kit install lean-agents --scope user          # install a bundle
kanban-kit doctor                                    # check the kit's own records
```

| Command | What it does |
|---|---|
| `list`, `status`, `context` | What is on, how big the start context is, and what it would be after a change |
| `enable` / `disable KIND NAME` | Plugins, MCP servers, skills, agents, connectors, desktop tools, built-in tools |
| `bundles`, `install`, `uninstall` | Skills, agents, rules and hooks the kit ships |
| `agent`, `subagent-model`, `limits` | Subagent models, deny lists and per-session caps (user or project) |
| `kanban skill` / `kanban mcp`, `kb` | Work a Kanban board by skill + CLI or by MCP |
| `memory`, `doctor` | Your CLAUDE.md files; the kit's records |
| `setups`, `jobs`, `inbox` | Small reversible flows (a git hook, a job), jobs that run by themselves with a budget and a history, and an inbox of proposals the learner makes from your finished sessions, for you to approve one by one |
| `wiki` | A catalog of your documents, a search that ignores diacritics, and short pages a model distills from them with a passage from the document checked for every sentence (`wiki catalog`, `search`, `distill`, `undo`) |

`--scope user|project` (default project), `--shared`, `--dry-run`, `--json`. Every command, flag and the TUI keys: [docs/usage.md](docs/usage.md).

## Bundles

- **`kanban-ticket`**: a skill that calls `kanban-kit kb`, instead of loading the MCP server's instructions and tool schemas.
- **`lean-agents`**: subagents (test runner, tester, adviser, explorer), skills (`kk-ship`, `kk-no-slop`, `kk-delegate`, `kk-verify`, `kk-breakdown`, which breaks a ticket whose outcome, criteria and scope are known into a story with child tickets or one task with sub-tasks, each written so a newcomer can build it (steps, examples, edge cases, diagrams and data where they help), has an adviser review the plan, and ships it with `kk-ship` if you agree, each child of a story in a session of its own; `kk-idea`, which agrees a brief with you (what the result is for, your fixed constraints, your bar), then develops the idea into a researched, debated report; two runs of the bundle 2.1 text on sonnet cost 3.09 and 2.59 USD each (about 4.5 and 7 minutes), the current text is not measured; an earlier draft cost 1.08 to 2.17 USD) and a rule file, so work that floods the context runs in a clean one. Whether it saves tokens is not measured: `docs/research/10-lean-agents-trials.md`.
- **`limit-agents`**: hooks that cap parallel subagents per session and per model. They never block your work because of their own error.

Three options aimed at an agent that asks permission to finish its own work. All are **off until you switch them on** (`kanban-kit install <name> --scope user`, or the Bundles tab), and none of them is proven to change the agent's behaviour: [the research](docs/research/11-finish-your-own-work.md).

- **`finish-rule`**: a rule file that tells the agent to finish in-scope work, to ask only about hard-to-undo actions, real choices and facts only you have, and to show evidence per requirement before it says a task is done.
- **`ownership`**: a rule file with one sentence that makes the agent act as owner of the codebase. Anthropic reports that this changes behaviour (duplicated code is combined, extra tests and notes appear, summaries can miss small changes). At user scope it applies to every project. Your instructions and rules files still come first.
- **`end-check`**: a `Stop` hook of kind `prompt`. After each reply a small model (`haiku`) reads the ending and, at most once per reply, can send the agent back if it asked permission for work that was already part of the task (3 of 9 in a small test of version 1.0.0; 4 of 4 normal endings let through). It adds one extra model call and up to 30 seconds per reply, at user scope runs in every session (also `claude -p`), needs no `kanban-kit` binary, and is refused with `--shared`.

One option aimed at test runs that cost time and prove nothing new. It is **off until you switch it on** (`kanban-kit install test-scope --scope user`), and not proven to change the agent's behaviour.

- **`test-scope`**: a rule file that tells the agent to run the tests of what it changed, none after a changelog or docs edit, and not to repeat a green run when nothing changed since; the whole suite is left to CI, or run once at the end.

## Safety

- A settings write changes only the keys it needs, keeps every other byte, keeps a backup in `~/.claude/backups/kanban-kit/`, and is atomic.
- Files it did not write are never overwritten or removed. Invalid JSON and read-only files are refused.
- Claude Code rewrites `~/.claude.json` itself: a change made while `claude` runs can be overwritten.
- Windows: the tests pass in CI, but how Claude Code runs the kit's hook command there is not verified.

## More

- [docs/usage.md](docs/usage.md): full reference and how the estimates work
- [docs/research/](docs/research): measurements and design notes
- [CONTRIBUTING.md](CONTRIBUTING.md), [CHANGELOG.md](CHANGELOG.md), [LICENSE](LICENSE)
