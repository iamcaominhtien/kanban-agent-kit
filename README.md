# Kanban Agent Kit

Ready-made setup that connects AI coding agents to [Kanban Board MCP](https://github.com/iamcaominhtien/kanban-board-mcp): the MCP config, skills and instructions each agent needs to work tickets, docs and test cases on your board.

> **Status:** early. The layout and commands below are the plan, not all built yet.

## Supported agents

| Agent | What the kit installs |
|---|---|
| Claude Code | MCP server entry, skills, `CLAUDE.md` snippet |
| Codex | MCP server entry, `AGENTS.md` snippet |
| Antigravity | MCP server entry, rules |
| More later | Cursor, Gemini CLI, Copilot... |

## What is in the kit

- **MCP config**: points the agent at your Kanban board server (stdio or HTTP).
- **Skills and rules**: how to pick up a ticket, keep the work log, add test cases, and move it to Review.
- **Instructions**: a short block for each agent's instruction file (`CLAUDE.md`, `AGENTS.md`, ...).

## Quick start

You need a running Kanban Board MCP server first (see its README).

```bash
npx kanban-kit init
```

It asks which agents you use, then writes their config into the current project. Re-run it any time to update.

## Layout

```
agents/      one folder per agent (config, skills, instructions)
shared/      text every agent gets (the ticket workflow)
```

## License

See [LICENSE](LICENSE).
