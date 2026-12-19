# 11 - Antigravity context config map (KAK-14)

Verified map of where Antigravity stores its customizations at user and project scope, what a
session loads at start, and which pieces `kanban-kit` can switch safely by editing config files.
Researched 2026-12-13 against Antigravity's built-in `agy-customizations` docs, `agy --help`,
and read-only inspection of `~/.gemini/` on this machine (values redacted).

Tags: **[V-doc]** verified in Antigravity's built-in docs (`~/.gemini/antigravity/builtin/skills/agy-customizations/`),
**[V-obs]** verified by observing real files or `agy` CLI output on this machine, **[U]** unverified / inferred.

## 1. Summary table

Files:
- `CG` = `~/.gemini/config/config.json` (plugins enabled/disabled, sidecars, userSettings)
- `MC` = `~/.gemini/config/mcp_config.json` (`~/.gemini/antigravity/mcp_config.json` is a symlink to this file [V-obs])
- `UH` = `~/.gemini/config/hooks.json`
- `PH` = `<proj>/.agents/hooks.json`
- `USK` = `~/.gemini/config/skills.json`, `PSK` = `<proj>/.agents/skills.json`
- `PP` = `<proj>/.agents/plugins/<dir>/plugin.json`

| Piece | User scope | Project scope | Key / lever | Verdict |
|---|---|---|---|---|
| Plugin (user / built-in) | `~/.gemini/config/plugins/<dir>/`, `~/.gemini/antigravity/builtin/plugins/<dir>/` | — | `CG`: `plugins.<dir>.enabled: bool` (absent falls back to `plugin.json` `"disabled": true`, else `true`) | **controllable** at user scope; concurrent writer caveat (language server) [V-doc, V-obs] |
| Plugin (project) | — | `<proj>/.agents/plugins/<dir>/` (also `.agent/`, `_agents/`, `_agent/`) | `PP`: `"disabled": true` (or omit/false to enable); `plugins.json` `exclude` for declared entries | **controllable** at project `--shared` scope via `plugin.json` [V-doc] |
| MCP server (global) | `MC`: `mcpServers.<name>` | None (global or plugin-only) | `MC`: `mcpServers.<name>.disabled: bool` (absent = enabled) | **controllable** at user scope [V-doc, V-obs] |
| MCP server (plugin) | `plugins/<dir>/mcp_config.json` | `<proj>/.agents/plugins/<dir>/mcp_config.json` | Follows parent plugin | **via parent plugin** [V-doc] |
| Named hook | `UH`: `{ "<name>": { ... } }` | `PH`: `{ "<name>": { ... } }` | `<name>.enabled: bool` (absent = `true`) | **controllable** at user & project `--shared` scope [V-doc] |
| Skill (standalone folder) | `~/.gemini/config/skills/<name>/SKILL.md`, `~/.agents/skills/<name>/SKILL.md` | `<proj>/.agents/skills/<name>/SKILL.md` | No `skillOverrides` key; auto-discovered when present | **read-only** unless packaged as a plugin [V-doc, V-obs] |
| Skill (declared in `skills.json`) | `USK`: `entries` / `inherits` | `PSK`: `entries` / `inherits` | `exclude: ["<name>"]` inside the entry | **controllable** via `skills.json` `exclude` [V-doc] |
| Subagent (`.md`) | `~/.gemini/config/agents/<name>.md`, plugin `agents/*.md` | `<proj>/.agents/agents/<name>.md` | Frontmatter `model` (`flash_lite`, `flash`, `pro`, `inherit`, or full id), `tools: [...]`, `subagent: bool`, `mainAgent: bool`. No `permissions.deny` file lever | **model editable**; on/off via parent plugin [V-obs] |
| Built-in tools | Built into Antigravity | — | No file-based `permissions.deny` lever | **not controllable** [V-doc] |
| Memory / Rules | `~/.gemini/GEMINI.md`, `~/.gemini/config/rules/*.md` | `<proj>/GEMINI.md`, `<proj>/AGENTS.md`, `<proj>/.agents/rules/*.md` | Always-on (24 KB/file cap, 20,000-token aggregate budget) | **read-only** [V-doc, V-obs] |
| Sidecars | `CG`: `sidecars` | — | Managed by plugins & Antigravity UI | **preserve untouched** [V-obs] |

## 2. What loads at session start

1. **Always-on rules and memory** [V-doc]:
   - Antigravity walks from CWD up to the repository root (`.git`) loading `GEMINI.md`, `AGENTS.md`, and `.agents/rules/*.md`, plus global `~/.gemini/GEMINI.md`, `~/.gemini/config/rules/*.md`, and enabled plugins' `rules/*.md`.
   - Each rule file is capped at 24,000 bytes; always-on and global rules share a 20,000-token aggregate budget (`defaultRulesBudget`), after which excess rules are demoted to file-path pointers. Built-in plugin rules are exempt.
2. **Skills and subagents (progressive disclosure)** [V-doc]:
   - Full `SKILL.md` bodies are NOT injected at session start; only `- <name> (<path>): <description>` listing lines are injected, and the model reads `SKILL.md` on demand.
   - Subagents are similarly listed by name and description (`- <name>: <description>`).
3. **MCP servers (lazy-loaded tools)** [V-obs]:
   - Unlike Claude Code (which can inline large tool schemas or instructions), Antigravity injects only a compact listing per connected MCP server (`# <serverName>\nLazy:\n<toolName>\n...`) at session start.
   - Full tool schemas (`<toolName>.json`) and optional `instructions.md` are cached on disk under `~/.gemini/antigravity/mcp/<serverName>/` and read on demand via `read_file` before calling `call_mcp_tool`.
   - This lets `kanban-kit` estimate **both** the start-context lazy listing cost and the on-demand schema size directly from disk without parsing session transcripts.

## 3. Discovery precedence

From highest to lowest [V-doc]:
1. Workspace project discovery (walking up from CWD to repo root): `.agents/` (also `.agent/`, `_agents/`, `_agent/`), `GEMINI.md`, `AGENTS.md`.
2. Workspace declared configs: `.agents/skills.json`, `.agents/plugins.json`.
3. Global discovery: `~/.gemini/config/` (and `~/.agents/skills/` observed on disk [V-obs]).
4. Built-in customizations: `~/.gemini/antigravity/builtin/`.
5. Global declared configs: `~/.gemini/config/skills.json`, `~/.gemini/config/plugins.json`.

## 4. Safe-write rules & concurrency notes

- **Minimal edits (`patch.rs`)**: `~/.gemini/config/config.json` contains `userSettings`, `sidecars`, `installProvenance`, and `installedFrom`. `kanban-kit` edits only the targeted `plugins.<dir>.enabled` key (keeping all other bytes and keys intact), writes atomically, and backs up to `~/.gemini/config/backups/kanban-kit/`.
- **Concurrent writer**: Antigravity's language server can also write `~/.gemini/config/config.json` while running. `kanban-kit` warns when a language server process appears to be running (best-effort) and relies on `check_unchanged` to avoid overwriting concurrent edits.
- **Separate manifest**: Antigravity records live in `~/.gemini/config/kanban-kit/manifest.json` so they never mix with Claude Code's `~/.claude/kanban-kit/manifest.json`.

## 5. Bundle compatibility

- **`kanban-ticket`**: Installs as a native Antigravity plugin (`~/.gemini/config/plugins/kanban-ticket/` or `<proj>/.agents/plugins/kanban-ticket/`) with generated `plugin.json` and `skills/kanban-ticket/{SKILL.md,docs-guide.md,diagram-guide.md}` (`{{KANBAN_KIT}}` substituted).
- **`lean-agents`**: Installs as a native Antigravity plugin with generated `plugin.json`, its 4 skills, its rule file, and its 5 subagents automatically adapted from Claude Code frontmatter (`haiku` -> `flash_lite`, `sonnet` -> `flash`, `opus` -> `pro`, `subagent: true`, `mainAgent: false`, `tools: [read_file, run_command]`, prompt body preserved).
- **`limit-agents`, `end-check`, `session-tick`**: Install as native Antigravity plugins with generated `<plugin>/hooks.json`:
  - `session-tick`: `SessionStart` command hook running `kanban-kit --agent antigravity jobs tick --quiet || true`.
  - `end-check`: `Stop` command hook running `kanban-kit --agent antigravity hook end-check || true` (reads the last `PLANNER_RESPONSE` from `transcriptPath`, evaluates with `agy -p --model flash_lite`, and emits `{"decision": "continue", "reason": ...}` when needed; fails open on errors or `continuationActive: true`).
  - `limit-agents`: `PreToolUse` (`invoke_subagent`), `PostToolUse` (`invoke_subagent|manage_subagents`), and `Stop` command hooks running `kanban-kit --agent antigravity hook agent-limit || true`. Reconciles live `CASCADE_RUN_STATUS_RUNNING` child rows from `conversation_summaries.db` with per-turn pending slots, and emits `{"decision": "deny", "reason": ...}` when over limit.
- **Rule & skill bundles (`finish-rule`, `ownership`, `test-scope`, `kk-setup`)**: Install as native Antigravity plugins with generated `plugin.json` and `rules/` or `skills/`.

## 6. Transcripts, usage & headless automation (`kit-usage`, `kit-app`, `runner`)

- **Transcripts** [V-obs]: Antigravity writes compact NDJSON transcripts at `~/.gemini/antigravity/brain/<conversation-id>/.system_generated/logs/transcript.jsonl` (alongside `transcript_full.jsonl`, which is skipped to avoid double-counting).
  - `USER_INPUT`: user prompt text and `created_at`.
  - `PLANNER_RESPONSE`: `step_index`, `model`, `input_tokens`, `cache_read_tokens`, `output_tokens`, `thinking`, `content`, and `tool_calls: [{name, args}]` (including `call_mcp_tool` with `ServerName`/`ToolName`, `invoke_subagent` with `TypeName`, and `read_file` on `*/SKILL.md`).
  - `GENERIC`: tool outputs and error statuses.
- **Metadata enrichment** [V-obs]: `~/.gemini/antigravity/conversation_summaries.db` (SQLite) stores `title`, `workspace_uris`, `parent_conversation_id`, and `agent_name`. `kit-usage` optionally queries it read-only via `sqlite3 -readonly -json` when available, falling back to pure-Rust transcript extraction when absent.
- **Headless runner** [V-obs]: `agy -p --output-format json --json-schema <schema> --model <alias> --disable-slash-commands --print-timeout <secs>s` powers `learner`, `wiki`, and `usage ai` for Antigravity.
- **Automation state & routing**: Isolated under `~/.gemini/config/kanban-kit/` (`manifest.json`, `jobs/`, `inbox/`, `runs.jsonl`, `usage-index.json`), routing personal notes to `~/.gemini/GEMINI.md` and `.agents/rules/kanban-kit-local.md`.
