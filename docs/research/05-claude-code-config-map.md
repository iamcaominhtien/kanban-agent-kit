# 05 - Claude Code context config map (KAK-5)

Verified map of where each "context piece" is turned on/off, for the Rust toggle tool.
Researched 2026-12-11 against docs at code.claude.com and this machine (Claude Code CLI 2.1.332 on PATH,
desktop app bundles CLI 2.1.345, Claude Desktop 19.9903.1). Inspection was read-only; values redacted.

Tags: **[V-doc]** verified in official docs (URL given), **[V-obs]** verified by observing a real file/CLI
on this machine, **[U]** unverified / inferred.

Doc URLs used: S=`/docs/en/settings`, SR=`/docs/en/settings-reference`, M=`/docs/en/mcp`,
SK=`/docs/en/skills`, SA=`/docs/en/sub-agents`, P=`/docs/en/permissions`, PL=`/docs/en/plugins/loading`,
PC=`/docs/en/plugins/cli-reference`, D=`/docs/en/desktop` (all under `https://code.claude.com`).

## 1. Summary table

Files: U=`~/.claude/settings.json`, P=`<proj>/.claude/settings.json`, L=`<proj>/.claude/settings.local.json`,
G=`~/.claude.json` (app state), GP=`~/.claude.json` -> `projects["<abs path>"]`, MCPJ=`<proj>/.mcp.json`.

| Piece | User scope | Project (shared) | Project-local | Key / shape | Verdict |
|---|---|---|---|---|---|
| Plugin (whole) | U | P | L | `enabledPlugins: {"name@marketplace": bool}` | **controllable** [V-doc PL, V-obs] |
| Plugin synced from claude.ai | U | P | L | `enabledPlugins: {"name@synced": false}`; all: `syncClaudeAiPlugins: false` (U/L/managed only) | **controllable** (except org-required) [V-doc PL] |
| Own MCP server (user/local defined) | G `mcpServers` | - | GP `mcpServers` | define/remove entry | controllable but **risky file** [V-doc M, V-obs] |
| Any MCP server on/off w/o deleting | - | - | GP `disabledMcpServers: [name]` | string list; `enabledMcpServers` for default-off built-ins | controllable, **risky file**, per project only [V-doc M, V-obs] |
| `.mcp.json` server approval | U | P (ignored until folder trusted) | L | `enabledMcpjsonServers: [n]`, `disabledMcpjsonServers: [n]`, `enableAllProjectMcpServers: bool` | **controllable** [V-doc M, SR] |
| Any MCP server's tools (hard block) | U | P | L | `permissions.deny: ["mcp__<server>"]` or `"mcp__<server>__*"` | **controllable** (tools removed from context) [V-doc P] |
| Plugin MCP server | via plugin | via plugin | GP `disabledMcpServers: ["plugin:<plugin>:<server>"]` | or deny `mcp__plugin_<plugin>_<server>__*` | controllable [V-doc M, V-obs] |
| claude.ai connectors (CLI sessions) | U | P | L / GP | `disableClaudeAiConnectors: true` (all); per connector: GP `disabledMcpServers: ["claude.ai Slack"]`, or `deniedMcpServers` | **controllable** in CLI [V-doc M] |
| claude.ai connectors (Desktop Code tab) | - | - | - | only managed `disableClaudeAiConnectors`; per-session UI toggle | **not controllable by user files** (permissions.deny probably works [U]) [V-doc M] |
| Personal / project skill | U | P | L | `skillOverrides: {"<skill>": "on"\|"name-only"\|"user-invocable-only"\|"off"}` | **controllable** [V-doc SK] |
| Skill (any, incl. plugin) block | U | P | L | `permissions.deny: ["Skill(name)"]` | controllable (blocks invocation) [V-doc SK] |
| Subagent | U | P | L | `permissions.deny: ["Agent(name)"]` (`Task(name)` alias) | **controllable** [V-doc SA, P] |
| Desktop Browser tools | app UI | `.claude/launch.json` `autoVerify:false` (auto-verify only) | - | Settings > Code "Browser tools"; managed keys | **not controllable by file** (deny rule [U]) [V-doc D] |
| Desktop iOS Simulator tools | - | - | - | managed `disableMobileSimulatorTools` | **not controllable by user file** [V-doc SR] |
| Desktop `ccd_*`, terminal, visualize tools | U | P? | L? | `permissions.deny: ["mcp__ccd_window__open_session_in"]` documented | **partially controllable via deny** [V-doc D for ccd_window at U; others U] |

## 2. Per-piece detail

### 2.1 Plugins
- `enabledPlugins` is an object keyed by plugin id `<name>@<origin>`; value `true`/`false`. Scope "Any file" [V-doc SR].
  Observed in U: `{"flow@flow": bool, "utsushi@utsushi": bool, ...}` [V-obs].
- Install records live in `~/.claude/plugins/installed_plugins.json` (`{version:2, plugins:{id:[{scope:"user"|"project"|"local", projectPath?, installPath, version,...}]}}`) [V-obs].
  Install != enable: enable state is only the settings files. `claude plugin list` shows local-scope installs for
  `novels2` as "disabled" because that project has no `settings.local.json` entry [V-obs].
- Disabling a plugin turns off all its components: skills, agents, hooks, MCP servers, LSP (synced plugins "skills, agents,
  hooks, MCP servers, and LSP servers all load" when on; plugin MCP "starts automatically when you enable a plugin") [V-doc PL, M].
  Plugin skills are NOT affected by `skillOverrides` [V-doc SK].
- Origins: `@<marketplace>`, `@inline` (`--plugin-dir`), `@skills-dir`, `@synced` (claude.ai account). All take `false` in
  `enabledPlugins` [V-doc PL]. Org-required synced plugins cannot be disabled [V-doc PL].
- CLI equivalent: `claude plugin enable|disable <id> --scope user|project|local` writes `enabledPlugins` in that file;
  passing a higher-precedence scope writes an override (e.g. `--scope local` to turn off a project-enabled plugin) [V-doc PC].
- Example (project-local opt-out): `.claude/settings.local.json` -> `{"enabledPlugins": {"superpowers@superpowers-dev": false}}`.

### 2.2 MCP servers
Definitions [V-doc M]:
- user scope -> `~/.claude.json` top-level `mcpServers` (observed: `kanban`) [V-obs];
- local scope -> `~/.claude.json` `projects["/abs/path"].mcpServers` (observed for one project) [V-obs];
- project scope -> `<proj>/.mcp.json` `{"mcpServers": {...}}`.
- Name collision: whole entry from highest source wins: local > project > user > plugin > claude.ai connectors [V-doc M].

On/off without deleting:
- `disabledMcpServers` (string list, per project in `~/.claude.json`): opt-out for user servers, plugin servers
  (`plugin:<plugin>:<server>`), managed servers, claude.ai connectors (display name, e.g. `claude.ai Slack`) and default-on
  built-ins. `enabledMcpServers`: opt-in for default-off built-ins such as `computer-use`. Written by the `/mcp` toggle [V-doc M].
  Observed values: `["plugin:github:github", "plugin:serena:serena", "web-search", "plugin:chrome-devtools-mcp:chrome-devtools"]` [V-obs].
  There is NO documented user-wide or settings.json equivalent of `disabledMcpServers` [V-doc M, by omission].
- `.mcp.json` approval keys (any settings file): `enabledMcpjsonServers: ["name"]`, `disabledMcpjsonServers: ["name"]`,
  `enableAllProjectMcpServers: true`. Committed project approvals are ignored in an untrusted folder; a
  `disabledMcpjsonServers` entry in ANY file still rejects [V-doc M]. Legacy per-project copies of these keys also exist in
  `~/.claude.json` projects (observed key names) [V-obs]; which copy wins is [U] - prefer settings files.
- `allowedMcpServers` / `deniedMcpServers`: any file; policy lists (by name/URL/command); denied also blocks connectors [V-doc SR, M].
- Hard block per scope: `permissions.deny: ["mcp__<server>"]` or `"mcp__<server>__*"`. Bare-name deny "removes the tool from
  Claude's context". Plugin server: `mcp__plugin_<plugin>_<server>__*`; fetched connectors: `mcp__claude_ai_<name>__*`;
  `mcp__` rules with parentheses are skipped; `.`/space in names become `_` [V-doc P]. Deny wins over ask/allow [V-doc P].

claude.ai connectors (Gmail, Canva, ...):
- CLI/VS Code/SDK: `disableClaudeAiConnectors: true` in any scope (a `true` from any scope beats managed `false`), or
  env `ENABLE_CLAUDEAI_MCP_SERVERS=false`; per connector per project: `/mcp` toggle -> `disabledMcpServers` [V-doc M, S].
- **Desktop app local sessions**: connectors are delivered in-process by the app; only managed `disableClaudeAiConnectors`
  and org tool controls govern them; "Some connectors ... such as Claude Docs, stay on" [V-doc M].
  Observed: the desktop session saw Gmail/Canva/Elicit/Claude Docs while `claude mcp list` in a terminal saw Claude Docs/Google
  Drive/Coursera - two different delivery paths [V-obs]. Desktop keeps per-session state in
  `~/Library/Application Support/Claude/claude-code-sessions/<acct>/<org>/local_<id>.json` (`enabledMcpTools: {"<connUUID>:<tool>": bool}`,
  `remoteMcpServersConfig`) and a per-account list in `.../Claude/mcp-user-tool-toggles.json` (`{v:3, owners:{<acct>:[ "<connUUID>:<tool>" | "local:<server>:<tool>" ]}}`)
  [V-obs]. Semantics (list = disabled tools) [U]; these are app-private, per account/session, NOT per project. Do not write.

### 2.3 Skills
- Locations: `~/.claude/skills/<name>/SKILL.md` (personal), `.claude/skills/<name>/SKILL.md` (project), plugin, managed.
  Personal beats project on name clash [V-doc SK]. Observed: `~/.claude/skills/{frontend-design,web-design-guidelines,synced}` [V-obs].
- **`skillOverrides`** (any file): `{"<skill-name>": "on"|"name-only"|"user-invocable-only"|"off"}`; absent = `on`;
  `off` hides from Claude and `/` menu. `/skills` writes it to `.claude/settings.local.json`. Does not apply to plugin skills [V-doc SK, SR].
- `permissions.deny: ["Skill(name)"]` / `"Skill(name *)"` blocks invocation (also aliases; `Skill(anthropic-skills:x)` for synced) [V-doc SK].
  Whether it removes the listing from context: [U] (docs only say bare `Skill` deny disables all skills).
- Frontmatter `disable-model-invocation: true` removes it from Claude's context; `user-invocable: false` hides from `/` menu [V-doc SK].
  Requires editing SKILL.md - avoid; use `skillOverrides`.
- claude.ai-synced skills: `syncClaudeAiSkills: false` (U/L/managed; `false` in P ignored) [V-doc S].

### 2.4 Subagents
- Priority: managed > `--agents` > `.claude/agents/` > `~/.claude/agents/` > plugin `agents/` [V-doc SA]. No `~/.claude/agents` on this machine [V-obs].
- Disable: `permissions.deny: ["Agent(<name>)"]` (`Task(...)` still accepted as alias); plugin agents use scoped name `plugin:agent` [V-doc SA, P].
  No `agentOverrides`-style key exists in docs [V-doc SR, by omission]. Whether `Agent(name)` deny hides the agent from the
  Agent tool's listing: [U].

### 2.5 Desktop-app tools (Claude Desktop "Code" tab)
These arrive as app-hosted MCP servers: `Claude_Browser`, `Claude_Code_iOS_Simulator`, `ccd_session`, `ccd_view`, `ccd_window`,
`ccd_settings`, `ccd_connectors`, `terminal`, `visualize`, `claude-artifacts`, `scheduled-tasks` (observed tool names / `session_connectors_status`) [V-obs].
- Browser tools: on/off only in app UI **Settings > Code > Browser tools** [V-doc D]; reported read-only by `ccd_settings.get_settings`
  ("Turning Claude's own tools on or off stays with the user") [V-obs]. `~/Library/Application Support/Claude/claude_desktop_config.json`
  `preferences` holds `coworkBrowserToolsEnabled` (Cowork, not Code) etc. [V-obs]; no Code-tab browser key found in any app JSON [V-obs].
  `.claude/launch.json` `"autoVerify": false` only disables auto-verify per project [V-doc D].
- Managed-only keys: `browserExternalPageTools`, `disableBrowserExternalNavigation`, `disableMobileSimulatorTools`, `disableRemotePreviewScripts` [V-doc SR, D].
- Computer use: Settings > Capabilities (UI) [V-doc D]. `~/Library/Preferences/com.anthropic.claudefordesktop.plist` holds only generic macOS keys [V-obs].
- Documented file lever: `permissions.deny: ["mcp__ccd_window__open_session_in"]` in `~/.claude/settings.json` [V-doc D].
  By the same mechanism `"mcp__Claude_Browser"`, `"mcp__visualize"`, `"mcp__terminal"` etc. in U/P/L **should** strip those tools [U - test].
  Session files carry a `toolSurfaceSnapshot.disallowedToolsKey`, consistent with the app honoring deny lists [V-obs, meaning U].
- Verdict: app UI state is **not file-controllable** (or app-private); `permissions.deny` is the only plausible per-user/per-project file lever.

## 3. Precedence and merge rules
- Settings precedence: managed > `--settings` > L > P > U; scalar keys: highest wins; **lists merge** (e.g. `permissions.deny`,
  `enabledMcpjsonServers`) [V-doc S]. Object `enabledPlugins` merges **per id** (highest source mentioning the id wins) [V-doc PL].
  `skillOverrides` per-key merge: [U] (likely like enabledPlugins).
- Restrictive exceptions: `disableClaudeAiConnectors: true`, `enableArtifact: false` honored from any scope [V-doc S].
- Permission evaluation: deny -> ask -> allow; first match wins, so a deny anywhere cannot be undone by a lower or higher allow [V-doc P].
  Consequence for the tool: "re-enable at project scope" is impossible if U denies; model deny-based toggles as additive only.
- Trust: committed P keys `enableAllProjectMcpServers`/`enabledMcpjsonServers`, `permissions.allow`, `extraKnownMarketplaces` wait for
  workspace trust; deny rules apply immediately [V-doc S, M].
- Worktrees: `settings.local.json` is read/written at the **main checkout root** in a worktree; shared P is read from the primary
  working directory [V-doc S]. `~/.claude.json` `projects` is keyed by absolute path, so a worktree path may get its own block [U].
- Settings files are hot-reloaded; plugin changes need `/reload-plugins` or new session [V-doc S, PL].

## 4. Risky writes
- `~/.claude.json` is written by Claude Code itself ("you don't need to edit it") [V-doc S]. Observed 5 automatic backups
  in `~/.claude/backups/.claude.json.backup.<ts>` within 10 minutes while sessions ran (file ~284 KB, contains `oauthAccount`,
  caches, per-project stats) [V-obs]. Concurrent writers => lost update; a parse error triggers "Configuration error" and reset prompt [V-doc S].
- Desktop app files under `~/Library/Application Support/Claude/` (`config.json` holds OAuth token caches) are app-private and
  rewritten by the running app [V-obs]. Never write.
- `.claude/settings.json` (P) is committed and affects teammates; `.mcp.json` too.
- `installed_plugins.json`, `known_marketplaces.json`: Claude Code-managed records; do not edit (use enablement keys instead).
- Strict JSON: a `//` comment or trailing comma breaks the whole file [V-doc S].

## 5. Recommended safe write strategy
1. Prefer settings files (U / P / L) for every toggle: `enabledPlugins`, `skillOverrides`, `permissions.deny`,
   `disabledMcpjsonServers`/`enabledMcpjsonServers`, `disableClaudeAiConnectors`. Default target for "project" = L (personal, git-excluded).
2. Only touch `~/.claude.json` for `projects[path].disabledMcpServers` / `enabledMcpServers` (no settings equivalent). For it:
   read -> modify only that one key via a JSON value tree that preserves unknown keys (serde_json `Value` with `preserve_order`) ->
   write temp file in same dir -> fsync -> atomic rename; re-read mtime/hash before rename and retry on change; keep a backup.
   Warn when a `claude` process is running; better: shell out to `claude mcp` / `/mcp` equivalents if a non-interactive
   command exists [U - `claude mcp` has no documented enable/disable subcommand]. For plugins, `claude plugin enable|disable --scope` is
   a supported alternative to direct edits [V-doc PC].
3. Preserve formatting/unknown keys in settings files; validate JSON before write; never remove keys you did not set;
   tag tool-owned entries (e.g. keep a sidecar manifest of what the tool added) so "undo" only removes its own deny rules.
4. Treat desktop-app tool toggles as read-only; offer `permissions.deny: ["mcp__<server>"]` as the file-based switch, clearly labelled experimental.
5. After writing, verify with `claude plugin list`, `claude mcp list`, `/status`, `claude doctor`.

## 6. Open questions
- Does `permissions.deny: ["mcp__Claude_Browser"]` (or `mcp__visualize`, `mcp__terminal`, `mcp__Claude_Code_iOS_Simulator`) from U/P/L
  remove those tools in Desktop Code-tab sessions? Needs a live test.
- Does a deny on `mcp__<connector>` (desktop-delivered, tool prefix = connector UUID as seen here) block desktop connectors? Name form [U].
- Does `Skill(name)` / `Agent(name)` deny remove the item from the listing Claude sees (context savings) or only block calls?
- Precedence between legacy `~/.claude.json` per-project `enabledMcpjsonServers`/`disabledMcpjsonServers` and settings-file copies.
- `skillOverrides` merge semantics across scopes (per-key vs whole-object).
- Which `~/.claude.json` `projects` key a worktree session uses (worktree path vs main checkout) for `disabledMcpServers`.
- Semantics of desktop `mcp-user-tool-toggles.json` (disabled list?) - irrelevant if we never write it.
