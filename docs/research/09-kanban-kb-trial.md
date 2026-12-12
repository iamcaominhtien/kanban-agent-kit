# Cheap-model trial: skill (`kanban-kit kb`) against the typed MCP tools

TC-379 of KAK-6. Haiku (`claude -p --model haiku`, `--strict-mcp-config`, no user settings changed),
five small tasks, two runs each, a fresh isolated board (SQLite, port 18710+) for every run.
Skill runs: the `SKILL.md` of that day (1,978 characters; it is about 10,400 now, with two guide files) in the project's `.claude/skills`, `Bash` allowed, no
MCP server. MCP runs: the isolated board's `/mcp/` as the only MCP server, skills disabled.
Harness: `trial.py` and `board.sh` (kept in the session scratchpad, not in the repo).

| Task | Skill ok | MCP ok |
|---|---|---|
| create a ticket with two criteria | 2/2 | 2/2 |
| add a work-log entry and a comment | 2/2 | 2/2 |
| tick the first criterion | 2/2 | 2/2 |
| find the ticket with "login" in its title | 2/2 | 2/2 |
| move a ticket to review | 2/2 | 2/2 |

Averages over the 10 runs of each side (per run):

| | Skill | MCP |
|---|---|---|
| tasks done | 10/10 | 10/10 |
| turns | 4.3 | 4.7 |
| input tokens per run, summed over the turns (incl. cache), average | 143,288 | 198,722 |
| output tokens | 371 | 524 |
| cost | $0.0053 | $0.0053 |
| seconds | 8.6 | 9.3 |

What this says and does not say:

- Both sides finish every task. The skill needs about 28% fewer input tokens summed over the turns;
  the cost in dollars is the same to four decimals, because most of those tokens are cache reads.
- The skill's runs repeat each other closely (130,086 to 130,206 for the same task); the MCP runs
  vary more (144,995 to 242,438), because the number of turns varies.
- About 130,000 tokens of each run is the user's own setup (plugins, system prompt), the same on
  both sides, so the difference is the board access alone.
- Haiku only, two runs, tiny tasks; nothing about long sessions or other models.
- A first version of `SKILL.md` made haiku refuse an explicit "move TST-1 to review" in 2 of 2 runs
  (its rule "review when the work and its tests are done" read as a condition on the user's
  order). The wording now starts "do what the user asks"; the 10 skill runs above used it.
- The dollar figures are what `claude -p --output-format json` reported (`total_cost_usd`); with
  that many cached tokens they look low and were not checked against a price list or a second tool.

Later single-scenario runs (Sonnet, one long job covering a ticket, a doc page with a highlight and callout, a diagram, an inline comment, links and a status change; all board checks passed each time): 20 turns and $0.37 with the first skill; 6 turns and $0.13 with the full skill and the kit's path in it; 6 to 7 turns and about $0.15 after the batch wording and the two guide files (the model read the guides with one `cat` and ended with one `kb batch -`). One run each: they show that the job can be done, not how often.
