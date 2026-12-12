# Changelog

Every release of kanban-kit, newest first. The versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html); the notes come from the
pull requests (see CONTRIBUTING.md).

## [0.1.0] - 2026-12-12

### Added

- Add kanban-kit to switch Claude Code plugins, MCP, skills, agents and tools ([#1](https://github.com/iamcaominhtien/kanban-agent-kit/pull/1))

  `kanban-kit` shows what Claude Code loads at the start of a session (system prompt, tool schemas, MCP instructions, skill and agent listings), measured from the first request recorded in your own transcripts, and switches plugins, MCP servers, claude.ai connectors, skills, agents, desktop-app tools and built-in tools on or off, at user or project scope, from a CLI (`list`, `status`, `enable`, `disable`, `context`) or a six-tab TUI. Every change is a minimal edit of the settings file with a backup and a diff to confirm. Switching off the built-in `Artifact` and `Workflow` tools cut a real first request from 44.8k to 30.3k tokens.
