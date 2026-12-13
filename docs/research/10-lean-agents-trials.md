# lean-agents 2.0.0: what was tried and what it showed

Trials with `claude -p` (script: `10-agent-trial.py`) in a throwaway clone of this repository with the bundle installed at project scope. Main model haiku unless stated. Single runs show that something can happen, not how reliably.

## Cost of having the bundle

- First request without the bundle: 49,505 tokens (2 runs, identical).
- With the bundle (4 agents, 6 skills): 50,089 tokens (2 runs, identical). **+584 tokens in every session**, mostly the descriptions.
- The old three agents added 245.

After the tuning below (three skills dropped, their views folded into the adviser prompt): 50,012 tokens (2 runs), **+507** instead of +584.

## Advisor on Opus, old against tuned (one run each)

Fixture: a 41-line plan and README section for an imagined `kanban-kit profile` command with 15 seeded flaws and one correct decoy (an Opus agent wrote it and the answer key; files were in the scratchpad, not kept). The request named no skill. Old advisor: prompt that says to load a skill, plus six skills. Tuned advisor (also rewritten by an Opus agent): the review views are in the prompt, only `kk-no-slop`, `kk-delegate`, `kk-verify` remain.

| | Old | Tuned |
|---|---|---|
| Cost (Opus) | $0.306 | $0.307 |
| Loaded a skill | yes, `kk-critical` | no |
| Wrong default scope, user rules deleted, storage in `~/.claude.json` with an alternative, unmeasured "40%", filler, undefined terms, error code that does not exist | found | found |
| Tests only check shape, interrupted load | found | found |
| Scope mixing / effective state, "on any machine" | found | found |
| README does not warn that load changes files, how to go back | partly | found (and the backup) |
| README never shows what success looks like | missed | missed |
| False positive on the decoy | none | none |

One run each: the two are not distinguishable on this fixture, and the tuned one is not shown to be better. It was adopted because it is no worse here and removes three skill descriptions from every session.

## What the model did

| Scenario | Result |
|---|---|
| Known target ("what does `Op::McpOffByKit` record?") | Read directly with grep and sed, no subagent. Answer cited real files. Cost $0.0078. |
| Noisy failing test suite (821 lines of output), plain request | Haiku ran the tests itself, no `kk-test-runner`. Correct answer. Cost $0.0071, main context created 28.8k cache tokens. |
| Same, told to use `kk-test-runner` | The report matched the true result: 2 failures, right files and lines, right reasons. Cost $0.0130, main context 24.2k cache tokens. |
| Plan with seeded flaws, told to use `kk-advisor` (opus) | Found all three seeded flaws (premise wrong, file that does not exist, undefined step) and more (no measurement, breaking release, thin tests). Cost $0.27. |
| Same on sonnet, with the firmer prompt | Same flaws, 6 findings. Cost $0.10. |
| Cold read of the README, advisor on sonnet | A detailed list of where a first-time reader gets lost. |

## Findings

- A bare request does not make the main model delegate (the noisy suite ran in the main agent). This agrees with the user's earlier experience that rules do not steer delegation. Naming the agent works.
- Delegating the noisy run cost twice as much in dollars on a small task ($0.0130 against $0.0071) and kept about 4.5k tokens out of the main context. It pays only when the output is large or the conversation is long; the break-even was not measured.
- The advisor never loaded a skill on its own, in 3 runs (opus once, sonnet twice, one with a firmer prompt that says to load one first). The Skill tool is available to it: a haiku run told in the request to load `kk-cold-read` did so. So naming the skills in the agent file is not enough; the review was good without them. Whether the skills improve the review was not measured.
- Asked directly (sonnet advisor, firmer prompt, request told it to add a Skills section saying whether it loaded one): it loaded `kk-critical` and skipped `kk-architect` because the critical lens already covered the alternative. The request named skills, which is also what the calling agent does in normal use, so the design is: the advisor's description tells the caller to name the lens in the request; the skills are not preloaded. Over the 4 advisor runs with the bundle: 1 loaded a skill, 3 did not; the one that did was the one whose request mentioned skills. The agents were never asked why they skipped one in the runs where they did.
- Unprompted runs (request does not mention skills): 4 of 4 advisor runs loaded no skill. A fifth unprompted run was resumed (`claude -p --resume SESSION_ID`, the main agent sends a follow-up to the advisor with SendMessage) and asked why. Its reply, as relayed by the haiku main agent: it did not load a skill lens, "kk-critical would have fit", and its findings came from direct checks of the repo. That is all it said; the relay did not make clear whether this came from the follow-up or from the original report, so the reason is not established.
- A subagent lists every MCP tool name of the session as deferred tools, so its start cost includes them.

## Search agent: three measurements (kk-explorer)

**1. Quality by model and effort.** Six questions on this repository (3 "locate", 3 "understand"), answers checked by hand against the code, each run as the agent itself (`claude -p --agent kk-explorer --model M --effort E`), one run per cell.

| Setting | Correct answers | Cost per question | Notes |
|---|---|---|---|
| haiku, low | 6 of 6 | $0.006 to $0.011 | one secondary line number wrong (said enum at 257, it is 260) |
| haiku, medium | 6 of 6 | $0.006 to $0.012 | no wrong reference found in the spot checks |
| sonnet, medium | 6 of 6 | $0.10 to $0.16 | twice said it had not opened the file and marked the claim as inferred |

Spot checks of 10 cited lines: all correct except the one above. One run per cell, six questions, one small repository: it shows haiku can do this, not how often it fails on a large or unfamiliar codebase. Haiku was pinned with medium effort; the caller can pass another model.

**2. Start cost** (first request of the subagent, 2 runs each, haiku): built-in `Explore` 22.2k tokens; `kk-explorer` with only Edit/Write/NotebookEdit denied 34.4k to 36.1k; with a longer deny list (Agent, AskUserQuestion, SendUserFile, Artifact, Workflow, ScheduleWakeup, ReportFindings, SuggestPluginInstall, SearchPlugins, SuggestSkills) 21.1k; plus `omitClaudeMd: true` 20.3k. So an agent with every tool carries about 13k tokens of tool definitions it never uses. The same long deny list is now on `kk-test-runner`, `kk-tester` and `kk-advisor`. `omitClaudeMd` was not adopted: it saved 0.75k here and would hide a project's own rules from the agent.

**3. How often a wide search happens** (`10-search-bursts.py`, 474 transcripts, main agent only, tokens estimated as characters / 4):

| Definition of a run | Runs of 5 or more calls | Of 10 or more | Median result size (5+) | p90 |
|---|---|---|---|---|
| Read, Grep, Glob only | 25 | 3 | about 0.9k tokens | about 27k |
| plus Bash grep, rg, find, cat, sed, head, tail, ls, wc, awk, fd | 360 | 43 | about 3.2k tokens | about 15k |

A typical run of five or more reads puts about 3k tokens in the main context, less than the roughly 21k the agent costs to start. Only the largest runs (the top tenth, 15k tokens and up) could pay for it, and the later turns that re-read that text were not counted. So no hook that reminds the main agent after a burst: the data does not support one. The agent stays for the user to call (`@kk-explorer`) or for the main agent to pick, with the rule written in its description.

Not measured: the saving in a long real session, and `Explore`'s own answer quality on the same questions.

**4. Does the main agent delegate on its own?** Two combined scenarios, one run each, Sonnet as the main agent, in scratch clones of a real project (the Kanban board server and UI) with the bundle installed (`--shared`, project scope). The prompts did not mention subagents. The project's own `CLAUDE.md` already has subagent rules.

| | A: feature (server route and UI card, tests) | B: research (read provider docs, write a markdown file) |
|---|---|---|
| Cost, turns | $1.11, 39 turns | $0.44, 16 turns |
| Search | about 37 Bash greps and seds by the main agent | Bash greps by the main agent |
| Subagents | none | two built-in `web-fetch` agents (7 page reads) |
| `kk-explorer`, `kk-advisor`, `kk-tester-writer`, `kk-tester-execute`, `kk-test-runner` | none | none |
| Tests | run by the main agent, output cut with `tail` and `grep` | not applicable |

Asked afterwards (`--resume`), both said all four agents were in their list and that they had not weighed them. A named the project's "no reflex subagents" rule, small lookups and files it already knew, and called skipping the advisor and the tester a gap. B said `kk-explorer` would have fit the open search and it used greps instead. These are after-the-fact accounts, not evidence of the cause.

What it shows: unprompted, Sonnet did not pick any bundle agent, and delegated only the verbose web reading to a built-in agent. That is consistent with the decision guide in `02a` (one agent by default; subagents for verbose read-only work). It does not show whether a very large search or an unfiltered noisy suite would be delegated: neither scenario produced one. Single runs, one main model. In A, only one of four failing test groups was checked against a clean tree.

## Not measured

- Whether `effort: low` or `effort: high` in the agent files changes behaviour (the runs did not fail on it).
- Haiku accuracy beyond one suite, and the search agent model and effort (the plan's three search measurements).
- Whether the skills improve the advisor's findings.
- The benefit of delegation in a long real session.
