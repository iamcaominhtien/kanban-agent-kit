# Changelog

Every release of kanban-kit, newest first. The versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html); the notes come from the
pull requests (see CONTRIBUTING.md).

## [0.2.0] - 2026-12-12

### Added

- Install context-saving skills, subagents and a parallel-subagent limit ([#2](https://github.com/iamcaominhtien/kanban-agent-kit/pull/2))

  - New: `kanban-kit install`, `uninstall` and `bundles` for skills, subagents and hooks, with safe writes and a manifest.
  - New bundles: `kanban-ticket` (board tickets through a short skill instead of the MCP server), `lean-agents`, and `limit-agents` (limit parallel subagents per model).
  - New commands: `agent`, `subagent-model`, `limits`, `memory`; new TUI tab "Limits" and keys `m`, `d`, `F` on the Agents tab.
  - Fixed: the TUI no longer spins at 100% CPU after its terminal is closed.
  - Fixed: a settings file with a duplicate key written with escapes is refused instead of losing one of the blocks.
  - Measured: the three agents and the skill add about 270 tokens to the first request (44,981 to 45,249 with `claude -p --model haiku`). The saving when they are used is not measured.

## [0.1.0] - 2026-12-12

### Added

- Add kanban-kit to switch Claude Code plugins, MCP, skills, agents and tools ([#1](https://github.com/iamcaominhtien/kanban-agent-kit/pull/1))

  `kanban-kit` shows what Claude Code loads at the start of a session (system prompt, tool schemas, MCP instructions, skill and agent listings), measured from the first request recorded in your own transcripts, and switches plugins, MCP servers, claude.ai connectors, skills, agents, desktop-app tools and built-in tools on or off, at user or project scope, from a CLI (`list`, `status`, `enable`, `disable`, `context`) or a six-tab TUI. Every change is a minimal edit of the settings file with a backup and a diff to confirm. Switching off the built-in `Artifact` and `Workflow` tools cut a real first request from 44.8k to 30.3k tokens.
