# Kanban Agent Kit

Ready-made setup that connects AI coding agents to [Kanban Board MCP](https://github.com/iamcaominhtien/kanban-board-mcp): the MCP config, skills and instructions each agent needs to work tickets, docs and test cases on your board.

> **Status:** early. `kanban-kit list|enable|disable|status|tui` for Claude Code works; the rest of the layout and commands below are the plan.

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

The first piece that works is `kanban-kit`, a terminal tool that turns Claude Code's plugins, MCP servers, skills, agents and desktop-app tools on or off, for you (user) or for one repo (project). Why: a fresh session spends about 87k tokens on what is loaded at start, about half of it MCP servers, plugins and desktop tools (measured from Claude Code's own session transcripts).

```bash
cargo run -p kit-cli -- list --scope project      # what is on, with estimated tokens
cargo run -p kit-cli -- disable plugin flow@flow --scope project
cargo run -p kit-cli -- tui                       # the same, as an interactive screen
```

The `npx kanban-kit init` command below is still the plan, not built.

### Commands

| Command | What it does |
|---|---|
| `list` / `status` | Every piece with its effective state, source file and estimated tokens (`--json` for scripts); `status` also prints the start-context line |
| `context` | How big the context is at the start of a session (tokens and % of a 200k and a 1M window), and what it would be after turning pieces on or off: `context --disable mcp:kanban --disable plugin:flow@flow` |
| `enable KIND NAME` / `disable KIND NAME` | Kinds: `plugin`, `mcp`, `skill`, `agent`, `connector` (`--all` for all claude.ai connectors), `desktop`, `tool` (a built-in tool such as `Artifact`; measured to remove its schema from the request) |
| `tui` | Tabs, space to toggle, `u`/`p` scope, `s` sort, `/` filter, `?` help, `w` to review the diff, `y` to write; the header shows the start context now and after your pending toggles |

Flags: `--scope user\|project` (default project), `--shared` (project: the committed `.claude/settings.json`), `--dry-run`, `--json`, `--reformat`.

### Where each change goes

| Scope | File |
|---|---|
| user | `~/.claude/settings.json` |
| project | `<main checkout>/.claude/settings.local.json` (git-ignored); `--shared` uses `.claude/settings.json` |
| MCP servers (project only) | `projects[<repo>].disabledMcpServers` in `~/.claude.json`; servers from `.mcp.json` use `disabledMcpjsonServers` in the settings file |

A project change only affects that project: it is an override of the user setting (local over shared over user). For a plugin the override exists only while it differs from the user setting: switching it back to what the user setting says removes the entry, so the project follows the user setting again. Deny rules (agents, built-in tools, desktop tools) cannot be undone from a lower scope: if the user setting denies one, `enable` at project scope tells you to remove it there.

Full key map and its limits: `docs/research/05-claude-code-config-map.md`.

### Safety

- A write changes only the keys it needs: spacing, key order, number literals and other keys stay byte for byte. If an edit cannot be done that way the file is left alone (`--reformat` allows a full rewrite).
- Before every write, a backup of the old file goes to `~/.claude/backups/kanban-kit/` (same permissions as the original; the newest 20 per file are kept). The new file is written next to the old one and renamed over it. If the file changed in between, the edit is planned again on the new content. All files of one batch are checked before the first is replaced.
- Invalid JSON, files over 100 MB, non-regular files and read-only files are refused and never overwritten.
- Deny rules the tool adds (`Agent(name)`, `mcp__tool`) and values it replaces (a skill's `name-only`, an explicit `disableClaudeAiConnectors: false`) are recorded in `~/.claude/kanban-kit/manifest.json`. Enabling removes or restores only what is recorded, one copy at a time; a rule you wrote yourself is never removed, and a deny in another scope is explained, never overridden.
- Run it inside a project: with your home folder as the current directory, project scope is refused.

### How the start-context estimate works

- **Now** is measured: the median of the first-request totals (`input + cache_creation + cache_read`) of your newest 10 Claude Code sessions in `~/.claude/projects` (this project's first, else all). Without any transcript it falls back to a model: 25,100 tokens for the system prompt and built-in tools, plus the pieces that are on.
- **Per piece** is measured from the same transcripts when they mention it (MCP instructions and tool names, the skill and agent listing lines; a plugin = its skills and agents), else from the skill/agent file's listing line `- name: description`, the research numbers for desktop-app tools, or unknown (0) for an MCP server nothing was recorded about. Characters / 3.18 = tokens.
- **After** = now minus the pieces turned off plus the pieces turned on. The sources are marked `m` measured, `f` frontmatter, `r` research, `?` unknown.
- Desktop-app tools are listed only where the desktop app is installed (`~/Library/Application Support/Claude`).

### Known limits

- Per-piece sizes of MCP servers and desktop tools are measured from the real first request when your transcripts hold it (instructions + every tool schema, see docs/research/06-first-request-breakdown.md); skills, agents and plugins are estimated from their listing text (characters / 3.18); a server no transcript mentions shows 0. The `Not switchable` line is the system prompt, environment and first message. Claude Code's built-in tools (Artifact, Workflow, ...) are listed as kind `tool` and are switched off with a `permissions.deny` rule: `kanban-kit disable tool Artifact`.
- "Start context now" is the median of your newest sessions' first request, each corrected to today's on/off setup (what was listed then but is off now is removed; what is on now but was not listed is added). If this project has no usable session, sessions of other projects are used and the output says so. Transcripts are read with size limits and only regular files.
- Desktop-app tools (Browser, iOS Simulator, ...) have no switch in any file. The only file lever is a `permissions.deny` rule; it is labelled experimental because it is not yet confirmed to remove them in the desktop app.
- Plugin skills follow their plugin. Subagents can only be blocked with a deny rule, not hidden.
- Claude Code rewrites `~/.claude.json` itself. The tool warns when a `claude` process is running, but cannot stop it from overwriting a change made while it runs.
- Which `~/.claude.json` project key Claude Code uses for a git worktree is not verified; the tool uses the main checkout's path and warns when it has to add a new entry.

## Layout

```
agents/      one folder per agent (config, skills, instructions)
shared/      text every agent gets (the ticket workflow)
```

## License

See [LICENSE](LICENSE).
