# 07a. Hook events for subagents: what Claude Code really sends

Run date: 2026-12-12. Every line says how it was checked. **VERIFIED** = I ran it (real `claude -p --model haiku`, a temp project with a project-local `.claude/settings.local.json` whose hooks log their stdin to files; the real HOME was used for the login, nothing under `~/.claude` was written by me; no permission-bypass flag). **DOCS** = read in the docs by the advisor, not run by me. **UNVERIFIED** = neither.

How to repeat: a temp project directory, hooks for `PreToolUse` (matcher `Agent`), `PostToolUse` (matcher `Agent`), `SubagentStart`, `SubagentStop`, `Stop`, `SessionEnd`, each running a script that writes its stdin to a file named after the event and the process id (one file per event: appending to one file from parallel hooks interleaves lines, which I saw on the first try). Then `claude -p --model haiku "<prompt>" --allowedTools "Agent" < /dev/null` (the prompt must come before `--allowedTools`).

## What a hook receives

| Fact | Status |
|---|---|
| `PreToolUse` for the `Agent` tool has `session_id`, `tool_use_id`, `tool_input` (`description`, `prompt`, `subagent_type`, optional `model` alias such as `haiku`) and a top-level `model` = the model of the session that is calling (the parent). | VERIFIED |
| `tool_input.model` is absent when the caller does not set it (317 of 1,628 real calls had none, from the transcripts). So the effective model of such a subagent must be resolved: frontmatter, `CLAUDE_CODE_SUBAGENT_MODEL`, then the parent's top-level `model`. | VERIFIED for the payload; order DOCS (sub-agents page) |
| A `PreToolUse` hook that prints `{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"deny","permissionDecisionReason":"..."}}` stops the spawn, and the model receives the reason text verbatim (it quoted `PreToolUse:Agent hook error: <reason>`). | VERIFIED |
| `SubagentStart` and `SubagentStop` carry `agent_id` (and `agent_type`, `agent_transcript_path`, `last_assistant_message` on stop). | VERIFIED |
| A **background** subagent (`run_in_background: true`) fires the same four events. `PostToolUse` comes back at once with `tool_response.status = "async_launched"`, `isAsync: true`, `agentId` (the same id as `SubagentStart`) and `resolvedModel`. `SubagentStop` comes later. | VERIFIED |
| So a slot cannot be released on `PostToolUse` for a background agent; it is released on `SubagentStop`, keyed by `agent_id`. The `agentId` in the async `PostToolUse` result is available early. | VERIFIED |
| `SessionEnd` fires at the end of a `-p` run (`reason: "other"`). | VERIFIED |

## What happens when a session is cut short

| Case (one foreground subagent running `sleep 40`) | Events seen | Status |
|---|---|---|
| Normal finish | Pre, Start, Stop, Post, SessionEnd | VERIFIED |
| `SIGINT` to the `claude -p` process | Pre, Start, **SessionEnd** — **no `SubagentStop`** | VERIFIED |
| `SIGKILL` | Pre, Start — **nothing else** (no SessionEnd) | VERIFIED |
| `TaskStop` on a background subagent (main agent stops it, `claude -p` 2.1.346, 2026-12-15, KAK-40) | `PostToolUse` with `tool_name: "TaskStop"` and `tool_response: {task_id: <agent id>, task_type: "local_agent"}`; **no `SubagentStop`** for that agent | VERIFIED |
| Esc inside an interactive session (aborts a subagent, session continues) | not run; cannot be scripted from `-p` | UNVERIFIED |
| Teammates (agent teams) and workflow agents: do they pass through the `Agent` tool and these events? | not run | UNVERIFIED |

Consequences for a concurrency limit:
- Counting must not rely on `SubagentStop` alone. A slot needs a maximum age, and the per-session state file is removed on `SessionEnd`.
- After `SIGKILL` (or a crash) neither event arrives, so a stale file stays. The next session has a different `session_id`, so a **per-session** count is never blocked by it; this is the strongest reason to count per session.
- Esc and teammates remain open; the plan treats them as not counted in v1.

## Cost of the hook command

Not measured by me (no kit binary yet); the advisor's figure for a small Rust binary (about 3-4 ms, from `rg`/`jq` runs) is DOCS-level. Measure the real `kanban-kit hook pre-agent` in M5.


## How the kit uses these (M5, `limit-agents`)

- Events subscribed: PreToolUse and PostToolUse (matcher `Agent`), SubagentStop, Stop, UserPromptSubmit, SessionStart, SessionEnd. `SubagentStart` is not needed: the background Post carries `agentId`.
- A slot is reserved at Pre under `tool_use_id`; Post (`status: async_launched`) binds `agentId` and `resolvedModel`; any other Post frees it; SubagentStop frees by `agent_id` only. Stop and UserPromptSubmit free slots that were never bound (a spawn another hook denied, Esc during a foreground agent). SessionEnd deletes the session file (SIGINT fires SessionEnd but not SubagentStop). A slot older than `stale_after_minutes` (default 60) is ignored: the backstop for SIGKILL.
- Real run (`claude -p --model haiku`, two parallel Agent calls, `total: 1`): the second call came back as `PreToolUse:Agent hook error: kanban-kit: 1 of 1 subagents (all models) are already running...`, the model retried after the first finished, and the session file was gone at the end.
- Still unverified: whether `resume` keeps the session id, Esc on background agents, teammates, Explore's real model, and the old `Task` tool name (not limited).
