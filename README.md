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

### Kanban through a skill instead of the MCP server

The Kanban MCP server answers every write with the whole ticket (about 4,000 to 11,000 characters each (median 4,343 for a status update, up to 10,985 for adding a sub-task), measured on real sessions: `docs/research/07-measurements.md`). The built-in `kanban-ticket` bundle is a short skill with a small script (`kb.py`, Python standard library only) that talks to the board's REST API and prints a few lines per step. It needs the board app running.

```bash
kanban-kit kanban skill     # install the skill (user scope, once), MCP server off and skill on in this project
kanban-kit kanban mcp       # back: MCP server on, skill off in this project
```

### Commands

| Command | What it does |
|---|---|
| `list` / `status` | Every piece with its effective state, source file and estimated tokens (`--json` for scripts); `status` also prints the start-context line |
| `context` | How big the context is at the start of a session (tokens and % of a 200k and a 1M window), and what it would be after turning pieces on or off: `context --disable mcp:kanban --disable plugin:flow@flow` |
| `enable KIND NAME` / `disable KIND NAME` | Kinds: `plugin`, `mcp`, `skill`, `agent`, `connector` (`--all` for all claude.ai connectors), `desktop`, `tool` (a built-in tool such as `Artifact`; measured to remove its schema from the request) |
| `bundles` | The bundles (skills, agents, hooks) this version can install, and where each is installed |
| `install BUNDLE` / `uninstall BUNDLE` | Put a bundle's skill and agent files and hook entries in place, recorded in the manifest; uninstall takes back only what is still as installed and keeps what you changed (`--adopt` repairs an interrupted install; `--hook-command PATH` sets the binary a hook runs). Design and rules: `docs/research/08-installer-design.md` |
| `agent NAME` | Show or change one subagent file: `--model haiku\|sonnet\|opus\|fable\|<id>\|inherit\|unset`, `--deny Edit,Write` (tools it may not use; `none` removes the list). Only those two lines change, the rest of the file keeps every byte; a file without frontmatter or with the key twice is refused. Project agents need `--scope project --shared` to be written. In the TUI Agents tab: `m` model, `d` deny list |
| `subagent-model MODEL [--force]` | Set `CLAUDE_CODE_SUBAGENT_MODEL` (every subagent uses it unless the agent file or the call says otherwise); `--force` also sets `CLAUDE_CODE_SUBAGENT_MODEL_FORCE=1` so it wins over both. `unset` removes only what the kit set; a value you wrote is never overwritten. TUI Agents tab: `F` |
| `limits` | Show or set how many subagents may run at once in one session: `--opus 2 --sonnet 4 --haiku 8 --total 6`, `none` = no limit, `0` = not allowed, `--recommended`, `--off`. Needs the hook: `kanban-kit install limit-agents --scope user`. Counted per session, never across sessions; over the limit a spawn is refused at once with a message that says what to do; if the hook itself fails the spawn is allowed. TUI: the Limits tab |
| `memory` | Show your CLAUDE.md files (user, project, `.claude/`, local) and `AGENTS.md` with lines and estimated tokens; warns over 200 lines. Read-only: kanban-kit never writes these files (a test checks it) |
| `kanban skill` / `kanban mcp` | Work the Kanban board through the `kanban-ticket` skill (short commands: the results of a standard 8-step ticket workflow came to 2,346 instead of about 55,000 characters, a 96% cut in result text; tokens were not measured) or through the Kanban MCP server, in this project: `skill` installs the skill for you (user scope, once), turns the MCP server off here and the skill on; `mcp` does the reverse. `--mcp-name` names the server (default `kanban`). In the TUI, `K` stages the same swap |
| `tui` | Tabs, space to toggle, `u`/`p` scope, `s` sort, `/` filter, `?` help, `w` to review the diff, `y` to write; the header shows the start context now and after your pending toggles |

Flags: `--scope user\|project` (default project), `--shared` (project: the committed `.claude/settings.json`), `--dry-run`, `--json`, `--reformat`.

### Context-saving pieces the kit installs

| Bundle | What it is | Why |
| --- | --- | --- |
| `kanban-ticket` | A short skill and a script for the Kanban board's REST API | Each MCP write answers with the whole ticket; the script prints a few lines |
| `lean-agents` | Three subagents (`kk-explorer`, `kk-test-runner`, `kk-reviewer`): no model or tool list pinned, a deny list only | Work that floods the main context runs in a clean one and comes back as a short report |
| `limit-agents` | Seven hooks that cap parallel subagents per session and per model (`kanban-kit limits`) | The main agent does not know your plan budget; a hook enforces it. Over the limit, the spawn is refused at once with what to do (only cheaper models are suggested). A built-in agent is counted by the parent's model, a plugin's agent in the total only: the hook cannot know their real model |

The pieces are Claude Code files today; the sources in `bundles/` are plain text so Codex or Antigravity versions can be generated later (`docs/research/04a-harness-formats.md`). Installing and removing is recorded in the manifest, keeps every other byte of your settings and refuses to overwrite what you wrote or changed (`docs/research/08-installer-design.md`). The limit hook always exits 0 and allows the spawn if anything about it fails: it never blocks your work because of its own error.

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
