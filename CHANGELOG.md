# Changelog

Every release of kanban-kit, newest first. The versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html); the notes come from the
pull requests (see CONTRIBUTING.md).

## [0.4.0] - 2026-12-13

### Added

- Add the kk-idea skill to grow a rough idea into a researched, debated report ([#8](https://github.com/iamcaominhtien/kanban-agent-kit/pull/8))

  - New skill `kk-idea` in `lean-agents` (now 2.1.0): develops a rough idea into a researched, debated report. On sonnet it cost 2.08 and 1.51 USD on earlier texts (14 and 3 minutes) and 1.08 USD on a later one (3 minutes). The last edits to the text (always run the rebuttal turn, no sleep, list each lane's queries) have not been run. The debate needs a model that starts subagents; haiku wrote it itself in its runs.
  - `kk-idea` is told to check what its prior-art lane searched: if it used a single wording, a second lane looks for an existing tool before the debate (not yet observed in a run). On request, `kk-advisor` gives a second opinion on the report.
  - A denied read or write now exits 1 (was 2) and tells you to check the permissions and run the command again.


### Fixed

- Name the Windows npm package kanban-kit-windows-x64, npm refused the win32 name as spam ([#7](https://github.com/iamcaominhtien/kanban-agent-kit/pull/7))

## [0.3.0] - 2026-12-13

### Added

- Publish to npm and Windows, and turn a user-scope MCP server off ([#5](https://github.com/iamcaominhtien/kanban-agent-kit/pull/5))

  - kanban-kit can be installed with npm: `npm i -g kanban-kit`, or tried with `npx kanban-kit tui`.
  - Releases include a Windows build (`x86_64-pc-windows-msvc`, a `.zip`).
  - An MCP server of `~/.claude.json` can be turned off for every project, from the TUI at user scope or with `kanban-kit disable mcp NAME --scope user`. A running Claude Code may write the server back: restart it after the change.
  - Installing a bundle with hooks through `npx` is refused with a message to install globally first.

## [0.2.0] - 2026-12-12

### Breaking changes

- Install context-saving skills and subagents, and work the Kanban board with kanban-kit kb ([#2](https://github.com/iamcaominhtien/kanban-agent-kit/pull/2))

  - BREAKING: `kanban-kit kanban skill` no longer turns the Kanban MCP server off. Add `--mcp-off` for the old behaviour; `kanban-kit kanban mcp` turns the server on only when kanban-kit turned it off. The `kanban-ticket` skill no longer uses Python or the REST API: it calls `kanban-kit kb`, which needs `kanban-kit` on PATH and a board app running (board 5.6.0).
  - New: `kanban-kit kb` (tickets, items, docs, drawings, schedules, knowledge, `batch`, `call`, `doctor`).
  - New: `kanban-kit install`, `uninstall` and `bundles` for skills, subagents and hooks, with safe writes and a manifest; bundles `kanban-ticket`, `lean-agents`, `limit-agents`; commands `agent`, `subagent-model`, `limits`, `memory`; TUI tab "Limits" and keys `m`, `d`, `F`; `K` has three states.
  - Fixed: the TUI no longer spins at 100% CPU after its terminal is closed; a settings file with a duplicate key written with escapes is refused instead of losing one of the blocks.
  - Measured: with haiku on five small tasks the skill and the MCP tools finished 10/10 each; the skill used about 28% fewer input tokens per run (143,000 against 199,000, mostly cache reads) at the same reported cost. The three agents and the skill add about 270 tokens to the first request.

## [0.1.0] - 2026-12-12

### Added

- Add kanban-kit to switch Claude Code plugins, MCP, skills, agents and tools ([#1](https://github.com/iamcaominhtien/kanban-agent-kit/pull/1))

  `kanban-kit` shows what Claude Code loads at the start of a session (system prompt, tool schemas, MCP instructions, skill and agent listings), measured from the first request recorded in your own transcripts, and switches plugins, MCP servers, claude.ai connectors, skills, agents, desktop-app tools and built-in tools on or off, at user or project scope, from a CLI (`list`, `status`, `enable`, `disable`, `context`) or a six-tab TUI. Every change is a minimal edit of the settings file with a backup and a diff to confirm. Switching off the built-in `Artifact` and `Workflow` tools cut a real first request from 44.8k to 30.3k tokens.
