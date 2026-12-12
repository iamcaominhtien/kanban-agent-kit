# Where the first request's tokens go (measured, not estimated)

Question (KAK-5, round 3): with every desktop tool switched off the TUI still showed ~54k tokens. What is in it?

## Source
Claude Code 2.1.345 writes the real request into the transcript: `api-request-shape` (system blocks + every tool schema), `api-request-blob` (the messages, including the `system` message that carries the environment, **all MCP server instructions, the skill listing, the agent list and the deferred-tool names**) and `api-request` (which blobs make up the request). Together with the first assistant `usage` they give exact characters per part and the exact total. Script: `06-first-request-breakdown.py TRANSCRIPT [N]`. Tokens per part = chars × (real total / total chars), so the parts add up to the real number; only the split inside the request assumes one chars/token ratio (2.8–3.0 in the sessions checked).

## Result: a desktop-app session's first request, 80,380 tokens
| Tokens | % | Part | Can a repo/user change it? |
|---:|---:|---|---|
| 16,053 | 20 | built-in tool schemas: Workflow 2.0k, Agent 1.8k, ScheduleWakeup 1.7k, AskUserQuestion 1.7k, Bash 1.4k, SendUserFile 1.2k, ... (18 tools) | **yes, one by one: `permissions.deny` removes a tool from the request** (see below) |
| 12,138 | 15 | system prompt: Claude Code base ~3.1k, **desktop-app additions ~8.3k** ("Starting other sessions" 5.0k, task list 1.6k, browser and simulator guidance 1.7k), memory 0.9k, context management 1.2k | no |
| 857 + 741 | 2 | environment block, first user turn + reminders | no |
| 10,915 | 14 | **skill listing** (`- name: description` for every skill, 30.7k chars) | yes: skills, plugins |
| 5,397 | 7 | names of deferred tools (15k chars) | follows MCP servers / plugins |
| 3,816 | 5 | agent list (10.7k chars) | yes: agents, plugins |
| 24,086 | 30 | tool schemas of MCP servers and desktop tools: Claude_Browser 8,412, claude-artifacts 6,682, iOS Simulator 3,860, visualize 1,467, ccd_* 2,479, terminal 460, Claude Docs 726 | desktop tools: lever is experimental; iOS Simulator not switchable |
| 6,380 | 8 | MCP server instructions: computer-use 2,253, **kanban 1,466**, claude-artifacts 1,206, Claude Docs 696, chrome 364, ... | with their servers |

So **~14k (17%) cannot be switched off** (system prompt, environment, first message), ~16k (20%) are built-in tools that can be denied one by one, ~20k (25%) are listings that follow your skills/plugins/agents/MCP, and ~30k (38%) belong to MCP servers and desktop tools. (An earlier version of this note called the built-in tools not switchable; that was wrong, see the next section.) What the TUI called "unexplained ~25k" was (a) MCP tool schemas, which round 2 sized by tool *names*, and (b) the skill listing, agent list and tool names, which sit in the system message and were never looked for there.

### Correction
An earlier version of this note said the `kanban` MCP server alone costs ~12.4k tokens. That was wrong: the script cut the system message only at `# MCP Server Instructions` and charged everything after the last server section, the 30k-character **skill listing**, to that last server (kanban). Kanban's own instructions are 4.1k characters, ~1.4k tokens. The biggest single lever is the skill listing (~10k tokens).

## Experiment with `claude -p --model haiku` (CLI, no desktop app), same empty folder
| Run | First request | What changed |
|---|---:|---|
| default | 46,610 | kanban instructions 1.4k, skill listing 10.2k, agent list 4.4k, built-in tools 23.9k |
| `--settings '{"permissions":{"deny":["mcp__kanban"]}}'` | 44,653 (-1.96k) | kanban **instructions stay** (4,124 chars both runs); only the deferred tool names and parts of the agent list shrink |
| `--strict-mcp-config` | 42,513 (-4.1k) | kanban instructions gone; MCP tool names gone |

So a `permissions.deny` rule on an MCP server removes its tool names but **not its instructions**; only not loading the server does. (In the CLI the kanban tools were deferred, so this run could not show whether a deny rule removes loaded tool schemas; desktop tools are not present in the CLI.)

## Built-in tools can be switched off (measured with `claude -p --model haiku`)
| Run (CLI, empty folder) | First request |
|---|---:|
| default | 46,610 |
| `--disallowedTools Artifact` | 32,382 (-14.2k: the `Artifact` tool alone is 12.8k tokens in the CLI) |
| plus Workflow, ScheduleWakeup, ReportFindings, ListAgents | 27,070 |
| `permissions.deny: ["Artifact","Workflow"]` in a settings file | 32,050 |
| the same two rules written by `kanban-kit disable tool ...` (project scope) | 30,245 |

So `permissions.deny` with a built-in tool name removes that tool's schema from the request, unlike a deny rule on an MCP server, which only removes its tool names. The tool lists them as kind `tool` (CLI: `kanban-kit disable tool Artifact`; TUI tab "Built-in tools") with measured sizes; Read, Edit, Write, Bash, Skill, ToolSearch and Agent are marked core and warn before being switched off.

### The system prompt (12.1k in the desktop app, 3.8-4.0k in the CLI)
Of the desktop app's 34k characters only ~11k are Claude Code's own prompt; the app adds the "Starting other sessions" guidance (14k chars, 5.0k tokens), the task-list rules (4.5k chars), browser and simulator guidance (4.7k chars). These cannot be switched off from a file.

## Findings
1. The skill listing is the largest single toggleable piece (~10k tokens, 14-22% of the start). In the CLI sessions it is 10.2k of 46.6k (22%). The TUI can switch skills off individually (`skillOverrides`), so this is the biggest real lever; names and descriptions of unused skills are what cost.
2. Desktop-app tool schemas cost ~20k (Browser 8.4k is the biggest). They are the only big piece without a working switch.
3. Built-in tool schemas are 16k in the desktop app and 24k in the CLI (the CLI loads the 12.8k `Artifact` tool eagerly): switchable one by one with a deny rule.
4. Start context depends on the app and project: CLI in an empty folder 42-47k, desktop app 80-90k.
5. The first-request total varies run to run with what the first request holds (compaction summaries, hook output), so per-piece numbers are the useful output.

## Consequence for the tool (round 3)
Read `api-request-shape`/`api-request-blob`, cut the system message at its known headers and use the parts: per MCP server and desktop tool, measured = instruction chars + tool-schema chars; per skill and agent, the listing line from the system message; the rest is shown as "Not switchable" (system prompt, built-in tools, environment, first message) and "listings" (skills, agents, tool names). Records whose chars/token ratio is outside 1.5-6 are ignored.

## Not verified
- Whether a desktop-app deny rule removes that tool's schema from the request (needs a desktop-app session started after setting the rule; the CLI has no desktop tools).
- The split inside a request is proportional to characters; the real tokenizer may weigh JSON schema text differently from prose.
